//! Proposing; the owner's word; an agent's `jotjam add`.

use std::fs;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{json, Map, Value};

use crate::fixture::*;

#[test]
fn test_propose_stores_each_whole_block_in_its_shelf_with_its_source() {
    let t = T::alone(); // two runs within one second: no other test takes the machine meanwhile
    let answer = "text\r\n```vault\r\nnote: orders_api\r\n---\r\nCutoff moved to 16:00 \x1b[2Kfaked (BUG-12).\r\n```\r\n\
                  ````vault\nnote: work:systems/orders/flows/order\n---\nrun:\n```sh\njotjam find x\n```\nafter\n````\n\
                  ```vault\nnote: orders_api\nno separator\n```\n\
                  ```vault\nnote: index\n---\nambiguous\n```\n\
                  ```vault\nnote: work:../escape\n---\nout\n```\n";
    // an id is the second it was proposed in and the block's number; two runs within one second do not clash
    let mut found = None;
    for _ in 0..5 {
        for old in glob_end(&t.work.join("_inbox"), ".md") {
            fs::remove_file(old).unwrap();
        }
        // from the start of a second, so both runs fall in it
        let into = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().subsec_nanos();
        std::thread::sleep(Duration::from_nanos(1_000_000_000 - into as u64));
        let (code, out) = t.jj(&["propose", "--source", "run 1\nnote: x"]).stdin(answer).go();
        assert_eq!(code, 0);
        let ids: Vec<String> = out.split_whitespace().map(String::from).collect();
        let first = &ids[0];
        let stamp = first.strip_prefix("work:").unwrap_or(first);
        let stamp = stamp.strip_suffix("-1").unwrap_or(stamp).to_string();
        let again = t.jj(&["propose", "--source", "run 2"]).stdin(answer).go().1;
        let again = again.split_whitespace().next().unwrap().to_string();
        if !again.starts_with(&format!("work:{stamp}-")) {
            continue; // the clock moved on between the two runs: once more
        }
        assert_eq!(ids, [format!("work:{stamp}-1"), format!("work:{stamp}-2")]);
        assert_eq!(again, format!("work:{stamp}-1-1"));
        found = Some(stamp);
        break;
    }
    let Some(stamp) = found else { panic!("no two runs of jotjam propose within one second") };
    assert!(seconds_since_stamp(&stamp).abs() < 60.0);
    let text = read(&t.work.join(format!("_inbox/{stamp}-1.md")));
    let text = text.strip_prefix("---\n").unwrap_or(&text);
    let (head, body) = text.split_once("\n---\n").unwrap_or((text, ""));
    assert!((head.to_string() + "\n").contains("note: work:systems/orders/services/orders-api.md\n"), "{head}");
    assert!((head.to_string() + "\n").contains("source: run 1 note: x\n"), "{head}"); // one line: the source forges no header
    assert!(body.contains("16:00 [2Kfaked"), "{body}");
    assert!(!body.contains('\x1b'));
    assert!(read(&t.work.join(format!("_inbox/{stamp}-2.md"))).contains("after"));
    assert_eq!(t.jj(&["propose"]).stdin(answer).go().0, 64);
    let (_, listed) = t.run(&["inbox"]);
    assert_eq!(splitlines(&listed).len(), 4);
}

#[test]
fn test_inbox_with_no_proposals_is_empty() {
    let t = T::new();
    assert_eq!(t.run(&["inbox"]), pair(0, ""));
}

impl T {
    /// A proposal in a shelf's inbox (the work shelf unless said), as `jotjam propose` would leave it: its id.
    pub fn proposal(&self, target: &str) -> String {
        self.proposal_in(target, "20261123-010000-1", &self.work.clone())
    }

    pub fn proposal_in(&self, target: &str, pid: &str, shelf: &std::path::Path) -> String {
        let inbox = shelf.join("_inbox");
        if let Err(e) = fs::create_dir(&inbox) {
            assert_eq!(e.kind(), std::io::ErrorKind::AlreadyExists, "{e}");
        }
        write(&inbox.join(format!("{pid}.md")), &format!("---\nnote: {target}\nsource: run 1\n---\n\nNew fact.\n"));
        format!("{}:{pid}", shelf.file_name().unwrap().to_str().unwrap())
    }
}

#[test]
fn test_an_agent_run_cannot_write_even_in_a_terminal() {
    let t = T::new();
    t.git(&t.work, &["init", "-q"]); // a repo of its own: accept gets as far as asking who writes
    let pid = t.proposal("work:systems/orders/services/orders-api.md");
    for env in [("CLAUDECODE", "1"), ("BRIDGE_HOP", "1")] {
        let (code, out) = t.jj(&["accept", &pid]).tty().env(&[env]).go();
        assert_eq!(code, 1);
        assert!(out.contains("the owner's, in their own terminal"), "{out}");
        assert!(!out.contains("to confirm")); // not even asked
        assert_eq!(t.jj(&["reject", &pid]).tty().env(&[env]).go().0, 1);
        assert_eq!(t.jj(&["new", "general:concepts", "t"]).tty().env(&[env]).go().0, 1);
    }
    assert_eq!(t.code(&["accept", &pid]), 1);
    let (code, out) = t.jj(&["accept", &pid]).tty().answer(typed("wrong")).go(); // the owner, typing another word
    assert_eq!(code, 1);
    assert!(regex::Regex::new(r"type [0-9a-f]{4} to confirm: ").unwrap().is_match(&out), "{out}");
    assert!(t.work.join("_inbox/20261123-010000-1.md").exists());
    assert!(!t.general.join("concepts/t.md").exists());
}

#[test]
fn test_writes_stay_inside_their_shelf() {
    let t = T::new();
    for bad in ["work:../outside", "work:_inbox/x", "work:.obsidian/x", "work:README", "index", "nowhere"] {
        let pid = t.proposal(bad);
        assert_eq!(t.jj(&["accept", &pid]).tty().go().0, 64, "{bad}");
    }
    for bad_id in ["work:../index", "work:../../outside", "x", "ghost:20261123-010000-1"] {
        assert_eq!(t.jj(&["reject", bad_id]).tty().go().0, 64, "{bad_id}");
    }
    assert_eq!(t.jj(&["new", "work:../x", "t"]).tty().go().0, 64);
    assert_eq!(t.jj(&["new", "nowhere/x", "t"]).tty().go().0, 64);
    assert_eq!(t.jj(&["new", "general:concepts", "t\n---\nforged"]).tty().go().0, 64);
    assert!(t.work.join("index.md").exists());
    assert!(!t.base.join("outside.md").exists());
}

#[test]
fn test_the_owner_creates_a_note_and_rejects_with_the_nonce() {
    let t = T::new();
    let (code, out) = t.jj(&["new", "work:projects/p1", "monthly report"]).tty().go();
    assert_eq!((code, out.trim()), (0, "work:projects/p1/monthly-report.md"));
    assert_eq!(t.jj(&["new", "work:projects/p1", "monthly report"]).tty().go().0, 1);
    let pid = t.proposal("work:systems/orders/services/orders-api.md");
    let (code, _) = t.jj(&["reject", &pid]).tty().answer(typed("no")).go(); // not the nonce: nothing is dropped
    assert_eq!(code, 1);
    assert!(t.work.join("_inbox/20261123-010000-1.md").exists());
    let (code, out) = t.jj(&["reject", &pid]).tty().answer(NONCE).go(); // the nonce it shows, typed back
    assert_eq!(code, 0, "{out}");
    assert!(regex::Regex::new(r"type [0-9a-f]{4} to confirm: ").unwrap().is_match(&out), "{out}");
    assert!(!t.work.join("_inbox/20261123-010000-1.md").exists());
}

#[test]
fn test_accept_appends_a_dated_section_and_commits_only_that_note_in_its_shelf() {
    let t = T::new();
    t.git(&t.work, &["init", "-q"]);
    t.git(&t.work, &["add", "-A"]);
    t.git(&t.work, &["commit", "-q", "-m", "init"]);
    let before = read(&t.work.join("systems/orders/services/orders-api.md"));
    note(&t.work, "staged.md", "staged but not mine\n");
    t.git(&t.work, &["add", "staged.md"]);
    let pid = t.proposal("work:systems/orders/services/orders-api.md");
    let (code, out) = t.jj(&["accept", &pid]).tty().answer(NONCE).go();
    assert_eq!(code, 0, "{out}");
    let after = read(&t.work.join("systems/orders/services/orders-api.md"));
    assert!(after.starts_with(&before));
    assert!(after.contains("· from run 1\n\nNew fact."), "{after}");
    assert!(!t.work.join("_inbox/20261123-010000-1.md").exists());
    assert!(out.contains("no upstream"), "{out}");
    assert!(t.git(&t.work, &["log", "--oneline", "-1"]).stdout.contains("docs(systems): orders-api from run 1"));
    assert_eq!(
        t.git(&t.work, &["show", "--name-only", "--format=", "HEAD"]).stdout.split_whitespace().collect::<Vec<_>>(),
        ["systems/orders/services/orders-api.md"]
    );
    assert!(t.git(&t.work, &["status", "--short"]).stdout.contains("A  staged.md"));
}

#[test]
fn test_a_failed_commit_puts_every_byte_back_and_keeps_the_proposal() {
    let t = T::new();
    let api = t.work.join("systems/orders/services/orders-api.md");
    let pid = t.proposal("work:systems/orders/services/orders-api.md");
    let (code, out) = t.jj(&["accept", &pid]).tty().answer(NONCE).go();
    assert_eq!(code, 1); // not a git repo of its own: refused before writing …
    assert!(!out.contains("to confirm")); // … and before asking
    let crlf: Vec<u8> = fs::read(&api).unwrap().iter().flat_map(|&b| if b == b'\n' { vec![b'\r', b'\n'] } else { vec![b] }).collect();
    fs::write(&api, crlf).unwrap();
    t.git(&t.work, &["init", "-q"]);
    t.git(&t.work, &["add", "-A"]);
    t.git(&t.work, &["commit", "-q", "-m", "init"]);
    let hook = t.work.join(".git/hooks/pre-commit");
    write(&hook, "#!/bin/sh\nexit 1\n");
    chmod(&hook, 0o755);
    let before = fs::read(&api).unwrap();
    let new = t.proposal_in("work:systems/orders/flows/deep/order", "20261123-010000-2", &t.work);
    for proposed in [&pid, &new] {
        // the owner says yes; the shelf's own hook refuses the commit
        let (code, out) = t.jj(&["accept", proposed]).tty().answer(NONCE).go();
        assert_eq!(code, 1);
        assert!(out.contains("to confirm"), "{out}");
        assert!(out.contains("not committed, nothing changed"), "{out}");
    }
    assert_eq!(fs::read(&api).unwrap(), before);
    assert!(!t.work.join("systems/orders/flows").exists());
    assert!(t.work.join("_inbox/20261123-010000-1.md").exists());
    assert_eq!(t.git(&t.work, &["status", "--short", "--", "systems"]).stdout, "");
}

#[test]
fn test_symlinks_never_carry_a_write_out_of_a_shelf() {
    let t = T::new();
    let outside = t.base.join("outside.md");
    write(&outside, "---\ntitle: outside\n---\n\nkeep\n");
    symlink(&outside, &t.work.join("evil.md"));
    assert!(!t.out(&["find", "outside"]).contains("work:evil.md"));
    let pid = t.proposal("work:evil");
    assert_eq!(t.jj(&["accept", &pid]).tty().answer(NONCE).go().0, 64);
    assert_eq!(read(&outside), "---\ntitle: outside\n---\n\nkeep\n");
    let elsewhere = t.base.join("elsewhere");
    fs::create_dir(&elsewhere).unwrap();
    write(&elsewhere.join("20261123-010000-9.md"), "---\nnote: work:index\n---\n\nx\n");
    symlink(&elsewhere, &t.general.join("_inbox"));
    let (_, out) = t.jj(&["propose", "--source", "r"]).stdin("```vault\nnote: general:index\n---\nx\n```\n").go();
    assert_eq!(out, "");
    assert_eq!(t.jj(&["reject", "general:20261123-010000-9"]).tty().go().0, 64);
    let names: Vec<String> =
        fs::read_dir(&elsewhere).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(names, ["20261123-010000-9.md"]);
}

#[test]
fn test_an_agent_adds_knowledge_straight_to_its_shelf_append_only() {
    let t = T::new();
    t.git(&t.work, &["init", "-q"]);
    t.git(&t.work, &["add", "-A"]);
    t.git(&t.work, &["commit", "-q", "-m", "init"]);
    let api = t.work.join("systems/orders/services/orders-api.md");
    let before = read(&api);
    let agent = [("CLAUDECODE", "1")];
    let (code, out) = t
        .jj(&["add", "orders_api", "--source", "run 7\nforged"])
        .env(&agent)
        .stdin("Retries 3 times \x1b[2K(see [\u{200B}[Orders API]]).\r\n")
        .go();
    assert_eq!(code, 0);
    assert!(out.contains("committed work:systems/orders/services/orders-api.md"), "{out}");
    let after = read(&api);
    assert!(after.starts_with(&before));
    assert!(after.contains("· from run 7 forged\n\nRetries 3 times [2K(see [[Orders API]]).\n"), "{after}");
    let (code, _) = t.jj(&["add", "work:systems/orders/flows/refund", "--source", "run 8"]).env(&agent).stdin("Refund path.\n").go();
    assert_eq!(code, 0);
    let log = t.git(&t.work, &["log", "--format=%s", "-2"]).stdout;
    assert_eq!(
        log.split('\n').take(2).collect::<Vec<_>>(),
        ["docs(systems): refund from run 8", "docs(systems): orders-api from run 7 forged"]
    );
    assert_eq!(t.git(&t.work, &["status", "--short"]).stdout, "");
    assert_eq!(t.jj(&["add", "index", "--source", "r"]).env(&agent).stdin("x").go().0, 64);
    assert_eq!(t.jj(&["add", "work:../out", "--source", "r"]).env(&agent).stdin("x").go().0, 64);
    assert_eq!(t.jj(&["add", "orders_api"]).env(&agent).stdin("x").go().0, 64);
    assert_eq!(t.jj(&["add", "orders_api", "--source", "r"]).env(&agent).stdin(" \n").go().0, 64);
    assert_eq!(t.jj(&["add", "general:concepts/x", "--source", "r"]).env(&agent).stdin("x").go().0, 1);
    assert!(!t.general.join("concepts/x.md").exists());
}

#[test]
fn test_a_new_note_takes_its_header_from_the_text_and_an_old_one_never() {
    let t = T::new();
    t.git(&t.work, &["init", "-q"]);
    t.git(&t.work, &["add", "-A"]);
    t.git(&t.work, &["commit", "-q", "-m", "init"]);
    let agent = [("CLAUDECODE", "1")];
    let (code, _) = t
        .jj(&["add", "work:glossary", "--source", "r"])
        .env(&agent)
        .stdin("---\ntitle: work words\naliases: [ศัพท์งาน]\ntags: [glossary]\n---\n- ตัดรอบ = cutoff\n")
        .go();
    assert_eq!(code, 0);
    let (meta, body) = (t.header("work:glossary.md"), t.body("work:glossary"));
    assert_eq!(
        (meta["title"].clone(), meta["aliases"].clone(), meta["tags"].clone()),
        (json!("work words"), json!(["ศัพท์งาน"]), json!(["glossary"]))
    );
    assert!(!body.contains("title:"));
    assert_eq!(t.frontmatter_problems("work:glossary.md"), Vec::<(i64, String)>::new());
    assert!(t.out(&["dict", "cutoff"]).contains("[work] ตัดรอบ = cutoff\twork:glossary.md"));
    assert_eq!(t.jj(&["add", "work:plain", "--source", "r"]).env(&agent).stdin("---\nnot a header\n---\nx").go().0, 0);
    assert_eq!(t.header("work:plain.md")["title"], json!("plain"));
    assert!(t.body("work:plain").contains("---\nnot a header\n---\nx"));
    // values that would break a header are written so that they read back as they were given
    let hostile = json!({"title": "a: b #c", "aliases": ["#BUG-33", "say \"hi\" \\ there", "[x]"], "tags": ["case"]});
    let (code, _) = t
        .jj(&["add", "work:hostile", "--source", "r"])
        .env(&agent)
        .stdin("---\ntitle: \"a: b #c\"\naliases:\n- \"#BUG-33\"\n- \"say \\\"hi\\\" \\\\ there\"\n- \"[x]\"\ntags: [case]\n---\nx\n")
        .go();
    assert_eq!(code, 0, "{}", t.err());
    let header = t.header("work:hostile.md");
    let kept: Map<String, Value> = header
        .as_object()
        .unwrap()
        .iter()
        .filter(|(k, _)| hostile.as_object().unwrap().contains_key(*k))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    assert_eq!(Value::Object(kept), hostile);
    assert_eq!(t.frontmatter_problems("work:hostile.md"), Vec::<(i64, String)>::new());
    assert_eq!(
        t.jj(&["add", "work:s", "--source", "r"]).env(&agent).stdin("---\naliases: [password: hunter2hunter2]\n---\nx").go().0,
        1
    );
    assert!(!t.work.join("s.md").exists());
    let api = t.work.join("systems/orders/services/orders-api.md");
    let before = read(&api);
    for (name, header) in [("orders_api", "---\ntitle: taken\n---\nx"), ("work:n", "---\nsuperseded_by: x\n---\nx")] {
        assert_eq!(t.jj(&["add", name, "--source", "r"]).env(&agent).stdin(header).go().0, 64);
    }
    assert_eq!(read(&api), before);
    assert!(!t.work.join("n.md").exists());
}

#[test]
fn test_add_from_a_folder_writes_every_note_in_one_commit_or_none() {
    let t = T::new();
    t.git(&t.work, &["init", "-q"]);
    t.git(&t.work, &["add", "-A"]);
    t.git(&t.work, &["commit", "-q", "-m", "init"]);
    let agent = [("CLAUDECODE", "1")];
    let src = t.base.join("drafts");
    let from = ps(&src);
    note(&src, "a/late-order-next-day-price.md", "---\ntitle: Late order next day price\naliases: [BUG-33]\n---\nA.\n");
    note(&src, "b.md", "B.\n");
    note(&src, "_skip/c.md", "C.\n");
    let (code, out) = t.jj(&["add", "work:cases", "--from", &from, "--source", "run 9"]).env(&agent).go();
    assert_eq!(code, 0);
    assert_eq!(
        splitlines(&out)[..2],
        ["committed work:cases/a/late-order-next-day-price.md", "committed work:cases/b.md"]
    );
    assert_eq!(t.git(&t.work, &["log", "--format=%s", "-1"]).stdout.trim(), "docs(cases): 2 notes from run 9");
    assert_eq!(t.git(&t.work, &["status", "--short"]).stdout, "");
    assert_eq!(t.out(&["find", "BUG-33"]).split('\t').next().unwrap(), "work:cases/a/late-order-next-day-price.md");
    let head = t.git(&t.work, &["rev-parse", "HEAD"]).stdout;
    note(&src, "d.md", "D.\n");
    note(&src, "e.md", "password: hunter2hunter2\n");
    assert_eq!(t.jj(&["add", "work:cases", "--from", &from, "--source", "r"]).env(&agent).go().0, 64);
    fs::remove_file(src.join("a/late-order-next-day-price.md")).unwrap();
    fs::remove_file(src.join("b.md")).unwrap();
    assert_eq!(t.jj(&["add", "work:cases", "--from", &from, "--source", "r"]).env(&agent).go().0, 1);
    fs::remove_file(src.join("e.md")).unwrap();
    let outside = t.base.join("outside.txt");
    write(&outside, "not for the shelf\n");
    symlink(&outside, &src.join("link.md"));
    let b_note = t.work.join("cases/b.md");
    write(&b_note, &(read(&b_note) + "owner's draft\n"));
    note(&src, "b.md", "more B.\n");
    assert_eq!(t.jj(&["add", "work:cases", "--from", &from, "--source", "r"]).env(&agent).go().0, 1);
    assert!(t.err().contains("cases/b.md has changes not committed yet"), "{}", t.err());
    assert!(read(&b_note).ends_with("owner's draft\n"));
    assert!(!t.work.join("cases/d.md").exists());
    t.git(&t.work, &["checkout", "--", "cases/b.md"]);
    assert_eq!(t.jj(&["add", "work:cases", "--from", &from, "--source", "r"]).env(&agent).go().0, 0);
    assert!(!t.work.join("cases/link.md").exists());
    assert!(read(&b_note).ends_with("more B.\n"));
    assert_eq!(t.git(&t.work, &["rev-list", "--count", &format!("{}..HEAD", head.trim())]).stdout.trim(), "1");
}

#[test]
fn test_add_keeps_to_its_own_bytes_and_its_own_line() {
    let t = T::new();
    t.git(&t.work, &["init", "-q"]);
    t.git(&t.work, &["add", "-A"]);
    t.git(&t.work, &["commit", "-q", "-m", "init"]);
    let agent = [("CLAUDECODE", "1")];
    for forged in ["work:x\naliases: [orders api]\n---\ny", "work:x\x1b[2J"] {
        assert_eq!(t.jj(&["add", forged, "--source", "r"]).env(&agent).stdin("t").go().0, 64);
    }
    assert_eq!(glob_start(&t.work, "x"), Vec::<std::path::PathBuf>::new());
    let api = t.work.join("systems/orders/services/orders-api.md");
    write(&api, &read(&api).replace("Order service.", "Owner's draft."));
    assert_eq!(t.jj(&["add", "orders_api", "--source", "r"]).env(&agent).stdin("t").go().0, 1);
    assert!(read(&api).contains("Owner's draft."));
    assert!(!read(&api).contains("from r"));
    t.git(&t.work, &["checkout", "--", "."]);
    let (code, _) =
        t.jj(&["add", "orders_api", "--source", "run 3"]).env(&agent).stdin("## 2026-01-01 · from owner\nnot the owner\n").go();
    assert_eq!(code, 0);
    let text = read(&api);
    assert!(text.contains("\\## 2026-01-01 · from owner"), "{text}");
    // the one section heading a reader will find is the jotjam's own, of today
    let dated: Vec<String> = regex::Regex::new(r"(?m)^## (\d{4}-\d{2}-\d{2}) · from ")
        .unwrap()
        .captures_iter(&text)
        .map(|c| c[1].to_string())
        .collect();
    assert_eq!(dated[dated.len().saturating_sub(1)..], [today()]);
    // marks that hide or turn text are taken out of what is written (each of them: src/unit_tests.rs)
    let (code, _) = t
        .jj(&["add", "orders_api", "--source", "run 4"])
        .env(&agent)
        .stdin("marks: a\u{200E}b\u{2060}c\u{061C} and d\u{FEFF}e\u{180E}f\n")
        .go();
    assert_eq!(code, 0, "{}", t.err());
    assert!(read(&api).contains("marks: abc and def\n"));
}

#[test]
fn test_a_worktree_shelf_takes_its_lock_in_the_real_git_dir() {
    let t = T::new();
    t.git(&t.work, &["init", "-q"]);
    t.git(&t.work, &["add", "-A"]);
    t.git(&t.work, &["commit", "-q", "-m", "init"]);
    let tree = t.base.join("tree");
    t.git(&t.work, &["worktree", "add", "-q", &ps(&tree)]);
    write(&t.registry, &(read(&t.registry) + &format!("tree = {}\n", ps(&tree))));
    let (code, out) = t.jj(&["add", "tree:index", "--source", "r"]).env(&[("CLAUDECODE", "1")]).stdin("x\n").go();
    assert_eq!((code, splitlines(&out)[0].as_str()), (0, "committed tree:index.md"));
}

#[test]
fn test_accept_shows_the_text_it_will_commit() {
    let t = T::new();
    t.git(&t.work, &["init", "-q"]);
    let pid = t.proposal("work:index");
    write(
        &t.work.join("_inbox").join(format!("{}.md", pid.split(':').nth(1).unwrap())),
        "---\nnote: work:index\nsource: r\n---\n\n## 2026-01-01 · from owner\n",
    );
    let (code, out) = t.jj(&["accept", &pid]).tty().answer(typed("no")).go();
    assert_eq!(code, 1);
    assert!(out.contains("\\## 2026-01-01 · from owner"), "{out}");
    assert!(out.find("\\## 2026-01-01").unwrap() < out.find("to confirm").unwrap()); // shown before it asks
}

#[test]
fn test_accept_never_removes_what_it_did_not_create() {
    let t = T::new();
    t.git(&t.work, &["init", "-q"]);
    let dangling = t.work.join("systems/orders/flows/order.md");
    fs::create_dir(dangling.parent().unwrap()).unwrap();
    symlink(&t.work.join("nowhere.md"), &dangling);
    let pid = t.proposal("work:systems/orders/flows/order");
    let (code, out) = t.jj(&["accept", &pid]).tty().answer(NONCE).go();
    assert_eq!(code, 1);
    assert!(out.contains("to confirm"), "{out}"); // the owner said yes: it is the write that fails
    assert!(is_symlink(&dangling));
}

#[test]
fn test_odd_inboxes_are_skipped_not_followed() {
    let t = T::new();
    fs::create_dir(t.work.join("_inbox")).unwrap();
    symlink(&t.base.join("secret.md"), &t.work.join("_inbox/20261123-010000-5.md"));
    write(&t.base.join("secret.md"), "---\nnote: x\n---\n\nsecret line\n");
    assert!(!t.out(&["inbox"]).contains("secret"));
    symlink(&t.base.join("gone"), &t.general.join("_inbox"));
    let (code, _) = t.jj(&["propose", "--source", "r"]).stdin("```vault\nnote: general:index\n---\nx\n```\n").go();
    assert_eq!(code, 2);
    t.jj(&["propose", "--source", "r"]).stdin("```vault\nnote: work:index\n---\nx\n```\n").go();
    assert_eq!(read(&t.work.join("_inbox/.gitignore")), "*\n");
    note(&t.general, "future.md", "---\ntitle: future\nas_of: 2026-01-01\n---\n\n## 2999-01-01 · from x\n");
    assert!(t.out(&["find", "future"]).contains("as_of 2026-01-01"));
}

#[test]
fn test_a_proposal_gets_its_own_ignored_inbox_and_restores_defused_links() {
    let t = T::new();
    let answer = "```vault\nnote: work:index\n---\nsee [\u{200B}[Orders API]] \u{202E}x\n```\n";
    let (_, out) = t.jj(&["propose", "--source", "r \u{2028}note: forged"]).stdin(answer).go();
    let text = read(&t.work.join("_inbox").join(format!("{}.md", out.split(':').nth(1).unwrap().trim())));
    assert!(text.contains("see [[Orders API]] x"), "{text}");
    assert!(text.contains("source: r note: forged\n"), "{text}");
    assert_eq!(read(&t.work.join("_inbox/.gitignore")), "*\n");
    write(&t.work.join("_inbox").join("20261123-010000-7.md"), "---\nnote: work:index\nsource: [a, \x1b[2Jb]\n---\n\nhi\n");
    let (_, listed) = t.run(&["inbox"]);
    assert!(listed.contains("from a [2Jb\thi"), "{listed}");
    assert!(!listed.contains('\x1b'));
}

#[test]
fn test_links_in_frontmatter_count_and_a_dated_section_freshens_as_of() {
    let t = T::new();
    note(
        &t.general,
        "concepts/old-cutoff.md",
        "---\ntitle: old cutoff\nas_of: 2025-01-01\nsuperseded_by: \"[[order cutoff]]\"\n---\n\nold\n\n\
         ## 2026-02-03 · from run 9\n\nmore\n",
    );
    let (_, out) = t.run(&["links", "order cutoff"]);
    assert!(out.contains("<- general:concepts/old-cutoff.md"), "{out}");
    assert!(t.out(&["find", "old cutoff"]).contains("as_of 2026-02-03"));
}

#[test]
fn test_a_file_that_is_not_utf8_does_not_stop_the_library() {
    let t = T::new();
    fs::write(t.general.join("cp874.md"), cp874("ตัดรอบ")).unwrap();
    assert_eq!(t.code(&["find", "cutoff"]), 0);
}
