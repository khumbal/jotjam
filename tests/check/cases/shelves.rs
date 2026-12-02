//! jotjam shelves.

use super::{Case, Module};
use crate::argv;
use crate::run;
use crate::sample::Sample;
use std::path::PathBuf;

/// A registry of its own, for a case that lists other shelves than the sample's.
fn registry(text: &str) -> PathBuf {
    let folder = run::mkdtemp("jotjam-parity-shelves-");
    std::fs::write(folder.join("shelves"), text).unwrap();
    folder.join("shelves")
}

fn cases(_sample: &Sample) -> Vec<Case> {
    let mut out = Vec::new();
    // it takes no words, and says nothing of the ones it is given
    for words in [&["shelves"][..], &["shelves", "x"], &["shelves", "--help"], &["shelves", "--json"], &["shelves", "--", "x"]] {
        out.push(Case::new(argv![..words]));
    }
    // no registry at all, and one that lists nothing: an index of its own (in memory), never the other cases'
    let alone = ("JOTJAM_CACHE", "off");
    out.push(Case::new(argv!["shelves"]).stdin("").env([alone, ("JOTJAM_SHELVES", "/nonexistent/jotjam//shelves/")]));
    let none = registry("# none yet\nBad Name = /tmp\ngone = /nonexistent\nno path\n");
    out.push(Case::new(argv!["shelves"]).stdin("").env([alone, ("JOTJAM_SHELVES", none.to_str().unwrap())]));
    // a shelf inside a repository that has a remote, its path written the long way; a name said twice
    let repo = registry("").parent().unwrap().to_path_buf();
    std::fs::create_dir(repo.join("library")).unwrap();
    for name in ["catalog", "librarian"] {
        std::fs::write(repo.join("library").join(format!("{name}.md")), format!("# {name}\n")).unwrap();
    }
    let env = run::environ().with([("GIT_CONFIG_GLOBAL", "/dev/null"), ("GIT_CONFIG_NOSYSTEM", "1")]);
    run::git(&repo, &["init", "-q"], &env);
    run::git(&repo, &["remote", "add", "origin", "https://example.com/acme/library.git"], &env);
    let r = repo.display();
    let lib = registry(&format!("# a folder of a repository\n  lib =  {r}//library/./ \nlib2={r}/library/\nlib = {r}/library\n"));
    out.push(Case::new(argv!["shelves"]).stdin("").env([alone, ("JOTJAM_SHELVES", lib.to_str().unwrap())]));
    out
}

pub fn module() -> Module {
    Module::new(cases)
}
