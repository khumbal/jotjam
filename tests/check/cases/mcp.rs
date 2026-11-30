//! jotjam mcp: one session a case, its JSON-RPC messages on stdin.

use super::{Case, Module};
use crate::argv;
use crate::py;
use crate::sample::Sample;
use serde_json::{json, Value};

/// The messages of a session, a line each: a string as it is (what is no JSON, or is no message), anything else as
/// its JSON.
fn session(messages: Vec<Value>) -> String {
    messages
        .iter()
        .map(|m| match m {
            Value::String(text) => text.clone(),
            other => py::dumps(other) + "\n",
        })
        .collect()
}

fn call(mid: i64, name: &str, arguments: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": mid, "method": "tools/call", "params": {"name": name, "arguments": arguments}})
}

fn mcp(messages: Vec<Value>) -> Case {
    Case::new(argv!["mcp"]).stdin(session(messages))
}

fn cases(sample: &Sample) -> Vec<Case> {
    let mut out = Vec::new();
    let hello = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18"}});
    out.push(mcp(vec![hello, json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
                      json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}), json!({"jsonrpc": "2.0", "id": 3, "method": "ping"})]));
    for version in [json!("2024-11-05"), json!("2025-03-26"), json!("1999-01-01"), json!(null), json!(7)] {
        out.push(mcp(vec![json!({"jsonrpc": "2.0", "id": "a", "method": "initialize", "params": {"protocolVersion": version}})]));
    }
    out.push(mcp(vec![json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"})]).env([("JOTJAM_MCP_WRITE", "off")]));
    out.push(mcp(vec![call(1, "jotjam_add", json!({"note": "shop:index", "source": "run 1", "text": "x\n"}))]).env([("JOTJAM_MCP_WRITE", "off")]));
    // what is not a request
    out.push(mcp(vec![json!("not json\n"), json!("\n"), json!("   \n"), json!("[]\n"), json!("{}\n"), json!("3\n"), json!("\"x\"\n"), json!("null\n"),
                      json!({"jsonrpc": "1.0", "id": 1, "method": "ping"}), json!({"jsonrpc": "2.0", "id": 2, "method": 5}),
                      json!({"jsonrpc": "2.0", "id": 3, "method": "nosuch"}), json!({"jsonrpc": "2.0", "method": "ping"}),
                      json!({"jsonrpc": "2.0", "id": null, "method": "ping"}), json!({"id": 9})]));
    out.push(mcp(vec![json!([{"jsonrpc": "2.0", "id": 1, "method": "ping"}, {"jsonrpc": "2.0", "method": "x"},
                             {"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "jotjam_find", "arguments": {"query": "refund"}}}]),
                      json!([{"jsonrpc": "2.0", "method": "x"}])]));
    out.push(Case::new(argv!["mcp", "x"]));
    // every tool
    for q in &sample.finds[..20] {
        out.push(mcp(vec![call(1, "jotjam_find", json!({"query": q})), call(2, "jotjam_context", json!({"question": q, "budget": 600}))]));
    }
    for scope in sample.scopes {
        out.push(mcp(vec![call(1, "jotjam_find", json!({"query": "BOM", "in": scope})), call(2, "jotjam_terms", json!({"in": scope})),
                          call(3, "jotjam_recent", json!({"days": 400, "in": scope})), call(4, "jotjam_context", json!({"question": "BOM", "in": scope}))]));
    }
    for name in sample.names {
        out.push(mcp(vec![call(1, "jotjam_show", json!({"note": name})), call(2, "jotjam_related", json!({"note": name})),
                          call(3, "jotjam_show", json!({"note": name, "section": "1"}))]));
    }
    for word in ["cutoff", "ตัดรอบ", "BOM", "zzz", "--force", ""] {
        out.push(mcp(vec![call(1, "jotjam_dict", json!({"word": word}))]));
    }
    out.push(mcp(vec![call(1, "jotjam_recent", json!({})), call(2, "jotjam_recent", json!({"days": 1})), call(3, "jotjam_terms", json!({})),
                      call(4, "jotjam_find", json!({"query": "--json"})), call(5, "jotjam_context", json!({"question": "zzzunknownword"})),
                      call(6, "jotjam_context", json!({"question": "zzzunknownword", "in": "shop:projects/p1"}))]));
    // odd arguments
    out.push(mcp(vec![call(1, "nosuch", json!({})), call(2, "jotjam_find", json!({})), call(3, "jotjam_context", json!({"question": "refund", "budget": "abc"})),
                      call(4, "jotjam_context", json!({"question": "refund", "budget": "300"})), call(5, "jotjam_context", json!({"question": "refund", "budget": 3.7})),
                      call(6, "jotjam_find", json!({"query": 12})), call(7, "jotjam_find", json!({"query": null})), call(8, "jotjam_find", json!({"query": true})),
                      call(9, "jotjam_show", json!({"note": "orders api", "section": 2})), call(10, "jotjam_recent", json!({"days": "x"})),
                      json!({"jsonrpc": "2.0", "id": 11, "method": "tools/call"}),
                      json!({"jsonrpc": "2.0", "id": 12, "method": "tools/call", "params": {"name": "jotjam_find", "arguments": ["x"]}}),
                      json!({"jsonrpc": "2.0", "id": 13, "method": "tools/call", "params": {"name": null}})]));
    // writing
    out.push(mcp(vec![call(1, "jotjam_add", json!({"note": "shop:runbooks/refund", "source": "agent run 7", "text": "Refunds over 10,000 baht wait a day.\n"})),
                      call(2, "jotjam_find", json!({"query": "wait a day"}))]));
    out.push(mcp(vec![call(1, "jotjam_add", json!({"note": "shop:notes/new-thing", "source": "agent run 8",
                                                   "text": "---\ntitle: a new thing\naliases: [NT-1]\n---\nA new note, with X410R in it.\n"})),
                      call(2, "jotjam_show", json!({"note": "NT-1"}))]));
    out.push(mcp(vec![call(1, "jotjam_add", json!({"note": "shop:index", "source": "agent run 9", "text": "password: hunter2hunter2\n"})),
                      call(2, "jotjam_add", json!({"note": "shop:index", "source": "", "text": "x"})), call(3, "jotjam_add", json!({"note": "nosuch:x", "source": "r", "text": "x"})),
                      call(4, "jotjam_add", json!({"note": "shop:index", "source": "r", "text": "uses ZZ99Q code\n"})), call(5, "jotjam_add", json!({}))]));
    out
}

pub fn module() -> Module {
    Module { isolated: true, ..Module::new(cases) } // jotjam_add writes
}
