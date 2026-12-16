//! Typed knowledge graph, code-entity impact, transitive chains, file-aware recall, and MCP graph tools/resources.

use serde_json::json;

use crate::fixture::*;

#[test]
fn test_typed_edges_shortest_path_and_context_relations() {
    let t = T::new();
    note(
        &t.work,
        "projects/p1/research/legal.md",
        "---\ntitle: legal duty\ntags: [research]\nas_of: 2026-12-10\n---\n\nGuests must be reported within 24h.\n",
    );
    note(
        &t.work,
        "projects/p1/decisions/folio.md",
        "---\ntitle: folio decision\ntags: [decision]\nas_of: 2026-12-10\nbacked_by: [\"[[legal duty]]\"]\n---\n\n\
         One source of money. affects:: [[orders_api]]\n\n### อ่านที่ไหน\n- src/lib/folio.ts `stayTotal`\n",
    );
    let (code, out) = t.run(&["path", "legal duty", "orders_api", "--json"]);
    assert_eq!(code, 0, "{out}");
    let data = parse(&out);
    assert_eq!(data["found"], json!(true));
    assert_eq!(data["hops"].as_array().unwrap().len(), 2);
    assert_eq!(data["hops"][0]["rel"], json!("backed_by"));
    assert_eq!(data["hops"][1]["rel"], json!("affects"));

    let ctx = t.out(&["context", "--in", "work:projects/p1", "folio decision"]);
    assert!(ctx.contains("<relations>"), "{ctx}");
    assert!(ctx.contains("--backed_by-->"), "{ctx}");
}

#[test]
fn test_code_file_and_symbol_impact_and_file_recall_hook() {
    let t = T::new();
    note(
        &t.work,
        "projects/p1/decisions/folio.md",
        "---\ntitle: folio satang rule\ntags: [decision]\nas_of: 2026-12-13\n---\n\n\
         All amounts are in satang.\n\n### อ่านที่ไหน\n- src/lib/folio.ts `stayTotal`, `bookingBalance`\n",
    );
    let (code, out) = t.run(&["impact", "--file", "/abs/repo/src/lib/folio.ts", "--json"]);
    assert_eq!(code, 0, "{out}");
    let data = parse(&out);
    assert_eq!(data["count"], json!(1));
    assert_eq!(data["governing"][0]["ref"], json!("work:projects/p1/decisions/folio.md"));

    let (code_sym, out_sym) = t.run(&["impact", "--symbol", "stayTotal", "--json"]);
    assert_eq!(code_sym, 0, "{out_sym}");
    assert_eq!(parse(&out_sym)["governing"][0]["ref"], json!("work:projects/p1/decisions/folio.md"));

    // File-aware recall hook fires once per note per session
    let payload = json!({
        "session_id": "sess-file-1",
        "hook_event_name": "PostToolUse",
        "tool_input": {"file_path": "/Users/dev/app/src/lib/folio.ts"}
    })
    .to_string();
    let (c1, out1) = t.jj(&["recall", "--hook-tool"]).stdin(&payload).go();
    assert_eq!(c1, 0);
    assert!(out1.contains("folio satang rule"), "{out1}");
    assert!(out1.contains("PostToolUse"), "{out1}");
    let (c2, out2) = t.jj(&["recall", "--hook-tool"]).stdin(&payload).go();
    assert_eq!(c2, 0);
    assert!(out2.trim().is_empty(), "second touch in same session must be silent: {out2}");
}

#[test]
fn test_transitive_supersession_chain_resolves_to_active_truth() {
    let t = T::new();
    note(
        &t.work,
        "rules/r-v1.md",
        "---\ntitle: rule v1\ntags: [rule]\nas_of: 2026-01-01\nsuperseded_by: \"[[rule v2]]\"\n---\n\nOld rule.\n",
    );
    note(
        &t.work,
        "rules/r-v2.md",
        "---\ntitle: rule v2\ntags: [rule]\nas_of: 2026-06-01\nsuperseded_by: \"[[rule v3]]\"\n---\n\nMiddle rule.\n",
    );
    note(
        &t.work,
        "rules/r-v3.md",
        "---\ntitle: rule v3\ntags: [rule]\nas_of: 2026-12-01\n---\n\nActive rule.\n",
    );
    let (code, out) = t.run(&["chain", "rule v1", "--json"]);
    assert_eq!(code, 0, "{out}");
    let data = parse(&out);
    assert_eq!(data["active"], json!("work:rules/r-v3.md"));
    assert_eq!(data["entries"].as_array().unwrap().len(), 3);
    assert_eq!(data["has_cycle"], json!(false));

    // Context resolves v1 straight to v3
    let ctx = t.out(&["context", "--in", "work:rules", "rule v1"]);
    assert!(ctx.contains("Replaced by work:rules/r-v3.md"), "{ctx}");
}

#[test]
fn test_graph_subgraph_and_suggest_links_discover_orphans() {
    let t = T::new();
    note(
        &t.work,
        "projects/p2/decisions/d1.md",
        "---\ntitle: booking deposit\ntags: [decision]\nas_of: 2026-12-13\n---\n\n\
         Deposit is kept outside folio.\n\n### อ่านที่ไหน\n- src/lib/folio.ts `depositSettlement`\n",
    );
    note(
        &t.work,
        "projects/p2/research/r1.md",
        "---\ntitle: deposit legal study\ntags: [research]\nas_of: 2026-12-13\n---\n\n\
         Refund rules for security deposit.\n\n### อ่านที่ไหน\n- src/lib/folio.ts\n",
    );
    let (code, out) = t.run(&["graph", "--in", "work:projects/p2", "--json"]);
    assert_eq!(code, 0, "{out}");
    let g = parse(&out);
    assert_eq!(g["orphans"].as_array().unwrap().len(), 2);

    let (code_s, out_s) = t.run(&["suggest-links", "--in", "work:projects/p2", "--json"]);
    assert_eq!(code_s, 0, "{out_s}");
    let sug = parse(&out_s);
    assert!(!sug.as_array().unwrap().is_empty());
    assert_eq!(sug[0]["suggested_rel"], json!("backed_by"));
}

#[test]
fn test_mcp_exposes_graph_tools_and_resources_in_process() {
    let t = T::new();
    note(
        &t.work,
        "projects/p1/decisions/folio.md",
        "---\ntitle: folio decision\ntags: [decision]\nas_of: 2026-12-13\n---\n\n### อ่านที่ไหน\n- src/lib/folio.ts\n",
    );
    let got = t.mcp(
        &[
            json!({"jsonrpc": "2.0", "id": 1, "method": "resources/list"}),
            json!({"jsonrpc": "2.0", "id": 2, "method": "resources/read", "params": {"uri": "jotjam://shelves"}}),
            call(3, "shelves", json!({})),
            call(4, "impact", json!({"files": ["src/lib/folio.ts"]})),
            call(5, "graph", json!({"in": "work:projects/p1"})),
            call(6, "context", json!({"question": "folio decision", "format": "json"})),
        ],
        &[],
    );
    assert_eq!(got.at(1)["result"]["resources"].as_array().unwrap().len(), 3);
    assert!(got.at(2)["result"]["contents"][0]["text"].as_str().unwrap().contains("work"));
    let shelves = parse(got.at(3)["result"]["content"][0]["text"].as_str().unwrap());
    assert!(shelves.as_array().unwrap().iter().any(|s| s["name"] == json!("work")));
    let imp = parse(got.at(4)["result"]["content"][0]["text"].as_str().unwrap());
    assert_eq!(imp["governing"][0]["ref"], json!("work:projects/p1/decisions/folio.md"));
    let gr = parse(got.at(5)["result"]["content"][0]["text"].as_str().unwrap());
    assert_eq!(gr["nodes"].as_array().unwrap().len(), 1);
    let ctx_json = parse(got.at(6)["result"]["content"][0]["text"].as_str().unwrap());
    assert_eq!(ctx_json["question"], json!("folio decision"));
}

#[test]
fn test_vector_aware_ood_marks_borderline_lexical_overlap_weak() {
    let t = T::new();
    note(
        &t.work,
        "notes/shipping.md",
        "---\ntitle: hotel deposit rule\nas_of: 2026-12-13\n---\n\n\
         Booking deposit applies to hotel rooms and check-in workflow.\n",
    );
    let toy = [("JOTJAM_EMBEDDER", "toy"), ("JOTJAM_VECTOR_FLOOR", "0.95")];
    let (on_code, _) = t.jj(&["vectors", "on"]).env(&toy).go();
    assert_eq!(on_code, 0, "{}", t.err());
    // Question shares one word ("hotel") out of two ("hotel", "astronomy") => lexical share 0.50,
    // while semantic search finds 0 notes above floor => context must mark coverage weak="yes"
    // AND map line must say "holds only:" (never "answers the question").
    let (code, out) = t.jj(&["context", "--in", "work:notes", "hotel astronomy"]).env(&toy).go();
    assert_eq!(code, 0, "{}", t.err());
    assert!(out.contains("<coverage weak=\"yes\">"), "{out}");
    assert!(out.contains("holds only:"), "map line must reflect weak coverage: {out}");
    assert!(!out.contains("answers the question"), "weak coverage must not claim answers the question: {out}");
}

#[test]
fn test_code_file_extension_disambiguation_and_doc_exclusion() {
    let t = T::new();
    note(
        &t.work,
        "projects/ui/decisions/wizard.md",
        "---\ntitle: wizard spa route\ntags: [decision]\nas_of: 2026-12-13\n---\n\n\
         ### อ่านที่ไหน\n- src/routes/lease-wizard-spa.tsx\n- src/a/index.ts\n- README.md\n",
    );
    note(
        &t.work,
        "projects/ui/decisions/other.md",
        "---\ntitle: other module\ntags: [decision]\nas_of: 2026-12-13\n---\n\n\
         ### อ่านที่ไหน\n- src/b/index.ts\n- README.md\n",
    );
    // .tsx must not be truncated to .ts
    let (c_tsx, out_tsx) = t.run(&["impact", "--file", "src/routes/lease-wizard-spa.tsx", "--json"]);
    assert_eq!(c_tsx, 0, "{out_tsx}");
    assert_eq!(parse(&out_tsx)["governing"][0]["ref"], json!("work:projects/ui/decisions/wizard.md"));

    // src/a/index.ts must not collide with src/b/index.ts
    let (c_a, out_a) = t.run(&["impact", "--file", "src/a/index.ts", "--json"]);
    assert_eq!(c_a, 0, "{out_a}");
    let gov_a = parse(&out_a)["governing"].as_array().unwrap().clone();
    assert_eq!(gov_a.len(), 1, "src/a/index.ts must not match src/b/index.ts: {out_a}");
    assert_eq!(gov_a[0]["ref"], json!("work:projects/ui/decisions/wizard.md"));

    // Generic README.md must not be indexed as a code file
    let (c_rm, _) = t.run(&["impact", "--file", "README.md", "--json"]);
    assert_eq!(c_rm, 2, "README.md should not match as a code file");
}

#[test]
fn test_file_recall_hook_does_not_bloat_budget_on_absolute_paths() {
    let t = T::new();
    note(
        &t.work,
        "projects/web/decisions/folio.md",
        "---\ntitle: web folio rule\ntags: [decision]\nas_of: 2026-12-13\n---\n\n\
         ## 2026-12-13 · from design\n\nAll money stored in satang.\n\n### อ่านที่ไหน\n- src/lib/folio.ts\n",
    );
    let payload = json!({
        "session_id": "sess-abs-1",
        "hook_event_name": "PostToolUse",
        "tool_input": {"file_path": "/Users/developer/appl/urganice-web/src/lib/folio.ts"}
    })
    .to_string();
    let (code, out) = t.jj(&["recall", "--hook-tool"]).stdin(&payload).go();
    assert_eq!(code, 0);
    assert!(out.contains("web folio rule"), "absolute path must recall note within default 800-token budget: {out}");
    assert!(out.contains("question=\\\"folio.ts\\\""), "hook query must use basename, not raw absolute path: {out}");
    assert!(!out.contains("<also_searched>"), "hook query must not trigger directory lexicon expansion: {out}");
}

#[test]
fn test_mcp_warm_cache_invalidates_after_add_and_rejects_bad_scope() {
    let t = T::new();
    note(
        &t.work,
        "notes/target.md",
        "---\ntitle: target note\nas_of: 2026-12-13\n---\n\nInitial content.\n",
    );
    t.committed();
    let got = t.mcp(
        &[
            call(1, "find", json!({"query": "target note"})),
            call(2, "add", json!({"note": "work:notes/target.md", "source": "test", "text": "Freshly appended zebra phrase.\n"})),
            call(3, "find", json!({"query": "zebra phrase"})),
            call(4, "find", json!({"query": "target", "in": "nosuch"})),
        ],
        &[],
    );
    assert_eq!(got.at(2)["result"]["isError"], json!(false), "{}", got.at(2));
    assert_eq!(got.at(3)["result"]["isError"], json!(false), "{}", got.at(3));
    let found_after = got.at(3)["result"]["content"][0]["text"].as_str().unwrap();
    assert!(found_after.contains("work:notes/target.md"), "warm MCP must see newly added note text: {found_after}");

    assert_eq!(got.at(4)["result"]["isError"], json!(true), "{}", got.at(4));
    assert!(
        got.at(4)["result"]["content"][0]["text"].as_str().unwrap().contains("--in takes a shelf"),
        "{}",
        got.at(4)
    );
}
