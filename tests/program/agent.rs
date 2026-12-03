//! jotjam as a Claude Code plugin: its parts, its prompt hook, its MCP tools and guide; the codes of any work; init.

use std::collections::HashSet;
use std::fs;
use std::time::Instant;

use serde_json::{json, Value};

use crate::fixture::*;
use crate::lint::terms;

#[test]
fn test_the_repo_is_a_claude_code_plugin_whose_parts_name_what_jotjam_has() {
    let t = T::new();
    let root = root();
    let plugin = parse(&read(&root.join(".claude-plugin/plugin.json")));
    let market = parse(&read(&root.join(".claude-plugin/marketplace.json")));
    assert_eq!(market["plugins"][0]["name"], plugin["name"]);
    let server = &plugin["mcpServers"]["jotjam"];
    assert_eq!(
        (server["command"].clone(), server["args"].clone()),
        (json!("${CLAUDE_PLUGIN_ROOT}/bin/jotjam"), json!(["mcp"]))
    );
    let hooks = parse(&read(&root.join("hooks/hooks.json")))["hooks"].clone();
    let listed_hooks = hooks["UserPromptSubmit"][0]["hooks"].as_array().unwrap();
    assert_eq!(listed_hooks.len(), 1, "{listed_hooks:?}");
    let hook = &listed_hooks[0];
    assert!(hook["command"].as_str().unwrap().ends_with("/bin/jotjam recall --hook"));
    assert!(hook["timeout"].as_f64().unwrap() <= 30.0);
    // the skill and the subagent only name commands jotjam has: those its own usage lists, each of which it takes
    let (code, usage) = t.run(&[]);
    assert_eq!(code, 64);
    let listed = splitlines(&usage).into_iter().filter(|line| line.starts_with("    jotjam ")).collect::<Vec<_>>().join("\n");
    let named = regex::Regex::new(r"\bjotjam ([a-z]+)").unwrap();
    let commands: HashSet<String> = named.captures_iter(&listed).map(|c| c[1].to_string()).collect();
    for command in ["find", "context", "add", "review", "mcp"] {
        assert!(commands.contains(command), "{commands:?}");
    }
    assert_eq!(t.run(&["nosuchcommand"]), (64, usage.clone()));
    let cited = regex::Regex::new(r"`jotjam ([a-z]+)").unwrap();
    for rel in ["skills/jotjam/SKILL.md", "agents/librarian.md", "agents/reviewer.md"] {
        let text = read(&root.join(rel));
        assert!(text.starts_with("---\nname: "), "{rel}");
        for command in cited.captures_iter(&text) {
            assert!(commands.contains(&command[1]), "{rel}: jotjam {}", &command[1]);
        }
    }
}

#[test]
fn test_the_common_lexicon_says_what_the_codes_of_any_work_are() {
    let t = T::new();
    t.git(&t.work, &["init", "-q"]);
    t.git(&t.work, &["add", "-A"]);
    t.git(&t.work, &["commit", "-q", "-m", "init"]);
    let text = "Exports are UTF-8, hashed with SHA-256, run E2E on EC2; fixes CVE-2024-3094.\n";
    // without the lexicon nothing says what they are
    let (code, _) = t.jj(&["add", "work:systems/orders/services/orders-api", "--source", "run 1"]).stdin(text).go();
    assert_eq!(code, 1);
    assert!(t.err().contains("says no meaning of UTF-8, SHA-256, E2E, EC2, CVE-2024-3094"), "{}", t.err());
    let on = [("JOTJAM_LEXICON", "")];
    let (code, _) = t.jj(&["add", "work:systems/orders/services/orders-api", "--source", "run 1"]).stdin(text).env(&on).go();
    assert_eq!(code, 0, "{}", t.err());
    // a code of this work alone is still asked for; a shelf's own meaning comes before the lexicon's
    let (code, _) =
        t.jj(&["add", "work:systems/orders/services/orders-api", "--source", "run 2"]).stdin("Fails with X410R.\n").env(&on).go();
    assert_eq!(code, 1);
    assert!(t.err().contains("says no meaning of X410R"), "{}", t.err());
    t.jj(&["add", "work:glossary", "--source", "run 3"]).stdin("- E2E : the nightly suite of orders\n").env(&on).go();
    let (code, out) = t.jj(&["context", "--json", "orders api exports"]).env(&on).go(); // the note the codes are in now
    assert_eq!(code, 0, "{}", t.err());
    let terms = terms(&out);
    assert_eq!(
        (terms["E2E"]["definition"].clone(), terms["E2E"]["source"].clone()),
        (json!("the nightly suite of orders"), json!("work:glossary.md"))
    );
    assert_eq!((terms["EC2"]["source"].clone(), terms["EC2"]["holds_in"].clone()), (json!("common lexicon"), json!("")));
}

#[test]
fn test_a_prompt_hook_reads_the_index_as_it_is_when_the_shelves_take_too_long() {
    let t = T::alone(); // it measures how long a hook waits, and waits for what it left running behind
    note(&t.work, "cases/doc-id.md", "---\ntitle: doc id\nas_of: 2026-11-01\n---\n\ncustomerDocId is empty.\n");
    t.git(&t.work, &["init", "-q"]);
    t.git(&t.work, &["add", "-A"]);
    t.git(&t.work, &["commit", "-q", "-m", "init"]);
    let other_cache = ps(&t.base.join("cache-2"));
    let other: [(&str, &str); 1] = [("JOTJAM_CACHE", &other_cache)]; // a second index of the same shelves, for later
    for cache in [&[][..], &other[..]] {
        t.jj(&["find", "customerDocId"]).env(cache).go(); // the index is built
    }
    note(&t.work, "cases/maker.md", "---\ntitle: maker\nas_of: 2026-11-02\n---\n\nmakerRefId is wrong.\n");
    // the shelves take too long: a `git` first on the jotjam's PATH that does not answer while `hold` is there,
    // and notes what it is asked
    let (hold, asked, tools) = (t.base.join("hold"), t.base.join("asked"), t.base.join("tools"));
    note(
        &tools,
        "git",
        &format!(
            "#!/bin/sh\necho \"$*\" >> \"{}\"\nwhile [ -e \"{}\" ]; do sleep 0.05; done\nexec \"{}\" \"$@\"\n",
            ps(&asked),
            ps(&hold),
            ps(&which("git"))
        ),
    );
    chmod(&tools.join("git"), 0o755);
    let path = format!("{}:{}", ps(&tools), std::env::var("PATH").unwrap());
    let ask = |session: &str, prompt: &str, env: &[(&str, &str)]| -> (i32, String) {
        let mut all = vec![("PATH", path.as_str())];
        all.extend_from_slice(env);
        t.jj(&["recall", "--hook"]).env(&all).stdin(&json!({"session_id": session, "prompt": prompt}).to_string()).go()
    };
    let has_maker = || t.db("select count(*) from note where rel = 'cases/maker.md'", &[]) == json!([[1]]);
    fs::write(&hold, "").unwrap();
    let held = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        // no time to check the shelves: what the index has is recalled, the new note is not, the prompt goes on
        let (code, out) = ask("s1", "customerDocId", &[("JOTJAM_HOOK_SYNC", "0")]);
        assert_eq!(code, 0);
        assert!(out.contains("cases/doc-id.md"), "{out}");
        assert!(t.err().contains("not checked in time"), "{}", t.err());
        assert_eq!(ask("s2", "makerRefId", &[("JOTJAM_HOOK_SYNC", "0")]), pair(0, ""));
        // some time, and a git that takes longer: it is not waited for past that time
        let started = Instant::now();
        let (code, out) = ask("s1", "customerDocId", &[("JOTJAM_HOOK_SYNC", "0.5"), other[0]]);
        assert_eq!(code, 0);
        assert!(out.contains("cases/doc-id.md"), "{out}");
        assert!(t.err().contains("not checked in time"), "{}", t.err());
        let took = started.elapsed().as_secs_f64();
        assert!((0.5..10.0).contains(&took), "{took}");
        assert!(!has_maker());
    }));
    fs::remove_file(&hold).unwrap(); // the shelves answer again
    if let Err(failed) = held {
        std::panic::resume_unwind(failed);
    }
    // a jotjam was left running behind each time, to bring the index in step for the next prompt, by git alone:
    // it asked git what changed (a check of every file does not)
    t.left_behind();
    assert!(has_maker());
    let status = regex::Regex::new(&format!(r"(?m)^-C {} status ", regex::escape(&ps(&t.work)))).unwrap();
    assert!(status.is_match(&read(&asked)), "{}", read(&asked));
    let (code, out) = t.run(&["index", "--quick"]);
    assert_eq!(code, 0, "{}", t.err());
    let quick = (out, t.err());
    let said = ask("s3", "makerRefId", &[("JOTJAM_HOOK_SYNC", "0")]).1;
    let hook_err = t.err();
    t.left_behind(); // no jotjam left behind to outlive the test
    let found = t.run(&["find", "makerRefId"]);
    assert!(said.contains("cases/maker.md"), "index --quick: {quick:?}; hook: {hook_err:?}; find: {found:?}");
    // with time, the hook checks the shelves itself
    note(&t.work, "cases/third.md", "---\ntitle: third\nas_of: 2026-11-03\n---\n\nthirdRefId is odd.\n");
    assert!(ask("s4", "thirdRefId", &[]).1.contains("cases/third.md"));
}

#[test]
fn test_jotjam_serves_its_mcp_tools_and_guide() {
    let t = T::new();
    // what `jotjam mcp` tells an agent is what src/mcp_tools.json holds: the guide, each tool as written, the answer
    // of a tool that found nothing; in each version of the protocol it speaks
    let spec = parse(&read(&root().join("src").join("mcp_tools.json")));

    let hello = |mid: Value, version: &Value| -> Value {
        json!({"jsonrpc": "2.0", "id": mid, "method": "initialize",
               "params": {"protocolVersion": version, "capabilities": {}}})
    };

    let listing = json!({"jsonrpc": "2.0", "id": "tools", "method": "tools/list"});
    let versions = spec["versions"].as_array().unwrap();
    let mut messages: Vec<Value> = versions.iter().enumerate().map(|(k, version)| hello(json!(k), version)).collect();
    messages.extend([
        hello(json!("new"), &json!("2999-01-01")),
        listing.clone(),
        call("recent", "recent", json!({"days": 1})),
        call("terms", "terms", json!({})),
        call("related", "related", json!({"note": "work:ways-of-working/teams-ask-kinds"})),
        call("dict", "dict", json!({"word": "zebrafish"})),
        call("pending", "pending", json!({})),
    ]);
    let got = t.mcp(&messages, &[]);
    for (k, version) in versions.iter().enumerate() {
        assert_eq!(&got.at(k)["result"]["protocolVersion"], version);
        assert_eq!(got.at(k)["result"]["instructions"], spec["guide"]);
    }
    assert_eq!(got.at("new")["result"]["protocolVersion"], versions[0]); // one it has not: its newest
    assert_eq!(got.at("tools")["result"]["tools"], spec["tools"]);
    for (tool, said) in spec["empty"].as_object().unwrap() {
        let answer = &got.at(tool.as_str())["result"];
        assert_eq!((answer["isError"].clone(), answer["content"][0]["text"].clone()), (json!(false), said.clone()), "{tool}");
    }
    // JOTJAM_MCP_WRITE=off: the tools that write are not offered, and not served when called all the same
    let got = t.mcp(
        &[
            hello(json!(1), &versions[0]),
            listing,
            call("add", "add", json!({"note": "work:index", "source": "r", "text": "x"})),
        ],
        &[("JOTJAM_MCP_WRITE", "off")],
    );
    assert_eq!(got.at(1)["result"]["instructions"], spec["guide"]);
    let offered: Vec<Value> =
        spec["tools"].as_array().unwrap().iter().filter(|t| !["add", "review"].contains(&t["name"].as_str().unwrap())).cloned().collect();
    assert_eq!(got.at("tools")["result"]["tools"], Value::Array(offered));
    assert!(truthy(&got.at("add")["result"]["isError"]));
    assert!(!read(&t.work.join("index.md")).contains("from r"));
}

#[test]
fn test_init_makes_an_empty_registered_shelf_for_the_owner_only() {
    let t = T::new();
    let team_x = ps(&t.base.join("team-x"));
    assert_eq!(t.jj(&["init", "team-x", &team_x]).tty().env(&[("CLAUDECODE", "1")]).go().0, 1);
    write(&t.registry, read(&t.registry).trim_end_matches('\n'));
    let (code, _) = t.jj(&["init", "team-x", &team_x]).tty().go();
    assert_eq!(code, 0);
    assert_eq!(t.shelf_names().last().unwrap(), "team-x");
    assert!(t.shelf_names().contains(&"personal".to_string()));
    assert!(t.shelf_names().contains(&"team-x".to_string()));
    assert!(t.base.join("team-x/.git").is_dir());
    assert!(read(&t.base.join("team-x/glossary.md")).contains("tags: [glossary]"));
    assert!(read(&t.base.join("team-x/.gitignore")).contains(".DS_Store"));
    assert!(!read(&t.base.join("team-x/.gitignore")).contains("_reviews")); // the verdicts are committed
    assert_eq!(t.jj(&["init", "team-x", &ps(&t.base.join("other"))]).tty().go().0, 1);
    assert_eq!(t.jj(&["init", "Bad Name", &ps(&t.base.join("bad"))]).tty().go().0, 64);
}
