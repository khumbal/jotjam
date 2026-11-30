//! The index at scale, and its extension points; Thai words (cut while indexing, never while searching).

use std::collections::HashSet;
use std::fs;

use serde_json::{json, Value};

use crate::fixture::*;

#[test]
fn test_notes_that_mention_the_same_ticket_are_related() {
    let t = T::new();
    note(&t.work, "cases/bug-12.md", "---\ntitle: bug 12\n---\n\nLate orders priced wrong: BUG-12.\n");
    note(&t.personal, "retro.md", "---\ntitle: retro\n---\n\nWe learned from BUG-12 and orders-api!34.\n");
    let (_, out) = t.run(&["related", "bug 12"]);
    assert!(out.contains("personal:retro.md"), "{out}");
    assert!(out.contains("also mentions BUG-12"));
    // the ids a note mentions, as the index keeps them (each case of the reading: src/unit_tests.rs)
    note(&t.work, "cases/ids.md", "---\ntitle: ids\n---\n\nsee PAY-1043, orders-api!34, MR-7 and !12\n```\nNOT-1\n```\n");
    assert_eq!(t.code(&["index"]), 0);
    let kept = t.db(
        "select value from derived join note on note.id = derived.id \
         where kind = 'ref' and rel = 'cases/ids.md' order by value",
        &[],
    );
    let kept: Vec<Value> = kept.as_array().unwrap().iter().map(|r| r[0].clone()).collect();
    assert_eq!(kept, [json!("MR-7"), json!("ORDERS-API!34"), json!("PAY-1043")]);
    assert!(refs(&t.out(&["related", "retro"])).contains(&"work:cases/ids.md".to_string())); // orders-api!34 ties them
}

#[test]
fn test_a_second_retriever_is_fused_by_rank() {
    let t = T::new();
    // The jotjam as a program has one retriever (the text one): no option, file or variable gives it a second, so
    // what a second one's list would do to the answer cannot be seen from outside. What can: one retriever's
    // list is the answer as it stands, best first, and a tie goes by shelf:path, as it does between fused lists.
    for shelf in [&t.work, &t.personal, &t.general] {
        for name in ["b", "a"] {
            note(shelf, &format!("tie/{name}.md"), "---\ntitle: tie\n---\n\nzebracorn\n");
        }
    }
    let (_, out) = t.run(&["find", "--json", "zebracorn"]);
    let rows = parse(&out);
    let rows = rows.as_array().unwrap();
    assert_eq!(rows.iter().map(|r| r["score"].to_string()).collect::<HashSet<_>>().len(), 1);
    let order: Vec<Value> = rows.iter().map(|r| r["ref"].clone()).collect();
    assert_eq!(
        Value::Array(order),
        json!(["general:tie/a.md", "general:tie/b.md", "personal:tie/a.md", "personal:tie/b.md", "work:tie/a.md", "work:tie/b.md"])
    );
    let (_, out) = t.run(&["find", "--json", "orders_api"]);
    let rows = parse(&out);
    let rows = rows.as_array().unwrap();
    assert_eq!(rows[0]["ref"], json!("work:systems/orders/services/orders-api.md"));
    let scores: Vec<f64> = rows.iter().map(|r| r["score"].as_f64().unwrap()).collect();
    let mut sorted = scores.clone();
    sorted.sort_by(|a, b| b.partial_cmp(a).unwrap());
    assert_eq!(scores, sorted);
    assert!(!rows.iter().any(|r| r["ref"] == json!("personal:projects/side-tool.md"))); // no other list puts it there
}

#[test]
fn test_a_big_shelf_checks_uncommitted_files_at_most_every_jotjam_fresh_seconds() {
    let t = T::new();
    t.git(&t.work, &["init", "-q"]);
    t.git(&t.work, &["add", "-A"]);
    t.git(&t.work, &["commit", "-q", "-m", "init"]);
    // a shelf is big from 50,000 notes on, by the count the index keeps of it: said here, not made of files
    let big = "update shelf set notes = 50000 where name = 'work'";
    let fresh = |s: &'static str| [("JOTJAM_FRESH", s)];
    t.jj(&["find", "x"]).env(&fresh("3600")).go();
    t.tamper(&[big]);
    note(&t.work, "late.md", "---\ntitle: late\n---\n\nzebracorn\n");
    assert_eq!(t.jj(&["find", "zebracorn"]).env(&fresh("3600")).go().0, 2); // not yet
    assert_eq!(t.jj(&["find", "zebracorn"]).env(&fresh("0")).go().0, 0);
    t.tamper(&[big]); // (it counted its notes again when it took the new one)
    note(&t.work, "later.md", "---\ntitle: later\n---\n\nunicornzebra\n");
    assert_eq!(t.jj(&["find", "unicornzebra"]).env(&fresh("3600")).go().0, 2);
    t.jj(&["index"]).env(&fresh("3600")).go(); // or now
    assert_eq!(t.jj(&["find", "unicornzebra"]).env(&fresh("3600")).go().0, 0);
    // a shelf that is not big checks every time, whatever JOTJAM_FRESH says
    note(&t.work, "latest.md", "---\ntitle: latest\n---\n\nzebrahorn\n");
    assert_eq!(t.jj(&["find", "zebrahorn"]).env(&fresh("3600")).go().0, 0);
    assert_eq!(t.db("select notes from shelf where name = 'work'", &[]), json!([[6]]));
}

#[test]
fn test_a_shelf_taken_off_the_registry_leaves_the_index() {
    let t = T::new();
    assert_eq!(t.code(&["find", "--in", "personal", "cutoff"]), 0);
    write(&t.registry, &format!("work = {}\ngeneral = {}\n", ps(&t.work), ps(&t.general)));
    assert!(!t.out(&["find", "cutoff"]).contains("personal:"));
    assert_eq!(t.db("select count(*) from note where shelf = 'personal'", &[]), json!([[0]]));
    assert_eq!(t.db("select name from shelf order by name", &[]), json!([["general"], ["work"]]));
}

#[test]
fn test_many_files_are_worked_out_in_several_processes_with_the_same_result() {
    let t = T::new();
    for i in 0..30 {
        note(&t.general, &format!("bulk/n{i}.md"), &format!("---\ntitle: bulk {i}\n---\n\nbulkword{i} [[order cutoff]]\n"));
    }

    // A new index built with `env`: what the jotjam said, and what the index and a search then hold.
    let built = |env: &[(&str, &str)]| -> (String, Value, Value, String) {
        for f in glob_start(&t.base.join("cache"), "index.sqlite") {
            fs::remove_file(f).unwrap();
        }
        assert_eq!(refs(&t.jj(&["find", "bulkword7"]).env(env).go().1), ["general:bulk/n7.md"]);
        let said = t.err();
        let notes = t.db(
            "select shelf, rel, title, meta, names, tags, links, dates, top, hash from note order by shelf, rel",
            &[],
        );
        let links = t.db(
            "select note.shelf, note.rel, link.shelf, link.key from link join note on note.id = link.src order by 1, 2, 3, 4",
            &[],
        );
        (said, notes, links, t.out(&["links", "order cutoff"]))
    };

    // many at once, on every core
    let (_, many_notes, many_links, many_out) = built(&[]);
    // one at a time, on one thread: the same index, the same answers
    let (_, one_notes, one_links, one_out) = built(&[("RAYON_NUM_THREADS", "1")]);
    assert_eq!((&one_notes, &one_links, &one_out), (&many_notes, &many_links, &many_out));
    assert_eq!(many_notes.as_array().unwrap().len(), 36);
    assert_eq!(splitlines(&many_out).iter().filter(|l| l.starts_with("<- general:bulk/")).count(), 30);
}

#[test]
fn test_thai_is_indexed_by_words_with_the_librarys_own_words_and_searched_without_pythainlp() {
    let t = T::new();
    t.glossary(); // ตัดรอบ = cutoff: a library word the cutter's own dictionary lacks
    note(&t.work, "late.md", "---\ntitle: late orders\n---\n\nลูกค้าสั่งซื้อหลังตัดรอบแต่ได้ราคาวันเดิม\n");
    let (_, out) = t.jj(&["find", "ตัดรอบ"]).env(WORDS).go();
    assert!(refs(&out).contains(&"work:late.md".to_string()));
    assert_eq!(t.db("select value from meta where key = 'analyzer'", &[]), json!([["jotjam+nlpo3"]]));
    let words: HashSet<String> =
        t.db("select word from thai", &[]).as_array().unwrap().iter().map(|r| r[0].as_str().unwrap().to_string()).collect();
    assert!(words.contains("ตัดรอบ")); // one word, not ตัด|รอบ
    assert!(!words.contains("ตัด") && !words.contains("รอบ"));
    assert!(words.contains("ลูกค้า")); // a search for ลูกค้าตัดรอบ is cut by these: ลูกค้า|ตัดรอบ
    assert!(refs(&t.jj(&["find", "ลูกค้าสั่งซื้อ"]).env(WORDS).go().1).contains(&"work:late.md".to_string()));
    // "ได้ราคา" is one word to the cutter; ราคา alone still finds it by its pieces
    assert!(refs(&t.jj(&["find", "ราคาวันเดิม"]).env(WORDS).go().1).contains(&"work:late.md".to_string()));
    // a search cuts by the words the index holds, with no cutter: JOTJAM_THAI=off (the tests' own setting) still
    // finds it; the index keeps its analyzer and says how to change it
    assert!(refs(&t.out(&["find", "ตัดรอบ"])).contains(&"work:late.md".to_string()));
    assert!(t.err().contains("jotjam index --rebuild"), "{}", t.err());
    assert_eq!(
        t.db("select value from meta where key = 'analyzer' and value like 'jotjam+%'", &[]).as_array().unwrap().len(),
        1
    );
}
