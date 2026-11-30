//! jotjam eval: questions whose answers are known, in files written here before the cases run (the command writes
//! nothing).

use super::{Case, Module};
use crate::argv;
use crate::run;
use crate::sample::Sample;

// questions the library answers, each with the note that answers it
const GOOD: &str = "# what the shop knows

refund the customer => refund runbook
how do I deploy a service => shop:runbooks/deploy
BUG-231 => double charge after pod restart
ตัดรอบกี่โมง => cutoff, order cutoff
retry with backoff => general:retry policy
ลูกค้าโดนตัดเงินซ้ำต้องทำอย่างไร => refund runbook, BUG-231
settlement file rejected => shop:cases/settlement-rejected.md
points per order => shop:projects/p1/rules/points
";
// every way a line goes: passes, fails by each reason, is no line at all
const MIXED: &str = "refund the customer => refund runbook
refund the customer => deploy runbook
refund the customer => -
zzzunknown => -
ค่าส่งของออร์เดอร์ต่างจังหวัดคิดอย่างไร => -
how is the shipping fee computed => -
zzzunknown => refund runbook
refund => nosuch note
refund => refund runbook, nosuch note
refund => glossary
refund => index
a line with no arrow
=> refund runbook
refund =>
refund => ,
refund => - , -
refund => -, refund runbook
refund => refund runbook => deploy runbook
refund=>refund runbook
\trefund\t=>\trefund runbook\t,\t\tBUG-231 ,,
  # a comment after spaces
#refund => refund runbook
the => order cutoff
old cutoff rule => old cutoff rule
was the cutoff 16:00 => order cutoff
orders => orders api
email => writing an email
BOM => csv export
BOM => points per order
[[DONE]] refund <note> => refund runbook
alpha beta gamma delta epsilon zeta eta theta refund => refund runbook
alpha beta gamma delta epsilon zeta eta theta refund => -
ระบบคิดค่าธรรมเนียมการจัดส่งสินค้าไปต่างประเทศอย่างไร => refund runbook
who do I ask about a deploy on friday night => deploy runbook
K1234567 settlement => BUG-250
";
const UNKNOWN: &str = "zzzunknown => -\nqqq www eee => -\nhow is the shipping fee computed => -\n";

fn files() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("good.txt", GOOD.into()),
        ("mixed.txt", MIXED.into()),
        ("unknown.txt", UNKNOWN.into()),
        ("one.txt", b"refund the customer => refund runbook".to_vec()),
        ("crlf.txt", b"\xef\xbb\xbfrefund the customer => refund runbook\r\n\r\n# a comment\r\nBUG-231 => nosuch\r\nno arrow here\r\n".to_vec()),
        ("cr.txt", b"refund => refund runbook\rno arrow\rBUG-231 => BUG-231\r".to_vec()),
        ("marks.txt", concat!("refund\u{a0}=>\u{a0}refund runbook\n\x1b[31mred\x1b[0m alert => -\nre\u{200e}fund \u{2028} => refund runbook\nline\x0bone => -\x0cmore\n",
                              "\u{3000}BUG-231\u{3000}=>\u{3000}BUG-231\u{3000}\n").into()),
        ("empty.txt", b"".to_vec()),
        ("blank.txt", b"\n\n   \n\t\n".to_vec()),
        ("comments.txt", b"# only\n  # comments\n".to_vec()),
        ("latin.txt", b"caf\xe9 => refund runbook\n".to_vec()),
        ("a b.txt", b"deploy => deploy runbook\n".to_vec()),
        ("--json", b"deploy => deploy runbook\n".to_vec()),
    ]
}
const BUDGETS: &[&str] = &["0", "1", "120", "300", "800", "20000"];

/// The folder of the questions files, made once and removed when the run ends.
fn written(sample: &Sample) -> String {
    let folder = run::mkdtemp("jotjam-parity-eval-");
    for (name, raw) in files() {
        std::fs::write(folder.join(name), raw).unwrap();
    }
    // every question of the sample against a note in turn: found first, found low, not found, not shown
    let refs: Vec<&String> = sample.refs.iter().filter(|r| !r.ends_with("glossary.md") && !r.ends_with("index.md")).collect();
    let asked: Vec<&str> = sample.finds.iter().copied().filter(|q| !q.contains("=>") && !q.trim().is_empty()).collect();
    let finds: String = asked.iter().enumerate().map(|(k, q)| format!("{q} => {}\n", refs[k % refs.len()])).collect();
    std::fs::write(folder.join("finds.txt"), finds).unwrap();
    let names: String = asked.iter().enumerate().map(|(k, q)| format!("{q} => {}\n", sample.names[k % sample.names.len()])).collect();
    std::fs::write(folder.join("names.txt"), names).unwrap();
    std::fs::create_dir(folder.join("folder")).unwrap();
    folder.to_string_lossy().into_owned()
}

fn cases(sample: &Sample) -> Vec<Case> {
    let mut out = Vec::new();
    let folder = written(sample);
    let at = |name: &str| format!("{folder}/{name}");
    let files = ["good.txt", "mixed.txt", "unknown.txt", "one.txt", "crlf.txt", "cr.txt", "marks.txt", "finds.txt", "names.txt"];
    out.extend(files.iter().map(|f| Case::new(argv!["eval", at(f)])));
    out.extend(files.iter().map(|f| Case::new(argv!["eval", "--json", at(f)])));
    for b in BUDGETS {
        out.extend(["good.txt", "mixed.txt", "finds.txt"].iter().map(|f| Case::new(argv!["eval", "--budget", b, at(f)])));
    }
    for b in ["120", "800"] {
        out.extend(["good.txt", "mixed.txt"].iter().map(|f| Case::new(argv!["eval", "--budget", b, "--json", at(f)])));
    }
    for s in sample.scopes {
        out.extend(["good.txt", "mixed.txt", "unknown.txt", "names.txt"].iter().map(|f| Case::new(argv!["eval", "--in", s, at(f)])));
    }
    out.extend(sample.scopes.iter().map(|s| Case::new(argv!["eval", "--in", s, "--json", "--budget", "500", at("finds.txt")])));
    // what is no questions file
    for f in ["empty.txt", "blank.txt", "comments.txt", "latin.txt", "nosuch.txt", "folder", "one.txt/under", "a b.txt"] {
        out.push(Case::new(argv!["eval", at(f)]));
    }
    out.push(Case::new(argv!["eval", at("good.txt") + "/"]));
    for f in ["empty.txt", "latin.txt", "nosuch.txt", "folder"] {
        out.push(Case::new(argv!["eval", "--json", at(f)]));
    }
    let good = at("good.txt");
    for words in [argv!["eval"], argv!["eval", "  "], argv!["eval", "--json"], argv!["eval", "--budget", "x", &good],
                  argv!["eval", &good, "--budget"], argv!["eval", "--budget", "", &good],
                  argv!["eval", "--budget", "-5", &good], argv!["eval", "--budget", "1.5", &good],
                  argv!["eval", "--budget", "007", &good], argv!["eval", "--budget", "99999999999", &good],
                  argv!["eval", "--budget", "300", "--budget", "9", &good], argv!["eval", "--jsno", &good],
                  argv!["eval", "--format", "md", &good], argv!["eval", "--help"], argv!["eval", "--", at("--json")],
                  argv!["eval", "--", "--json"], argv!["eval", at("--json")], argv!["eval", "--in"], argv!["eval", "--in", "nosuch"],
                  argv!["eval", "--in", "nosuch", "--jsno", &good], argv!["eval", "--in", "shop:", &good],
                  argv!["eval", "--in", "shop:/cases/", at("mixed.txt")], argv!["eval", &good, at("mixed.txt")],
                  argv!["eval", at("a"), "b.txt"], argv!["eval", format!("  {}  ", at("one.txt"))],
                  argv!["eval", &good, "--in", "shop", "--budget", "300", "--json"],
                  argv!["eval", "--json", "--json", at("one.txt")]] {
        out.push(Case::new(words));
    }
    out
}

pub fn module() -> Module {
    Module::new(cases)
}
