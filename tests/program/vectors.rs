//! The meaning search, which a person turns on: off until then, and nothing changes; on, each note's passages are
//! embedded and a question finds the notes near it, the word search's after them. These run the toy embedder
//! (JOTJAM_EMBEDDER=toy: words hashed into a vector), so no model is downloaded; tests/embed.rs checks bge-m3 itself.

use crate::fixture::*;

/// A test's shelves with the toy embedder, and a model folder of its own that stays empty.
fn toy() -> T {
    let mut t = T::new();
    let models = t.base.join("models");
    t.env.push(("JOTJAM_EMBEDDER".into(), "toy".into()));
    t.env.push(("JOTJAM_MODEL_DIR".into(), ps(&models)));
    t
}

fn meaning_line(t: &T) -> Option<String> {
    t.err().lines().find(|l| l.starts_with("jotjam: found by meaning too:")).map(str::to_string)
}

#[test]
fn test_the_meaning_search_is_off_until_turned_on() {
    let t = toy();
    let (code, out) = t.run(&["vectors"]);
    assert_eq!(code, 0, "{}", t.err());
    assert!(out.starts_with("the meaning search is off\n"), "{out}");
    let before = t.out(&["find", "--json", "cutoff", "price"]);
    assert_eq!(meaning_line(&t), None);
    // `status` made the store, empty and off: searches are what they were
    assert_eq!(t.out(&["find", "--json", "cutoff", "price"]), before);
    assert_eq!(meaning_line(&t), None);
}

#[test]
fn test_turned_on_every_note_is_embedded_and_a_question_finds_them_by_meaning() {
    let t = toy();
    let (code, out) = t.run(&["vectors", "on"]);
    assert_eq!(code, 0, "{}", t.err());
    assert!(out.contains(" notes embedded · "), "{out}");
    let status = t.out(&["vectors", "status"]);
    assert!(status.starts_with("the meaning search is on\n"), "{status}");
    let notes = status.lines().find(|l| l.starts_with("notes")).unwrap().to_string();
    let words: Vec<&str> = notes.split_whitespace().collect();
    assert_eq!(words[1], words[3], "every note has vectors: {notes}");
    let found = refs(&t.out(&["find", "cutoff", "price"]));
    assert_eq!(found[0], "general:concepts/order-cutoff.md");
    assert!(meaning_line(&t).is_some_and(|l| l.contains("general:concepts/order-cutoff.md")), "{}", t.err());
    // building again has nothing to do
    let again = t.out(&["vectors", "build"]);
    assert!(again.starts_with("0 notes embedded"), "{again}");
}

#[test]
fn test_a_note_named_by_the_question_stays_first() {
    let t = toy();
    note(&t.general, "concepts/order-api-history.md",
         "---\ntitle: history of the orders api\n---\n\nThe orders api, orders api, api of orders: its history.\n");
    t.run(&["vectors", "on"]);
    // the alias names one note; another holds the words more often
    assert_eq!(refs(&t.out(&["find", "orders api"]))[0], "work:systems/orders/services/orders-api.md");
}

#[test]
fn test_a_changed_note_is_embedded_again_by_the_next_search_or_by_a_build() {
    let t = toy();
    t.run(&["vectors", "on"]);
    note(&t.personal, "projects/side-tool.md", "# side tool\n\nA ledger reconciler for the warehouse.\n");
    // a search with no time to embed: the note's vectors are of its old text, its words still find it
    let no_time = [("JOTJAM_VECTORS_FRESH", "0")];
    let (_, out) = t.jj(&["find", "ledger", "warehouse"]).env(&no_time).go();
    assert_eq!(meaning_line(&t), None, "its vectors are of its old text");
    assert!(refs(&out).contains(&"personal:projects/side-tool.md".to_string()), "its words still find it");
    let (_, status) = t.jj(&["vectors"]).env(&no_time).go();
    assert!(status.contains("`jotjam vectors build` embeds the rest"), "{status}");
    // the next search embeds it, within its few seconds
    t.out(&["find", "ledger", "warehouse"]);
    assert!(meaning_line(&t).is_some_and(|l| l.contains("personal:projects/side-tool.md")), "{}", t.err());
    assert!(t.out(&["vectors", "build"]).starts_with("0 notes embedded"));
    // or a build does
    note(&t.personal, "projects/side-tool.md", "# side tool\n\nA ledger reconciler, retired.\n");
    let (code, out) = t.jj(&["vectors", "build"]).env(&no_time).go();
    assert_eq!(code, 0, "{}", t.err());
    assert!(out.starts_with("1 notes embedded"), "{out}");
}

#[test]
fn test_many_notes_changed_wait_for_a_build() {
    let t = toy();
    t.run(&["vectors", "on"]);
    for i in 0..17 {
        note(&t.general, &format!("ledger/l{i}.md"), &format!("---\ntitle: ledger {i}\n---\n\nA ledger of the warehouse.\n"));
    }
    t.out(&["find", "ledger", "warehouse"]);
    assert_eq!(meaning_line(&t), None, "a search does not embed seventeen notes");
    let (_, out) = t.run(&["vectors", "build"]);
    assert!(out.starts_with("17 notes embedded"), "{out}");
    t.out(&["find", "ledger", "warehouse"]);
    assert!(meaning_line(&t).is_some(), "{}", t.err());
}

#[test]
fn test_a_note_with_no_vectors_yet_keeps_the_place_its_words_gave_it() {
    let t = toy();
    note(&t.general, "depot/ledger.md", "---\ntitle: depot ledger\n---\n\nThe depot ledger.\n");
    t.run(&["vectors", "on"]);
    // written since, and no time to embed it: the meaning search has no verdict on it
    note(&t.general, "depot/reconciler.md",
         "---\ntitle: ledger reconciler\n---\n\n## How\n\nThe reconciler checks the depot ledger: reconciler, depot, ledger.\n");
    let no_time = [("JOTJAM_VECTORS_FRESH", "0")];
    let (_, out) = t.jj(&["find", "--in", "general:depot", "depot ledger reconciler"]).env(&no_time).go();
    assert!(meaning_line(&t).is_some_and(|l| l.contains("general:depot/ledger.md")), "{}", t.err());
    assert_eq!(refs(&out)[0], "general:depot/reconciler.md", "{out}");
    let (_, out) = t.jj(&["context", "--in", "general:depot", "depot ledger reconciler"]).env(&no_time).go();
    assert!(out.contains("The reconciler checks the depot ledger"), "{out}");
    assert!(!out.contains("weak=\"yes\""), "{out}");
}

#[test]
fn test_below_the_floor_a_thai_run_held_only_in_part_is_not_an_answer() {
    let t = toy();
    note(&t.general, "zoo/quagga.md", "---\ntitle: paddock\n---\n\nThe quagga herd กขคงจฉชซ grazes.\n");
    t.run(&["vectors", "on"]);
    // nothing reaches the floor, and the note has all but two letters of the run: too few to name as missing
    let floor = [("JOTJAM_VECTOR_FLOOR", "2")];
    let (_, out) = t.jj(&["context", "--json", "--in", "general:zoo", "quagga กขคงจฉชซฌญ"]).env(&floor).go();
    assert!(out.contains("\"missing\":[]"), "{out}");
    assert!(out.contains("\"weak\":true"), "{out}");
}

#[test]
fn test_a_question_a_note_says_it_answers_finds_it_by_meaning() {
    let t = toy();
    // the answer is long and in other words: the section as a whole is far from the question, the question is not
    note(&t.general, "zoo/paddock.md",
         "---\ntitle: north paddock\n---\n\nThe herd grazes.\n\n### ตอบคำถาม\n\n\
          - where do zebras eat → the striped animals feed behind the long barn every morning before the keepers \
          open the gate, then again late in the afternoon once the visitors have gone home for the day\n\
          - how tall is the fence => two rails → about a metre, set by the old survey of the whole northern field \
          that the first keepers drew up when the ground was cleared\n\
          ```text\n- boulder lantern => pebble\n```\n");
    note(&t.general, "zoo/barn.md", "---\ntitle: long barn\n---\n\nThe barn stores hay.\n");
    t.run(&["vectors", "on"]);
    t.out(&["find", "--in", "general:zoo", "where do zebras eat"]);
    assert!(meaning_line(&t).is_some_and(|l| l.contains("general:zoo/paddock.md")), "{}", t.err());
    // the question ends at the first arrow of either kind
    t.out(&["find", "--in", "general:zoo", "how tall is the fence"]);
    assert!(meaning_line(&t).is_some_and(|l| l.contains("general:zoo/paddock.md")), "{}", t.err());
    // a fenced code block inside the section is not embedded as a bare question
    t.out(&["find", "--in", "general:zoo", "boulder lantern"]);
    assert_eq!(meaning_line(&t), None, "{}", t.err());
    // a floor a run sets holds for a stored question too
    t.jj(&["find", "--in", "general:zoo", "where do zebras eat"]).env(&[("JOTJAM_VECTOR_FLOOR", "2")]).go();
    assert_eq!(meaning_line(&t), None, "{}", t.err());
}

#[test]
fn test_a_note_that_lists_its_questions_is_only_near_a_question_it_does_not_list() {
    let t = toy();
    note(&t.general, "zoo/paddock.md",
         "---\ntitle: north paddock\n---\n\nThe quagga herd grazes near the old stone wall by the river.\n\n\
          ### ตอบคำถาม\n\n- where do zebras eat → behind the long barn\n");
    t.run(&["vectors", "on"]);
    // its text holds the words, a little near; none of its questions is this one
    let out = t.out(&["context", "--json", "--in", "general:zoo", "quagga wall"]);
    assert!(out.contains("general:zoo/paddock.md") && out.contains("\"weak\":true"), "{out}");
    // a word written as a program writes it, which the note holds: no list foresees those
    note(&t.general, "zoo/gate.md",
         "---\ntitle: east gate\n---\n\nThe latch field gateLatchState is read by the keepers near the old wall.\n\n\
          ### ตอบคำถาม\n\n- who opens the gate → the keepers\n");
    let out = t.out(&["context", "--json", "--in", "general:zoo", "gateLatchState wall"]);
    assert!(out.contains("general:zoo/gate.md") && out.contains("\"weak\":false"), "{out}");
    // the same letters typed as a plain word are no such word
    let out = t.out(&["context", "--json", "--in", "general:zoo", "gatelatchstate wall"]);
    assert!(out.contains("\"weak\":true"), "{out}");
    // a question it lists
    let out = t.out(&["context", "--json", "--in", "general:zoo", "where do zebras eat"]);
    assert!(out.contains("general:zoo/paddock.md") && out.contains("\"weak\":false"), "{out}");
}

#[test]
fn test_a_note_gone_takes_its_vectors_with_it() {
    let t = toy();
    note(&t.general, "concepts/refunds.md", "---\ntitle: refunds\n---\n\nA refund goes back to the card in five days.\n");
    t.run(&["vectors", "on"]);
    let passages = |t: &T| -> i64 {
        let status = t.out(&["vectors"]);
        let line = status.lines().find(|l| l.starts_with("passages")).unwrap().to_string();
        line.split_whitespace().nth(1).unwrap().parse().unwrap()
    };
    let was = passages(&t);
    std::fs::remove_file(t.general.join("concepts/refunds.md")).unwrap();
    t.run(&["vectors", "build"]);
    assert_eq!(passages(&t), was - 1);
}

#[test]
fn test_the_meaning_search_keeps_to_the_scope() {
    let t = toy();
    note(&t.personal, "projects/cutoff-poc.md", "---\ntitle: cutoff poc\n---\n\nThe cutoff, tried.\n");
    note(&t.general, "concepts/cutoff-history.md", "---\ntitle: cutoff history\n---\n\nThe cutoff, before.\n");
    t.run(&["vectors", "on"]);
    t.out(&["find", "cutoff"]);
    let everywhere = meaning_line(&t).unwrap_or_default();
    assert!(everywhere.contains("general:concepts/cutoff-history.md"), "{}", t.err());
    t.out(&["find", "--in", "personal", "cutoff"]);
    let line = meaning_line(&t).unwrap_or_default();
    assert!(line.contains("personal:projects/cutoff-poc.md"), "{}", t.err());
    assert!(!line.contains("general:") && !line.contains("work:"), "{line}");
}

#[test]
fn test_off_for_one_run_and_off_for_good() {
    let t = toy();
    t.run(&["vectors", "on"]);
    t.jj(&["find", "cutoff", "price"]).env(&[("JOTJAM_VECTORS", "off")]).go();
    assert_eq!(meaning_line(&t), None);
    let (code, out) = t.run(&["vectors", "off"]);
    assert_eq!(code, 0);
    assert!(out.starts_with("the meaning search is off;"), "{out}");
    t.out(&["find", "cutoff", "price"]);
    assert_eq!(meaning_line(&t), None);
    // on again: the vectors were kept
    let (_, out) = t.run(&["vectors", "on"]);
    assert!(out.starts_with("0 notes embedded"), "{out}");
}

#[test]
fn test_a_context_and_eval_ask_the_meaning_too() {
    let t = toy();
    t.run(&["vectors", "on"]);
    let (code, out) = t.run(&["context", "cutoff", "price"]);
    assert_eq!(code, 0, "{}", t.err());
    assert!(out.contains("concepts/order-cutoff.md"), "{out}");
    let cases = t.base.join("cases.txt");
    write(&cases, "cutoff price => order cutoff\n");
    let (code, out) = t.run(&["eval", &ps(&cases)]);
    assert_eq!(code, 0, "{out}\n{}", t.err());
}

#[test]
fn test_a_word_no_note_found_by_meaning_writes_is_named_for_the_next_search() {
    let t = toy();
    note(
        &t.work,
        "decisions/fresh-session.md",
        "---\ntitle: a task opens a fresh session\nas_of: 2026-11-01\n---\n\n\
         How to open a session: each new task opens a fresh session of its own.\n",
    );
    t.run(&["vectors", "on"]);
    // the note is found by meaning and counts as the answer, yet it never writes tmux: said, not judged
    let data = parse(&t.out(&["context", "--json", "how to open a new tmux session"]));
    assert!(!truthy(&data["coverage"]["weak"]), "{data}");
    assert_eq!(data["coverage"]["unsaid"], serde_json::json!(["tmux"]), "{data}");
    let out = t.out(&["context", "how to open a new tmux session"]);
    assert!(out.contains("Found by meaning; no note here writes: tmux."), "{out}");
    // every word written: nothing to say
    let data = parse(&t.out(&["context", "--json", "how to open a fresh session"]));
    assert!(data["coverage"].get("unsaid").is_none(), "{data}");
}

#[test]
fn test_without_its_model_nothing_is_built_and_nothing_downloaded() {
    let mut t = T::new();
    t.env.push(("JOTJAM_MODEL_DIR".into(), ps(&t.base.join("models"))));
    let (code, _) = t.run(&["vectors", "build"]);
    assert_eq!(code, 1);
    assert!(t.err().contains("there is no model in") && t.err().contains("`jotjam vectors on` fetches it"), "{}", t.err());
    assert!(!t.base.join("models").exists());
    let status = t.out(&["vectors"]);
    assert!(status.contains("not fetched"), "{status}");
}

#[test]
fn test_an_index_in_memory_has_nowhere_to_keep_vectors() {
    let t = toy();
    let (code, _) = t.jj(&["vectors", "on"]).env(&[("JOTJAM_CACHE", "off")]).go();
    assert_eq!(code, 1);
    assert!(t.err().contains("JOTJAM_CACHE=off"), "{}", t.err());
}

#[test]
fn test_a_prompt_hook_recalls_by_words_alone() {
    let t = toy();
    t.run(&["vectors", "on"]);
    let event = r#"{"session_id": "s1", "prompt": "what is the order cutoff?"}"#;
    let (code, _) = t.jj(&["recall", "--hook"]).stdin(event).go();
    assert_eq!(code, 0);
    assert_eq!(meaning_line(&t), None);
}

#[test]
fn test_multi_query_context_fuses_multiple_angles_and_topics() {
    let t = toy();
    note(
        &t.general,
        "zoo/paddock.md",
        "---\ntitle: north paddock\n---\n\nThe striped animals feed behind the long barn.\n\n\
         ### ตอบคำถาม\n\n- where do zebras eat → behind the long barn\n",
    );
    note(
        &t.general,
        "zoo/pool.md",
        "---\ntitle: cold pool\n---\n\nPenguins swim in chilled water at four degrees.\n\n\
         ### ตอบคำถาม\n\n- how cold is the penguin pool → four degrees celsius\n",
    );
    note(
        &t.general,
        "zoo/shed.md",
        "---\ntitle: garden shed\n---\n\nA routine broom and bucket hang by the shed door.\n",
    );
    t.run(&["vectors", "on"]);
    // An indirect primary question fused with two explicit sub-queries surfaces both answering notes,
    // drops word-only stragglers ("routine" in shed.md), and is not weak
    let (code, out) = t.run(&[
        "context",
        "--json",
        "--in",
        "general:zoo",
        "--also",
        "where do zebras eat",
        "--also",
        "how cold is the penguin pool",
        "daily animal care routine",
    ]);
    assert_eq!(code, 0, "{}", t.err());
    assert!(out.contains("general:zoo/paddock.md") && out.contains("general:zoo/pool.md"), "{out}");
    assert!(!out.contains("\"n\":3,\"why\":[\"answers the question\"]"), "straggler is no seed: {out}");
    assert!(out.contains("\"weak\":false"), "{out}");
    // A pre-upgrade store missing QUESTION_PART pieces for an unchanged note repairs them on `vectors build`
    let vdb = rusqlite::Connection::open(t.base.join("cache").join("vectors.sqlite")).unwrap();
    vdb.execute("delete from piece where part >= 10000", []).unwrap();
    drop(vdb);
    let (_, rebuilt) = t.run(&["vectors", "build"]);
    assert!(rebuilt.starts_with("2 notes embedded"), "{rebuilt}");
    // When every sub-query misses the floor on notes that list their questions, coverage stays weak
    let (_, out) = t
        .jj(&["context", "--json", "--in", "general:zoo", "--also", "striped chilled", "barn water"])
        .env(&[("JOTJAM_VECTOR_FLOOR", "2")])
        .go();
    assert!(out.contains("\"weak\":true"), "{out}");
    // Rule 4 (src/verdict.rs): a single query below the floor whose words happen to appear in a note with
    // stored questions (not naming the note or an identifier) is still weak
    let (_, out) = t
        .jj(&["context", "--json", "--in", "general:zoo", "striped barn"])
        .env(&[("JOTJAM_VECTOR_FLOOR", "2")])
        .go();
    assert!(out.contains("general:zoo/paddock.md") && out.contains("\"weak\":true"), "{out}");
}
