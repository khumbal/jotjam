//! Maps of the library: one note's ties, the health of each folder, the tree of a scope; text and HTML.
//! As `kb/pages.py`.
//!
//! The pages' CSS and scripts are the Python kb's own texts (`HTML_CSS`, `MAP_JS`, `ATLAS_JS` of `kb/pages.py`),
//! each in a file of `src/pages/`, byte for byte, so a page of this jotjam is the page of that one. Written by, and
//! after a change there written again by:
//!
//! ```text
//! python3 -c "import jotjam.pages as p, pathlib; [pathlib.Path('src/pages', f).write_bytes(t.encode()) for f, t in
//!     (('html.css', p.HTML_CSS), ('map.js', p.MAP_JS), ('atlas.js', p.ATLAS_JS))]"
//! ```
//!
//! (`tests/parity_cmd.py map atlas tree` compares whole pages, so it says when they drift.)

use crate::common::{
    age_days, attr, bad_in, clean, emit_json, fail, flag, free_text, is_reference, note_json, option, round3, scoped,
    stale_days,
};
use crate::context::{route_line, route_of, ROUTE_MOST};
use crate::graph::{summary, Graph};
use crate::index::{index_path, Library};
use crate::lint::problems;
use crate::mcp::dumps;
use crate::note::Note;
use crate::py;
use crate::read::{library, not_one, Cmd};
use crate::search::{where_scope, Where};
use indexmap::IndexMap;
use regex::Regex;
use serde_json::{json, Map as JsonMap, Value};
use sha1::{Digest, Sha1};
use std::collections::{HashMap, HashSet};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::rc::Rc;
use std::sync::LazyLock;

// maps: one note and the notes tied to it, a branch for each kind of tie; the library's health, folder by folder

/// `Graph::related`'s reasons in a finer order: out before in, a source before a ticket. A reason added there
/// needs its branch here.
pub const MAP_BRANCHES: [(&str, &str); 7] = [
    ("replace", "replaces / replaced by"),
    ("linked from", "links out"),
    ("links to", "links in"),
    ("also cites", "cites the same source"),
    ("also mentions", "mentions the same ticket or MR"),
    ("via ", "through a shared neighbour"),
    ("similar", "similar text"),
];
/// The neighbours a map shows, as many as `related` lists.
pub const MAP_SIZE: usize = 20;

/// A neighbour on a map: how strongly it is tied, and each reason once.
struct Tied {
    note: Rc<Note>,
    weight: f64,
    why: Vec<String>,
}

/// The neighbours whose strongest kind of tie is `MAP_BRANCHES[kind]`.
struct Branch {
    kind: usize,
    notes: Vec<Tied>,
}

/// One note at the centre and the notes tied to it.
pub struct Map {
    center: Rc<Note>,
    route: String,
    branches: Vec<Branch>,
}

impl Map {
    /// {center, branches}: a branch's `kind` is the reason prefix its notes share.
    pub fn json(&self) -> Value {
        let c = &self.center;
        let branches: Vec<Value> = self
            .branches
            .iter()
            .map(|b| {
                let notes: Vec<Value> = b
                    .notes
                    .iter()
                    .map(|x| note_json(&x.note, vec![("weight", json!(round3(x.weight))), ("why", json!(x.why))]))
                    .collect();
                json!({"label": MAP_BRANCHES[b.kind].1, "kind": py::strip(MAP_BRANCHES[b.kind].0), "notes": notes})
            })
            .collect();
        json!({"center": note_json(c, vec![("tags", json!(c.tags)), ("route", json!(self.route))]), "branches": branches})
    }
}

/// (the map, the neighbour notes): each neighbour on the branch of its strongest kind of tie, the others said
/// beside it.
pub fn map_of(lib: &Library, g: &Graph, n: &Rc<Note>) -> (Map, Vec<Rc<Note>>) {
    let (mut branches, mut near): (Vec<Branch>, Vec<Rc<Note>>) = (Vec::new(), Vec::new());
    for (m, w, why) in g.related(n, 5).into_iter().take(MAP_SIZE) {
        let mut reasons: Vec<String> = Vec::new();
        for r in why {
            if !reasons.contains(&r) {
                reasons.push(r);
            }
        }
        let kind = (0..MAP_BRANCHES.len())
            .find(|k| reasons.iter().any(|r| r.starts_with(MAP_BRANCHES[*k].0)))
            .unwrap_or(MAP_BRANCHES.len() - 1);
        near.push(m.clone());
        let tied = Tied { note: m, weight: w, why: reasons };
        match branches.iter_mut().find(|b| b.kind == kind) {
            Some(b) => b.notes.push(tied),
            None => branches.push(Branch { kind, notes: vec![tied] }),
        }
    }
    branches.sort_by_key(|b| b.kind);
    (Map { center: n.clone(), route: route_line(&route_of(lib, g, n, ROUTE_MOST)), branches }, near)
}

static MERMAID_UNSAFE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r##"[\[\](){}"`<>#;:]+"##).unwrap());

pub fn mermaid_say(text: &str) -> String {
    let said = py::squeeze(&MERMAID_UNSAFE.replace_all(&clean(text), " "));
    let said = py::first_chars(&said, 80);
    if said.is_empty() { "-".into() } else { said.to_string() }
}

/// A map as a Mermaid mind map, fenced, for a markdown note (Obsidian draws it).
pub fn map_mermaid(m: &Map) -> String {
    let mut lines = vec!["```mermaid".to_string(), "mindmap".to_string(), format!("  root(({}))", mermaid_say(&m.center.title))];
    let mut k = 0;
    for b in &m.branches {
        lines.push(format!("    {}", mermaid_say(MAP_BRANCHES[b.kind].1)));
        for x in &b.notes {
            // one id per node, counted over the whole map
            lines.push(format!("      n{k}[{}]", mermaid_say(&x.note.title)));
            k += 1;
        }
    }
    lines.push("```".into());
    lines.join("\n")
}

const HTML_CSS: &str = include_str!("pages/html.css");
const MAP_JS: &str = include_str!("pages/map.js");
const ATLAS_JS: &str = include_str!("pages/atlas.js");

/// A page whole in one file, nothing fetched: its data in a JSON block no note's text can close.
pub fn html_page(title: &str, body: &str, data: Option<&Value>, script: &str) -> String {
    let blob = match data {
        Some(data) => {
            let mut out = String::new();
            dumps(data, &mut out);
            out.replace('<', "\\u003c")
        }
        None => "null".into(),
    };
    format!(
        "<!doctype html>\n<html lang=\"th\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" \
         content=\"width=device-width, initial-scale=1\"><title>{}</title><style>{HTML_CSS}</style>\
         </head><body>{body}<script type=\"application/json\" id=\"data\">{blob}</script><script>{script}</script>\
         </body></html>",
        attr(title)
    )
}

static SLUG_OUT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^\p{L}\p{N}_\u{0e00}-\u{0e7f}.\-]+").unwrap());

/// A title as a file's name (`kb/base.py`'s `slug`).
fn slug(title: &str) -> String {
    let s = SLUG_OUT.replace_all(py::strip(title), "-");
    let s = s.trim_matches(|c| c == '-' || c == '.');
    if s.is_empty() { "note".into() } else { s.to_string() }
}

/// A path as Python's `pathlib` holds it: no empty part and no `.`, no slash at its end (two at its start stay
/// two); `.` for none.
fn pathlib(path: &[u8]) -> Vec<u8> {
    let root: &[u8] = match path.iter().take_while(|c| **c == b'/').count() {
        0 => b"",
        2 => b"//",
        _ => b"/",
    };
    let parts: Vec<&[u8]> = path.split(|c| *c == b'/').filter(|p| !p.is_empty() && *p != b".").collect();
    let mut out = root.to_vec();
    out.extend(parts.join(&b'/'));
    if out.is_empty() {
        out.push(b'.');
    }
    out
}

/// `a / b` of two such paths, `b` not from the root.
fn joined(a: &[u8], b: &[u8]) -> Vec<u8> {
    if a == b"." {
        return b.to_vec();
    }
    let mut out = a.to_vec();
    if !out.ends_with(b"/") {
        out.push(b'/');
    }
    out.extend(b);
    out
}

/// `Path(path).absolute().as_uri()`: from the working directory when it is not from the root, the bytes other
/// than letters, digits and `_.-~/` as %XX.
fn file_uri(path: &Path) -> String {
    let mut full = pathlib(path.as_os_str().as_bytes());
    if !full.starts_with(b"/") {
        let here = std::env::current_dir().unwrap_or_default();
        full = joined(&pathlib(here.as_os_str().as_bytes()), &full);
    }
    let mut out = String::from("file://");
    for b in full {
        if b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-' | b'~' | b'/') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// A page goes beside the index (the cache, never a shelf: it carries the notes' words); its path is printed.
/// With JOTJAM_CACHE=off there is no cache, so the page itself is printed.
pub fn write_page(name: &str, page: &str) -> Result<(), String> {
    let at = index_path();
    if at == ":memory:" {
        println!("{page}");
        return Ok(());
    }
    // a file name is 255 bytes at most: the slug is cut at 200 (whole letters); the hash keeps apart two names the
    // slug or the cut would join
    let stem = slug(name);
    let mut cut = stem.len().min(200);
    while !stem.is_char_boundary(cut) {
        cut -= 1;
    }
    let hash: String = Sha1::digest(name.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
    let cache = Path::new(&at).parent().map(|p| pathlib(p.as_os_str().as_bytes())).unwrap_or_else(|| b".".to_vec());
    let folder = String::from_utf8_lossy(&joined(&cache, b"pages")).into_owned();
    let path = format!("{folder}/{}-{}.html", &stem[..cut], &hash[..8]);
    match std::fs::create_dir(&folder) {
        Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => return Err(format!("{folder}: {e}")),
        _ => {}
    }
    std::fs::write(&path, page).map_err(|e| format!("{path}: {e}"))?;
    println!("{path}");
    Ok(())
}

/// One note at the centre and the notes tied to it, a branch for each kind of tie (replacements, links out and
/// in, a source or a ticket both cite, a neighbour both link, similar text). --json for a program; --format mermaid
/// for a markdown note; --format html for a page, written beside the index (its path printed), that walks a step
/// out: each neighbour's own map is in it too.
pub fn cmd_map(args: &[String]) -> Cmd {
    let (as_json, args) = flag(args, "--json");
    let (fmt, args) = option(&args, "--format");
    let name = free_text(&args)?;
    if !matches!(fmt.as_deref(), None | Some("text") | Some("mermaid") | Some("html")) || py::strip(&name).is_empty() {
        return Ok(fail("usage: jotjam map [--json] [--format text|mermaid|html] <note>", 64));
    }
    let lib = match library() {
        Ok(lib) => lib,
        Err(code) => return Ok(code),
    };
    let found = lib.matches(&name, None);
    if found.len() != 1 {
        return Ok(not_one(&lib, &name, &found));
    }
    let g = Graph::new(&lib);
    let (m, near) = map_of(&lib, &g, &found[0]);
    let c = &m.center;
    if as_json {
        emit_json(&m.json());
    } else if fmt.as_deref() == Some("mermaid") {
        println!("{}", map_mermaid(&m));
    } else if fmt.as_deref() == Some("html") {
        let mut maps = JsonMap::new();
        maps.insert(c.ref_.clone(), m.json());
        for x in &near {
            if !maps.contains_key(&x.ref_) {
                maps.insert(x.ref_.clone(), map_of(&lib, &g, x).0.json());
            }
        }
        let frame = "<div id=\"trail\" class=\"trail\"></div><div id=\"out\"></div>";
        let page = html_page(&format!("jotjam map · {}", c.title), frame, Some(&Value::Object(maps)), MAP_JS);
        if let Err(e) = write_page(&format!("map-{}-{}", c.shelf, py::remove_suffix(&c.rel, ".md")), &page) {
            return Ok(fail(&e, 1));
        }
    } else {
        let route = if m.route.is_empty() { String::new() } else { format!("\n  {}", m.route) };
        println!("{}", clean(&format!("{}\t{}\tas_of {}{route}", c.title, c.ref_, c.as_of())));
        for b in &m.branches {
            println!("{} ({})", MAP_BRANCHES[b.kind].1, b.notes.len());
            for x in &b.notes {
                println!("{}", clean(&format!("  {}\t{}\tas_of {}\t{}", x.note.ref_, x.note.title, x.note.as_of(), summary(&x.why))));
            }
        }
    }
    Ok(if m.branches.is_empty() { 2 } else { 0 })
}

/// (key, label, what it means) of each column of the atlas.
pub const ATLAS_COLUMNS: [(&str, &str, &str); 4] = [
    ("unlinked", "no links", "no link of it reaches a note and no note's link reaches it: nothing walks to it"),
    ("stale", "stale or undated", "older than {days} days, or no date at all: re-check its source"),
    ("unrouted", "no owner",
     "nothing says who owns it, nor where a fix for it is made: not its own header, a system it links to, nor its \
      folder's index"),
    ("problems", "lint problems",
     "something in the note would mislead a reader, for example a date that is not one or is still to come, a link \
      or name that means several notes, a code nothing defines, a header line that is skipped, a replacement that \
      names no note, a secret, hidden characters"),
];
/// The notes a cell names in --json; its count is whole.
pub const ATLAS_LISTED: usize = 50;
/// (% of the folder at most, % of the mix, as the key says it).
pub const ATLAS_SHADES: [(i64, i64, &str); 3] = [(20, 15, "1–20%"), (50, 35, "21–50%"), (100, 60, "over 50%")];

/// A folder of the atlas: how many notes it has and, per column, the refs of those that are a weak way in.
pub struct AtlasRow {
    pub folder: String,
    pub notes: usize,
    pub cells: [Vec<String>; 4],
}

/// Each folder's notes and, per column, those that are a weak way in, folders in shelf order. Links count as the
/// graph walks them: a link that resolves to no note, or to several, or to the note itself, reaches nothing.
pub fn atlas_of(lib: &Library, at: &Where) -> Vec<AtlasRow> {
    let (g, days) = (Graph::new(lib), stale_days());
    let mut rows: IndexMap<String, AtlasRow> = IndexMap::new();
    for n in lib.all(at) {
        let folder = format!("{}:{}", n.shelf, n.rel.rsplit_once('/').map(|(folder, _)| folder).unwrap_or(""));
        let row = rows.entry(folder.clone()).or_insert_with(|| AtlasRow { folder, notes: 0, cells: Default::default() });
        row.notes += 1;
        let age = age_days(&n.as_of());
        // a map or a glossary routes no problem
        let routed = is_reference(&n) || {
            let route = route_of(lib, &g, &n, ROUTE_MOST);
            ["owner", "fix_in"].iter().any(|key| route.get(key).is_some_and(|values| !values.is_empty()))
        };
        let weak = [
            g.out(&n).is_empty() && g.back(&n, 2000).is_some_and(|back| back.is_empty()),   // None: a hub too linked to count
            age.is_none_or(|age| age > days),
            !routed,
            !problems(&n, lib).is_empty(),
        ];
        for (k, hit) in weak.into_iter().enumerate() {
            if hit {
                row.cells[k].push(n.ref_.clone());
            }
        }
    }
    let mut rows: Vec<AtlasRow> = rows.into_values().collect();
    rows.sort_by(|a, b| {
        let shelf = |r: &AtlasRow| lib.order(r.folder.split_once(':').map(|(shelf, _)| shelf).unwrap_or(&r.folder));
        (shelf(a), &a.folder).cmp(&(shelf(b), &b.folder))
    });
    rows
}

/// A cell's share of its folder as the page and the text say it: 1% at least, so a cell with a note never says 0.
pub fn atlas_pct(row: &AtlasRow, k: usize) -> i64 {
    let n = row.cells[k].len();
    if n == 0 { 0 } else { ((100 * n) as f64 / row.notes as f64).round_ties_even().max(1.0) as i64 }
}

pub fn atlas_shade(pct: i64) -> i64 {
    ATLAS_SHADES.iter().find(|(top, _, _)| pct <= *top).map(|(_, mix, _)| *mix).unwrap_or(ATLAS_SHADES[2].1)
}

/// The folder's notes weak in any column, each once.
pub fn atlas_weak(row: &AtlasRow) -> usize {
    row.cells.iter().flatten().collect::<HashSet<_>>().len()
}

pub fn atlas_cell(row: &AtlasRow, k: usize) -> String {
    if row.cells[k].is_empty() { "-".into() } else { format!("{} ({}%)", row.cells[k].len(), atlas_pct(row, k)) }
}

fn many(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}

/// The atlas as a heatmap: the folders with the most weak notes first; a cell's shade is its share of the folder,
/// in the three steps the key shows; a cell opens to its notes, each a link to its file.
pub fn atlas_html(mut rows: Vec<AtlasRow>, scope: &str, paths: &HashMap<String, String>) -> String {
    let days = stale_days();
    rows.sort_by_key(|r| std::cmp::Reverse(atlas_weak(r)));   // stable: shelf order kept among equals
    let cell = |i: usize, row: &AtlasRow, k: usize| -> String {
        if row.cells[k].is_empty() {
            return "<td class=\"mute\">-</td>".into();
        }
        let pct = atlas_pct(row, k);
        format!(
            "<td class=\"hit\" tabindex=\"0\" role=\"button\" aria-expanded=\"false\" data-row=\"{i}\" data-key=\"{}\" \
             style=\"background:color-mix(in srgb, var(--warn) {}%, var(--card))\">{}<small>{pct}%</small></td>",
            ATLAS_COLUMNS[k].0,
            atlas_shade(pct),
            row.cells[k].len()
        )
    };
    // the scope is in the heading: a row names the rest, and may wrap after a slash
    let inside = |folder: &str| -> String {
        if !scope.is_empty() && folder.trim_end_matches(':') == scope {
            return "(top)".into();
        }
        let from = format!("{scope}{}", if scope.contains(':') { "/" } else { ":" });
        let rest = if scope.is_empty() { folder } else { folder.strip_prefix(from.as_str()).unwrap_or(folder) };
        attr(rest).replace('/', "/<wbr>")
    };
    let why = |k: usize| attr(&ATLAS_COLUMNS[k].2.replace("{days}", &days.to_string()));
    let head: String = (0..4).map(|k| format!("<th title=\"{}\">{}</th>", why(k), attr(ATLAS_COLUMNS[k].1))).collect();
    let tr = |i: usize, r: &AtlasRow| -> String {
        format!(
            "<tr><td title=\"{}\">{}</td><td>{}</td>{}<td class=\"fill\"></td></tr>",
            attr(&r.folder),
            inside(&r.folder),
            r.notes,
            (0..4).map(|k| cell(i, r, k)).collect::<String>()
        )
    };
    let weak: String = rows.iter().enumerate().filter(|(_, r)| atlas_weak(r) > 0).map(|(i, r)| tr(i, r)).collect();
    let sound: String = rows.iter().enumerate().filter(|(_, r)| atlas_weak(r) == 0).map(|(i, r)| tr(i, r)).collect();
    let n_clean = rows.iter().filter(|r| atlas_weak(r) == 0).count();
    let span = 3 + ATLAS_COLUMNS.len();    // folder, notes, the columns, the empty one
    let show = format!("{} with nothing to fix: show {}", many(n_clean, "folder"), if n_clean == 1 { "it" } else { "them" });
    let hide = format!("{} with nothing to fix: hide", many(n_clean, "folder"));
    let fold = if n_clean > 0 {
        format!(
            "<tbody><tr class=\"fold\"><td colspan=\"{span}\"><div class=\"list\"><button type=\"button\" \
             aria-expanded=\"false\" data-show=\"{show}\" data-hide=\"{hide}\">{show}</button></div></td></tr></tbody>\
             <tbody class=\"clean\" hidden>{sound}</tbody>"
        )
    } else {
        String::new()
    };
    let total: usize = rows.iter().map(|r| r.notes).sum();
    let key: String = (0..4).map(|k| format!("<div><b>{}</b>: {}</div>", attr(ATLAS_COLUMNS[k].1), why(k))).collect();
    let scale: String = ATLAS_SHADES
        .iter()
        .map(|(_, mix, say)| {
            format!(
                "<span class=\"piece\"><span class=\"swatch\" style=\"background:color-mix(in srgb, var(--warn) \
                 {mix}%, var(--card))\"></span>{say}</span>"
            )
        })
        .collect();
    let mut paths_shown = JsonMap::new();
    for r in &rows {
        for ref_ in r.cells.iter().flatten() {
            paths_shown.insert(ref_.clone(), json!(paths.get(ref_)));
        }
    }
    let data = json!({
        "rows": rows.iter().map(|r| atlas_row_json(r, |refs| json!(refs))).collect::<Vec<_>>(),
        "span": span,
        "labels": ATLAS_COLUMNS.iter().map(|(k, label, _)| (k.to_string(), json!(label))).collect::<JsonMap<_, _>>(),
        "inside": rows.iter().map(|r| format!("{}{}", r.folder, if r.folder.ends_with(':') { "" } else { "/" })).collect::<Vec<_>>(),
        "paths": paths_shown,
    });
    let title = format!("Library health · {}", if scope.is_empty() { "every shelf" } else { scope });
    let body = format!(
        "<h1>{}</h1><div class=\"mute\">{} in {}, the folders with the most weak notes first · a shaded cell \
         opens to its notes</div><details class=\"key\"><summary>what the columns mean</summary>\
         {key}</details><div class=\"key\">shade = share of the folder: {scale}</div>\
         <div id=\"more\" class=\"mute key\" hidden>more columns to the right: swipe the table →</div>\
         <div class=\"card scroll\"><table><thead><tr><th>folder</th><th>notes</th>{head}\
         <th class=\"fill\"></th></tr></thead><tbody>{weak}</tbody>{fold}</table></div>",
        attr(&title),
        many(total, "note"),
        many(rows.len(), "folder")
    );
    html_page(&title, &body, Some(&data), ATLAS_JS)
}

/// A row for a program: its folder, its notes, and each column as `cell` says its refs.
fn atlas_row_json(r: &AtlasRow, cell: impl Fn(&[String]) -> Value) -> Value {
    let mut out = JsonMap::new();
    out.insert("folder".into(), json!(r.folder));
    out.insert("notes".into(), json!(r.notes));
    for (k, (key, _, _)) in ATLAS_COLUMNS.iter().enumerate() {
        out.insert(key.to_string(), cell(&r.cells[k]));
    }
    Value::Object(out)
}

/// The library's health, folder by folder: its notes, and how many of them are a weak way in — no links, stale or
/// undated, no owner and no fix_in, a lint problem — so the owner sees where to write or re-check next. --json
/// lists each cell's notes; --format html is a heatmap page, beside the index, whose cells open to their notes.
pub fn cmd_atlas(args: &[String]) -> Cmd {
    let (as_json, args) = flag(args, "--json");
    let (fmt, args) = option(&args, "--format");
    let (at, args) = scoped(&args);
    let Ok(at) = at else { return Ok(bad_in()) };
    if !args.is_empty() || !matches!(fmt.as_deref(), None | Some("text") | Some("html")) {
        return Ok(fail("usage: jotjam atlas [--in SHELF[:PATH]] [--json] [--format text|html]", 64));
    }
    let lib = match library() {
        Ok(lib) => lib,
        Err(code) => return Ok(code),
    };
    let rows = atlas_of(&lib, &at);
    let none = rows.is_empty();
    if as_json {
        let listed = |refs: &[String]| json!({"count": refs.len(), "notes": refs[..refs.len().min(ATLAS_LISTED)]});
        emit_json(&Value::Array(rows.iter().map(|r| atlas_row_json(r, listed)).collect()));
    } else if fmt.as_deref() == Some("html") {
        let paths: HashMap<String, String> = lib.all(&at).iter().map(|n| (n.ref_.clone(), file_uri(&n.path))).collect();
        let scope = where_scope(&at);
        if let Err(e) = write_page(py::strip(&format!("atlas {scope}")), &atlas_html(rows, &scope, &paths)) {
            return Ok(fail(&e, 1));
        }
    } else {
        println!("folder\tnotes\t{}", ATLAS_COLUMNS.iter().map(|(_, label, _)| *label).collect::<Vec<_>>().join("\t"));
        for r in &rows {
            println!("{}\t{}\t{}", r.folder, r.notes, (0..4).map(|k| atlas_cell(r, k)).collect::<Vec<_>>().join("\t"));
        }
    }
    Ok(if none { 2 } else { 0 })
}

// the tree: every folder of a scope, each with the notes in it and below it: the shape of what the library holds

/// A note of the tree: what a program reads of it (its ref, title, date and file), and what a page says.
struct Leaf {
    json: Value,
    ref_: String,
    title: String,
    as_of: String,
    file: String,
}

/// A folder as the notes come in: its folders by name, in the order first met.
#[derive(Default)]
struct Grown {
    total: usize,
    notes: Vec<Leaf>,
    folders: IndexMap<String, Grown>,
}

/// A folder of the tree: the notes in it and below it counted, its own notes, its folders; `cut` when --depth
/// keeps its name and total only.
pub struct Folder {
    name: String,
    total: usize,
    notes: Vec<Leaf>,
    folders: Vec<Folder>,
    cut: bool,
}

impl Folder {
    pub fn json(&self) -> Value {
        let mut out = JsonMap::new();
        out.insert("name".into(), json!(self.name));
        out.insert("total".into(), json!(self.total));
        out.insert("notes".into(), self.notes.iter().map(|x| x.json.clone()).collect());
        out.insert("folders".into(), self.folders.iter().map(Folder::json).collect());
        if self.cut {
            out.insert("cut".into(), json!(true));
        }
        Value::Object(out)
    }
}

/// The folders keep the order the notes came in: shelf order, then path.
fn finish(name: String, mut grown: Grown, left: Option<u64>) -> Folder {
    if left == Some(0) {
        // the folders at the last level shown keep their name and total, not their contents
        return Folder { name, total: grown.total, notes: Vec::new(), folders: Vec::new(), cut: true };
    }
    // a folder's own index first
    grown.notes.sort_by_key(|x| x.ref_.split_once(':').map_or("", |(_, rel)| rel).rsplit('/').next() != Some("index.md"));
    let folders = grown.folders.into_iter().map(|(name, f)| finish(name, f, left.map(|k| k - 1))).collect();
    Folder { name, total: grown.total, notes: grown.notes, folders, cut: false }
}

/// The scope's folders: a note is its ref, title, date and file; a folder shows `depth` levels below the scope
/// and keeps only its total beyond (`cut`). Without --in the shelves are the top.
pub fn tree_of(lib: &Library, at: &Where, depth: Option<u64>) -> Folder {
    let inside = match at {
        Some((_, folder)) if !folder.is_empty() => folder.split('/').count(),
        _ => 0,
    };
    let mut root = Grown::default();
    for n in lib.all(at) {
        let mut parts: Vec<&str> = n.rel.split('/').collect();
        parts.pop();
        let mut node = &mut root;
        node.total += 1;
        let shelf = if at.is_none() { Some(n.shelf.as_str()) } else { None };
        for part in shelf.into_iter().chain(parts.into_iter().skip(inside)) {
            node = node.folders.entry(part.to_string()).or_default();
            node.total += 1;
        }
        let file = file_uri(&n.path);
        node.notes.push(Leaf {
            json: note_json(&n, vec![("file", json!(file))]),
            ref_: n.ref_.clone(),
            title: n.title.clone(),
            as_of: n.as_of(),
            file,
        });
    }
    let scope = where_scope(at);
    finish(if scope.is_empty() { "every shelf".into() } else { scope }, root, depth)
}

pub fn tree_text(node: &Folder, indent: usize, out: &mut Vec<String>) {
    let pad = "  ".repeat(indent);
    for x in &node.notes {
        out.push(clean(&format!("{pad}{}\t{}", x.title, x.ref_)));
    }
    for f in &node.folders {
        out.push(clean(&format!("{pad}{}/ ({}){}", f.name, f.total, if f.cut { " …" } else { "" })));
        tree_text(f, indent + 1, out);
    }
}

/// Folders only, with how many notes each holds: a note a line would bury the shape (the text view lists them).
pub fn tree_mermaid(node: &Folder) -> String {
    fn walk(n: &Folder, level: usize, lines: &mut Vec<String>) {
        for f in &n.folders {
            lines.push(format!("{}{} · {}", "  ".repeat(level), mermaid_say(&f.name), f.total));
            walk(f, level + 1, lines);
        }
    }
    let mut lines = vec!["```mermaid".to_string(), "mindmap".to_string(), format!("  root(({}))", mermaid_say(&node.name))];
    walk(node, 2, &mut lines);
    lines.push("```".into());
    lines.join("\n")
}

/// The tree as a page: the scope's own notes, then its folders, each a shut <details> that opens to its notes
/// (each a link to its file) and folders, so every top folder is in view at once; the heading names the scope.
pub fn tree_html(node: &Folder) -> String {
    fn inside(n: &Folder) -> String {
        let mut out = String::new();
        for x in &n.notes {
            out.push_str(&format!(
                "<div class=\"leaf\"><a href=\"{}\">{}</a> <span class=\"sub\">{}</span></div>",
                attr(&x.file),
                attr(&x.title),
                attr(if x.as_of.is_empty() { "undated" } else { &x.as_of })
            ));
        }
        for f in &n.folders {
            if f.cut {
                out.push_str(&format!(
                    "<div class=\"leaf\">{}/ <span class=\"mute\">{} · cut by --depth</span></div>",
                    attr(&f.name),
                    f.total
                ));
            } else {
                out.push_str(&format!(
                    "<details><summary>{} <span class=\"mute\">{}</span></summary>{}</details>",
                    attr(&f.name),
                    f.total,
                    inside(f)
                ));
            }
        }
        out
    }
    // those shown: the scope itself is not one
    fn folders(n: &Folder) -> usize {
        n.folders.iter().map(|f| 1 + folders(f)).sum()
    }
    let title = format!("Library tree · {}", node.name);
    let body = format!(
        "<h1>{}</h1><div class=\"mute\">{} in {} · a folder opens to its notes</div><div class=\"card tree\">{}</div>",
        attr(&title),
        many(node.total, "note"),
        many(folders(node), "folder"),
        inside(node)
    );
    html_page(&title, &body, None, "")
}

/// `--depth`: a whole number above 0, in ASCII digits.
fn depth_of(text: &str) -> Option<u64> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(text.parse().unwrap_or(u64::MAX)).filter(|depth| *depth >= 1)     // more levels than a number holds: all
}

/// The scope's folders, each with the notes in it, as the shape of what the library holds (jotjam map follows one
/// note, jotjam atlas counts what is weak). --depth N shows N folder levels below the scope, the last one by name and
/// total only; --json for a program; --format mermaid for a markdown note (folders only); --format html for a
/// page, written beside the index, whose folders open to their notes.
pub fn cmd_tree(args: &[String]) -> Cmd {
    let (as_json, args) = flag(args, "--json");
    let (fmt, args) = option(&args, "--format");
    let (depth, args) = option(&args, "--depth");
    let (at, args) = scoped(&args);
    let Ok(at) = at else { return Ok(bad_in()) };
    let levels = depth.as_deref().map(depth_of);
    if !args.is_empty() || !matches!(fmt.as_deref(), None | Some("text") | Some("mermaid") | Some("html")) || levels == Some(None) {
        return Ok(fail("usage: jotjam tree [--in SHELF[:PATH]] [--depth N] [--json] [--format text|mermaid|html]", 64));
    }
    let lib = match library() {
        Ok(lib) => lib,
        Err(code) => return Ok(code),
    };
    let tree = tree_of(&lib, &at, levels.flatten());
    if as_json {
        emit_json(&tree.json());
    } else if fmt.as_deref() == Some("mermaid") {
        println!("{}", tree_mermaid(&tree));
    } else if fmt.as_deref() == Some("html") {
        if let Err(e) = write_page(py::strip(&format!("tree {}", where_scope(&at))), &tree_html(&tree)) {
            return Ok(fail(&e, 1));
        }
    } else {
        let mut lines = vec![clean(&format!("{} ({})", tree.name, tree.total))];
        tree_text(&tree, 1, &mut lines);
        println!("{}", lines.join("\n"));
    }
    Ok(if tree.total == 0 { 2 } else { 0 })
}
