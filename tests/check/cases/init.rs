//! jotjam init: a new empty shelf, a git repo, registered — by the owner in a terminal (no terminal: tests/program/agent.rs).

use super::writing;
use super::{Case, Module};
use crate::argv;
use crate::run;
use crate::sample::Sample;
use std::path::Path;

fn setup(home: &Path, argv: &[String]) {
    std::fs::create_dir(home.join("empty-dir")).unwrap();
    std::fs::create_dir(home.join("real-dir")).unwrap();
    run::symlink(home.join("real-dir"), home.join("link-dir"));
    run::symlink(home.join("not-there-yet"), home.join("link-on"));
    writing::write(home, "full-dir/.hidden", "a dot file is a file\n");
    if argv.iter().any(|w| w == "bare-team") {
        // a registry whose last line has no line end
        let registry = home.join("registry");
        std::fs::write(&registry, run::read_text(&registry).trim_end_matches('\n')).unwrap();
    }
}

fn cases(_sample: &Sample) -> Vec<Case> {
    let mut out = Vec::new();
    for path in ["<home>/team-x", "~/team-x", "<home>/a/../team-y/", "<home>/x/y/z", "<home>//team//x/.", "<home>/empty-dir", "<home>/link-dir",
                 "<home>/link-dir/inside", "<home>/link-on", "<home>/shop", "<home>/full-dir", "~", "<home>/shop/projects/p9", "<home>/ชั้นใหม่"] {
        out.push(Case::new(argv!["init", "team-x", path]));
    }
    out.push(Case::new(argv!["init", "bare-team", "<home>/bare-team"]));
    out.push(Case::new(argv!["init", "1-2-3", "<home>/n"]));
    out.push(Case::new(argv!["init", "x", "<home>/x"]));
    // a name that is taken, or no name
    for name in ["shop", "general", "Bad Name", "UPPER", "-x", "", "team_x", "team.x", "ทีม", "team-x\n", " team-x", "shop:x"] {
        out.push(Case::new(argv!["init", name, "<home>/other"]));
    }
    out.push(Case::new(argv!["init", "team-x"]));
    out.push(Case::new(argv!["init"]));
    out.push(Case::new(argv!["init", "team-x", "<home>/team-x", "extra"]));
    out.push(Case::new(argv!["init", "--help"]));
    // an agent's run does not make one, even in a terminal
    for env in [&[("CLAUDECODE", "1")][..], &[("BRIDGE_HOP", "1")], &[("CLAUDECODE", ""), ("BRIDGE_HOP", "")]] {
        out.push(Case::new(argv!["init", "team-x", "<home>/team-x"]).stdin("").env(env.iter().copied()));
        out.push(Case::new(argv!["init", "shop", "<home>/other"]).stdin("").env(env.iter().copied()));
        out.push(Case::new(argv!["init", "Bad Name", "<home>/other"]).stdin("").env(env.iter().copied()));
    }
    out
}

pub fn module() -> Module {
    Module { isolated: true, tty: true, env: writing::env(), setup: Some(setup), ..Module::new(cases) }
}
