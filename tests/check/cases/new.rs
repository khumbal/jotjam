//! jotjam new: a note with the frontmatter skeleton, made by the owner in a terminal (no terminal: tests/program/writing.rs).

use super::writing;
use super::{Case, Module};
use crate::argv;
use crate::run;
use crate::sample::Sample;
use std::path::Path;

const RLO: &str = "\u{202e}";

fn setup(home: &Path, argv: &[String]) {
    std::fs::create_dir(home.join("elsewhere")).unwrap();
    run::symlink(home.join("elsewhere"), home.join("shop/out"));
    run::symlink("teams", home.join("shop/crew"));
    if writing::wanted(argv, &[]) {
        writing::shelves(home);
    }
}

fn cases(_sample: &Sample) -> Vec<Case> {
    let mut out = Vec::new();
    // the title as a file name
    let long = "x".repeat(200);
    for title in [&["monthly report"][..], &["monthly", "report"], &["  Monthly   Report  "], &["ประเภทข้อความ Teams ที่ถึงฉัน"], &["ตัดรอบ (cutoff) ใหม่!"],
                  &["v1.2 notes."], &["--- dashes ---"], &["...dots..."], &["!!!"], &["a/b\\c:d"], &["under_score and-dash"], &["UPPER lower"],
                  &["é ü ñ 日本語 ①"], &["a: b #c"], &["[[linked]]"], &["tab\there"], &[long.as_str()], &["README"], &["index"], &["glossary"]] {
        out.push(Case::new(argv!["new", "shop:projects/p1", ..title]));
    }
    // the folder
    for folder in ["shop:", "shop:/", "shop:concepts", "shop:concepts/", "shop:/concepts//deep/./er/", "shop:new/folder", "shop:concepts/../teams",
                   "shop:crew", "general:concepts", "general:", "shop:x.md", "shop:deep/_under", "shop:deep/.dot", "shop:_inbox", "shop:.obsidian",
                   "shop:../x", "shop:..", "shop:out", "shop:../general", "shop:บันทึก/ไทย", "shop:a b/c d",
                   "plain:notes", "sub:", "tree:notes"] {
        out.push(Case::new(argv!["new", folder, "a new idea"]));
    }
    out.push(Case::new(argv!["new", "shop:", "README"]));
    out.push(Case::new(argv!["new", "shop:sub", "README"]));
    out.push(Case::new(argv!["new", "shop:", "index"]));
    out.push(Case::new(argv!["new", "shop:teams", "platform"]));
    out.push(Case::new(argv!["new", "shop:teams", "Platform"]).case_sensitive()); // teams/platform.md is Platform.md where case folds
    out.push(Case::new(argv!["new", "shop:teams/", "  platform  "]));
    out.push(Case::new(argv!["new", "shop:concepts", "order cutoff"]));
    // no shelf, no title; what is no folder or title
    let rlo = format!("t{RLO}x");
    for words in [&["nowhere/x", "t"][..], &["x", "t"], &["nosuch:x", "t"], &[":x", "t"], &["shop", "t"], &["shop:concepts"], &[], &["shop:concepts", ""],
                  &["shop:concepts", "  "], &["general:concepts", "t\n---\nforged"], &["shop:con\x1b[2Jcepts", "t"], &["shop:concepts", rlo.as_str()],
                  &["shop:concepts\n", "t"], &["shop:concepts", "t\x7fx"], &["shop:concepts", "\u{feff}t"]] {
        out.push(Case::new(argv!["new", ..words]));
    }
    // words that are no option of new
    out.push(Case::new(argv!["new", "shop:concepts", "--bogus"]));
    out.push(Case::new(argv!["new", "shop:concepts", "a", "--force", "b"]));
    out.push(Case::new(argv!["new", "shop:concepts", "--help"]));
    out.push(Case::new(argv!["new", "shop:concepts", "--", "--title"]));
    out.push(Case::new(argv!["new", "shop:concepts", "a", "--", "b", "--c"]));
    out.push(Case::new(argv!["new", "--help"]));
    out.push(Case::new(argv!["new", "nowhere", "--bogus"]));
    // an agent's run does not make one, even in a terminal
    for env in [&[("CLAUDECODE", "1")][..], &[("BRIDGE_HOP", "1")], &[("CLAUDECODE", ""), ("BRIDGE_HOP", "")]] {
        out.push(Case::new(argv!["new", "shop:concepts", "a new idea"]).stdin("").env(env.iter().copied()));
        out.push(Case::new(argv!["new", "shop:teams", "platform"]).stdin("").env(env.iter().copied()));
        out.push(Case::new(argv!["new", "shop:../x", "t"]).stdin("").env(env.iter().copied()));
    }
    out
}

pub fn module() -> Module {
    Module { isolated: true, tty: true, env: writing::env(), setup: Some(setup), ..Module::new(cases) }
}
