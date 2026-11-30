//! jotjam find.

use super::{Case, Module};
use crate::argv;
use crate::sample::Sample;

fn cases(sample: &Sample) -> Vec<Case> {
    let mut out = Vec::new();
    out.extend(sample.finds.iter().map(|q| Case::new(argv!["find", q])));
    out.extend(sample.finds[..25].iter().map(|q| Case::new(argv!["find", "--json", q])));
    for s in sample.scopes {
        out.extend(["BOM", "cutoff", "retry", "อีเมล", "refund"].iter().map(|q| Case::new(argv!["find", "--in", s, q])));
    }
    for words in [&["find"][..], &["find", "--jsno", "x"], &["find", "--", "--json"], &["find", "--help"], &["find", "--in"],
                  &["find", "--json"], &["find", "  "], &["find", "--in", "shop", "--json", "--", "-x"]] {
        out.push(Case::new(argv![..words]));
    }
    out
}

pub fn module() -> Module {
    Module::new(cases)
}
