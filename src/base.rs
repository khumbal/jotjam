//! What everything else stands on: the shelves' registry, a note's frontmatter and files.

use crate::py;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

pub const ROOT_FILES: [&str; 2] = ["README.md", "AGENTS.md"];

pub fn is_thai(c: char) -> bool {
    ('\u{0e00}'..='\u{0e7f}').contains(&c)
}

pub fn has_thai(s: &str) -> bool {
    s.chars().any(is_thai)
}

/// `[a-z0-9][a-z0-9-]*`, whole.
pub fn is_shelf_name(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit())
        && b.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
}

/// A setting from the environment: `JOTJAM_X`, else `KB_X`, the name it had while the program was called kb.
pub fn env(name: &str) -> Result<String, std::env::VarError> {
    match std::env::var(name) {
        Err(std::env::VarError::NotPresent) => std::env::var(format!("KB_{}", name.strip_prefix("JOTJAM_").unwrap_or(name))),
        said => said,
    }
}

/// Where the shelves are listed: $JOTJAM_SHELVES, else ~/.config/jotjam/shelves — or ~/.config/kb/shelves, where a
/// library registered under the program's old name still is, while there is no new one.
pub fn registry() -> PathBuf {
    match std::env::var_os("JOTJAM_SHELVES").or_else(|| std::env::var_os("KB_SHELVES")) {
        Some(p) if !p.is_empty() => PathBuf::from(p),
        _ => {
            let (new, old) = (home().join(".config").join("jotjam").join("shelves"), home().join(".config").join("kb").join("shelves"));
            if !new.exists() && old.is_file() { old } else { new }
        }
    }
}

pub fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
}

pub fn expand_user(path: &str) -> PathBuf {
    if path == "~" {
        home()
    } else if let Some(rest) = path.strip_prefix("~/") {
        home().join(rest)
    } else {
        PathBuf::from(path)
    }
}

/// name → path, in the registry's order; a line that names no folder is skipped, `#` starts a comment line.
pub fn shelves() -> Vec<(String, PathBuf)> {
    let mut out: Vec<(String, PathBuf)> = Vec::new();
    let Ok(text) = std::fs::read_to_string(registry()) else { return out };
    for line in py::splitlines(&text) {
        if py::lstrip(line).starts_with('#') {
            continue;
        }
        let Some((name, path)) = line.split_once('=') else { continue };
        // a line with no path names the folder jotjam runs in, as Python's Path("") does
        let path = py::strip(path);
        let (name, path) = (py::strip(name), expand_user(if path.is_empty() { "." } else { path }));
        if is_shelf_name(name) && path.is_dir() {
            match out.iter_mut().find(|(n, _)| n == name) {
                Some(slot) => slot.1 = path,
                None => out.push((name.to_string(), path)),
            }
        }
    }
    out
}

/// A frontmatter value: one word, or a list.
#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    S(String),
    L(Vec<String>),
}

impl Val {
    pub fn truthy(&self) -> bool {
        match self {
            Val::S(s) => !s.is_empty(),
            Val::L(l) => !l.is_empty(),
        }
    }

    /// `str(value)`.
    pub fn text(&self) -> String {
        match self {
            Val::S(s) => s.clone(),
            Val::L(l) => format!("[{}]", l.iter().map(|x| py::repr(x)).collect::<Vec<_>>().join(", ")),
        }
    }
}

/// The keys of a note's frontmatter, in the order they were first written.
#[derive(Clone, Debug, Default)]
pub struct Meta(pub Vec<(String, Val)>);

impl Meta {
    pub fn get(&self, key: &str) -> Option<&Val> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    fn set(&mut self, key: &str, value: Val) {
        match self.0.iter_mut().find(|(k, _)| k == key) {
            Some(slot) => slot.1 = value,
            None => self.0.push((key.to_string(), value)),
        }
    }

    /// `as_list(meta.get(key))`: nothing for a missing or empty value, a word as a list of one.
    pub fn list(&self, key: &str) -> Vec<String> {
        match self.get(key) {
            Some(v) => as_list(v),
            None => Vec::new(),
        }
    }

    /// `str(meta.get(key) or "")`.
    pub fn text_or_empty(&self, key: &str) -> String {
        match self.get(key) {
            Some(v) if v.truthy() => v.text(),
            _ => String::new(),
        }
    }

    pub fn json(&self) -> String {
        let mut out = String::from("{");
        for (k, (key, value)) in self.0.iter().enumerate() {
            if k > 0 {
                out.push_str(", ");
            }
            py::json_str(key, false, &mut out);
            out.push_str(": ");
            match value {
                Val::S(s) => py::json_str(s, false, &mut out),
                Val::L(l) => out.push_str(&py::json_list(l, false)),
            }
        }
        out.push('}');
        out
    }
}

pub fn as_list(v: &Val) -> Vec<String> {
    match v {
        Val::S(s) if s.is_empty() => Vec::new(),
        Val::S(s) => vec![s.clone()],
        Val::L(l) => l.clone(),
    }
}

fn unquote(value: &str) -> String {
    let v = py::strip(value);
    let n = v.chars().count();
    if n >= 2 && v.starts_with('"') && v.ends_with('"') {
        let inner = &v[1..v.len() - 1];
        let (mut out, mut it) = (String::with_capacity(inner.len()), inner.chars().peekable());
        while let Some(c) = it.next() {
            if c == '\\' && matches!(it.peek(), Some('"') | Some('\\')) {
                out.push(it.next().unwrap());
            } else {
                out.push(c);
            }
        }
        return out;
    }
    if n >= 2 && v.starts_with('\'') && v.ends_with('\'') {
        return v[1..v.len() - 1].to_string();
    }
    v.to_string()
}

/// The items of an inline list `a, "b, c", d`, cut at the commas outside quotes: a quote opens only at an item's
/// start and a `\` inside double quotes keeps the next character. A quote that never closes is no quote, so the
/// text is cut at every comma.
fn inline_items(inner: &str) -> Vec<&str> {
    let (mut items, mut from, mut quote, mut at_start) = (Vec::new(), 0, None, true);
    let mut chars = inner.char_indices();
    while let Some((k, c)) = chars.next() {
        match quote {
            Some('"') if c == '\\' => {
                chars.next();
            }
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if c == ',' => {
                items.push(&inner[from..k]);
                (from, at_start) = (k + 1, true);
            }
            None if at_start && (c == '"' || c == '\'') => (quote, at_start) = (Some(c), false),
            None => at_start = at_start && py::is_space(c),
        }
    }
    if quote.is_some() {
        return inner.split(',').collect();
    }
    items.push(&inner[from..]);
    items
}

/// Where the frontmatter of `text` (which starts `---\n`) ends: (start of the closing `---` line, the end of that
/// line before its newline), as `^---[ \t]*$` searched from the fourth character.
pub fn fence_end(text: &str, from: usize) -> Option<(usize, usize)> {
    let bytes = text.as_bytes();
    let mut p = from;
    loop {
        if p == 0 || bytes.get(p - 1) == Some(&b'\n') {
            if text[p..].starts_with("---") {
                let mut q = p + 3;
                while q < bytes.len() && (bytes[q] == b' ' || bytes[q] == b'\t') {
                    q += 1;
                }
                if q == bytes.len() || bytes[q] == b'\n' {
                    return Some((p, q));
                }
            }
        }
        match text[p..].find('\n') {
            Some(k) => p += k + 1,
            None => return None,
        }
        if p > bytes.len() {
            return None;
        }
    }
}

/// Flat `key: value` frontmatter, lists inline `[a, b]` or as `- item` lines (Obsidian's form); the body.
pub fn parse(text: &str) -> (Meta, String) {
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let mut meta = Meta::default();
    if !text.starts_with("---\n") {
        return (meta, text);
    }
    let Some((start, end)) = fence_end(&text, 4) else { return (meta, text) };
    let mut last: Option<String> = None;
    for line in py::splitlines(&text[4..start]) {
        // `^\s*-\s+(.*)$`
        let rest = py::lstrip(line);
        if let (Some(after), Some(key)) = (rest.strip_prefix('-'), last.as_ref()) {
            if after.chars().next().is_some_and(py::is_space) {
                let item = unquote(py::lstrip(after));
                let slot = meta.0.iter_mut().find(|(k, _)| k == key).unwrap();
                match &mut slot.1 {
                    Val::L(l) => l.push(item),
                    Val::S(s) => slot.1 = Val::L(if s.is_empty() { vec![item] } else { vec![s.clone(), item] }),
                }
                continue;
            }
        }
        let Some((key, value)) = line.split_once(':') else { continue };
        if py::strip(key).is_empty() || line.chars().next().is_some_and(py::is_space) {
            continue;
        }
        let value = py::strip(value);
        let value = if value.starts_with('[') && value.ends_with(']') && value.len() >= 2 {
            let items = inline_items(&value[1..value.len() - 1]);
            Val::L(items.into_iter().filter(|v| !py::strip(v).is_empty()).map(unquote).collect())
        } else {
            Val::S(unquote(value))
        };
        let key = py::strip(key).to_string();
        meta.set(&key, value);
        last = Some(key);
    }
    let body = text[end..].trim_start_matches('\n').to_string();
    (meta, body)
}

/// The same rule as a note's path, on a shelf-relative path as git prints it.
pub fn is_note_rel(rel: &str) -> bool {
    let parts: Vec<&str> = rel.split('/').collect();
    rel.ends_with(".md")
        && !(parts.len() == 1 && ROOT_FILES.contains(&parts[0]))
        && !parts[..parts.len() - 1].iter().any(|p| p.starts_with('.') || p.starts_with('_') || p.is_empty() || *p == "..")
}

/// True when `path` is a note path of the shelf at `root`, with no way out of it.
pub fn note_path(root: &Path, path: &Path) -> bool {
    let (Ok(real), Ok(base)) = (path.canonicalize(), root.canonicalize()) else { return false };
    let Ok(rel) = real.strip_prefix(&base) else { return false };
    let parts: Vec<String> = rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    !parts.is_empty()
        && parts[parts.len() - 1].ends_with(".md")
        && !(parts.len() == 1 && ROOT_FILES.contains(&parts[0].as_str()))
        && !parts[..parts.len() - 1].iter().any(|p| p.starts_with('.') || p.starts_with('_'))
}

/// A file's stat as the index keeps it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stat {
    pub mtime: i64,
    pub size: i64,
    pub ino: i64,
}

pub fn lstat(path: &Path) -> Option<(Stat, bool)> {
    let m = std::fs::symlink_metadata(path).ok()?;
    Some((Stat { mtime: m.mtime() * 1_000_000_000 + m.mtime_nsec(), size: m.size() as i64, ino: m.ino() as i64 },
          m.file_type().is_file()))
}

/// (rel, stat) of each note of a shelf, by rel: regular .md files only, never through a symlink, never under a dot
/// or underscore folder, not the shelf's README / AGENTS.
pub fn walk(root: &Path) -> Vec<(String, Stat)> {
    fn inside(dir: &Path, prefix: &str, out: &mut Vec<(String, Stat)>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for e in entries.flatten() {
            let Ok(name) = e.file_name().into_string() else { continue };
            let Ok(kind) = e.file_type() else { continue };
            if kind.is_dir() {
                if !name.starts_with('.') && !name.starts_with('_') {
                    inside(&e.path(), &format!("{prefix}{name}/"), out);
                }
            } else if kind.is_file() && name.ends_with(".md") && !(prefix.is_empty() && ROOT_FILES.contains(&name.as_str())) {
                if let Some((st, true)) = lstat(&e.path()) {
                    out.push((format!("{prefix}{name}"), st));
                }
            }
        }
    }
    let mut out = Vec::new();
    inside(&root.canonicalize().unwrap_or_else(|_| root.to_path_buf()), "", &mut out);
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}
