//! jotjam accept: the owner's yes to one proposal, in a terminal, with the nonce typed back (no terminal: inbox.rs).

use super::writing::{self, P};
use super::{Case, Module};
use crate::argv;
use crate::sample::Sample;
use std::path::Path;

const ZWSP: &str = "\u{200b}";
const RLO: &str = "\u{202e}";

/// More proposals in shop's inbox: n → (the note it names, its source, its text).
fn more() -> Vec<(u32, &'static str, String, String)> {
    let m = |n, note, source: &str, text: &str| (n, note, source.to_string(), text.to_string());
    vec![
        m(30, "shop:teams/orders.md", "hand", "line one\nAKIAABCDEFGHIJKLMNOP\n"),
        m(31, "shop:teams/orders.md", "run 31", "Retries 3 times (OrderRetry.java:42), and `x()` Pay.kt:7.\n"),
        m(32, "shop:teams/orders.md", "run 32", "A24 failed again, ZZ99Q too; X410R ran.\n"),
        m(33, "shop:cases/e9.md", "run 33", "---\ntitle: E9999 not found\ncodes: [E9999]\n---\nE9999 again, E8888 too.\n"),
        m(34, "shop:../outside", "run 34", "out\n"),
        m(35, "shop:_inbox/x", "run 35", "in the inbox\n"),
        m(36, "shop:.obsidian/x", "run 36", "in a dot folder\n"),
        m(37, "shop:README", "run 37", "the shelf's readme\n"),
        m(38, "index", "run 38", "two notes by that name\n"),
        m(39, "nowhere", "run 39", "no note by that name\n"),
        m(40, "general:methods/email.md", "run 40", "another shelf's note\n"),
        m(41, "shop:evil", "run 41", "through a link out\n"),
        m(42, "shop:teams/platform.md", "run 42", "onto the owner's draft\n"),
        m(43, "shop:concepts/dangling", "run 43", "onto a link to nowhere\n"),
        m(44, "shop:บันทึก/ตัดรอบใหม่", "รอบที่ ๗", "ตัดรอบ (cutoff) เลื่อนเป็น 15:00 ตามที่คลังสินค้าแจ้ง\n"),
        m(45, "shop:glossary.md", "run 45", "- A24 : the second ask\n"),
        m(46, "orders api", "run 46", &format!("see [{ZWSP}[Orders API]] {RLO}x and [[DONE]]\n\x1b[2Jcleared?\n")),
        m(47, "BUG-231", "run 47", "By its alias.\n\n\nWith blank lines.\n\n"),
        m(48, "shop:newtop", "run 48", "A new note at the top of the shelf.\n"),
        m(49, "shop:teams/orders.md", "run 49", "- A24: the second ask\n\nA24 is done, see [[orders api]] and [[nowhere]].\n"),
        m(50, "shop:index.md", "run 50", "ZZ99Q on a map.\n"),
        m(51, "shop:teams/orders.md", "run\x1b[2K 51\nforged: yes", "The source is cleaned.\n"),
        m(52, "shop:teams/orders.md", "run 52", "password: hunter2hunter2\n"),
    ]
}

fn setup(home: &Path, argv: &[String]) {
    writing::proposals(home);
    for (n, note, source, text) in more() {
        writing::proposal(home, "shop", &format!("{P}-{n}"), format!("---\nnote: {note}\nsource: {source}\n---\n\n{text}"), true);
    }
    let shop = home.join("shop");
    let platform = shop.join("teams/platform.md");
    std::fs::write(&platform, crate::run::read_text(&platform) + "\nThe owner's draft line.\n").unwrap();
    writing::write(&shop, "staged.md", "---\ntitle: staged by the owner\n---\n\nStaged, not mine.\n");
    writing::git(&shop, &["add", "staged.md"]);
    writing::write(home, "outside.md", "---\ntitle: outside\n---\n\nkeep\n");
    crate::run::symlink(home.join("outside.md"), shop.join("evil.md"));
    crate::run::symlink(shop.join("nowhere.md"), shop.join("concepts/dangling.md"));
    writing::write(&shop, ".git/info/exclude", "evil.md\nconcepts/dangling.md\n");
    if writing::wanted(argv, &[]) {
        writing::shelves(home);
        for (shelf, note) in [("hooked", "hooked:notes/hooked-note.md"), ("up", "up:notes/pushed-note.md"), ("ahead", "ahead:index.md"),
                              ("refuse", "refuse:notes/labels.md"), ("plain", "plain:index.md"), ("sub", "sub:index.md"), ("tree", "tree:index.md")] {
            writing::proposal(home, shelf, &format!("{P}-1"), format!("---\nnote: {note}\nsource: run 1\n---\n\nR12 holds.\n"), true);
        }
        writing::proposal(home, "hooked", &format!("{P}-2"), "---\nnote: hooked:new/deep/folder/note\nsource: run 2\n---\n\nA new note the hook refuses.\n", true);
        writing::proposal(home, "up", &format!("{P}-2"), "---\nnote: up:new/note\nsource: run 2\n---\n\nsee [[glossary]] and [[pushed note]] and [[index]]\n", true);
        writing::proposal(home, "up", &format!("{P}-3"), "---\nnote: shop:teams/orders.md\nsource: run 3\n---\n\nfor another shelf\n", true);
    }
}

fn cases(_sample: &Sample) -> Vec<Case> {
    let mut out = Vec::new();
    let numbers = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 20, 21, 22].into_iter().chain(more().into_iter().map(|m| m.0));
    for n in numbers {
        out.push(Case::new(argv!["accept", format!("shop:{P}-{n}")]));
    }
    for env in [&[("CLAUDECODE", "1")][..], &[("BRIDGE_HOP", "1")], &[("CLAUDECODE", ""), ("BRIDGE_HOP", "")]] {
        out.push(Case::new(argv!["accept", format!("shop:{P}-1")]).stdin("").env(env.iter().copied()));
        out.push(Case::new(argv!["accept", format!("shop:{P}-32")]).stdin("").env(env.iter().copied()));
    }
    // an id that is no proposal's
    let s = |x: &str| x.to_string();
    for words in [vec![format!("shop:{P}-99")], vec![s("shop:../index")], vec![s("shop:../../outside")], vec![s("x")],
                  vec![format!("nosuch:{P}-1")], vec![format!("general:{P}-1")], vec![format!("{P}-1")], vec![],
                  vec![format!("shop:{P}-1"), s("extra")], vec![s("shop:draft")], vec![s("shop:")], vec![s("shop:.hidden")],
                  vec![format!("shop:{P}-1.md")], vec![format!("shop:{P}-1\n")], vec![s("shop:๒๐๒๖๑๑๒๓-๐๑๐๐๐๐-๑")],
                  vec![format!("shop:_inbox/{P}-1")], vec![format!(" shop:{P}-1")], vec![s("--help")]] {
        out.push(Case::new(argv!["accept", ..words]));
    }
    // a commit that fails keeps the proposal; a shelf with no repo of its own; an upstream
    for shelf in ["hooked", "up", "ahead", "refuse", "plain", "sub", "tree"] {
        out.push(Case::new(argv!["accept", format!("{shelf}:{P}-1")]));
    }
    out.push(Case::new(argv!["accept", format!("hooked:{P}-2")]));
    out.push(Case::new(argv!["accept", format!("up:{P}-2")]));
    out.push(Case::new(argv!["accept", format!("up:{P}-3")]));
    out
}

pub fn module() -> Module {
    Module {
        isolated: true,
        tty: true,
        env: writing::env(),
        mask: Some(writing::NONCE),
        setup: Some(setup),
        respond: Some(writing::answer),
        ..Module::new(cases)
    }
}
