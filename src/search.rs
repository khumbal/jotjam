//! Reading the index: a note by its name, and the search over the notes' terms. As `kb/index.py` reads it.

use crate::base::has_thai;
use crate::index::Library;
use crate::lexicon::Lexicon;
use crate::note::Note;
use crate::py;
use crate::text::{is_stop, lower_str, run_of, stem, terms, units, words};
use indexmap::IndexMap;
use rusqlite::types::Value;
use std::collections::BTreeSet;
use std::rc::Rc;

/// `--in`: a shelf and a folder of it ("" for the whole shelf).
pub type Where = Option<(String, String)>;

const NOTE_COLUMNS: &str = "note.id, note.shelf, note.rel, note.title, note.meta, note.names, note.tags, note.links, \
                            note.dates, note.top";

pub fn quoted(term: &str) -> String {
    format!("\"{}\"", term.replace('"', "\"\""))
}

/// `outer` holds `inner`: everywhere holds all; a shelf its folders; a folder its sub-folders.
pub fn scope_holds(outer: &str, inner: &str) -> bool {
    if outer.is_empty() || outer == inner {
        return true;
    }
    inner.starts_with(&format!("{outer}{}", if outer.contains(':') { "/" } else { ":" }))
}

/// Where both hold: the narrower of two nested scopes; None when they are apart.
pub fn scope_meet(a: &str, b: &str) -> Option<String> {
    if scope_holds(a, b) {
        Some(b.to_string())
    } else if scope_holds(b, a) {
        Some(a.to_string())
    } else {
        None
    }
}

/// A scope as `--in`'s (shelf, folder), None for everywhere.
pub fn scope_where(scope: &str) -> Where {
    if scope.is_empty() {
        return None;
    }
    let (shelf, folder) = scope.split_once(':').unwrap_or((scope, ""));
    Some((shelf.to_string(), folder.to_string()))
}

pub fn where_scope(at: &Where) -> String {
    match at {
        None => String::new(),
        Some((shelf, folder)) if folder.is_empty() => shelf.clone(),
        Some((shelf, folder)) => format!("{shelf}:{folder}"),
    }
}

pub fn scope_name(scope: &str) -> &str {
    if scope.is_empty() { "everywhere" } else { scope }
}

/// `--in shelf:folder` as SQL on note.rel (the shelf is matched apart).
pub fn scope_sql(at: &Where, prefix: &str) -> (String, Vec<Value>) {
    match at {
        Some((_, folder)) if !folder.is_empty() => {
            let f = folder.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
            (format!(" and {prefix}rel like ? escape '\\'"), vec![Value::Text(format!("{f}/%"))])
        }
        _ => (String::new(), Vec::new()),
    }
}

fn text(s: &str) -> Value {
    Value::Text(s.to_string())
}

impl Library {
    /// The rows of a query, each made by `row`; none when the query fails.
    pub fn rows<T>(&self, sql: &str, args: &[Value], row: impl Fn(&rusqlite::Row) -> rusqlite::Result<T>) -> Vec<T> {
        let Ok(mut st) = self.db.prepare_cached(sql) else { return Vec::new() };
        let Ok(found) = st.query_map(rusqlite::params_from_iter(args.iter()), |r| row(r)) else { return Vec::new() };
        found.flatten().collect()
    }

    pub fn ids(&self, sql: &str, args: &[Value]) -> Vec<i64> {
        self.rows(sql, args, |r| r.get(0))
    }

    pub fn strings(&self, sql: &str, args: &[Value]) -> Vec<String> {
        self.rows(sql, args, |r| Ok(r.get::<_, Option<String>>(0)?.unwrap_or_default()))
    }

    pub fn has(&self, sql: &str, args: &[Value]) -> bool {
        !self.rows(sql, args, |_| Ok(())).is_empty()
    }

    pub fn order(&self, shelf: &str) -> usize {
        self.shelves.iter().position(|(n, _)| n == shelf).unwrap_or(99)
    }

    pub fn has_shelf(&self, name: &str) -> bool {
        self.shelves.iter().any(|(n, _)| n == name)
    }

    pub fn note(&self, i: i64) -> Option<Rc<Note>> {
        if let Some(n) = self.cache.borrow().get(&i) {
            return n.clone();
        }
        let found = self
            .rows(&format!("select {NOTE_COLUMNS} from note where id = ?"), &[Value::Integer(i)], |r| {
                let shelf: String = r.get(1)?;
                let root = self.shelves.iter().find(|(n, _)| *n == shelf).map(|(_, p)| p.clone());
                let s = |k: usize| -> rusqlite::Result<String> { Ok(r.get::<_, Option<String>>(k)?.unwrap_or_default()) };
                Ok(Note::new(r.get(0)?, shelf, s(2)?, s(3)?, &s(4)?, &s(5)?, &s(6)?, &s(7)?, &s(8)?, s(9)?, root))
            })
            .into_iter()
            .next()
            .map(Rc::new);
        self.cache.borrow_mut().insert(i, found.clone());
        found
    }

    /// The notes of these ids, each once, in the order given.
    pub fn notes(&self, ids: impl IntoIterator<Item = i64>) -> Vec<Rc<Note>> {
        let mut seen = Vec::new();
        let mut out = Vec::new();
        for i in ids {
            if !seen.contains(&i) {
                seen.push(i);
                out.extend(self.note(i));
            }
        }
        out
    }

    /// In shelf order, then by path.
    pub fn ordered(&self, mut found: Vec<Rc<Note>>) -> Vec<Rc<Note>> {
        found.sort_by(|a, b| (self.order(&a.shelf), &a.rel).cmp(&(self.order(&b.shelf), &b.rel)));
        found
    }

    /// Every note in a scope, in shelf order then path. They are not kept: a walk of a big library stays small.
    pub fn all(&self, at: &Where) -> Vec<Rc<Note>> {
        let (sql, args) = scope_sql(at, "");
        let mut out = Vec::new();
        for (name, _) in &self.shelves {
            if at.as_ref().is_some_and(|(shelf, _)| shelf != name) {
                continue;
            }
            let mut a = vec![text(name)];
            a.extend(args.iter().cloned());
            for i in self.ids(&format!("select id from note where shelf = ?{sql} order by rel"), &a) {
                out.extend(self.note(i));
                self.cache.borrow_mut().remove(&i);
            }
        }
        out
    }

    /// `shelf:rest` → (shelf, rest) when shelf is registered, else (None, the whole).
    pub fn split_ref<'a>(&self, name: &'a str) -> (Option<&'a str>, &'a str) {
        match name.split_once(':') {
            Some((head, rest)) if self.has_shelf(head) => (Some(head), rest),
            _ => (None, name),
        }
    }

    /// The notes a name means: `shelf:` narrows to that shelf; a path wins over a name; the home shelf first.
    pub fn matches(&self, name: &str, home: Option<&str>) -> Vec<Rc<Note>> {
        let (shelf, rest) = self.split_ref(py::strip(name));
        let key = py::remove_suffix(&py::strip(rest).to_lowercase(), ".md").to_string();
        let only = if shelf.is_some() { " and note.shelf = ?" } else { "" };
        let mut args = vec![text(&key)];
        args.extend(shelf.map(text));
        let mut found = self.notes(self.ids(&format!("select id from note where relkey = ?{only}"), &args));
        if found.is_empty() {
            found = self.notes(self.ids(
                &format!("select note.id from name join note on note.id = name.id where name.name = ?{only}"),
                &args,
            ));
        }
        let mut found = self.ordered(found);
        if let Some(h) = home {
            if found.len() > 1 && found.iter().any(|n| n.shelf == h) {
                found.retain(|n| n.shelf == h);
            }
        }
        found
    }

    pub fn resolve(&self, name: &str, home: Option<&str>) -> Option<Rc<Note>> {
        let mut found = self.matches(name, home);
        if found.len() == 1 { found.pop() } else { None }
    }

    /// (id, score) of the notes an FTS5 expression matches, best first: names count 3, tags 2, text 1.
    pub fn fts(&self, expr: &str, at: &Where, limit: usize) -> Vec<(i64, f64)> {
        let rank = "bm25(fts, 3.0, 2.0, 1.0, 1.0)";
        let row = |r: &rusqlite::Row| Ok((r.get::<_, i64>(0)?, -r.get::<_, f64>(1)?));
        match at {
            None => self.rows(
                &format!("select rowid, {rank} from fts where fts match ? order by {rank} limit ?"),
                &[text(expr), Value::Integer(limit as i64)],
                row,
            ),
            Some((shelf, _)) => {
                let (sql, args) = scope_sql(at, "note.");
                let mut a = vec![text(expr), text(shelf)];
                a.extend(args);
                a.push(Value::Integer(limit as i64));
                self.rows(
                    &format!("select fts.rowid, {rank} from fts cross join note on note.id = fts.rowid \
                              where fts match ? and note.shelf = ?{sql} order by {rank} limit ?"),
                    &a,
                    row,
                )
            }
        }
    }

    /// The newest notes an expression matches, without scoring them all.
    pub fn newest(&self, expr: &str, at: &Where, limit: usize) -> Vec<i64> {
        match at {
            None => self.ids("select rowid from fts where fts match ? order by rowid desc limit ?",
                             &[text(expr), Value::Integer(limit as i64)]),
            Some((shelf, _)) => {
                let (sql, args) = scope_sql(at, "note.");
                let mut a = vec![text(expr), text(shelf)];
                a.extend(args);
                a.push(Value::Integer(limit as i64));
                self.ids(
                    &format!("select fts.rowid from fts cross join note on note.id = fts.rowid where fts match ? and \
                              note.shelf = ?{sql} order by fts.rowid desc limit ?"),
                    &a,
                )
            }
        }
    }

    /// How many notes hold a term (FTS5's own vocabulary).
    pub fn df(&self, term: &str) -> i64 {
        if self.total.get().is_none() {
            let _ = self.db.execute_batch("create virtual table if not exists temp.vocab using fts5vocab(main, fts, 'row')");
            let n = self.ids("select count(*) from note", &[]).first().copied().unwrap_or(0);
            self.total.set(Some(if n == 0 { 1 } else { n }));
        }
        if let Some(n) = self.vocab.borrow().get(term) {
            return *n;
        }
        let n = self.ids("select doc from temp.vocab where term = ?", &[text(term)]).first().copied().unwrap_or(0);
        self.vocab.borrow_mut().insert(term.to_string(), n);
        n
    }

    pub fn df_total(&self) -> i64 {
        self.df("");
        self.total.get().unwrap_or(1)
    }

    /// A Thai run as index words, cut by the library's own vocabulary (longest word first), or None when the
    /// index has no words for it — then its three-letter pieces are searched.
    pub fn thai_query(&self, run: &str) -> Option<Vec<String>> {
        if self.analyzer == crate::index::ANALYZER {
            return None;
        }
        let chars: Vec<char> = run.chars().collect();
        let (mut out, mut i) = (Vec::new(), 0);
        while i < chars.len() {
            let mut cut = None;
            for j in (i + 1..=chars.len().min(i + 24)).rev() {
                let word: String = chars[i..j].iter().collect();
                if self.has("select 1 from thai where word = ?", &[text(&word)]) {
                    cut = Some((word, j));
                    break;
                }
            }
            let (word, j) = cut?;
            out.push(word);
            i = j;
        }
        Some(out)
    }

    /// One query unit as FTS5: an English term anywhere, a Thai run as a phrase of words (fast) or pieces.
    fn unit_expr(&self, unit: &[String], fast: bool) -> String {
        if unit.len() == 1 && !has_thai(&unit[0]) {
            return quoted(&unit[0]);
        }
        if fast {
            if let Some(cut) = self.thai_query(&run_of(unit)).filter(|c| !c.is_empty()) {
                return format!("words : {}", quoted(&cut.join(" ")));
            }
        }
        if unit.len() == 1 && unit[0].chars().count() == 2 && has_thai(&unit[0]) {
            return format!("{}*", quoted(&unit[0]));   // a two-letter Thai word: the start of a three-letter piece
        }
        if unit.len() > 1 { format!("body : {}", quoted(&unit.join(" "))) } else { quoted(&unit[0]) }
    }

    /// How many notes hold a query unit at most: its rarest term (a Thai run: its rarest word, else piece).
    pub fn unit_df(&self, unit: &[String]) -> i64 {
        if has_thai(&unit[0]) {
            if let Some(cut) = self.thai_query(&run_of(unit)).filter(|c| !c.is_empty()) {
                return cut.iter().map(|w| self.df(w)).min().unwrap_or(0);
            }
        }
        unit.iter().map(|t| self.df(t)).min().unwrap_or(0)
    }

    /// BM25 over the units. Every unit first (AND); when that finds too few, any unit (OR), leaving out a unit
    /// in over 5% of the notes unless it is the only one. `every` keeps to AND (a phrase from the dictionary).
    pub fn lexical(&self, qunits: &[Vec<String>], at: &Where, limit: usize, every: bool) -> IndexMap<i64, f64> {
        let mut hits: IndexMap<i64, f64> = IndexMap::new();
        if qunits.is_empty() {
            return hits;
        }
        let thai = qunits.iter().any(|u| u.iter().any(|t| has_thai(t)));
        if qunits.iter().all(|u| self.unit_df(u) > 1000.max(self.df_total() / 5)) {
            // every word is in over a fifth of the library: names and tags first
            let expr = qunits.iter().map(|u| format!("({{names tags}} : {})", quoted(&u.join(" ")))).collect::<Vec<_>>().join(" AND ");
            hits = self.fts(&expr, at, limit).into_iter().collect();
            if !hits.is_empty() {
                return hits;
            }
            // nowhere in a name: the newest first, without scoring them all
            let expr = qunits.iter().map(|u| format!("({})", self.unit_expr(u, true))).collect::<Vec<_>>().join(" AND ");
            return self
                .newest(&expr, at, limit)
                .into_iter()
                .enumerate()
                .map(|(k, i)| (i, 1.0 - k as f64 / (2 * limit) as f64))
                .collect();
        }
        for fast in if thai { vec![true, false] } else { vec![true] } {
            let exprs: Vec<String> = qunits.iter().map(|u| format!("({})", self.unit_expr(u, fast))).collect();
            for (i, s) in self.fts(&exprs.join(" AND "), at, limit) {
                let e = hits.entry(i).or_insert(0.0);
                *e = e.max(s);
            }
            if hits.len() >= 20 {
                break;
            }
            if every || qunits.len() == 1 {
                continue;
            }
            let common = 1000.max(self.df_total() / 20);
            let rarity: Vec<i64> = qunits.iter().map(|u| u.iter().map(|t| self.df(t)).min().unwrap_or(0)).collect();
            let mut keep: Vec<&String> = exprs.iter().zip(&rarity).filter(|(_, r)| **r <= common).map(|(e, _)| e).collect();
            if keep.is_empty() {
                let least = rarity.iter().min().unwrap();
                keep = vec![&exprs[rarity.iter().position(|r| r == least).unwrap()]];
            }
            let any = keep.iter().map(|e| e.as_str()).collect::<Vec<_>>().join(" OR ");
            for (i, s) in self.fts(&any, at, limit) {
                let e = hits.entry(i).or_insert(0.0);
                *e = e.max(s);
            }
            if hits.len() >= 20 {
                break;
            }
        }
        hits
    }

    /// (id, names, tags) of candidate notes in the scope, one query per nine hundred.
    fn bonuses(&self, ids: &[i64], at: &Where) -> Vec<(i64, String, String)> {
        let (sql, args) = scope_sql(at, "");
        let mut out = Vec::new();
        for chunk in ids.chunks(900) {
            let marks = vec!["?"; chunk.len()].join(",");
            let mut a: Vec<Value> = chunk.iter().map(|i| Value::Integer(*i)).collect();
            if let Some((shelf, _)) = at {
                a.push(text(shelf));
            }
            a.extend(args.iter().cloned());
            out.extend(self.rows(
                &format!("select id, names, tags from note where id in ({marks}){}{sql}", if at.is_some() { " and shelf = ?" } else { "" }),
                &a,
                |r| Ok((r.get(0)?, r.get::<_, Option<String>>(1)?.unwrap_or_default(), r.get::<_, Option<String>>(2)?.unwrap_or_default())),
            ));
        }
        out
    }

    /// (score, note), best first: the words' search, joined with the meaning search when that is on for this
    /// command and has found notes (src/vectors.rs).
    pub fn search(&self, query: &str, at: &Where, lexicon: Option<&Lexicon>, limit: usize) -> Vec<(f64, Rc<Note>)> {
        self.meant.borrow_mut().clear();
        self.unjudged.borrow_mut().clear();
        match self.meaning(query, at).filter(|m| !m.is_empty()) {
            None => self.search_words(query, at, lexicon, limit),
            Some(meant) => {
                let words = self.search_words(query, at, lexicon, limit.max(50));
                self.joined(query, words, meant, limit)
            }
        }
    }

    /// (score, note), best first. A name or alias hit leads, then a tag hit, then BM25 over the terms; a word the
    /// dictionary says means the same counts by its tier. A note tagged glossary is not an answer.
    pub fn search_words(&self, query: &str, at: &Where, lexicon: Option<&Lexicon>, limit: usize) -> Vec<(f64, Rc<Note>)> {
        let q = py::squeeze(&query.to_lowercase());
        let split = match lexicon {
            Some(lx) => lx.split(&q),
            None => q.clone(),
        };
        let all = units(&split);
        let mut qunits: Vec<Vec<String>> = all.iter().filter(|u| !is_stop(u)).cloned().collect();
        if qunits.is_empty() {
            qunits = all;
        }
        let qset: BTreeSet<&String> = qunits.iter().flatten().collect();
        let qw = words(&q);
        if qset.is_empty() {
            return Vec::new();
        }
        let mut score: IndexMap<i64, f64> = self.lexical(&qunits, at, 500, false);
        // names: an exact name, a name inside the question, the question inside a name
        let names_expr = qunits.iter().map(|u| format!("(names : {})", quoted(&u.join(" ")))).collect::<Vec<_>>().join(" OR ");
        for (i, _) in self.fts(&names_expr, at, 2000) {
            score.entry(i).or_insert(0.0);
        }
        for i in self.ids("select id from name where name = ?", &[text(&q)]) {
            score.entry(i).or_insert(0.0);
        }
        if !qw.is_empty() {
            let tags_expr = qw.iter().map(|w| format!("(tags : {})", quoted(&stem(w)))).collect::<Vec<_>>().join(" OR ");
            for (i, _) in self.fts(&tags_expr, at, 2000) {
                score.entry(i).or_insert(0.0);
            }
        }
        let mut slots: Vec<IndexMap<i64, f64>> = Vec::new();
        if let Some(lx) = lexicon {
            for (_, others) in lx.expand(&q, &where_scope(at)).iter() {
                let mut alt: IndexMap<i64, f64> = IndexMap::new();
                for p in others {
                    // a word counts only for the notes where it holds: one project's BOM is not another's
                    let inside = if p.scope.is_empty() { at.clone() } else { scope_where(&p.scope) };
                    for (i, s) in self.lexical(&units(&p.word), &inside, 500, true) {
                        let e = alt.entry(i).or_insert(0.0);
                        *e = e.max(p.weight * s);
                    }
                    let (sql, args) = scope_sql(&inside, "note.");
                    let mut a = vec![text(&p.word)];
                    if let Some((shelf, _)) = &inside {
                        a.push(text(shelf));
                    }
                    a.extend(args);
                    for i in self.ids(
                        &format!("select name.id from name join note on note.id = name.id where name.name = ?{}{sql}",
                                 if inside.is_some() { " and note.shelf = ?" } else { "" }),
                        &a,
                    ) {
                        *alt.entry(i).or_insert(0.0) += 20.0 * p.weight;
                    }
                }
                for i in alt.keys() {
                    score.entry(*i).or_insert(0.0);
                }
                slots.push(alt);
            }
        }
        let ids: Vec<i64> = score.keys().copied().collect();
        let mut ranked: Vec<(f64, i64)> = Vec::new();
        for (i, names, tags) in self.bonuses(&ids, at) {
            let names: BTreeSet<String> = serde_json::from_str::<Vec<String>>(&names).unwrap_or_default().into_iter().collect();
            let tags: BTreeSet<String> = serde_json::from_str::<Vec<String>>(&tags).unwrap_or_default().into_iter().collect();
            if (tags.contains("glossary") || names.contains("glossary")) && !names.contains(&q) {
                continue;   // the dictionary, not an answer
            }
            let demote = if tags.contains("moc") && !names.contains(&q) { 0.3 } else { 1.0 };   // a map of links
            let mut s = score[&i] + if names.contains(&q) { 100.0 } else { 0.0 };
            for name in &names {
                if name.chars().count() <= 2 {
                    continue;
                }
                let found = terms(name);
                let nset: BTreeSet<&String> = found.iter().collect();
                if !nset.is_empty() && (nset.is_subset(&qset) || qset.is_subset(&nset)) {
                    s += 20.0;
                }
            }
            s += 10.0 * qw.iter().filter(|w| tags.contains(*w)).count() as f64;
            s += slots.iter().fold(0.0, |sum, slot| sum + slot.get(&i).copied().unwrap_or(0.0));
            if s > 0.0 {
                ranked.push((s * demote, i));
            }
        }
        ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
        let most = limit.max(50);
        let mut top: Vec<(f64, Rc<Note>)> =
            ranked.into_iter().take(most * 2).filter_map(|(s, i)| self.note(i).map(|n| (s, n))).collect();
        top.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.ref_.cmp(&b.1.ref_)));
        top.truncate(most.min(limit));
        top
    }
}

/// `query.lower()` then spaces squeezed: the question as the search and the dictionary read it.
pub fn question(query: &str) -> String {
    py::squeeze(&lower_str(query))
}
