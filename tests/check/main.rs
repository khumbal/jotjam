//! Does jotjam still answer as it did? Runs every command's cases on a sample library and compares what jotjam prints
//! (stdout, stderr), how it exits and what it leaves on the shelves with what was recorded in `tests/golden/`.
//!
//! ```text
//! cargo test --release --test check [-- command … [--kb path/to/jotjam] [--show N] [-k text]]
//! cargo test --release --test check -- --record [command …]   write the record again, once a changed answer is the
//!                                                             right one: the diff of tests/golden/ is then what the
//!                                                             change did
//! … -- --golden DIR --full                                    keep the record somewhere else, every text whole (to
//!                                                             compare two builds by hand)
//! ```
//!
//! The record began as what the Python kb, the reference then, answered to the same cases. Every case runs as on one
//! fixed day (JOTJAM_TODAY) with the lexicon as it was when recorded (tests/lexicon.md), so neither the calendar nor a
//! new line of `library/lexicon.md` changes an answer. With no command, every command with cases. A command's cases
//! are in `tests/check/cases/<command>.rs` (`cases/mod.rs` says how they are written). The program is
//! `target/release/jotjam` as cargo built it, or `--kb PATH`, or `$JOTJAM_BIN`.

mod cases;
mod py;
mod run;
mod sample;

use cases::{Argv, Case, Module, Stdin};
use py::Obj;
use regex::Regex;
use run::{Dict, Exit};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

pub const DAY: &str = "2026-11-30";

/// The folder of the repository (`<repo>` in the record).
pub fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).canonicalize().unwrap()
}

/// The options.
struct Options {
    program: PathBuf,
    show: usize,
    only: Option<String>,
    record: bool,
    folder: PathBuf,
    full: bool,
    commands: Vec<String>,
}

fn options() -> Options {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut take = |name: &str| -> Option<String> {
        let i = args.iter().position(|a| a == name)?;
        let value = args.get(i + 1).cloned().unwrap_or_else(|| panic!("{name} takes a value"));
        args.drain(i..i + 2);
        Some(value)
    };
    let program = take("--kb")
        .or_else(|| take("--jotjam"))
        .or_else(|| std::env::var("JOTJAM_BIN").ok().filter(|p| !p.is_empty()))
        .unwrap_or_else(|| env!("CARGO_BIN_EXE_jotjam").to_string());
    let show = take("--show").map(|n| n.parse().expect("--show takes a number")).unwrap_or(3);
    let only = take("-k");
    let folder = take("--golden").map(PathBuf::from).unwrap_or_else(|| root().join("tests").join("golden"));
    let record = args.iter().any(|a| a == "--record");
    let full = args.iter().any(|a| a == "--full");
    // what cargo or libtest may pass a test of its own is no command
    let ignored = ["--record", "--check", "--full", "--quiet", "-q", "--nocapture", "--show-output"];
    let commands = args.into_iter().filter(|a| !ignored.contains(&a.as_str())).collect();
    Options { program: PathBuf::from(program), show, only, record, folder, full, commands }
}

/// Write notes on a shelf (made a repository when it is none yet) and commit them.
fn write_shelf(root: &Path, notes: &[(String, Vec<u8>)], message: &str) {
    for (rel, text) in notes {
        run::write(root, rel, text);
    }
    let env = run::environ().with([("GIT_CONFIG_GLOBAL", "/dev/null"), ("GIT_CONFIG_NOSYSTEM", "1")]);
    for args in [&["init", "-q"][..], &["add", "-A"], &["commit", "-qm", message]] {
        let mut all = vec!["-c", "user.name=parity", "-c", "user.email=parity@jotjam"];
        all.extend_from_slice(args);
        run::git(root, &all, &env);
    }
}

fn bytes_of(notes: Vec<(String, String)>) -> Vec<(String, Vec<u8>)> {
    notes.into_iter().map(|(rel, text)| (rel, text.into_bytes())).collect()
}

/// One case to run: its command, the case, its module.
struct Todo<'a> {
    command: &'a str,
    case: Case,
    module: &'a Module,
}

/// What a case got: exit code(s), stdout, stderr, what it left.
struct Got {
    exit: Exit,
    out: String,
    err: String,
    left: String,
}

/// One command, or several one after another (each one's exit code, what they printed one
/// after another, and said).
fn run_case(program: &Path, argv: &Argv, env: &Dict, stdin: &Stdin, tty: bool, respond: Option<run::Respond>) -> (Exit, String, String) {
    let one = |words: &[String], text: &str| {
        if tty {
            run::run_tty(program, words, env, text, respond)
        } else {
            run::run(program, words, env, text)
        }
    };
    match argv {
        Argv::One(words) => {
            let text = match stdin {
                Stdin::One(s) => s.clone(),
                Stdin::Each(_) => panic!("one command, several stdins"),
            };
            let (code, out, err) = one(words, &text);
            (Exit::One(code), out, err)
        }
        Argv::Steps(steps) => {
            let each: Vec<String> = match stdin {
                Stdin::Each(texts) => texts.clone(),
                Stdin::One(s) => vec![s.clone(); steps.len()],
            };
            let done: Vec<_> = steps.iter().zip(each.iter()).map(|(w, s)| one(w, s)).collect();
            (
                Exit::Each(done.iter().map(|d| d.0).collect()),
                done.iter().map(|d| d.1.as_str()).collect::<Vec<_>>().join("\n---\n"),
                done.iter().map(|d| d.2.as_str()).collect::<Vec<_>>().join("\n---\n"),
            )
        }
    }
}

/// Python's `str.splitlines()`: the lines of a text, at every line end it knows.
fn splitlines(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if matches!(c, '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{1c}' | '\u{1d}' | '\u{1e}' | '\u{85}' | '\u{2028}' | '\u{2029}') {
            out.push(&text[start..i]);
            let mut end = i + c.len_utf8();
            if c == '\r' && chars.peek().map(|p| p.1) == Some('\n') {
                chars.next();
                end += 1;
            }
            start = end;
        }
    }
    if start < text.len() {
        out.push(&text[start..]);
    }
    out
}

/// The entries of a folder a pattern names (`pages/*`, `pages/*.html`), sorted.
fn glob(folder: &Path, pattern: &str) -> Vec<PathBuf> {
    let (dir, name) = pattern.rsplit_once('/').unwrap_or(("", pattern));
    let (head, tail) = name.split_once('*').unwrap_or((name, ""));
    let mut found: Vec<PathBuf> = std::fs::read_dir(folder.join(dir))
        .map(|entries| {
            entries
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n.len() >= head.len() + tail.len() && n.starts_with(head) && n.ends_with(tail))
                .map(|n| folder.join(dir).join(n))
                .collect()
        })
        .unwrap_or_default();
    found.sort();
    found
}

struct Context {
    tmp: PathBuf,
    program: PathBuf,
    base: Dict,
    start: PathBuf,
    starts: HashMap<String, PathBuf>,
}

impl Context {
    fn env(&self, name: &str) -> Dict {
        self.base.with([("JOTJAM_CACHE", self.tmp.join(name).to_string_lossy())])
    }

    /// A copy of the shelves for one program and one case (with the notes of the command's cases, when they bring
    /// their own), its own registry and index.
    fn isolated(&self, name: &str, k: usize, command: &str) -> PathBuf {
        let home = self.tmp.join("iso").join(k.to_string()).join(name);
        let from = self.starts.get(command).unwrap_or(&self.start);
        for shelf in ["shop", "general"] {
            run::copytree(from.join(shelf), home.join(shelf));
        }
        let h = home.to_string_lossy();
        std::fs::write(home.join("registry"), format!("shop = {h}/shop\ngeneral = {h}/general\n")).unwrap();
        home
    }

    fn one(&self, k: usize, todo: &Todo) -> Got {
        let (case, module) = (&todo.case, todo.module);
        let more = module.env.with(case.env.clone().unwrap_or_default().0);
        let name = "rs";
        let mut e = self.env(name).with(more.0.clone());
        let mut got = if module.isolated || case.cache.is_some() {
            let home = self.isolated(name, k, todo.command);
            let h = home.to_string_lossy().into_owned();
            e.update([("JOTJAM_SHELVES", format!("{h}/registry")), ("JOTJAM_CACHE", format!("{h}/cache")), ("HOME", h.clone())]);
            e.update(more.0.clone()); // a case's own environment wins (JOTJAM_CACHE=off)
            if let Some(setup) = module.setup {
                match &case.argv {
                    Argv::One(words) => setup(&home, words),
                    Argv::Steps(_) => setup(&home, &[]),
                }
            }
            for (file, text) in &case.cache.clone().unwrap_or_default().0 {
                let _ = std::fs::create_dir(home.join("cache"));
                std::fs::write(home.join("cache").join(file), text).unwrap();
            }
            let here: Vec<Vec<String>> =
                case.argv.steps().iter().map(|step| step.iter().map(|a| a.replace("<home>", &h)).collect()).collect();
            let argv = match &case.argv {
                Argv::One(_) => Argv::One(here.into_iter().next().unwrap()),
                Argv::Steps(_) => Argv::Steps(here),
            };
            let (exit, out, err) = run_case(&self.program, &argv, &e, &case.stdin, module.tty, module.respond);
            let registry = run::read_text(home.join("registry")); // as the case left it: `jotjam init` adds a shelf
            let shelves: Vec<String> = splitlines(&registry)
                .iter()
                .filter(|line| line.contains('='))
                .map(|line| line.split_once('=').unwrap().1.trim().to_string())
                .filter(|s| Path::new(s).is_dir())
                .collect();
            let git_env = run::environ().with([("GIT_CONFIG_GLOBAL", "/dev/null"), ("GIT_CONFIG_NOSYSTEM", "1")]);
            let mut on_shelves = vec![Obj::Str(registry)];
            on_shelves.extend(run::state(&shelves, &git_env));
            let left = module.left.map(|left| left(&home)).unwrap_or(Obj::None);
            let left = py::repr(&Obj::Tuple(vec![Obj::List(on_shelves), left])).replace(&h, "<home>");
            Got { exit, out: out.replace(&h, "<home>"), err: err.replace(&h, "<home>"), left }
        } else if let Some(written) = case.written {
            let cache = self.tmp.join("own").join(k.to_string()).join(name);
            let c = cache.to_string_lossy().into_owned();
            e.set("JOTJAM_CACHE", &c);
            let (exit, out, err) = run_case(&self.program, &case.argv, &e, &case.stdin, module.tty, None);
            let files: Vec<Obj> = glob(&cache, written)
                .into_iter()
                .map(|path| {
                    let text = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned();
                    Obj::Tuple(vec![Obj::Str(path.strip_prefix(&cache).unwrap().to_string_lossy().into_owned()), Obj::Str(text)])
                })
                .collect();
            let left = py::repr(&Obj::List(files)).replace(&c, "<cache>");
            Got { exit, out: out.replace(&c, "<cache>"), err: err.replace(&c, "<cache>"), left }
        } else {
            let (exit, out, err) = run_case(&self.program, &case.argv, &e, &case.stdin, module.tty, None);
            Got { exit, out, err, left: String::new() }
        };
        if let Some(mask) = module.mask {
            let re = Regex::new(mask).unwrap();
            for x in [&mut got.out, &mut got.err, &mut got.left] {
                *x = re.replace_all(x, "<…>").into_owned();
            }
        }
        got
    }
}

/// A long text as its length and hash.
fn short(x: &str, whole: bool) -> String {
    if x.len() > 1500 && !whole {
        format!("<{} bytes, sha256 {:x}>", x.len(), Sha256::digest(x.as_bytes()))
    } else {
        x.to_string()
    }
}

/// The key of a case: its words, and its stdin and what it brings when it has any.
fn key_of(case: &Case) -> Value {
    let words = |w: &Vec<String>| Value::Array(w.iter().map(|x| Value::String(x.clone())).collect());
    let argv = match &case.argv {
        Argv::One(w) => words(w),
        Argv::Steps(steps) => Value::Array(steps.iter().map(words).collect()),
    };
    let (typed, any) = match &case.stdin {
        Stdin::One(s) => (Value::String(short(s, false)), !s.is_empty()),
        Stdin::Each(texts) => (Value::Array(texts.iter().map(|s| Value::String(short(s, false))).collect()), !texts.is_empty()),
    };
    let mut own = serde_json::Map::new();
    if let Some(env) = &case.env {
        own.insert("env".into(), env.json());
    }
    if let Some(cache) = &case.cache {
        own.insert("cache".into(), cache.json());
    }
    if !own.is_empty() {
        Value::Array(vec![argv, typed, Value::Object(own)])
    } else if any {
        Value::Array(vec![argv, typed])
    } else {
        argv
    }
}

/// Record what jotjam answered, or compare it with what was recorded: a file a command, a line a case (its commands
/// and stdin, then exit code, stdout, stderr and what it left; a long text as its length and hash). A skipped case
/// keeps its record, and is neither compared nor counted gone.
fn golden(
    opts: &Options,
    results: &[(&str, &Case, Got)],
    skipped: &[(&str, Case)],
    commands: &[String],
    missing: &[String],
    tmp: &Path,
) -> i32 {
    let (tmp_s, root_s) = (tmp.to_string_lossy().into_owned(), root().to_string_lossy().into_owned());
    let cache = tmp.join("rs").to_string_lossy().into_owned();
    let place = Regex::new(r#"[^\s\x1c-\x1f"'=:]*jotjam-parity-(\w+?)-[A-Za-z0-9_]{8}"#).unwrap(); // a folder a case made for itself
    let took = Regex::new(r" · \d+\.\ds · ").unwrap();
    let plain = |x: &str| place.replace_all(&x.replace(&tmp_s, "<tmp>").replace(&root_s, "<repo>"), "<$1>").into_owned();
    // the caches' own paths, the line a jotjam says when another holds the index (the cases run together), and how
    // long `jotjam index` says it took
    let fix = |x: &str| {
        took.replace_all(
            &x.replace(&cache, "<cache>").replace("jotjam: another jotjam is updating the index: reading it as it is\n", ""),
            " · <time> · ",
        )
        .into_owned()
    };
    let mut failed = 0;
    for command in commands {
        if missing.contains(command) {
            println!("no cases yet for {command} (tests/check/cases/{command}.rs)");
            failed += 1;
            continue;
        }
        // (key, the values as recorded, the values whole)
        let mut now: Vec<(String, Vec<Value>, Vec<Value>)> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        for (c, case, got) in results {
            if c != command {
                continue;
            }
            let mut key = plain(&py::dumps(&key_of(case)));
            while seen.contains(&key) {
                key += " (again)"; // the same command twice: each in its turn
            }
            seen.insert(key.clone());
            let exit = match &got.exit {
                Exit::One(code) => Value::from(*code),
                Exit::Each(codes) => Value::Array(codes.iter().map(|c| Value::from(*c)).collect()),
            };
            let texts = [&got.out, &got.err, &got.left].map(|x| plain(&fix(x)));
            let full: Vec<Value> = std::iter::once(exit.clone()).chain(texts.iter().map(|x| Value::String(x.clone()))).collect();
            let short: Vec<Value> =
                std::iter::once(exit).chain(texts.iter().map(|x| Value::String(short(x, opts.full)))).collect();
            now.push((key, short, full));
        }
        let mine: Vec<&Case> = skipped.iter().filter(|(c, _)| c == command).map(|(_, case)| case).collect();
        let skip: HashSet<String> = mine.iter().map(|case| plain(&py::dumps(&key_of(case)))).collect();
        // a skipped case takes no turn in the " (again)" numbering, so its key must be one no other case has
        assert!(
            skip.len() == mine.len() && skip.iter().all(|k| !seen.contains(k)),
            "cases/{command}.rs: a .case_sensitive() case needs a key of its own"
        );
        let file = opts.folder.join(format!("{command}.jsonl"));
        let mut then: Vec<(String, Vec<Value>)> = Vec::new();
        // --record rewrites the file whole, so it reads it only for the records of skipped cases
        if !opts.record || !skip.is_empty() {
            if let Ok(text) = std::fs::read_to_string(&file) {
                for line in text.split('\n').filter(|l| !l.is_empty()) {
                    let Value::Array(mut row) = serde_json::from_str(line).unwrap() else { panic!("{}: not a row", file.display()) };
                    let key = row.remove(0).as_str().unwrap().to_string();
                    then.push((key, row));
                }
            }
        }
        // a skipped case with no record is checked nowhere on this folder
        let unrecorded: Vec<&String> = skip.iter().filter(|k| !then.iter().any(|(t, _)| t == *k)).collect();
        for k in unrecorded.iter().take(opts.show) {
            println!("--- jotjam {k}\n  skipped here, and not recorded: record it on a folder that keeps a.md and A.md apart");
        }
        failed += unrecorded.len();
        if opts.record {
            std::fs::create_dir_all(&opts.folder).unwrap();
            if opts.only.is_some() {
                eprintln!("--record takes every case of a command: no -k");
                return 2;
            }
            let kept = then.iter().filter(|(k, _)| skip.contains(k));
            let mut rows: Vec<(&String, &Vec<Value>)> = now.iter().map(|(k, v, _)| (k, v)).chain(kept.map(|(k, v)| (k, v))).collect();
            rows.sort_by(|a, b| a.0.cmp(b.0));
            let text: String = rows
                .iter()
                .map(|(k, v)| {
                    let mut row = vec![Value::String((*k).clone())];
                    row.extend(v.iter().cloned());
                    py::dumps(&Value::Array(row)) + "\n"
                })
                .collect();
            std::fs::write(&file, text).unwrap();
            println!("recorded {command:8} {} cases{}", rows.len(), skipped_note(skip.len()));
            continue;
        }
        let recorded: HashMap<&str, &Vec<Value>> = then.iter().map(|(k, v)| (k.as_str(), v)).collect();
        let keys: HashSet<&str> = now.iter().map(|(k, _, _)| k.as_str()).chain(skip.iter().map(String::as_str)).collect();
        let differ: Vec<_> = now.iter().filter(|(k, v, _)| recorded.get(k.as_str()).is_some_and(|r| *r != v)).collect();
        let new: Vec<&String> = now.iter().filter(|(k, _, _)| !recorded.contains_key(k.as_str())).map(|(k, _, _)| k).collect();
        let gone: Vec<&String> =
            if opts.only.is_some() { vec![] } else { then.iter().filter(|(k, _)| !keys.contains(k.as_str())).map(|(k, _)| k).collect() };
        let cut = |v: &Value| -> String {
            let s = match v {
                Value::String(s) => s.clone(),
                other => py::dumps(other), // `str()` of a list of exit codes reads the same
            };
            py::str_repr(&s.chars().take(700).collect::<String>())
        };
        for (k, v, whole) in differ.iter().take(opts.show) {
            println!("--- jotjam {k}");
            let was = recorded[k.as_str()];
            for (i, what) in ["exit", "stdout", "stderr", "files"].iter().enumerate() {
                let (x, y) = (&was[i], &v[i]);
                if x != y {
                    let shown = if x.as_str().is_some_and(|s| s.starts_with('<')) { &whole[i] } else { y };
                    println!("  {what}: recorded {}\n  {what}: now      {}", cut(x), cut(shown));
                }
            }
        }
        for (what, keys) in [("not recorded (run with --record once the answer is checked)", &new), ("recorded, and no case now", &gone)] {
            for k in keys.iter().take(opts.show) {
                println!("--- jotjam {k}\n  {what}");
            }
        }
        failed += differ.len() + new.len() + gone.len();
        let bad = !differ.is_empty() || !new.is_empty() || !gone.is_empty() || !unrecorded.is_empty();
        println!(
            "{} {command:8} {}/{} cases{}{}{}",
            if bad { "DIFFER" } else { "same  " },
            now.len() - differ.len() - new.len(),
            now.len(),
            if new.is_empty() { String::new() } else { format!(", {} not recorded", new.len()) },
            if gone.is_empty() { String::new() } else { format!(", {} gone", gone.len()) },
            skipped_note(skip.len()),
        );
    }
    if failed > 0 { 1 } else { 0 }
}

/// What the summary line says of the cases this folder could not run.
fn skipped_note(n: usize) -> String {
    if n == 0 { String::new() } else { format!(", {n} skipped: they need a folder that keeps a.md and A.md apart") }
}

fn check() -> i32 {
    let opts = options();
    let modules = cases::all();
    let known: Vec<&str> = modules.iter().map(|(name, _)| *name).collect();
    let mut commands: Vec<String> = if opts.commands.is_empty() {
        let mut all: Vec<String> = known.iter().map(|s| s.to_string()).collect();
        all.sort();
        all
    } else {
        opts.commands.clone()
    };
    if !opts.commands.is_empty() && !commands.iter().any(|c| known.contains(&c.as_str())) {
        // `cargo test NAME` hands every test its NAME: one that names no command checks nothing here
        println!("check: no command with cases among {commands:?}: nothing checked");
        return 0;
    }
    commands.dedup();
    let tmp = run::mkdtemp("tmp");
    let (shop, general) = (tmp.join("shop"), tmp.join("general"));
    write_shelf(&shop, &bytes_of(sample::shop()), "sample");
    write_shelf(&general, &bytes_of(sample::general()), "sample");
    // the shelves as written, kept apart: an isolated case takes its copy from here, never from the shelves the other
    // cases' jotjams are reading (git's index.lock comes and goes there, and a copy would trip on it)
    let start = tmp.join("start");
    for shelf in ["shop", "general"] {
        run::copytree(tmp.join(shelf), start.join(shelf));
    }
    let registry = tmp.join("registry");
    std::fs::write(&registry, format!("shop = {}\ngeneral = {}\n", shop.display(), general.display())).unwrap();
    let mut base = run::environ().with([
        ("JOTJAM_SHELVES", registry.to_string_lossy().as_ref()),
        ("JOTJAM_THAI", "off"),
        ("TZ", "UTC"),
        ("JOTJAM_TODAY", DAY),
        ("JOTJAM_LEXICON", root().join("tests").join("lexicon.md").to_string_lossy().as_ref()),
        // no git config of the machine: Apple's git sets init.defaultBranch=main at its system level
        ("GIT_CONFIG_GLOBAL", "/dev/null"),
        ("GIT_CONFIG_NOSYSTEM", "1"),
        // the same name on every commit, whatever the machine's git knows of its user
        ("GIT_AUTHOR_NAME", "parity"),
        ("GIT_AUTHOR_EMAIL", "parity@jotjam"),
        ("GIT_COMMITTER_NAME", "parity"),
        ("GIT_COMMITTER_EMAIL", "parity@jotjam"),
    ]);
    for var in ["CLAUDECODE", "BRIDGE_HOP", "JOTJAM_STALE_DAYS", "JOTJAM_CACHE", "JOTJAM_FRESH"] {
        base.remove(var);
    }
    let mut ctx = Context { tmp: tmp.clone(), program: opts.program.clone(), base, start: start.clone(), starts: HashMap::new() };
    let (code, _, err) = run::run(&ctx.program, &["index".to_string()], &ctx.env("rs"), "");
    if code != 0 {
        eprintln!("{} index failed: {err}", ctx.program.display());
        return 2;
    }
    let db = rusqlite::Connection::open(tmp.join("rs").join("index.sqlite")).unwrap();
    let notes: Vec<(String, String)> = db
        .prepare("select shelf, rel from note order by 1, 2")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    drop(db);
    let sample = sample::Sample::new(notes);
    // a folder that folds case (macOS's by default) makes `a.md` and `A.md` one file: the cases that need two are
    // skipped there, their records kept
    std::fs::write(tmp.join(".fold-probe"), "").unwrap();
    let folds_case = tmp.join(".FOLD-PROBE").exists();
    let mut todo: Vec<Todo> = Vec::new();
    let mut skipped: Vec<(&str, Case)> = Vec::new();
    let mut missing = Vec::new();
    for c in &commands {
        let Some((command, module)) = modules.iter().find(|(name, _)| *name == c.as_str()) else {
            missing.push(c.clone());
            continue;
        };
        if let Some(notes) = module.notes {
            // these cases start from the sample and their own notes
            assert!(module.isolated, "cases/{command}.rs: notes take isolated");
            let here = tmp.join(format!("start-{command}"));
            for (shelf, more) in notes() {
                run::copytree(start.join(shelf), here.join(shelf));
                if !more.is_empty() {
                    write_shelf(&here.join(shelf), &more, "notes of the cases");
                }
            }
            ctx.starts.insert(command.to_string(), here);
        }
        for case in (module.cases)(&sample) {
            let said: String = case.argv.steps().iter().flat_map(|s| s.iter().map(String::as_str)).collect::<Vec<_>>().join(" ")
                + &match &case.stdin {
                    Stdin::One(s) => s.clone(),
                    Stdin::Each(texts) => texts.concat(),
                };
            if opts.only.as_ref().is_none_or(|only| said.contains(only.as_str())) {
                if case.case_sensitive && folds_case {
                    skipped.push((command, case));
                } else {
                    todo.push(Todo { command, case, module });
                }
            }
        }
    }
    // eight at a time, as the cases ran in Python's thread pool; each in its own slot of the results
    let next = AtomicUsize::new(0);
    let slots: Vec<std::sync::Mutex<Option<Got>>> = todo.iter().map(|_| std::sync::Mutex::new(None)).collect();
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| loop {
                let k = next.fetch_add(1, Ordering::SeqCst);
                if k >= todo.len() {
                    break;
                }
                let got = ctx.one(k, &todo[k]);
                *slots[k].lock().unwrap() = Some(got);
            });
        }
    });
    let results: Vec<(&str, &Case, Got)> =
        todo.iter().zip(slots).map(|(t, slot)| (t.command, &t.case, slot.into_inner().unwrap().unwrap())).collect();
    golden(&opts, &results, &skipped, &commands, &missing, &tmp)
}

fn main() {
    let done = std::panic::catch_unwind(check);
    run::remove_all();
    std::process::exit(done.unwrap_or(2));
}
