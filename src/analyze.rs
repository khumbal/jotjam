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
static SECTION_LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^## (\d{4}-\d{2}-\d{2}) · from (.*)$").unwrap());
static LINE_NO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r":\d+(?:-\d+)?$").unwrap());

/// The version of the one thing drawn from a note beyond its words: the ticket ids it mentions.
pub const REF_VERSION: i64 = 1;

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
    pub dates: Vec<String>,
    pub sections: Vec<(String, String, String)>,
    pub groups: Vec<Group>,
    pub pairs: Vec<(String, String, &'static str)>,
    pub blocks: Vec<(String, String)>,
    pub sources: Vec<String>,
    pub refs: Vec<String>,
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
    // the note's twelve heaviest terms: a name's term counts three more; ties by where a term first stood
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
    let top = weight.iter().take(12).map(|(t, _)| *t).collect::<Vec<_>>().join(" ");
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
        dates,
        groups,
        pairs,
        blocks,
        sources,
        refs: refs_in(&listed, &body),
        fts: [name_terms.join(" "), terms(&tags.join(" ")).join(" "), body_terms.join(" "), thai.join(" ")],
        thai: sorted_set(thai),
        top,
        sections,
        names,
        title,
    }))
}
