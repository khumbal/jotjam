//! Recall: a note comes to mind when a prompt names its subject, and nothing does when the prompt names nothing.

use std::fs;

use serde_json::{json, Value};

use crate::fixture::*;

impl T {
    pub fn recall_shelf(&self) {
        note(
            &self.work,
            "cases/doc-id.md",
            "---\ntitle: card order misses its doc id\naliases: [BUG-740]\n---\n\n\
             TX120R left customerDocId empty; the host said E-BADMAKERID. Fixed in !784. Built as HTML.\n",
        );
        note(&self.work, "cases/transref.md", "---\ntitle: TRANSREF on every leg\n---\n\nSend it on buy and sell.\n");
        note(
            &self.work,
            "projects/px12/index.md",
            "---\ntitle: project px12\naliases: [PX12]\ntags: [moc]\n---\n\n- [[card order misses its doc id]]\n",
        );
        note(&self.work, "cases/px12-scope.md", "---\ntitle: scope\n---\n\nPX12 covers card orders.\n");
        for k in 0..5 {
            note(
                &self.work,
                &format!("cases/common-{k}.md"),
                &format!("---\ntitle: common {k}\n---\n\nEvery one says ZZ_EVERYWHERE.\n"),
            );
        }
    }
}

#[test]
fn test_identifiers_are_the_words_a_program_or_a_tracker_writes() {
    let t = T::new();
    // each word of the text is held by a note of its own: a recall names the words that are identifiers, as
    // written and in their order (the list itself, HTML in it: src/unit_tests.rs)
    let text = "creditCard.transactionDate A4 Q5 E-BADMAKERID !784 FL-51 OrderPolicy.java \
                tx120r HTML ok ตัดรอบ ORDER_SUBMITTED.";
    // re.split(r"\s+|\.(?=transaction)", text.rstrip("."))
    let cut = fancy_regex::Regex::new(r"\s+|\.(?=transaction)").unwrap();
    let rest = text.trim_end_matches('.');
    let mut words = Vec::new();
    let mut at = 0;
    for m in cut.find_iter(rest) {
        let m = m.unwrap();
        words.push(&rest[at..m.start()]);
        at = m.end();
    }
    words.push(&rest[at..]);
    let mut k = 0;
    for (n, word) in words.iter().enumerate() {
        k = n;
        note(&t.work, &format!("words/n{n}.md"), &format!("---\ntitle: note {n}\n---\n\nThis one holds {word} here.\n"));
    }
    assert_eq!(k, 12);
    let (code, out) = t.run(&["recall", "--json", text]);
    assert_eq!(code, 0, "{}", t.err());
    assert_eq!(
        parse(&out)["named"],
        json!([
            "creditCard",
            "transactionDate",
            "E-BADMAKERID",
            "!784",
            "FL-51",
            "OrderPolicy.java",
            "tx120r",
            "ORDER_SUBMITTED"
        ])
    ); // HTML: an acronym no note is named by, left unsaid
    for word in ["A4", "Q5", "ok", "ตัดรอบ"] {
        // a cell, a word, Thai: a note holds each, none is a name
        assert_eq!(t.run(&["recall", word]), pair(2, ""), "{word}");
    }
}

#[test]
fn test_recall_brings_up_the_note_a_prompt_names_and_nothing_for_a_prompt_that_names_nothing() {
    let t = T::new();
    t.recall_shelf();
    let doc = "work:cases/doc-id.md";
    for prompt in ["นอกจาก customerDocId มี field อื่นไหม", "why E-BADMAKERID again", "fix ตาม !784", "BUG-740 ยังไม่ปิด"] {
        let (code, out) = t.run(&["recall", prompt]);
        assert_eq!(code, 0, "{prompt}");
        assert!(out.contains(&format!("1. card order misses its doc id — {doc}")), "{prompt}");
    }
    assert!(t.out(&["recall", "ECHANNEL TRANSREF"]).contains("TRANSREF on every leg — work:cases/transref.md"));
    for prompt in [
        "commit + push + Draft MR",
        "ok",
        "ทำ HTML ให้หน่อย", // an acronym no note is named by
        "!7840",
        "ปรับ PX12 ด้วย",        // a map's name names a place
        "ZZ_EVERYWHERE อีกแล้ว", // a word most notes hold
    ] {
        assert_eq!(t.run(&["recall", prompt]), pair(2, ""), "{prompt}");
    }
    assert_eq!(t.code(&["recall"]), 64);
}

#[test]
fn test_a_maps_name_names_a_place_however_the_glossary_spells_a_word_with_its_terms() {
    let t = T::new();
    // a tracker's title "[P3.2][BUY] …": P3.2 names the project's map; the glossary's P3-2 (a docs folder) has the
    // same terms and must not bring up the notes that mention that folder
    note(&t.work, "projects/p3.2/index.md", "---\ntitle: P3.2 fund\naliases: [P3.2]\ntags: [moc]\n---\n\n- x\n");
    note(&t.work, "glossary.md", "---\ntitle: glossary\ntags: [glossary]\n---\n\n- P3-2 : the docs folder\n");
    note(&t.work, "teams/dev.md", "---\ntitle: dev team\ntags: [team]\n---\n\nWe read the BRD under P3-2.\n");
    note(&t.work, "cases/qr.md", "---\ntitle: old QR still payable\naliases: [BUG-740]\n---\n\nIt stays payable.\n");
    assert_eq!(t.run(&["recall", "[P3.2][BUY] ระบบแสดง error ตอนจ่าย"]), pair(2, ""));
    let (code, out) = t.run(&["recall", "[P3.2][BUY] BUG-740 อีกแล้ว"]); // what else it names still counts
    assert_eq!(code, 0);
    assert!(out.contains("work:cases/qr.md"));
    assert!(!out.contains("work:teams/dev.md"));
}

#[test]
fn test_recall_reads_what_thai_typing_and_long_prompts_name_and_keeps_to_its_budget() {
    let t = T::new();
    t.recall_shelf();
    note(&t.work, "glossary.md", "---\ntitle: glossary\ntags: [glossary]\n---\n\n- เลขที่ใบอนุญาต = licence no\n");
    note(&t.work, "cases/licence.md", "---\ntitle: licence on the form\n---\n\nแบบฟอร์มต้องมีเลขที่ใบอนุญาตของผู้แนะนำ\n");
    note(&t.work, "src-file.md", "---\ntitle: policy class\n---\n\nSee OrderPolicy.java for the rule.\n");
    let doc = "1. card order misses its doc id — work:cases/doc-id.md";
    let logs: String =
        (0..60).map(|k| format!("10:00:{k:02}.{k}23Z INFO u{k}x{k} ok\n")).collect::<String>() + "ERROR customerDocId";
    let traces: String = (0..60)
        .map(|k| format!("trace {k:08x}-8b52-4c1d-a{k:03}-{k:012x} req-{k}a-x9\n"))
        .collect::<String>()
        + "ERROR customerDocId";
    let far = "ก".repeat(2_500) + " customerDocId"; // named past where the prompt is searched
    for prompt in ["ดูcustomerDocIdหน่อย", "ตามBUG-740", "!784ครับ", "E-BADMAKERIDอีกแล้ว", &far, &logs, &traces] {
        let tail: String = {
            let chars: Vec<char> = prompt.chars().collect();
            chars[chars.len().saturating_sub(20)..].iter().collect()
        };
        assert!(t.out(&["recall", prompt]).contains(doc), "{tail}");
    }
    assert!(t.out(&["recall", "ใส่เลขที่ใบอนุญาตด้วย"]).contains("licence on the form — work:cases/licence.md"));
    assert!(t.out(&["recall", "แก้ src/main/java/OrderPolicy.java"]).contains("policy class — work:src-file.md"));
    let (_, out) = t.run(&["recall", "BUG-740 ยังไม่ปิด"]);
    assert!(out.replace("bug-740", "BUG-740").contains("names: BUG-740\n"), "{out}"); // one word, however it was found
    let long = format!(
        "นอกจาก customerDocId {}{}",
        "ข้อความยาวมาก ".repeat(400),
        (0..300).map(|k| format!("ZQ{k}X_{k}")).collect::<Vec<_>>().join(" ")
    );
    let (_, out) = t.run(&["recall", "--json", "--budget", "400", &long]);
    let data = parse(&out);
    assert_eq!(data["named"], json!(["customerDocId"]));
    assert_eq!(data["question"], json!("customerDocId")); // the named words, not the prompt
    assert!(truthy(&data["notes"][0]["sections"]));
    assert!(tokens_of(&t.out(&["recall", "--budget", "400", &long])) <= 520);
    assert_eq!(t.code(&["recall", "--in", "general", "customerDocId"]), 2);
    for k in 0..3 {
        // held by exactly as many notes as a word may be: still a name
        note(&t.general, &format!("cap/{k}.md"), &format!("---\ntitle: cap {k}\n---\n\nZZ_CAPPED here.\n"));
    }
    assert_eq!(t.code(&["recall", "ZZ_CAPPED"]), 0);
}

#[test]
fn test_the_recall_hook_reminds_once_a_session_and_never_fails_the_prompt() {
    let t = T::alone(); // the hook has 3 s to bring the index in step: no other test takes the machine meanwhile
    t.recall_shelf();

    let hook = |session: &str, prompt: &str, raw: Option<&str>| -> Option<Value> {
        let stdin = match raw {
            Some(raw) => raw.to_string(),
            None => json!({"session_id": session, "prompt": prompt, "hook_event_name": "UserPromptSubmit"}).to_string(),
        };
        let (code, out) = t.jj(&["recall", "--hook"]).stdin(&stdin).go();
        assert_eq!(code, 0);
        if out.is_empty() {
            None
        } else {
            Some(parse(&out)["hookSpecificOutput"].clone())
        }
    };

    let said = hook("s-1", "customerDocId ยังว่าง", None).unwrap();
    assert_eq!(said["hookEventName"], json!("UserPromptSubmit"));
    assert!(json_in("because the prompt names customerDocId", &said["additionalContext"]));
    assert!(json_in("<note n=\"1\" ref=\"work:cases/doc-id.md\"", &said["additionalContext"]));
    assert!(hook("s-1", "E-BADMAKERID อีกแล้ว", None).is_none()); // already in mind this session
    assert!(hook("s-2", "E-BADMAKERID อีกแล้ว", None).is_some());
    assert!(hook("s-1", "commit + push", None).is_none());
    assert!(hook("s-1", "", Some("not json")).is_none());
    assert!(t.err().contains("jotjam recall: JSONDecodeError"), "{}", t.err());
    assert!(hook("s-1", "", Some("")).is_none());
    for wrong in [&["--hook", "text too"][..], &["--hook", "--in", "nowhere"], &["--hook", "--budget", "x"]] {
        let mut args = vec!["recall"];
        args.extend_from_slice(wrong);
        assert_eq!(t.jj(&args).stdin("{}").go(), pair(0, ""), "{wrong:?}"); // set up wrong: still quiet
    }
    assert!(t.err().contains("usage: jotjam recall"), "{}", t.err());
}

#[test]
fn test_the_recall_record_keeps_a_week_and_counts_the_notes_it_named() {
    let t = T::alone(); // the hook has 3 s to bring the index in step: no other test takes the machine meanwhile
    t.recall_shelf();
    let folder = t.base.join("cache").join("recall");
    fs::create_dir_all(&folder).unwrap();
    let (stale, part) = (folder.join("old.json"), folder.join("old.123.part"));
    for f in [&stale, &part] {
        write(f, "[]");
        utime(f, 0);
    }
    t.jj(&["recall", "--hook"]).stdin(&json!({"session_id": "a/../b", "prompt": "customerDocId"}).to_string()).go();
    assert!(!(stale.exists() || part.exists()));
    assert_eq!(parse(&read(&folder.join("a____b.json"))), json!(["work:cases/doc-id.md"]));
}

#[test]
fn test_an_error_code_written_as_a_number_names_the_notes_whose_header_lists_it() {
    let t = T::new();
    note(
        &t.work,
        "symptoms/short-balance.md",
        "---\ntitle: sell refused for a short balance\ntags: [symptom]\ncodes: [\"4001733\"]\n---\n\nThe popup says the balance is short.\n",
    );
    note(&t.work, "cases/total.md", "---\ntitle: a day's total\n---\n\nThe batch wrote 5550001 rows; one failed with 4001733.\n");
    for prompt in ["popup 4001733 ขึ้นตอนกดถัดไป", "ทำไมได้4001733ตอนขาย", "error (4001733)", "it answered 4001733.", "4001733, again"] {
        let (code, out) = t.run(&["recall", prompt]);
        assert_eq!(code, 0, "{prompt}");
        assert!(out.contains("1. sell refused for a short balance — work:symptoms/short-balance.md"), "{prompt}");
        assert!(!out.contains("work:cases/total.md"), "{prompt}"); // it holds the number, no header lists it there
    }
    for prompt in [
        "the batch wrote 5550001 rows", // a number no header lists
        "ยอด 4001733.50 บาท",            // a part of an amount
        "ref-4001733",                  // a part of an id
        "fix ตาม !4001733",              // an MR
        "orders/4001733/items",         // a path
        "run 14001733000 failed",       // a longer number
        "4001733x",
    ] {
        assert_eq!(t.run(&["recall", prompt]), pair(2, ""), "{prompt}");
    }
}

#[test]
fn test_two_names_many_notes_hold_name_together_the_few_notes_that_hold_both() {
    let t = T::new();
    for k in 0..10 {
        note(&t.work, &format!("cases/leg-{k}.md"), &format!("---\ntitle: leg case {k}\n---\n\nTX120R was sent.\n"));
        note(&t.work, &format!("cases/env-{k}.md"), &format!("---\ntitle: env case {k}\n---\n\nSeen on ENV2B.\n"));
    }
    note(&t.work, "cases/resend.md", "---\ntitle: the resend guard\n---\n\nTX120R is sent again once on ENV2B.\n");
    for prompt in ["TX120R again", "deploy ENV2B"] {
        assert_eq!(t.run(&["recall", prompt]), pair(2, ""), "{prompt}"); // one name most notes hold names nothing
    }
    let (code, out) = t.run(&["recall", "TX120R fails on ENV2B"]);
    assert_eq!(code, 0);
    assert!(out.contains("1. the resend guard — work:cases/resend.md"), "{out}");
    assert!(!out.contains("work:cases/leg-"), "{out}");
    for k in 0..10 {
        note(&t.work, &format!("cases/both-{k}.md"), &format!("---\ntitle: both {k}\n---\n\nTX120R on ENV2B.\n"));
    }
    assert_eq!(t.run(&["recall", "TX120R fails on ENV2B"]), pair(2, "")); // 11 hold both: too many to name one
}

#[test]
fn test_a_code_a_text_only_pairs_with_a_word_is_still_read_as_the_identifier_it_is() {
    let t = T::new();
    // `TX120R (ซื้อ)` makes the code one side of a pair: the dictionary matches it, yet no glossary or note names it
    note(&t.work, "cases/buy-leg.md", "---\ntitle: the buy leg\n---\n\nTX120R (ซื้อ) is sent once the order is paid.\n");
    let (code, out) = t.run(&["recall", "TX120R again"]);
    assert_eq!(code, 0, "{}", t.err());
    assert!(out.contains("1. the buy leg — work:cases/buy-leg.md"), "{out}");
}
