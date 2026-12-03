//! One note as the index knows it; its text is read from the file only when asked for.

use crate::base::{self, fence_end, parse, Meta, Val};
use crate::py;
use crate::text::terms;
use regex::Regex;
use std::cell::OnceCell;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::LazyLock;

static HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(#{1,4})[ \t]+(.+?)[ \t]*$").unwrap());
static FENCE_LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[ \t]*(`{3,}|~{3,})").unwrap());
static LINE_NO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r":\d+(?:-\d+)?$").unwrap());
/// The heading line `jotjam add` writes (`SECTION_LINE` of analyze.rs): it opens an entry.
static ENTRY_LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^## \d{4}-\d{2}-\d{2} · from (.*)$").unwrap());

/// A part of a note as an agent cites it: §n, its heading, its first and last line in the file, its text.
#[derive(Clone, Debug)]
pub struct Section {
    pub n: usize,
    pub heading: String,
    pub lines: (usize, usize),
    pub text: String,
    /// The §n of the entry (a dated `## <date> · from <source>` and every section up to the next one) this section
    /// is part of; None for what comes before the first entry (a note's own header and text).
    pub entry: Option<usize>,
}

/// The writer an entry's heading names (`2026-12-03 · from claude run 7` → `claude run 7`).
pub fn entry_source(heading: &str) -> &str {
    heading.split_once(" · from ").map_or("", |(_, source)| source.trim())
}

/// True when a text leaves a code fence open: every heading after it, in this text or appended later, would be read
/// as code by `Note::sections` and as a heading by the index.
pub fn open_fence(text: &str) -> bool {
    let mut fence: Option<char> = None;
    for line in text.split('\n') {
        if let Some(m) = FENCE_LINE.captures(line).map(|c| c[1].chars().next().unwrap()) {
            fence = match fence {
                Some(f) if f == m => None,
                Some(f) => Some(f),
                None => Some(m),
            };
        }
    }
    fence.is_some()
}

pub struct Note {
    pub id: i64,
    pub shelf: String,
    pub rel: String,
    pub title: String,
    pub meta: Meta,
    pub names: BTreeSet<String>,
    pub tags: BTreeSet<String>,
    pub links: Vec<String>,
    pub dates: Vec<String>,
    pub top: String,
    pub path: PathBuf,
    pub ref_: String,
    pub stem: String,
    pub relkey: String,
    raw: OnceCell<String>,
    body: OnceCell<String>,
    sections: OnceCell<Vec<Section>>,
}

impl PartialEq for Note {
    fn eq(&self, other: &Note) -> bool {
        self.id == other.id
    }
}

fn strings(json: &str) -> Vec<String> {
    serde_json::from_str(json).unwrap_or_default()
}

/// A note's header as the index keeps it (JSON, keys in the order written) → Meta.
fn meta_of(json: &str) -> Meta {
    let mut out = Meta::default();
    if let Ok(serde_json::Value::Object(map)) = serde_json::from_str::<serde_json::Value>(json) {
        for (k, v) in map {
            let value = match v {
                serde_json::Value::Array(items) => {
                    Val::L(items.into_iter().map(|x| x.as_str().map(str::to_string).unwrap_or_else(|| x.to_string())).collect())
                }
                serde_json::Value::String(s) => Val::S(s),
                other => Val::S(other.to_string()),
            };
            out.0.push((k, value));
        }
    }
    out
}

impl Note {
    #[allow(clippy::too_many_arguments)]
    pub fn new(id: i64, shelf: String, rel: String, title: String, meta: &str, names: &str, tags: &str, links: &str,
               dates: &str, top: String, root: Option<PathBuf>) -> Note {
        let root = root.unwrap_or_else(|| PathBuf::from("/nonexistent"));
        let file = rel.rsplit('/').next().unwrap_or(&rel);
        Note {
            id,
            path: root.join(&rel),
            ref_: format!("{shelf}:{rel}"),
            stem: py::remove_suffix(file, ".md").to_string(),
            relkey: py::remove_suffix(&rel.to_lowercase(), ".md").to_string(),
            meta: meta_of(meta),
            names: strings(names).into_iter().collect(),
            tags: strings(tags).into_iter().collect(),
            links: strings(links),
            dates: strings(dates),
            shelf,
            rel,
            title,
            top,
            raw: OnceCell::new(),
            body: OnceCell::new(),
            sections: OnceCell::new(),
        }
    }

    /// The file's text: no byte-order mark, Unix line ends; "" when it cannot be read. Python reads it as text, so
    /// a lone \r is a line end too (the index, which reads bytes, keeps it).
    pub fn raw(&self) -> &str {
        self.raw.get_or_init(|| match std::fs::read(&self.path) {
            Ok(bytes) => String::from_utf8_lossy(&bytes).replace("\r\n", "\n").replace('\r', "\n").trim_start_matches('\u{feff}').to_string(),
            Err(_) => String::new(),
        })
    }

    pub fn body(&self) -> &str {
        self.body.get_or_init(|| parse(self.raw()).1)
    }

    /// The note in sections, as an agent cites them: §0 is what comes before the first heading; each heading
    /// (outside code) starts the next.
    pub fn sections(&self) -> &[Section] {
        self.sections.get_or_init(|| {
            let (mut text, mut start) = (self.raw(), 1);
            if text.starts_with("---\n") {
                if let Some((_, end)) = fence_end(text, 4) {
                    start = text[..end].matches('\n').count() + 2;
                    text = text.get(end + 1..).unwrap_or("");
                }
            }
            let lines: Vec<&str> = text.split('\n').collect();
            struct Part<'a> {
                n: usize,
                heading: String,
                first: usize,
                lines: Vec<&'a str>,
                entry: Option<usize>,
            }
            let mut out: Vec<Part> = Vec::new();
            let mut cur = Part { n: 0, heading: String::new(), first: start, lines: Vec::new(), entry: None };
            let mut fence: Option<char> = None;
            for (k, line) in lines.iter().enumerate() {
                let mark = FENCE_LINE.captures(line).map(|c| c[1].chars().next().unwrap());
                if let Some(m) = mark {
                    fence = match fence {
                        Some(f) if f == m => None,
                        Some(f) => Some(f),
                        None => Some(m),
                    };
                }
                let heading = if fence.is_some() || mark.is_some() { None } else { HEADING.captures(line) };
                if let Some(h) = heading {
                    let n = out.len() + 1;
                    let entry = if ENTRY_LINE.is_match(line) { Some(n) } else { cur.entry };
                    out.push(std::mem::replace(&mut cur, Part { n, heading: h[2].to_string(), first: start + k, lines: Vec::new(), entry }));
                }
                cur.lines.push(line);
            }
            out.push(cur);
            let mut secs = Vec::new();
            for sec in out {
                let own = if sec.heading.is_empty() { &sec.lines[..] } else { &sec.lines[1..] };
                let body = own.join("\n").trim_matches('\n').to_string();
                if py::strip(&body).is_empty() && sec.heading.is_empty() {
                    continue;
                }
                let (mut first, mut last) = (sec.first, sec.first + sec.lines.len() - 1);
                while first < last && py::strip(lines[first - start]).is_empty() {
                    first += 1;
                }
                while last > first && py::strip(lines[last - start]).is_empty() {
                    last -= 1;
                }
                secs.push(Section { n: sec.n, heading: sec.heading, lines: (first, last), text: body, entry: sec.entry });
            }
            secs
        })
    }

    /// The newer of `as_of` and the newest dated section appended since; "-" when it has no date.
    pub fn as_of(&self) -> String {
        let today = crate::common::today();
        self.dates.iter().filter(|d| !d.is_empty() && **d <= today).max().cloned().unwrap_or_else(|| "-".into())
    }

    /// The files, tickets and MRs it cites, a file without its :line, lower case, sorted.
    pub fn sources(&self) -> Vec<String> {
        let found: BTreeSet<String> = self
            .meta
            .list("sources")
            .iter()
            .filter(|v| !py::strip(v).is_empty())
            .map(|v| LINE_NO.replace(&py::strip(v).to_lowercase(), "").into_owned())
            .collect();
        found.into_iter().collect()
    }

    /// (a name, its terms) for the names of more than two letters.
    pub fn name_terms(&self) -> Vec<(String, BTreeSet<String>)> {
        self.names.iter().filter(|n| n.chars().count() > 2).map(|n| (n.clone(), terms(n).into_iter().collect())).collect()
    }
}

pub fn as_list(meta: &Meta, key: &str) -> Vec<String> {
    match meta.get(key) {
        Some(v) => base::as_list(v),
        None => Vec::new(),
    }
}
