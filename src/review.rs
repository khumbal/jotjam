//! Reviews: a later reader's verdict on an entry an agent wrote, kept in a ledger of its shelf.
//!
//! An entry is a dated `## <date> · from <source>` of a note and every section up to the next one (`Note::sections`
//! numbers them; append only, so its §n never moves). The verdicts live in `<shelf>/_reviews/reviews.jsonl`, one JSON
//! line each, written only by `jotjam review`: no note's text can give itself a verdict, and the index never reads the
//! ledger (an underscore folder holds no notes).

use crate::index::Library;
use crate::note::{Note, Section};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// Where a shelf keeps its verdicts, from the shelf's root.
pub const LEDGER: &str = "_reviews/reviews.jsonl";
/// What a review may say of an entry.
pub const VERDICTS: [&str; 3] = ["checked", "wrong", "unverifiable"];

/// One line of the ledger.
#[derive(Clone, Debug, PartialEq)]
pub struct Verdict {
    pub date: String,
    /// The note's path on its shelf.
    pub note: String,
    /// The §n of the entry's dated heading.
    pub n: usize,
    /// The entry's heading as it was reviewed: a verdict holds only while §n still has it.
    pub entry: String,
    pub verdict: String,
    pub source: String,
    pub evidence: String,
}

impl Verdict {
    /// Its line of the ledger: one JSON object, no line break inside.
    pub fn line(&self) -> String {
        json!({"date": self.date, "note": self.note, "n": self.n, "entry": self.entry, "verdict": self.verdict,
               "source": self.source, "evidence": self.evidence})
        .to_string()
    }

    /// A line of the ledger, or None for one that is not a verdict.
    pub fn parse(line: &str) -> Option<Verdict> {
        let v: Value = serde_json::from_str(line).ok()?;
        let text = |key: &str| v.get(key).and_then(Value::as_str).map(str::to_string);
        let verdict = text("verdict").filter(|w| VERDICTS.contains(&w.as_str()))?;
        Some(Verdict {
            date: text("date")?,
            note: text("note")?,
            n: usize::try_from(v.get("n")?.as_u64()?).ok()?,
            entry: text("entry")?,
            verdict,
            source: text("source")?,
            evidence: text("evidence").unwrap_or_default(),
        })
    }
}

thread_local! {
    static READ: RefCell<HashMap<PathBuf, Rc<Vec<Verdict>>>> = RefCell::new(HashMap::new());
}

pub fn ledger_of(root: &Path) -> PathBuf {
    root.join(LEDGER)
}

/// Every verdict of a shelf, in the order written; a line that is not a verdict is passed over.
pub fn all(root: &Path) -> Rc<Vec<Verdict>> {
    let path = ledger_of(root);
    READ.with(|read| {
        read.borrow_mut()
            .entry(path.clone())
            .or_insert_with(|| {
                let text = fs::read_to_string(&path).unwrap_or_default();
                Rc::new(text.lines().filter_map(Verdict::parse).collect())
            })
            .clone()
    })
}

/// The latest verdict of each entry of a note, by the entry's §n, kept only where §n still opens that entry.
pub fn of_note(root: &Path, note: &Note) -> HashMap<usize, Verdict> {
    let secs = note.sections();
    let mut out = HashMap::new();
    for v in all(root).iter().filter(|v| v.note == note.rel) {
        if secs.iter().any(|s| s.n == v.n && s.entry == Some(s.n) && s.heading == v.entry) {
            out.insert(v.n, v.clone());
        }
    }
    out
}

/// The verdicts of a note of the library (none for a shelf that is not registered).
pub fn of(lib: &Library, note: &Note) -> HashMap<usize, Verdict> {
    match lib.shelves.iter().find(|(name, _)| *name == note.shelf) {
        Some((_, root)) => of_note(root, note),
        None => HashMap::new(),
    }
}

/// The verdict a section stands under: its entry's.
pub fn status<'a>(verdicts: &'a HashMap<usize, Verdict>, sec: &Section) -> Option<&'a Verdict> {
    sec.entry.and_then(|n| verdicts.get(&n))
}

/// The lines of a note's file (from 1, as `Section::lines`) that its entries reviewed wrong hold.
fn wrong_lines(lib: &Library, note: &Note) -> Vec<(usize, usize)> {
    let verdicts = of(lib, note);
    note.sections().iter().filter(|s| status(&verdicts, s).is_some_and(|v| v.verdict == "wrong")).map(|s| s.lines).collect()
}

/// What a note says outside its entries reviewed wrong (its frontmatter and every other line as they stand): the text
/// a code's label may still be taken from.
pub fn trusted_text(lib: &Library, note: &Note) -> String {
    let wrong = wrong_lines(lib, note);
    if wrong.is_empty() {
        return note.raw().to_string();
    }
    let kept = note.raw().split('\n').enumerate().filter(|(k, _)| !wrong.iter().any(|(a, b)| (*a..=*b).contains(&(k + 1))));
    kept.map(|(_, line)| line).collect::<Vec<_>>().join("\n")
}

/// Whether the library's meaning of a word, taken from a note (a glossary line), stands only in entries of that note
/// reviewed wrong: every line that names the word (or its family, `QC-<n>` for `QC-162`) as a whole and says the
/// meaning lies in one. Both are read as the index reads them (`phrase`: case, spacing, Thai spellings aside).
pub fn only_wrong(lib: &Library, note: &Note, word: &str, said: &str) -> bool {
    let wrong = wrong_lines(lib, note);
    if wrong.is_empty() {
        return false;
    }
    let (word, said) = (crate::text::phrase(word), crate::text::phrase(said));
    let mut names = vec![word.clone()];
    if let Some((head, _)) = word.split_once('-') {
        names.push(format!("{head}-<n>"));
    }
    let whole = |line: &str, name: &str| {
        line.match_indices(name).any(|(k, _)| {
            let before = line[..k].chars().next_back();
            let after = line[k + name.len()..].chars().next();
            !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
        })
    };
    let mut at = note.raw().split('\n').enumerate().filter(|(_, line)| {
        let line = crate::text::phrase(line);
        line.contains(&said) && names.iter().any(|name| whole(&line, name))
    });
    let first = at.next();
    first.is_some() && first.into_iter().chain(at).all(|(k, _)| wrong.iter().any(|(a, b)| (*a..=*b).contains(&(k + 1))))
}

/// The entries of a note no review has spoken of: (§n, heading).
pub fn pending(root: &Path, note: &Note) -> Vec<(usize, String)> {
    let said = of_note(root, note);
    note.sections().iter().filter(|s| s.entry == Some(s.n) && !said.contains_key(&s.n)).map(|s| (s.n, s.heading.clone())).collect()
}
