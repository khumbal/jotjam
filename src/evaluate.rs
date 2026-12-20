//! Measuring the finding on questions whose answers are known. As `kb/evaluate.py`.

use crate::common::{bad_in, clean, emit_json, fail, flag, free_text, option, scoped};
use crate::context::{budget_of, build_context, CONTEXT_BUDGET, ROUTE_MOST};
use crate::lexicon::Lexicon;
use crate::py;
use crate::read::{library, Cmd};
use crate::recall::os_error_name;
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;

/// An expected note counts as found within this many of `jotjam find`.
const EVAL_TOP: usize = 5;

/// [(line number, question, the notes expected — none: the library should not know)] of a questions file: one
/// `question => note[, note]` a line, a note by shelf:path, name or alias; `question => -` for a question the
/// library should say it cannot answer. Blank lines and lines starting with # are skipped; a line with no `=>`
/// is an error (None in place of the notes).
pub fn eval_cases(text: &str) -> Vec<(usize, String, Option<Vec<String>>)> {
    let mut out = Vec::new();
    let text = clean(text);
    for (k, line) in py::splitlines(&text).into_iter().enumerate() {
        let line = py::strip(line);
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        // `^(.*?)\s*=>\s*(.*)$`: what is before the first `=>`, and what is after it
        let sides = line.split_once("=>").map(|(question, notes)| (py::strip(question), py::strip(notes)));
        let Some((question, notes)) = sides.filter(|(question, notes)| !question.is_empty() && !notes.is_empty()) else {
            out.push((k + 1, line.to_string(), None));
            continue;
        };
        let names: Vec<String> = notes.split(',').map(py::strip).filter(|x| !x.is_empty()).map(str::to_string).collect();
        out.push((k + 1, question.to_string(), Some(if names == ["-"] { Vec::new() } else { names })));
    }
    out
}

/// A path as Python's `Path` holds it: no `/` at its end or doubled, no `.` part (`good.txt/` is the file).
fn py_path(path: &str) -> String {
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
    let root = match path.len() - path.trim_start_matches('/').len() {
        0 => "",
        2 => "//",
        _ => "/",
    };
    if root.is_empty() && parts.is_empty() { ".".into() } else { format!("{root}{}", parts.join("/")) }
}

/// One question of the file, as it went.
struct Row {
    line: usize,
    question: String,
    expects: Option<Vec<String>>,
    rank: Option<usize>,
    shown: bool,
    ok: bool,
    why: String,
    /// Whether the context said the library may not answer; None for a question that was never asked.
    weak: Option<bool>,
}

impl Row {
    fn json(&self) -> Value {
        let mut out = Map::new();
        out.insert("line".into(), json!(self.line));
        out.insert("question".into(), json!(self.question));
        out.insert("expects".into(), json!(self.expects));
        out.insert("rank".into(), json!(self.rank));
        out.insert("shown".into(), json!(self.shown));
        out.insert("ok".into(), json!(self.ok));
        out.insert("why".into(), json!(self.why));
        if let Some(weak) = self.weak {
            out.insert("weak".into(), json!(weak));
        }
        Value::Object(out)
    }
}

/// How well the library finds what it should, measured on questions whose answers are known: for each line
/// `question => note` of the file, where the note comes in `jotjam find` and whether `jotjam context` shows it within
/// the budget; for `question => -`, whether the context says the library does not answer. A question passes when
/// a note it expects is in the first 5 found and is shown (or, for `-`, when nothing is claimed to answer). Exit 1
/// when any fails: run it before and after a change to the notes, the glossaries or jotjam itself.
pub fn cmd_eval(args: &[String]) -> Cmd {
    let (as_json, args) = flag(args, "--json");
    let (budget, args) = option(&args, "--budget");
    let (at, args) = scoped(&args);
    let Ok(at) = at else { return Ok(bad_in()) };
    let path = py::strip(&free_text(&args)?).to_string();
    let tokens = budget.as_deref().map(budget_of);
    if path.is_empty() || tokens == Some(None) {
        return Ok(fail(
            "usage: jotjam eval [--in SHELF[:PATH]] [--budget TOKENS] [--json] <file>   (lines: question => note[, note] | question => -)",
            64,
        ));
    }
    // the file as Python's text mode reads it: UTF-8 or nothing, every line end a `\n`
    let text = match std::fs::read(py_path(&path)) {
        Ok(raw) => match String::from_utf8(raw) {
            Ok(text) => text.replace("\r\n", "\n").replace('\r', "\n"),
            Err(_) => return Ok(fail(&format!("{path}: UnicodeDecodeError"), 1)),
        },
        Err(e) => return Ok(fail(&format!("{path}: {}", os_error_name(&e)), 1)),
    };
    let cases = eval_cases(&text);
    if cases.is_empty() {
        return Ok(fail(&format!("{path}: no `question => note` lines"), 1));
    }
    let lib = match library() {
        Ok(lib) => lib,
        Err(code) => return Ok(code),
    };
    lib.meaning.set(true);
    let (lexicon, budget) = (Lexicon::new(&lib), tokens.flatten().unwrap_or(CONTEXT_BUDGET));
    let mut rows: Vec<Row> = Vec::new();
    for (k, question, names) in cases {
        rows.push(Row { line: k, question, expects: names, rank: None, shown: false, ok: false, why: String::new(), weak: None });
        let row = rows.last_mut().unwrap();
        let Some(names) = &row.expects else {
            row.why = "no `=>` in the line".into();
            continue;
        };
        let mut wanted: BTreeSet<String> = BTreeSet::new();
        for name in names {
            let found = lib.matches(name, None);
            if found.len() != 1 {
                row.why = format!("{name} names {} note", if found.is_empty() { "no" } else { "more than one" });
                break;
            }
            wanted.insert(found[0].ref_.clone());
        }
        if !row.why.is_empty() {
            continue;
        }
        let hits: Vec<String> = lib.search(&row.question, &at, Some(&lexicon), 20).into_iter().map(|(_, n)| n.ref_.clone()).collect();
        let data = build_context(&lib, &row.question, &at, budget, None, ROUTE_MOST, false);
        let weak = data.as_ref().is_some_and(|d| d.coverage.as_ref().is_some_and(|c| c.weak));
        if names.is_empty() {    // the library should not know: nothing found, or a context that says so
            row.ok = data.is_none() || weak;
            if let (false, Some(d)) = (row.ok, &data) {
                let with = |why: &str| -> Vec<&str> {
                    d.notes.iter().filter(|n| n.why.iter().any(|w| w == why)).map(|n| n.ref_.as_str()).collect()
                };
                let (claimed, unshown) = (with("answers the question"), with("match without excerpt"));
                row.why = if claimed.is_empty() && !unshown.is_empty() {
                    format!("matches without excerpt: {}", unshown.join(", "))
                } else {
                    format!("claims an answer: {}", claimed.join(", "))
                };
            }
            continue;
        }
        row.rank = hits.iter().position(|r| wanted.contains(r)).map(|i| i + 1);
        row.shown = data.as_ref().is_some_and(|d| {
            d.notes.iter().any(|n| wanted.contains(&n.ref_) && n.shown == Some(true) && !n.sections.is_empty())
        });
        row.weak = Some(weak);
        row.ok = row.rank.is_some_and(|r| r <= EVAL_TOP) && row.shown && !weak;
        row.why = match row.rank {
            _ if row.ok => String::new(),
            None => "not found".into(),
            Some(r) if r > EVAL_TOP => format!("found at {r}, below the first {EVAL_TOP}"),
            Some(_) if !row.shown => "found, not shown in the context".into(),
            Some(_) => "shown, but the context says the library may not answer".into(),
        };
    }
    let known: Vec<&Row> = rows.iter().filter(|r| r.expects.as_ref().is_some_and(|e| !e.is_empty())).collect();
    let unknown: Vec<&Row> = rows.iter().filter(|r| r.expects.as_ref().is_some_and(|e| e.is_empty())).collect();
    let passed = rows.iter().filter(|r| r.ok).count();
    let first = known.iter().filter(|r| r.rank == Some(1)).count();
    let top = known.iter().filter(|r| r.rank.is_some_and(|k| k <= EVAL_TOP)).count();
    let shown = known.iter().filter(|r| r.shown).count();
    let unknown_said = unknown.iter().filter(|r| r.ok).count();
    if as_json {
        let mut summary = Map::new();
        for (key, n) in [("questions", rows.len()), ("passed", passed), ("first", first), ("top", top), ("shown", shown),
            ("known", known.len()), ("unknown", unknown.len()), ("unknown_said", unknown_said)] {
            summary.insert(key.into(), json!(n));
        }
        let mut out = Map::new();
        out.insert("summary".into(), Value::Object(summary));
        out.insert("rows".into(), Value::Array(rows.iter().map(Row::json).collect()));
        emit_json(&Value::Object(out));
    } else {
        for r in &rows {
            let rank = r.rank.map_or("-".to_string(), |k| k.to_string());
            let why = if r.why.is_empty() { String::new() } else { format!("\t{}", r.why) };
            println!("{}", clean(&format!("{}\t{rank}\t{}{why}", if r.ok { "ok  " } else { "FAIL" }, r.question)));
        }
        let mut line = format!("{passed}/{} passed", rows.len());
        if !known.is_empty() {
            line.push_str(&format!(
                " · of {} with an answer: first {first}, in the first {EVAL_TOP} {top}, shown in the context {shown}",
                known.len()
            ));
        }
        if !unknown.is_empty() {
            line.push_str(&format!(" · of {} the library should not know: said so {unknown_said}", unknown.len()));
        }
        println!("{line}");
    }
    Ok(if passed == rows.len() { 0 } else { 1 })
}
