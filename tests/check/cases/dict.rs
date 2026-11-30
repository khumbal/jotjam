//! jotjam dict. `--gaps` and `--eval` read gaps.tsv beside the index, which `jotjam find` writes: each of their cases has an
//! index of its own (`cache`), so that no other case's search is in it.

use super::{Case, Module};
use crate::argv;
use crate::run;
use crate::sample::Sample;

/// An index of its own, nothing beside it yet.
fn own(case: Case) -> Case {
    case.cache::<&str, &str>([])
}

/// A gaps.tsv as searches would have left it over the last months, and lines no jotjam wrote.
fn gaps() -> String {
    // the jotjams run with TZ=UTC; a recorded run fixes the day (JOTJAM_TODAY)
    let today = run::days(crate::DAY);
    let ago = |n: i64| run::date(today - n);
    let mut lines: Vec<String> = vec![
        format!("{}\t0\tzzzunknown", ago(0)), format!("{}\t0\tZZZunknown", ago(3)), format!("{}\t0\t zzzunknown. ", ago(1)),
        format!("{}\t1\temial", ago(30)), format!("{}\t2\tweb site", ago(31)), format!("{}\t2\tweb  site", ago(31)),
        format!("{}\t0\tสต็อกติดล", ago(90)), format!("{}\t0\tan old question", ago(91)), format!("{}\t1\tอีเมล์", ago(2)),
        format!("{}\t2\trefund", ago(2)), format!("{}\t0\thaircut price", ago(5)), format!("{}\t0\tordrs apii retries", ago(4)),
        // what no jotjam wrote: no tab, one tab, no question, no date, a date that is none, tabs in the question
        "no tabs here".into(), format!("{}\tonly-one-tab", ago(0)), format!("{}\t0\t", ago(0)), "".into(), "\t0\tno date".into(),
        "9999-99-99\t0\ta date that is none".into(), format!("{}\t0\ta question\twith\ttabs", ago(0)), "yesterday\t0\tworded date".into(),
        // line ends of other machines, and the marks Python's splitlines takes for one
        format!("{}\t0\tcrlf line\r", ago(0)), format!("{}\t0\tcr one\r{}\t0\tcr two", ago(0), ago(0)), format!("{}\t0\tform\x0cfeed", ago(0)),
        format!("{}\t0\tline\u{2028}separator\x1cfile separator", ago(0)),
    ];
    // more questions than it lists (50), asked a different number of times: most asked first, then by the question
    for k in 0..60 {
        for _ in 0..1 + k % 4 {
            lines.push(format!("{}\t0\tgap question {k:02}", ago(k % 9)));
        }
    }
    // asked most: misspelt words the library has near spellings of, a question that finds notes now, Thai
    for k in 0..6 {
        for q in ["emial", "อีเมล์  ค้าง", "refund", "ordrs apii retries", "ตัดรอ"] {
            lines.push(format!("{}\t{}\t{q}", ago(k), k % 3));
        }
    }
    lines.join("\n") + "\n"
}

fn cases(sample: &Sample) -> Vec<Case> {
    let mut out = Vec::new();
    // every group, and how the mined pairs agree with them
    out.extend([Case::new(argv!["dict"]), Case::new(argv!["dict", "  "]), Case::new(argv!["dict", "--"]),
                own(Case::new(argv!["dict", "--eval"]).stdin(""))]);
    // a word: known by a glossary, an alias, the notes' own pairs, the common lexicon, by its terms (retries), nearly
    // (emial), not at all; several meanings (bom); a blocked pair (cutoff, haircut); Thai and English; marks around it
    let more = [
        "Orders API", " cutoff ", "cutoff.", "(cutoff)", "`cutoff`", "cut off", "cut-off", "CUTOFF", "ตัดรอบ", "ตัดเงินซ้ำ", "ตัดบัตรซ้ำ",
        "อีเมล", "เว็บ", "เเต้ม", "web", "email", "e-mail", "website", "sla", "psp", "points", "loyalty points", "bill of materials",
        "byte order mark", "order cutoff", "scratchpad", "haircut", "hair cut", "double charge after pod restart", "bug-240",
        "retries", "retrying", "ordering", "emails", "pointz", "cutof", "cutofff", "อีเมล์", "ตัดรอ", "orders\u{a0}api", "zero\u{200b}width",
        "it's", "say \"x\"", "tab\there", "qc-<n>", "x410r", "QC-162", "n12345", "abc", "ab", "a b c d e f g", "ตัดรอบ (cutoff)",
        "price", "ราคา", "customer", "ลูกค้า", "server", "login", "backup"];
    let words = sample.finds.iter().chain(sample.names).chain(more.iter());
    out.extend(words.map(|w| Case::new(argv!["dict", w])));
    for words in [&["dict", "cut", "off"][..], &["dict", "--", "--eval"], &["dict", "--", "--gaps"], &["dict", "cutoff", "--", "x"]] {
        out.push(Case::new(argv![..words]));
    }
    // the words: an option it does not take, an option that is not where it is read
    for words in [&["dict", "--bogus"][..], &["dict", "--help"], &["dict", "--json"], &["dict", "--json", "cutoff"], &["dict", "--eval", "x"],
                  &["dict", "x", "--eval"], &["dict", "x", "--gaps"], &["dict", "--eval", "--eval"], &["dict", "--in", "shop", "cutoff"]] {
        out.push(Case::new(argv![..words]));
    }
    // --gaps: none yet; what the searches of this run left; a file of several months
    let spans: [&[&str]; 11] = [&["dict", "--gaps"], &["dict", "--gaps", "--days", "0"], &["dict", "--gaps", "--days", "1"],
                                &["dict", "--gaps", "--days", "29"], &["dict", "--gaps", "--days", "30"], &["dict", "--gaps", "--days", "31"],
                                &["dict", "--gaps", "--days", "90"], &["dict", "--gaps", "--days", "91"], &["dict", "--gaps", "--days", "100000"],
                                &["dict", "--gaps", "--days", "๓๑"], &["dict", "--eval"]];
    for words in [&["dict", "--gaps"][..], &["dict", "--gaps", "--days", "100000"]] {
        out.push(own(Case::new(argv![..words]).stdin("")));
    }
    out.push(own(Case::steps(vec![argv!["find", "zzzunknown"], argv!["find", "emial"], argv!["find", "อีเมล์"], argv!["find", "ZZZunknown  now"],
                                  argv!["find", " zzzunknown. "], argv!["find", "--in", "general", "refund"], argv!["find", "refund"],
                                  argv!["find", "--json", "how is the shipping fee computed"], argv!["find", "\x1b[31mred\x1b[0m   alert"],
                                  argv!["dict", "--gaps"], argv!["dict", "--gaps", "--days", "0"], argv!["dict", "--eval"]]).stdin("")));
    let tsv = gaps();
    for words in spans {
        out.push(Case::new(argv![..words]).stdin("").cache([("gaps.tsv", tsv.as_str())]));
    }
    for words in [spans[0], spans[10]] {
        for text in ["", "\n\n", "no question in it\n", "\u{feff}9999-12-31\t0\tbyte order mark first\n"] {
            out.push(Case::new(argv![..words]).stdin("").cache([("gaps.tsv", text)]));
        }
    }
    // Left out: digits `int()` does not read (--days ²), a span that reaches before the year 1 (--days 800000) and a
    // gaps.tsv that is not UTF-8, where the Python kb stops with an error of Python's own
    for words in [&["dict", "--gaps", "x"][..], &["dict", "--gaps", "--days"], &["dict", "--gaps", "--days", "x"], &["dict", "--gaps", "--days", "-1"],
                  &["dict", "--gaps", "--days", "7", "x"], &["dict", "--gaps", "--json"], &["dict", "--gaps", "--"],
                  &["dict", "--gaps", "--gaps"], &["dict", "--gaps", "--eval"], &["dict", "--gaps", "--days", ""]] {
        out.push(Case::new(argv![..words]));
    }
    // the common lexicon: none, the one built in, one named the long way, one in the home folder
    let root = crate::root().to_string_lossy().into_owned();
    let long = format!("{root}//tests/./lexicon.md");
    let lexicons: [(&str, Option<(&str, &str)>); 5] = [
        ("off", None), ("", None), (long.as_str(), None),
        ("~/cache//lexicon.md", Some(("lexicon.md", "- cutoff = cut-off = closing time : when it closes\n"))),
        ("/nonexistent/lexicon.md", None),
    ];
    for (lexicon, file) in lexicons {
        for words in [&["dict"][..], &["dict", "cutoff"], &["dict", "web"], &["dict", "--eval"]] {
            let case = Case::new(argv![..words]).stdin("").env([("JOTJAM_LEXICON", lexicon)]);
            out.push(case.cache(file));
        }
    }
    // no shelf registered: nothing of the library's own
    let none = ("JOTJAM_SHELVES", "/nonexistent/jotjam/shelves");
    for env in [vec![none], vec![none, ("JOTJAM_LEXICON", "off")]] {
        for words in [&["dict"][..], &["dict", "cutoff"], &["dict", "--eval"], &["dict", "--gaps"]] {
            out.push(own(Case::new(argv![..words]).stdin("").env(env.clone())));
        }
    }
    out
}

pub fn module() -> Module {
    Module::new(cases)
}
