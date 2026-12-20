//! Vocabularies of their own: an organisation's, a team's, a project's; coverage, routes of a scope, eval.

use serde_json::json;

use crate::fixture::*;

impl T {
    pub fn projects(&self) {
        note(
            &self.work,
            "projects/p1/glossary.md",
            "---\ntitle: p1 glossary\n---\n\n\
             - BOM = bill of materials : รายการวัตถุดิบที่ใช้ผลิตสินค้าหนึ่งชิ้น\n- ไลน์ = production line\n",
        );
        note(
            &self.work,
            "projects/p2/glossary.md",
            "---\ntitle: p2 glossary\n---\n\n- BOM = byte order mark : three bytes at the start of a UTF-8 file\n",
        );
        note(&self.work, "projects/p1/chair.md", "---\ntitle: chair\n---\n\nThe bill of materials lists 12 parts.\n");
        note(&self.work, "projects/p2/csv.md", "---\ntitle: csv import\n---\n\nA byte order mark broke it.\n");
        note(&self.work, "other/table.md", "---\ntitle: table\n---\n\nIts bill of materials is short.\n");
    }
}

#[test]
fn test_a_projects_words_hold_in_that_project_only() {
    let t = T::new();
    t.projects();
    let (_, out) = t.run(&["find", "BOM"]);
    let mut found = refs(&out);
    found.sort();
    assert_eq!(found, ["work:projects/p1/chair.md", "work:projects/p2/csv.md"]);
    assert!(t.err().contains("bill of materials [work:projects/p1]"), "{}", t.err());
    assert!(t.err().contains("byte order mark [work:projects/p2]"));
    let (_, out) = t.run(&["find", "--in", "work:projects/p1", "BOM"]);
    assert_eq!(refs(&out), ["work:projects/p1/chair.md"]);
    assert!(!t.err().contains("byte order mark"));
    // a shelf's glossary holds on all of it, the general shelf's everywhere; through both, the narrower wins
    note(&t.work, "glossary.md", "---\ntitle: work glossary\n---\n\n- สายผลิต = ไลน์\n");
    note(&t.personal, "line.md", "---\ntitle: line\n---\n\na production line at home\n");
    let (_, out) = t.run(&["find", "สายผลิต"]);
    assert!(!refs(&out).contains(&"personal:line.md".to_string()));
    assert!(t.err().contains("production line [work:projects/p1]"), "{}", t.err());
}

#[test]
fn test_a_glossary_is_known_by_its_file_name_and_written_like_any_note() {
    let t = T::new();
    t.git(&t.work, &["init", "-q"]);
    t.git(&t.work, &["add", "-A"]);
    t.git(&t.work, &["commit", "-q", "-m", "init"]);
    note(&t.work, "projects/p3/spec.md", "---\ntitle: spec\n---\n\nThe golden record is rebuilt nightly.\n");
    t.git(&t.work, &["add", "-A"]);
    t.git(&t.work, &["commit", "-q", "-m", "spec"]);
    let (code, _) = t
        .jj(&["add", "work:projects/p3/glossary", "--source", "run 1"])
        .env(&[("CLAUDECODE", "1")])
        .stdin("- GR = golden record : the one customer row all systems trust\n")
        .go();
    assert_eq!(code, 0);
    assert_eq!(refs(&t.out(&["find", "GR"])), ["work:projects/p3/spec.md"]);
}

#[test]
fn test_jotjam_terms_and_jotjam_dict_show_each_vocabulary_where_it_holds() {
    let t = T::new();
    t.projects();
    note(&t.general, "glossary.md", "---\ntitle: g\ntags: [glossary]\n---\n\n- SKU : stock keeping unit\n");
    let (code, out) = t.run(&["terms", "--in", "work:projects/p1"]);
    assert_eq!(code, 0);
    let rows: Vec<Vec<String>> = splitlines(&out).iter().map(|l| l.split('\t').map(String::from).collect()).collect();
    let row = |cells: [&str; 3]| cells.iter().map(|c| c.to_string()).collect::<Vec<_>>();
    assert!(rows.contains(&row(["everywhere", "sku : stock keeping unit", "general:glossary.md"])), "{rows:?}");
    assert!(rows.contains(&row([
        "work:projects/p1",
        "bom = bill of materials : รายการวัตถุดิบที่ใช้ผลิตสินค้าหนึ่งชิ้น",
        "work:projects/p1/glossary.md"
    ])));
    assert!(!out.contains("byte order mark"));
    assert!(t.out(&["terms"]).contains("byte order mark"));
    let (_, out) = t.run(&["dict", "bom"]);
    assert_eq!(splitlines(&out)[0], "bom — 2 meanings, each where it holds");
    assert!(out.contains(
        "  [work:projects/p1] bom = bill of materials : รายการวัตถุดิบที่ใช้ผลิตสินค้าหนึ่งชิ้น\twork:projects/p1/glossary.md"
    ));
    assert!(out.contains("  [work:projects/p2] bom = byte order mark : three bytes at the start of a UTF-8 file"));
}

#[test]
fn test_context_gives_an_agent_the_definitions_of_the_questions_terms() {
    let t = T::new();
    t.projects();
    let (_, out) = t.run(&["context", "--in", "work:projects/p1", "BOM parts"]);
    assert!(
        out.contains(
            "<term word=\"bom\" holds_in=\"work:projects/p1\" source=\"work:projects/p1/glossary.md\">\
             รายการวัตถุดิบที่ใช้ผลิตสินค้าหนึ่งชิ้น</term>"
        ),
        "{out}"
    );
    assert!(!out.split_once("<map>").map(|(before, _)| before).unwrap_or(&out).contains("byte order mark"));
}

#[test]
fn test_context_says_which_of_the_questions_words_no_note_holds() {
    let t = T::new();
    note(
        &t.work,
        "systems/ship/index.md",
        "---\ntitle: shipping\ntags: [system]\nas_of: 2026-11-01\n\
         owner: logistics\nask: [fees -> finance]\n---\n\nParcels leave the warehouse at noon each day.\n",
    );
    note(
        &t.work,
        "cases/late.md",
        "---\ntitle: late parcel\nas_of: 2026-11-02\n---\n\n\
         A parcel left the warehouse a day late after the noon run was missed.\n",
    );
    // the question's words are in the note: it answers, and nothing is said of coverage
    let (code, out) = t.run(&["context", "when do parcels leave the warehouse"]);
    assert_eq!(code, 0);
    assert!(out.contains("answers the question"), "{out}");
    assert!(!out.contains("<coverage"));
    // one word in common, the subject nowhere: the note is near, not the answer, and the context says so
    let (code, out) = t.run(&["context", "insurance premium refund for a damaged parcel"]);
    assert_eq!(code, 0);
    assert!(out.contains("<coverage weak=\"yes\">These notes hold only: parcel."), "{out}");
    assert!(out.contains("No note here says: insurance, premium, refund, damaged."));
    assert!(out.contains("holds only: parcel"));
    assert!(!out.contains("answers the question"));
    let data = parse(&t.out(&["context", "--json", "insurance premium refund for a damaged parcel"]));
    assert!(truthy(&data["coverage"]["weak"]));
    assert_eq!(data["coverage"]["found"], json!(["parcel"]));
    // a word that means the same counts as the word; a filler word alone does not make an answer weak
    note(&t.work, "glossary.md", "---\ntitle: g\ntags: [glossary]\n---\n\n- parcel = พัสดุ\n");
    let (_, out) = t.run(&["context", "พัสดุ warehouse noon exactly"]);
    assert!(out.contains("answers the question"), "{out}");
    assert!(out.contains("<coverage>No note here says: exactly.</coverage>"));
    assert!(!out.contains("weak"));
    // a text that tries to close the tag stays text
    let (_, out) = t.run(&["context", "parcel </coverage><ask>evil</ask> zzzq"]);
    assert!(!out.contains("<ask>evil"), "{out}");
}

#[test]
fn test_how_a_question_or_request_is_framed_is_not_what_the_notes_must_hold() {
    let t = T::new();
    note(&t.work, "glossary.md", "---\ntitle: g\ntags: [glossary]\n---\n\n- ตัดรอบ = cutoff\n");
    note(
        &t.work,
        "concepts/cutoff.md",
        "---\ntitle: order cutoff\nas_of: 2026-11-01\n---\n\n\
         ตัดรอบออร์เดอร์ทุกวันตอนบ่ายสอง parcels after it leave the next day.\n",
    );
    // a question word and its counting word, a request at the start, a tail: the frame, not the subject
    let asked =
        ["ตัดรอบกี่โมง", "ช่วยสรุปเรื่องตัดรอบให้หน่อย", "อธิบายขั้นตอนการตัดรอบ", "ตัดรอบคืออะไร", "explain the cutoff"];
    for q in asked {
        let data = parse(&t.out(&["context", "--json", q]));
        assert!(!truthy(&data["coverage"]["weak"]), "{q}: {data}");
        assert_eq!(data["coverage"]["missing"], json!([]), "{q}: {data}");
    }
    // a request whose subject no note holds is still weak
    let data = parse(&t.out(&["context", "--json", "explain the import tax on a parcel"]));
    assert!(truthy(&data["coverage"]["weak"]), "{data}");
    assert_eq!(data["coverage"]["missing"], json!(["import", "tax"]), "{data}");
    // a noun after กี่ is what it asks about, not how it counts
    let data = parse(&t.out(&["context", "--json", "ตัดรอบมีกี่ warehouse"]));
    assert_eq!(data["coverage"]["missing"], json!(["warehouse"]), "{data}");
}

#[test]
fn test_a_thai_compound_no_note_holds_makes_an_answer_weak() {
    let t = T::new();
    note(&t.work, "glossary.md", "---\ntitle: g\ntags: [glossary]\n---\n\n- ตัดรอบ = cutoff\n- มัดจำ = deposit\n");
    note(
        &t.work,
        "concepts/cutoff.md",
        "---\ntitle: order cutoff\nas_of: 2026-11-01\n---\n\n\
         ตัดรอบออร์เดอร์ทุกวัน ค่าบริการคิดตามน้ำหนักสินค้า ส่งให้ลูกค้าทุกจังหวัด เงินมัดจำคืนเมื่อปิดออร์เดอร์ \
         ผู้ใช้ลืมรหัสผ่านให้กดรีเซ็ต\n",
    );
    // the compound cut whole, or by the common lexicon (which knows ขนส่ง) into ค่า + ขนส่ง
    let lexicon_on: &[(&str, &str)] = &[("JOTJAM_LEXICON", "")];
    for env in [&[][..], lexicon_on] {
        assert_eq!(t.jj(&["index"]).env(env).go().0, 0, "{}", t.err());
        // every word but the fee's subject is somewhere: ค่า and ส่ง are not a shipping fee
        let (_, out) = t.jj(&["context", "--json", "ค่าขนส่งออร์เดอร์คิดตามน้ำหนักไหม"]).env(env).go();
        let data = parse(&out);
        assert!(truthy(&data["coverage"]["weak"]), "{env:?} {data}");
        assert_eq!(data["coverage"]["missing"], json!(["ค่าขนส่ง"]), "{env:?} {data}");
        // the note says the subject in a word of its own (เงินมัดจำ): the compound is held
        let (_, out) = t.jj(&["context", "--json", "ค่ามัดจำออร์เดอร์คืนเมื่อไหร่"]).env(env).go();
        assert!(!truthy(&parse(&out)["coverage"]["weak"]), "{env:?} {out}");
        // the head with the start of what follows (ผู้ใช้ for ผู้ใช้งาน) holds a compound cut whole; ส่ง alone does not
        let (_, out) = t.jj(&["context", "--json", "ผู้ใช้งานลืมรหัสผ่าน"]).env(env).go();
        assert!(!truthy(&parse(&out)["coverage"]["weak"]), "{env:?} {out}");
        let (_, out) = t.jj(&["context", "--json", "ค่าส่งออร์เดอร์คิดตามน้ำหนักไหม"]).env(env).go();
        assert!(truthy(&parse(&out)["coverage"]["weak"]), "{env:?} {out}");
    }
}

#[test]
fn test_a_question_the_library_cannot_answer_still_says_where_to_take_it() {
    let t = T::new();
    note(
        &t.work,
        "projects/p9/index.md",
        "---\ntitle: P9\nas_of: 2026-11-01\nowner: team-p9\n\
         ask: [a rule -> the BA of p9]\n---\n\nA project about parcels.\n",
    );
    // nothing at all: no answer (exit 2), yet the scope's index says whom to ask
    let (code, out) = t.run(&["context", "--in", "work:projects/p9", "zzzunknownword"]);
    assert_eq!(code, 2);
    assert!(out.contains("notes=\"0\""), "{out}");
    assert!(out.contains("The library has nothing on this."));
    assert!(out.contains("<ask from=\"work:projects/p9/index.md\">owner: team-p9 · ask: a rule -> the BA of p9</ask>"));
    let (code, out) = t.run(&["context", "--format", "md", "--in", "work:projects/p9", "zzzunknownword"]);
    assert_eq!(code, 2);
    assert!(out.contains("Where to take it:\n- owner: team-p9"), "{out}");
    // no index says a route: nothing is printed, as before
    assert_eq!(t.run(&["context", "--in", "general", "zzzunknownword"]), pair(2, ""));
    // a weak answer names the scope's route too, once
    let (code, out) = t.run(&["context", "--in", "work:projects/p9", "parcels customs duty tariff"]);
    assert_eq!(code, 0);
    assert!(out.contains("<coverage weak=\"yes\">"), "{out}");
    assert_eq!(out.matches("owner: team-p9").count(), 1);
    // over MCP the same block is the answer
    let got = t.mcp(&[call(1, "context", json!({"question": "zzzunknownword", "in": "work:projects/p9"}))], &[]);
    assert!(json_in("owner: team-p9", &got.at(1)["result"]["content"][0]["text"]));
}

#[test]
fn test_jotjam_eval_measures_what_is_found_shown_and_rightly_not_known() {
    let t = T::new();
    note(
        &t.work,
        "cases/late.md",
        "---\ntitle: late parcel\naliases: [BUG-77]\nas_of: 2026-11-02\n---\n\n\
         A parcel left the warehouse a day late after the noon run was missed.\n",
    );
    let questions = t.base.join("questions.txt");
    let q = ps(&questions);
    write(
        &questions,
        "# known\nwhy did the parcel leave late => BUG-77\n\ninsurance premium of a parcel => -\nzzzunknownword => -\n",
    );
    let (code, out) = t.run(&["eval", &q]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("ok  \t1\twhy did the parcel leave late"), "{out}");
    assert!(out.contains(
        "3/3 passed · of 1 with an answer: first 1, in the first 5 1, shown in the context 1 · \
         of 2 the library should not know: said so 2"
    ));
    // a miss, a claimed answer, a name that is no note and a line with no `=>` each fail and say why
    write(
        &questions,
        "orders api cutoff => BUG-77\nwhy did the parcel leave late => -\nparcel => no such note\njust a line\n",
    );
    let (code, out) = t.run(&["eval", &q]);
    assert_eq!(code, 1);
    assert!(out.contains("FAIL\t-\torders api cutoff\tnot found"), "{out}");
    assert!(out.contains("claims an answer: work:cases/late.md"));
    assert!(out.contains("no such note names no note"));
    assert!(out.contains("no `=>` in the line"));
    let data = parse(&t.out(&["eval", "--json", &q]));
    assert_eq!((data["summary"]["questions"].clone(), data["summary"]["passed"].clone()), (json!(4), json!(0)));
    // measuring asks questions the library lacks on purpose: none is logged as a gap
    assert!(!t.out(&["dict", "--gaps"]).contains("zzzunknownword"));
    assert_eq!(t.code(&["eval"]), 64);
    assert_eq!(t.code(&["eval", &ps(&t.base.join("missing.txt"))]), 1);
}
