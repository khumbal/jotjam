//! The dictionary: words that mean the same, where each holds, and how a question is widened by them.
//!
//! same: a note's title with its aliases, and each line `ราคา = price = pricing` of a glossary. mined: what the
//! notes themselves say (`ตัดรอบ (cutoff)`, `SLA (service level agreement)`, `X aka Y`), at a lower weight and one
//! step only. spelling: a word the library hardly has is matched to one within an edit or two. A glossary line
//! `a != b` stops a pair. As `kb/lexicon.py`.

use crate::base::has_thai;
use crate::index::Library;
use crate::note::Note;
use crate::py;
use crate::search::{scope_holds, scope_meet};
use crate::text::{find_words, latin_parts, lower_str, norm, phrase, stem, terms, units};
use indexmap::IndexMap;
use rusqlite::types::Value;
use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;
use std::sync::LazyLock;

/// The everyday Thai cutter (PyThaiNLP's word list alone), made once a process.
static EVERYDAY: LazyLock<crate::thai::ThaiWords> = LazyLock::new(|| crate::thai::ThaiWords::new(&[]));

/// A Thai run the dictionary does not know, in everyday Thai words; the run whole when they do not cover it.
fn everyday_thai(run: &str) -> Vec<String> {
    let cut = EVERYDAY.cut_run(run);
    if cut.len() > 1 && cut.concat() == norm(run) { cut } else { vec![run.to_string()] }
}

pub fn tier(kind: &str) -> f64 {
    match kind {
        "same" => 0.6,
        "common" | "spelling" => 0.5,
        "abbr" | "stands" => 0.4,
        _ => 0.3,   // paren, aka, translit
    }
}

/// One note (or a table) says it plainly enough.
pub fn strong(kind: &str) -> bool {
    matches!(kind, "abbr" | "stands" | "aka" | "translit")
}

/// A word that means the same as one asked about: how much it counts, how it is known, where it holds.
#[derive(Clone, Debug)]
pub struct Partner {
    pub word: String,
    pub weight: f64,
    pub kind: String,
    pub scope: String,
}

pub type Expansion = Vec<(String, Vec<Partner>)>;

fn text(s: &str) -> Value {
    Value::Text(s.to_string())
}

/// Edit distance, given up past `most`.
fn distance(a: &[char], b: &[char], most: usize) -> usize {
    if a.len().abs_diff(b.len()) > most {
        return most + 1;
    }
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cur = row[j + 1];
            row[j + 1] = (cur + 1).min(row[j] + 1).min(prev + usize::from(ca != cb));
            prev = cur;
        }
        if *row.iter().min().unwrap() > most {
            return most + 1;
        }
    }
    row[b.len()]
}

pub struct Lexicon<'a> {
    pub lib: &'a Library,
    memo: RefCell<HashMap<(String, String), Rc<Expansion>>>,
    thai: OnceCell<(HashSet<String>, usize)>,
}

impl<'a> Lexicon<'a> {
    pub fn new(lib: &'a Library) -> Lexicon<'a> {
        Lexicon { lib, memo: Default::default(), thai: OnceCell::new() }
    }

    /// {word: where it holds} joined to these through confirmed groups (and the common lexicon's, unless `common`
    /// is off), never through a group that holds a word in `avoid`. A word reached through two scopes holds where
    /// both do; a path through scopes apart leads nowhere.
    pub fn reach(&self, start: &[String], common: bool, avoid: &BTreeSet<String>, scope: &str) -> IndexMap<String, String> {
        let mut best: IndexMap<String, String> = start.iter().map(|w| (w.clone(), scope.to_string())).collect();
        let mut todo: Vec<String> = start.to_vec();
        let only = if common { "" } else { " and id != 0" };
        while best.len() < 200 {
            let Some(w) = todo.pop() else { break };
            let groups = self.lib.rows(&format!("select distinct grp, scope from syn where word = ?{only}"), &[text(&w)], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, Option<String>>(1)?.unwrap_or_default()))
            });
            for (g, at) in groups {
                let members = self.lib.strings("select word from syn where grp = ?", &[Value::Integer(g)]);
                if !avoid.is_empty() && members.iter().any(|x| avoid.contains(x)) {
                    continue;
                }
                let Some(held) = scope_meet(&best[&w], &at) else { continue };
                for x in members {
                    let take = match best.get(&x) {
                        None => true,
                        Some(has) => *has != held && scope_holds(&held, has),
                    };
                    if take {
                        best.insert(x.clone(), held.clone());
                        todo.push(x);
                    }
                }
            }
        }
        best
    }

    pub fn closure(&self, start: &[String], common: bool) -> Vec<String> {
        let mut out: Vec<String> = self.reach(start, common, &BTreeSet::new(), "").into_keys().collect();
        out.sort();
        out
    }

    pub fn blocked(&self, w: &str) -> BTreeSet<String> {
        self.lib.strings("select b from block where a = ?", &[text(w)]).into_iter().collect()
    }

    /// [(word, kind, notes, scope)] the notes pair with w and that count: said by two notes, or once in a strong
    /// form. A pair said on one shelf holds on that shelf; said on several, everywhere.
    pub fn mined(&self, w: &str) -> Vec<(String, String, i64, String)> {
        let mut best: BTreeMap<String, (String, i64, String)> = BTreeMap::new();
        let rows = self.lib.rows(
            "select b, kind, count(distinct id), group_concat(distinct scope) from pair where a = ? group by b, kind",
            &[text(w)],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?, r.get::<_, Option<String>>(3)?.unwrap_or_default())),
        );
        for (b, kind, n, at) in rows {
            let at = if !at.is_empty() && !at.contains(',') { at } else { String::new() };
            if (n >= 2 || strong(&kind)) && best.get(&b).is_none_or(|had| tier(&kind) > tier(&had.0)) {
                best.insert(b, (kind, n, at));
            }
        }
        best.into_iter().map(|(b, (k, n, sc))| (b, k, n, sc)).collect()
    }

    /// A word in over 5% of the notes says little: it is never added to a search as meaning the same.
    pub fn common(&self, word: &str) -> bool {
        let us = units(word);
        !us.is_empty() && us.iter().all(|u| self.lib.unit_df(u) > 50.max(self.lib.df_total() / 20))
    }

    pub fn known(&self, w: &str) -> bool {
        self.lib.has("select 1 from syn where word = ? limit 1", &[text(w)])
            || self.lib.has("select 1 from pair where a = ? limit 1", &[text(w)])
    }

    /// The word as the dictionary knows it (by spelling, or by its terms: retries finds retry), else "".
    pub fn lookup(&self, word: &str) -> String {
        let w = phrase(word);
        if self.known(&w) {
            return w;
        }
        let seq = terms(&w);
        let first = seq.first().cloned().unwrap_or_default();
        for sql in ["select distinct word from syn where first = ?", "select distinct a from pair where first = ?"] {
            for x in self.lib.strings(sql, &[text(&first)]) {
                if terms(&x) == seq {
                    return x;
                }
            }
        }
        String::new()
    }

    fn thai_known(&self) -> &(HashSet<String>, usize) {
        self.thai.get_or_init(|| {
            let range = [text("\u{0e00}"), text("\u{0e80}")];
            let mut found: HashSet<String> = HashSet::new();
            for sql in ["select distinct word from syn where word >= ? and word < ?", "select distinct a from pair where a >= ? and a < ?"] {
                found.extend(self.lib.strings(sql, &range).into_iter().filter(|w| !w.contains(' ')));
            }
            let longest = found.iter().map(|w| w.chars().count()).max().unwrap_or(0);
            (found, longest)
        })
    }

    /// Whether the dictionary has a Thai run as one word of its own.
    pub fn is_thai_word(&self, w: &str) -> bool {
        self.thai_known().0.contains(w)
    }

    /// A Thai run cut by the dictionary's own Thai words, longest first, three letters at least; what is left
    /// between them stays whole.
    pub fn cut(&self, run: &str) -> Vec<String> {
        let (known, longest) = self.thai_known();
        let chars: Vec<char> = run.chars().collect();
        let (mut out, mut rest, mut i) = (Vec::new(), String::new(), 0);
        while i < chars.len() {
            let mut found = None;
            let top = chars.len().min(i + longest);
            let mut j = top;
            while j > i + 2 {
                let piece: String = chars[i..j].iter().collect();
                if known.contains(&piece) {
                    found = Some((piece, j));
                    break;
                }
                j -= 1;
            }
            match found {
                Some((piece, j)) => {
                    if !rest.is_empty() {
                        out.push(std::mem::take(&mut rest));
                    }
                    out.push(piece);
                    i = j;
                }
                None => {
                    rest.push(chars[i]);
                    i += 1;
                }
            }
        }
        if !rest.is_empty() {
            out.push(rest);
        }
        // what is left between the dictionary's words, cut by everyday Thai (ดูดีอะ → ดู ดี อะ), so a word the
        // library has never seen does not glue its neighbours into one word that no note holds
        out.into_iter().flat_map(|w| if known.contains(&w) { vec![w] } else { everyday_thai(&w) }).collect()
    }

    fn thai_pieces(&self, run: &str) -> Vec<String> {
        match self.lib.thai_query(run) {
            Some(cut) if !cut.is_empty() => cut,
            _ => self.cut(run),
        }
    }

    /// The words of a text as the dictionary compares them: English stemmed, Thai cut by the index's own
    /// vocabulary (else each run whole), so a word matches only a whole word.
    pub fn tokens(&self, text_: &str) -> Vec<String> {
        let mut out = Vec::new();
        for t in find_words(&lower_str(&norm(text_))) {
            // the word in runs of Thai and of anything else, in order
            let chars: Vec<char> = t.chars().collect();
            let mut i = 0;
            while i < chars.len() {
                let thai = crate::base::is_thai(chars[i]);
                let a = i;
                while i < chars.len() && crate::base::is_thai(chars[i]) == thai {
                    i += 1;
                }
                let part: String = chars[a..i].iter().collect();
                if thai {
                    out.extend(self.thai_pieces(&part));
                } else if !part.trim_matches(|c| c == '.' || c == '-').is_empty() {
                    out.extend(latin_parts(&part).iter().map(|x| stem(x)));
                }
            }
        }
        out
    }

    /// The question with each Thai run spaced into the dictionary's words (เว็บค้าง → เว็บ ค้าง); a run it cannot
    /// cut stays whole.
    pub fn split(&self, query: &str) -> String {
        let normed = norm(query);
        let mut out = Vec::new();
        for w in py::split_ws(&normed) {
            let chars: Vec<char> = w.chars().collect();
            let (mut made, mut i) = (String::new(), 0);
            while i < chars.len() {
                if crate::base::is_thai(chars[i]) {
                    let a = i;
                    while i < chars.len() && crate::base::is_thai(chars[i]) {
                        i += 1;
                    }
                    made.push_str(&self.thai_pieces(&chars[a..i].iter().collect::<String>()).join(" "));
                } else {
                    made.push(chars[i]);
                    i += 1;
                }
            }
            out.push(made);
        }
        out.join(" ")
    }

    /// [(word, weight, kind, scope)] that mean the same as w, each with where it holds: its confirmed groups, the
    /// common lexicon's, then its mined pairs, less what is blocked — within `scope`.
    pub fn partners(&self, w: &str, qt: &[String], scope: &str) -> Vec<Partner> {
        let blocked = self.blocked(w);
        let mut stop = blocked.clone();
        stop.insert(w.to_string());
        let qset: BTreeSet<&String> = qt.iter().collect();
        let inside = |x: &str| !qt.is_empty() && terms(x).iter().all(|t| qset.contains(t));
        let start = [w.to_string()];
        let mine = self.reach(&start, false, &blocked, scope);
        let sorted = |m: &IndexMap<String, String>| {
            let mut v: Vec<(String, String)> = m.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
            v.sort();
            v
        };
        let mut out: Vec<Partner> = sorted(&mine)
            .into_iter()
            .filter(|(x, _)| !stop.contains(x) && !inside(x))
            .map(|(x, sc)| Partner { word: x, weight: tier("same"), kind: "same".into(), scope: sc })
            .collect();
        for (x, sc) in sorted(&self.reach(&start, true, &blocked, scope)) {
            if !mine.contains_key(&x) && !stop.contains(&x) && !inside(&x) && !self.common(&x) {
                out.push(Partner { word: x, weight: tier("common"), kind: "common".into(), scope: sc });
            }
        }
        let mut have: BTreeSet<String> = out.iter().map(|p| p.word.clone()).chain(stop.iter().cloned()).collect();
        for (x, kind, _, at) in self.mined(w) {
            if let Some(held) = scope_meet(scope, &at) {
                if !have.contains(&x) && !inside(&x) && !self.common(&x) {
                    have.insert(x.clone());
                    out.push(Partner { word: x, weight: tier(&kind), kind, scope: held });
                }
            }
        }
        out
    }

    /// Words of the library within an edit (two for a longer word) of one it hardly has: อีเมล์ → อีเมล.
    pub fn near(&self, word: &str) -> Vec<String> {
        let chars: Vec<char> = word.chars().collect();
        if chars.len() < 4 || chars.iter().any(|c| c.is_numeric()) {
            return Vec::new();   // an id (BUG-12, n12345) has no spelling to be near
        }
        let most = if chars.len() <= 6 { 1 } else { 2 };
        let (lo, hi) = ((chars.len() - most) as i64, (chars.len() + most) as i64);
        let start: String = chars[..2].iter().collect();
        let Some(next) = char::from_u32(chars[1] as u32 + 1) else { return Vec::new() };
        let end: String = [chars[0], next].iter().collect();
        let mut found: BTreeSet<String> = BTreeSet::new();
        for (table, col) in [("syn", "word"), ("pair", "a"), ("name", "name"), ("thai", "word")] {
            found.extend(self.lib.strings(
                &format!("select distinct {col} from {table} where {col} >= ? and {col} < ? and length({col}) between ? and ? limit 3000"),
                &[text(&start), text(&end), Value::Integer(lo), Value::Integer(hi)],
            ));
        }
        let mut scored: Vec<(usize, String)> = found
            .into_iter()
            .filter(|w| w != word)
            .map(|w| (distance(&chars, &w.chars().collect::<Vec<_>>(), most), w))
            .collect();
        scored.sort();
        scored.into_iter().filter(|(d, _)| *d <= most).map(|(_, w)| w).take(3).collect()
    }

    /// The dictionary's words that are whole words of the question (รอบ never inside ตัดรอบ).
    pub fn matched(&self, query: &str) -> Vec<String> {
        let firsts: BTreeSet<String> = terms(query).into_iter().collect();
        let mut rows: BTreeSet<String> = BTreeSet::new();
        if !firsts.is_empty() {
            let marks = vec!["?"; firsts.len()].join(",");
            let args: Vec<Value> = firsts.iter().map(|t| text(t)).collect();
            for sql in ["select distinct word, first from syn where first in", "select distinct a, first from pair where first in"] {
                rows.extend(self.lib.strings(&format!("{sql} ({marks})"), &args));
            }
        }
        let qw = self.tokens(query);
        let mut out: Vec<String> = Vec::new();
        for w in rows {
            let seq = self.tokens(&w);
            if !seq.is_empty() && seq.len() <= qw.len() && qw.windows(seq.len()).any(|win| win == seq.as_slice()) {
                out.push(w);
            }
        }
        out
    }

    /// [(word, definition, scope, note or None)] of the question's words, by the glossaries that hold in `scope`.
    pub fn definitions(&self, query: &str, scope: &str) -> Vec<(String, String, String, Option<Rc<Note>>)> {
        let mut out: Vec<(String, String, String, Option<Rc<Note>>)> = Vec::new();
        for w in self.matched(query) {
            let rows = self.lib.rows(
                "select distinct define.word, define.text, define.scope, define.id from define join syn on \
                 syn.grp = define.grp where syn.word = ? order by define.scope",
                &[text(&w)],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<String>>(2)?.unwrap_or_default(), r.get::<_, i64>(3)?)),
            );
            for (head, def, at, i) in rows {
                if scope_meet(scope, &at).is_some() {
                    let note = if i != 0 { self.lib.note(i) } else { None };
                    let id = note.as_ref().map(|n| n.id);
                    if !out.iter().any(|o| o.0 == head && o.1 == def && o.2 == at && o.3.as_ref().map(|n| n.id) == id) {
                        out.push((head, def, at, note));
                    }
                }
            }
        }
        out
    }

    /// [(a word of the query, its partners)]: what else a search for it looks for, and where each holds, each
    /// word once.
    pub fn expand(&self, query: &str, scope: &str) -> Rc<Expansion> {
        let key = (query.to_string(), scope.to_string());
        if let Some(done) = self.memo.borrow().get(&key) {
            return done.clone();
        }
        let qt = terms(query);
        let mut out: Expansion = Vec::new();
        let mut seen: BTreeSet<String> = BTreeSet::new();
        for w in self.matched(query) {
            let others: Vec<Partner> = self.partners(&w, &qt, scope).into_iter().filter(|p| !seen.contains(&p.word)).collect();
            seen.extend(others.iter().map(|p| p.word.clone()));
            if !others.is_empty() {
                out.push((w, others));
            }
        }
        // the nearest spellings the library does have, of the words as typed (not their stems)
        let mut typed: Vec<String> = Vec::new();
        for w in find_words(&lower_str(&norm(query))) {
            for t in if has_thai(&w) { self.cut(&w) } else { vec![w] } {
                if !typed.contains(&t) {
                    typed.push(t);
                }
            }
        }
        for token in typed {
            // a word the library hardly has (fewer than three notes), known to the dictionary or not
            if token.chars().count() < 4 || self.lib.lexical(&units(&token), &None, 3, false).len() >= 3 {
                continue;
            }
            let mut others: Vec<Partner> = Vec::new();
            for v in self.near(&token) {
                if !seen.contains(&v) {
                    others.push(Partner { word: v.clone(), weight: tier("spelling"), kind: "spelling".into(), scope: scope.to_string() });
                    for p in self.partners(&v, &[], scope) {
                        if !seen.contains(&p.word) && p.word != token {
                            others.push(Partner { weight: p.weight.min(0.3), ..p });
                        }
                    }
                }
            }
            seen.extend(others.iter().map(|p| p.word.clone()));
            if !others.is_empty() {
                out.push((token, others));
            }
        }
        // one entry a word, whichever way its partners were found
        let mut merged: IndexMap<String, Vec<Partner>> = IndexMap::new();
        for (w, others) in out {
            merged.entry(w).or_default().extend(others);
        }
        let done = Rc::new(merged.into_iter().collect::<Expansion>());
        self.memo.borrow_mut().insert(key, done.clone());
        done
    }

    /// The notes that say these words mean the same (their aliases, their glossary lines).
    pub fn said(&self, words: &[String]) -> Vec<Rc<Note>> {
        let ids: Vec<i64> = words.iter().flat_map(|w| self.lib.ids("select id from syn where word = ?", &[text(w)])).collect();
        self.lib.ordered(self.lib.notes(ids))
    }

    /// The notes that say a pair.
    pub fn evidence(&self, a: &str, b: &str) -> Vec<Rc<Note>> {
        self.lib.ordered(self.lib.notes(self.lib.ids("select distinct id from pair where a = ? and b = ?", &[text(a), text(b)])))
    }

    /// Every group of the library's own (aliases, glossaries); with `common`, the lexicon's too.
    pub fn groups(&self, common: bool) -> Vec<Vec<String>> {
        let mut parent: IndexMap<String, String> = IndexMap::new();
        fn find(parent: &mut IndexMap<String, String>, x: &str) -> String {
            parent.entry(x.to_string()).or_insert_with(|| x.to_string());
            let mut x = x.to_string();
            while parent[&x] != x {
                let up = parent[&parent[&x]].clone();
                parent.insert(x.clone(), up.clone());
                x = up;
            }
            x
        }
        let mut last: HashMap<i64, String> = HashMap::new();
        let rows = self.lib.rows(
            &format!("select grp, word from syn{} order by grp", if common { "" } else { " where id != 0" }),
            &[],
            |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)),
        );
        for (g, w) in rows {
            find(&mut parent, &w);
            if let Some(prev) = last.get(&g) {
                let (a, b) = (find(&mut parent, &w), find(&mut parent, prev));
                parent.insert(a, b);
            }
            last.insert(g, w);
        }
        let words: Vec<String> = parent.keys().cloned().collect();
        let mut out: IndexMap<String, Vec<String>> = IndexMap::new();
        for w in words {
            let root = find(&mut parent, &w);
            out.entry(root).or_default().push(w);
        }
        let mut groups: Vec<Vec<String>> = out
            .into_values()
            .filter(|g| g.len() > 1)
            .map(|mut g| {
                g.sort();
                g
            })
            .collect();
        groups.sort();
        groups
    }

    /// {(a, b, kind)} of every mined pair that counts, a < b, less the blocked ones; sorted.
    pub fn active_pairs(&self) -> Vec<(String, String, String)> {
        let rows = self.lib.rows(
            "select a, b, kind, count(distinct id) from pair where a < b group by a, b, kind",
            &[],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, i64>(3)?)),
        );
        let mut out: BTreeSet<(String, String, String)> = BTreeSet::new();
        for (a, b, kind, n) in rows {
            if (n >= 2 || strong(&kind)) && !self.lib.has("select 1 from block where a = ? and b = ?", &[text(&a), text(&b)]) {
                out.insert((a, b, kind));
            }
        }
        out.into_iter().collect()
    }
}
