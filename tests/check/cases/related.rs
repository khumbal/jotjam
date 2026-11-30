//! jotjam related.

use super::{Case, Module};
use crate::argv;
use crate::sample::Sample;

fn cases(sample: &Sample) -> Vec<Case> {
    let mut out = Vec::new();
    let names: Vec<String> = sample.refs.iter().cloned().chain(sample.names.iter().map(|n| n.to_string())).collect();
    out.extend(names.iter().map(|r| Case::new(argv!["related", r])));
    let some: Vec<String> = sample.refs[..12].iter().cloned().chain(sample.names[..4].iter().map(|n| n.to_string())).collect();
    out.extend(some.iter().map(|r| Case::new(argv!["related", "--json", r])));
    out.push(Case::new(argv!["related"]));
    out.push(Case::new(argv!["related", "--bogus", "x"]));
    out
}

pub fn module() -> Module {
    Module::new(cases)
}
