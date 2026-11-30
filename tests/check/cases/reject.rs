//! jotjam reject: the owner's no to one proposal, in a terminal, with the nonce typed back (no terminal: inbox.rs).

use super::writing::{self, P};
use super::{Case, Module};
use crate::argv;
use crate::sample::Sample;
use std::path::Path;

fn setup(home: &Path, argv: &[String]) {
    writing::proposals(home);
    if writing::wanted(argv, &[]) {
        writing::shelves(home);
        writing::proposal(home, "plain", &format!("{P}-1"), "---\nnote: plain:index.md\nsource: no git here\n---\n\nplain\n", true);
        writing::write(home, "tree/_inbox", "a file\n");
    }
}

fn cases(_sample: &Sample) -> Vec<Case> {
    let mut out = Vec::new();
    for n in [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 20, 21, 22] {
        out.push(Case::new(argv!["reject", format!("shop:{P}-{n}")]));
    }
    for env in [&[("CLAUDECODE", "1")][..], &[("BRIDGE_HOP", "1")], &[("CLAUDECODE", ""), ("BRIDGE_HOP", "")]] {
        out.push(Case::new(argv!["reject", format!("shop:{P}-1")]).stdin("").env(env.iter().copied()));
    }
    let s = |x: &str| x.to_string();
    for words in [vec![format!("shop:{P}-99")], vec![s("shop:../index")], vec![s("shop:../../outside")], vec![s("x")],
                  vec![format!("nosuch:{P}-1")], vec![format!("general:{P}-1")], vec![format!("{P}-1")], vec![],
                  vec![format!("shop:{P}-1"), s("extra")], vec![s("shop:draft")], vec![s("shop:")], vec![s("shop:.hidden")],
                  vec![format!("shop:{P}-1.md")], vec![s("--help")], vec![format!("plain:{P}-1")], vec![format!("tree:{P}-1")],
                  vec![format!("up:{P}-1")]] {
        out.push(Case::new(argv!["reject", ..words]));
    }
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
