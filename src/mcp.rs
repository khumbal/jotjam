//! The library as tools for an agent (Model Context Protocol, over stdio). As `kb/mcp.py`.
//!
//! The tools, their descriptions and the guide are the Python kb's own, kept in `mcp_tools.json` (a unit test says
//! when the two drift). A tool call runs this same program as a command and reads what it printed.

use crate::common::fail;
use crate::index::INDEX_VERSION;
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

/// A jotjam command run as this program, its output read: (exit code, stdout, stderr).
fn run_captured(argv: &[String], stdin: &str) -> (i32, String, String) {
    let Ok(exe) = std::env::current_exe() else { return (1, String::new(), "jotjam: cannot find itself to run a command".into()) };
    let child = Command::new(exe).args(argv).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn();
    let Ok(mut child) = child else { return (1, String::new(), "jotjam: cannot start a command".into()) };
    if let Some(mut pipe) = child.stdin.take() {
        // a command that leaves before it reads its stdin (`jotjam add` with no source) must not end this server: the
        // write then fails, with no signal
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

/// ([texts], is_error) of one tool call: the answer first, then what jotjam said beside it (what the dictionary added,
/// a note that it was not found), so a JSON answer stays plain JSON.
fn call(name: &str, a: &Map<String, Value>) -> Result<(Vec<String>, bool), String> {
    // an agent's text goes after `--`: a question that is or starts like an option (--json, --force) stays text
    let s = |x: &str| x.to_string();
    let scope: Vec<String> = if truthy(a.get("in")) { vec![s("--in"), text_of(a, "in")] } else { Vec::new() };
    let number = |key: &str, flag: &str| -> Result<Vec<String>, String> {
        if truthy(a.get(key)) { Ok(vec![s(flag), int_of(&a[key])?]) } else { Ok(Vec::new()) }
    };
    let argv: Vec<String> = match name {
        "context" => [vec![s("context")], scope, number("budget", "--budget")?, vec![s("--"), text_of(a, "question")]].concat(),
        "find" => [vec![s("find"), s("--json")], scope, vec![s("--"), text_of(a, "query")]].concat(),
        "show" => {
            let section = if truthy(a.get("section")) { vec![s("--section"), text_of(a, "section")] } else { Vec::new() };
            [vec![s("show")], section, vec![s("--"), text_of(a, "note")]].concat()
        }
        "related" => vec![s("related"), s("--json"), s("--"), text_of(a, "note")],
        "recent" => [vec![s("recent"), s("--json")], scope, number("days", "--days")?].concat(),
        "terms" => [vec![s("terms"), s("--json")], scope].concat(),
        "dict" => vec![s("dict"), s("--"), text_of(a, "word")],
        "add" if tools().iter().any(|t| t["name"] == "add") => {
            let (code, out, err) = run_captured(&[s("add"), s("--source"), text_of(a, "source"), s("--"), text_of(a, "note")], &text_of(a, "text"));
            let said = crate::py::strip(&format!("{out}{err}")).to_string();
            return Ok((vec![if said.is_empty() { s(if code == 0 { "committed" } else { "not written" }) } else { said }], code != 0));
        }
        "pending" => [vec![s("review"), s("--pending"), s("--json")], scope, number("limit", "--limit")?].concat(),
        "review" if tools().iter().any(|t| t["name"] == "review") => {
            let argv = [s("review"), s("--verdict"), text_of(a, "verdict"), s("--source"), text_of(a, "source"), s("--"), text_of(a, "entry")];
            let (code, out, err) = run_captured(&argv, &text_of(a, "evidence"));
            let said = crate::py::strip(&format!("{out}{err}")).to_string();
            return Ok((vec![if said.is_empty() { s(if code == 0 { "recorded" } else { "not recorded" }) } else { said }], code != 0));
        }
        _ => return Ok((vec![format!("no tool named {name}")], true)),
    };
    let (code, out, err) = run_captured(&argv, "");
    let (out, err) = (crate::py::strip(&out).to_string(), crate::py::strip(&err).to_string());
    let said: Vec<String> = if err.is_empty() { Vec::new() } else { vec![err.clone()] };
    if code == 0 {
        return Ok(([vec![out], said].concat(), false));
    }
    if code == 2 && !err.contains("notes are named") {   // nothing answers: an answer, not a failure
        let told = if name == "context" { out } else { String::new() };   // no answer, yet whom to ask
        let empty = SPEC["empty"].get(name).and_then(Value::as_str).unwrap_or("Nothing in the library answers that.");
        return Ok(([vec![if told.is_empty() { s(empty) } else { told }], said].concat(), false));
    }
    Ok((if said.is_empty() { vec![if out.is_empty() { format!("jotjam {} failed ({code})", argv[0]) } else { out }] } else { said }, true))
}

/// The answer to one JSON-RPC message (None for a notification).
fn reply(message: &Value) -> Option<Value> {
    let asked = message.as_object();
    let method = asked.and_then(|m| m.get("method")).and_then(Value::as_str);
    let (Some(m), Some(method)) = (asked.filter(|m| m.get("jsonrpc") == Some(&json!("2.0"))), method) else {
        let id = asked.and_then(|m| m.get("id")).cloned().unwrap_or(Value::Null);
        return Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32600, "message": "not a JSON-RPC 2.0 request"}}));
    };
    let id = m.get("id")?.clone();   // no id: a notification (initialized, cancelled …), no answer
    let none = Map::new();
    let params = m.get("params").and_then(Value::as_object).unwrap_or(&none);
    let result = match method {
        "initialize" => {
            let versions = SPEC["versions"].as_array().unwrap();
            let wanted = params.get("protocolVersion").filter(|v| versions.contains(v)).unwrap_or(&versions[0]);
            json!({"protocolVersion": wanted, "capabilities": {"tools": {"listChanged": false}},
                   "serverInfo": {"name": "jotjam", "version": INDEX_VERSION}, "instructions": SPEC["guide"]})
        }
        "ping" => json!({}),
        "tools/list" => json!({"tools": tools()}),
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
                args => match call(&name, args.and_then(Value::as_object).unwrap_or(&none)) {
                    Ok(done) => done,
                    Err(why) => (vec![why], true),   // a tool's failure is the agent's to read, not the session's end
                },
            };
            json!({"content": texts.iter().map(|t| json!({"type": "text", "text": t})).collect::<Vec<_>>(), "isError": error})
        }
        other => return Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": format!("no method {other}")}})),
    };
    Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
}

/// Serve the library to an agent as MCP tools over stdin/stdout (one JSON-RPC message a line), until stdin ends.
pub fn cmd_mcp(args: &[String]) -> i32 {
    if !args.is_empty() {
        return fail("usage: jotjam mcp", 64);
    }
    let (stdin, stdout) = (std::io::stdin(), std::io::stdout());
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if crate::py::strip(&line).is_empty() {
            continue;
        }
        let answer = match serde_json::from_str::<Value>(&line) {
            Err(_) => Some(json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": "not JSON"}})),
            Ok(Value::Array(batch)) => {
                let answers: Vec<Value> = batch.iter().filter_map(reply).collect();
                if answers.is_empty() { None } else { Some(Value::Array(answers)) }
            }
            Ok(message) => reply(&message),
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
