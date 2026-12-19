//! Everything the index keeps of one note file, worked out apart from the index, so many are worked out at once.

use crate::base::{self, parse, Stat};
use crate::py;
use crate::text::{glossary_entries, mine_pairs, phrase, refs_in, terms};
use regex::Regex;
use sha1::{Digest, Sha1};
use std::collections::HashMap;
use std::path::Path;
use std::sync::LazyLock;

static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[([^\]|#]+)(?:#[^\]|]*)?(?:\|[^\]]*)?\]\]").unwrap());
static TYPED_LINK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(depends_on|calls|governed_by|constrained_by|backed_by|evidence|affects|implements|supersedes|superseded_by|conflicts_with|relates_to)::[ \t]*\[\[([^\]|#]+)(?:#[^\]|]*)?(?:\|[^\]]*)?\]\]").unwrap()
});
static HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(#{1,4})[ \t]+(.+?)[ \t]*$").unwrap());
static FENCE_LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[ \t]*(`{3,}|~{3,})").unwrap());
/// A note's twelve heaviest terms, space-joined: a name's term counts three more; ties by where a term first stood.
pub(crate) fn top_terms(body_terms: &[String], name_terms: &[String]) -> String {
    let mut weight: Vec<(&str, u32)> = Vec::new();
    let mut at: HashMap<&str, usize> = HashMap::new();
    for (t, add) in body_terms.iter().map(|t| (t, 1)).chain(name_terms.iter().map(|t| (t, 3))) {
        match at.get(t.as_str()) {
            Some(&k) => weight[k].1 += add,
            None => {
                at.insert(t.as_str(), weight.len());
                weight.push((t.as_str(), add));
            }
        }
    }
    weight.sort_by(|a, b| b.1.cmp(&a.1));
    weight.iter().take(12).map(|(t, _)| *t).collect::<Vec<_>>().join(" ")
}

/// The heading of a section that points to the sources to open (a symptom's "where to fix" points into the code
/// too); Python's re.I reads İ and ı as i.
pub(crate) static READ_AT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(?:where to (?:read|f[iİı]x)|อ่านที่ไหน|แก้ที่ไหน)").unwrap());
static SECTION_LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^## (\d{4}-\d{2}-\d{2}) · from (.*)$").unwrap());
static LINE_NO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r":\d+(?:-\d+)?$").unwrap());
static CODE_FILE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)(?:^|[\s`'"(,\[])(?:\./)?([A-Za-z0-9_.\-]+(?:/[A-Za-z0-9_.\-]+)*\.(?:tsx|ts|jsx|js|kts|kt|cpp|hpp|yaml|yml|gradle|swift|java|json|toml|html|sql|css|xml|rs|py|go|sh|rb|md|c|h))(?:$|[:#\s`'"),\]])"#).unwrap()
});
static CODE_HASH_SYM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b([A-Za-z_][A-Za-z0-9_]*#[A-Za-z_][A-Za-z0-9_]*)\b").unwrap());
static CODE_DOT_SYM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b([A-Z][A-Za-z0-9_]*\.[a-z_][A-Za-z0-9_]*)\b").unwrap());
static BACKTICK_SYM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"`([A-Za-z_][A-Za-z0-9_]{2,})`").unwrap());

/// Frontmatter keys that declare typed relations between notes.
pub const TYPED_RELS: [&str; 12] = [
    "superseded_by", "supersedes", "depends_on", "calls", "governed_by", "constrained_by",
    "backed_by", "evidence", "affects", "implements", "conflicts_with", "relates_to",
];

/// The version of the one thing drawn from a note beyond its words: the ticket ids it mentions.
pub const REF_VERSION: i64 = 1;
/// The version of code files and symbols drawn from routes, sources and "where to read" sections.
pub const CODE_VERSION: i64 = 1;

pub struct Edge {
    pub target: String,
    pub rel: String,
    pub section: usize,
}

pub struct Group {
    pub words: Vec<String>,
    pub meaning: String,
    /// true: the note's own names (they hold on its shelf); false: a glossary's line (it holds in its folder).
    pub alias: bool,
}

pub struct Analysis {
    pub stat: Stat,
    pub hash: String,
    pub title: String,
    pub meta: String,
    pub names: Vec<String>,
    pub tags: Vec<String>,
    pub links: Vec<String>,
    pub edges: Vec<Edge>,
    pub dates: Vec<String>,
    pub sections: Vec<(String, String, String)>,
    pub groups: Vec<Group>,
    pub pairs: Vec<(String, String, &'static str)>,
    pub blocks: Vec<(String, String)>,
    pub sources: Vec<String>,
    pub refs: Vec<String>,
    pub code_files: Vec<String>,
    pub symbols: Vec<String>,
    pub fts: [String; 4],
    /// The Thai words of the note, each once, sorted (none when Thai is indexed by pieces only).
    pub thai: Vec<String>,
    pub top: String,
}

pub enum Outcome {
    /// The file could not be read.
    Unread,
    /// The same text as the index has: only the file's stat moved.
    Same(Stat),
    New(Box<Analysis>),
}

fn sorted_set(mut items: Vec<String>) -> Vec<String> {
    items.sort();
    items.dedup();
    items
}

fn dedup_keep_order(items: impl Iterator<Item = String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for x in items {
        if !out.contains(&x) {
            out.push(x);
        }
    }
    out
}

fn extract_edges(meta: &base::Meta, body: &str) -> Vec<Edge> {
    let mut out: Vec<Edge> = Vec::new();
    let mut seen: std::collections::HashSet<(String, String, usize)> = std::collections::HashSet::new();
    let mut push = |target: &str, rel: &str, section: usize| {
        let t = py::strip(target);
        if t.is_empty() {
            return;
        }
        let rel = rel.to_lowercase();
        if seen.insert((t.to_lowercase(), rel.clone(), section)) {
            out.push(Edge { target: t.to_string(), rel, section });
        }
    };
    for (key, val) in &meta.0 {
        let key_low = key.to_lowercase();
        let is_typed = TYPED_RELS.contains(&key_low.as_str());
        for item in base::as_list(val) {
            let mut had_link = false;
            for c in LINK.captures_iter(&item) {
                had_link = true;
                push(&c[1], if is_typed { &key_low } else { "links_to" }, 0);
            }
            if is_typed && !had_link {
                let raw = py::strip(&item);
                if !raw.is_empty() {
                    push(raw, &key_low, 0);
                }
            }
        }
    }
    let mut cur_section: usize = 0;
    let mut fence: Option<char> = None;
    for line in body.split('\n') {
        let mark = FENCE_LINE.captures(line).map(|c| c[1].chars().next().unwrap());
        if let Some(m) = mark {
            fence = match fence {
                Some(f) if f == m => None,
                Some(f) => Some(f),
                None => Some(m),
            };
        }
        if fence.is_none() && mark.is_none() && HEADING.is_match(line) {
            cur_section += 1;
        }
        let mut typed_spans: Vec<(usize, usize)> = Vec::new();
        for c in TYPED_LINK.captures_iter(line) {
            let m = c.get(0).unwrap();
            typed_spans.push((m.start(), m.end()));
            push(&c[2], &c[1], cur_section);
        }
        for c in LINK.captures_iter(line) {
            let m = c.get(0).unwrap();
            if typed_spans.iter().any(|(a, b)| m.start() >= *a && m.end() <= *b) {
                continue;
            }
            push(&c[1], "links_to", cur_section);
        }
    }
    out
}

fn is_url_segment(line: &str, start: usize) -> bool {
    let prefix = &line[..start];
    if let Some(scheme) = prefix.rfind("://") {
        let between = &prefix[scheme + 3..];
        if !between.chars().any(char::is_whitespace) {
            return true;
        }
    }
    false
}

fn scan_code_text(text: &str, files: &mut Vec<String>, syms: &mut Vec<String>, scan_backticks: bool) {
    for line in text.split('\n') {
        for c in CODE_FILE.captures_iter(line) {
            let m = c.get(1).unwrap();
            if is_url_segment(line, m.start()) {
                continue;
            }
            let path = m.as_str().trim_start_matches("./").to_lowercase();
            if path.starts_with("github.com/") || path.starts_with("gitlab.com/")
                || matches!(path.as_str(), "readme.md" | "changelog.md" | "contributing.md" | "license.md" | "shared-rules.md")
            {
                continue;
            }
            files.push(path);
        }
        for c in CODE_HASH_SYM.captures_iter(line) {
            syms.push(c[1].to_lowercase());
        }
        for c in CODE_DOT_SYM.captures_iter(line) {
            let s = c[1].to_lowercase();
            // skip filenames like Booking.ts / Order.java already captured as files
            let ext = s.rsplit('.').next().unwrap_or("");
            if matches!(ext, "rs" | "py" | "ts" | "tsx" | "js" | "jsx" | "java" | "kt" | "go" | "sh" | "md" | "json" | "toml" | "yaml" | "yml" | "sql" | "css" | "html" | "xml") {
                continue;
            }
            syms.push(s);
        }
        if scan_backticks {
            for c in BACKTICK_SYM.captures_iter(line) {
                let s = c[1].to_lowercase();
                if s.len() >= 3 && !matches!(s.as_str(), "true" | "false" | "null" | "none" | "main" | "master" | "origin") {
                    syms.push(s);
                }
            }
        }
    }
}

fn extract_code_refs(meta: &base::Meta, body: &str) -> (Vec<String>, Vec<String>) {
    let mut files: Vec<String> = Vec::new();
    let mut syms: Vec<String> = Vec::new();
    for key in ["sources", "fix_in"] {
        for item in meta.list(key) {
            scan_code_text(&item, &mut files, &mut syms, true);
        }
    }
    let mut in_read_at = false;
    let mut fence: Option<char> = None;
    for line in body.split('\n') {
        let mark = FENCE_LINE.captures(line).map(|c| c[1].chars().next().unwrap());
        if let Some(m) = mark {
            fence = match fence {
                Some(f) if f == m => None,
                Some(f) => Some(f),
                None => Some(m),
            };
        }
        if fence.is_none() && mark.is_none() {
            if let Some(h) = HEADING.captures(line) {
                in_read_at = READ_AT.is_match(&h[2]);
                continue;
            }
        }
        if in_read_at {
            scan_code_text(line, &mut files, &mut syms, true);
        } else if fence.is_none() {
            // also capture explicit Class#method anywhere in body prose
            for c in CODE_HASH_SYM.captures_iter(line) {
                syms.push(c[1].to_lowercase());
            }
        }
    }
    (sorted_set(files), sorted_set(syms))
}

pub fn analyze(rel: &str, full: &Path, known: Option<&str>, cutter: Option<&crate::thai::ThaiWords>) -> Outcome {
    let Ok(raw) = std::fs::read(full) else { return Outcome::Unread };
    let Some((stat, _)) = base::lstat(full) else { return Outcome::Unread };
    let hash: String = Sha1::digest(&raw).iter().map(|b| format!("{b:02x}")).collect();
    if known == Some(hash.as_str()) {
        return Outcome::Same(stat);
    }
    let text = String::from_utf8_lossy(&raw);
    let (meta, body) = parse(&text);
    let file = rel.rsplit('/').next().unwrap_or(rel);
    let stem = py::remove_suffix(file, ".md").to_string();
    let title = match meta.get("title") {
        Some(v) if v.truthy() => v.text(),
        _ => stem.clone(),
    };
    let aliases: Vec<String> = meta.list("aliases").into_iter().filter(|a| !py::strip(a).is_empty()).collect();
    let codes: Vec<String> = meta.list("codes").into_iter().filter(|c| !py::strip(c).is_empty()).collect();
    let names = sorted_set(
        [stem.clone(), title.clone()].iter().chain(aliases.iter()).filter(|n| !n.is_empty()).map(|n| n.to_lowercase()).collect(),
    );
    let tags = sorted_set(meta.list("tags").iter().map(|t| t.to_lowercase().trim_start_matches('#').to_string()).collect());
    let values: Vec<String> = meta.0.iter().flat_map(|(_, v)| base::as_list(v)).collect();
    let linked = format!("{}\n{}", values.join(" "), body);
    let links: Vec<String> = LINK.captures_iter(&linked).map(|c| py::strip(&c[1]).to_string()).collect();
    let edges = extract_edges(&meta, &body);
    let (code_files, symbols) = extract_code_refs(&meta, &body);
    let marks: Vec<_> = SECTION_LINE.captures_iter(&body).collect();
    let mut sections = Vec::with_capacity(marks.len());
    for (k, m) in marks.iter().enumerate() {
        let end = marks.get(k + 1).map(|n| n.get(0).unwrap().start()).unwrap_or(body.len());
        let inside = &body[m.get(0).unwrap().end()..end];
        let first = py::splitlines(inside).into_iter().map(py::strip).find(|l| !l.is_empty()).unwrap_or("");
        sections.push((m[1].to_string(), py::strip(&m[2]).to_string(), py::first_chars(first, 200).to_string()));
    }
    let mut raw_groups: Vec<(Vec<String>, String, bool)> = Vec::new();
    if !aliases.is_empty() {
        raw_groups.push((std::iter::once(title.clone()).chain(aliases.iter().cloned()).collect(), String::new(), true));
    }
    let mut blocks = Vec::new();
    if tags.iter().any(|t| t == "glossary") || stem == "glossary" {
        let (more, found) = glossary_entries(&body);
        blocks = found;
        raw_groups.extend(more.into_iter().map(|(g, meaning)| (g, meaning, false)));
    }
    let groups: Vec<Group> = raw_groups
        .into_iter()
        .map(|(g, meaning, alias)| Group {
            words: dedup_keep_order(g.iter().map(|x| phrase(x)))
                .into_iter()
                .filter(|w| w.chars().count() >= 2 && !terms(w).is_empty())
                .collect(),
            meaning,
            alias,
        })
        .filter(|g| !g.words.is_empty())
        .collect();
    let blocks: Vec<(String, String)> = blocks
        .iter()
        .map(|(a, b)| (phrase(a), phrase(b)))
        .filter(|(a, b)| !a.is_empty() && !b.is_empty() && a != b)
        .collect();
    let body_terms = terms(&body);
    let name_terms = terms(
        &std::iter::once(title.as_str())
            .chain(aliases.iter().map(String::as_str))
            .chain(std::iter::once(stem.as_str()))
            .chain(codes.iter().map(String::as_str))
            .collect::<Vec<_>>()
            .join(" "),
    );
    let top = top_terms(&body_terms, &name_terms);
    let listed = meta.list("sources");
    let sources = sorted_set(
        listed
            .iter()
            .filter(|v| !py::strip(v).is_empty())
            .map(|v| LINE_NO.replace(&py::strip(v).to_lowercase(), "").into_owned())
            .collect(),
    );
    // Thai words, when the index cuts Thai into words: of the text, the names and the codes
    let thai: Vec<String> = match cutter {
        Some(c) => c.words(&format!("{}\n{}", body, names.iter().chain(codes.iter()).cloned().collect::<Vec<_>>().join(" "))),
        None => Vec::new(),
    };
    let mut pairs = mine_pairs(&body, cutter);
    if let Some(c) = cutter {
        pairs.extend(c.translit(&thai).into_iter().map(|(a, b)| (a, b, "translit")));
    }
    let mut dates = vec![meta.text_or_empty("as_of")];
    dates.extend(sections.iter().map(|s| s.0.clone()));
    Outcome::New(Box::new(Analysis {
        stat,
        hash,
        meta: meta.json(),
        tags: tags.clone(),
        links,
        edges,
        dates,
        groups,
        pairs,
        blocks,
        sources,
        refs: refs_in(&listed, &body),
        code_files,
        symbols,
        fts: [name_terms.join(" "), terms(&tags.join(" ")).join(" "), body_terms.join(" "), thai.join(" ")],
        thai: sorted_set(thai),
        top,
        sections,
        names,
        title,
    }))
}
