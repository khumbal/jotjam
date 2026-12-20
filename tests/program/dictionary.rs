//! The library's dictionary: glossaries, word forms, what notes teach it, the common lexicon.

use std::collections::{HashMap, HashSet};
use std::fs;

use serde_json::{json, Value};

use crate::fixture::*;

impl T {
    pub fn glossary(&self) {
        note(
            &self.general,
            "glossary.md",
            "---\ntitle: general glossary\ntags: [glossary]\n---\n\n\
             ```\n- example = ignored\n```\n\n- ราคา = price = pricing\n- คืนเงิน = refund\n- ตัดรอบ = cutoff\n",
        );
    }
}

#[test]
fn test_a_word_finds_notes_written_with_a_word_that_means_the_same() {
    let t = T::new();
    t.glossary();
    note(&t.work, "refund.md", "---\ntitle: refund flow\n---\n\nA refund goes back to the card.\n");
    let (_, out) = t.run(&["find", "คืนเงิน"]);
    assert_eq!(refs(&out), ["work:refund.md"]); // the glossary itself is not an answer
    assert!(t.err().contains("คืนเงิน = refund"), "{}", t.err());
    let (_, out) = t.run(&["find", "ตัดรอบ"]); // = cutoff, an alias of order cutoff: one group
    assert_eq!(refs(&out)[0], "general:concepts/order-cutoff.md");
    assert!(refs(&out).contains(&"personal:projects/side-tool.md".to_string())); // "reads the cutoff too"
    let (_, out) = t.run(&["context", "ราคา"]);
    assert!(out.contains("<also_searched>ราคา = price = pricing</also_searched>"), "{out}");
    assert!(out.contains("general:concepts/order-cutoff.md")); // "takes the next day's price"
    assert_eq!(refs(&t.out(&["find", "glossary"])), ["general:glossary.md"]);
}

#[test]
fn test_dict_shows_a_words_group_where_it_is_said_and_what_defines_it() {
    let t = T::new();
    t.glossary();
    let (code, out) = t.run(&["dict", "PRICING"]);
    assert_eq!(code, 0);
    assert_eq!(splitlines(&out)[..2], ["price = pricing = ราคา", "  [everywhere] ราคา = price = pricing\tgeneral:glossary.md"]);
    let (_, out) = t.run(&["dict", "cutoff"]);
    assert!(out.contains("cutoff = order cutoff = ตัดรอบ"), "{out}");
    assert!(out.contains("general:concepts/order-cutoff.md\torder cutoff\tas_of -\tAfter 15:30"));
    let (_, out) = t.run(&["dict"]);
    assert!(splitlines(&out).contains(&"refund = คืนเงิน".to_string()));
    assert_eq!(t.code(&["dict", "example"]), 2); // inside a code fence
}

#[test]
fn test_word_forms_meet_and_an_index_from_another_jotjam_is_built_again() {
    let t = T::new();
    // each form of a word finds the note written with another (the stems themselves: src/unit_tests.rs)
    note(&t.general, "forms.md", "---\ntitle: forms\n---\n\nIt was priced once and retried twice.\n");
    for form in ["price", "priced", "pricing", "prices", "retry", "retries", "retried", "retrying"] {
        assert!(refs(&t.out(&["find", form])).contains(&"general:forms.md".to_string()), "{form}");
    }
    t.settle();
    t.run(&["find", "cutoff"]);
    let one = |rows: Value| -> (Value, Value) {
        let rows = rows.as_array().unwrap().clone();
        assert_eq!(rows.len(), 1, "{rows:?}");
        (rows[0][0].clone(), rows[0][1].clone())
    };
    let (notes, first) = one(t.db("select count(*), max(indexed) from note", &[])); // how many, and when last worked out
    t.run(&["find", "cutoff"]);
    assert_eq!(t.db("select count(*), max(indexed) from note", &[]), json!([[notes, first]])); // none again, as is
    // an index that says it is of another version is not read: it is removed and built from the files
    t.tamper(&["update meta set value = '999' where key = 'version'", "insert into meta values ('planted', 'x')"]);
    assert_eq!(refs(&t.out(&["find", "cutoff"]))[0], "general:concepts/order-cutoff.md");
    assert!(t.err().contains("from another jotjam"), "{}", t.err());
    assert_eq!(t.db("select key, value from meta where key in ('version', 'planted')", &[]), json!([["version", "5"]]));
    let (again, second) = one(t.db("select count(*), min(indexed) from note", &[]));
    assert_eq!(again, notes);
    assert!(second.as_i64().unwrap() > first.as_i64().unwrap(), "{second} {first}"); // every note worked out again
    t.run(&["find", "cutoff"]); // back to this jotjam's index
    assert!(!t.err().contains("building it again"));
    // nor one whose words were cut by another version of its analyzer: emptied, every note worked out again
    t.tamper(&["update meta set value = '99' where key = 'analyzer_version'", "insert into name values ('zzplanted', 424242)"]);
    let (_, second) = one(t.db("select count(*), max(indexed) from note", &[]));
    assert_eq!(refs(&t.out(&["find", "cutoff"]))[0], "general:concepts/order-cutoff.md");
    assert!(t.err().contains("has changed since the index was built"), "{}", t.err());
    assert_eq!(t.db("select count(*) from name where name = 'zzplanted'", &[]), json!([[0]]));
    let (again, third) = one(t.db("select count(*), min(indexed) from note", &[]));
    assert_eq!(again, notes);
    assert!(third.as_i64().unwrap() > second.as_i64().unwrap(), "{third} {second}");
    assert_ne!(t.db("select value from meta where key = 'analyzer_version'", &[]), json!([["99"]]));
}

// the dictionary learns from the notes, with no one to approve it

#[test]
fn test_thai_typed_many_ways_reads_one_way() {
    let t = T::new();
    // เ twice for แ, a zero-width space inside a word, a tone mark typed twice, a tone mark before its vowel:
    // each finds the note written the usual way (what each is read as, letter by letter: src/unit_tests.rs)
    for (name, text) in [("fix", "ต้องแก้ไขด่วน"), ("cut", "หลังตัดรอบแล้ว"), ("many", "มีกี่รายการ"), ("odd", "กิ่นแก้ว")] {
        note(&t.general, &format!("typed/{name}.md"), &format!("---\ntitle: {name}\n---\n\n{text}\n"));
    }
    let (e, mai_ek, i) = ('\u{0E40}', '\u{0E48}', '\u{0E34}');
    for (typed, name) in [
        (format!("{e}{e}ก้ไข"), "fix"),
        ("ตัด\u{200B}รอบ".to_string(), "cut"),
        (format!("กี่{mai_ek}ราย"), "many"),
        (format!("ก{mai_ek}{i}นแก้ว"), "odd"),
    ] {
        assert_eq!(refs(&t.out(&["find", "--in", "general:typed", &typed])), [format!("general:typed/{name}.md")], "{typed}");
    }
    // and a note typed so (เ twice in its แผนงาน) is found by the usual spelling
    note(&t.general, "typed/plan.md", &format!("---\ntitle: plan\n---\n\n{e}{e}ผนงานของทีม\n"));
    assert_eq!(refs(&t.out(&["find", "แผนงาน"])), ["general:typed/plan.md"]);
    note(&t.work, "do.md", "---\ntitle: do\n---\n\nต้องทำใบแจ้งหนี้ใหม่\n");
    assert_eq!(refs(&t.out(&["find", "ทํา"])), ["work:do.md"]);
    assert_eq!(refs(&t.out(&["find", "ใบเเจ้งหนี้"])), ["work:do.md"]);
}

#[test]
fn test_notes_teach_the_dictionary_what_they_say_means_the_same() {
    let t = T::new();
    note(&t.work, "sla.md", "---\ntitle: sla\n---\n\nWe keep the SLA (service level agreement) with sales.\n");
    note(&t.work, "terms.md", "---\ntitle: terms\n---\n\nThe service level agreement is 99.9%.\n");
    note(&t.work, "gl.md", "---\ntitle: gl\n---\n\nThe general ledger, aka GL, closes nightly.\n");
    note(&t.work, "bill.md", "---\ntitle: bill\n---\n\nใบแจ้งหนี้ หรือที่เรียกว่า invoice ส่งทุกวัน\n");
    note(&t.work, "inv.md", "---\ntitle: inv\n---\n\nEvery invoice is numbered.\n");
    let (_, out) = t.run(&["find", "SLA"]);
    assert!(refs(&out).contains(&"work:terms.md".to_string())); // says only "service level agreement"
    assert!(t.err().contains("sla ≈ service level agreement [work] (abbr)"), "{}", t.err());
    assert!(refs(&t.out(&["find", "ใบแจ้งหนี้"])).contains(&"work:inv.md".to_string()));
    t.run(&["find", "GL"]);
    assert!(t.err().contains("gl ≈ general ledger [work] (abbr)"), "{}", t.err());
    // brackets hold many things: one note saying `ตัดรอบ (cutoff)` is not enough, two are
    note(&t.work, "a.md", "---\ntitle: a\n---\n\nเรื่อง ตัดรอบ (cutoff) ของระบบ\n");
    note(&t.work, "en.md", "---\ntitle: en\n---\n\nThe cutoff is 15:30.\n");
    assert!(!refs(&t.out(&["find", "ตัดรอบ"])).contains(&"work:en.md".to_string()));
    note(&t.work, "b.md", "---\ntitle: b\n---\n\nหลัง ตัดรอบ (cutoff) ราคาเปลี่ยน\n");
    assert!(refs(&t.out(&["find", "ตัดรอบ"])).contains(&"work:en.md".to_string()));
    let (_, out) = t.run(&["dict", "cutoff"]);
    assert!(out.contains("≈ ตัดรอบ\tparen, 2 notes: work:a.md, work:b.md\tused"), "{out}");
}

#[test]
fn test_mined_pairs_never_chain_and_a_block_stops_any_pair() {
    let t = T::new();
    note(&t.work, "x.md", "---\ntitle: x\n---\n\nThe alpha store, aka beta store, opens.\n");
    note(&t.work, "y.md", "---\ntitle: y\n---\n\nThe beta store, aka gamma store, closes.\n");
    note(&t.work, "g.md", "---\ntitle: g\n---\n\nonly gamma store here\n");
    t.run(&["find", "alpha store"]);
    assert!(t.err().contains("beta store [work] (aka)"), "{}", t.err()); // said on the work shelf: holds there
    assert!(!t.err().contains("gamma")); // alpha ≈ beta ≈ gamma does not make alpha ≈ gamma
    note(
        &t.general,
        "glossary.md",
        "---\ntitle: glossary\ntags: [glossary]\n---\n\n- alpha store != beta store\n- cutoff != order cutoff\n",
    );
    t.run(&["find", "alpha store"]);
    assert!(!t.err().contains("beta store"));
    t.run(&["find", "cutoff"]); // a block beats an alias too
    assert!(!t.err().contains("order cutoff"));
    let (_, out) = t.run(&["dict", "cutoff"]);
    assert!(out.contains("!= order cutoff"), "{out}");
    let (_, out) = t.run(&["lint"]);
    assert!(out.contains("dictionary\tblock\tcutoff != order cutoff, yet aliases or a glossary say they mean the same"), "{out}");
}

#[test]
fn test_a_word_the_library_hardly_has_finds_a_near_spelling_it_does_have() {
    let t = T::new();
    note(&t.work, "rec.md", "---\ntitle: reconciliation\n---\n\nnightly\n");
    note(&t.work, "th.md", "---\ntitle: ใบแจ้งหนี้\n---\n\nmonthly\n");
    t.run(&["find", "reconcilation"]);
    assert!(t.err().contains("reconcilation ≈ reconciliation (spelling)"), "{}", t.err());
    assert_eq!(refs(&t.out(&["find", "ใบแจงหนี้"])), ["work:th.md"]);
    let (_, out) = t.run(&["dict", "reconcilation"]);
    assert!(out.contains("near spellings: reconciliation"), "{out}");
}

#[test]
fn test_searches_that_find_little_are_kept_for_the_dictionary() {
    let t = T::new();
    for _ in 0..2 {
        t.run(&["find", "zebrafish"]);
    }
    t.run(&["find", "orders_api"]);
    let (code, out) = t.run(&["dict", "--gaps"]);
    assert_eq!(code, 0);
    let first: Vec<String> = splitlines(&out)[0].split('\t').step_by(2).map(String::from).collect();
    assert_eq!(first, ["2", "finds 0 now"]);
    assert!(out.contains("zebrafish"));
    assert_eq!(read(&t.base.join("cache").join("gaps.tsv")).matches("zebrafish").count(), 2);
    for f in glob_start(&t.base.join("cache"), "") {
        fs::remove_file(f).unwrap();
    }
    t.jj(&["find", "zebrafish"]).env(&[("JOTJAM_CACHE", "off")]).go();
    assert!(!t.base.join("cache").join("gaps.tsv").exists());
}

#[test]
fn test_a_context_that_may_not_answer_is_kept_as_a_gap() {
    let t = T::new();
    for k in ["one", "two", "three"] {
        note(&t.general, &format!("port/{k}.md"), &format!("---\ntitle: berth {k}\n---\n\nThe harbor crane of berth {k}.\n"));
    }
    // answered: nothing is kept
    t.run(&["context", "--in", "general:port", "harbor crane"]);
    assert!(!t.base.join("cache").join("gaps.tsv").exists());
    // three notes found, and they hold under half of it
    let out = t.out(&["context", "--in", "general:port", "harbor crane tariff schedule invoice"]);
    assert!(out.contains("<coverage weak=\"yes\">"), "{out}");
    let gaps = read(&t.base.join("cache").join("gaps.tsv"));
    assert!(gaps.contains("\tweak\tharbor crane tariff schedule invoice\n"), "{gaps}");
    assert!(t.out(&["dict", "--gaps"]).contains("\tmay not answer\tharbor crane tariff schedule invoice"));
}

#[test]
fn test_an_option_a_command_does_not_take_is_refused_not_searched_for() {
    let t = T::new();
    for cmd in ["find", "context", "recall", "related", "links", "show", "map", "dict"] {
        assert_eq!(t.code(&[cmd, "--jsno", "orders"]), 64, "{cmd}"); // a typo is said, not searched
        let (code, out) = t.run(&[cmd, "--help"]);
        assert_eq!(code, 0, "{cmd}");
        assert!(out.contains(&format!("jotjam {cmd}")), "{cmd}"); // the usage, not a search
    }
    assert_eq!(t.code(&["show", "--"]), 64); // no note named nothing
    // the commands that write: an option they do not take never becomes a title or a note's name
    assert_eq!(t.code(&["new", "work:runbooks", "--help"]), 0);
    assert!(!t.work.join("runbooks").exists());
    assert_eq!(t.jj(&["add", "work:x.md", "--source", "t", "--jsno"]).stdin("x").go().0, 64);
    assert!(!t.work.join("x.md").exists());
    assert!(!t.base.join("cache").join("gaps.tsv").exists()); // and no gap is noted for it
    note(&t.work, "runbooks/push.md", "---\ntitle: push\n---\n\nnever push with --force on main\n");
    let (code, out) = t.run(&["find", "--json", "--", "--force"]); // after --, words are text
    let found: Vec<Value> = parse(&out).as_array().unwrap().iter().map(|r| r["ref"].clone()).collect();
    assert_eq!((code, found), (0, vec![json!("work:runbooks/push.md")]));
    assert_eq!(t.jj(&["recall", "--hook", "--jsno"]).stdin("{}").go().0, 0); // a hook never fails
    let got = t.mcp(
        &[call(1, "find", json!({"query": "--force"})), call(2, "find", json!({"query": "--json"}))],
        &[],
    );
    assert_eq!(parse(got.at(1)["result"]["content"][0]["text"].as_str().unwrap())[0]["ref"], json!("work:runbooks/push.md"));
    assert!(!truthy(&got.at(2)["result"]["isError"])); // text, not the option
}

#[test]
fn test_dict_eval_measures_mined_pairs_against_the_confirmed_ones() {
    let t = T::new();
    note(&t.general, "glossary.md", "---\ntitle: glossary\ntags: [glossary]\n---\n\n- ตัดรอบ = cutoff\n- ราคา = price\n- rate = throughput\n");
    for i in 0..2 {
        note(&t.work, &format!("c{i}.md"), &format!("---\ntitle: c{i}\n---\n\nเรื่อง ตัดรอบ (cutoff) {i}\n"));
        note(&t.work, &format!("r{i}.md"), &format!("---\ntitle: r{i}\n---\n\nThe rate (ราคา) {i}\n"));
    }
    let (code, out) = t.run(&["dict", "--eval"]);
    assert_eq!(code, 0);
    assert!(out.contains("agree with the confirmed groups: 1/2 (50%)"), "{out}");
    assert!(out.contains("clash: rate ≈ ราคา (paren)"));
    // ตัดรอบ–cutoff, ตัดรอบ–order cutoff (an alias of cutoff), ราคา–price: the notes state the first
    assert!(out.contains("pairs the notes also state: 1/3"));
}

#[test]
fn test_loanwords_and_thai_word_edges_with_pythainlp() {
    let t = T::new();
    let thai = WORDS;
    note(&t.work, "th.md", "---\ntitle: th\n---\n\nออร์เดอร์ ใหม่เข้าระบบ\n");
    note(&t.work, "en.md", "---\ntitle: en\n---\n\nA new order arrives.\n");
    for i in 0..2 {
        note(&t.work, &format!("c{i}.md"), &format!("---\ntitle: c{i}\n---\n\nระบบจะตัดรอบ (cutoff) ตอนบ่าย {i}\n"));
    }
    let (_, out) = t.jj(&["find", "ออเดอร์"]).env(thai).go(); // a near spelling, then the loanword table
    assert!(refs(&out).contains(&"work:en.md".to_string()));
    assert!(t.err().contains("ออร์เดอร์ (spelling)"), "{}", t.err());
    let (_, out) = t.jj(&["dict", "cutoff"]).env(thai).go();
    assert!(out.contains("≈ ตัดรอบ\tparen"), "{out}"); // ระบบ|จะ|ตัด|รอบ: ตัดรอบ, not รอบ
}

// the common lexicon: everyday Thai and English, technical words and slang

impl T {
    pub fn slang(&self) -> [(&'static str, &'static str); 1] {
        note(&self.work, "i1.md", "---\ntitle: production outage\n---\n\nThe orders service hung; we restarted it.\n");
        note(&self.work, "i2.md", "---\ntitle: เว็บล่มวันจันทร์\n---\n\nเช้าวันจันทร์ระบบล่ม ลูกค้าเข้าเว็บไม่ได้\n");
        note(&self.work, "up.md", "---\ntitle: อัปเดตแอป\n---\n\nการอัปเดตแอปต้องผ่าน UAT ก่อน\n");
        note(&self.work, "dep.md", "---\ntitle: how we deploy\n---\n\nEvery deployment to prod uses the pipeline.\n");
        [("JOTJAM_LEXICON", "")]
    }
}

#[test]
fn test_the_common_lexicon_finds_thai_slang_and_english_terms_either_way() {
    let t = T::new();
    let on = t.slang();
    assert!(refs(&t.jj(&["find", "ระบบล่ม"]).env(&on).go().1).contains(&"work:i1.md".to_string())); // ล่ม = outage
    assert!(refs(&t.jj(&["find", "outage"]).env(&on).go().1).contains(&"work:i2.md".to_string()));
    assert!(refs(&t.jj(&["find", "เว็บค้าง"]).env(&on).go().1).contains(&"work:i1.md".to_string())); // ค้าง = hung
    assert!(refs(&t.jj(&["find", "อัพเดท"]).env(&on).go().1).contains(&"work:up.md".to_string())); // a loanword spelt anew
    assert!(refs(&t.jj(&["find", "ขึ้นโปรด"]).env(&on).go().1).contains(&"work:dep.md".to_string()));
    assert!(t.err().contains("(common)"), "{}", t.err());
    let (_, out) = t.jj(&["dict", "ล่ม"]).env(&on).go();
    assert!(splitlines(&out)[0].contains("outage"), "{out}");
    assert!(out.contains("[everywhere] outage = down"));
    assert!(out.contains("common lexicon"));
    assert!(!refs(&t.out(&["find", "ระบบล่ม"])).contains(&"work:i1.md".to_string())); // JOTJAM_LEXICON=off
}

#[test]
fn test_a_shelf_overrides_and_extends_the_common_lexicon() {
    let t = T::new();
    let on = t.slang();
    note(&t.work, "t.md", "---\ntitle: t\n---\n\nOpen a ticket for it.\n");
    note(&t.general, "glossary.md", "---\ntitle: g\ntags: [glossary]\n---\n\n- เคส != ticket\n- ล่ม = งานล่ม\n");
    t.jj(&["find", "เคส"]).env(&on).go();
    assert!(!t.err().contains("ticket"), "{}", t.err());
    assert!(!t.err().contains("ทิกเก็ต")); // the whole line of ticket is kept away
    t.jj(&["find", "งานล่ม"]).env(&on).go(); // the shelf's word joins the lexicon's group
    assert!(t.err().contains("งานล่ม ≈ "), "{}", t.err());
    assert!(t.err().contains("outage (common)"));
    let mine = t.base.join("my-lexicon.md");
    write(&mine, "- zebracorn = unicornzebra\n");
    note(&t.work, "z.md", "---\ntitle: z\n---\n\nunicornzebra here\n");
    let mine_s = ps(&mine);
    assert_eq!(refs(&t.jj(&["find", "zebracorn"]).env(&[("JOTJAM_LEXICON", &mine_s)]).go().1), ["work:z.md"]);
    write(&mine, "- zebracorn = horse\n"); // a changed file is loaded again
    assert_eq!(t.jj(&["find", "zebracorn"]).env(&[("JOTJAM_LEXICON", &mine_s)]).go().0, 2);
}

#[test]
fn test_the_shipped_lexicon_keeps_each_word_to_one_line() {
    let t = T::new();
    // the lexicon as the jotjam takes it into its index: a group a line, a word in one group only (that no word of
    // the file is too short or too empty to be kept is read from the file itself: src/unit_tests.rs)
    assert_eq!(t.jj(&["index"]).env(&[("JOTJAM_LEXICON", "")]).go().0, 0, "{}", t.err());
    let mut lines: HashMap<String, String> = HashMap::new();
    for row in t.db("select distinct grp, word from syn where kind = 'lexicon'", &[]).as_array().unwrap() {
        let (group, word) = (row[0].to_string(), row[1].as_str().unwrap().to_string());
        assert!(!lines.contains_key(&word), "{word:?} is on two lines");
        lines.insert(word, group);
    }
    assert!(lines.values().collect::<HashSet<_>>().len() > 150);
    // and it holds nothing that looks like a secret: as a note on a shelf, lint finds none in it
    note(&t.personal, "lexicon.md", &read(&root().join("library").join("lexicon.md")));
    let secrets: Vec<Vec<String>> = t.lint(&["--in", "personal"]).1.into_iter().filter(|found| found[1] == "secret").collect();
    assert_eq!(secrets, Vec::<Vec<String>>::new());
}
