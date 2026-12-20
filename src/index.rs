//! The index: every shelf's notes in one SQLite file, kept in step with the files by git. The file is the one the
//! Python kb reads and writes (the same tables, the same rows), so either program can keep it.

use crate::analyze::{analyze, Analysis, Outcome, CODE_VERSION, REF_VERSION};
use crate::base::{self, is_note_rel, is_shelf_name, note_path, shelves, walk, Stat};
use crate::py;
use crate::text::{glossary_entries, phrase, terms};
use rayon::prelude::*;
use rusqlite::{params, Connection, OptionalExtension};
use sha1::{Digest, Sha1};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

pub const INDEX_VERSION: &str = "5";
pub const ANALYZER: &str = "jotjam";
pub const ANALYZER_VERSION: &str = "2";

/// The analyzer a new index gets, and its version: Thai cut into words (`jotjam+nlpo3`), or by three-letter pieces
/// alone (`jotjam`) when JOTJAM_THAI=off asks for that.
fn wanted() -> (&'static str, &'static str) {
    if crate::base::env("JOTJAM_THAI").as_deref() == Ok("off") {
        (ANALYZER, ANALYZER_VERSION)
    } else {
        (crate::thai::NAME, crate::thai::VERSION)
    }
}

/// The version of an analyzer this jotjam has, None for one it has not (PyThaiNLP's).
fn version_of(name: &str) -> Option<&'static str> {
    match name {
        ANALYZER => Some(ANALYZER_VERSION),
        crate::thai::NAME => Some(crate::thai::VERSION),
        _ => None,
    }
}
const BIG_SHELF: i64 = 50_000;
const BATCH: usize = 5_000;
const BULK: usize = 20_000;         // a first build of this many notes writes the tables' indexes at its end
const LEXICON: &str = include_str!("../library/lexicon.md");

const SCHEMA: &str = "
create table if not exists meta(key text primary key, value text);
create table if not exists shelf(name text primary key, root text, head text, checked integer, dirty text,
  notes integer);
create table if not exists note(id integer primary key, shelf text, rel text, relkey text, title text, meta text,
  names text, tags text, links text, dates text, top text, mtime integer, size integer, ino integer, hash text,
  indexed integer, unique(shelf, rel));
create index if not exists note_relkey on note(relkey);
create index if not exists note_racy on note(shelf, rel) where mtime >= indexed - 2000000000;
create table if not exists name(name text, id integer);
create index if not exists name_name on name(name);
create index if not exists name_id on name(id);
create table if not exists link(src integer, shelf text, key text);
create index if not exists link_key on link(key);
create index if not exists link_src on link(src);
create table if not exists edge(src integer, shelf text, key text, rel text, section integer);
create index if not exists edge_key on edge(key);
create index if not exists edge_src on edge(src);
create index if not exists edge_rel on edge(rel);
create table if not exists source(src text, id integer);
create index if not exists source_src on source(src);
create index if not exists source_id on source(id);
create table if not exists section(id integer, date text, source text, first text);
create index if not exists section_date on section(date);
create index if not exists section_id on section(id);
create table if not exists syn(grp integer, word text, first text, id integer, scope text, kind text);
create index if not exists syn_kind on syn(kind);
create index if not exists syn_word on syn(word);
create index if not exists syn_first on syn(first);
create index if not exists syn_grp on syn(grp);
create index if not exists syn_id on syn(id);
create table if not exists thai(word text primary key);
create table if not exists pair(a text, b text, kind text, first text, id integer, scope text);
create index if not exists pair_a on pair(a);
create index if not exists pair_first on pair(first);
create index if not exists pair_id on pair(id);
create table if not exists block(a text, b text, id integer);
create table if not exists define(grp integer primary key, word text, text text, scope text, id integer);
create index if not exists define_id on define(id);
create index if not exists block_a on block(a);
create index if not exists block_id on block(id);
create table if not exists derived(id integer, kind text, version integer, value text);
create index if not exists derived_value on derived(kind, value);
create index if not exists derived_id on derived(id);
";
const FTS: &str = "create virtual table if not exists fts using fts5(names, tags, body, words, \
                   tokenize=\"ascii tokenchars '_.-'\", content='', contentless_delete=1)";
const TABLES: [&str; 14] =
    ["note", "name", "link", "edge", "source", "section", "syn", "thai", "derived", "fts", "shelf", "pair", "block", "define"];

pub type Res<T> = Result<T, String>;

fn sql<T>(r: rusqlite::Result<T>) -> Res<T> {
    r.map_err(|e| format!("the index: {e}"))
}

fn now_ns() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as i64).unwrap_or(0)
}

fn env_int(name: &str, default: i64) -> i64 {
    base::env(name).ok().filter(|v| !v.is_empty()).and_then(|v| py::int(&v)).unwrap_or(default)
}

/// Where the index lives ($JOTJAM_CACHE, else ~/.cache/jotjam; `off` keeps it in memory for one run).
pub fn index_path() -> String {
    let at = crate::base::env("JOTJAM_CACHE").unwrap_or_default();
    if at == "off" {
        return ":memory:".into();
    }
    let dir = if !at.is_empty() {
        PathBuf::from(at)
    } else {
        match std::env::var_os("XDG_CACHE_HOME") {
            Some(x) if !x.is_empty() => PathBuf::from(x).join("jotjam"),
            _ => base::home().join(".cache").join("jotjam"),
        }
    };
    let _ = std::fs::create_dir_all(&dir);
    dir.join("index.sqlite").to_string_lossy().into_owned()
}

/// Where a word of the dictionary holds: the general shelf, everywhere (""); a glossary, its folder and below;
/// aliases and mined pairs, their shelf.
pub fn scope_of(shelf: &str, rel: Option<&str>) -> String {
    if shelf.is_empty() || shelf == "general" {
        return String::new();
    }
    match rel.and_then(|r| r.rsplit_once('/')) {
        Some((folder, _)) if !folder.is_empty() => format!("{shelf}:{folder}"),
        _ => shelf.to_string(),
    }
}

struct Git {
    ok: bool,
    out: String,
}

thread_local! {
    /// A hook's sync must be done by this; None: as long as it takes.
    static SYNC_BY: std::cell::Cell<Option<Instant>> = const { std::cell::Cell::new(None) };
}

/// What `sync` fails with when the shelves could not be checked within a hook's time: the index is read as it is.
pub const SYNC_LATE: &str = "the shelves were not checked in time";

/// The time a sync must be done by (a prompt hook's), or None for as long as it takes.
pub fn sync_by(at: Option<Instant>) {
    SYNC_BY.with(|by| by.set(at));
}

fn git(root: &Path, args: &[&str]) -> Res<Git> {
    let mut command = Command::new("git");
    command.arg("-C").arg(root).args(args);
    let Some(by) = SYNC_BY.with(|by| by.get()) else {
        return Ok(match command.output() {
            Ok(o) => Git { ok: o.status.success(), out: String::from_utf8_lossy(&o.stdout).into_owned() },
            Err(_) => Git { ok: false, out: String::new() },
        });
    };
    if Instant::now() >= by {
        return Err(SYNC_LATE.into());
    }
    let Ok(mut child) = command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else {
        return Ok(Git { ok: false, out: String::new() });
    };
    // what it says is read on a thread of its own, so the wait for it can end at the time given
    let mut pipe = child.stdout.take();
    let (said, heard) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut out = Vec::new();
        if let Some(p) = pipe.as_mut() {
            let _ = std::io::Read::read_to_end(p, &mut out);
        }
        let _ = said.send(out);
    });
    let late = |child: &mut std::process::Child| {
        let _ = child.kill();
        let _ = child.wait();
        Err(SYNC_LATE.to_string())
    };
    let Ok(out) = heard.recv_timeout(by.saturating_duration_since(Instant::now())) else { return late(&mut child) };
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(Git { ok: status.success(), out: String::from_utf8_lossy(&out).into_owned() }),
            Ok(None) if Instant::now() < by => std::thread::sleep(std::time::Duration::from_millis(1)),
            Ok(None) => return late(&mut child),
            Err(_) => return Ok(Git { ok: false, out: String::new() }),
        }
    }
}

struct ShelfRow {
    head: String,
    checked: i64,
    dirty: Vec<String>,
    notes: i64,
}

struct Plan {
    name: String,
    root: PathBuf,
    todo: Vec<String>,
    gone: Vec<String>,
    head: String,
    checked: i64,
    dirty: Vec<String>,
    row: Option<ShelfRow>,
}

pub struct Library {
    pub db: Connection,
    pub path: String,
    pub analyzer: String,
    /// The registered shelves, in the registry's order.
    pub shelves: Vec<(String, PathBuf)>,
    pub(crate) cache: std::cell::RefCell<HashMap<i64, Option<std::rc::Rc<crate::note::Note>>>>,
    pub(crate) vocab: std::cell::RefCell<HashMap<String, i64>>,
    pub(crate) total: std::cell::Cell<Option<i64>>,
    /// The notes that list a code in their header, by the code: read once, when a code's meaning is first asked.
    pub(crate) listed: std::cell::RefCell<Option<HashMap<String, Vec<i64>>>>,
    /// The Thai word cutter, set up when there are notes to work out and the index cuts Thai into words.
    cutter: Option<crate::thai::ThaiWords>,
    /// Whether this command's searches ask the meaning of a question too, when the person turned that on (find,
    /// context and eval do; a prompt hook does not).
    pub meaning: std::cell::Cell<bool>,
    /// The embedder, opened at the first question that needs it.
    pub(crate) model: std::cell::RefCell<Option<crate::vectors::Model>>,
    /// What the meaning search said of the notes of the last search, by note id.
    pub(crate) meant: std::cell::RefCell<HashMap<i64, crate::vectors::Meant>>,
    /// The notes of the last search the meaning search could not judge (no vectors of their current text) and the
    /// word search takes for answers.
    pub(crate) unjudged: std::cell::RefCell<std::collections::HashSet<i64>>,
    pub(crate) vectors_attached: std::cell::Cell<bool>,
    /// Cached packed vectors per scope key for warm in-process MCP sessions; cleared on sync/freshen.
    pub(crate) vec_cache: std::cell::RefCell<HashMap<String, Vec<(i64, usize, bool, Vec<u8>)>>>,
}

impl Library {
    /// The index, opened; built again from nothing when it is another jotjam's version or cannot be read.
    pub fn open() -> Res<Library> {
        let path = index_path();
        let db = match Self::connect_when_free(&path) {
            Ok(db) => {
                let version: Option<String> =
                    sql(db.query_row("select value from meta where key = 'version'", [], |r| r.get(0)).optional())?;
                if version.as_deref().is_some_and(|v| v != INDEX_VERSION) {
                    eprintln!("jotjam: the index is from another jotjam (version {}): building it again", version.unwrap());
                    drop(db);
                    remove(&path);
                    sql(Self::connect(&path))?
                } else {
                    db
                }
            }
            Err(e) if e.to_string().contains("locked") || e.to_string().contains("busy") => {
                return Err("the index is busy: another jotjam is writing it; try again".into());
            }
            Err(_) => {
                eprintln!("jotjam: the index could not be read: building it again");
                remove(&path);
                sql(Self::connect(&path))?
            }
        };
        let analyzer: Option<String> =
            sql(db.query_row("select value from meta where key = 'analyzer'", [], |r| r.get(0)).optional())?;
        Ok(Library {
            db,
            path,
            analyzer: analyzer.unwrap_or_else(|| ANALYZER.into()),
            shelves: shelves(),
            cache: Default::default(),
            vocab: Default::default(),
            total: Default::default(),
            listed: Default::default(),
            cutter: None,
            meaning: Default::default(),
            model: Default::default(),
            meant: Default::default(),
            unjudged: Default::default(),
            vectors_attached: Default::default(),
            vec_cache: Default::default(),
        })
    }

    /// Clear in-memory query caches (notes, df, codes, packed vectors) while keeping the loaded embedding model warm.
    pub fn clear_caches(&self) {
        self.cache.borrow_mut().clear();
        self.vocab.borrow_mut().clear();
        self.total.set(None);
        *self.listed.borrow_mut() = None;
        self.vec_cache.borrow_mut().clear();
        self.meant.borrow_mut().clear();
        self.unjudged.borrow_mut().clear();
    }

    /// The index, waited for while another program holds it (JOTJAM_INDEX_WAIT seconds, 30; each try also waits
    /// sqlite's own 2 s): a lock is no broken index. Past that, the lock's own error is the answer.
    fn connect_when_free(path: &str) -> rusqlite::Result<Connection> {
        let deadline = Instant::now() + std::time::Duration::from_secs(env_int("JOTJAM_INDEX_WAIT", 30).max(0) as u64);
        loop {
            match Self::connect(path) {
                Err(e) if (e.to_string().contains("locked") || e.to_string().contains("busy")) && Instant::now() < deadline => {
                    std::thread::sleep(std::time::Duration::from_millis(250));
                }
                done => return done,
            }
        }
    }

    fn connect(path: &str) -> rusqlite::Result<Connection> {
        let db = Connection::open(path)?;
        db.busy_timeout(std::time::Duration::from_secs(2))?;
        db.pragma_update(None, "journal_mode", "wal")?;
        db.pragma_update(None, "synchronous", "normal")?;
        // room to work in: a build of a big shelf writes a dozen indexes at once, and each wants its pages at hand
        db.pragma_update(None, "cache_size", -env_int("JOTJAM_CACHE_MB", 256) * 1024)?;
        db.pragma_update(None, "temp_store", "memory")?;
        db.execute_batch(SCHEMA)?;
        db.execute_batch(FTS)?;
        // only a new index writes here: a reader never waits for the write lock a syncing jotjam holds
        if db.query_row("select 1 from meta where key = 'version'", [], |_| Ok(())).optional()?.is_none() {
            db.execute("insert or ignore into meta values ('version', ?)", [INDEX_VERSION])?;
        }
        Ok(db)
    }

    fn setting(&self, key: &str) -> Res<Option<String>> {
        sql(self.db.query_row("select value from meta where key = ?", [key], |r| r.get(0)).optional())
    }

    fn set(&self, key: &str, value: &str) -> Res<()> {
        sql(self.db.execute("insert or replace into meta values (?, ?)", [key, value])).map(|_| ())
    }

    pub fn count(&self, shelf: &str) -> Res<i64> {
        sql(self.db.query_row("select count(*) from note where shelf = ?", [shelf], |r| r.get(0)))
    }

    /// The index of this run, in step with the shelves.
    pub fn ready() -> Res<Library> {
        let mut lib = Library::open()?;
        lib.sync(false)?;
        Ok(lib)
    }

    /// Bring the index in step with every registered shelf; `force` checks every file of every shelf. One jotjam
    /// updates the index at a time (a lock file beside it); another reads it as it is meanwhile.
    pub fn sync(&mut self, force: bool) -> Res<()> {
        let lock = if self.path != ":memory:" {
            let f = std::fs::OpenOptions::new().append(true).create(true).open(format!("{}.lock", self.path))
                .map_err(|e| format!("{}.lock: {e}", self.path))?;
            if f.try_lock().is_err() {
                eprintln!("jotjam: another jotjam is updating the index: reading it as it is");
                return Ok(());
            }
            Some(f)
        } else {
            None
        };
        sql(self.db.execute_batch("begin immediate"))?;
        let done = self.update(force);
        let ended = self.db.execute_batch(if done.is_ok() { "commit" } else { "rollback" });
        drop(lock);
        done.and(sql(ended))
    }

    fn update(&mut self, force: bool) -> Res<()> {
        let registered: Vec<(String, PathBuf)> = shelves();
        let resolved = |root: &Path| root.canonicalize().unwrap_or_else(|_| root.to_path_buf()).to_string_lossy().into_owned();
        let known: Vec<(String, String)> = {
            let mut st = sql(self.db.prepare("select name, root from shelf"))?;
            let rows = sql(st.query_map([], |r| Ok((r.get(0)?, r.get(1)?))))?;
            rows.flatten().collect()
        };
        for (name, root) in known {
            if registered.iter().find(|(n, _)| *n == name).map(|(_, r)| resolved(r)) != Some(root) {
                self.drop_shelf(&name)?;
            }
        }
        self.analyzer = self.analyzer_name()?;
        if version_of(&self.analyzer).is_none() {
            return Err(format!(
                "the index was built with {}, which this jotjam does not have: build it again with \
                 `jotjam index --rebuild`",
                self.analyzer
            ));
        }
        self.load_lexicon()?;
        let mut plans = Vec::new();
        for (name, root) in &registered {
            plans.push(self.plan_shelf(name, root, force)?);
        }
        // a first build of many notes: the rows first, their indexes after, in one sorted pass each (an index kept
        // row by row costs a random page for every row). A build that is stopped leaves them to the next open.
        let empty: bool = sql(self.db.query_row("select not exists (select 1 from note)", [], |r| r.get(0)))?;
        let bulk = empty && plans.iter().map(|p| p.todo.len()).sum::<usize>() >= BULK;
        if bulk {
            let names: Vec<String> = {
                let mut st = sql(self.db.prepare("select name from sqlite_master where type = 'index' and sql is not null"))?;
                let rows = sql(st.query_map([], |r| r.get(0)))?;
                rows.flatten().collect()
            };
            for name in names {
                sql(self.db.execute_batch(&format!("drop index if exists \"{name}\"")))?;
            }
            // and the search index gathers more terms in memory before it writes a segment (fewer merges)
            sql(self.db.execute("insert into fts(fts, rank) values ('hashsize', ?)", [env_int("JOTJAM_FTS_HASH_MB", 64) * 1024 * 1024]))?;
        }
        if self.analyzer == crate::thai::NAME && plans.iter().any(|p| !p.todo.is_empty()) {
            // the cutter's dictionary takes the library's own Thai words, those of the files about to be indexed
            // too, on whichever shelf (a glossary on general cuts the Thai of a note on org-a)
            let pending: Vec<PathBuf> = plans.iter().flat_map(|p| p.todo.iter().map(|rel| p.root.join(rel))).collect();
            self.cutter = Some(crate::thai::ThaiWords::new(&self.library_words(&pending)));
        }
        let changed_any = plans.iter().any(|p| !p.todo.is_empty() || !p.gone.is_empty());
        for plan in plans {
            self.apply(plan)?;
        }
        if changed_any {
            self.cache.borrow_mut().clear();
            self.vocab.borrow_mut().clear();
            self.total.set(None);
            self.listed.borrow_mut().take();
            self.vec_cache.borrow_mut().clear();
        }
        if bulk {
            eprintln!("jotjam: indexing: the tables' indexes");
            sql(self.db.execute_batch(SCHEMA))?;
            sql(self.db.execute("insert into fts(fts, rank) values ('hashsize', 1048576)", []))?;
        }
        Ok(())
    }

    /// The index's analyzer: chosen when it is first built, kept after; an index of an older version of it is
    /// emptied and built again.
    fn analyzer_name(&self) -> Res<String> {
        let (want, version) = wanted();
        // an index written while the program was called kb is this one's own: only the analyzer's name changed
        if let Some(old) = self.setting("analyzer")?.filter(|n| n == "kb" || n == "kb+nlpo3") {
            self.set("analyzer", &old.replacen("kb", "jotjam", 1))?;
        }
        let start = |this: &Library| -> Res<String> {
            this.set("analyzer_version", version)?;
            this.set("analyzer", want)?;
            Ok(want.into())
        };
        match self.setting("analyzer")? {
            None => start(self),
            Some(name) if version_of(&name).is_some() && self.setting("analyzer_version")?.as_deref() != version_of(&name) => {
                eprintln!("jotjam: {name} has changed since the index was built: building it again");
                for table in TABLES {
                    sql(self.db.execute(&format!("delete from {table}"), []))?;
                }
                sql(self.db.execute("delete from meta where key = 'lexicon'", []))?;
                start(self)
            }
            Some(name) => {
                if name != want {
                    eprintln!("jotjam: the index was built with {name}; `jotjam index --rebuild` builds it with {want}");
                }
                Ok(name)
            }
        }
    }

    /// Thai names, aliases and glossary words of the library (and of the files about to be indexed, which the
    /// index does not hold yet), for the word cutter's dictionary.
    fn library_words(&self, files: &[PathBuf]) -> Vec<String> {
        let mut found: BTreeSet<String> = BTreeSet::new();
        for q in ["select word from syn", "select name from name"] {
            if let Ok(mut st) = self.db.prepare(q) {
                if let Ok(rows) = st.query_map([], |r| r.get::<_, Option<String>>(0)) {
                    found.extend(rows.flatten().flatten());
                }
            }
        }
        for full in files {
            let Ok(raw) = std::fs::read(full) else { continue };
            let (meta, body) = base::parse(&String::from_utf8_lossy(&raw));
            found.insert(phrase(&meta.get("title").filter(|v| v.truthy()).map(|v| v.text()).unwrap_or_default()));
            found.extend(meta.list("aliases").iter().map(|a| phrase(a)));
            let glossary = meta.list("tags").iter().any(|t| t.to_lowercase() == "glossary")
                || full.file_stem().is_some_and(|s| s == "glossary");
            if glossary {
                found.extend(glossary_entries(&body).0.iter().flat_map(|(g, _)| g.iter().map(|x| phrase(x))));
            }
        }
        found.into_iter().filter(|w| base::has_thai(w)).collect()
    }

    /// The common lexicon (library/lexicon.md as built in, or the file JOTJAM_LEXICON names; `off` leaves it out) as
    /// groups and blocks of note 0, loaded again only when its text changes.
    fn load_lexicon(&self) -> Res<()> {
        let at = crate::base::env("JOTJAM_LEXICON").unwrap_or_default();
        let text = match at.as_str() {
            "off" => String::new(),
            "" => LEXICON.to_string(),
            file => std::fs::read_to_string(base::expand_user(file)).unwrap_or_default(),
        };
        let stamp: String = Sha1::digest(text.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
        if self.setting("lexicon")?.as_deref() == Some(stamp.as_str()) {
            return Ok(());
        }
        for table in ["syn", "block", "define"] {
            sql(self.db.execute(&format!("delete from {table} where id = 0"), []))?;
        }
        let (groups, blocks) = glossary_entries(&text);
        let mut syn = sql(self.db.prepare_cached("insert into syn values (?, ?, ?, ?, ?, ?)"))?;
        let mut define = sql(self.db.prepare_cached("insert into define values (?, ?, ?, ?, ?)"))?;
        for (k, (g, meaning)) in groups.iter().enumerate() {
            let grp = -(k as i64 + 1);
            let mut ws: Vec<String> = Vec::new();
            for w in g.iter().map(|x| phrase(x)) {
                if !ws.contains(&w) && w.chars().count() >= 2 && !terms(&w).is_empty() {
                    ws.push(w);
                }
            }
            for w in &ws {
                sql(syn.execute(params![grp, w, terms(w)[0], 0, "", "lexicon"]))?;
            }
            if !ws.is_empty() && !meaning.is_empty() {
                sql(define.execute(params![grp, ws[0], meaning, "", 0]))?;
            }
        }
        let mut block = sql(self.db.prepare_cached("insert into block values (?, ?, 0)"))?;
        for (a, b) in &blocks {
            let (a, b) = (phrase(a), phrase(b));
            sql(block.execute(params![a, b]))?;
            sql(block.execute(params![b, a]))?;
        }
        self.set("lexicon", &stamp)
    }

    fn drop_shelf(&self, name: &str) -> Res<()> {
        let ids: Vec<i64> = {
            let mut st = sql(self.db.prepare("select id from note where shelf = ?"))?;
            let rows = sql(st.query_map([name], |r| r.get(0)))?;
            rows.flatten().collect()
        };
        for i in ids {
            self.forget(i)?;
        }
        sql(self.db.execute("delete from shelf where name = ?", [name])).map(|_| ())
    }

    fn racy(&self, name: &str) -> Res<Vec<String>> {
        let mut st = sql(self.db.prepare_cached("select rel from note where shelf = ? and mtime >= indexed - 2000000000"))?;
        let rows = sql(st.query_map([name], |r| r.get(0)))?;
        Ok(rows.flatten().collect())
    }

    /// What of a shelf to index again and what is gone: by `git diff` from the commit last seen and `git status`
    /// for what is not committed, or every file's stat when git cannot say (a new shelf, a forced check, a folder
    /// that is no repo of its own).
    fn plan_shelf(&self, name: &str, root: &Path, force: bool) -> Res<Plan> {
        let row: Option<ShelfRow> = sql(self
            .db
            .query_row("select head, checked, dirty, notes from shelf where name = ?", [name], |r| {
                let dirty: Option<String> = r.get(2)?;
                Ok(ShelfRow {
                    head: r.get::<_, Option<String>>(0)?.unwrap_or_default(),
                    checked: r.get::<_, Option<i64>>(1)?.unwrap_or(0),
                    dirty: serde_json::from_str(dirty.as_deref().unwrap_or("[]")).unwrap_or_default(),
                    notes: r.get::<_, Option<i64>>(3)?.unwrap_or(0),
                })
            })
            .optional())?;
        let now = now_ns();
        let fresh = env_int("JOTJAM_FRESH", 60) * 1_000_000_000;
        // one call for both: the top line, then HEAD's sha (nothing on a repo with no commit yet)
        let top = git(root, &["rev-parse", "--show-toplevel", "--verify", "-q", "HEAD"])?;
        let lines: Vec<&str> = py::splitlines(&top.out);
        let own = top.ok
            && !lines.is_empty()
            && Path::new(lines[0]).canonicalize().ok().is_some_and(|t| Some(t) == root.canonicalize().ok());
        let head = if own && lines.len() == 2 { py::strip(lines[1]).to_string() } else { String::new() };
        let every_file = force || row.is_none() || !own;
        if !every_file {
            let r = row.as_ref().unwrap();
            let mut paths: BTreeSet<String> = self.racy(name)?.into_iter().chain(r.dirty.iter().cloned()).collect();
            let mut by_git = true;
            if !head.is_empty() && !r.head.is_empty() && head != r.head {
                let diff = git(root, &["diff", "--name-only", "-z", "--no-renames", &r.head, &head, "--"])?;
                by_git = diff.ok;
                paths.extend(diff.out.split('\0').filter(|p| !p.is_empty()).map(str::to_string));
            } else if head != r.head {
                by_git = false;
            }
            if by_git {
                let (mut dirty, mut checked) = (r.dirty.clone(), r.checked);
                if r.notes < BIG_SHELF || now - r.checked >= fresh {
                    let status = git(root, &["status", "--porcelain=v1", "-z", "-uall", "--no-renames"])?;
                    if status.ok {
                        dirty = status.out.split('\0').filter(|p| p.len() > 3).map(|p| p[3..].to_string()).collect();
                        paths.extend(dirty.iter().cloned());
                        checked = now;
                    }
                }
                let (mut todo, mut gone) = (Vec::new(), Vec::new());
                let mut old = sql(self.db.prepare_cached("select mtime, size, ino, indexed from note where shelf = ? and rel = ?"))?;
                for rel in paths.into_iter().filter(|p| is_note_rel(p)) {
                    let full = root.join(&rel);
                    match base::lstat(&full) {
                        Some((st, true)) if note_path(root, &full) => {
                            let was: Option<(Stat, i64)> = sql(old
                                .query_row(params![name, rel], |r| {
                                    Ok((Stat { mtime: r.get(0)?, size: r.get(1)?, ino: r.get(2)? }, r.get(3)?))
                                })
                                .optional())?;
                            if changed(was, st) {
                                todo.push(rel);
                            }
                        }
                        _ => gone.push(rel),
                    }
                }
                return Ok(Plan { name: name.into(), root: root.into(), todo, gone, head, checked, dirty, row });
            }
        }
        // every file: a new shelf, a forced check, or a shelf git cannot tell us about
        let (todo, gone) = match &row {
            Some(r) if !own && !force && r.notes >= BIG_SHELF && now - r.checked < fresh => (self.racy(name)?, Vec::new()),
            _ => {
                let known: HashMap<String, (Stat, i64)> = {
                    let mut st = sql(self.db.prepare("select rel, mtime, size, ino, indexed from note where shelf = ?"))?;
                    let rows = sql(st.query_map([name], |r| {
                        Ok((r.get(0)?, (Stat { mtime: r.get(1)?, size: r.get(2)?, ino: r.get(3)? }, r.get(4)?)))
                    }))?;
                    rows.flatten().collect()
                };
                let found = walk(root);
                let todo = found.iter().filter(|(rel, st)| changed(known.get(rel).copied(), *st)).map(|(rel, _)| rel.clone()).collect();
                let here: std::collections::HashSet<&str> = found.iter().map(|(rel, _)| rel.as_str()).collect();
                let mut gone: Vec<String> = known.keys().filter(|rel| !here.contains(rel.as_str())).cloned().collect();
                gone.sort();
                (todo, gone)
            }
        };
        Ok(Plan { name: name.into(), root: root.into(), todo, gone, head, checked: now, dirty: Vec::new(), row })
    }

    fn apply(&self, plan: Plan) -> Res<()> {
        for rel in &plan.gone {
            let id: Option<i64> = sql(self
                .db
                .query_row("select id from note where shelf = ? and rel = ?", params![plan.name, rel], |r| r.get(0))
                .optional())?;
            if let Some(i) = id {
                self.forget(i)?;
            }
        }
        self.index_files(&plan.name, &plan.root, &plan.todo)?;
        let count = match &plan.row {
            Some(r) if plan.todo.is_empty() && plan.gone.is_empty() => r.notes,
            _ => self.count(&plan.name)?,
        };
        let root = plan.root.canonicalize().unwrap_or(plan.root.clone()).to_string_lossy().into_owned();
        let mut dirty = plan.dirty.clone();
        dirty.sort();
        dirty.dedup();
        sql(self.db.execute(
            "insert or replace into shelf values (?, ?, ?, ?, ?, ?)",
            params![plan.name, root, plan.head, plan.checked, py::json_list(&dirty, true), count],
        ))
        .map(|_| ())
    }

    /// Work out each file, many at once, and store them in the order of their paths.
    fn index_files(&self, name: &str, root: &Path, rels: &[String]) -> Res<()> {
        if rels.is_empty() {
            return Ok(());
        }
        let known: HashMap<String, String> = {
            let mut st = sql(self.db.prepare("select rel, hash from note where shelf = ?"))?;
            let rows = sql(st.query_map([name], |r| Ok((r.get(0)?, r.get::<_, Option<String>>(1)?.unwrap_or_default()))))?;
            rows.flatten().collect()
        };
        let cutter = self.cutter.as_ref();
        let mut done = 0;
        for part in rels.chunks(BATCH) {
            let worked: Vec<Outcome> =
                part.par_iter().map(|rel| analyze(rel, &root.join(rel), known.get(rel).map(String::as_str), cutter)).collect();
            for (rel, outcome) in part.iter().zip(worked) {
                self.store(name, rel, outcome)?;
            }
            done += part.len();
            if done % BATCH == 0 {
                // a long build keeps what it has done if it is stopped
                sql(self.db.execute_batch("commit; begin immediate"))?;
                eprintln!("jotjam: indexing {name}: {done}/{}", rels.len());
            }
        }
        Ok(())
    }

    fn store(&self, name: &str, rel: &str, outcome: Outcome) -> Res<()> {
        let old: Option<(i64, Option<String>)> = sql(self
            .db
            .prepare_cached("select id, hash from note where shelf = ? and rel = ?")
            .and_then(|mut st| st.query_row(params![name, rel], |r| Ok((r.get(0)?, r.get(1)?))).optional()))?;
        let now = now_ns();
        let d: Box<Analysis> = match (outcome, &old) {
            (Outcome::Unread, _) => return Ok(()),
            (Outcome::Same(st), Some((id, _))) => return self.touch(*id, st, now),
            (Outcome::Same(_), None) => return Ok(()),
            (Outcome::New(d), Some((id, Some(hash)))) if *hash == d.hash => return self.touch(*id, d.stat, now),
            (Outcome::New(d), _) => d,
        };
        if let Some((id, _)) = old {
            self.forget(id)?;
        }
        let db = &self.db;
        sql(db.prepare_cached(
            "insert into note(shelf, rel, relkey, title, meta, names, tags, links, dates, top, mtime, size, ino, hash, \
             indexed) values (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .and_then(|mut st| {
            st.execute(params![
                name, rel, py::remove_suffix(&rel.to_lowercase(), ".md"), d.title, d.meta,
                py::json_list(&d.names, false), py::json_list(&d.tags, false), py::json_list(&d.links, false),
                py::json_list(&d.dates, true), d.top, d.stat.mtime, d.stat.size, d.stat.ino, d.hash, now
            ])
        }))?;
        let i = db.last_insert_rowid();
        let run = |q: &str, p: &[&dyn rusqlite::ToSql]| sql(db.prepare_cached(q).and_then(|mut st| st.execute(p))).map(|_| ());
        run("insert into fts(rowid, names, tags, body, words) values (?, ?, ?, ?, ?)", params![i, d.fts[0], d.fts[1], d.fts[2], d.fts[3]])?;
        for w in &d.thai {
            run("insert or ignore into thai values (?)", params![w])?;
        }
        for n in &d.names {
            run("insert into name values (?, ?)", params![n, i])?;
        }
        for link in &d.links {
            let key = py::remove_suffix(&py::strip(link).to_lowercase(), ".md").to_string();
            run("insert into link values (?, ?, ?)", params![i, "", key])?;
            if let Some((head, rest)) = key.split_once(':') {
                if is_shelf_name(head) {
                    run("insert into link values (?, ?, ?)", params![i, head, py::remove_suffix(py::strip(rest), ".md")])?;
                }
            }
        }
        for e in &d.edges {
            let key = py::remove_suffix(&py::strip(&e.target).to_lowercase(), ".md").to_string();
            run("insert into edge values (?, ?, ?, ?, ?)", params![i, "", key, e.rel, e.section as i64])?;
            if let Some((head, rest)) = key.split_once(':') {
                if is_shelf_name(head) {
                    run("insert into edge values (?, ?, ?, ?, ?)",
                        params![i, head, py::remove_suffix(py::strip(rest), ".md"), e.rel, e.section as i64])?;
                }
            }
        }
        for s in &d.sources {
            run("insert into source values (?, ?)", params![s, i])?;
        }
        for (date, source, first) in &d.sections {
            run("insert into section values (?, ?, ?, ?)", params![i, date, source, first])?;
        }
        let (on_shelf, in_folder) = (scope_of(name, None), scope_of(name, Some(rel)));
        for (k, g) in d.groups.iter().enumerate() {
            let (grp, scope) = (i * 1000 + k as i64, if g.alias { &on_shelf } else { &in_folder });
            for w in &g.words {
                run("insert into syn values (?, ?, ?, ?, ?, ?)",
                    params![grp, w, terms(w)[0], i, scope, if g.alias { "alias" } else { "glossary" }])?;
            }
            if !g.meaning.is_empty() {
                run("insert into define values (?, ?, ?, ?, ?)", params![grp, g.words[0], g.meaning, scope, i])?;
            }
        }
        for (a, b, kind) in &d.pairs {
            let (ta, tb) = (terms(a), terms(b));
            if !ta.is_empty() && !tb.is_empty() {
                run("insert into pair values (?, ?, ?, ?, ?, ?)", params![a, b, kind, ta[0], i, on_shelf])?;
                run("insert into pair values (?, ?, ?, ?, ?, ?)", params![b, a, kind, tb[0], i, on_shelf])?;
            }
        }
        for (a, b) in &d.blocks {
            run("insert into block values (?, ?, ?)", params![a, b, i])?;
            run("insert into block values (?, ?, ?)", params![b, a, i])?;
        }
        for v in &d.refs {
            run("insert into derived values (?, ?, ?, ?)", params![i, "ref", REF_VERSION, v])?;
        }
        for v in &d.code_files {
            run("insert into derived values (?, ?, ?, ?)", params![i, "code_file", CODE_VERSION, v])?;
        }
        for v in &d.symbols {
            run("insert into derived values (?, ?, ?, ?)", params![i, "symbol", CODE_VERSION, v])?;
        }
        Ok(())
    }

    fn touch(&self, id: i64, st: Stat, now: i64) -> Res<()> {
        sql(self.db.execute(
            "update note set mtime = ?, size = ?, ino = ?, indexed = ? where id = ?",
            params![st.mtime, st.size, st.ino, now, id],
        ))
        .map(|_| ())
    }

    fn forget(&self, i: i64) -> Res<()> {
        sql(self.db.execute("delete from fts where rowid = ?", [i]))?;
        for (table, key) in [("note", "id"), ("name", "id"), ("link", "src"), ("edge", "src"), ("source", "id"),
            ("section", "id"), ("syn", "id"), ("derived", "id"), ("pair", "id"), ("block", "id"), ("define", "id")] {
            sql(self.db.prepare_cached(&format!("delete from {table} where {key} = ?")).and_then(|mut st| st.execute([i])))?;
        }
        Ok(())
    }
}

/// A file is indexed again when its stat moved, or when it changed within 2 s of being indexed (git's racy-clean
/// rule: its stat may not show a second change).
fn changed(old: Option<(Stat, i64)>, st: Stat) -> bool {
    match old {
        None => true,
        Some((was, indexed)) => was != st || was.mtime >= indexed - 2_000_000_000,
    }
}

pub fn remove(path: &str) {
    for suffix in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{path}{suffix}"));
    }
}
