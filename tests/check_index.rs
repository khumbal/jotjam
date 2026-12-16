//! Is the index still what it was? Builds the index of a shelf made here (tests/index_sample.json: every note the
//! unit tests once wrote, and the cases a tokenizer, a frontmatter reader or a miner of pairs gets wrong first), keeps
//! it in step through rounds of changes (an edit, a commit, a delete and a move, a file whose time alone moved), and
//! after each round compares every table and the search index with what was recorded in tests/golden/index.json.
//! Twice: with Thai cut into words (as jotjam does unless told otherwise) and by pieces alone (JOTJAM_THAI=off).
//!
//! ```text
//! cargo test --release --test check_index [-- path/to/jotjam]   exit 1 when a table differs
//! cargo test --release --test check_index -- --record          write the record again, once a change is the right one
//! … -- --golden FILE                                           the record to compare with, or to write
//! … -- --dump DIR                                              write every table's rows as text, a file a round: the
//!                                                              diff of two builds' dumps shows what a change did
//! ```
//!
//! The record began as the index the Python kb, the reference then, built of the same shelf: row for row the same.

#[allow(dead_code)]
#[path = "check/py.rs"]
mod py;

use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::Command;

/// table → the columns compared: not a time of writing, a file's time or number, a path of this machine
const TABLES: &[(&str, &str)] = &[
    ("meta", "key, value"),
    ("shelf", "name, dirty, notes"),
    ("note", "id, shelf, rel, relkey, title, meta, names, tags, links, dates, top, size, hash"),
    ("name", "name, id"),
    ("link", "src, shelf, key"),
    ("edge", "src, shelf, key, rel, section"),
    ("source", "src, id"),
    ("section", "id, date, source, first"),
    ("syn", "grp, word, first, id, scope, kind"),
    ("thai", "word"),
    ("pair", "a, b, kind, first, id, scope"),
    ("block", "a, b, id"),
    ("define", "grp, word, text, scope, id"),
    ("derived", "id, kind, version, value"),
];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn git(root: &Path, args: &[&str]) {
    let done = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["-c", "user.name=check", "-c", "user.email=check@jotjam"])
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    assert!(done.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&done.stderr));
}

fn sample_shelf(root: &Path) -> usize {
    let text = std::fs::read_to_string(self::root().join("tests").join("index_sample.json")).unwrap();
    let Value::Object(notes) = serde_json::from_str(&text).unwrap() else { panic!("index_sample.json: no object") };
    for (rel, text) in &notes {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let bytes = match text {
            Value::String(s) => s.clone().into_bytes(),
            Value::Object(o) => {
                let hex = o["hex"].as_str().unwrap();
                (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect()
            }
            _ => panic!("{rel}: neither text nor hex"),
        };
        std::fs::write(path, bytes).unwrap();
    }
    git(root, &["init", "-q"]);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-qm", "sample"]);
    notes.len()
}

/// Every `.md` under a folder but in `.git`, sorted as Python sorts paths (part by part).
fn markdown(root: &Path) -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if entry.file_name() == ".git" {
                continue;
            }
            if entry.file_type().unwrap().is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|e| e == "md") {
                out.push(path);
            }
        }
    }
    let mut out = Vec::new();
    walk(root, &mut out);
    out.sort();
    out
}

/// A change to the shelf: what a day of work does to it.
type Change = Box<dyn Fn()>;

/// Changes to a shelf, one round at a time.
fn rounds(root: &Path) -> Vec<(&'static str, Change)> {
    let notes = markdown(root);
    let (first, second, third) = (notes[0].clone(), notes[1].clone(), notes[2].clone());
    let r = root.to_path_buf();
    let edit = {
        let (r, first) = (r.clone(), first.clone());
        Box::new(move || {
            let text = py::text(&std::fs::read(&first).unwrap()); // read as text: its line ends as `\n`
            std::fs::write(&first, text + "\n## 2026-11-30 · from parity\n\nedited BUG-777 (แก้ไข)\n").unwrap();
            std::fs::write(r.join("parity-new.md"), "---\ntitle: parity new\naliases: [PN-1]\n---\n\nnew [[x]] ตัดรอบ\n").unwrap();
        }) as Change
    };
    let commit = {
        let r = r.clone();
        Box::new(move || {
            git(&r, &["add", "-A"]);
            git(&r, &["commit", "-qm", "parity one"]);
        }) as Change
    };
    let delete = {
        let r = r.clone();
        Box::new(move || {
            std::fs::remove_file(&second).unwrap();
            std::fs::rename(r.join("parity-new.md"), r.join("parity-moved.md")).unwrap();
            git(&r, &["add", "-A"]);
            git(&r, &["commit", "-qm", "parity two"]);
            std::fs::write(&third, "---\ntitle: rewritten\ntags: [glossary]\n---\n\n- parity = ความเท่ากัน : the two agree\n").unwrap();
        }) as Change
    };
    // git does not see this one, and a quick sync sees it only while the file is "racy" (indexed within two
    // seconds of its change): a full check sees it always
    let nothing = Box::new(move || {
        let file = std::fs::File::options().write(true).open(&first).unwrap();
        let now = std::time::SystemTime::now();
        file.set_times(std::fs::FileTimes::new().set_accessed(now).set_modified(now)).unwrap();
    }) as Change;
    vec![
        ("an edit and a new file, not committed", edit),
        ("the same, committed", commit),
        ("a delete and a move committed, a rewrite not", delete),
        ("only a file's time moved, then a full check", nothing),
    ]
}

/// Every table's rows, and the search index's terms (how many notes hold each, how often), in order.
fn tables(cache: &Path) -> Vec<(String, Vec<Value>)> {
    let db = rusqlite::Connection::open(cache.join("index.sqlite")).unwrap();
    let rows = |sql: &str| -> Vec<Value> {
        let mut stmt = db.prepare(sql).unwrap();
        let n = stmt.column_count();
        stmt.query_map([], |row| {
            Ok(Value::Array(
                (0..n)
                    .map(|i| match row.get_ref(i).unwrap() {
                        rusqlite::types::ValueRef::Null => Value::Null,
                        rusqlite::types::ValueRef::Integer(v) => Value::from(v),
                        rusqlite::types::ValueRef::Real(v) => Value::from(v),
                        rusqlite::types::ValueRef::Text(t) => Value::String(String::from_utf8_lossy(t).into_owned()),
                        rusqlite::types::ValueRef::Blob(_) => panic!("a blob in {sql}"),
                    })
                    .collect(),
            ))
        })
        .unwrap()
        .map(Result::unwrap)
        .collect()
    };
    let mut out: Vec<(String, Vec<Value>)> =
        TABLES.iter().map(|(table, columns)| (table.to_string(), rows(&format!("select {columns} from {table} order by {columns}")))).collect();
    db.execute("create virtual table temp.v using fts5vocab(main, fts, 'col')", []).unwrap();
    out.push(("fts".into(), rows("select term, col, doc, cnt from temp.v order by 1, 2")));
    out
}

fn digest(rows: &[Value]) -> String {
    let text = rows.iter().map(py::dumps).collect::<Vec<_>>().join("\n");
    format!("{} rows, sha256 {:x}", rows.len(), Sha256::digest(text.as_bytes()))
}

/// A temporary folder, removed when it is dropped (also when a round fails).
struct Temp(PathBuf);

impl Temp {
    fn new() -> Temp {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let path = std::env::temp_dir().join(format!("jotjam-check-index-{}-{stamp}", std::process::id()));
        std::fs::create_dir(&path).unwrap();
        Temp(path)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut take = |name: &str| -> Option<String> {
        let i = args.iter().position(|a| a == name)?;
        let value = args.get(i + 1).cloned().unwrap_or_else(|| panic!("{name} takes a value"));
        args.drain(i..i + 2);
        Some(value)
    };
    let dump = take("--dump").map(PathBuf::from);
    let golden = take("--golden").map(PathBuf::from).unwrap_or_else(|| root().join("tests").join("golden").join("index.json"));
    let record = args.iter().any(|a| a == "--record");
    // what cargo or libtest may pass a test of its own is no program
    let rest: Vec<&String> =
        args.iter().filter(|a| !["--record", "--quiet", "-q", "--nocapture", "--show-output"].contains(&a.as_str()) && Path::new(a).is_file()).collect();
    let program = rest
        .first()
        .map(|p| p.to_string())
        .or_else(|| std::env::var("JOTJAM_BIN").ok().filter(|p| !p.is_empty()))
        .unwrap_or_else(|| env!("CARGO_BIN_EXE_jotjam").to_string());

    let then: Map<String, Value> = std::fs::read_to_string(&golden)
        .ok()
        .map(|text| serde_json::from_str(&text).unwrap())
        .unwrap_or_default();
    let mut now = Map::new();
    let mut bad = 0;
    for thai in ["words", "off"] {
        let tmp = Temp::new();
        let (shelf, cache) = (tmp.0.join("sample"), tmp.0.join("cache"));
        std::fs::create_dir_all(&shelf).unwrap();
        let count = sample_shelf(&shelf);
        std::fs::write(tmp.0.join("registry"), format!("sample = {}\n", shelf.display())).unwrap();
        println!("== Thai {}: a shelf of {count} notes", if thai == "words" { "cut into words" } else { "by pieces alone" });
        let mut steps: Vec<(&str, Option<Change>)> = vec![("the first build", None)];
        steps.extend(rounds(&shelf).into_iter().map(|(what, change)| (what, Some(change))));
        for (what, change) in steps {
            if let Some(change) = &change {
                change();
            }
            let how: &[&str] = if change.is_none() || what.contains("full check") { &["index"] } else { &["index", "--quick"] };
            let start = std::time::Instant::now();
            let run = Command::new(&program)
                .args(how)
                .env("JOTJAM_SHELVES", tmp.0.join("registry"))
                .env("JOTJAM_CACHE", &cache)
                .env("JOTJAM_THAI", thai)
                .env("JOTJAM_LEXICON", root().join("tests").join("lexicon.md"))
                .env("TZ", "UTC")
                .env("JOTJAM_TODAY", "2026-11-30")
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env_remove("JOTJAM_FRESH")
                .output()
                .unwrap_or_else(|e| panic!("{program}: {e}"));
            if !run.status.success() {
                eprintln!("jotjam {} failed: {}", how.join(" "), String::from_utf8_lossy(&run.stderr));
                drop(tmp);
                std::process::exit(2);
            }
            let (took, got) = (start.elapsed().as_secs_f64(), tables(&cache));
            let name = format!("Thai {thai} · {what}");
            let digests: Map<String, Value> = got.iter().map(|(table, rows)| (table.clone(), Value::String(digest(rows)))).collect();
            if let Some(dir) = &dump {
                std::fs::create_dir_all(dir).unwrap();
                let file = name.replace(' ', "_").replace('·', "-").replace('\'', "") + ".txt";
                let text: String =
                    got.iter().flat_map(|(table, rows)| rows.iter().map(move |r| format!("{table}\t{}\n", py::dumps(r)))).collect();
                std::fs::write(dir.join(file), text).unwrap();
            }
            let was = then.get(&name).and_then(Value::as_object);
            let recorded = |t: &str| was.and_then(|w| w.get(t)).and_then(Value::as_str).unwrap_or("nothing").to_string();
            let differ: Vec<&String> = digests.keys().filter(|t| digests[t.as_str()].as_str() != Some(recorded(t).as_str())).collect();
            if !record {
                bad += differ.len();
            }
            let mut line = format!(
                "{} after {what} ({took:.2}s)",
                if record { "recorded" } else if differ.is_empty() { "same    " } else { "DIFFER  " }
            );
            if !record {
                for t in &differ {
                    line += &format!("\n   {t}: recorded {}\n   {t}: now      {}", recorded(t), digests[t.as_str()].as_str().unwrap());
                }
            }
            println!("{line}");
            now.insert(name, Value::Object(digests));
        }
    }
    if record {
        std::fs::write(&golden, py::dumps_indent(&Value::Object(now), 1) + "\n").unwrap();
    }
    std::process::exit(if bad > 0 { 1 } else { 0 });
}
