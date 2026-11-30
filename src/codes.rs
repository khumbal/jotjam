//! Identifiers and codes: what a text names, and whether the library says what each code means.
//! As `kb/codes.py`.

use crate::index::{scope_of, Library};
use crate::note::as_list;
use crate::py;
use crate::search::scope_holds;
use crate::text::{phrase, without_fences};
use fancy_regex::Regex;
use rusqlite::types::Value;
use std::collections::HashMap;
use std::sync::LazyLock;

/// Python's `\w`.
const W: &str = r"\p{L}\p{N}_";

/// A pattern that may go back as often as a long text asks for: at fancy_regex's own limit (a million steps, a
/// few hundred kilobytes of text with no match) a search fails, and `find_iter` then gives that failure for ever.
fn re(pattern: &str) -> Regex {
    fancy_regex::RegexBuilder::new(pattern).backtrack_limit(usize::MAX).build().unwrap()
}

fn full(pattern: &str) -> Regex {
    re(&format!(r"\A(?:{pattern})\z"))
}

static CANDIDATE: LazyLock<Regex> = LazyLock::new(|| re(r"!?[0-9A-Za-z_][0-9A-Za-z_.\-/]*"));
static CODE_FILE: LazyLock<Regex> =
    LazyLock::new(|| full(&format!(r"[{W}-]+\.(?:java|kt|tsx?|jsx?|py|md|sql|xml|json|ya?ml|properties|html)")));
static IDENT: LazyLock<Regex> = LazyLock::new(|| {
    full(&format!(
        r"![0-9]{{2,7}}|[A-Z][A-Z0-9]{{1,9}}-\d{{1,7}}|(?=.*(?:\d[A-Za-z]|[A-Za-z]\d|_|[a-z][A-Z]))[A-Za-z0-9][{W}-]*[A-Za-z0-9]|[A-Z](?:[A-Z0-9]*-)?[A-Z][A-Z0-9]{{2,}}(?:-[A-Z0-9]+)*"
    ))
});
// a code: capitals and digits, both, written as a system, a spec or a tracker writes it (X410R, A24, OD-B1-07,
// EC0003, QC-162); never a word, a number, a field, a file name, a date or a duration
static CODE: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?<![A-Za-z0-9_.@#<-])[A-Z][A-Z0-9]*(?:-[A-Z0-9]+)*(?![A-Za-z0-9_@<-]|[.:][A-Za-z0-9_])"));
// a date, a duration (PT5M), a masked number (XXXX1234), a hex id or a UUID in capitals
static NOT_CODE: LazyLock<Regex> = LazyLock::new(|| {
    full(r".*\d{4}-\d\d-\d\d.*|P(?:T?\d+[YMWDHS])+|.*X{3,}.*|[0-9A-F]{8}(?:-[0-9A-F]{4,})+|[0-9A-F]{12,}")
});
// A1, R12, D-22, D-C3, A24: one note's own label, or a spec's id
static LABEL: LazyLock<Regex> = LazyLock::new(|| full(r"[A-Z]{1,2}-?[A-Z]?\d{1,2}"));
// a bank login (K1234567): a team's own data on its shelf, never on general
static EMPLOYEE: LazyLock<Regex> = LazyLock::new(|| full(r"K\d{7}"));
/// `- QC-<n> : a defect in the tracker` says what every QC-162 is.
const FAMILY: &str = "<n>";
/// Codes a lint row or a refusal names.
const CODES_SHOWN: usize = 12;

fn is(re: &Regex, text: &str) -> bool {
    re.is_match(text).unwrap_or(false)
}

pub fn is_employee(code: &str) -> bool {
    is(&EMPLOYEE, code)
}

fn once(items: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for x in items {
        if !out.contains(&x) {
            out.push(x);
        }
    }
    out
}

/// The words of a text written as a program or a tracker writes them: a field (customerDocId), a constant
/// (ORDER_SUBMITTED), a code with digits (TX120R), an acronym or error code (E-BADMAKERID), a ticket (BUG-740) or
/// an MR (!784), a code file (src/OrderPolicy.java gives OrderPolicy.java). A dotted name counts by its parts.
pub fn identifiers(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for token in CANDIDATE.find_iter(text).flatten() {
        for part in token.as_str().split('/') {
            let part = part.trim_matches(|c| c == '.' || c == '-');
            if is(&CODE_FILE, part) {
                out.push(part.to_string());
                continue;
            }
            for p in part.split('.') {
                if is(&IDENT, p) && (p.chars().count() >= 4 || p.starts_with('!')) {   // not A4
                    out.push(p.to_string());
                }
            }
        }
    }
    once(out)
}

/// The codes a text uses, each once, outside code fences: at least three characters, a capital first, a digit in
/// it. A number, a lower-case id, a constant with no digit (ORDER_SUBMITTED) is none.
pub fn codes_in(text: &str) -> Vec<String> {
    let stripped = without_fences(text);
    let mut out = Vec::new();
    for token in CODE.find_iter(&stripped).flatten() {
        let t = token.as_str();
        if t.chars().count() >= 3 && t.chars().any(|c| c.is_numeric()) && !is(&NOT_CODE, t) {
            out.push(t.to_string());
        }
    }
    once(out)
}

/// What a note says its own label means where it sets it — a list, table or heading line (`- A1: …`, `| R2 | …`),
/// `A24 (what it is)`, `` `SV2`=`path` `` — else None. Only a short label may be one note's own.
pub fn label_meaning(code: &str, text: &str) -> Option<String> {
    if !is(&LABEL, code) {
        return None;
    }
    let pattern = format!(
        "(?m)^[ \\t]*(?:[-*+][ \\t]+|\\|[ \\t]*|#+[ \\t]+|\\d+\\.[ \\t]+)(?:\\*\\*|`)?{code}(?:\\*\\*|`)?[ \\t]*(?:[:|—–]|-[ \\t])[ \\t]*(.+)$\
         |(?<![A-Za-z0-9_-]){code}`?[ \\t]*\\((?![\\d\\s])((?=[^()\\n]*(?: \\S|[^\\x00-\\x7f]))[^()\\n]{{3,200}})\\)\
         |(?<![A-Za-z0-9_-])`{code}`[ \\t]*=[ \\t]*([^,;·\\n]{{3,200}})"
    );
    let found = fancy_regex::RegexBuilder::new(&pattern).backtrack_limit(usize::MAX).build().ok()?.captures(text).ok()??;
    let said = (1..=3).filter_map(|k| found.get(k)).map(|m| m.as_str()).find(|g| !g.is_empty())?;
    Some(py::first_chars(&py::squeeze(said), 200).to_string())
}

/// (definition, source ref, where it holds) the library gives `code` where `scope` reads, else None: a glossary
/// line that holds there, a family line (`- QC-<n> : …`), the same in the common lexicon, or a note named by it
/// or listing it in `codes:` on the same shelf or the general one.
pub fn code_meaning(lib: &Library, code: &str, scope: &str, shelf: &str) -> Option<(String, String, String)> {
    let word = phrase(code);
    let mut words = vec![word.clone()];
    if let Some((head, _)) = word.split_once('-') {
        words.push(format!("{head}-{FAMILY}"));
    }
    for w in &words {
        let rows = lib.rows(
            "select define.text, syn.scope, define.id from syn join define on define.grp = syn.grp \
             where syn.word = ? and syn.kind in ('glossary', 'lexicon') and define.text != '' order by define.id = 0",
            &[Value::Text(w.clone())],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?.unwrap_or_default(), r.get::<_, i64>(2)?)),
        );
        for (text, at, i) in rows {   // a shelf's own meaning before the common lexicon's
            if scope_holds(&at, scope) {
                let source = if i != 0 { lib.note(i).map(|n| n.ref_.clone()).unwrap_or_default() } else { "common lexicon".to_string() };
                return Some((text, source, at));
            }
        }
    }
    for i in lib.ids("select id from name where name = ?", &[Value::Text(word.clone())]) {
        if let Some(n) = lib.note(i) {
            if n.shelf == shelf || n.shelf == "general" {
                return Some((n.title.clone(), n.ref_.clone(), scope_of(&n.shelf, Some("glossary.md"))));
            }
        }
    }
    if lib.listed.borrow().is_none() {
        // only the notes whose header lists codes are read: a library of a million notes has a few hundred
        let mut listed: HashMap<String, Vec<i64>> = HashMap::new();
        for n in lib.ordered(lib.notes(lib.ids("select id from note where meta like '%\"codes\"%'", &[]))) {
            for c in as_list(&n.meta, "codes") {
                listed.entry(phrase(&c)).or_default().push(n.id);
            }
        }
        *lib.listed.borrow_mut() = Some(listed);
    }
    let ids = lib.listed.borrow().as_ref().and_then(|m| m.get(&word).cloned()).unwrap_or_default();
    ids.into_iter()
        .filter_map(|i| lib.note(i))
        .find(|n| n.shelf == shelf || n.shelf == "general")
        .map(|n| (n.title.clone(), n.ref_.clone(), scope_of(&n.shelf, Some("glossary.md"))))
}

/// The codes `text` uses that nothing tells a reader the meaning of, where a note at shelf:rel reads: no glossary,
/// no note named by or listing it, no label the note itself sets (in `whole`, the note's text).
pub fn undefined_codes(lib: &Library, text: &str, shelf: &str, rel: &str, whole: Option<&str>) -> Vec<String> {
    let scope = scope_of(shelf, Some(rel));
    let whole = match whole {
        Some(w) if !w.is_empty() => w,
        _ => text,
    };
    let mut out = Vec::new();
    for code in codes_in(text) {
        if is_employee(&code) {
            if shelf == "general" {
                out.push(code);
            }
        } else if code_meaning(lib, &code, &scope, shelf).is_none() && label_meaning(&code, whole).is_none() {
            out.push(code);
        }
    }
    out
}

/// What to say of codes nothing defines: which, and how to give them a meaning.
pub fn undefined_line(codes: &[String]) -> String {
    let people: Vec<&String> = codes.iter().filter(|c| is_employee(c)).collect();
    let others: Vec<&String> = codes.iter().filter(|c| !is_employee(c)).collect();
    let mut parts = Vec::new();
    if !others.is_empty() {
        let more = if others.len() > CODES_SHOWN { format!(" and {} more", others.len() - CODES_SHOWN) } else { String::new() };
        parts.push(format!(
            "says no meaning of {}{more} — add a line to the narrowest glossary.md that holds here (`- X410R : what it does`, \
             `- A24 = <the name logs and code use> : what it is`, `- QC-<n> : what such a key is`), or list it in `codes:` of the \
             note about it",
            others.iter().take(CODES_SHOWN).map(|s| s.as_str()).collect::<Vec<_>>().join(", ")
        ));
    }
    if !people.is_empty() {
        parts.push(format!(
            "{} looks like a person's login: it belongs on that team's shelf, not general",
            people.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")
        ));
    }
    parts.join("; ")
}
