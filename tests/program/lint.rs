//! Lint; codes and what gives them a meaning; secrets; warnings an agent's `jotjam add` gives.

use std::collections::{BTreeSet, HashMap};
use std::fs;

use serde_json::{json, Value};

use crate::fixture::*;

fn row(where_: &str, kind: &str) -> Vec<String> {
    vec![where_.to_string(), kind.to_string()]
}

#[test]
fn test_a_clean_library_lints_clean_and_an_unwritten_link_is_no_problem() {
    let t = T::new();
    assert_eq!(t.lint(&[]), (0, vec![])); // [[DONE]] names a note nobody wrote: worth writing, not wrong
}

impl T {
    pub fn coded_case(&self) {
        note(
            &self.work,
            "projects/mf/cases/refresh.md",
            "---\ntitle: refresh status not found\n---\n\nA24 answered 404; X410R refused; see QC-162 and EC9997.\n\
             Asked by K1234567.\n\n- R12: sort the branch list\n\nNot codes: 2026-11-04T07, PT5M, sha 882597da2, \
             ORDER_SUBMITTED, P3.2, notes/QC-9.md, and a code fence:\n\n```\nX16R\n```\n",
        );
    }

    pub fn code_row(&self) -> String {
        let (_, out) = self.run(&["lint", "--in", "work"]);
        splitlines(&out)
            .iter()
            .find(|l| l.contains("\tcode\t"))
            .map(|l| l.split('\t').nth(2).unwrap().to_string())
            .unwrap_or_default()
    }
}

#[test]
fn test_lint_names_every_code_no_note_says_the_meaning_of_and_a_login_only_on_general() {
    let t = T::new();
    t.coded_case();
    let row = t.code_row();
    assert!(row.starts_with("says no meaning of A24, X410R, QC-162, EC9997 —"), "{row}");
    assert!(!row.contains("K1234567")); // a team's login is its own data on its own shelf
    note(&t.general, "people.md", "---\ntitle: people\n---\n\nAsked by K1234567.\n");
    let (_, out) = t.run(&["lint", "--in", "general"]);
    assert!(out.contains("K1234567 looks like a person's login"), "{out}");
    for not_a_code in ["R12", "2026", "PT5M", "882597da2", "ORDER_SUBMITTED", "P3", "QC-9", "X16R"] {
        let said = row.split(" —").next().unwrap().to_string() + ",";
        assert!(!said.contains(&format!("{not_a_code},")), "{not_a_code}");
    }
}

#[test]
fn test_a_glossary_a_family_line_and_a_codes_list_give_codes_their_meaning_where_the_glossary_holds() {
    let t = T::new();
    t.coded_case();
    note(
        &t.work,
        "projects/mf/glossary.md",
        "---\ntitle: mf glossary\n---\n\n\
         - X410R : orders the fund and debits the customer\n\
         - A24 = REFRESHORDERSTATUS : asks the branch host for the status of a recorded order\n\
         - QC-<n> : a defect in the tracker\n",
    );
    note(&t.work, "symptoms/refused.md", "---\ntitle: host refused the order\ncodes: [EC9997]\n---\n\nx\n");
    let row = t.code_row();
    assert_eq!(row, "");
    // the project's glossary holds in the project only: a system note using X410R still says nothing of it
    note(&t.work, "systems/gateway/index.md", "---\ntitle: gateway\n---\n\nX410R goes through here.\n");
    let (_, out) = t.run(&["lint", "--in", "work:systems"]);
    assert!(out.contains("says no meaning of X410R"), "{out}");
}

#[test]
fn test_add_refuses_a_code_with_no_meaning_and_takes_it_once_the_glossary_or_the_note_says_it() {
    let t = T::new();
    let env = [("CLAUDECODE", "1")];
    note(&t.work, "projects/mf/index.md", "---\ntitle: mf\n---\n\nthe project\n");
    t.git(&t.work, &["init", "-q"]);
    t.git(&t.work, &["add", "-A"]);
    t.git(&t.work, &["commit", "-q", "-m", "init"]);
    let (code, _) = t.jj(&["add", "work:projects/mf/index", "--source", "t"]).stdin("A24 failed again.\n").env(&env).go();
    assert_eq!(code, 1);
    assert!(t.err().contains("says no meaning of A24"), "{}", t.err());
    // a label the text sets itself is that note's own
    let (code, _) = t
        .jj(&["add", "work:projects/mf/index", "--source", "t"])
        .stdin("- A24: the second ask, sort by code\n\nA24 is done.\n")
        .env(&env)
        .go();
    assert_eq!(code, 0, "{}", t.err());
    // a glossary is where a code is defined: no meaning needed to write one, and then the code may be used
    assert_eq!(
        t.jj(&["add", "work:projects/mf/glossary", "--source", "t"])
            .stdin("- X410R : orders the fund and debits the customer\n")
            .env(&env)
            .go()
            .0,
        0
    );
    assert_eq!(
        t.jj(&["add", "work:projects/mf/index", "--source", "t"]).stdin("X410R refused.\n").env(&env).go().0,
        0,
        "{}",
        t.err()
    );
    // labels as specs write them: with a dash, a letter inside, or `X`=… in a line of abbreviations
    assert_eq!(
        t.jj(&["add", "work:projects/mf/index", "--source", "t"])
            .stdin("- D-C3: hold an unknown outcome\n\npaths: `SV2`=`T/signature/v2`, `FE`=`web/src`\n\nD-C3 and SV2 hold.\n")
            .env(&env)
            .go()
            .0,
        0,
        "{}",
        t.err()
    );
    // a new note is about the codes its own header lists
    assert_eq!(
        t.jj(&["add", "work:projects/mf/cases/e9", "--source", "t"])
            .stdin("---\ntitle: E9999 not found\ncodes: [E9999]\n---\n\nE9999 again.\n")
            .env(&env)
            .go()
            .0,
        0,
        "{}",
        t.err()
    );
}

/// {word: term} of the terms `jotjam context --json` gave.
pub fn terms(out: &str) -> HashMap<String, Value> {
    parse(out)["terms"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| (t["word"].as_str().unwrap().to_string(), t.clone()))
        .collect()
}

#[test]
fn test_context_says_what_the_codes_in_its_passages_mean() {
    let t = T::new();
    t.coded_case();
    note(&t.work, "projects/mf/glossary.md", "---\ntitle: mf glossary\n---\n\n- X410R : orders the fund and debits the customer\n");
    let (code, out) = t.run(&["context", "--json", "refresh status not found"]);
    assert_eq!(code, 0, "{}", t.err());
    let terms = terms(&out);
    assert_eq!(terms["X410R"]["definition"], json!("orders the fund and debits the customer"));
    assert_eq!(terms["X410R"]["source"], json!("work:projects/mf/glossary.md"));
    assert_eq!(terms["X410R"]["holds_in"], json!("work:projects/mf"));
    assert_eq!(terms["R12"]["definition"], json!("sort the branch list")); // the note's own label
    assert_eq!(terms["R12"]["holds_in"], json!("work:projects/mf/cases/refresh.md")); // that note only
    assert!(!terms.contains_key("A24")); // nothing says it: nothing made up
}

#[test]
fn test_the_glossary_wins_over_a_label_and_a_line_that_only_uses_a_code_sets_nothing() {
    let t = T::new();
    note(&t.work, "projects/mf/glossary.md", "---\ntitle: mf glossary\n---\n\n- A24 = REFRESHORDERSTATUS : records a sale\n");
    note(
        &t.work,
        "projects/mf/cases/sale.md",
        "---\ntitle: sale refused\n---\n\n- A24: asks for a status\n\n\
         B12: failed again with 404\nC12 (404) and D12 (again) and E12. done; F12 = 404 again\n\n\
         Not codes: masked XXXX1234, id A3F9C2D1-77B0-4C1A; ที่X410Rตอบ and E0000001 are.\n",
    );
    let (code, out) = t.run(&["context", "--json", "sale refused"]);
    assert_eq!(code, 0, "{}", t.err());
    let terms = terms(&out);
    assert_eq!(
        (terms["A24"]["definition"].clone(), terms["A24"]["source"].clone(), terms["A24"]["holds_in"].clone()),
        (json!("records a sale"), json!("work:projects/mf/glossary.md"), json!("work:projects/mf"))
    );
    let row = t.code_row();
    assert!(row.starts_with("says no meaning of B12, C12, D12, E12, F12, X410R, E0000001 —"), "{row}");
    for not_a_code in ["XXXX1234", "A3F9C2D1"] {
        assert!(!row.contains(not_a_code), "{not_a_code}");
    }
}

#[test]
fn test_lint_finds_what_would_mislead_a_reader() {
    let t = T::new();
    note(
        &t.work,
        "systems/billing/index.md",
        "---\ntitle: billing\naliases: [orders api]\nas_of: 2026-13-01\nowner:\n  team: BE\n\
         no colon here\n---\n\nsee [[orders api]] and [[general:order cutoff]]\n\n## 2999-01-01 · from x\n",
    );
    note(
        &t.general,
        "concepts/old.md",
        "---\ntitle: old\nsuperseded_by: \"[[newer cutoff]]\"\n---\n\nDB_PASSWORD=hunter22 \u{202E}x\n",
    );
    note(&t.general, "open.md", "---\ntitle: open\n\nnever closed\n");
    fs::write(t.personal.join("cp874.md"), cp874("ตัดรอบ")).unwrap();
    let (code, found) = t.lint(&[]);
    assert_eq!(code, 1);
    let mut expected = vec![
        row("work:systems/billing/index.md:6", "frontmatter"), // nested YAML
        row("work:systems/billing/index.md:7", "frontmatter"), // not key: value
        row("work:systems/billing/index.md", "as_of"),         // 2026-13-01 is no date
        row("work:systems/billing/index.md", "as_of"),         // a section from 2999
        row("work:systems/billing/index.md", "link"),          // [[orders api]] now means two notes
        row("work:systems/billing/index.md", "name"),          // orders api is an alias of orders-api
        row("work:systems/orders/services/orders-api.md", "name"),
        row("general:concepts/old.md", "superseded"),
        row("general:concepts/old.md:6", "secret"),
        row("general:concepts/old.md:6", "control"),
        row("general:open.md:1", "frontmatter"),
        row("personal:cp874.md", "encoding"),
    ];
    expected.sort();
    assert_eq!(found, expected);
    let (_, out) = t.run(&["lint"]);
    assert!(!out.contains("hunter22"));
    assert!(!out.contains('\u{202E}'));
    let wheres: BTreeSet<String> = t.lint(&["--in", "work:systems/billing"]).1.into_iter().map(|f| f[0].clone()).collect();
    assert_eq!(
        wheres,
        BTreeSet::from([
            "work:systems/billing/index.md".to_string(),
            "work:systems/billing/index.md:6".to_string(),
            "work:systems/billing/index.md:7".to_string()
        ])
    );
    assert_eq!(t.code(&["lint", "--in", "ghost"]), 64);
    assert_eq!(t.code(&["lint", "stray"]), 64);
}

#[test]
fn test_ordinary_prose_about_passwords_is_not_a_secret() {
    let t = T::new();
    let prose = [
        "password: Required",
        "รหัสผ่าน: ต้องเปลี่ยนทุก 90 วัน",
        "DB_PASSWORD=${DB_PASS}",
        "api_key: <redacted>",
        "secret: true",
        "https://example.com/a@b",
    ];
    let ghp = format!("ghp_{}", "a".repeat(36));
    let held = [
        "password: hunter2",
        "client_secret: 9f8e7d6c5b",
        "postgres://app:s3cr3t@db/x",
        "AKIAABCDEFGHIJKLMNOP",
        &ghp,
        "-----BEGIN OPENSSH PRIVATE KEY-----",
    ];
    // a line of each in a note of its own kind (a note's text starts on its line 5): lint names the lines
    note(&t.work, "prose.md", &format!("---\ntitle: prose\n---\n\n{}\n", prose.join("\n")));
    note(&t.work, "held.md", &format!("---\ntitle: held\n---\n\n{}\n", held.join("\n")));
    let mut secret: Vec<String> =
        t.lint(&["--in", "work"]).1.into_iter().filter(|r| r[1] == "secret").map(|r| r[0].clone()).collect();
    secret.sort();
    let mut expected: Vec<String> = (0..held.len()).map(|k| format!("work:held.md:{}", 5 + k)).collect();
    expected.sort();
    assert_eq!(secret, expected); // each once; no prose
}

#[test]
fn test_a_secret_is_never_proposed_nor_accepted() {
    let t = T::new();
    let answer = "```vault\nnote: work:index\n---\nlogin with password: hunter2\n```\n\
                  ```vault\nnote: work:index\n---\nfine\n```\n";
    let (code, out) = t.jj(&["propose", "--source", "r"]).stdin(answer).go();
    assert_eq!((code, out.split_whitespace().count()), (0, 1));
    let inbox: String = glob_end(&t.work.join("_inbox"), ".md").iter().map(|p| read(p)).collect();
    assert!(!inbox.contains("hunter2"));
    t.git(&t.work, &["init", "-q"]);
    let pid = t.proposal("work:index");
    write(&t.work.join("_inbox/20261123-010000-1.md"), "---\nnote: work:index\nsource: hand\n---\n\nAKIAABCDEFGHIJKLMNOP\n");
    let (code, out) = t.jj(&["accept", &pid]).tty().answer(NONCE).go();
    assert_eq!(code, 1);
    assert!(!out.contains("to confirm"), "{out}"); // refused before the owner is asked
    assert!(!read(&t.work.join("index.md")).contains("AKIA"));
}

#[test]
fn test_accept_warns_of_an_ambiguous_link_before_the_owner_says_yes() {
    let t = T::new();
    t.git(&t.work, &["init", "-q"]);
    let pid = t.proposal("work:index");
    write(&t.work.join("_inbox/20261123-010000-1.md"), "---\nnote: work:index\nsource: r\n---\n\nsee [[orders api]]\n");
    note(&t.work, "systems/orders/index.md", "---\ntitle: orders\naliases: [orders api]\n---\n\nx\n");
    let (code, out) = t.jj(&["accept", &pid]).tty().answer(typed("no")).go();
    assert_eq!(code, 1);
    assert!(out.contains("[[orders api]] means 2 notes"), "{out}");
    assert!(out.find("means 2 notes").unwrap() < out.find("to confirm").unwrap());
}

#[test]
fn test_an_agent_cannot_add_a_secret_but_may_add_an_ambiguous_link_with_a_warning() {
    let t = T::new();
    t.git(&t.work, &["init", "-q"]);
    t.git(&t.work, &["add", "-A"]);
    t.git(&t.work, &["commit", "-q", "-m", "init"]);
    let agent = [("CLAUDECODE", "1")];
    let before = read(&t.work.join("index.md"));
    let (code, _) = t.jj(&["add", "work:index", "--source", "r"]).env(&agent).stdin("DB_PASSWORD=hunter22\n").go();
    assert_eq!(code, 1);
    assert!(t.err().contains("looks like a password or key"), "{}", t.err());
    assert!(!t.err().contains("hunter22"));
    assert_eq!(read(&t.work.join("index.md")), before);
    note(&t.work, "systems/orders/index.md", "---\ntitle: orders\naliases: [orders api]\n---\n\nx\n");
    t.git(&t.work, &["add", "-A"]);
    t.git(&t.work, &["commit", "-q", "-m", "orders"]);
    let (code, _) = t.jj(&["add", "work:index", "--source", "r"]).env(&agent).stdin("see [[orders api]]\n").go();
    assert_eq!(code, 0);
    assert!(t.err().contains("[[orders api]] means 2 notes"), "{}", t.err());
}

#[test]
fn test_add_warns_of_a_code_line_cite_that_names_no_symbol_or_no_commit_and_still_writes() {
    let t = T::new();
    let no_commit = "code line cites (OrderRetry.java:42) in a text that names no commit".to_string();
    let no_symbol = "1 code line cite (OrderRetry.java:42) with no symbol beside it".to_string();
    let mut said: Vec<(&str, Option<String>)> =
        vec![("Retries 3 times (OrderRetry.java:42).", Some(no_symbol.clone() + ", in a text that names no commit"))];
    for text in [
        "`OrderRetry#retry` OrderRetry.java:42 fails with 4001733.", // an error code
        "`OrderRetry#retry` OrderRetry.java:42 at origin/main",      // a branch alone
        "`OrderRetry#retry` OrderRetry.java:42, trace 0f9e8d7c6b5a49382716a5b4c3d2e1f0",
        "`OrderRetry#retry` OrderRetry.java:42, id 3f2a1b4c-9d8e-4f7a-b6c5-d4e3f2a1b0c9",
    ] {
        said.push((text, Some(no_commit.clone())));
    }
    for text in [
        "OrderRetry.java:42 at a1b2c3d4e",
        "`EC0095` OrderRetry.java:42 at a1b2c3d4e",
        "PR #45 touched OrderRetry.java:42 at a1b2c3d4e",
        "see OrderRetry.java and OrderRetry.java:42 at a1b2c3d4e",
    ] {
        // a constant, a code, an issue number or a file is no symbol
        said.push((text, Some(no_symbol.clone())));
    }
    for text in [
        "`OrderRetry#retry` (OrderRetry.java:42-50) at origin/main a1b2c3d4e",
        "`retry()` OrderRetry.java:42, read at 1a2b3c4",
        "`toOwners` X.java:215 at 9f8e7d6",
        "`PaymentService.requireSlotFree` PaymentService.java:88 at 9f8e7d6",
        "IIPController.java:608 validateTransaction at 9f8e7d6",
        "OrderRetry::retry Retry.kt:9 @ 9f8e7d6",
        "`retry.maxAttempts` application-sit.yaml:12 at 9f8e7d6",
        "Retries a failed order (OrderRetry#retry at origin/main); see the BRD § Retry, line 42",
    ] {
        said.push((text, None));
    }
    // each text is a file of one `jotjam add --from`: the warning of each names its file
    note(&t.work, "cites/glossary.md", "---\ntitle: cites glossary\n---\n\n- EC0095 : a host's error code\n");
    t.repo(&t.work);
    let drafts = t.base.join("drafts");
    for (k, (text, _)) in said.iter().enumerate() {
        note(&drafts, &format!("t{k:02}.md"), &format!("{text}\n"));
    }
    let (code, out) =
        t.jj(&["add", "work:cites", "--from", &ps(&drafts), "--source", "r"]).env(&[("CLAUDECODE", "1")]).go();
    assert_eq!((code, splitlines(&out).len()), (0, said.len() + 1), "{}", t.err()); // each written; not pushed
    let warned: HashMap<String, String> =
        regex::Regex::new(r"(?m)^jotjam: \S+/(t\d\d)\.md: (.*?) — a line number moves with the code")
            .unwrap()
            .captures_iter(&t.err())
            .map(|c| (c[1].to_string(), c[2].to_string()))
            .collect();
    for (k, (text, what)) in said.iter().enumerate() {
        assert_eq!(warned.get(&format!("t{k:02}")).cloned(), *what, "{text}");
    }
    let (code, _) = t
        .jj(&["add", "work:index", "--source", "r"])
        .env(&[("CLAUDECODE", "1")])
        .stdin("Retries 3 times (OrderRetry.java:42).\n")
        .go();
    assert_eq!(code, 0); // a warning, not a refusal
    assert!(t.err().contains("jotjam: the text: 1 code line cite"), "{}", t.err());
    assert!(t.err().contains("a line number moves with the code"));
    assert!(read(&t.work.join("index.md")).contains("OrderRetry.java:42"));
}
