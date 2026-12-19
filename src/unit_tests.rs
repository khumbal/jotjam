//! The small pure functions, each by what it returns: `cargo test`. What the jotjam does as a program is tested from
//! outside, in tests/program/; a test there that shows one of these only in part says so and points here.

use crate::base::{parse, Val};
use crate::codes::identifiers;
use crate::common::clean;
use crate::lint::secrets_in;
use crate::pages::{atlas_pct, atlas_shade, atlas_weak, AtlasRow};
use crate::text::{glossary_entries, norm, phrase, refs_in, stem, terms};
use std::collections::{BTreeSet, HashMap};

fn word(text: &str) -> Option<Val> {
    Some(Val::S(text.to_string()))
}

#[test]
fn frontmatter_reads_inline_and_block_lists_quotes_crlf_and_bom() {
    let (meta, body) = parse(
        "---\ntitle: orders api\naliases: [orders_api, order api]\ntags: [billing]\nas_of: 2026-11-01\nowner: BE\n---\n\n\
         Order service. Cutoff rules in [[general:order cutoff]]. Done marker: [[DONE]].\n",
    );
    assert_eq!(meta.list("aliases"), ["orders_api", "order api"]);
    assert_eq!(meta.get("owner").cloned(), word("BE"));
    assert!(body.starts_with("Order service."));
    let (meta, body) = parse("\u{feff}---\r\ntitle: \"a: b\"\r\naliases:\r\n  - x\r\n  - \"y\"\r\n---\r\nbody\r\n");
    assert_eq!(meta.get("title").cloned(), word("a: b"));
    assert_eq!(meta.list("aliases"), ["x", "y"]);
    assert_eq!(body, "body\n");
    // a line of four dashes does not end the frontmatter
    let (meta, body) = parse("---\ntitle: t\n----\nnot the end\n---\nbody");
    assert_eq!(meta.0, [("title".to_string(), Val::S("t".into()))]);
    assert_eq!(body, "body");
    // values a header quotes come back as they were given
    let (meta, _) = parse("---\ntitle: \"a: b #c\"\naliases:\n- \"#BUG-33\"\n- \"say \\\"hi\\\" \\\\ there\"\n- \"[x]\"\n---\n");
    assert_eq!(meta.get("title").cloned(), word("a: b #c"));
    assert_eq!(meta.list("aliases"), ["#BUG-33", "say \"hi\" \\ there", "[x]"]);
    // a comma inside a quoted item of an inline list does not cut it; a quote that never closes is no quote
    let (meta, _) = parse(
        "---\nsources: [\"RULES.md § 2, paragraph 'the lead\\\"s', at main\", 'x, y', it's, z]\naliases: [\"a, b, c]\n---\n",
    );
    assert_eq!(meta.list("sources"), ["RULES.md § 2, paragraph 'the lead\"s', at main", "x, y", "it's", "z"]);
    assert_eq!(meta.list("aliases"), ["\"a", "b", "c"]);
}

#[test]
fn identifiers_are_the_words_a_program_or_a_tracker_writes() {
    assert_eq!(
        identifiers(
            "creditCard.transactionDate A4 Q5 E-BADMAKERID !784 FL-51 OrderPolicy.java tx120r HTML ok ตัดรอบ \
             ORDER_SUBMITTED."
        ),
        ["creditCard", "transactionDate", "E-BADMAKERID", "!784", "FL-51", "OrderPolicy.java", "tx120r", "HTML",
         "ORDER_SUBMITTED"]
    );
}

#[test]
fn thai_typed_many_ways_reads_one_way() {
    // nikhahit and sara aa for sara am; sara e twice for sara ae; a zero-width space inside a word; a tone mark
    // typed twice; a tone mark typed before the vowel above
    let typed = ["\u{e17}\u{e4d}\u{e32}", "\u{e40}\u{e40}\u{e01}\u{e49}", "ตัด\u{200b}รอบ", "\u{e01}\u{e35}\u{e48}\u{e48}",
                 "\u{e01}\u{e48}\u{e34}\u{e19}"];
    let read = ["\u{e17}\u{e33}", "\u{e41}\u{e01}\u{e49}", "ตัดรอบ", "\u{e01}\u{e35}\u{e48}", "\u{e01}\u{e34}\u{e48}\u{e19}"];
    assert_eq!(typed.map(norm), read.map(String::from));
    assert_eq!(norm("plain text"), "plain text");
}

#[test]
fn word_forms_meet() {
    let stems = |words: &[&str]| words.iter().map(|w| stem(w)).collect::<BTreeSet<String>>();
    assert_eq!(stems(&["price", "priced", "pricing", "prices"]), BTreeSet::from(["pric".to_string()]));
    assert_eq!(stems(&["retry", "retries", "retried", "retrying"]), BTreeSet::from(["retry".to_string()]));
}

#[test]
fn an_atlas_cell_says_its_share_and_shades_by_what_it_says() {
    let notes = |n: usize| vec!["n".to_string(); n];
    let row = AtlasRow { folder: "s:f".into(), notes: 200, cells: [notes(41), notes(101), notes(0), notes(0)] };
    assert_eq!([0, 1, 2].map(|k| atlas_pct(&row, k)), [20, 50, 0]);     // 20.5 and 50.5 round to even
    let row = AtlasRow { folder: "s:f".into(), notes: 300, cells: [notes(1), notes(0), notes(0), notes(0)] };
    assert_eq!(atlas_pct(&row, 0), 1);                                   // a cell with a note never says 0%
    assert_eq!([1, 20, 21, 50, 51, 100].map(atlas_shade), [15, 15, 35, 35, 60, 60]);
    let (x, y) = ("x".to_string(), "y".to_string());
    let row = AtlasRow { folder: "s:f".into(), notes: 2, cells: [vec![], vec![x.clone(), y], vec![], vec![x]] };
    assert_eq!(atlas_weak(&row), 2);                                     // each note once
}

#[test]
fn ordinary_prose_about_passwords_is_not_a_secret() {
    for line in ["password: Required", "รหัสผ่าน: ต้องเปลี่ยนทุก 90 วัน", "DB_PASSWORD=${DB_PASS}", "api_key: <redacted>",
                 "secret: true", "https://example.com/a@b"] {
        assert!(secrets_in(line).is_empty(), "{line}");
    }
    let token = format!("ghp_{}", "a".repeat(36));
    for line in ["password: hunter2", "client_secret: 9f8e7d6c5b", "postgres://app:s3cr3t@db/x", "AKIAABCDEFGHIJKLMNOP",
                 token.as_str(), "-----BEGIN OPENSSH PRIVATE KEY-----"] {
        assert_eq!(secrets_in(line).len(), 1, "{line}");
    }
    assert_eq!(secrets_in("fine\npassword: hunter2\nfine\n").iter().map(|(line, _)| *line).collect::<Vec<_>>(), [2]);
}

#[test]
fn the_ids_a_note_mentions_are_tickets_and_merge_requests() {
    assert_eq!(refs_in(&[], "see PAY-1043, orders-api!34, MR-7 and !12\n```\nNOT-1\n```\n"),
               ["MR-7", "ORDERS-API!34", "PAY-1043"]);
    assert_eq!(refs_in(&["BUG-12".to_string()], "nothing here"), ["BUG-12"]);     // a source counts too
}

#[test]
fn marks_that_hide_or_turn_text_are_taken_out() {
    // left-to-right mark, word joiner, Arabic letter mark; zero width no-break space, Mongolian vowel separator
    assert_eq!(clean("a\u{200e}b\u{2060}c\u{061c}"), "abc");
    assert_eq!(clean("a\u{feff}b\u{180e}c"), "abc");
    assert_eq!(clean("\u{feff}one\r\ntwo \u{1b}[2K\n"), "one\ntwo [2K\n");
}

#[test]
fn the_shipped_lexicon_keeps_each_word_to_one_line() {
    let text = include_str!("../library/lexicon.md");
    let (groups, _) = glossary_entries(text);
    assert!(groups.len() > 150, "{} groups", groups.len());
    let mut lines: HashMap<String, usize> = HashMap::new();
    for (k, (group, _)) in groups.iter().enumerate() {
        for w in group.iter().map(|x| phrase(x)).collect::<BTreeSet<String>>() {
            assert!(w.chars().count() >= 2 && !terms(&w).is_empty(), "{w:?} is too short or holds no term");
            if let Some(first) = lines.insert(w.clone(), k) {
                panic!("{w:?} is on two lines: {} / {}", groups[first].0[0], group[0]);
            }
        }
    }
    assert!(secrets_in(text).is_empty());
}
