//! jotjam tree.

use super::{Case, Module};
use crate::argv;
use crate::sample::Sample;

const OFF: (&str, &str) = ("JOTJAM_CACHE", "off"); // no cache: the page itself is printed
const PAGES: &str = "pages/*"; // the page a case writes beside the index
// beyond sample.scopes: a folder with one note, with Thai in its name, deep; a scope written oddly
const SCOPES: &[&str] = &["shop:", "shop:/runbooks/", "shop:cases", "shop:systems/orders/services", "general:methods", "shop:คู่มือ",
                          "shop:ระบบงานที่ยาวมาก", "shop:ระบบงานที่ยาวมาก/ระบบงานที่ยาวมาก", "shop:PROJECTS", "shop:projects/p", "shop:proj%",
                          "shop:pro_ects/p1", "general:nosuch", "shop:systems:orders", "Shop", ""];
const HOW: &[&[&str]] = &[&[], &["--json"], &["--format", "text"], &["--format", "mermaid"]];
const DEPTHS: &[&str] = &["1", "2", "9"];
const BAD_DEPTHS: &[&str] = &["0", "-1", "x", "²", "", "1.5", "00", "+1", " 1", "1 ", "٣", "１", "1e2", "0x2", "1_0"];
const GOOD_DEPTHS: &[&str] = &["3", "8", "007", "10", "99999999999999999999999"];

fn cases(sample: &Sample) -> Vec<Case> {
    let mut out = Vec::new();
    let scopes: Vec<&str> = sample.scopes.iter().chain(SCOPES).copied().collect();
    let wheres: Vec<Vec<&str>> = std::iter::once(vec![]).chain(scopes.iter().map(|s| vec!["--in", s])).collect();
    for place in &wheres {
        out.extend(HOW.iter().map(|how| Case::new(argv!["tree", ..place, ..*how])));
    }
    for place in &wheres {
        for d in DEPTHS {
            out.extend(HOW.iter().map(|how| Case::new(argv!["tree", ..place, "--depth", d, ..*how])));
        }
    }
    let depths: Vec<Vec<&str>> = std::iter::once(vec![]).chain(DEPTHS.iter().map(|d| vec!["--depth", d])).collect();
    for place in &wheres {
        for depth in &depths {
            out.push(Case::new(argv!["tree", ..place, ..depth, "--format", "html"]).stdin("").env([OFF]));
        }
    }
    out.extend(wheres.iter().map(|place| Case::new(argv!["tree", ..place, "--format", "html"]).written(PAGES)));
    for place in &wheres[..4] {
        for d in DEPTHS {
            out.push(Case::new(argv!["tree", ..place, "--depth", d, "--format", "html"]).written(PAGES));
        }
    }
    for d in BAD_DEPTHS.iter().chain(GOOD_DEPTHS) {
        out.extend(HOW.iter().map(|how| Case::new(argv!["tree", "--depth", d, ..*how])));
    }
    for d in BAD_DEPTHS.iter().chain(GOOD_DEPTHS) {
        out.extend(HOW[..2].iter().map(|how| Case::new(argv!["tree", "--in", "shop", ..*how, "--depth", d])));
    }
    // what is stale turns with JOTJAM_STALE_DAYS
    for days in ["30", "100000", "0", "x", ""] {
        for place in [&[][..], &["--in", "shop:projects"]] {
            for how in [&[][..], &["--json"], &["--format", "html"]] {
                out.push(Case::new(argv!["tree", ..place, ..how]).stdin("").env([("JOTJAM_STALE_DAYS", days), OFF]));
            }
        }
    }
    for words in [&["tree", "extra"][..], &["tree", "--format", "pdf"], &["tree", "--format"], &["tree", "--format", ""],
                  &["tree", "--format", "HTML"], &["tree", "--in"], &["tree", "--in", ""], &["tree", "--jsno"], &["tree", "--help"],
                  &["tree", "--", "x"], &["tree", "--"], &["tree", "--", "--json"], &["tree", "--depth"], &["tree", "--depth", "--json"],
                  &["tree", "--json", "--format", "html"], &["tree", "--json", "--format", "mermaid", "--depth", "1"],
                  &["tree", "--json", "--format", "svg"], &["tree", "--in", "nosuch", "--format", "bad"],
                  &["tree", "--in", "nosuch", "--depth", "0"], &["tree", "--in", "shop", "--in", "general"],
                  &["tree", "--in", "shop", "x"], &["tree", "--depth", "1", "--depth", "2"], &["tree", "--json", "--json"],
                  &["tree", "--format", "text", "--format", "html"], &["tree", "--depth", "2", "--in", "shop", "--json"],
                  &["tree", "shop"], &["tree", "--in", "shop", "--", "--depth", "1"]] {
        out.push(Case::new(argv![..words]));
    }
    out
}

pub fn module() -> Module {
    Module::new(cases)
}
