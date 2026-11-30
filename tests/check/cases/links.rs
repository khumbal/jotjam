//! jotjam links.

use super::{Case, Module};
use crate::argv;
use crate::sample::Sample;

fn cases(sample: &Sample) -> Vec<Case> {
    let mut out = Vec::new();
    let more = ["scratchpad", "standup notes", "shop:glossary", "general:index", "shop:nosuch", "nosuch:orders api", "orders\u{a0}api",
                "it's", "ตัดรอบ", "payment api", "P1 loyalty"];
    let names: Vec<String> = sample.refs.iter().cloned().chain(sample.names.iter().chain(more.iter()).map(|n| n.to_string())).collect();
    out.extend(names.iter().map(|r| Case::new(argv!["links", r])));
    out.extend(names.iter().map(|r| Case::new(argv!["links", "--json", r])));
    for words in [&["links"][..], &["links", "--json"], &["links", "  "], &["links", "--bogus", "x"], &["links", "--help"],
                  &["links", "--", "--json"], &["links", "scratchpad", "--json"], &["links", "orders", "api"], &["links", " ORDERS   API "],
                  &["links", "--json", "--", "orders api"], &["links", "orders api§1"]] {
        out.push(Case::new(argv![..words]));
    }
    out
}

pub fn module() -> Module {
    Module::new(cases)
}
