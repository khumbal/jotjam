//! jotjam terms.

use super::{Case, Module};
use crate::argv;
use crate::sample::Sample;

fn cases(sample: &Sample) -> Vec<Case> {
    let mut out = Vec::new();
    for words in [&["terms"][..], &["terms", "--common"], &["terms", "--json"], &["terms", "--common", "--json"], &["terms", "--json", "--common"]] {
        out.push(Case::new(argv![..words]));
    }
    let scopes = sample.scopes.iter().chain(&["shop:projects", "shop:projects/p1/rules", "shop:projects/p1/", "shop:/projects/p2", "shop:projects/p",
                                              "general:methods", "shop:", "shop:concepts"]);
    for s in scopes {
        for more in [&[][..], &["--common"], &["--json"], &["--common", "--json"]] {
            out.push(Case::new(argv!["terms", "--in", s, ..more]));
        }
    }
    // the words: it takes none of its own
    for words in [&["terms", "x"][..], &["terms", "--bogus"], &["terms", "--help"], &["terms", "--"], &["terms", "--in"], &["terms", "--in", "shop", "x"],
                  &["terms", "--", "--in", "shop"], &["terms", "--common", "--in"], &["terms", "--in", "shop", "--in", "general"],
                  &["terms", "--json", "x"]] {
        out.push(Case::new(argv![..words]));
    }
    // no shelf registered, and no lexicon: an index of its own (in memory), never the other cases'
    let none = [("JOTJAM_CACHE", "off"), ("JOTJAM_SHELVES", "/nonexistent/jotjam/shelves")];
    for env in [none.to_vec(), [&none[..], &[("JOTJAM_LEXICON", "off")]].concat()] {
        for words in [&["terms"][..], &["terms", "--common"], &["terms", "--json"], &["terms", "--common", "--json"], &["terms", "--in", "shop"]] {
            out.push(Case::new(argv![..words]).stdin("").env(env.clone()));
        }
    }
    out
}

pub fn module() -> Module {
    Module::new(cases)
}
