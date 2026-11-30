//! jotjam map.

use super::{Case, Module};
use crate::argv;
use crate::sample::Sample;

const OFF: (&str, &str) = ("JOTJAM_CACHE", "off"); // no cache: the page itself is printed
const PAGES: &str = "pages/*"; // the page a case writes beside the index
// beyond sample.names: every kind of branch, a note nothing is tied to, a title that tries to break a mermaid block
// or a page, Thai and a space in a path
const NAMED: &[&str] = &["old cutoff rule", "order cutoff", "deploy runbook", "payment api", "P1 loyalty", "csv export", "points per order",
                         "writing an email", "platform team", "orders", "deep", "shop:คู่มือ/คืนเงิน ลูกค้า (ฉบับ 2)", "shop:glossary",
                         "shop:index", "general:index", "general:glossary", "shop:projects/p1/glossary", "BUG-250", "bug-240",
                         "settlement file rejected", "  orders api  ", "shop:nosuch", "nosuch:orders api", "ค", "[[orders api]]"];

fn cases(sample: &Sample) -> Vec<Case> {
    let mut out = Vec::new();
    let names: Vec<String> = sample.refs.iter().cloned().chain(sample.names.iter().chain(NAMED).map(|n| n.to_string())).collect();
    out.extend(names.iter().map(|n| Case::new(argv!["map", n])));
    out.extend(names.iter().map(|n| Case::new(argv!["map", "--json", n])));
    for f in ["text", "mermaid"] {
        out.extend(names.iter().map(|n| Case::new(argv!["map", "--format", f, n])));
    }
    out.extend(names.iter().map(|n| Case::new(argv!["map", "--format", "html", n]).stdin("").env([OFF])));
    out.extend(sample.refs.iter().map(|r| Case::new(argv!["map", "--format", "html", r]).written(PAGES)));
    let some = sample.names[..4].iter().chain(&NAMED[NAMED.len() - 6..]);
    out.extend(some.map(|n| Case::new(argv!["map", "--format", "html", n]).written(PAGES)));
    // what is stale turns with JOTJAM_STALE_DAYS
    for days in ["30", "1", "100000", "0", "x", "", "-5"] {
        for how in [&[][..], &["--json"], &["--format", "html"]] {
            for n in ["orders api", "old cutoff rule"] {
                out.push(Case::new(argv!["map", ..how, n]).stdin("").env([("JOTJAM_STALE_DAYS", days), OFF]));
            }
        }
    }
    for words in [&["map"][..], &["map", "  "], &["map", "--json"], &["map", "--format", "html"], &["map", "--format", "svg", "orders api"],
                  &["map", "--format"], &["map", "orders api", "--format"], &["map", "--format", "", "orders api"],
                  &["map", "--format", "HTML", "orders api"], &["map", "--format", "text ", "orders api"],
                  &["map", "--jsno", "x"], &["map", "--", "--json"], &["map", "--help"], &["map", "--in", "shop", "orders api"],
                  &["map", "--format", "text", "--format", "html", "orders api"], &["map", "--depth", "1", "orders api"],
                  &["map", "--json", "--format", "html", "orders api"], &["map", "--json", "--format", "mermaid", "orders api"],
                  &["map", "--json", "--format", "svg", "orders api"], &["map", "orders", "api"], &["map", "--", "orders api"],
                  &["map", "orders api", "--json"], &["map", "--format", "mermaid", "--", "--json"],
                  &["map", "orders api", "--", "--format", "html"], &["map", "--json", "--json", "cutoff"]] {
        out.push(Case::new(argv![..words]));
    }
    out
}

pub fn module() -> Module {
    Module::new(cases)
}
