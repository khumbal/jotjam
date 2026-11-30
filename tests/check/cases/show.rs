//! jotjam show.

use super::{Case, Module};
use crate::argv;
use crate::sample::Sample;

fn cases(sample: &Sample) -> Vec<Case> {
    let mut out = Vec::new();
    let more = ["scratchpad", "standup notes", "old cutoff rule", "shop:glossary", "general:index", "shop:projects/p1/glossary.md", "shop:nosuch",
                "nosuch:orders api", "orders\u{a0}api", "zero\u{200b}width", "it's", "say \"x\"", "tab\there", "ออร์เดอร์", "ตัดรอบ"];
    let names: Vec<String> = sample.refs.iter().cloned().chain(sample.names.iter().chain(more.iter()).map(|n| n.to_string())).collect();
    out.extend(names.iter().map(|r| Case::new(argv!["show", r])));
    out.extend(names.iter().map(|r| Case::new(argv!["show", "--json", r])));
    // --section: one, several, one twice, none it has, another script's digits, and what is no list of numbers
    let some = ["orders api", "refund runbook", "scratchpad", "shop:glossary", "nosuch", "glossary"];
    for r in some {
        for s in ["0", "1", "2,3", "1,1", "0,9", "9", "๒", "00", "3,2,1", "99999999999999999999999", "1,", ",1", "a", "", "-1", "1 2", "1;2", "1,,2"] {
            out.push(Case::new(argv!["show", r, "--section", s]));
        }
    }
    for r in &some[..3] {
        for s in ["0", "2,3", "9"] {
            out.push(Case::new(argv!["show", "--json", "--section", s, r]));
        }
    }
    // §n in the name, read as Python's int() reads it. Left out: a part that is no number (`§x`, `§1,`, `§2§3`),
    // where the Python kb stops with a ValueError and jotjam says how to ask
    for r in some {
        for part in ["0", "2", "2,3", "", " 2", "2 ", "+2", "-2", "1_0", "9", "๓", "-0", "99999999999999999999", "1, 2"] {
            out.push(Case::new(argv!["show", format!("{r}§{part}")]));
        }
    }
    for words in [&["show", "--json", "orders api§2"][..], &["show", "orders api§1", "--section", "2"], &["show", "§2"], &["show", "§"],
                  &["show", "orders", "api§2"], &["show", "orders api §2"], &["show", "--section", "2", "--json", "orders api§0"]] {
        out.push(Case::new(argv![..words]));
    }
    // the words: none, an option it does not take, text after --
    for words in [&["show"][..], &["show", "  "], &["show", "--json"], &["show", "--bogus", "x"], &["show", "--help"], &["show", "x", "--section"],
                  &["show", "--section", "1"], &["show", "--", "--json"], &["show", "--section", "1", "--", "--section"],
                  &["show", "orders", "api"], &["show", " ORDERS   API "], &["show", "orders api", "--json", "--json"]] {
        out.push(Case::new(argv![..words]));
    }
    // what is stale is the owner's to say
    for r in ["cutoff", "old cutoff rule", "scratchpad", "shop:glossary"] {
        for more in [&[][..], &["--json"]] {
            for days in ["0", "1", "30", "100000", "abc", ""] {
                out.push(Case::new(argv!["show", r, ..more]).stdin("").env([("JOTJAM_STALE_DAYS", days)]));
            }
        }
    }
    out
}

pub fn module() -> Module {
    Module::new(cases)
}
