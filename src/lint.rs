//! Checking: what in a note would mislead a reader. As `kb/lint.py`.

use crate::base::fence_end;
use crate::codes::{undefined_codes, undefined_line};
use crate::common::{bad_in, clean, date_days, fail, is_reference, scoped, today};
use crate::graph::LINK;
use crate::index::Library;
use crate::lexicon::Lexicon;
use crate::note::Note;
use crate::py;
use crate::read::{library, Cmd};
use crate::text::{fancy, lower_str};
use indexmap::IndexSet;
use regex::Regex;
use rusqlite::types::Value;
use std::collections::HashMap;
use std::sync::{LazyLock, OnceLock};

/// (line or 0, kind, detail) of one thing a reader of a note would be misled by.
pub type Problem = (usize, &'static str, String);

/// Python's `\w`, inside a character class: a letter, a number or `_` (a combining mark is none).
const W: &str = r"\p{L}\p{N}_";
/// Python's `\s`, inside a character class: what `str.isspace()` takes, \x1c-\x1f too.
const S: &str = r"\t-\r\x1c-\x1f \x{85}\x{a0}\x{1680}\x{2000}-\x{200a}\x{2028}\x{2029}\x{202f}\x{205f}\x{3000}";
/// `[a-z]` (or `[A-Z]`) under Python's `(?i)`, inside a character class: the 52 letters and the four others whose
/// lower case is one of them (İ ı ſ and the Kelvin sign). Rust's `(?i)` takes only the last two.
const L: &str = r"A-Za-z\x{130}\x{131}\x{17f}\x{212a}";

/// `BARE_LINK` of jotjam/base.py, on one line: `key: [[note]]` or `- [[note]]`, which YAML reads as a list.
static BARE_LINK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"^(?:[A-Za-z_][{W}-]*:|[{S}]*-)[ \t]*\[\[[^\n]*\]\][ \t]*$")).unwrap());
/// `SECTION` of jotjam/base.py: the date of a section an agent added.
static SECTION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^## (\d{4}-\d{2}-\d{2}) · from ").unwrap());

/// Python's `\w` of one character.
fn is_word(c: char) -> bool {
    static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!("[{W}]")).unwrap());
    if c.is_ascii() { c.is_ascii_alphanumeric() || c == '_' } else { WORD.is_match(c.encode_utf8(&mut [0; 4])) }
}

/// Python's `\b` at byte `at` of a line: a letter, digit or `_` on one side only. Rust's `\b` is not it: Rust's
/// `\w` takes a Thai vowel or tone mark as part of a word.
fn word_edge(line: &str, at: usize) -> bool {
    line[..at].chars().next_back().is_some_and(is_word) != line[at..].chars().next().is_some_and(is_word)
}

/// The first word edge after the character at byte `at`, short of the line's end (no secret starts there).
fn next_edge(line: &str, at: usize) -> Option<usize> {
    let mut rest = line[at..].char_indices();
    let first = is_word(rest.next()?.1);
    rest.find(|(_, c)| is_word(*c) != first).map(|(k, _)| at + k)
}

/// How a secret's pattern is decided on a line where its `core` matches.
enum Rest {
    /// The core is the whole pattern.
    Nothing,
    /// `\b` before the core, and after it when `end`. The search goes to every edge the core can start at, in order,
    /// so no start is missed because a longer match began before it; a core with `end` has one length only.
    Edges { end: bool },
    /// The pattern with its look-arounds, by fancy_regex: built when a line first needs it.
    Whole(String, OnceLock<fancy_regex::Regex>),
}

/// What a secret looks like: what to call it and its pattern, as `core` — the pattern less its `\b` and
/// look-arounds, so a text the core does not match holds no such secret — and the rest.
struct Secret {
    what: &'static str,
    core: Regex,
    rest: Rest,
}

impl Secret {
    fn is_in(&self, line: &str) -> bool {
        match &self.rest {
            Rest::Nothing => self.core.is_match(line),
            Rest::Edges { end } => {
                let mut from = 0;
                while let Some(m) = self.core.find_at(line, from) {
                    if word_edge(line, m.start()) && (!end || word_edge(line, m.end())) {
                        return true;
                    }
                    // a match starts at an edge or not at all: on to the next one
                    let Some(next) = next_edge(line, m.start()) else { break };
                    from = next;
                }
                false
            }
            Rest::Whole(source, built) => {
                self.core.is_match(line)
                    && built.get_or_init(|| fancy(source)).is_match(line).unwrap_or(false)
            }
        }
    }
}

/// Lower-case words of a pattern as Python's `(?i)` matches each letter: either case, and for i, s and k the
/// letters whose lower case they are.
fn any_case(words: &str) -> String {
    let mut out = String::new();
    for c in words.chars() {
        match c {
            'i' => out.push_str(r"[iI\x{130}\x{131}]"),
            's' => out.push_str(r"[sS\x{17f}]"),
            'k' => out.push_str(r"[kK\x{212a}]"),
            c if c.is_ascii_lowercase() => out.extend(['[', c, c.to_ascii_uppercase(), ']']),
            c => out.push(c),
        }
    }
    out
}

/// `SECRETS` of jotjam/read.py, in its order: a line is called by the first it matches. Each pattern is Python's with
/// its `\b` taken out into `Rest::Edges`, and `\s` written as Python's class.
static SECRETS: LazyLock<Vec<Secret>> = LazyLock::new(|| {
    let secret = |what, core: &str, rest| Secret { what, core: Regex::new(core).unwrap(), rest };
    let (start, both) = (|| Rest::Edges { end: false }, || Rest::Edges { end: true });
    // a value after `password:` that reads like one: ASCII, six or more, with a digit or a sign — or a long word
    let keys = any_case("password|passwd|secret|api[_-]?key|access[_-]?token|client[_-]?secret");
    let password = format!(
        r#"(?:(?<![{L}])(?:{keys})(?![{L}])|รหัสผ่าน)["']?[{S}]*[:=][{S}]*["']?(?:(?=[!#%&+\-./0-9=?@{L}^_~]*[0-9!#%&+/=?@^~])[!#%&+\-./0-9=?@{L}^_~]{{6,}}|[{L}]{{16,}})"#
    );
    vec![
        secret("a private key", r"-----BEGIN [A-Z ]*PRIVATE KEY-----", Rest::Nothing),
        secret("an AWS access key", r"(?:AKIA|ASIA)[0-9A-Z]{16}", both()),
        secret("a GitHub token", r"gh[pousr]_[A-Za-z0-9]{36,}|github_pat_[A-Za-z0-9_]{40,}", start()),
        secret("a Slack token", r"xox[abprs]-[A-Za-z0-9-]{10,}", start()),
        secret("a Google API key", r"AIza[0-9A-Za-z_-]{35}", both()),
        secret("an API key", r"(?:sk|pk|rk)_(?:live|test)_[A-Za-z0-9]{16,}|sk-[A-Za-z0-9_-]{20,}", start()),
        secret("a JWT", r"eyJ[A-Za-z0-9_-]{10,}\.eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}", start()),
        secret("a password in a URL", &format!(r"[a-z][a-z0-9+.-]*://[^{S}/:@\[\]]+:[^{S}/@]+@"), start()),
        secret("a password or key", &format!(r#"(?:{keys}|รหัสผ่าน)["']?[{S}]*[:=]"#), Rest::Whole(password, OnceLock::new())),
    ]
});

/// `CONTROL` of jotjam/base.py: a character a reader does not see, or that moves what is read.
fn is_control(c: char) -> bool {
    matches!(c, '\x00'..='\x08' | '\x0b'..='\x1f' | '\x7f'..='\u{9f}' | '\u{2028}' | '\u{2029}' | '\u{202a}'..='\u{202e}'
        | '\u{2066}'..='\u{2069}' | '\u{200e}' | '\u{200f}' | '\u{061c}' | '\u{2060}'..='\u{2064}' | '\u{feff}'
        | '\u{206a}'..='\u{206f}' | '\u{fff9}'..='\u{fffb}' | '\u{180e}')
}

/// (line, what) for each line that looks like it holds a secret; the value itself is never repeated.
pub fn secrets_in(text: &str) -> Vec<(usize, &'static str)> {
    let mut out = Vec::new();
    // a secret is within one line, so a kind whose core is nowhere in the text is in none of its lines
    let kinds: Vec<&Secret> = SECRETS.iter().filter(|s| s.core.is_match(text)).collect();
    if kinds.is_empty() {
        return out;
    }
    for (k, line) in py::splitlines(text).into_iter().enumerate() {
        if let Some(s) = kinds.iter().find(|s| s.is_in(line)) {
            out.push((k + 1, s.what));
        }
    }
    out
}

/// A date as `datetime.date.fromisoformat` takes one written YYYY-MM-DD (ASCII digits, a day the calendar has).
pub fn is_date(value: &str) -> bool {
    let shaped = value.len() == 10
        && value.bytes().enumerate().all(|(k, b)| if k == 4 || k == 7 { b == b'-' } else { b.is_ascii_digit() });
    shaped && date_days(value).is_some()
}

/// What `parse` would pass over in silence: an unclosed fence, a line it cannot read, nested YAML.
pub fn frontmatter_problems(text: &str) -> Vec<Problem> {
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    if !text.starts_with("---\n") {
        return Vec::new();
    }
    let Some((end, _)) = fence_end(&text, 4) else {
        return vec![(1, "frontmatter", "no closing --- line: jotjam reads the whole file as text".into())];
    };
    let mut out: Vec<Problem> = Vec::new();
    let mut keyed = false;   // a key was read: a `- item` line after it is its list
    for (k, line) in py::splitlines(&text[4..end]).into_iter().enumerate() {
        let i = k + 2;
        let rest = py::lstrip(line);
        if rest.is_empty() || rest.starts_with('#') {
            continue;
        }
        if BARE_LINK.is_match(line) {
            out.push((i, "frontmatter", "a link in a value needs quotes (\"[[note]]\"): YAML reads [[note]] as a list".into()));
        }
        // `^\s*-\s+`
        if keyed && rest.strip_prefix('-').is_some_and(|after| after.chars().next().is_some_and(py::is_space)) {
            continue;
        }
        let key = line.split_once(':').map(|(key, _)| key);
        if line.chars().next().is_some_and(py::is_space) {
            out.push((i, "frontmatter", "nested YAML: jotjam reads flat `key: value` and lists only".into()));
        } else if key.is_none_or(|key| py::strip(key).is_empty()) {
            out.push((i, "frontmatter", "not `key: value`: jotjam skips this line".into()));
        } else {
            keyed = true;
        }
    }
    out
}

/// `str(e)` of the OSError Python raises for a file it cannot read: `[Errno 13] Permission denied: '/path'`.
fn os_error(e: &std::io::Error, path: &std::path::Path) -> String {
    let said = e.to_string();
    match e.raw_os_error() {
        Some(code) => format!(
            "[Errno {code}] {}: {}",
            said.strip_suffix(&format!(" (os error {code})")).unwrap_or(&said),
            py::repr(&path.to_string_lossy())
        ),
        None => said,
    }
}

fn text(s: &str) -> Value {
    Value::Text(s.to_string())
}

/// (line or 0, kind, detail) for one note, its links resolved through the index.
pub fn problems(n: &Note, lib: &Library) -> Vec<Problem> {
    let raw = match std::fs::read(&n.path) {
        Ok(raw) => raw,
        Err(e) => return vec![(0, "read", os_error(&e, &n.path))],
    };
    let Ok(text_) = String::from_utf8(raw) else {
        return vec![(0, "encoding", "not UTF-8: jotjam reads it with replacement characters".into())];
    };
    let text_ = text_.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let mut out = frontmatter_problems(&text_);
    for (k, line) in py::splitlines(&text_).into_iter().enumerate() {
        if line.chars().any(is_control) {
            out.push((k + 1, "control", "invisible or control characters (a bidi override hides what is read)".into()));
        }
    }
    for (i, what) in secrets_in(&text_) {
        out.push((i, "secret", format!("looks like {what}: take it out, and out of git history once committed")));
    }
    let today = today();
    let as_of = n.meta.text_or_empty("as_of");
    if !as_of.is_empty() && !is_date(&as_of) {
        out.push((0, "as_of", format!("{} is not a date YYYY-MM-DD", py::repr(&as_of))));
    }
    let body = n.body();
    let dated = is_date(&as_of).then_some(as_of.as_str());
    for d in dated.into_iter().chain(SECTION.captures_iter(body).map(|c| c.get(1).unwrap().as_str())) {
        if d > today.as_str() {
            out.push((0, "as_of", format!("{d} is in the future")));
        }
    }
    for link in n.links.iter().collect::<IndexSet<_>>() {
        let found = lib.matches(link, Some(&n.shelf));
        if found.len() > 1 {
            out.push((0, "link", format!(
                "[[{link}]] means {} notes: {} — link by shelf:path",
                found.len(),
                found.iter().take(4).map(|f| f.ref_.as_str()).collect::<Vec<_>>().join(", ")
            )));
        }
    }
    for value in n.meta.list("superseded_by") {
        let mut names: Vec<&str> = LINK.captures_iter(&value).map(|c| c.get(1).unwrap().as_str()).collect();
        if names.is_empty() {
            names.push(&value);
        }
        if !names.iter().any(|name| !lib.matches(py::strip(name), Some(&n.shelf)).is_empty()) {
            out.push((0, "superseded", format!("superseded_by {} names no note", py::repr(&value))));
        }
    }
    let title = n.meta.get("title").filter(|v| v.truthy()).map(|v| v.text());
    let declared = title.into_iter().chain(n.meta.list("aliases").into_iter().filter(|a| !a.is_empty()));
    for name in declared.map(|d| lower_str(&d)).collect::<IndexSet<_>>() {
        let others: Vec<String> = lib
            .strings(
                "select note.rel from name join note on note.id = name.id where name.name = ? and note.shelf = ? \
                 and note.id != ? order by note.rel",
                &[text(&name), text(&n.shelf), Value::Integer(n.id)],
            )
            .into_iter()
            .map(|rel| format!("{}:{rel}", n.shelf))
            .collect();
        if !others.is_empty() {
            let shown = others.iter().take(4).map(String::as_str).collect::<Vec<_>>().join(", ");
            out.push((0, "name", format!("{} is also the name of {shown}", py::repr(&name))));
        }
    }
    if !is_reference(n) {   // a glossary or a map is where codes are defined, not used
        let codes = undefined_codes(lib, body, &n.shelf, &n.rel, Some(n.raw()));
        if !codes.is_empty() {
            out.push((0, "code", undefined_line(&codes)));
        }
    }
    out
}

/// A confirmed group so big that a word likely joins two meanings, and a block that a group contradicts.
pub fn dictionary_problems(lib: &Library) -> Vec<(&'static str, String)> {
    let groups = Lexicon::new(lib).groups(false);
    let mut out = Vec::new();
    for g in &groups {
        if g.len() > 12 {
            out.push(("group", format!(
                "{} … holds {} words: does one word join two meanings? `a != b` in a glossary keeps two apart",
                g[..6].join(" = "),
                g.len()
            )));
        }
    }
    let group_of: HashMap<&str, usize> = groups.iter().enumerate().flat_map(|(k, g)| g.iter().map(move |w| (w.as_str(), k))).collect();
    let blocks = lib.rows("select distinct a, b from block where a < b", &[], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)));
    for (a, b) in blocks {
        if let Some(k) = group_of.get(a.as_str()) {
            if group_of.get(b.as_str()) == Some(k) {
                out.push(("block", format!("{a} != {b}, yet aliases or a glossary say they mean the same (the block wins)")));
            }
        }
    }
    out
}

pub fn cmd_lint(args: &[String]) -> Cmd {
    let (at, args) = scoped(args);
    let Ok(at) = at else { return Ok(bad_in()) };
    if !args.is_empty() {
        return Ok(fail("usage: jotjam lint [--in SHELF[:PATH]]", 64));
    }
    let lib = match library() {
        Ok(lib) => lib,
        Err(code) => return Ok(code),
    };
    let (mut found, mut seen) = (0, 0);
    for n in lib.all(&at) {
        seen += 1;
        for (line, kind, detail) in problems(&n, &lib) {
            let at_line = if line > 0 { format!(":{line}") } else { String::new() };
            println!("{}{at_line}\t{kind}\t{}", n.ref_, clean(&detail));
            found += 1;
        }
    }
    if at.is_none() {
        for (kind, detail) in dictionary_problems(&lib) {
            println!("dictionary\t{kind}\t{}", clean(&detail));
            found += 1;
        }
    }
    let count = if found > 0 { found.to_string() } else { "no".to_string() };
    eprintln!("jotjam: {seen} notes, {count} problem{}", if found == 1 { "" } else { "s" });
    Ok(if found > 0 { 1 } else { 0 })
}
