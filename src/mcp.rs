//! The library as tools and resources for an agent (Model Context Protocol, over stdio).
//!
//! Holds one warm `Library` (and its loaded meaning-search model, when enabled) across the session
//! so `context`, `find`, and graph queries run in-process without reloading the model on every call,
//! while syncing incrementally with git on each request.

use crate::common::{clean, described, fail, log_gap, log_used, note_json, round3};
use crate::context::{budget_of, build_context_with, render_context, unknown_context, CONTEXT_BUDGET, ROUTE_MOST};
use crate::graph::Graph;
use crate::graph_cmd::{run_chain, run_curate, run_graph, run_impact, run_path, run_suggest_links};
use crate::index::{Library, INDEX_VERSION};
use crate::lexicon::Lexicon;
use crate::pages::map_of;
use crate::py;
use crate::search::{where_scope, Where};
use serde_json::{json, Map, Value};
use std::io::{BufRead, Write};
use std::process::{Command, Stdio};
use std::sync::LazyLock;

static SPEC: LazyLock<Value> = LazyLock::new(|| serde_json::from_str(include_str!("mcp_tools.json")).unwrap());

/// `json.dumps(value, ensure_ascii=False)`: `, ` between items and `: ` after a key.
pub fn dumps(value: &Value, out: &mut String) {
    match value {
        Value::Array(items) => {
            out.push('[');
            for (k, v) in items.iter().enumerate() {
                if k > 0 {
                    out.push_str(", ");
                }
                dumps(v, out);
            }
            out.push(']');
        }
        Value::Object(map) => {
            out.push('{');
            for (k, (key, v)) in map.iter().enumerate() {
                if k > 0 {
                    out.push_str(", ");
                }
                crate::py::json_str(key, false, out);
                out.push_str(": ");
                dumps(v, out);
            }
            out.push('}');
        }
        Value::String(s) => crate::py::json_str(s, false, out),
        other => out.push_str(&other.to_string()),
    }
}

fn to_compact_json(v: &Value) -> String {
    serde_json::to_string(v).unwrap_or_default()
}

/// Python's truth of a JSON value.
fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|x| x != 0.0),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
    }
}

/// Python's `repr` of a JSON value.
fn py_repr(v: &Value) -> String {
    match v {
        Value::String(s) => crate::py::repr(s),
        Value::Array(a) => format!("[{}]", a.iter().map(py_repr).collect::<Vec<_>>().join(", ")),
        Value::Object(o) => {
            format!("{{{}}}", o.iter().map(|(k, v)| format!("{}: {}", crate::py::repr(k), py_repr(v))).collect::<Vec<_>>().join(", "))
        }
        other => py_str(other),
    }
}

/// Python's `str` of a JSON value.
fn py_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "None".into(),
        Value::Bool(b) => if *b { "True" } else { "False" }.into(),
        Value::Number(n) if n.is_f64() => {
            let x = n.as_f64().unwrap();
            if x.fract() == 0.0 && x.abs() < 1e16 { format!("{x:.1}") } else { x.to_string() }
        }
        Value::Number(n) => n.to_string(),
        other => py_repr(other),
    }
}

fn text_of(a: &Map<String, Value>, key: &str) -> String {
    a.get(key).map(py_str).unwrap_or_default()
}

/// `str(int(value))`, or what Python says when it is no number.
fn int_of(v: &Value) -> Result<String, String> {
    match v {
        Value::Number(n) if n.is_f64() => Ok(format!("{}", n.as_f64().unwrap().trunc() as i64)),
        Value::Number(n) => Ok(n.to_string()),
        Value::Bool(b) => Ok(if *b { "1" } else { "0" }.into()),
        Value::String(s) => {
            let t = crate::py::strip(s).replace('_', "");
            match t.parse::<i64>() {
                Ok(n) if !s.contains("__") => Ok(n.to_string()),
                _ => Err(format!("jotjam failed: ValueError: invalid literal for int() with base 10: {}", crate::py::repr(s))),
            }
        }
        other => Err(format!(
            "jotjam failed: TypeError: int() argument must be a string, a bytes-like object or a real number, not '{}'",
            if other.is_array() { "list" } else if other.is_object() { "dict" } else { "NoneType" }
        )),
    }
}

fn tools() -> Vec<Value> {
    let writes = crate::base::env("JOTJAM_MCP_WRITE").unwrap_or_default() != "off";
    SPEC["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|t| writes || t["annotations"]["readOnlyHint"] != json!(false))
        .cloned()
        .collect()
}

fn resources() -> Value {
    json!([
        {
            "uri": "jotjam://shelves",
            "name": "Registered shelves",
            "description": "Every registered knowledge shelf, its path, note count and git remote.",
            "mimeType": "application/json"
        },
        {
            "uri": "jotjam://atlas",
            "name": "Library health atlas",
            "description": "Per-folder health metrics: unlinked notes, stale notes, missing owners, and lint problems.",
            "mimeType": "application/json"
        },
        {
            "uri": "jotjam://recent",
            "name": "Recent library entries",
            "description": "Dated sections written in the last 7 days, newest first.",
            "mimeType": "application/json"
        }
    ])
}

/// A jotjam command run as this program, its output read: (exit code, stdout, stderr).
fn run_captured(argv: &[String], stdin: &str) -> (i32, String, String) {
    let Ok(exe) = std::env::current_exe() else { return (1, String::new(), "jotjam: cannot find itself to run a command".into()) };
    let child = Command::new(exe).args(argv).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn();
    let Ok(mut child) = child else { return (1, String::new(), "jotjam: cannot start a command".into()) };
    if let Some(mut pipe) = child.stdin.take() {
        unsafe { libc::signal(libc::SIGPIPE, libc::SIG_IGN) };
        let _ = pipe.write_all(stdin.as_bytes());
        drop(pipe);
        unsafe { libc::signal(libc::SIGPIPE, libc::SIG_DFL) };
    }
    match child.wait_with_output() {
        Ok(out) => (
            out.status.code().unwrap_or(1),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        ),
        Err(_) => (1, String::new(), "jotjam: the command was lost".into()),
    }
}

fn parse_scope(a: &Map<String, Value>) -> Result<Where, String> {
    if !truthy(a.get("in")) {
        return Ok(None);
    }
    let raw = text_of(a, "in");
    let (shelf, folder) = raw.split_once(':').unwrap_or((&raw, ""));
    let shelves = crate::base::shelves();
    if !shelves.iter().any(|(n, _)| n == shelf) {
        let names: Vec<String> = shelves.into_iter().map(|(n, _)| n).collect();
        return Err(format!(
            "jotjam: --in takes a shelf ({}), optionally :folder",
            if names.is_empty() { "none registered".into() } else { names.join(", ") }
        ));
    }
    Ok(Some((shelf.to_string(), folder.trim_matches('/').to_string())))
}

fn not_one_msg(lib: &Library, name: &str, found: &[std::rc::Rc<crate::note::Note>]) -> String {
    if found.is_empty() {
        let near = lib.search(name, &None, Some(&Lexicon::new(lib)), 5);
        let meant = near.iter().take(5).map(|(_, n)| format!("{} ({})", n.ref_, n.title)).collect::<Vec<_>>().join(", ");
        format!(
            "jotjam: 0 notes are named {}{}",
            py::repr(name),
            if near.is_empty() { String::new() } else { format!(": did you mean {meant}") }
        )
    } else {
        format!(
            "jotjam: {} notes are named {}: {}",
            found.len(),
            py::repr(name),
            found.iter().take(8).map(|n| n.ref_.as_str()).collect::<Vec<_>>().join(", ")
        )
    }
}

fn string_list(a: &Map<String, Value>, key: &str) -> Vec<String> {
    match a.get(key) {
        Some(Value::Array(items)) => items.iter().map(py_str).map(|s| py::strip(&s).to_string()).filter(|s| !s.is_empty()).collect(),
        Some(Value::String(s)) => s.split(',').map(|p| py::strip(p).to_string()).filter(|p| !p.is_empty()).collect(),
        _ => Vec::new(),
    }
}

struct Server {
    lib: Option<Library>,
    data_version: i64,
    /// The question of the session's last context.
    asked: Option<String>,
}

impl Server {
    fn new() -> Self {
        Self { lib: None, data_version: -1, asked: None }
    }

    fn db_data_version(lib: &Library) -> i64 {
        lib.db.query_row("pragma data_version", [], |r| r.get(0)).unwrap_or(0)
    }

    fn library(&mut self) -> Result<&mut Library, String> {
        if self.lib.is_none() {
            let mut lib = Library::open()?;
            lib.sync(false)?;
            self.data_version = Self::db_data_version(&lib);
            self.lib = Some(lib);
        } else if let Some(lib) = self.lib.as_mut() {
            let dv = Self::db_data_version(lib);
            if dv != self.data_version {
                lib.clear_caches();
                self.data_version = dv;
            }
            lib.shelves = crate::base::shelves();
            lib.sync(false)?;
            self.data_version = Self::db_data_version(lib);
        }
        Ok(self.lib.as_mut().unwrap())
    }

    fn wrap_output(&self, name: &str, code: i32, out: String, err: String) -> (Vec<String>, bool) {
        let (out, err) = (py::strip(&out).to_string(), py::strip(&err).to_string());
        let said: Vec<String> = if err.is_empty() { Vec::new() } else { vec![err.clone()] };
        if code == 0 {
            return ([vec![out], said].concat(), false);
        }
        if code == 2 && !err.contains("notes are named") {
            let keeps_out = matches!(name, "context" | "path" | "impact" | "graph" | "suggest_links" | "curate");
            let told = if keeps_out && !out.is_empty() {
                out
            } else {
                String::new()
            };
            let empty = SPEC["empty"].get(name).and_then(Value::as_str).unwrap_or("Nothing in the library answers that.");
            return ([vec![if told.is_empty() { empty.to_string() } else { told }], said].concat(), false);
        }
        let body = if said.is_empty() {
            vec![if out.is_empty() { format!("jotjam {name} failed ({code})") } else { out }]
        } else {
            said
        };
        (body, true)
    }

    fn in_process_context(&mut self, a: &Map<String, Value>) -> Result<(Vec<String>, bool), String> {
        let at = match parse_scope(a) {
            Ok(at) => at,
            Err(e) => return Ok((vec![e], true)),
        };
        let question = text_of(a, "question");
        let also = string_list(a, "queries");
        let budget = if truthy(a.get("budget")) {
            let s = int_of(&a["budget"])?;
            let Some(b) = budget_of(&s) else {
                return Ok((vec!["jotjam: usage: jotjam context [--in SHELF[:PATH]] [--budget TOKENS] [--format xml|md] [--json] <text>".into()], true));
            };
            b
        } else {
            CONTEXT_BUDGET
        };
        let fmt = if truthy(a.get("format")) { text_of(a, "format") } else { "xml".into() };
        if py::strip(&question).is_empty() || !matches!(fmt.as_str(), "xml" | "md" | "json") {
            return Ok((vec!["jotjam: usage: jotjam context [--in SHELF[:PATH]] [--budget TOKENS] [--format xml|md] [--json] <text>".into()], true));
        }
        let lib = match self.library() {
            Ok(l) => l,
            Err(e) => return Ok((vec![format!("jotjam: {e}")], true)),
        };
        lib.meaning.set(true);
        let data = build_context_with(lib, &question, &also, &at, budget, None, ROUTE_MOST, true);
        let known = data.is_some();
        let Some(data) = data.or_else(|| unknown_context(lib, &question, &at, budget)) else {
            return Ok(self.wrap_output("context", 2, String::new(), String::new()));
        };
        let out = if fmt == "json" { to_compact_json(&data.json()) } else { render_context(&data, &fmt) };
        self.asked = known.then_some(question);
        Ok(self.wrap_output("context", if known { 0 } else { 2 }, out, String::new()))
    }

    fn in_process_find(&mut self, a: &Map<String, Value>) -> Result<(Vec<String>, bool), String> {
        let at = match parse_scope(a) {
            Ok(at) => at,
            Err(e) => return Ok((vec![e], true)),
        };
        let query = text_of(a, "query");
        if py::strip(&query).is_empty() {
            return Ok((vec!["jotjam: usage: jotjam find [--in SHELF[:PATH]] [--json] <text>".into()], true));
        }
        let lib = match self.library() {
            Ok(l) => l,
            Err(e) => return Ok((vec![format!("jotjam: {e}")], true)),
        };
        let lexicon = Lexicon::new(lib);
        let mut notes: Vec<String> = Vec::new();
        let expanded = lexicon.expand(&query, &where_scope(&at));
        if !expanded.is_empty() {
            notes.push(clean(&format!("jotjam: also searched, from the library's dictionary: {}", described(&expanded))));
        }
        lib.meaning.set(true);
        let hits = lib.search(&query, &at, Some(&lexicon), 20);
        let meant: Vec<&str> = hits.iter().filter(|(_, n)| lib.meant(n.id).is_some()).map(|(_, n)| n.ref_.as_str()).collect();
        if !meant.is_empty() {
            let more = if meant.len() > 5 { format!(" and {} more", meant.len() - 5) } else { String::new() };
            notes.push(clean(&format!("jotjam: found by meaning too: {}{more}", meant[..meant.len().min(5)].join(", "))));
        }
        log_gap(&query, hits.len());
        let out = to_compact_json(&Value::Array(
            hits.iter().map(|(score, n)| note_json(n, vec![("score", json!(round3(*score)))])).collect(),
        ));
        Ok(self.wrap_output("find", if hits.is_empty() { 2 } else { 0 }, out, notes.join("\n")))
    }

    fn in_process_related(&mut self, a: &Map<String, Value>) -> Result<(Vec<String>, bool), String> {
        let name = text_of(a, "note");
        let lib = match self.library() {
            Ok(l) => l,
            Err(e) => return Ok((vec![format!("jotjam: {e}")], true)),
        };
        let found = lib.matches(&name, None);
        if found.len() != 1 {
            let err = not_one_msg(lib, &name, &found);
            return Ok(self.wrap_output("related", 2, String::new(), err));
        }
        let mut rows = Graph::new(lib).related(&found[0], 5);
        rows.truncate(20);
        let out = to_compact_json(&Value::Array(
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
        Ok(self.wrap_output("related", if rows.is_empty() { 2 } else { 0 }, out, String::new()))
    }

    fn in_process_shelves(&mut self) -> Result<(Vec<String>, bool), String> {
        let lib = match self.library() {
            Ok(l) => l,
            Err(e) => return Ok((vec![format!("jotjam: {e}")], true)),
        };
        let rows: Vec<Value> = lib
            .shelves
            .iter()
            .map(|(name, root)| {
                let remote = Command::new("git").arg("-C").arg(root).args(["remote", "get-url", "origin"]).output();
                let remote = remote.map(|o| py::strip(&String::from_utf8_lossy(&o.stdout)).to_string()).unwrap_or_default();
                json!({
                    "name": name,
                    "path": root.to_string_lossy(),
                    "notes": lib.count(name).unwrap_or(0),
                    "remote": if remote.is_empty() { Value::Null } else { json!(remote) }
                })
            })
            .collect();
        Ok(self.wrap_output("shelves", if rows.is_empty() { 2 } else { 0 }, to_compact_json(&Value::Array(rows)), String::new()))
    }

    fn in_process_links(&mut self, a: &Map<String, Value>) -> Result<(Vec<String>, bool), String> {
        let name = text_of(a, "note");
        let lib = match self.library() {
            Ok(l) => l,
            Err(e) => return Ok((vec![format!("jotjam: {e}")], true)),
        };
        let found = lib.matches(&name, None);
        if found.len() != 1 {
            return Ok((vec![not_one_msg(lib, &name, &found)], true));
        }
        let n = &found[0];
        let g = Graph::new(lib);
        let out_edges: Vec<Value> = g
            .out_typed(n)
            .into_iter()
            .map(|e| json!({"ref": e.target.ref_, "title": e.target.title, "rel": e.rel, "section": e.section}))
            .collect();
        let back_edges: Vec<Value> = g
            .back_typed(n, 2000)
            .into_iter()
            .map(|(m, rel, sec)| json!({"ref": m.ref_, "title": m.title, "rel": rel, "section": sec}))
            .collect();
        let unresolved: Vec<&String> = n.links.iter().filter(|l| lib.resolve(l, Some(&n.shelf)).is_none()).collect();
        let obj = json!({"ref": n.ref_, "out": out_edges, "back": back_edges, "unresolved": unresolved});
        Ok((vec![to_compact_json(&obj)], false))
    }

    fn in_process_map(&mut self, a: &Map<String, Value>) -> Result<(Vec<String>, bool), String> {
        let name = text_of(a, "note");
        let lib = match self.library() {
            Ok(l) => l,
            Err(e) => return Ok((vec![format!("jotjam: {e}")], true)),
        };
        let found = lib.matches(&name, None);
        if found.len() != 1 {
            return Ok((vec![not_one_msg(lib, &name, &found)], true));
        }
        let g = Graph::new(lib);
        let (m, _) = map_of(lib, &g, &found[0]);
        Ok((vec![to_compact_json(&m.json())], false))
    }

    fn call(&mut self, name: &str, a: &Map<String, Value>) -> Result<(Vec<String>, bool), String> {
        // a show is of the last context only when it comes right after it, or after another show
        let asked = if name == "show" { self.asked.clone() } else { self.asked.take() };
        // In-process hot path (warm Library + warm bge-m3 vector model + typed graph engine)
        match name {
            "context" => return self.in_process_context(a),
            "find" => return self.in_process_find(a),
            "related" => return self.in_process_related(a),
            "shelves" => return self.in_process_shelves(),
            "links" => return self.in_process_links(a),
            "map" => return self.in_process_map(a),
            "path" => {
                let from = text_of(a, "from");
                let to = text_of(a, "to");
                let max_hops = if truthy(a.get("max_hops")) { int_of(&a["max_hops"])?.parse().unwrap_or(4) } else { 4 };
                let lib = match self.library() {
                    Ok(l) => l,
                    Err(e) => return Ok((vec![format!("jotjam: {e}")], true)),
                };
                let (code, out, err) = run_path(lib, &from, &to, max_hops, true);
                return Ok(self.wrap_output("path", code, out, err));
            }
            "impact" => {
                let note = if truthy(a.get("note")) { Some(text_of(a, "note")) } else { None };
                let files = string_list(a, "files");
                let symbol = if truthy(a.get("symbol")) { Some(text_of(a, "symbol")) } else { None };
                let depth = if truthy(a.get("depth")) { int_of(&a["depth"])?.parse().unwrap_or(2) } else { 2 };
                let at = match parse_scope(a) {
                    Ok(at) => at,
                    Err(e) => return Ok((vec![e], true)),
                };
                if note.is_none() && files.is_empty() && symbol.is_none() {
                    return Ok((vec!["impact requires at least one of: note, files, symbol".into()], true));
                }
                let lib = match self.library() {
                    Ok(l) => l,
                    Err(e) => return Ok((vec![format!("jotjam: {e}")], true)),
                };
                let (code, out, err) = run_impact(lib, note.as_deref(), &files, symbol.as_deref(), &at, depth, true);
                return Ok(self.wrap_output("impact", code, out, err));
            }
            "chain" => {
                let note = text_of(a, "note");
                let lib = match self.library() {
                    Ok(l) => l,
                    Err(e) => return Ok((vec![format!("jotjam: {e}")], true)),
                };
                let (code, out, err) = run_chain(lib, &note, true);
                return Ok(self.wrap_output("chain", code, out, err));
            }
            "graph" => {
                let at = match parse_scope(a) {
                    Ok(at) => at,
                    Err(e) => return Ok((vec![e], true)),
                };
                let tag = if truthy(a.get("tag")) { Some(text_of(a, "tag")) } else { None };
                let rel = if truthy(a.get("rel")) { Some(text_of(a, "rel")) } else { None };
                let lib = match self.library() {
                    Ok(l) => l,
                    Err(e) => return Ok((vec![format!("jotjam: {e}")], true)),
                };
                let (code, out, err) = run_graph(lib, &at, tag.as_deref(), rel.as_deref(), true);
                return Ok(self.wrap_output("graph", code, out, err));
            }
            "suggest_links" => {
                let at = match parse_scope(a) {
                    Ok(at) => at,
                    Err(e) => return Ok((vec![e], true)),
                };
                let limit = if truthy(a.get("limit")) { int_of(&a["limit"])?.parse().unwrap_or(20) } else { 20 };
                let lib = match self.library() {
                    Ok(l) => l,
                    Err(e) => return Ok((vec![format!("jotjam: {e}")], true)),
                };
                let (code, out, err) = run_suggest_links(lib, &at, limit, true);
                return Ok(self.wrap_output("suggest_links", code, out, err));
            }
            "curate" => {
                let at = match parse_scope(a) {
                    Ok(at) => at,
                    Err(e) => return Ok((vec![e], true)),
                };
                let lib = match self.library() {
                    Ok(l) => l,
                    Err(e) => return Ok((vec![format!("jotjam: {e}")], true)),
                };
                let (code, out, err) = run_curate(lib, &at, true);
                return Ok(self.wrap_output("curate", code, out, err));
            }
            _ => {}
        }
        // Remaining CLI-exact tools (fast, no vector load) and isolated write tools
        let s = |x: &str| x.to_string();
        let scope: Vec<String> = if truthy(a.get("in")) { vec![s("--in"), text_of(a, "in")] } else { Vec::new() };
        let number = |key: &str, flag: &str| -> Result<Vec<String>, String> {
            if truthy(a.get(key)) { Ok(vec![s(flag), int_of(&a[key])?]) } else { Ok(Vec::new()) }
        };
        let argv: Vec<String> = match name {
            "show" => {
                let section = if truthy(a.get("section")) { vec![s("--section"), text_of(a, "section")] } else { Vec::new() };
                [vec![s("show")], section, vec![s("--"), text_of(a, "note")]].concat()
            }
            "recent" => [vec![s("recent"), s("--json")], scope, number("days", "--days")?].concat(),
            "terms" => [vec![s("terms"), s("--json")], scope].concat(),
            "dict" => vec![s("dict"), s("--"), text_of(a, "word")],
            "tree" => [vec![s("tree"), s("--json")], scope, number("depth", "--depth")?].concat(),
            "atlas" => [vec![s("atlas"), s("--json")], scope].concat(),
            "add" if tools().iter().any(|t| t["name"] == "add") => {
                let (code, out, err) = run_captured(&[s("add"), s("--source"), text_of(a, "source"), s("--"), text_of(a, "note")], &text_of(a, "text"));
                let said = py::strip(&format!("{out}{err}")).to_string();
                if let Some(lib) = self.lib.as_ref() {
                    lib.clear_caches();
                }
                return Ok((vec![if said.is_empty() { s(if code == 0 { "committed" } else { "not written" }) } else { said }], code != 0));
            }
            "pending" => [vec![s("review"), s("--pending"), s("--json")], scope, number("limit", "--limit")?].concat(),
            "review" if tools().iter().any(|t| t["name"] == "review") => {
                let argv = [s("review"), s("--verdict"), text_of(a, "verdict"), s("--source"), text_of(a, "source"), s("--"), text_of(a, "entry")];
                let (code, out, err) = run_captured(&argv, &text_of(a, "evidence"));
                let said = py::strip(&format!("{out}{err}")).to_string();
                if let Some(lib) = self.lib.as_ref() {
                    lib.clear_caches();
                }
                return Ok((vec![if said.is_empty() { s(if code == 0 { "recorded" } else { "not recorded" }) } else { said }], code != 0));
            }
            _ => return Ok((vec![format!("no tool named {name}")], true)),
        };
        let (code, out, err) = run_captured(&argv, "");
        // what the agent went on to read right after a context: the question that note answers
        if name == "show" && code == 0 {
            if let Some(question) = &asked {
                let named = text_of(a, "note");
                let note = self.lib.as_ref().and_then(|lib| lib.resolve(&named, None)).map_or(named, |n| n.ref_.clone());
                let what = if truthy(a.get("section")) { format!("{note} §{}", text_of(a, "section")) } else { note };
                log_used(question, &what);
            }
        }
        Ok(self.wrap_output(name, code, out, err))
    }

    fn read_resource(&mut self, uri: &str) -> Result<Value, (i32, String)> {
        match uri {
            "jotjam://shelves" => {
                let (texts, _) = self.in_process_shelves().map_err(|e| (-32603, e))?;
                Ok(json!({"contents": [{"uri": uri, "mimeType": "application/json", "text": texts.first().cloned().unwrap_or_else(|| "[]".into())}]}))
            }
            "jotjam://atlas" => {
                let (_, out, _) = run_captured(&["atlas".into(), "--json".into()], "");
                let text = py::strip(&out);
                Ok(json!({"contents": [{"uri": uri, "mimeType": "application/json", "text": if text.is_empty() { "[]" } else { text }}]}))
            }
            "jotjam://recent" => {
                let (_, out, _) = run_captured(&["recent".into(), "--json".into(), "--days".into(), "7".into()], "");
                let text = py::strip(&out);
                Ok(json!({"contents": [{"uri": uri, "mimeType": "application/json", "text": if text.is_empty() { "[]" } else { text }}]}))
            }
            _ => Err((-32602, format!("unknown resource {uri}"))),
        }
    }

    fn reply(&mut self, message: &Value) -> Option<Value> {
        let asked = message.as_object();
        let method = asked.and_then(|m| m.get("method")).and_then(Value::as_str);
        let (Some(m), Some(method)) = (asked.filter(|m| m.get("jsonrpc") == Some(&json!("2.0"))), method) else {
            let id = asked.and_then(|m| m.get("id")).cloned().unwrap_or(Value::Null);
            return Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32600, "message": "not a JSON-RPC 2.0 request"}}));
        };
        let id = m.get("id")?.clone();
        let none = Map::new();
        let params = m.get("params").and_then(Value::as_object).unwrap_or(&none);
        let result = match method {
            "initialize" => {
                let versions = SPEC["versions"].as_array().unwrap();
                let wanted = params.get("protocolVersion").filter(|v| versions.contains(v)).unwrap_or(&versions[0]);
                json!({"protocolVersion": wanted,
                       "capabilities": {"tools": {"listChanged": false}, "resources": {"listChanged": false}},
                       "serverInfo": {"name": "jotjam", "version": INDEX_VERSION},
                       "instructions": SPEC["guide"]})
            }
            "ping" => json!({}),
            "tools/list" => json!({"tools": tools()}),
            "resources/list" => json!({"resources": resources()}),
            "resources/read" => {
                let uri = params.get("uri").and_then(Value::as_str).unwrap_or("");
                match self.read_resource(uri) {
                    Ok(res) => res,
                    Err((code, msg)) => return Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": msg}})),
                }
            }
            "tools/call" => {
                let name = params.get("name").map(py_str).unwrap_or_else(|| "None".into());
                let (texts, error) = match params.get("arguments") {
                    Some(args) if truthy(Some(args)) && !args.is_object() => (
                        vec![format!("jotjam failed: AttributeError: '{}' object has no attribute 'get'", match args {
                            Value::Array(_) => "list",
                            Value::String(_) => "str",
                            Value::Bool(_) => "bool",
                            Value::Number(n) if n.is_f64() => "float",
                            _ => "int",
                        })],
                        true,
                    ),
                    args => match self.call(&name, args.and_then(Value::as_object).unwrap_or(&none)) {
                        Ok(done) => done,
                        Err(why) => (vec![why], true),
                    },
                };
                json!({"content": texts.iter().map(|t| json!({"type": "text", "text": t})).collect::<Vec<_>>(), "isError": error})
            }
            other => return Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": format!("no method {other}")}})),
        };
        Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
    }
}

/// Serve the library to an agent as MCP tools and resources over stdin/stdout (one JSON-RPC message a line), until stdin ends.
pub fn cmd_mcp(args: &[String]) -> i32 {
    if !args.is_empty() {
        return fail("usage: jotjam mcp", 64);
    }
    let mut server = Server::new();
    let (stdin, stdout) = (std::io::stdin(), std::io::stdout());
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if crate::py::strip(&line).is_empty() {
            continue;
        }
        let answer = match serde_json::from_str::<Value>(&line) {
            Err(_) => Some(json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": "not JSON"}})),
            Ok(Value::Array(batch)) => {
                let answers: Vec<Value> = batch.iter().filter_map(|m| server.reply(m)).collect();
                if answers.is_empty() { None } else { Some(Value::Array(answers)) }
            }
            Ok(message) => server.reply(&message),
        };
        if let Some(answer) = answer {
            let mut out = String::new();
            dumps(&answer, &mut out);
            let mut w = stdout.lock();
            if writeln!(w, "{out}").is_err() || w.flush().is_err() {
                break;
            }
        }
    }
    0
}
