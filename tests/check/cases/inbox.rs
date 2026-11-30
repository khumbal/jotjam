//! jotjam inbox: the proposals that wait. And the owner's commands (accept, reject, new, init) with no terminal: none
//! of them writes (their cases in a terminal are in their own files).

use super::writing::{self, P};
use super::{Case, Module};
use crate::argv;
use crate::sample::Sample;
use std::path::Path;

fn setup(home: &Path, argv: &[String]) {
    if argv.iter().any(|w| w == "empty") {
        return;
    }
    writing::proposals(home);
    if writing::wanted(argv, &["more shelves"]) {
        writing::shelves(home);
        writing::proposal(home, "plain", &format!("{P}-1"), "---\nnote: plain:index.md\nsource: no git here\n---\n\nplain\n", true);
        writing::proposal(home, "up", &format!("{P}-2"), "---\nnote: up:index.md\nsource: run 2\n---\n\nup\n", false);
        writing::write(home, "tree/_inbox", "a file\n");
    }
}

fn cases(_sample: &Sample) -> Vec<Case> {
    let mut out = vec![
        Case::new(argv!["inbox"]),
        Case::new(argv!["inbox", "empty"]),
        Case::new(argv!["inbox", "more shelves"]),
        Case::new(argv!["inbox", "--json", "--in", "shop"]),
    ];
    // the owner's commands, with no terminal
    for words in [argv!["accept", format!("shop:{P}-1")], argv!["accept", format!("shop:{P}-2")], argv!["accept", format!("shop:{P}-4")],
                  argv!["reject", format!("shop:{P}-1")], argv!["reject", format!("shop:{P}-5")], argv!["accept", format!("shop:{P}-11")],
                  argv!["accept", format!("shop:{P}-99")], argv!["accept"], argv!["reject"], argv!["reject", "shop:draft"],
                  argv!["accept", format!("general:{P}-1")], argv!["new", "shop:concepts", "a new idea"], argv!["new", "shop:../x", "t"],
                  argv!["new", "shop:teams", "platform"], argv!["new", "nowhere/x", "t"], argv!["new", "shop:concepts"],
                  argv!["new", "shop:concepts", "--bogus"], argv!["init", "team-x", "<home>/team-x"], argv!["init", "Bad Name", "<home>/bad"],
                  argv!["init", "shop", "<home>/other"], argv!["init", "team-x"]] {
        out.push(Case::new(words.clone()));
        out.push(Case::new(words).stdin("ab12\n").env([("CLAUDECODE", "1")]));
    }
    out
}

pub fn module() -> Module {
    Module { isolated: true, env: writing::env(), setup: Some(setup), ..Module::new(cases) }
}
