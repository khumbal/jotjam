//! What every command shares: its options, its JSON, tokens, dates, and text made safe for a context.

use crate::base::{is_thai, shelves};
use crate::index::index_path;
use crate::lexicon::Partner;
use crate::note::Note;
use crate::py;
use crate::search::Where;
use regex::Regex;
use serde_json::{json, Map, Value};
use std::io::Write;
use std::sync::LazyLock;

pub const DEFUSED: &str = "[\u{200b}[";

static OUR_TAGS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)<(/?)(library_context|guidance|also_searched|terms|term|map|note|section|omitted|meta|route|coverage|ask|review)\b").unwrap()
});

pub fn fail(message: &str, code: i32) -> i32 {
    eprintln!("jotjam: {message}");
    code
}

/// Text an agent wrote, safe to show the owner: no terminal escapes, Unix line ends.
pub fn clean(text: &str) -> String {
    text.trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .chars()
        .filter(|c| {
            !matches!(c, '\x00'..='\x08' | '\x0b'..='\x1f' | '\x7f'..='\u{9f}' | '\u{2028}' | '\u{2029}' | '\u{202a}'..='\u{202e}'
                | '\u{2066}'..='\u{2069}' | '\u{200e}' | '\u{200f}' | '\u{061c}' | '\u{2060}'..='\u{2064}' | '\u{feff}'
                | '\u{206a}'..='\u{206f}' | '\u{fff9}'..='\u{fffb}' | '\u{180e}')
        })
        .collect()
}

/// `[[` before a capital, taken apart: a note quoting a bridge marker ([[DONE]]) must not read as one.
fn defuse(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(k) = rest.find("[[") {
        let after = &rest[k + 2..];
        out.push_str(&rest[..k]);
        out.push_str(if after.chars().next().is_some_and(|c| c.is_ascii_uppercase()) { DEFUSED } else { "[[" });
        rest = after;
    }
    out.push_str(rest);
    out
}

/// A note's text inside a context: no bridge marker, and none of the context's own tags opened or closed.
pub fn neutral(text: &str) -> String {
    OUR_TAGS.replace_all(&defuse(text), "&lt;$1$2").into_owned()
}

/// A value inside a tag's attribute.
pub fn attr(value: &str) -> String {
    defuse(value).replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;").replace('>', "&gt;")
}

/// An estimate of a model's tokens: about four English letters a token, about two Thai.
pub fn tokens_of(text: &str) -> usize {
    let (mut thai, mut all) = (0, 0);
    for c in text.chars() {
        all += 1;
        if is_thai(c) {
            thai += 1;
        }
    }
    (thai + 1) / 2 + (all - thai + 3) / 4
}

/// `ราคา = price = pricing; sla ≈ service level agreement (abbr); bom = bill of materials [org-a:projects/p1]` —
/// what the dictionary added to a search, and where a word holds when not everywhere.
pub fn described(found: &[(String, Vec<Partner>)]) -> String {
    let at = |p: &Partner| if p.scope.is_empty() { p.word.clone() } else { format!("{} [{}]", p.word, p.scope) };
    let mut parts = Vec::new();
    for (w, others) in found {
        let same: Vec<String> = others.iter().filter(|p| p.kind == "same").map(&at).collect();
        let rest: Vec<String> = others.iter().filter(|p| p.kind != "same").map(|p| format!("{} ({})", at(p), p.kind)).collect();
        let mut part = w.clone();
        if !same.is_empty() {
            part.push_str(" = ");
            part.push_str(&same.join(" = "));
        }
        if !rest.is_empty() {
            part.push_str(" ≈ ");
            part.push_str(&rest.join(", "));
        }
        parts.push(part);
    }
    parts.join("; ")
}

/// A map of a shelf (moc) or a glossary: a way into notes, not a note that answers or sits beside one.
pub fn is_reference(n: &Note) -> bool {
    n.tags.contains("moc") || n.tags.contains("glossary") || n.stem == "glossary"
}

/// The words two titles are compared by: lowercase, two characters or more, without English filler words.
pub fn title_words(s: &str) -> std::collections::HashSet<String> {
    const FILLER: [&str; 10] = ["the", "and", "for", "with", "from", "that", "this", "are", "not", "use"];
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric() && !is_thai(c))
        .filter(|w| w.chars().count() >= 2 && !FILLER.contains(w))
        .map(str::to_string)
        .collect()
}

// --- dates

/// Days from 1970-01-01 to a civil date.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn local_today() -> (i64, i64, i64) {
    // a test fixes the day (JOTJAM_TODAY=2026-11-30), so what it recorded once reads the same on any other
    if let Some(day) = crate::base::env("JOTJAM_TODAY").ok().filter(|d| date_days(d).is_some()) {
        return (day[..4].parse().unwrap_or(1970), day[5..7].parse().unwrap_or(1), day[8..].parse().unwrap_or(1));
    }
    unsafe {
        // the exact clock: time() reads a coarse one, which just after a second begins may still say the one before
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) as libc::time_t;
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&now, &mut tm);
        (tm.tm_year as i64 + 1900, tm.tm_mon as i64 + 1, tm.tm_mday as i64)
    }
}

/// Today, here, as 2026-11-30.
pub fn today() -> String {
    let (y, m, d) = local_today();
    format!("{y:04}-{m:02}-{d:02}")
}

/// A date written YYYY-MM-DD, as days from 1970-01-01; None when it is no date.
pub fn date_days(text: &str) -> Option<i64> {
    let b = text.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' || !text.is_ascii() {
        return None;
    }
    let (y, m, d): (i64, i64, i64) = (text[..4].parse().ok()?, text[5..7].parse().ok()?, text[8..].parse().ok()?);
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let most = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    if !(1..=9999).contains(&y) || !(1..=12).contains(&m) || d < 1 || d > most[(m - 1) as usize] {
        return None;
    }
    Some(days_from_civil(y, m, d))
}

pub fn age_days(as_of: &str) -> Option<i64> {
    let (y, m, d) = local_today();
    Some(days_from_civil(y, m, d) - date_days(as_of)?)
}

pub fn stale_days() -> i64 {
    crate::base::env("JOTJAM_STALE_DAYS").ok().filter(|v| !v.is_empty()).and_then(|v| py::int(&v)).unwrap_or(365)
}

// --- a command's words

/// A word like an option (`--jsno`) that the command does not take: said, never searched for as text.
pub struct Usage(pub String);

/// (the words that may be options, the rest from `--` on): after `--` every word is text.
fn opts(args: &[String]) -> (&[String], &[String]) {
    let i = args.iter().position(|a| a == "--").unwrap_or(args.len());
    (&args[..i], &args[i..])
}

pub fn flag(args: &[String], name: &str) -> (bool, Vec<String>) {
    let (head, rest) = opts(args);
    (head.iter().any(|a| a == name), head.iter().filter(|a| *a != name).chain(rest.iter()).cloned().collect())
}

/// The words a command reads as text, once it has taken its own options. `--` ends the options; before it, a word
/// that starts with `--` is an option this command does not take.
pub fn free_text(args: &[String]) -> Result<String, Usage> {
    let (head, rest) = opts(args);
    if let Some(odd) = head.iter().find(|a| a.starts_with("--")) {
        return Err(Usage(odd.clone()));
    }
    Ok(head.iter().chain(rest.iter().skip(1)).cloned().collect::<Vec<_>>().join(" "))
}

/// (the value after `name`, the other args); (None, args) when it is not there, ("", …) when it has no value.
pub fn option(args: &[String], name: &str) -> (Option<String>, Vec<String>) {
    let (head, rest) = opts(args);
    let Some(i) = head.iter().position(|a| a == name) else { return (None, args.to_vec()) };
    let value = head.get(i + 1).cloned().unwrap_or_default();
    (Some(value), head[..i].iter().chain(head.iter().skip(i + 2)).chain(rest.iter()).cloned().collect())
}

/// Every value after a repeatable `name` option before `--`, and the remaining args.
pub fn options(args: &[String], name: &str) -> (Vec<String>, Vec<String>) {
    let (head, rest) = opts(args);
    let (mut vals, mut kept) = (Vec::new(), Vec::new());
    let mut i = 0;
    while i < head.len() {
        if head[i] == name {
            if let Some(v) = head.get(i + 1) {
                vals.push(v.clone());
                i += 2;
            } else {
                vals.push(String::new());
                i += 1;
            }
        } else {
            kept.push(head[i].clone());
            i += 1;
        }
    }
    kept.extend(rest.iter().cloned());
    (vals, kept)
}

/// `--in SHELF[:PATH]` → Ok(the scope, or None) and the rest of the words; Err for an unknown shelf.
pub fn scoped(args: &[String]) -> (Result<Where, ()>, Vec<String>) {
    let (at, rest) = option(args, "--in");
    let Some(at) = at else { return (Ok(None), rest) };
    let (shelf, folder) = at.split_once(':').unwrap_or((&at, ""));
    if !shelves().iter().any(|(n, _)| n == shelf) {
        return (Err(()), rest);
    }
    (Ok(Some((shelf.to_string(), folder.trim_matches('/').to_string()))), rest)
}

pub fn bad_in() -> i32 {
    let names: Vec<String> = shelves().into_iter().map(|(n, _)| n).collect();
    fail(&format!("--in takes a shelf ({}), optionally :folder", if names.is_empty() { "none registered".into() } else { names.join(", ") }), 64)
}

// --- JSON

/// Compact: an agent pays per token.
pub fn emit_json(value: &Value) {
    println!("{}", serde_json::to_string(value).unwrap_or_default());
}

/// `round(x, 3)`: the nearest three-place decimal to the number as it is held (a tie in the written number is
/// rarely one in the held one), as Python rounds.
pub fn round3(x: f64) -> f64 {
    format!("{x:.3}").parse().unwrap_or(x)
}

/// A note for a program: its ref, title, date, age and staleness, then what the command adds.
pub fn note_json(note: &Note, more: Vec<(&str, Value)>) -> Value {
    let as_of = note.as_of();
    let days = age_days(&as_of);
    let mut out = Map::new();
    out.insert("ref".into(), json!(note.ref_));
    out.insert("title".into(), json!(note.title));
    out.insert("as_of".into(), json!(as_of));
    out.insert("age_days".into(), json!(days));
    out.insert("stale".into(), json!(days.is_some_and(|d| d > stale_days())));
    for (k, v) in more {
        out.insert(k.into(), v);
    }
    Value::Object(out)
}

// --- what searches lacked

pub fn gaps_file() -> Option<std::path::PathBuf> {
    let path = index_path();
    if path == ":memory:" { None } else { Some(std::path::Path::new(&path).with_file_name("gaps.tsv")) }
}

/// A search that found fewer than three notes is noted beside the index (the question only, on this machine), so
/// `jotjam dict --gaps` can show what the library lacks words for.
pub fn log_gap(query: &str, hits: usize) {
    if hits < 3 {
        noted(gaps_file(), &hits.to_string(), query);
    }
}

/// A context that found notes and still said the library may not answer is a gap too (`weak` where the hits go).
pub fn log_weak(query: &str) {
    noted(gaps_file(), "weak", query);
}

/// A section an agent went on to read after a context, in one session of `jotjam mcp`, is noted beside the gaps
/// (`used.tsv`: the day, the note and its sections, the question): `jotjam dict --gaps` lists them, the questions
/// a note turned out to answer.
pub fn log_used(query: &str, what: &str) {
    noted(gaps_file().map(|f| f.with_file_name("used.tsv")), &py::squeeze(&clean(what)), query);
}

/// One line `day, what, the question` at the end of a file beside the index; past a megabyte its last 5000 stay.
fn noted(file: Option<std::path::PathBuf>, what: &str, query: &str) {
    let Some(f) = file else { return };
    if py::strip(query).is_empty() {
        return;
    }
    if std::fs::metadata(&f).is_ok_and(|m| m.len() > 1_000_000) {
        if let Ok(text) = std::fs::read_to_string(&f) {
            let lines: Vec<&str> = text.split_inclusive('\n').collect();
            let _ = std::fs::write(&f, lines[lines.len().saturating_sub(5000)..].concat());
        }
    }
    if let Ok(mut out) = std::fs::OpenOptions::new().append(true).create(true).open(&f) {
        // the line whole, in one write: several kbs append to this file at once
        let query: String = py::squeeze(&clean(query)).chars().take(500).collect();
        let _ = out.write_all(format!("{}\t{}\t{}\n", today(), what, query).as_bytes());
    }
}
