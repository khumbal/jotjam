//! How notes tie to one another: typed links out and back, replacements (transitive), shared code files and
//! symbols, shared sources, ticket ids, shortest paths, impact analysis, Personalized PageRank, and link suggestions.

use crate::analyze::{top_terms, READ_AT};
use crate::common::is_reference;
use crate::index::Library;
use crate::note::{as_list, Note};
use crate::py;
use crate::search::{quoted, scope_sql, Where};
use crate::text::terms;
use indexmap::IndexMap;
use regex::Regex;
use rusqlite::types::Value;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::LazyLock;

pub static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[([^\]|#]+)(?:#[^\]|]*)?(?:\|[^\]]*)?\]\]").unwrap());
static FILE_LINE_TAIL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[:#]\S*$").unwrap());

fn text(s: &str) -> Value {
    Value::Text(s.to_string())
}

pub fn normalize_file_query(path: &str) -> String {
    let trimmed = FILE_LINE_TAIL.replace(py::strip(path), "");
    trimmed.trim_start_matches("./").replace('\\', "/").to_lowercase()
}

#[derive(Clone)]
pub struct TypedEdge {
    pub target: Rc<Note>,
    pub rel: String,
    pub section: usize,
}

#[derive(Clone)]
pub struct PathHop {
    pub from: Rc<Note>,
    pub to: Rc<Note>,
    pub rel: String,
    pub direction: &'static str, // "out", "in", or "shared"
    pub section: usize,
}

#[derive(Clone)]
pub struct ImpactEntry {
    pub note: Rc<Note>,
    pub depth: usize,
    pub rel: String,
    pub via: Option<String>,
    pub bucket: &'static str,
}

#[derive(Clone)]
pub struct ChainEntry {
    pub note: Rc<Note>,
    pub is_active: bool,
    pub is_target: bool,
    pub dated_sections: usize,
    pub latest_date: String,
}

#[derive(Clone)]
pub struct Chain {
    pub entries: Vec<ChainEntry>,
    pub active: Rc<Note>,
    pub has_cycle: bool,
}

#[derive(Clone)]
pub struct LinkSuggestion {
    pub from: Rc<Note>,
    pub to: Rc<Note>,
    pub suggested_rel: &'static str,
    pub score: f64,
    pub reasons: Vec<String>,
}

pub struct Subgraph {
    pub nodes: Vec<Rc<Note>>,
    pub edges: Vec<(Rc<Note>, Rc<Note>, String, usize)>,
    pub unresolved: Vec<(Rc<Note>, String, String, usize)>,
    pub orphans: Vec<Rc<Note>>,
}

pub struct Graph<'a> {
    pub lib: &'a Library,
    outs: RefCell<HashMap<i64, Vec<Rc<Note>>>>,
    backs: RefCell<HashMap<i64, Vec<Rc<Note>>>>,
    typed_outs: RefCell<HashMap<i64, Vec<TypedEdge>>>,
}

fn has(list: &[Rc<Note>], n: &Note) -> bool {
    list.iter().any(|m| m.id == n.id)
}

impl<'a> Graph<'a> {
    pub fn new(lib: &'a Library) -> Graph<'a> {
        Graph { lib, outs: Default::default(), backs: Default::default(), typed_outs: Default::default() }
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

    /// Typed outgoing edges of `n` (resolved, never itself).
    pub fn out_typed(&self, n: &Note) -> Vec<TypedEdge> {
        if let Some(done) = self.typed_outs.borrow().get(&n.id) {
            return done.clone();
        }
        let rows: Vec<(String, String, String, i64)> = self.lib.rows(
            "select shelf, key, rel, section from edge where src = ? and shelf = ''",
            &[Value::Integer(n.id)],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        );
        let mut seen: HashSet<(i64, String, usize)> = HashSet::new();
        let mut out: Vec<TypedEdge> = Vec::new();
        for (_, key, rel, sec) in rows {
            if let Some(t) = self.lib.resolve(&key, Some(&n.shelf)) {
                let sec = sec.max(0) as usize;
                if t.id != n.id && seen.insert((t.id, rel.clone(), sec)) {
                    out.push(TypedEdge { target: t, rel, section: sec });
                }
            }
        }
        self.typed_outs.borrow_mut().insert(n.id, out.clone());
        out
    }

    /// Typed incoming edges to `n` (up to `cap` candidate sources).
    pub fn back_typed(&self, n: &Note, cap: usize) -> Vec<(Rc<Note>, String, usize)> {
        let mut keys: Vec<String> = n.names.iter().cloned().collect();
        if !keys.contains(&n.relkey) {
            keys.push(n.relkey.clone());
        }
        keys.sort();
        let mut args: Vec<Value> = keys.iter().map(|k| text(k)).collect();
        args.push(text(&n.shelf));
        args.push(Value::Integer(cap as i64 + 1));
        let rows = self.lib.ids(
            &format!("select distinct src from edge where key in ({}) and shelf in ('', ?) limit ?", vec!["?"; keys.len()].join(",")),
            &args,
        );
        if rows.len() > cap {
            return Vec::new();
        }
        let mut out: Vec<(Rc<Note>, String, usize)> = Vec::new();
        for m in self.lib.ordered(self.lib.notes(rows)) {
            if m.id == n.id {
                continue;
            }
            for e in self.out_typed(&m) {
                if e.target.id == n.id {
                    out.push((m.clone(), e.rel, e.section));
                }
            }
        }
        out
    }

    /// Code files indexed for `n` (from sources, fix_in, and "where to read").
    pub fn code_files_of(&self, n: &Note) -> Vec<String> {
        self.lib.strings("select value from derived where id = ? and kind = 'code_file' order by value", &[Value::Integer(n.id)])
    }

    /// Code symbols indexed for `n`.
    pub fn symbols_of(&self, n: &Note) -> Vec<String> {
        self.lib.strings("select value from derived where id = ? and kind = 'symbol' order by value", &[Value::Integer(n.id)])
    }

    /// Notes that reference a code file: exact match, relative suffix match, or bare-filename match
    /// (without colliding `src/a/index.ts` against `src/b/index.ts` when a directory was specified).
    pub fn notes_for_file(&self, raw_path: &str, at: &Where) -> Vec<Rc<Note>> {
        let q = normalize_file_query(raw_path);
        if q.is_empty() {
            return Vec::new();
        }
        let has_dir = q.contains('/');
        let base = q.rsplit('/').next().unwrap_or(&q).to_string();
        let (sc_sql, sc_args) = scope_sql(at, "note.");
        let shelf_sql = if at.is_some() { " and note.shelf = ?" } else { "" };
        let (cond, mut args) = if has_dir {
            (
                "(derived.value = ? or ? like '%/' || derived.value or derived.value like ? or derived.value = ?)",
                vec![text(&q), text(&q), text(&format!("%/{q}")), text(&base)],
            )
        } else {
            (
                "(derived.value = ? or derived.value like ?)",
                vec![text(&q), text(&format!("%/{q}"))],
            )
        };
        if let Some((shelf, _)) = at {
            args.push(text(shelf));
        }
        args.extend(sc_args);
        let ids = self.lib.ids(
            &format!(
                "select distinct derived.id from derived join note on note.id = derived.id \
                 where derived.kind = 'code_file' and {cond}{shelf_sql}{sc_sql}"
            ),
            &args,
        );
        self.lib.ordered(self.lib.notes(ids))
    }

    /// Notes that reference a code symbol (exact, Class#method, or .method suffix).
    pub fn notes_for_symbol(&self, raw_sym: &str, at: &Where) -> Vec<Rc<Note>> {
        let q = py::strip(raw_sym).to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        let (sc_sql, sc_args) = scope_sql(at, "note.");
        let shelf_sql = if at.is_some() { " and note.shelf = ?" } else { "" };
        let mut args = vec![text(&q), text(&format!("%#{q}")), text(&format!("%.{q}"))];
        if let Some((shelf, _)) = at {
            args.push(text(shelf));
        }
        args.extend(sc_args);
        let ids = self.lib.ids(
            &format!(
                "select distinct derived.id from derived join note on note.id = derived.id \
                 where derived.kind = 'symbol' and (derived.value = ? or derived.value like ? or derived.value like ?){shelf_sql}{sc_sql}"
            ),
            &args,
        );
        self.lib.ordered(self.lib.notes(ids))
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
        // also check inline `superseded_by:: [[target]]`
        for e in self.out_typed(n) {
            if e.rel == "superseded_by" {
                return Some(e.target);
            }
        }
        // or another note declaring `supersedes: [[n]]`
        for (m, rel, _) in self.back_typed(n, 200) {
            if rel == "supersedes" {
                return Some(m);
            }
        }
        None
    }

    /// Transitive successor: follows `superseded_by` / `supersedes` until the latest active note (cycle-safe).
    pub fn latest_successor(&self, n: &Note) -> Option<Rc<Note>> {
        let mut seen: HashSet<i64> = HashSet::from([n.id]);
        let mut cur = self.successor(n)?;
        while seen.insert(cur.id) {
            match self.successor(&cur) {
                Some(next) if !seen.contains(&next.id) => cur = next,
                _ => break,
            }
        }
        if cur.id == n.id { None } else { Some(cur) }
    }

    /// Full supersession lineage containing `n`, oldest first, plus which note is the active truth.
    pub fn chain(&self, n: &Rc<Note>) -> Chain {
        // walk backwards to find oldest predecessor
        let mut back_chain: Vec<Rc<Note>> = Vec::new();
        let mut seen: HashSet<i64> = HashSet::from([n.id]);
        let mut cur = n.clone();
        let mut has_cycle = false;
        loop {
            let pred = self.back_typed(&cur, 200).into_iter().find(|(_, rel, _)| rel == "superseded_by").map(|(m, _, _)| m)
                .or_else(|| self.out_typed(&cur).into_iter().find(|e| e.rel == "supersedes").map(|e| e.target));
            match pred {
                Some(p) if seen.insert(p.id) => {
                    back_chain.push(p.clone());
                    cur = p;
                }
                Some(_) => {
                    has_cycle = true;
                    break;
                }
                None => break,
            }
        }
        back_chain.reverse();
        let mut forward: Vec<Rc<Note>> = vec![n.clone()];
        let mut cur = n.clone();
        loop {
            match self.successor(&cur) {
                Some(next) if seen.insert(next.id) => {
                    forward.push(next.clone());
                    cur = next;
                }
                Some(_) => {
                    has_cycle = true;
                    break;
                }
                None => break,
            }
        }
        let all: Vec<Rc<Note>> = back_chain.into_iter().chain(forward).collect();
        let active = all.last().cloned().unwrap_or_else(|| n.clone());
        let entries = all.into_iter().map(|m| {
            let dated = m.sections().iter().filter(|s| s.entry == Some(s.n)).count();
            ChainEntry {
                is_active: m.id == active.id,
                is_target: m.id == n.id,
                latest_date: m.as_of(),
                dated_sections: dated,
                note: m,
            }
        }).collect();
        Chain { entries, active, has_cycle }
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
        let typed_out_map: HashMap<i64, Vec<String>> = {
            let mut m: HashMap<i64, Vec<String>> = HashMap::new();
            for e in self.out_typed(n) {
                if e.rel != "links_to" && e.rel != "superseded_by" {
                    m.entry(e.target.id).or_default().push(e.rel);
                }
            }
            m
        };
        let typed_in_map: HashMap<i64, Vec<String>> = {
            let mut m: HashMap<i64, Vec<String>> = HashMap::new();
            for (src, rel, _) in self.back_typed(n, 2000) {
                if rel != "links_to" && rel != "superseded_by" {
                    m.entry(src.id).or_default().push(rel);
                }
            }
            m
        };
        for m in &outs {
            if succ.as_ref().is_none_or(|s| s.id != m.id) {
                if let Some(rels) = typed_out_map.get(&m.id) {
                    for r in rels {
                        add(m, 1.2, format!("{r} it"));
                    }
                } else {
                    add(m, 1.0, "linked from it".into());
                }
            }
        }
        for m in &backs {
            if !has(&older, m) {
                if let Some(rels) = typed_in_map.get(&m.id) {
                    for r in rels {
                        add(m, 1.0, format!("{r} by it"));
                    }
                } else {
                    add(m, 0.8, "links to it".into());
                }
            }
        }
        let direct: Vec<Rc<Note>> = outs.iter().chain(backs.iter()).cloned().collect();
        let own_sources_list = n.sources();
        let own_sources: HashSet<String> = own_sources_list.iter().cloned().collect();
        for src in &own_sources_list {
            for m in self.lib.notes(self.lib.ids("select id from source where src = ? limit 50", &[text(src)])) {
                add(&m, 0.6, format!("also cites {src}"));
            }
        }
        for cf in self.code_files_of(n) {
            if own_sources.contains(&cf) {
                continue;
            }
            let ids = self.lib.ids("select id from derived where kind = 'code_file' and value = ? limit 51", &[text(&cf)]);
            if ids.len() <= 50 {
                for m in self.lib.notes(ids) {
                    add(&m, 0.7, format!("also touches {cf}"));
                }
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

    /// Shortest typed path between `start` and `goal` (up to `max_hops`), walking typed links out/in and shared code files.
    pub fn shortest_path(&self, start: &Rc<Note>, goal: &Rc<Note>, max_hops: usize) -> Option<Vec<PathHop>> {
        if start.id == goal.id {
            return Some(Vec::new());
        }
        let max_hops = max_hops.clamp(1, 8);
        let mut visited: HashSet<i64> = HashSet::from([start.id]);
        let mut parent: HashMap<i64, (i64, PathHop)> = HashMap::new();
        let mut queue: VecDeque<(Rc<Note>, usize)> = VecDeque::from([(start.clone(), 0)]);
        while let Some((cur, depth)) = queue.pop_front() {
            if depth >= max_hops {
                continue;
            }
            let mut nexts: Vec<PathHop> = Vec::new();
            for e in self.out_typed(&cur) {
                nexts.push(PathHop { from: cur.clone(), to: e.target, rel: e.rel, direction: "out", section: e.section });
            }
            for (src, rel, sec) in self.back_typed(&cur, 200) {
                nexts.push(PathHop { from: cur.clone(), to: src, rel, direction: "in", section: sec });
            }
            for cf in self.code_files_of(&cur) {
                let ids = self.lib.ids("select id from derived where kind = 'code_file' and value = ? limit 25", &[text(&cf)]);
                for m in self.lib.notes(ids) {
                    if m.id != cur.id {
                        nexts.push(PathHop { from: cur.clone(), to: m, rel: format!("shared_code:{cf}"), direction: "shared", section: 0 });
                    }
                }
            }
            for hop in nexts {
                let nid = hop.to.id;
                if nid != goal.id && is_reference(&hop.to) && hop.to.tags.contains("moc") {
                    continue; // avoid routing through high-fanout index/MOC hubs unless it is the goal
                }
                if !visited.insert(nid) {
                    continue;
                }
                let next_note = hop.to.clone();
                parent.insert(nid, (cur.id, hop));
                if nid == goal.id {
                    let mut path: Vec<PathHop> = Vec::new();
                    let mut k = goal.id;
                    while let Some((prev, h)) = parent.remove(&k) {
                        path.push(h);
                        k = prev;
                    }
                    path.reverse();
                    return Some(path);
                }
                queue.push_back((next_note, depth + 1));
            }
        }
        None
    }

    fn impact_bucket(n: &Note, rel: &str) -> &'static str {
        if rel == "conflicts_with" {
            return "conflicts";
        }
        if n.tags.contains("decision") || n.tags.contains("rule") {
            "governing"
        } else if n.tags.contains("system") || n.tags.contains("service") || n.tags.contains("flow") || n.tags.contains("journey") {
            "systems_and_flows"
        } else if n.tags.contains("case") || n.tags.contains("symptom") {
            "cases_and_symptoms"
        } else {
            "other"
        }
    }

    /// Blast radius from a set of seed notes up to `depth` hops along reverse dependencies, affects, conflicts, and shared code.
    pub fn impact_from(&self, seeds: &[(Rc<Note>, String)], depth: usize) -> Vec<ImpactEntry> {
        let max_depth = depth.clamp(1, 4);
        let mut seen: HashSet<i64> = HashSet::new();
        let mut out: Vec<ImpactEntry> = Vec::new();
        let mut queue: VecDeque<(Rc<Note>, usize)> = VecDeque::new();
        for (n, reason) in seeds {
            if seen.insert(n.id) {
                out.push(ImpactEntry {
                    bucket: Self::impact_bucket(n, reason),
                    note: n.clone(),
                    depth: 0,
                    rel: reason.clone(),
                    via: None,
                });
                queue.push_back((n.clone(), 0));
            }
        }
        while let Some((cur, d)) = queue.pop_front() {
            if d >= max_depth {
                continue;
            }
            let mut candidates: Vec<(Rc<Note>, String)> = Vec::new();
            for (src, rel, _) in self.back_typed(&cur, 200) {
                if !is_reference(&src) {
                    candidates.push((src, rel));
                }
            }
            for e in self.out_typed(&cur) {
                if !is_reference(&e.target) && matches!(e.rel.as_str(), "affects" | "implements" | "conflicts_with" | "superseded_by" | "governed_by" | "constrained_by") {
                    candidates.push((e.target, e.rel));
                }
            }
            for cf in self.code_files_of(&cur) {
                let ids = self.lib.ids("select id from derived where kind = 'code_file' and value = ? limit 25", &[text(&cf)]);
                for m in self.lib.notes(ids) {
                    if !is_reference(&m) {
                        candidates.push((m, format!("shared_code:{cf}")));
                    }
                }
            }
            for (m, rel) in candidates {
                if seen.insert(m.id) {
                    out.push(ImpactEntry {
                        bucket: Self::impact_bucket(&m, &rel),
                        note: m.clone(),
                        depth: d + 1,
                        rel,
                        via: Some(cur.ref_.clone()),
                    });
                    queue.push_back((m, d + 1));
                }
            }
        }
        out
    }

    /// One-step Personalized PageRank over the local 2-hop typed/code graph around `seeds`.
    /// Surfaces multi-hop associative neighbors that lexical/dense seed search alone misses.
    pub fn ppr(&self, seeds: &[(i64, f64)], iterations: usize, damping: f64) -> Vec<(Rc<Note>, f64)> {
        if seeds.is_empty() {
            return Vec::new();
        }
        let seed_sum: f64 = seeds.iter().map(|(_, w)| w.max(0.0)).sum();
        if seed_sum <= 0.0 {
            return Vec::new();
        }
        let mut restart: HashMap<i64, f64> = HashMap::new();
        for (id, w) in seeds {
            *restart.entry(*id).or_insert(0.0) += w.max(0.0) / seed_sum;
        }
        // gather 2-hop local adjacency
        let mut adj: HashMap<i64, Vec<(i64, f64)>> = HashMap::new();
        let mut frontier: Vec<i64> = restart.keys().copied().collect();
        let mut expanded: HashSet<i64> = HashSet::new();
        for _hop in 0..2 {
            let mut next_frontier: Vec<i64> = Vec::new();
            for nid in frontier {
                if !expanded.insert(nid) {
                    continue;
                }
                let Some(n) = self.lib.note(nid) else { continue };
                let mut edges: HashMap<i64, f64> = HashMap::new();
                for e in self.out_typed(&n) {
                    if is_reference(&e.target) {
                        continue;
                    }
                    let w = if e.rel == "links_to" { 1.0 } else { 1.4 };
                    *edges.entry(e.target.id).or_insert(0.0) += w;
                }
                for (src, rel, _) in self.back_typed(&n, 80) {
                    if is_reference(&src) {
                        continue;
                    }
                    let w = if rel == "links_to" { 0.8 } else { 1.2 };
                    *edges.entry(src.id).or_insert(0.0) += w;
                }
                for cf in self.code_files_of(&n) {
                    let ids = self.lib.ids("select id from derived where kind = 'code_file' and value = ? limit 20", &[text(&cf)]);
                    for oid in ids {
                        if oid != nid {
                            *edges.entry(oid).or_insert(0.0) += 0.9;
                        }
                    }
                }
                let total_w: f64 = edges.values().sum();
                if total_w > 0.0 {
                    let list: Vec<(i64, f64)> = edges.into_iter().map(|(k, w)| (k, w / total_w)).collect();
                    for (k, _) in &list {
                        if !expanded.contains(k) {
                            next_frontier.push(*k);
                        }
                    }
                    adj.insert(nid, list);
                }
            }
            frontier = next_frontier;
        }
        let mut rank = restart.clone();
        for _ in 0..iterations.max(1) {
            let mut next: HashMap<i64, f64> = HashMap::new();
            for (id, r) in &restart {
                *next.entry(*id).or_insert(0.0) += (1.0 - damping) * r;
            }
            for (u, score) in &rank {
                if let Some(nbrs) = adj.get(u) {
                    for (v, p) in nbrs {
                        *next.entry(*v).or_insert(0.0) += damping * score * p;
                    }
                } else {
                    *next.entry(*u).or_insert(0.0) += damping * score;
                }
            }
            rank = next;
        }
        let mut out: Vec<(Rc<Note>, f64)> = rank
            .into_iter()
            .filter(|(id, sc)| !restart.contains_key(id) && *sc >= 0.01)
            .filter_map(|(id, sc)| self.lib.note(id).filter(|n| !is_reference(n)).map(|n| (n, sc)))
            .collect();
        out.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.ref_.cmp(&b.0.ref_)));
        out
    }

    /// Typed subgraph for a scope (optionally filtered by tag and/or relation type).
    pub fn subgraph(&self, at: &Where, tag: Option<&str>, rel: Option<&str>) -> Subgraph {
        let (sc_sql, sc_args) = scope_sql(at, "");
        let mut args: Vec<Value> = Vec::new();
        let where_clause = match at {
            Some((shelf, _)) => {
                args.push(text(shelf));
                args.extend(sc_args);
                format!("where shelf = ?{sc_sql}")
            }
            None => String::new(),
        };
        let ids = self.lib.ids(&format!("select id from note {where_clause}"), &args);
        let tag_low = tag.map(|t| t.to_lowercase());
        let rel_low = rel.map(|r| r.to_lowercase());
        let nodes: Vec<Rc<Note>> = self.lib.ordered(self.lib.notes(ids))
            .into_iter()
            .filter(|n| tag_low.as_ref().is_none_or(|t| n.tags.contains(t)))
            .collect();
        let node_ids: HashSet<i64> = nodes.iter().map(|n| n.id).collect();
        let mut edges: Vec<(Rc<Note>, Rc<Note>, String, usize)> = Vec::new();
        let mut unresolved: Vec<(Rc<Note>, String, String, usize)> = Vec::new();
        let mut connected: HashSet<i64> = HashSet::new();
        for n in &nodes {
            let rows: Vec<(String, String, i64)> = self.lib.rows(
                "select key, rel, section from edge where src = ? and shelf = ''",
                &[Value::Integer(n.id)],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            );
            for (key, r, sec) in rows {
                if rel_low.as_ref().is_some_and(|want| *want != r) {
                    continue;
                }
                let sec = sec.max(0) as usize;
                match self.lib.resolve(&key, Some(&n.shelf)) {
                    Some(t) if t.id != n.id => {
                        connected.insert(n.id);
                        if node_ids.contains(&t.id) {
                            connected.insert(t.id);
                        }
                        edges.push((n.clone(), t, r, sec));
                    }
                    None => unresolved.push((n.clone(), key, r, sec)),
                    _ => {}
                }
            }
        }
        let orphans: Vec<Rc<Note>> = nodes.iter().filter(|n| !connected.contains(&n.id) && !is_reference(n)).cloned().collect();
        Subgraph { nodes, edges, unresolved, orphans }
    }

    fn infer_rel(a: &Note, b: &Note) -> &'static str {
        if a.tags.contains("decision") && (b.tags.contains("research") || b.tags.contains("concept")) {
            "backed_by"
        } else if (a.tags.contains("research") || a.tags.contains("concept")) && b.tags.contains("decision") {
            "supports"
        } else if (a.tags.contains("system") || a.tags.contains("service") || a.tags.contains("flow"))
            && (b.tags.contains("decision") || b.tags.contains("rule"))
        {
            "governed_by"
        } else if (a.tags.contains("decision") || a.tags.contains("rule"))
            && (b.tags.contains("system") || b.tags.contains("service") || b.tags.contains("flow"))
        {
            "affects"
        } else if (a.tags.contains("case") || a.tags.contains("symptom")) && (b.tags.contains("decision") || b.tags.contains("rule")) {
            "governed_by"
        } else {
            "relates_to"
        }
    }

    /// Discover missing links between unlinked notes in scope based on shared code files, symbols, refs, codes, and rare terms.
    pub fn suggest_links(&self, at: &Where, limit: usize) -> Vec<LinkSuggestion> {
        let sg = self.subgraph(at, None, None);
        let notes: Vec<Rc<Note>> = sg.nodes.into_iter().filter(|n| !is_reference(n)).collect();
        if notes.len() < 2 {
            return Vec::new();
        }
        let mut linked_pairs: HashSet<(i64, i64)> = HashSet::new();
        for (a, b, _, _) in &sg.edges {
            let pair = if a.id < b.id { (a.id, b.id) } else { (b.id, a.id) };
            linked_pairs.insert(pair);
        }
        let by_id: HashMap<i64, Rc<Note>> = notes.iter().map(|n| (n.id, n.clone())).collect();
        let mut pair_scores: HashMap<(i64, i64), (f64, Vec<String>)> = HashMap::new();
        let mut record_group = |groups: BTreeMap<String, Vec<i64>>, weight: f64, label: &str| {
            for (val, mut ids) in groups {
                ids.sort();
                ids.dedup();
                if ids.len() < 2 || ids.len() > 20 {
                    continue;
                }
                for i in 0..ids.len() {
                    for j in i + 1..ids.len() {
                        let pair = (ids[i], ids[j]);
                        if linked_pairs.contains(&pair) {
                            continue;
                        }
                        let e = pair_scores.entry(pair).or_insert_with(|| (0.0, Vec::new()));
                        e.0 += weight;
                        let reason = format!("{label}: {val}");
                        if !e.1.contains(&reason) {
                            e.1.push(reason);
                        }
                    }
                }
            }
        };
        let mut by_file: BTreeMap<String, Vec<i64>> = BTreeMap::new();
        let mut by_sym: BTreeMap<String, Vec<i64>> = BTreeMap::new();
        let mut by_code: BTreeMap<String, Vec<i64>> = BTreeMap::new();
        let mut by_term: BTreeMap<String, Vec<i64>> = BTreeMap::new();
        let mut by_folder: BTreeMap<String, Vec<i64>> = BTreeMap::new();
        for n in &notes {
            for f in self.code_files_of(n) {
                by_file.entry(f).or_default().push(n.id);
            }
            for s in self.symbols_of(n) {
                by_sym.entry(s).or_default().push(n.id);
            }
            for c in as_list(&n.meta, "codes") {
                let c = py::strip(&c).to_lowercase();
                if !c.is_empty() {
                    by_code.entry(c).or_default().push(n.id);
                }
            }
            for t in py::split_ws(&subject_terms(n)) {
                if t.chars().count() >= 4 {
                    by_term.entry(t.to_string()).or_default().push(n.id);
                }
            }
            // project root folder (e.g. projects/<project>)
            let parts: Vec<&str> = n.rel.split('/').collect();
            if parts.len() >= 2 && parts[0] == "projects" {
                by_folder.entry(format!("{}:projects/{}", n.shelf, parts[1])).or_default().push(n.id);
            }
        }
        // a number names no subject, and a term more than half the notes in scope hold is the scope's own word, not
        // a tie between two of them (a term only two notes hold is always that pair's)
        by_term.retain(|t, ids| !t.chars().all(char::is_numeric) && (ids.len() <= 2 || ids.len() * 2 <= notes.len()));
        record_group(by_file, 3.0, "shared code file");
        record_group(by_sym, 2.0, "shared symbol");
        record_group(by_code, 2.5, "shared code");
        record_group(by_term, 0.8, "shared key term");
        // same project adds a small boost only if there is already another signal
        for (proj, mut ids) in by_folder {
            ids.sort();
            ids.dedup();
            for i in 0..ids.len() {
                for j in i + 1..ids.len() {
                    if let Some(e) = pair_scores.get_mut(&(ids[i], ids[j])) {
                        e.0 += 0.5;
                        e.1.push(format!("same project: {proj}"));
                    }
                }
            }
        }
        let mut out: Vec<LinkSuggestion> = pair_scores
            .into_iter()
            .filter(|(_, (sc, _))| *sc >= 1.6)
            .filter_map(|((a, b), (score, reasons))| {
                let na = by_id.get(&a)?.clone();
                let nb = by_id.get(&b)?.clone();
                let suggested_rel = Self::infer_rel(&na, &nb);
                Some(LinkSuggestion { from: na, to: nb, suggested_rel, score, reasons })
            })
            .collect();
        out.sort_by(|a, b| b.score.total_cmp(&a.score).then_with(|| a.from.ref_.cmp(&b.from.ref_)));
        out.truncate(limit);
        out
    }
}

/// A note's heaviest terms without its "where to read" sections: those name repos, paths and commits that many
/// notes share, which says nothing of two notes being about the same thing. A note with no such section keeps the
/// terms the index holds.
pub fn subject_terms(n: &Note) -> String {
    let secs = n.sections();
    if !secs.iter().any(|sec| READ_AT.is_match(&sec.heading)) {
        return n.top.clone();
    }
    let body: Vec<&str> = secs
        .iter()
        .filter(|sec| !READ_AT.is_match(&sec.heading))
        .flat_map(|sec| [sec.heading.as_str(), sec.text.as_str()])
        .collect();
    let mut names = vec![n.title.clone(), n.stem.clone()];
    names.extend(as_list(&n.meta, "aliases"));
    names.extend(as_list(&n.meta, "codes"));
    top_terms(&terms(&body.join("\n")), &terms(&names.join(" ")))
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
