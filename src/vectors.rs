//! The meaning search, which a person turns on (`jotjam vectors on`): each section of each note becomes a vector of
//! its meaning (src/embed.rs, bge-m3 on this machine), kept in `vectors.sqlite` beside the index, and a question
//! finds the notes whose sections lie nearest to it, in Thai or English alike, whatever words either uses.
//!
//! The vectors are a cache, as the index is, but a dear one (a passage takes a fraction of a second to embed), so
//! they live in a file of their own that `jotjam index --rebuild` leaves alone, keyed by what they were made from:
//! a passage's text by its hash, and a note's passages by the content hash the index keeps for it. A note that
//! changed is not found by meaning until `jotjam vectors build` embeds it again; its words still find it.
//!
//! How the two searches are joined was measured (36 notes, 72 questions in both languages): the notes the meaning
//! search puts above a floor of similarity, best first, then the rest of the word search. A note named exactly by
//! the question stays first. Below the floor the meaning search adds nothing, so a question the library cannot
//! answer finds no more than the words find.

use crate::base;
use crate::context::ANSWER_LEAST;
use crate::embed;
use crate::index::{index_path, Library, Res};
use crate::note::Note;
use crate::py;
use crate::search::{scope_sql, Where};
use regex::Regex;
use rusqlite::types::Value;
use rusqlite::{params, Connection, OptionalExtension};
use sha1::{Digest, Sha1};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::LazyLock;
use std::time::Instant;

/// A passage is cut to at most about this many characters (at a paragraph, else a line), so that it fits the
/// model's 512 tokens: Thai and English run 3–4 characters a token.
pub const PASSAGE_CHARS: usize = 1_500;
/// How passages are made from a note; a store made another way is emptied.
const PASSAGES_VERSION: &str = "1";
/// The similarity a passage must reach to answer, for bge-m3: on the measured set every question the library could
/// not answer stayed below 0.49, and 58 of the 60 right answers were above it.
const BGE_FLOOR: f64 = 0.49;
/// The toy embedder's (`JOTJAM_EMBEDDER=toy`, for tests): words in common.
const TOY_FLOOR: f64 = 0.3;
const TOY_DIMS: usize = 256;
const BGE_MARGIN: f64 = 0.05;
/// The similarity a question a note says it answers must reach: two questions lie nearer each other than a
/// question and a passage, whatever they ask (measured: of questions the library could not answer, nine in ten
/// stayed under 0.64 of every stored question; the right note's stored question was at 0.76 at the median).
const BGE_ASKED_FLOOR: f64 = 0.70;
/// A note that lists its questions answers when one of them is this near the question asked, or its text this
/// near (measured on 93 questions with an answer and 25 without: 20 of the 25 fall under both, 5 of the 93).
const BGE_ASKED_SURE: f64 = 0.64;
const BGE_SURE: f64 = 0.55;
const TOY_ASKED_SURE: f64 = 0.6;
const TOY_SURE: f64 = 0.5;
/// The parts of a section that are its questions start here (`piece.part`).
const QUESTION_PART: usize = 10_000;
const TOY_MARGIN: f64 = 0.2;
/// Passages embedded at once, and written to the store at once: a build cut short keeps what it did.
const BUILD_BATCH: usize = 64;

const SCHEMA: &str = "
create table if not exists meta(key text primary key, value text);
create table if not exists piece(shelf text, rel text, hash text, k integer, part integer, passage text);
create index if not exists piece_note on piece(shelf, rel, hash);
create index if not exists piece_passage on piece(passage);
create table if not exists vec(passage text primary key, v blob);
";

/// What turns text into vectors: bge-m3, or for tests a toy that needs no model (each word, hashed).
pub enum Model {
    Bge(Box<embed::Embedder>),
    Toy,
}

fn toy() -> bool {
    base::env("JOTJAM_EMBEDDER").as_deref() == Ok("toy")
}

/// Where the model is kept: $JOTJAM_MODEL_DIR, else jotjam's data folder (~/.local/share/jotjam/models/bge-m3).
pub fn model_dir() -> PathBuf {
    if let Ok(dir) = base::env("JOTJAM_MODEL_DIR") {
        if !dir.is_empty() {
            return PathBuf::from(dir);
        }
    }
    let data = match std::env::var_os("XDG_DATA_HOME") {
        Some(x) if !x.is_empty() => PathBuf::from(x),
        _ => base::home().join(".local").join("share"),
    };
    data.join("jotjam").join("models").join("bge-m3")
}

impl Model {
    /// The model this jotjam embeds with, and how it cuts passages: a store made by another is emptied.
    pub fn name() -> String {
        if toy() {
            format!("toy/{TOY_DIMS} passages/{PASSAGES_VERSION}")
        } else {
            format!("{}@{} passages/{PASSAGES_VERSION}", embed::REPO, embed::REVISION)
        }
    }

    pub fn label() -> &'static str {
        if toy() { "toy" } else { "bge-m3" }
    }

    /// Whether the model is here to open.
    pub fn is_here() -> bool {
        toy() || embed::is_fetched(&model_dir())
    }

    pub fn open() -> Res<Model> {
        if toy() {
            return Ok(Model::Toy);
        }
        embed::Embedder::open(&model_dir()).map(|e| Model::Bge(Box::new(e)))
    }

    /// The similarity a passage must reach to answer a question: JOTJAM_VECTOR_FLOOR, else the model's own.
    pub fn floor() -> f64 {
        base::env("JOTJAM_VECTOR_FLOOR")
            .ok()
            .and_then(|v| py::strip(&v).parse::<f64>().ok())
            .filter(|f| f.is_finite())
            .unwrap_or(if toy() { TOY_FLOOR } else { BGE_FLOOR })
    }

    /// How far below the nearest note a note found by meaning may be and still answer in a context
    /// (JOTJAM_VECTOR_MARGIN, else the model's own).
    pub fn margin() -> f64 {
        base::env("JOTJAM_VECTOR_MARGIN")
            .ok()
            .and_then(|v| py::strip(&v).parse::<f64>().ok())
            .filter(|f| f.is_finite() && *f >= 0.0)
            .unwrap_or(if toy() { TOY_MARGIN } else { BGE_MARGIN })
    }

    pub fn embed(&self, texts: &[&str]) -> Res<Vec<Vec<f32>>> {
        match self {
            Model::Bge(e) => e.embed(texts),
            Model::Toy => Ok(texts.iter().map(|t| toy_vector(t)).collect()),
        }
    }
}

/// The toy's vector: each of the text's terms (as the index stems them) counted in one of 256 places by its hash,
/// then made unit length. Texts with words in common lie near; nothing else does.
fn toy_vector(text: &str) -> Vec<f32> {
    let mut v = vec![0f32; TOY_DIMS];
    for term in crate::text::terms(&crate::text::lower_str(text)) {
        let h = Sha1::digest(term.as_bytes());
        v[u16::from_le_bytes([h[0], h[1]]) as usize % TOY_DIMS] += 1.0;
    }
    unit(v)
}

fn unit(mut v: Vec<f32>) -> Vec<f32> {
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if n > 0.0 {
        v.iter_mut().for_each(|x| *x /= n);
    }
    v
}

/// A vector as it is stored: its largest magnitude as an f32, then each number as a signed byte of that scale.
/// A quarter of the room of f32s; the similarities it gives differ from the exact ones in the third decimal at most.
pub fn pack(v: &[f32]) -> Vec<u8> {
    let most = v.iter().fold(0f32, |m, x| m.max(x.abs()));
    let scale = if most > 0.0 { most / 127.0 } else { 1.0 };
    let mut out = Vec::with_capacity(4 + v.len());
    out.extend_from_slice(&scale.to_le_bytes());
    out.extend(v.iter().map(|x| (x / scale).round().clamp(-127.0, 127.0) as i8 as u8));
    out
}

/// The dot product of a query (unit length, f32) with a stored vector; None when their lengths differ.
pub fn dot(q: &[f32], packed: &[u8]) -> Option<f32> {
    if packed.len() != q.len() + 4 {
        return None;
    }
    let scale = f32::from_le_bytes(packed[..4].try_into().ok()?);
    let sum: f32 = q.iter().zip(&packed[4..]).map(|(a, b)| a * (*b as i8) as f32).sum();
    Some(sum * scale)
}

/// The passages of a note, as they are embedded: (its section's place in `Note::sections`, the part of the section,
/// the text). Each starts with the note's title and the section's heading, so a passage says what it is about.
pub fn passages(n: &Note) -> Vec<(usize, usize, String)> {
    let mut out = Vec::new();
    for (k, sec) in n.sections().iter().enumerate() {
        let text = py::strip(&sec.text);
        if text.is_empty() && k > 0 {
            continue;   // a heading alone
        }
        let mut head = n.title.clone();
        if !sec.heading.is_empty() && sec.heading != n.title {
            head = format!("{head}\n{}", sec.heading);
        }
        let pieces = cut(text, PASSAGE_CHARS);
        for (part, piece) in pieces.into_iter().enumerate() {
            out.push((k, part, format!("{head}\n{piece}")));
        }
        // a question the note says it answers is a passage of its own, bare: a question asked is nearest a question
        if ANSWERS_HEADING.is_match(&sec.heading) {
            for (i, q) in answered(text).into_iter().enumerate() {
                out.push((k, QUESTION_PART + i, q));
            }
        }
    }
    out
}

/// The heading of a note's list of the questions it answers.
static ANSWERS_HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(?:ตอบคำถาม|questions answered)$").unwrap());

/// The questions of such a list: of each `- question → answer` line (or `=>`; not a line set in under another, and
/// not inside a fenced code block), the question.
pub fn answered(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut fence: Option<char> = None;
    for line in text.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            let mark = trimmed.chars().next().unwrap();
            fence = match fence {
                Some(f) if f == mark => None,
                Some(f) => Some(f),
                None => Some(mark),
            };
            continue;
        }
        if fence.is_some() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("- ") {
            if let Some(at) = rest.find('→').into_iter().chain(rest.find("=>")).min() {
                let q = py::strip(&rest[..at]);
                if !q.is_empty() {
                    out.push(q.to_string());
                }
            }
        }
    }
    out
}

/// Text in pieces of at most about `most` characters: whole paragraphs where they fit, else whole lines, else cut.
fn cut(text: &str, most: usize) -> Vec<String> {
    if text.chars().count() <= most {
        return vec![text.to_string()];
    }
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let put = |cur: &mut String, piece: &str, sep: &str, out: &mut Vec<String>| {
        if !cur.is_empty() && cur.chars().count() + sep.len() + piece.chars().count() > most {
            out.push(std::mem::take(cur));
        }
        if !cur.is_empty() {
            cur.push_str(sep);
        }
        cur.push_str(piece);
    };
    for para in text.split("\n\n").filter(|p| !py::strip(p).is_empty()) {
        if para.chars().count() <= most {
            put(&mut cur, para, "\n\n", &mut out);
            continue;
        }
        for line in para.split('\n') {
            let chars: Vec<char> = line.chars().collect();
            for piece in chars.chunks(most) {
                put(&mut cur, &piece.iter().collect::<String>(), "\n", &mut out);
            }
        }
    }
    if !py::strip(&cur).is_empty() {
        out.push(cur);
    }
    out
}

fn passage_key(text: &str) -> String {
    Sha1::digest(text.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

fn sql<T>(r: rusqlite::Result<T>) -> Res<T> {
    r.map_err(|e| format!("the vectors: {e}"))
}

/// Where the vectors are kept: beside the index (None when the index lives in memory, JOTJAM_CACHE=off).
pub fn store_path() -> Option<PathBuf> {
    let index = index_path();
    if index == ":memory:" {
        return None;
    }
    Some(Path::new(&index).with_file_name("vectors.sqlite"))
}

/// The file of vectors.
pub struct Store {
    pub db: Connection,
    pub path: PathBuf,
}

impl Store {
    /// The store, made when missing; emptied when it was made by another model or another way of cutting passages.
    pub fn open() -> Res<Store> {
        let path = store_path().ok_or("the index is kept in memory (JOTJAM_CACHE=off): there is nowhere to keep vectors")?;
        let db = sql(Connection::open(&path))?;
        sql(db.busy_timeout(std::time::Duration::from_secs(5)))?;
        sql(db.pragma_update(None, "journal_mode", "wal"))?;
        sql(db.pragma_update(None, "synchronous", "normal"))?;
        sql(db.execute_batch(SCHEMA))?;
        let store = Store { db, path };
        let model = Model::name();
        if store.get("model")?.is_some_and(|m| m != model) {
            eprintln!("jotjam: the vectors were made by another model or version: starting them again");
            sql(store.db.execute_batch("delete from piece; delete from vec;"))?;
        }
        store.set("model", &model)?;
        Ok(store)
    }

    pub fn get(&self, key: &str) -> Res<Option<String>> {
        sql(self.db.query_row("select value from meta where key = ?", [key], |r| r.get(0)).optional())
    }

    pub fn set(&self, key: &str, value: &str) -> Res<()> {
        sql(self.db.execute("insert or replace into meta values (?, ?)", [key, value])).map(|_| ())
    }
}

/// Whether a search may ask the meaning of a question: the person turned it on, this process did not turn it off
/// (JOTJAM_VECTORS=off), its store is the current model's, and the model is here.
pub fn turned_on() -> bool {
    if base::env("JOTJAM_VECTORS").as_deref() == Ok("off") {
        return false;
    }
    let Some(path) = store_path().filter(|p| p.is_file()) else { return false };
    let Ok(db) = Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY) else { return false };
    let said = |key: &str| -> Option<String> {
        db.query_row("select value from meta where key = ?", [key], |r| r.get(0)).optional().ok().flatten()
    };
    said("on").as_deref() == Some("1") && said("model") == Some(Model::name()) && Model::is_here()
}

thread_local! {
    /// The questions embedded in this run, by their text: a context searches again for what eval searched.
    static QUERIES: std::cell::RefCell<HashMap<String, Vec<f32>>> = Default::default();
}

/// What the meaning search found for one note: its best similarity, and each section's best (by its place in
/// `Note::sections`).
#[derive(Clone, Debug, Default)]
pub struct Meant {
    pub best: f64,
    /// Its nearest passage of text, and its nearest question of those it says it answers (None: it lists none).
    pub body: f64,
    pub asked: Option<f64>,
    pub sections: HashMap<usize, f64>,
}

impl Meant {
    /// Whether the note is only near the question: it lists the questions it answers and none is this one, and
    /// its text is no nearer than text on the subject gets. A note with no such list is not judged this way.
    pub fn unsure(&self) -> bool {
        let (text, question) = if toy() { (TOY_SURE, TOY_ASKED_SURE) } else { (BGE_SURE, BGE_ASKED_SURE) };
        self.body < text && self.asked.is_some_and(|a| a < question)
    }

    /// Combines another sub-query's similarities for the same note, keeping the strongest match overall and per section.
    pub fn merge(&mut self, other: &Meant) {
        self.best = self.best.max(other.best);
        self.body = self.body.max(other.body);
        if let Some(a) = other.asked {
            self.asked = Some(self.asked.map_or(a, |prev| prev.max(a)));
        }
        for (&k, &sim) in &other.sections {
            let entry = self.sections.entry(k).or_insert(f64::MIN);
            *entry = entry.max(sim);
        }
    }
}

impl Library {
    /// Reads the store beside the index through this index's connection, once.
    fn attach_vectors(&self) -> bool {
        if self.vectors_attached.get() {
            return true;
        }
        let Some(path) = store_path().filter(|p| p.is_file()) else { return false };
        let ok = self.db.execute("attach database ? as vec", [path.to_string_lossy()]).is_ok();
        self.vectors_attached.set(ok);
        ok
    }

    /// The notes in a scope whose current text has vectors: (note id, section place, whether the passage is a
    /// question the note says it answers, the packed vector).
    fn stored_vectors(&self, at: &Where) -> Vec<(i64, usize, bool, Vec<u8>)> {
        if !self.attach_vectors() {
            return Vec::new();
        }
        let (sql, mut args) = scope_sql(at, "note.");
        let shelf = match at {
            Some((shelf, _)) => {
                args.insert(0, Value::Text(shelf.clone()));
                " where note.shelf = ?"
            }
            None => " where 1",
        };
        self.rows(
            &format!("select note.id, p.k, p.part, v.v from note join vec.piece p on p.shelf = note.shelf and p.rel = note.rel \
                      and p.hash = note.hash join vec.vec v on v.passage = p.passage{shelf}{sql}"),
            &args,
            |r| Ok((r.get(0)?, r.get::<_, i64>(1)? as usize, r.get::<_, i64>(2)? >= QUESTION_PART as i64, r.get(3)?)),
        )
    }

    /// The notes of a scope whose current text has no vectors, the last indexed first.
    fn missing_vectors(&self, at: &Where, most: i64) -> Vec<i64> {
        let (sql, mut args) = scope_sql(at, "note.");
        let shelf = match at {
            Some((shelf, _)) => {
                args.insert(0, Value::Text(shelf.clone()));
                " and note.shelf = ?"
            }
            None => "",
        };
        args.push(Value::Integer(most));
        self.ids(
            &format!("select note.id from note where not exists (select 1 from vec.piece p where p.shelf = note.shelf \
                      and p.rel = note.rel and p.hash = note.hash){shelf}{sql} order by note.indexed desc limit ?"),
            &args,
        )
    }

    pub(crate) fn has_vectors(&self, at: &Where) -> bool {
        if !self.attach_vectors() {
            return false;
        }
        let (sql, mut args) = scope_sql(at, "note.");
        let shelf = match at {
            Some((shelf, _)) => {
                args.insert(0, Value::Text(shelf.clone()));
                " and note.shelf = ?"
            }
            None => "",
        };
        self.has(&format!("select 1 from note join vec.piece p on p.shelf = note.shelf and p.rel = note.rel and \
                           p.hash = note.hash where p.k >= 0{shelf}{sql} limit 1"), &args)
    }

    /// Embeds what it can of these notes in fresh_s(), unless a build is running; what it could not waits.
    fn freshen(&self, ids: &[i64]) {
        let Some(path) = store_path() else { return };
        let Ok(lock) = std::fs::OpenOptions::new().append(true).create(true).open(format!("{}.lock", path.display())) else { return };
        if lock.try_lock().is_err() {
            return;
        }
        let Ok(store) = Store::open() else { return };
        let model = self.model.borrow();
        let Some(model) = model.as_ref() else { return };
        let deadline = Instant::now() + std::time::Duration::from_secs_f64(fresh_s().clamp(0.0, 3600.0));
        if let Err(e) = embed_notes(self, &store, model, ids, Some(deadline)) {
            eprintln!("jotjam: could not embed the notes that changed: {e}");
        }
    }

    /// The notes of the scope by the meaning of the question: those with a passage at or above the floor, the
    /// nearest first. None when the meaning search is off or cannot run (it says why, once, on stderr).
    pub fn meaning(&self, question: &str, at: &Where) -> Option<Vec<(i64, Meant)>> {
        if !self.meaning.get() || !turned_on() || !self.attach_vectors() {
            return None;
        }
        // a few notes written since are embedded now; many (a build cut short, a shelf just added) wait for a build
        let missing = if fresh_s() > 0.0 { self.missing_vectors(at, FRESH_NOTES + 1) } else { Vec::new() };
        let missing = if missing.len() as i64 > FRESH_NOTES { Vec::new() } else { missing };
        if missing.is_empty() && !self.has_vectors(at) {
            return None;
        }
        let q = {
            let mut model = self.model.borrow_mut();
            if model.is_none() {
                match Model::open() {
                    Ok(m) => *model = Some(m),
                    Err(e) => {
                        eprintln!("jotjam: the meaning search cannot run: {e}");
                        self.meaning.set(false);
                        return None;
                    }
                }
            }
            let known = QUERIES.with(|q| q.borrow().get(question).cloned());
            match known.map(|v| Ok(vec![v])).unwrap_or_else(|| model.as_ref().map_or(Ok(Vec::new()), |m| m.embed(&[question]))) {
                Ok(mut v) => {
                    let v = v.pop()?;
                    QUERIES.with(|q| q.borrow_mut().insert(question.to_string(), v.clone()));
                    v
                }
                Err(e) => {
                    eprintln!("jotjam: the meaning search cannot run: {e}");
                    return None;
                }
            }
        };
        if !missing.is_empty() {
            self.freshen(&missing);
            self.vec_cache.borrow_mut().clear();
        }
        let scope_key = crate::search::where_scope(at);
        let cached = self.vec_cache.borrow().get(&scope_key).cloned();
        let stored = match cached {
            Some(v) => v,
            None => {
                let v = self.stored_vectors(at);
                self.vec_cache.borrow_mut().insert(scope_key, v.clone());
                v
            }
        };
        let floor = Model::floor();
        let mut found: HashMap<i64, Meant> = HashMap::new();
        // a question's similarity is read on the passages' scale: its own floor counts as theirs
        // (by the model's own two floors, whatever floor a run sets: the toy embedder measures both alike)
        let shift = if toy() { 0.0 } else { BGE_ASKED_FLOOR - BGE_FLOOR };
        for (id, k, asked, packed) in &stored {
            let Some(sim) = dot(&q, packed) else { continue };
            let raw = sim as f64;
            let sim = raw - if *asked { shift } else { 0.0 };
            let m = found.entry(*id).or_default();
            if *asked {
                m.asked = Some(m.asked.map_or(raw, |a| a.max(raw)));
            } else {
                m.body = m.body.max(raw);
            }
            m.best = m.best.max(sim);
            let s = m.sections.entry(*k).or_insert(f64::MIN);
            *s = s.max(sim);
        }
        let mut out: Vec<(i64, Meant)> = found.into_iter().filter(|(_, m)| m.best >= floor).collect();
        out.sort_by(|a, b| b.1.best.total_cmp(&a.1.best).then(a.0.cmp(&b.0)));
        Some(out)
    }

    /// What the meaning search said of a note in the last search, when it found it.
    pub fn meant(&self, id: i64) -> Option<Meant> {
        self.meant.borrow().get(&id).cloned()
    }

    /// Whether a note's current text has vectors. One that has none was not judged by the meaning search: that is
    /// missing data, not a low similarity.
    pub(crate) fn embedded(&self, id: i64) -> bool {
        self.attach_vectors()
            && !self
                .ids("select 1 from note where id = ? and exists (select 1 from vec.piece p where p.shelf = note.shelf \
                      and p.rel = note.rel and p.hash = note.hash)", &[Value::Integer(id)])
                .is_empty()
    }

    /// Whether a note's current embedded text lists stored questions (`### ตอบคำถาม` / `### Questions answered`).
    pub(crate) fn has_asked(&self, id: i64) -> bool {
        self.attach_vectors()
            && !self
                .ids(
                    "select 1 from note where id = ? and exists (select 1 from vec.piece p where p.shelf = note.shelf \
                     and p.rel = note.rel and p.hash = note.hash and p.part >= ?)",
                    &[Value::Integer(id), Value::Integer(QUESTION_PART as i64)],
                )
                .is_empty()
    }

    /// Replaces the cached meaning verdicts (used when fusing results across multiple sub-queries).
    pub(crate) fn set_meant(&self, meant: HashMap<i64, Meant>, unjudged: HashSet<i64>) {
        *self.meant.borrow_mut() = meant;
        *self.unjudged.borrow_mut() = unjudged;
    }

    /// Whether the last search left a note to the word search's verdict, the meaning search having none on it.
    pub fn unjudged(&self, id: i64) -> bool {
        self.unjudged.borrow().contains(&id)
    }

    /// The word search and the meaning search, joined: a note named exactly by the question, then the notes found
    /// by meaning, nearest first, then the rest of the word search. The scores keep that order: a name's own, the
    /// similarity a hundredfold, the word search's below the last of those. A note with no vectors that the word
    /// search takes for an answer keeps the place the word search gave it: with no note embedded the order is the
    /// word search's, with every note embedded the meaning search's.
    pub(crate) fn joined(&self, query: &str, words: Vec<(f64, Rc<Note>)>, meant: Vec<(i64, Meant)>, limit: usize)
                         -> Vec<(f64, Rc<Note>)> {
        let q = py::squeeze(&query.to_lowercase());
        let is_answer = |n: &Note| !(n.tags.contains("glossary") || n.names.contains("glossary")) || n.names.contains(&q);
        let mut out: Vec<(f64, Rc<Note>)> = Vec::new();
        let mut taken: HashSet<i64> = HashSet::new();
        for (s, n) in &words {
            if n.names.contains(&q) {
                taken.insert(n.id);
                out.push((s + 100.0, n.clone()));
            }
        }
        // Bounded lexical-agreement tie-breaker: when two meaning hits lie close (within BGE_MARGIN),
        // prefer the one that also matched BM25 terms/aliases rather than discarding lexical signal.
        let top_bm25 = words.iter().map(|(s, _)| *s).fold(0.0, f64::max);
        let bm25_by_id: HashMap<i64, f64> = if top_bm25 > 0.0 {
            words.iter().map(|(s, n)| (n.id, (*s / top_bm25).clamp(0.0, 1.0))).collect()
        } else {
            HashMap::new()
        };
        let bonus_cap = 0.03;
        let mut by_meaning: Vec<(bool, f64, Rc<Note>)> = meant
            .iter()
            .filter(|(id, _)| !taken.contains(id))
            .filter_map(|(id, m)| {
                self.note(*id).filter(|n| is_answer(n)).map(|n| {
                    let bonus = bonus_cap * bm25_by_id.get(id).copied().unwrap_or(0.0);
                    (n.tags.contains("moc"), m.best + bonus, n)
                })
            })
            .collect();
        by_meaning.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)).then_with(|| a.2.ref_.cmp(&b.2.ref_)));
        let mut least = f64::INFINITY;
        for (_, sim, n) in by_meaning {
            taken.insert(n.id);
            least = least.min(100.0 * sim);
            out.push((100.0 * sim, n));
        }
        let unjudged: Vec<(usize, &(f64, Rc<Note>))> = words
            .iter()
            .enumerate()
            .filter(|(_, (s, n))| !taken.contains(&n.id) && *s >= top_bm25 * ANSWER_LEAST && is_answer(n))
            .filter(|(_, (_, n))| !self.embedded(n.id))
            .collect();
        taken.extend(unjudged.iter().map(|(_, (_, n))| n.id));
        let rest: Vec<&(f64, Rc<Note>)> = words.iter().filter(|(_, n)| !taken.contains(&n.id)).collect();
        let top = rest.iter().map(|(s, _)| *s).fold(0.0, f64::max);
        let shrink = if least.is_finite() && top >= least { 0.99 * least / top } else { 1.0 };
        out.extend(rest.into_iter().map(|(s, n)| (s * shrink, n.clone())));
        // each at its place in the word search, never before a note the question names, with the score of the note
        // it comes before (the list stays in order)
        let named = out.iter().take_while(|(_, n)| n.names.contains(&q)).count();
        for (rank, (s, n)) in &unjudged {
            let at = (*rank).clamp(named, out.len());
            let score = out.get(at).or(out.last()).map_or(*s, |(next, _)| *next);
            out.insert(at, (score, n.clone()));
        }
        *self.unjudged.borrow_mut() = unjudged.iter().map(|(_, (_, n))| n.id).collect();
        let mut meant_now = self.meant.borrow_mut();
        meant_now.clear();
        meant_now.extend(meant);
        out.truncate(limit);
        out
    }
}

/// How far the store is: (notes on the shelves, notes whose current text has vectors, passages stored).
fn progress(lib: &Library) -> (i64, i64, i64) {
    let notes = lib.ids("select count(*) from note", &[]).first().copied().unwrap_or(0);
    if !lib.attach_vectors() {
        return (notes, 0, 0);
    }
    let done = lib
        .ids("select count(*) from note where exists (select 1 from vec.piece p where p.shelf = note.shelf and \
              p.rel = note.rel and p.hash = note.hash)", &[])
        .first()
        .copied()
        .unwrap_or(0);
    let stored = lib.ids("select count(*) from vec.vec", &[]).first().copied().unwrap_or(0);
    (notes, done, stored)
}

/// Embeds every note whose current text has no vectors yet, and forgets the vectors of notes gone or changed.
/// Writes as it goes, so a build cut short goes on from there the next time. Says how far it is on stderr.
pub fn build(lib: &Library, store: &Store) -> Res<usize> {
    let lock = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(format!("{}.lock", store.path.display()))
        .map_err(|e| format!("{}.lock: {e}", store.path.display()))?;
    if lock.try_lock().is_err() {
        return Err("another jotjam is building the vectors".into());
    }
    if !lib.attach_vectors() {
        return Err("the vectors cannot be read beside the index".into());
    }
    // what changed or went: its pieces go, then every vector no piece names
    let current: HashSet<(String, String, String)> = lib
        .rows("select shelf, rel, hash from note", &[], |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, Option<String>>(2)?.unwrap_or_default())))
        .into_iter()
        .collect();
    let stored: Vec<(String, String, String)> = {
        let mut st = sql(store.db.prepare("select distinct shelf, rel, hash from piece"))?;
        let rows = sql(st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))))?;
        rows.flatten().collect()
    };
    let stale: Vec<&(String, String, String)> = stored.iter().filter(|k| !current.contains(*k)).collect();
    if !stale.is_empty() {
        sql(store.db.execute_batch("begin"))?;
        for (shelf, rel, hash) in &stale {
            sql(store.db.execute("delete from piece where shelf = ? and rel = ? and hash = ?", params![shelf, rel, hash]))?;
        }
        sql(store.db.execute("delete from vec where passage not in (select passage from piece)", []))?;
        sql(store.db.execute_batch("commit"))?;
    }
    let have: HashSet<(String, String, String)> = stored.into_iter().filter(|k| current.contains(k)).collect();
    let have_asked: HashSet<(String, String, String)> = {
        let mut st = sql(store.db.prepare("select distinct shelf, rel, hash from piece where part >= ?"))?;
        let rows = sql(st.query_map([QUESTION_PART as i64], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))))?;
        rows.flatten().collect()
    };
    let lists_questions = |id: i64| -> bool {
        lib.note(id).is_some_and(|n| {
            n.sections().iter().any(|sec| ANSWERS_HEADING.is_match(&sec.heading) && !answered(py::strip(&sec.text)).is_empty())
        })
    };
    let todo: Vec<i64> = lib
        .rows("select id, shelf, rel, hash from note order by shelf, rel", &[], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, Option<String>>(3)?.unwrap_or_default()))
        })
        .into_iter()
        .filter(|(id, shelf, rel, hash)| {
            let key = (shelf.clone(), rel.clone(), hash.clone());
            !have.contains(&key) || (!have_asked.contains(&key) && lists_questions(*id))
        })
        .map(|(id, ..)| id)
        .collect();
    if todo.is_empty() {
        return Ok(0);
    }
    let model = Model::open()?;
    embed_notes(lib, store, &model, &todo, None)
}

/// Embeds these notes' passages that the store has not (a passage of the same text is embedded once) and writes
/// each note's pieces, a batch at a time. With a deadline it stops at the first note after it, writes as it goes
/// one note at a time, and says nothing; without one it says how far it is on stderr. The notes done.
fn embed_notes(lib: &Library, store: &Store, model: &Model, todo: &[i64], deadline: Option<Instant>) -> Res<usize> {
    let known = |key: &str| -> Res<bool> {
        sql(store.db.query_row("select 1 from vec where passage = ?", [key], |_| Ok(())).optional()).map(|f| f.is_some())
    };
    let start = Instant::now();
    let (mut embedded, mut notes_done) = (0usize, 0usize);
    let mut queue: Vec<(Rc<Note>, Vec<(usize, usize, String, String)>)> = Vec::new();
    let mut pending = 0usize;
    let flush = |queue: &mut Vec<(Rc<Note>, Vec<(usize, usize, String, String)>)>, embedded: &mut usize| -> Res<()> {
        let mut new: Vec<(&str, &str)> = Vec::new();
        let mut seen: HashSet<&str> = HashSet::new();
        for (_, ps) in queue.iter() {
            for (_, _, key, text) in ps {
                if seen.insert(key) && !known(key)? {
                    new.push((key, text));
                }
            }
        }
        let vectors = model.embed(&new.iter().map(|(_, t)| *t).collect::<Vec<_>>())?;
        sql(store.db.execute_batch("begin"))?;
        for ((key, _), v) in new.iter().zip(&vectors) {
            sql(store.db.execute("insert or replace into vec values (?, ?)", params![key, pack(v)]))?;
        }
        for (n, ps) in queue.iter() {
            let hash: String = lib
                .rows("select hash from note where id = ?", &[Value::Integer(n.id)], |r| Ok(r.get::<_, Option<String>>(0)?.unwrap_or_default()))
                .pop()
                .unwrap_or_default();
            sql(store.db.execute("delete from piece where shelf = ? and rel = ?", params![n.shelf, n.rel]))?;
            for (k, part, key, _) in ps {
                sql(store.db.execute("insert into piece values (?, ?, ?, ?, ?, ?)",
                                     params![n.shelf, n.rel, hash, *k as i64, *part as i64, key]))?;
            }
            if ps.is_empty() {
                // a note with nothing to embed is done too: a piece that names no passage says so
                sql(store.db.execute("insert into piece values (?, ?, ?, -1, 0, '')", params![n.shelf, n.rel, hash]))?;
            }
        }
        sql(store.db.execute_batch("commit"))?;
        *embedded += new.len();
        queue.clear();
        Ok(())
    };
    for (i, id) in todo.iter().enumerate() {
        if deadline.is_some_and(|d| Instant::now() >= d) {
            break;
        }
        let Some(n) = lib.note(*id) else { continue };
        let ps: Vec<(usize, usize, String, String)> =
            passages(&n).into_iter().map(|(k, part, text)| (k, part, passage_key(&text), text)).collect();
        lib.cache.borrow_mut().remove(id);
        pending += ps.len();
        queue.push((n, ps));
        notes_done += 1;
        if deadline.is_some() || pending >= BUILD_BATCH || i + 1 == todo.len() {
            flush(&mut queue, &mut embedded)?;
            pending = 0;
            if deadline.is_none() {
                let secs = start.elapsed().as_secs_f64();
                let left = (todo.len() - notes_done) as f64 * secs / notes_done as f64;
                eprintln!("jotjam: vectors for {notes_done}/{} notes ({embedded} passages, {:.1} a second; about {} left)",
                          todo.len(), embedded as f64 / secs.max(1e-9), duration(left));
            }
        }
    }
    Ok(notes_done)
}

/// Seconds a search may spend embedding the notes of its scope that changed since they were embedded
/// (JOTJAM_VECTORS_FRESH, 3): a note just written is found by meaning at once; a shelf of many changes waits for
/// `jotjam vectors build`.
fn fresh_s() -> f64 {
    base::env("JOTJAM_VECTORS_FRESH").ok().and_then(|v| py::strip(&v).parse::<f64>().ok()).filter(|x| x.is_finite()).unwrap_or(3.0)
}

/// The most notes a search embeds (as many as fresh_s() allows): with more to do, it leaves them to a build.
const FRESH_NOTES: i64 = 16;

fn duration(secs: f64) -> String {
    if secs < 90.0 {
        format!("{:.0} s", secs)
    } else if secs < 5400.0 {
        format!("{:.0} min", secs / 60.0)
    } else {
        format!("{:.1} h", secs / 3600.0)
    }
}

/// `jotjam vectors [status | on | off | build]`.
pub fn cmd_vectors(args: &[String]) -> i32 {
    use crate::common::fail;
    let what = args.first().map(String::as_str).unwrap_or("status");
    if args.len() > 1 || !matches!(what, "status" | "on" | "off" | "build") {
        return fail("usage: jotjam vectors [status | on | off | build]", 64);
    }
    let store = match Store::open() {
        Ok(s) => s,
        Err(e) => return fail(&e, 1),
    };
    let dir = model_dir();
    match what {
        "on" => {
            if !Model::is_here() {
                eprintln!("jotjam: the meaning search needs its model, {} (MIT), downloaded once: 2.3 GB into {}",
                          embed::REPO, dir.display());
                if let Err(e) = embed::fetch(&dir) {
                    return fail(&e, 1);
                }
            }
            if let Err(e) = store.set("on", "1") {
                return fail(&e, 1);
            }
            eprintln!("jotjam: the meaning search is on; embedding the notes that have no vectors yet");
            built(&store)
        }
        "off" => {
            if let Err(e) = store.set("on", "0") {
                return fail(&e, 1);
            }
            println!("the meaning search is off; the vectors ({}) and the model ({}) are kept, to turn it on again \
                      without waiting; delete them to free the room", store.path.display(), dir.display());
            0
        }
        "build" => {
            if !Model::is_here() {
                return fail(&format!("there is no model in {}: `jotjam vectors on` fetches it", dir.display()), 1);
            }
            built(&store)
        }
        _ => {
            let lib = match crate::read::library() {
                Ok(lib) => lib,
                Err(code) => return code,
            };
            let (notes, done, stored) = progress(&lib);
            let on = store.get("on").ok().flatten().as_deref() == Some("1");
            let size = std::fs::metadata(&store.path).map(|m| m.len()).unwrap_or(0);
            println!("the meaning search is {}{}", if on { "on" } else { "off" },
                     if on && base::env("JOTJAM_VECTORS").as_deref() == Ok("off") { " (but JOTJAM_VECTORS=off here)" } else { "" });
            println!("model     {} {}", Model::label(), if Model::is_here() { format!("in {}", dir.display()) } else { format!("not fetched (into {})", dir.display()) });
            println!("notes     {done} of {notes} have vectors of their current text{}",
                     if done < notes && on { " (`jotjam vectors build` embeds the rest)" } else { "" });
            println!("passages  {stored} · {:.1} MB · {}", size as f64 / 1e6, store.path.display());
            println!("floor     {}", Model::floor());
            0
        }
    }
}

fn built(store: &Store) -> i32 {
    let lib = match crate::read::library() {
        Ok(lib) => lib,
        Err(code) => return code,
    };
    let start = Instant::now();
    match build(&lib, store) {
        Ok(n) => {
            let (notes, done, stored) = progress(&lib);
            println!("{n} notes embedded · {done} of {notes} notes have vectors · {stored} passages · {:.1}s",
                     start.elapsed().as_secs_f64());
            0
        }
        Err(e) => crate::common::fail(&e, 1),
    }
}
