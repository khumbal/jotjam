//! jotjam atlas.

use super::{Case, Module};
use crate::argv;
use crate::sample::Sample;

const OFF: (&str, &str) = ("JOTJAM_CACHE", "off"); // no cache: the page itself is printed
const PAGES: &str = "pages/*"; // the page a case writes beside the index
// beyond sample.scopes: a folder with one note, with none weak, with Thai in its name, deep; a scope written oddly
const SCOPES: &[&str] = &["shop:", "shop:/runbooks/", "shop:cases", "shop:teams", "shop:concepts", "shop:systems/orders/services",
                          "shop:systems/payments", "general:methods", "shop:คู่มือ", "shop:ระบบงานที่ยาวมาก", "shop:ระบบงานที่ยาวมาก/ระบบงานที่ยาวมาก",
                          "shop:PROJECTS", "shop:projects/p", "shop:proj%", "shop:pro_ects", "shop:projects/p1/rules", "general:nosuch",
                          "shop:systems:orders", "Shop", ""];
const HOW: &[&[&str]] = &[&[], &["--json"], &["--format", "text"]];

fn cases(sample: &Sample) -> Vec<Case> {
    let mut out = Vec::new();
    let scopes: Vec<&str> = sample.scopes.iter().chain(SCOPES).copied().collect();
    out.extend(HOW.iter().map(|how| Case::new(argv!["atlas", ..*how])));
    out.extend(scopes.iter().flat_map(|s| HOW.iter().map(move |how| Case::new(argv!["atlas", "--in", s, ..*how]))));
    out.push(Case::new(argv!["atlas", "--format", "html"]).stdin("").env([OFF]));
    out.extend(scopes.iter().map(|s| Case::new(argv!["atlas", "--in", s, "--format", "html"]).stdin("").env([OFF])));
    out.push(Case::new(argv!["atlas", "--format", "html"]).written(PAGES));
    out.extend(scopes.iter().map(|s| Case::new(argv!["atlas", "--in", s, "--format", "html"]).written(PAGES)));
    // what is stale turns with JOTJAM_STALE_DAYS
    for days in ["30", "1", "100", "100000", "0", "x", "", "-5"] {
        for place in [&[][..], &["--in", "shop"], &["--in", "general"], &["--in", "shop:projects"]] {
            for how in [&[][..], &["--json"], &["--format", "html"]] {
                out.push(Case::new(argv!["atlas", ..place, ..how]).stdin("").env([("JOTJAM_STALE_DAYS", days), OFF]));
            }
        }
    }
    for words in [&["atlas", "x"][..], &["atlas", "--format", "mermaid"], &["atlas", "--format"], &["atlas", "--format", ""],
                  &["atlas", "--format", "HTML"], &["atlas", "--in"], &["atlas", "--in", ""], &["atlas", "--jsno"],
                  &["atlas", "--help"], &["atlas", "--", "x"], &["atlas", "--"], &["atlas", "--", "--json"],
                  &["atlas", "--json", "--format", "html"], &["atlas", "--json", "--format", "svg"],
                  &["atlas", "--in", "nosuch", "--format", "bad"], &["atlas", "--in", "nosuch", "x"],
                  &["atlas", "--in", "shop", "--in", "general"], &["atlas", "--in", "shop", "x"],
                  &["atlas", "--depth", "1"], &["atlas", "--json", "--json"], &["atlas", "--format", "text", "--format", "html"],
                  &["atlas", "--format", "html", "--in", "shop", "--json"], &["atlas", "shop"]] {
        out.push(Case::new(argv![..words]));
    }
    out
}

pub fn module() -> Module {
    Module::new(cases)
}
