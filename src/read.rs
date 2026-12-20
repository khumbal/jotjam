//! The reading commands. As `kb/read.py`.

use crate::base::{as_list, expand_user, has_thai, registry, Val};
use crate::common::{
    age_days, attr, bad_in, clean, date_days, described, emit_json, fail, flag, free_text, gaps_file, log_gap, neutral, note_json,
    option, round3, scoped, stale_days, today, Usage,
};
use crate::graph::{summary, Graph};
use crate::index::Library;
use crate::lexicon::Lexicon;
use crate::note::Note;
use crate::py;
use crate::search::{scope_holds, scope_meet, scope_name, scope_sql, where_scope};
use crate::text::{find_words, lower_str, norm, phrase, spells};
use indexmap::IndexMap;
use regex::Regex;
use rusqlite::types::Value as Sql;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;
use std::sync::LazyLock;

pub type Cmd = Result<i32, Usage>;

/// The index of this run, or why there is none (said, with the exit code to leave with).
pub fn library() -> Result<Library, i32> {
    Library::ready().map_err(|e| fail(&e, if e.contains("busy") { 75 } else { 1 }))
}

/// Tell what the dictionary added to a search, so a reader knows why a note without the word was found.
pub fn said_too(lexicon: &Lexicon, query: &str, scope: &str) {
    let found = lexicon.expand(query, scope);
    if !found.is_empty() {
        eprintln!("{}", clean(&format!("jotjam: also searched, from the library's dictionary: {}", described(&found))));
    }
}

/// No note, or several, by that name: say which notes were likely meant, so an agent can name one.
pub fn not_one(lib: &Library, name: &str, found: &[Rc<Note>]) -> i32 {
    if found.is_empty() {
        let near = lib.search(name, &None, Some(&Lexicon::new(lib)), 5);
        let meant = near.iter().take(5).map(|(_, n)| format!("{} ({})", n.ref_, n.title)).collect::<Vec<_>>().join(", ");
        eprintln!("jotjam: 0 notes are named {}{}", py::repr(name), if near.is_empty() { String::new() } else { format!(": did you mean {meant}") });
    } else {
        eprintln!("jotjam: {} notes are named {}: {}", found.len(), py::repr(name),
                  found.iter().take(8).map(|n| n.ref_.as_str()).collect::<Vec<_>>().join(", "));
    }
    2
}

/// Tell which notes the meaning search found, so a reader knows why a note without the question's words is here.
pub fn by_meaning(lib: &Library, hits: &[(f64, Rc<Note>)]) {
    let found: Vec<&str> = hits.iter().filter(|(_, n)| lib.meant(n.id).is_some()).map(|(_, n)| n.ref_.as_str()).collect();
    if !found.is_empty() {
        let more = if found.len() > 5 { format!(" and {} more", found.len() - 5) } else { String::new() };
        eprintln!("{}", clean(&format!("jotjam: found by meaning too: {}{more}", found[..found.len().min(5)].join(", "))));
    }
}

pub fn cmd_find(args: &[String]) -> Cmd {
    let (as_json, args) = flag(args, "--json");
    let (at, args) = scoped(&args);
    let Ok(at) = at else { return Ok(bad_in()) };
    let query = free_text(&args)?;
    if py::strip(&query).is_empty() {
        return Ok(fail("usage: jotjam find [--in SHELF[:PATH]] [--json] <text>", 64));
    }
    let lib = match library() {
        Ok(lib) => lib,
        Err(code) => return Ok(code),
    };
    let lexicon = Lexicon::new(&lib);
    said_too(&lexicon, &query, &where_scope(&at));
    lib.meaning.set(true);
    let hits = lib.search(&query, &at, Some(&lexicon), 20);
    by_meaning(&lib, &hits);
    log_gap(&query, hits.len());
    if as_json {
        emit_json(&Value::Array(hits.iter().map(|(score, n)| note_json(n, vec![("score", json!(round3(*score)))])).collect()));
    } else {
        for (_, n) in &hits {
            println!("{}\t{}\tas_of {}", n.ref_, n.title, n.as_of());
        }
    }
    Ok(if hits.is_empty() { 2 } else { 0 })
}

pub fn cmd_related(args: &[String]) -> Cmd {
    let (as_json, args) = flag(args, "--json");
    let name = free_text(&args)?;
    let lib = match library() {
        Ok(lib) => lib,
        Err(code) => return Ok(code),
    };
    let found = lib.matches(&name, None);
    if found.len() != 1 {
        return Ok(not_one(&lib, &name, &found));
    }
    let mut rows = Graph::new(&lib).related(&found[0], 5);
    rows.truncate(20);
    if as_json {
        emit_json(&Value::Array(
            rows.iter()
                .map(|(m, w, why)| {
                    let mut once: Vec<&String> = Vec::new();
                    for r in why {
                        if !once.contains(&r) {
                            once.push(r);
                        }
                    }
                    note_json(m, vec![("weight", json!(round3(*w))), ("why", json!(once))])
                })
                .collect(),
        ));
    } else {
        for (m, _, why) in &rows {
            println!("{}\t{}\tas_of {}\t{}", m.ref_, m.title, m.as_of(), summary(why));
        }
    }
    Ok(if rows.is_empty() { 2 } else { 0 })
}

// --- what Python reads where Rust would not: a path as pathlib writes it, a number in any script's digits

/// `str(Path(text))`: no doubled or trailing slash, no `.` part.
fn path_str(text: &str) -> String {
    let root = if text.starts_with("//") && !text.starts_with("///") {
        "//"
    } else if text.starts_with('/') {
        "/"
    } else {
        ""
    };
    let parts: Vec<&str> = text.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
    if root.is_empty() && parts.is_empty() { ".".into() } else { format!("{root}{}", parts.join("/")) }
}

static DECIMAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\p{Nd}$").unwrap());
static SECTIONS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d+(,\d+)*$").unwrap());

/// A decimal digit's value as `int()` reads it: any script's (๓ is 3).
fn digit(c: char) -> Option<u64> {
    if c.is_ascii() {
        return c.to_digit(10).map(u64::from);
    }
    let decimal = |c: char| DECIMAL.is_match(c.encode_utf8(&mut [0; 4]));
    if !decimal(c) {
        return None;
    }
    // a script's digits are ten in a row from its zero, and rows that touch are whole tens
    let mut zero = c as u32;
    while char::from_u32(zero - 1).is_some_and(decimal) {
        zero -= 1;
    }
    Some(u64::from((c as u32 - zero) % 10))
}

/// `int(text)` when `text.isdigit()`, None when it is not digits alone; a number past counting is the largest.
fn digits(text: &str) -> Option<u64> {
    if text.is_empty() {
        return None;
    }
    text.chars().try_fold(0u64, |n, c| Some(n.saturating_mul(10).saturating_add(digit(c)?)))
}

/// `int(text)` as a section's number: Err when it is no number to Python (`2a`, `1,`); None for a number below
/// zero, which no section has. Python takes spaces around it, a sign, and `_` between two digits.
fn section_number(text: &str) -> Result<Option<u64>, ()> {
    let t = py::strip(text);
    let (minus, t) = match t.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    let (mut n, mut after_digit) = (0u64, false);
    for c in t.chars() {
        if c == '_' && after_digit {
            after_digit = false;
            continue;
        }
        n = n.saturating_mul(10).saturating_add(digit(c).ok_or(())?);
        after_digit = true;
    }
    if !after_digit {
        return Err(());
    }
    Ok(if minus && n > 0 { None } else { Some(n) })
}

/// A day counted from 1970-01-01, as 2026-11-23.
fn civil(days: i64) -> String {
    let z = days + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    format!("{:04}-{m:02}-{d:02}", yoe + era * 400 + i64::from(m <= 2))
}

/// The day `days` before today (`(today - timedelta(days)).isoformat()`); no day is before 0001-01-01, where the
/// Python kb stops with an OverflowError.
fn days_ago(days: u64) -> String {
    let now = date_days(&today()).unwrap_or(0);
    let first = date_days("0001-01-01").unwrap_or(i64::MIN);
    civil(now.saturating_sub(i64::try_from(days).unwrap_or(i64::MAX)).max(first))
}

// --- shelves, show

pub fn cmd_shelves(_args: &[String]) -> Cmd {
    let lib = match library() {
        Ok(lib) => lib,
        Err(code) => return Ok(code),
    };
    for (name, root) in &lib.shelves {
        let remote = std::process::Command::new("git").arg("-C").arg(root).args(["remote", "get-url", "origin"]).output();
        let remote = remote.map(|o| py::strip(&String::from_utf8_lossy(&o.stdout)).to_string()).unwrap_or_default();
        println!("{name}\t{}\t{} notes\t{}", path_str(&root.to_string_lossy()), lib.count(name).unwrap_or(0),
                 if remote.is_empty() { "no remote" } else { &remote });
    }
    if lib.shelves.is_empty() {
        return Ok(fail(&format!("no shelf registered in {}", path_str(&registry().to_string_lossy())), 2));
    }
    Ok(0)
}

/// A note, or some of its sections, as `jotjam context` cites them: each section with its number and lines. An agent
/// reads with it what a context left out: `jotjam show <ref> --section 3` (several: 1,3).
pub fn cmd_show(args: &[String]) -> Cmd {
    let (as_json, args) = flag(args, "--json");
    let (wanted, args) = option(&args, "--section");
    let name = free_text(&args)?;
    let usage = "usage: jotjam show <note> [--section N[,N…]] [--json]";
    if py::strip(&name).is_empty() || wanted.as_ref().is_some_and(|w| !SECTIONS.is_match(w)) {
        return Ok(fail(usage, 64));
    }
    let (name, wanted) = match name.split_once('§') {
        Some((head, part)) => (head.to_string(), Some(wanted.filter(|w| !w.is_empty()).unwrap_or_else(|| part.to_string()))),
        None => (name, wanted),
    };
    let lib = match library() {
        Ok(lib) => lib,
        Err(code) => return Ok(code),
    };
    let found = lib.matches(&name, None);
    if found.len() != 1 {
        return Ok(not_one(&lib, &name, &found));
    }
    let n = &found[0];
    let picks: Option<Vec<Option<u64>>> = match wanted.filter(|w| !w.is_empty()) {
        // a number after § that is none (`§2a`): the Python kb stops with a ValueError here; this one says how to ask
        Some(w) => match w.split(',').map(section_number).collect() {
            Ok(picks) => Some(picks),
            Err(()) => return Ok(fail(usage, 64)),
        },
        None => None,
    };
    let secs: Vec<_> =
        n.sections().iter().filter(|sec| picks.as_ref().is_none_or(|p| p.contains(&Some(sec.n as u64)))).collect();
    let verdicts = crate::review::of(&lib, n);
    if picks.is_some() && secs.is_empty() {
        let has = n.sections().iter().map(|sec| sec.n.to_string()).collect::<Vec<_>>().join(", ");
        return Ok(fail(&format!("{} has sections {has}", n.ref_), 2));
    }
    let meta: Vec<(&str, &Val)> = ["aliases", "tags", "sources", "superseded_by"]
        .into_iter()
        .filter_map(|k| n.meta.get(k).filter(|v| v.truthy()).map(|v| (k, v)))
        .collect();
    if as_json {
        let meta: Map<String, Value> = meta
            .iter()
            .map(|(k, v)| {
                (k.to_string(), match v {
                    Val::S(s) => json!(s),
                    Val::L(l) => json!(l),
                })
            })
            .collect();
        let secs: Vec<Value> = secs
            .iter()
            .map(|sec| {
                let mut one = json!({"n": sec.n, "heading": sec.heading, "lines": [sec.lines.0, sec.lines.1], "text": sec.text});
                if let Some(v) = crate::review::status(&verdicts, sec) {
                    one["review"] = json!({"verdict": v.verdict, "by": v.source, "date": v.date, "evidence": v.evidence});
                }
                one
            })
            .collect();
        emit_json(&note_json(n, vec![("meta", Value::Object(meta)), ("sections", Value::Array(secs))]));
        return Ok(0);
    }
    let as_of = n.as_of();
    let days = age_days(&as_of);
    let mut out = vec![format!(
        "<note ref=\"{}\" title=\"{}\" as_of=\"{}\"{}{}>",
        attr(&n.ref_),
        attr(&n.title),
        attr(&as_of),
        days.map(|d| format!(" age_days=\"{d}\"")).unwrap_or_default(),
        if days.is_some_and(|d| d > stale_days()) { " stale=\"yes\"" } else { "" }
    )];
    if !meta.is_empty() {
        let said: Vec<String> = meta.iter().map(|(k, v)| format!("{k}: {}", as_list(v).join(", "))).collect();
        out.push(format!("<meta>{}</meta>", neutral(&clean(&said.join("; ")))));
    }
    for sec in secs {
        let heading = if sec.heading.is_empty() { String::new() } else { format!(" heading=\"{}\"", attr(&sec.heading)) };
        let v = crate::review::status(&verdicts, sec);
        let review = v.map(|v| format!(" review=\"{}\"", attr(&v.verdict))).unwrap_or_default();
        out.push(format!("<section n=\"{}\"{heading} lines=\"{}-{}\"{review}>\n{}\n</section>", sec.n, sec.lines.0, sec.lines.1,
                         neutral(&clean(&sec.text))));
        // the verdict itself, with what the reviewer found, once: under the entry's own heading
        if let Some(v) = v.filter(|_| sec.entry == Some(sec.n)) {
            out.push(format!("<review verdict=\"{}\" by=\"{}\" date=\"{}\">{}</review>", attr(&v.verdict), attr(&v.source),
                             attr(&v.date), neutral(&clean(&v.evidence))));
        }
    }
    out.push("</note>".into());
    println!("{}", out.join("\n"));
    Ok(0)
}

// --- the dictionary

/// Where the common lexicon is read from: the file JOTJAM_LEXICON names, else the one built into this program.
fn lexicon_path() -> String {
    let at = crate::base::env("JOTJAM_LEXICON").unwrap_or_default();
    if at == "off" {
        return "None".into();
    }
    if !at.is_empty() {
        return path_str(&expand_user(&at).to_string_lossy());
    }
    "(built into jotjam)".into()
}

/// What a group of the dictionary is said to mean, if a glossary line defines it.
fn meaning_of(lib: &Library, grp: i64) -> Option<String> {
    let found = lib.rows("select text from define where grp = ?", &[Sql::Integer(grp)], |r| r.get::<_, Option<String>>(0));
    found.into_iter().next().map(|text| text.unwrap_or_else(|| "None".into()))
}

/// Each group a word is on, as `  [where it holds] a = b : what it means (where it is said)`.
fn meanings_of(lib: &Library, word: &str) -> Vec<String> {
    let groups = lib.rows(
        "select distinct grp, scope, id from syn where word = ? order by scope, grp",
        &[Sql::Text(word.to_string())],
        |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<String>>(1)?.unwrap_or_default(), r.get::<_, Option<i64>>(2)?.unwrap_or(0))),
    );
    let mut out = Vec::new();
    for (g, at, i) in groups {
        let members = lib.strings("select word from syn where grp = ?", &[Sql::Integer(g)]);
        let n = if i != 0 { lib.note(i) } else { None };
        let source = n.map(|n| n.ref_.clone()).unwrap_or_else(|| format!("common lexicon {}", lexicon_path()));
        out.push(format!("  [{}] {}{}\t{source}", scope_name(&at), members.join(" = "),
                         meaning_of(lib, g).map(|m| format!(" : {m}")).unwrap_or_default()));
    }
    out
}

/// The library's dictionary. `jotjam dict <word>`: its confirmed group and where that is said, the pairs the notes
/// themselves make with it (and in which notes), what is blocked, near spellings, and the notes that define it.
/// `jotjam dict`: every confirmed group. `jotjam dict --gaps [--days N]`: searches that found little. `jotjam dict --eval`: how
/// the mined pairs agree with the confirmed ones, and how many past gaps are answered now.
pub fn cmd_dict(args: &[String]) -> Cmd {
    let lib = match library() {
        Ok(lib) => lib,
        Err(code) => return Ok(code),
    };
    let lexicon = Lexicon::new(&lib);
    if args.first().is_some_and(|a| a == "--gaps") {
        return Ok(dict_gaps(&lib, &lexicon, &args[1..]));
    }
    if args.len() == 1 && args[0] == "--eval" {
        return Ok(dict_eval(&lib, &lexicon));
    }
    let word = free_text(args)?;
    let word = py::strip(&word);
    if word.is_empty() {
        let groups = lexicon.groups(false);
        for g in &groups {
            println!("{}", clean(&g.join(" = ")));
        }
        let mined = lexicon.active_pairs();
        let common = lib.ids("select count(distinct grp) from syn where id = 0", &[]).first().copied().unwrap_or(0);
        eprintln!("jotjam: {} groups of the library's own; {} pairs mined from the notes; {common} lines of the common lexicon \
                   (`jotjam dict <word>` shows any word)", groups.len(), mined.len());
        return Ok(if groups.is_empty() && mined.is_empty() { 2 } else { 0 });
    }
    let w = lexicon.lookup(word);
    if w.is_empty() {
        let near = lexicon.near(&phrase(word));
        if near.is_empty() {
            eprintln!("jotjam: {} is not in the library's dictionary. Add a line `{} = …` to a shelf's glossary (jotjam add \
                       <shelf>:glossary), or an alias to the note that defines it.", py::repr(word), phrase(word));
            return Ok(2);
        }
        println!("{}", clean(&format!("{} — not in the dictionary; near spellings: {}", phrase(word), near.join(", "))));
        return Ok(0);
    }
    let group = lexicon.closure(std::slice::from_ref(&w), true);
    let blocked = lexicon.blocked(&w);
    let held: BTreeSet<String> =
        lib.strings("select distinct scope from syn where word = ?", &[Sql::Text(w.clone())]).into_iter().collect();
    let apart = held.iter().any(|a| held.iter().any(|b| scope_meet(a, b).is_none()));
    // one meaning: the words that mean the same; meanings in scopes apart (two projects): say so, never merge them
    println!("{}", clean(&if apart { format!("{w} — {} meanings, each where it holds", held.len()) } else { group.join(" = ") }));
    for line in meanings_of(&lib, &w) {
        println!("{}", clean(&line));
    }
    for (x, kind, n, _) in lexicon.mined(&w) {
        if group.contains(&x) {
            continue;
        }
        let refs = lexicon.evidence(&w, &x).iter().take(3).map(|m| m.ref_.as_str()).collect::<Vec<_>>().join(", ");
        let state = if blocked.contains(&x) {
            "blocked"
        } else if lexicon.common(&x) {
            "too common"
        } else {
            "used"
        };
        println!("{}", clean(&format!("  ≈ {x}\t{kind}, {n} note{}: {refs}\t{state}", if n != 1 { "s" } else { "" })));
    }
    for b in &blocked {
        println!("{}", clean(&format!("  != {b}")));
    }
    let defined = lib.notes(group.iter().flat_map(|x| lib.ids("select id from name where name = ?", &[Sql::Text(x.clone())])));
    for n in lib.ordered(defined) {
        if !n.tags.contains("glossary") {
            let first = py::splitlines(n.body()).into_iter().find(|l| !py::strip(l).is_empty() && !l.starts_with('#'));
            let first = py::strip(first.unwrap_or(""));
            println!("{}", clean(&format!("  {}\t{}\tas_of {}\t{}", n.ref_, n.title, n.as_of(), py::first_chars(first, 120))));
        }
    }
    Ok(0)
}

/// The vocabulary that holds in a scope: the glossaries of the folder named, of every folder above it, of its
/// shelf and of the general shelf, with what each word means and where it is said — a project's, a team's or an
/// organisation's own words. `--common` adds the common lexicon; without `--in`, every glossary of the library.
pub fn cmd_terms(args: &[String]) -> Cmd {
    let (common, args) = flag(args, "--common");
    let (as_json, args) = flag(&args, "--json");
    let (at, args) = scoped(&args);
    let Ok(at) = at else { return Ok(bad_in()) };
    if !args.is_empty() {
        return Ok(fail("usage: jotjam terms [--in SHELF[:PATH]] [--common]", 64));
    }
    let lib = match library() {
        Ok(lib) => lib,
        Err(code) => return Ok(code),
    };
    let scope = where_scope(&at);
    let kinds = if common { "('glossary', 'lexicon')" } else { "('glossary')" };
    let groups = lib.rows(&format!("select distinct grp, scope, id from syn where kind in {kinds}"), &[], |r| {
        Ok((r.get::<_, i64>(0)?, r.get::<_, Option<String>>(1)?.unwrap_or_default(), r.get::<_, Option<i64>>(2)?.unwrap_or(0)))
    });
    // (where it holds, its first word, the words, what they mean, where it is said)
    let mut rows: Vec<(String, String, String, String, String)> = Vec::new();
    for (g, held, i) in groups {
        if !scope.is_empty() && !scope_holds(&held, &scope) {
            continue;   // only what holds here: this folder's glossary and those above it
        }
        let members = lib.strings("select word from syn where grp = ?", &[Sql::Integer(g)]);
        let n = if i != 0 { lib.note(i) } else { None };
        rows.push((held, members.first().cloned().unwrap_or_default(), members.join(" = "), meaning_of(&lib, g).unwrap_or_default(),
                   n.map(|n| n.ref_.clone()).unwrap_or_else(|| "common lexicon".into())));
    }
    rows.sort();
    if as_json {
        emit_json(&Value::Array(
            rows.iter()
                .map(|(held, _, words, meaning, source)| {
                    json!({"holds_in": held, "words": words.split(" = ").collect::<Vec<_>>(), "definition": meaning, "source": source})
                })
                .collect(),
        ));
    } else {
        for (held, _, words, meaning, source) in &rows {
            let meaning = if meaning.is_empty() { String::new() } else { format!(" : {meaning}") };
            println!("{}", clean(&format!("{}\t{words}{meaning}\t{source}", scope_name(held))));
        }
    }
    Ok(if rows.is_empty() { 2 } else { 0 })
}

/// {a search that found little, as the dictionary reads it: (how often, when last)} over the last `days` days;
/// `weak`: instead, the contexts that found notes and said the library may not answer.
fn read_gaps(days: u64, weak: bool) -> IndexMap<String, (usize, String)> {
    let since = days_ago(days);
    let mut seen: IndexMap<String, (usize, String)> = IndexMap::new();
    // read as Python reads a text file: a lone \r ends a line too
    let text = gaps_file().and_then(|f| std::fs::read(f).ok()).map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
    for line in py::splitlines(&text.unwrap_or_default()) {
        let (date, rest) = line.split_once('\t').unwrap_or((line, ""));
        let (hits, query) = rest.split_once('\t').unwrap_or(("", ""));
        if date >= since.as_str() && !query.is_empty() && (hits == "weak") == weak {
            let (count, last) = seen.entry(phrase(query)).or_default();
            *count += 1;
            if date > last.as_str() {
                *last = date.to_string();
            }
        }
    }
    seen
}

/// The searches that found fewer than three notes, most asked first, with what they find now and near spellings
/// the library has: words worth a glossary line.
fn dict_gaps(lib: &Library, lexicon: &Lexicon, args: &[String]) -> i32 {
    let days = match args {
        [] => 30,
        [name, n] if name == "--days" && digits(n).is_some() => digits(n).unwrap_or(30),
        _ => return fail("usage: jotjam dict --gaps [--days N]", 64),
    };
    let seen = read_gaps(days, false);
    let mut rows: Vec<(&String, &(usize, String))> = seen.iter().collect();
    rows.sort_by(|a, b| b.1.0.cmp(&a.1.0).then_with(|| a.0.cmp(b.0)));
    rows.truncate(50);
    for (query, (count, last)) in &rows {
        let now = lib.search(query, &None, Some(lexicon), 20).len();
        let near: BTreeSet<String> = find_words(&lower_str(&norm(query))).iter().flat_map(|t| lexicon.near(t)).collect();
        let near = near.into_iter().collect::<Vec<_>>().join(", ");
        println!("{}", clean(&format!("{count}\t{last}\tfinds {now} now\t{query}{}",
                                      if near.is_empty() { String::new() } else { format!("\tnear: {near}") })));
    }
    // the contexts that found notes and said the library may not answer: questions worth a line under a note
    let weak = read_gaps(days, true);
    let mut unsure: Vec<(&String, &(usize, String))> = weak.iter().collect();
    unsure.sort_by(|a, b| b.1.0.cmp(&a.1.0).then_with(|| a.0.cmp(b.0)));
    for (query, (count, last)) in unsure.iter().take(50) {
        println!("{}", clean(&format!("{count}\t{last}\tmay not answer\t{query}")));
    }
    // what agents went on to read after a context: the questions a note turned out to answer, most often first
    let since = days_ago(days);
    let text = gaps_file().and_then(|f| std::fs::read(f.with_file_name("used.tsv")).ok());
    let mut used: IndexMap<(String, String), usize> = IndexMap::new();
    for line in py::splitlines(&String::from_utf8_lossy(&text.unwrap_or_default())) {
        let mut cells = line.splitn(3, '\t');
        if let (Some(date), Some(what), Some(query)) = (cells.next(), cells.next(), cells.next()) {
            if date >= since.as_str() {
                *used.entry((what.to_string(), query.to_string())).or_default() += 1;
            }
        }
    }
    let mut read: Vec<(&(String, String), &usize)> = used.iter().collect();
    read.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
    for ((what, query), count) in read.iter().take(50) {
        println!("{}", clean(&format!("{count}\tread after\t{query}\t{what}")));
    }
    if rows.is_empty() && weak.is_empty() && used.is_empty() { 2 } else { 0 }
}

/// How far to trust the mined pairs, measured on the library itself: the confirmed groups (aliases, glossary) are
/// the answer key.
fn dict_eval(lib: &Library, lexicon: &Lexicon) -> i32 {
    let groups = lexicon.groups(false);
    let group_of: HashMap<&str, usize> = groups.iter().enumerate().flat_map(|(k, g)| g.iter().map(move |w| (w.as_str(), k))).collect();
    // the Python kb keeps the pairs in a set, and so lists clashes in no order of its own: here, sorted
    let mined = lexicon.active_pairs();
    let mut by_kind: BTreeMap<&str, usize> = BTreeMap::new();
    for (_, _, kind) in &mined {
        *by_kind.entry(kind).or_default() += 1;
    }
    let judged: Vec<&(String, String, String)> =
        mined.iter().filter(|(a, b, _)| group_of.contains_key(a.as_str()) && group_of.contains_key(b.as_str())).collect();
    let (agree, clash): (Vec<_>, Vec<_>) = judged.iter().copied().partition(|(a, b, _)| group_of[a.as_str()] == group_of[b.as_str()]);
    let mut cross: BTreeSet<(&str, &str)> = BTreeSet::new();
    for g in &groups {
        for a in g {
            for b in g {
                if a < b
                    && (has_thai(a) != has_thai(b)
                        || (!a.contains(' ') && spells(&py::split_ws(b), &a.to_uppercase()))
                        || (!b.contains(' ') && spells(&py::split_ws(a), &b.to_uppercase())))
                {
                    cross.insert((a, b));
                }
            }
        }
    }
    let kinds: Vec<String> = by_kind.iter().map(|(k, n)| format!("{k} {n}")).collect();
    println!("mined pairs in use: {} ({})", mined.len(), if kinds.is_empty() { "none".into() } else { kinds.join(", ") });
    if judged.is_empty() {
        println!("  none of them can be checked yet: no confirmed group holds both words");
    } else {
        println!("  agree with the confirmed groups: {}/{} ({}%)", agree.len(), judged.len(), 100 * agree.len() / judged.len());
    }
    for (a, b, kind) in clash.iter().take(10) {
        println!("{}", clean(&format!("  clash: {a} ≈ {b} ({kind}) — the glossary keeps them apart; `{a} != {b}` stops it")));
    }
    if !cross.is_empty() {
        let stated: BTreeSet<(&str, &str)> =
            mined.iter().map(|(a, b, _)| (a.as_str(), b.as_str())).filter(|pair| cross.contains(pair)).collect();
        println!("confirmed cross-language or abbreviation pairs the notes also state: {}/{} ({}%)", stated.len(), cross.len(),
                 100 * stated.len() / cross.len());
    }
    let gaps = read_gaps(90, false);
    if !gaps.is_empty() {
        let answered = gaps.keys().filter(|q| !lib.search(q, &None, Some(lexicon), 3).is_empty()).count();
        println!("searches that found little in the last 90 days: {}; finding something now: {answered}", gaps.len());
    }
    0
}

// --- recent, links

/// What the library learned lately: each dated section newer than --days (7), newest first.
pub fn cmd_recent(args: &[String]) -> Cmd {
    let (as_json, args) = flag(args, "--json");
    let (at, args) = scoped(&args);
    let Ok(at) = at else { return Ok(bad_in()) };
    let days = match args.as_slice() {
        [] => 7,
        [name, n] if name == "--days" && digits(n).is_some() => digits(n).unwrap_or(7),
        _ => return Ok(fail("usage: jotjam recent [--in SHELF[:PATH]] [--days N]", 64)),
    };
    let lib = match library() {
        Ok(lib) => lib,
        Err(code) => return Ok(code),
    };
    let (sql, extra) = scope_sql(&at, "note.");
    let mut sql_args = vec![Sql::Text(days_ago(days)), Sql::Text(today())];
    sql_args.extend(at.as_ref().map(|(shelf, _)| Sql::Text(shelf.clone())));
    sql_args.extend(extra);
    let text = |r: &rusqlite::Row, k: usize| -> rusqlite::Result<String> { Ok(r.get::<_, Option<String>>(k)?.unwrap_or_default()) };
    // (date, ref, source, first line)
    let rows: Vec<(String, String, String, String)> = lib.rows(
        &format!("select section.date, note.shelf, note.rel, section.source, section.first from section join note \
                  on note.id = section.id where section.date between ? and ?{}{sql} \
                  order by section.date desc, note.shelf desc, note.rel desc limit 1000",
                 if at.is_some() { " and note.shelf = ?" } else { "" }),
        &sql_args,
        |r| Ok((text(r, 0)?, format!("{}:{}", text(r, 1)?, text(r, 2)?), text(r, 3)?, text(r, 4)?)),
    );
    if as_json {
        emit_json(&Value::Array(
            rows.iter().map(|(date, ref_, source, first)| json!({"date": date, "ref": ref_, "source": source, "first_line": first})).collect(),
        ));
    } else {
        for (date, ref_, source, first) in &rows {
            println!("{}", clean(&format!("{date}\t{ref_}\tfrom {source}\t{}", py::first_chars(first, 100))));
        }
    }
    Ok(if rows.is_empty() { 2 } else { 0 })
}

pub fn cmd_links(args: &[String]) -> Cmd {
    let (as_json, args) = flag(args, "--json");
    let name = free_text(&args)?;
    let lib = match library() {
        Ok(lib) => lib,
        Err(code) => return Ok(code),
    };
    let found = lib.matches(&name, None);
    if found.len() != 1 {
        return Ok(not_one(&lib, &name, &found));
    }
    let note = &found[0];
    let targets: Vec<(&String, Option<Rc<Note>>)> = note.links.iter().map(|link| (link, lib.resolve(link, Some(&note.shelf)))).collect();
    let back = Graph::new(&lib).back(note, 100_000).unwrap_or_default();
    if as_json {
        let out: Vec<Value> = targets.iter().map(|(link, t)| json!({"link": link, "ref": t.as_ref().map(|t| &t.ref_)})).collect();
        emit_json(&json!({"ref": note.ref_, "out": out, "back": back.iter().map(|n| &n.ref_).collect::<Vec<_>>()}));
        return Ok(0);
    }
    for (link, t) in &targets {
        println!("-> {}", t.as_ref().map(|t| t.ref_.clone()).unwrap_or_else(|| format!("{link} (not written yet)")));
    }
    for n in &back {
        println!("<- {}", n.ref_);
    }
    Ok(0)
}
