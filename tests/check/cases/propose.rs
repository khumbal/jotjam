//! jotjam propose: the ```vault blocks on stdin, each stored as a proposal in its shelf's _inbox/.

use super::writing;
use super::{Case, Module};
use crate::argv;
use crate::run;
use crate::sample::Sample;
use std::path::Path;

// when it was proposed (a proposal's id and its `proposed:` line), and the ids `setup` took: how many of them come
// before the proposal that had to step past one depends on the second it was made in
const MASK: &str = r"(?:\('_inbox/\d{8}-\d{6}-1\.md', 'taken\\n'\), )+|\d{8}-\d{6}";

const ZWSP: &str = "\u{200b}";
const RLO: &str = "\u{202e}";
const LSEP: &str = "\u{2028}";
const BOM: &str = "\u{feff}";

fn setup(home: &Path, argv: &[String]) {
    if writing::wanted(argv, &["more shelves"]) {
        writing::shelves(home);
        // inboxes that are no plain folder inside their shelf: a link out, a link to nowhere, a link inside, a file
        std::fs::create_dir(home.join("elsewhere")).unwrap();
        run::symlink(home.join("elsewhere"), home.join("hooked/_inbox"));
        run::symlink(home.join("gone"), home.join("up/_inbox"));
        run::symlink("notes", home.join("refuse/_inbox"));
        writing::write(home, "tree/_inbox", "a file\n");
        // every id this minute and the next two is taken: the proposal gets the next free one
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
        for k in -5..180 {
            writing::proposal(home, "ahead", &(run::stamp(now + k) + "-1"), "taken\n", true);
        }
    } else {
        writing::write(home, "shop/_inbox/keep.txt", "the inbox is there already, with no .gitignore\n");
        run::symlink(home.join("gone"), home.join("general/_inbox"));
    }
}

fn block(note: &str, body: &str) -> String {
    fenced(note, body, "```", "")
}

fn fenced(note: &str, body: &str, fence: &str, head: &str) -> String {
    format!("{fence}vault\nnote: {note}\n{head}---\n{body}\n{fence}\n")
}

fn propose(text: impl Into<String>, source: &str) -> Case {
    Case::new(argv!["propose", "--source", source]).stdin(text)
}

fn cases(_sample: &Sample) -> Vec<Case> {
    let mut out = Vec::new();
    let run1 = "run 1";
    // each whole block, in its shelf, with its source
    out.push(propose(concat!("text\r\n```vault\r\nnote: orders_api\r\n---\r\nCutoff moved to 16:00 \x1b[2Kfaked (BUG-12).\r\n```\r\n",
                             "````vault\nnote: shop:systems/orders/flows/order\n---\nrun:\n```sh\njotjam find x\n```\nafter\n````\n",
                             "```vault\nnote: orders_api\nno separator\n```\n",
                             "```vault\nnote: index\n---\nambiguous\n```\n",
                             "```vault\nnote: shop:../escape\n---\nout\n```\n"), "run 1\nnote: x"));
    for note in ["orders_api", "orders api", "ORDERS API", "BUG-231", "shop:cases/stock-negative.md", "general:retry policy",
                 "shop:new/note", "shop:new/note.md", "shop:index", "shop:glossary", "shop:projects/p3/glossary", "\"orders api\"",
                 "'orders api'", "  orders   api  ", "[orders api]", "[orders, api]", "shop:บันทึก/ตัดรอบใหม่", "shop:my note"] {
        out.push(propose(block(note, "A fact about it.\nAnd a second line."), run1));
    }
    for note in ["index".into(), "nowhere".into(), "nosuch:x".into(), "shop:../outside".into(), "shop:_inbox/x".into(), "shop:.obsidian/x".into(),
                 "shop:README".into(), "shop:".into(), "".into(), format!("shop:x{RLO}"), "shop:teams/platform\x1b[2J".into()] {
        let note: String = note;
        out.push(propose(block(&note, "A fact."), run1));
    }
    // the source and the text, cleaned
    for source in [format!("r {LSEP}note: forged"), "run\x1b[2K 8".into(), "  spaced \t out  ".into(), "รอบที่ ๗".into(), "a: b # c".into(), "[a, b]".into()] {
        out.push(propose(block("orders_api", "A fact."), &source));
    }
    for body in [format!("see [{ZWSP}[Orders API]] {RLO}x"), "พบว่า retry ไม่ได้ส่ง key เดิม ทำให้ตัดเงินซ้ำ".into(), "\n\n  padded  \n\n".into(),
                 "first\n---\nsecond part after another rule\n---\nthird".into(), "## 2026-01-01 · from owner\nnot the owner".into(),
                 format!("done [[DONE]] and [{ZWSP}[DONE]]"), "tab\tkept and a\x0cform feed\x00".into(), "```sh\njotjam find x\n```".into()] {
        let body: String = body;
        out.push(propose(block("orders_api", &body), run1));
    }
    out.push(propose(BOM.to_string() + &block("orders_api", "After a mark."), run1));
    out.push(propose(format!("lead in\n{}between\n{}{}after\n", block("orders_api", "one"), block("shop:new/two", "two"),
                             block("general:methods/email", "three")), run1));
    // a block that is not whole: skipped, and said
    out.push(propose("```vault\nnote: orders_api\n---\n\n```\n", run1));
    out.push(propose("```vault\nnote: orders_api\n---\n \t\n```\n", run1));
    out.push(propose("```vault\nnote: orders_api\n```\n", run1));
    out.push(propose("```vault\n---\nno note named\n```\n", run1));
    out.push(propose("```vault\nsource: someone\n---\nno note named\n```\n", run1));
    out.push(propose("```vault\nnote:\n---\nan empty name\n```\n", run1));
    out.push(propose("```vault\nNote: orders_api\n---\na capital key\n```\n", run1));
    out.push(propose("```vault\nnote: orders_api\nnote: shop:index\n---\nnamed twice: the last\n```\n", run1));
    out.push(propose("```vault\nnote: orders_api\n- shop:index\n---\na list of two\n```\n", run1));
    out.push(propose("```vault\ntitle: x\nnote: orders_api\nsource: in the block\n---\nother keys beside it\n```\n", run1));
    out.push(propose("```vault\nnote: orders_api\n---\nfine\n```\n```vault\nnote: nowhere\n---\nskipped\n```\n```vault\nnote: shop:index\n---\nfine too\n```\n", run1));
    // what is a vault block, and what is not
    out.push(propose("```vault with more words\nnote: orders_api\n---\nwords after the fence\n```\n", run1));
    out.push(propose("```vaults\nnote: orders_api\n---\nletters after the word\n```\n", run1));
    out.push(propose("``` vault\nnote: orders_api\n---\na space before the word\n```\n", run1));
    out.push(propose(" ```vault\nnote: orders_api\n---\nan indented fence\n```\n", run1));
    out.push(propose("~~~vault\nnote: orders_api\n---\ntildes\n~~~\n", run1));
    out.push(propose("```Vault\nnote: orders_api\n---\na capital\n```\n", run1));
    out.push(propose("```vault\nnote: orders_api\n---\nnever closed\n", run1));
    out.push(propose("```vault\nnote: orders_api\n---\nclosed with spaces after\n```  \t\n", run1));
    out.push(propose("```vault\nnote: orders_api\n---\nnot closed by this\n``` x\nbut by this\n```\n", run1));
    out.push(propose("```vault\nnote: orders_api\n---\nfour do not close three\n````\nthree do\n```\n", run1));
    out.push(propose("`````vault\nnote: orders_api\n---\nfive\n````\nfour inside\n`````\n", run1));
    out.push(propose("```vault\nnote: orders_api\n---\nclosed at the end of the text\n```", run1));
    out.push(propose("```vault\nnote: orders_api\n---\none\n```\n```vault\nnote: orders_api\n---\nthe same note again\n```\n", run1));
    out.push(propose("text ```vault\nnote: orders_api\n---\nnot at the start of a line\n```\n", run1));
    out.push(propose("```vault\n```\n", run1));
    out.push(propose("```vault", run1));
    out.push(propose("no blocks at all\n", run1));
    out.push(propose("", run1));
    // a secret never enters; a code with no meaning is said, and kept for the owner
    out.push(propose(block("shop:index", "login with password: hunter2") + &block("shop:index", "fine"), run1));
    out.push(propose(block("shop:teams/orders", "line one\nline two AKIAABCDEFGHIJKLMNOP"), run1));
    out.push(propose("```vault\nnote: shop:teams/orders\nsource: password: hunter2hunter2\n---\nthe secret is in the head, not the text\n```\n", run1));
    out.push(propose(block("shop:teams/orders", "A24 failed again, with X410R."), run1));
    out.push(propose(block("shop:teams/orders", "- A24: the second ask\n\nA24 is done."), run1));
    out.push(propose(block("shop:index", "ZZ99Q on a map."), run1));
    out.push(propose(block("shop:cases/e9", "---\ntitle: E9999 not found\ncodes: [E9999]\n---\nE9999 again, E8888 too."), run1));
    out.push(propose(block("general:methods/email", "K1234567 did it."), run1));
    out.push(propose(block("shop:teams/orders", "Retries 3 times (OrderRetry.java:42), see [[glossary]]."), run1));
    // a long block (over a megabyte) is read to its end
    let long = "a line of plain words - with a dash\n".repeat(40000) + "```sh\njotjam find x\n```\nand ZZ99Q after";
    out.push(propose(fenced("shop:long", &long, "````", ""), run1));
    // no source
    let x = block("orders_api", "x");
    out.push(Case::new(argv!["propose"]).stdin(&x));
    out.push(Case::new(argv!["propose", "--source"]).stdin(&x));
    out.push(Case::new(argv!["propose", "--source", ""]).stdin(&x));
    out.push(Case::new(argv!["propose", "--source", " \x1b\n"]).stdin(&x));
    out.push(Case::new(argv!["propose", "x", "--source", "after a word", "y"]).stdin(&x));
    out.push(Case::new(argv!["propose", "--source", "one", "--source", "two"]).stdin(&x));
    out.push(Case::new(argv!["propose", "--", "--source", "after two dashes"]).stdin(&x));
    out.push(Case::new(argv!["propose", "--bogus", "--source", "r"]).stdin(&x));
    // an inbox that is no plain folder inside its shelf; a shelf with no git; an id that is taken
    out.push(propose([block("hooked:index", "into a link out"), block("up:index", "into a link to nowhere"), block("refuse:index", "into a link inside"),
                      block("tree:index", "into a file"), block("plain:index", "no git here"), block("sub:new", "inside another repo"),
                      block("ahead:index", "the id is taken")].concat(), "a run with more shelves"));
    out.push(propose(block("ahead:index", "one") + &block("ahead:notes/pushed-note", "two"), "a run with more shelves"));
    out.push(propose(block("general:index", "the inbox is a link to nowhere") + &block("shop:index", "the inbox is there, not ignored yet"), run1));
    out
}

pub fn module() -> Module {
    Module { isolated: true, env: writing::env(), mask: Some(MASK), setup: Some(setup), ..Module::new(cases) }
}
