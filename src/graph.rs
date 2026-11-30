//! How notes tie to one another: links out and back, replacements, sources two notes both cite, ticket ids two
//! notes both mention, notes linked through the same note, similar text. As `kb/graph.py`.

use crate::common::is_reference;
use crate::index::Library;
use crate::note::{as_list, Note};
use crate::py;
use crate::search::quoted;
use indexmap::IndexMap;
use regex::Regex;
use rusqlite::types::Value;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::LazyLock;

pub static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[([^\]|#]+)(?:#[^\]|]*)?(?:\|[^\]]*)?\]\]").unwrap());

fn text(s: &str) -> Value {
    Value::Text(s.to_string())
}

pub struct Graph<'a> {
    pub lib: &'a Library,
    outs: RefCell<HashMap<i64, Vec<Rc<Note>>>>,
    backs: RefCell<HashMap<i64, Vec<Rc<Note>>>>,
}

fn has(list: &[Rc<Note>], n: &Note) -> bool {
    list.iter().any(|m| m.id == n.id)
}

impl<'a> Graph<'a> {
    pub fn new(lib: &'a Library) -> Graph<'a> {
        Graph { lib, outs: Default::default(), backs: Default::default() }
    }

    /// The notes n links to, each once, in the order it links them; never itself.
    pub fn out(&self, n: &Note) -> Vec<Rc<Note>> {
        if let Some(done) = self.outs.borrow().get(&n.id) {
            return done.clone();
        }
        let mut seen: Vec<Rc<Note>> = Vec::new();
        for link in &n.links {
            if let Some(t) = self.lib.resolve(link, Some(&n.shelf)) {
                if t.id != n.id && !has(&seen, &t) {
                    seen.push(t);
                }
            }
        }
        self.outs.borrow_mut().insert(n.id, seen.clone());
        seen
    }

    /// The notes that link to n; None when more than `cap` might (a hub, not worth walking for a weak tie).
    pub fn back(&self, n: &Note, cap: usize) -> Option<Vec<Rc<Note>>> {
        if let Some(done) = self.backs.borrow().get(&n.id) {
            return Some(done.clone());
        }
        let mut keys: Vec<String> = n.names.iter().cloned().collect();
        if !keys.contains(&n.relkey) {
            keys.push(n.relkey.clone());
        }
        keys.sort();
        let mut args: Vec<Value> = keys.iter().map(|k| text(k)).collect();
        args.push(text(&n.shelf));
        args.push(Value::Integer(cap as i64 + 1));
        let rows = self.lib.ids(
            &format!("select distinct src from link where key in ({}) and shelf in ('', ?) limit ?", vec!["?"; keys.len()].join(",")),
            &args,
        );
        if rows.len() > cap {
            return None;
        }
        let found: Vec<Rc<Note>> =
            self.lib.notes(rows).into_iter().filter(|m| m.id != n.id && has(&self.out(m), n)).collect();
        let found = self.lib.ordered(found);
        self.backs.borrow_mut().insert(n.id, found.clone());
        Some(found)
    }

    /// The note that replaces n (`superseded_by`), if it names one.
    pub fn successor(&self, n: &Note) -> Option<Rc<Note>> {
        for value in as_list(&n.meta, "superseded_by") {
            let mut names: Vec<String> = LINK.captures_iter(&value).map(|c| c[1].to_string()).collect();
            if names.is_empty() {
                names.push(value.clone());
            }
            for name in names {
                if let Some(t) = self.lib.resolve(py::strip(&name), Some(&n.shelf)) {
                    if t.id != n.id {
                        return Some(t);
                    }
                }
            }
        }
        None
    }

    /// [(note, weight, why)], strongest first. A link is strong; a link through a hub is weak; `similar` adds that
    /// many notes whose text is nearest, linked or not.
    pub fn related(&self, n: &Note, similar: usize) -> Vec<(Rc<Note>, f64, Vec<String>)> {
        let mut weight: IndexMap<i64, (Rc<Note>, f64, Vec<String>)> = IndexMap::new();
        let mut add = |m: &Rc<Note>, w: f64, reason: String| {
            if m.id != n.id && (!is_reference(m) || reason.starts_with("replace")) {
                let e = weight.entry(m.id).or_insert_with(|| (m.clone(), 0.0, Vec::new()));
                e.1 += w;
                e.2.push(reason);
            }
        };
        let succ = self.successor(n);
        if let Some(s) = &succ {
            add(s, 2.0, "replaces it".into());
        }
        let backs = self.back(n, 2000).unwrap_or_default();
        let older: Vec<Rc<Note>> =
            backs.iter().filter(|m| self.successor(m).is_some_and(|s| s.id == n.id)).cloned().collect();
        for m in &older {
            add(m, 1.5, "replaced by it".into());
        }
        let outs = self.out(n);
        for m in &outs {
            if succ.as_ref().is_none_or(|s| s.id != m.id) {
                add(m, 1.0, "linked from it".into());
            }
        }
        for m in &backs {
            if !has(&older, m) {
                add(m, 0.8, "links to it".into());
            }
        }
        let direct: Vec<Rc<Note>> = outs.iter().chain(backs.iter()).cloned().collect();
        for src in n.sources() {
            for m in self.lib.notes(self.lib.ids("select id from source where src = ? limit 50", &[text(&src)])) {
                add(&m, 0.6, format!("also cites {src}"));
            }
        }
        for r in self.lib.strings("select value from derived where id = ? and kind = 'ref'", &[Value::Integer(n.id)]) {
            let ids = self.lib.ids("select id from derived where kind = 'ref' and value = ? limit 51", &[text(&r)]);
            if ids.len() <= 50 {
                for m in self.lib.notes(ids) {
                    add(&m, 0.5, format!("also mentions {r}"));
                }
            }
        }
        for hub in outs.iter().chain(backs.iter()) {
            if hub.tags.contains("moc") {
                continue;
            }
            let Some(hub_back) = self.back(hub, 50) else { continue };
            let fan: Vec<Rc<Note>> = hub_back.into_iter().chain(self.out(hub)).collect();
            if fan.len() > 50 {
                continue;
            }
            for m in &fan {
                if !has(&direct, m) {
                    add(m, 0.3 / ((2 + fan.len()) as f64).log2(), format!("via [[{}]]", hub.title));
                }
            }
        }
        if similar > 0 && !n.top.is_empty() {
            let common = 50.max(self.lib.df_total() / 20);   // a term in over 5% of notes says little of likeness
            let mut rare: Vec<&str> = py::split_ws(&n.top).into_iter().filter(|t| { let d = self.lib.df(t); 1 < d && d <= common }).collect();
            rare.sort_by_key(|t| self.lib.df(t));
            rare.truncate(6);
            let hits = if rare.is_empty() {
                Vec::new()
            } else {
                self.lib.fts(&rare.iter().map(|t| quoted(t)).collect::<Vec<_>>().join(" OR "), &None, similar + 1)
            };
            let near: Vec<(f64, Rc<Note>)> = hits
                .into_iter()
                .filter_map(|(i, sc)| self.lib.note(i).map(|m| (sc, m)))
                .filter(|(_, m)| m.id != n.id)
                .take(similar)
                .collect();
            for (sc, m) in &near {
                add(m, 0.5 * sc / near[0].0, "similar text".into());
            }
        }
        let mut out: Vec<(Rc<Note>, f64, Vec<String>)> = weight.into_values().filter(|(_, w, _)| *w >= 0.01).collect();
        out.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.ref_.cmp(&b.0.ref_)));
        out
    }
}

/// The reasons a note is beside another, each once, in a line of 160 letters at most.
pub fn summary(reasons: &[String]) -> String {
    let mut once: Vec<&String> = Vec::new();
    for r in reasons {
        if !once.contains(&r) {
            once.push(r);
        }
    }
    py::first_chars(&once.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("; "), 160).to_string()
}
