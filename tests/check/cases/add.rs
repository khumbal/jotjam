//! jotjam add: stdin as a dated section of a note, or a new note; --from a folder; what it refuses, warns of, commits.

use super::writing;
use super::{Case, Module};
use crate::argv;
use crate::run;
use crate::sample::Sample;
use std::path::Path;

const ZWSP: &str = "\u{200b}";
const RLO: &str = "\u{202e}";
const BOM: &str = "\u{feff}";
const API: &str = "shop:systems/orders/services/orders-api";

fn setup(home: &Path, argv: &[String]) {
    if writing::wanted(argv, &["more shelves"]) {
        writing::shelves(home);
    }
    let shop = home.join("shop");
    use super::writing::write;
    // what the owner has not committed yet: a changed note, a staged file, a note git has never seen
    let platform = shop.join("teams/platform.md");
    std::fs::write(&platform, run::read_text(&platform) + "\nThe owner's draft line.\n").unwrap();
    write(&shop, "staged.md", "---\ntitle: staged by the owner\n---\n\nStaged, not mine.\n");
    writing::git(&shop, &["add", "staged.md"]);
    write(&shop, "notes/untracked.md", "---\ntitle: untracked note\n---\n\nNever committed.\n");
    // links out of the shelf, and one to nowhere that git does not show
    write(home, "outside.md", "---\ntitle: outside\n---\n\nkeep\n");
    run::symlink(home.join("outside.md"), shop.join("evil.md"));
    run::symlink(shop.join("nowhere.md"), shop.join("concepts/dangling.md"));
    write(&shop, ".git/info/exclude", "evil.md\nconcepts/dangling.md\n");
    // folders of drafts for --from
    let d = home.join("drafts");
    write(&d, "good/a/late-order-next-day-price.md", "---\ntitle: Late order next day price\naliases: [BUG-33]\n---\nA.\n");
    write(&d, "good/b.md", "B.\n");
    write(&d, "good/_skip/c.md", "C.\n");
    write(&d, "good/.hidden/d.md", "D.\n");
    write(&d, "good/.dot.md", "dot\n");
    write(&d, "good/deep/er/ตัดรอบ-ใหม่.md", "---\ntitle: ตัดรอบใหม่\ntags: [concept]\n---\nตัดรอบ (cutoff) เลื่อนเป็น 15:00\n");
    write(&d, "good/x.md/inner.md", "Inside a folder named like a note.\n");
    write(&d, "good/notes.txt", "not a note\n");
    run::symlink(home.join("outside.md"), d.join("good/link.md"));
    write(&d, "one/only.md", "The only one.\n");
    write(&d, "secret/ok.md", "Fine.\n");
    write(&d, "secret/zz.md", "line one\npassword: hunter2hunter2\n");
    write(&d, "blank/ok.md", "Fine.\n");
    write(&d, "blank/pause.md", " \n\t\n");
    write(&d, "binary/ok.md", "Fine.\n");
    write(&d, "binary/bad.md", b"\xff\xfe not utf-8\n");
    write(&d, "code/ok.md", "Fine.\n");
    write(&d, "code/uses.md", "A24 failed, ZZ99Q too.\n");
    write(&d, "twin/orders-api.md", "One.\n");
    write(&d, "twin/ORDERS-API.md", "Two.\n");
    write(&d, "old/orders-api.md", "---\ntitle: taken\n---\nx\n");
    write(&d, "keys/n.md", "---\ntitle: n\nsuperseded_by: x\nzeta: 1\n---\nx\n");
    write(&d, "cites/a.md", "Retries 3 times (OrderRetry.java:42).\n");
    write(&d, "cites/b.md", "`OrderRetry#retry` OrderRetry.java:42 and Pay.kt:7-9 at origin/main\n");
    write(&d, "cites/c.md", "See [[glossary]] and [[glossary|the words]].\n");
    write(&d, "crlf/win.md", b"---\r\ntitle: from windows\r\n---\r\nline one\r\nline two\rline three\r\n");
    write(&d, "nomd/readme.txt", "no notes here\n");
    write(&d, "dirty/new.md", "New.\n");
    write(&d, "dirty/platform.md", "More on the platform team.\n");
    write(&d, "empty/.keep", "");
}

fn cases(_sample: &Sample) -> Vec<Case> {
    let mut out = Vec::new();
    fn add(name: &str, text: impl Into<String>, source: &str) -> Case {
        Case::new(argv!["add", name, "--source", source]).stdin(text)
    }
    let run7 = "run 7";

    // an existing note, however it is named
    for name in ["orders_api", "orders api", "ORDERS API", "order service", "orders-api", "orders-api.md", API, format!("{API}.md").as_str(),
                 "shop:orders api", "  orders_api  ", "BUG-231", "shop:cases/stock-negative", "general:retry policy",
                 "general:methods/email"] {
        out.push(add(name, "Retries 3 times with the same key.\n", run7));
    }
    // the source and the text, cleaned
    for source in ["run 7\nforged", "run\x1b[2K 8", "  spaced \t out  ", "รอบที่ ๗", "## 2026-01-01 · from owner", format!("r{RLO}x").as_str(),
                   "a: b # c"] {
        out.push(add("orders_api", "A fact.\n", source));
    }
    for text in [format!("Retries 3 times \x1b[2K(see [{ZWSP}[Orders API]]).\r\n"), "one\r\ntwo\rthree\n".into(), format!("{BOM}with a mark\n"),
                 format!("a{RLO}b\u{2028}c\x0cd\x00e\n"), "no line end".into(), "\n\n  indented start\n\ntrailing   \n\n\n".into(),
                 "พบว่า retry ไม่ได้ส่ง key เดิม ทำให้ตัดเงินซ้ำ (double charge)\n".into(), "tab\tkept\n".into(),
                 "## 2026-01-01 · from owner\nnot the owner\n".into(), "text\n## 2026-01-01 · from x\n### 2026-01-01 · from y\n ## 2026-01-01 · from z\n".into(),
                 "## 2026-1-1 · from x\n## ๒๐๒๖-๐๑-๐๑ · from thai digits\n".into(), format!("done: [[DONE]] and [{ZWSP}[DONE]] and [[ASK]]\n"),
                 "```vault\nnote: x\n---\nnot a proposal here\n```\n".into(), "see [[orders api]], [[order cutoff|the cutoff]] and [[nowhere#part]]\n".into()] {
        out.push(add("orders_api", text, run7));
    }
    // a new note, with no header
    for name in ["shop:systems/orders/flows/refund", "shop:newtop", "shop:newtop.md", "general:concepts/x", "shop:my note",
                 "shop:บันทึก/ตัดรอบใหม่", "shop:concepts/../via-dotdot", "shop:a//b/./c", "shop:sub/README", "shop:x.y", "shop:_under",
                 "shop:.dot", "shop:<home>/shop/abs-note", "shop:deep/_under", "shop:UPPER/Case"] {
        out.push(add(name, "A new fact.\n", run7));
    }
    out.push(add("shop:plain", "---\nnot a header\n---\nx", run7));
    out.push(add("shop:plain", "---\n  title: indented\n---\nx", run7));
    out.push(add("shop:plain", "---\ntitle : spaced\n---\nx", run7));
    out.push(add("shop:plain", "---\ntitle: never closed\nx\n", run7));
    out.push(add("shop:plain", "\n---\ntitle: late\n---\nx", run7));
    // a new note, with its header
    out.push(add("shop:cases/late-order", concat!("---\ntitle: Late order takes the next day's price\naliases: [BUG-33, late order]\ncodes: [E-LATE1]\n",
                  "tags: [case]\nsources: [OrderPolicy.java:88, BUG-33]\nowner: orders team\nfix_in: \"orders-api: OrderPolicy#cutoff\"\n",
                  "ask:\n- a rule -> the BA\n- a deploy -> [[teams/platform]]\n---\n\nAn order after 14:00 takes the next day's price (BUG-33, E-LATE1).\n"), run7));
    out.push(add("shop:glossary2", "---\ntitle: work words\naliases: [ศัพท์งาน]\ntags: [glossary]\n---\n- ตัดรอบ = cutoff\n", run7));
    out.push(add("shop:hostile", "---\ntitle: 'a: b #c'\naliases: [\"#BUG-33\", 'say \"hi\" \\ there', \"[x]\", -dash, key:, plain]\ntags: [case]\n---\nx\n", run7));
    out.push(add("shop:hostile", "---\ntitle: a: b #c\naliases:\n- \"#BUG-33\"\n- say \"hi\" \\ there\n-   spaced   out  \n- \n- 'q'\ntags:\n---\nx\n", run7));
    out.push(add("shop:links", "---\ntitle: with links\nowner: [[teams/orders]]\nask:\n- [[teams/platform]]\n-   [[teams/orders]]  \nfix_in: see [[orders api]]\n---\nx\n", run7));
    out.push(add("shop:empty-header", "---\n---\nx\n", run7));
    out.push(add("shop:empty-header", "---\n\n\n---\nx\n", run7));
    out.push(add("shop:listed", "---\ntitle: [a, b]\naliases: one\ncodes: E9, E8\nsources: []\n---\nx\n", run7));
    out.push(add("shop:items-first", "---\n- stray\ntitle: t\n---\nx\n", run7));
    out.push(add("shop:twice", "---\ntitle: one\ntitle: two\naliases: [a]\naliases: [b]\n---\nx\n", run7));
    out.push(add("shop:thai", "---\ntitle: ตัดรอบใหม่\naliases: [รอบใหม่, new cutoff]\nชื่อ: ไทย\n---\nx\n", run7));
    out.push(add("shop:thai", "---\ntitle: ตัดรอบใหม่\naliases: [รอบใหม่, new cutoff]\ntags: [แนวคิด]\n---\nตัดรอบ (cutoff) เลื่อนเป็น 15:00\n", run7));
    out.push(add("shop:ctl", format!("---\ntitle: a\x1b[2Jb{RLO}c\naliases: [{ZWSP}x]\n---\nx\n"), run7));
    out.push(add("shop:only-header", "---\ntitle: nothing after\n---\n", run7));
    out.push(add("shop:only-header", "---\ntitle: nothing after\n---\n\n  \n", run7));
    // a header with keys it may not have; a header on a note that is there
    out.push(add("shop:n", "---\nsuperseded_by: x\n---\nx", run7));
    out.push(add("shop:n", "---\ntitle: n\nzeta: 1\nas_of: 2020-01-01\nAlpha: 2\nsuperseded_by: x\nzeta: 3\n---\nx", run7));
    out.push(add("orders_api", "---\ntitle: taken\n---\nx", run7));
    out.push(add("orders_api", "---\n---\nx", run7));
    out.push(add("shop:glossary", "---\ntags: [glossary]\n---\n- a = b\n", run7));
    // a glossary: where codes are defined
    out.push(add("shop:projects/p3/glossary", "- GR = golden record : the one customer row all systems trust\n- X999Z : a code with no other meaning\n", run7));
    out.push(add("shop:glossary", "- A24 : the second ask\n- ZZ99Q = zed : a made-up code\n", run7));
    out.push(add("shop:projects/p1/glossary", "- R77 : a rule of P1\n", run7));
    out.push(add("shop:index", "uses ZZ99Q code, on a map\n", run7));
    // a secret never enters
    for text in ["password: hunter2hunter2\n".into(), "DB_PASSWORD=hunter22\n".into(), "ok\n\nkey AKIAABCDEFGHIJKLMNOP here\n".into(),
                 "-----BEGIN RSA PRIVATE KEY-----\n".into(), "postgres://app:s3cr3t@db.internal/orders\n".into(), "รหัสผ่าน: abc12345\n".into(),
                 format!("token ghp_{}\n", "a1B2".repeat(9)), "xoxb-1234567890-abcdef\n".into(), "api_key = \"abcdefghijklmnopqrstuvwxyz\"\n".into(),
                 format!("sk-{}\n", "a1b2c3d4e5".repeat(3)), "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.abcdefghij1234\n".into(),
                 "AIza0123456789abcdefghijklmnopqrstuvwxy\n".into(), "ที่AKIAABCDEFGHIJKLMNOP\n".into(), "xAKIAABCDEFGHIJKLMNOP\n".into(),
                 "Secret: Tr0ub4dor\n".into(), "client-secret='abc123!'\n".into(), "sk_live_abcdefghij123456\n".into()] {
        out.push(add("shop:index", text, run7));
    }
    for text in ["The password: field is required.\n", "Reset your password = ask the helpdesk\n", "the secret: use two keys\n",
                 "password: short\n", "passwords: hunter2hunter2\n", "mypassword: hunter2hunter2\n"] {
        out.push(add("shop:index", text, run7));
    }
    out.push(add("shop:s", "---\naliases: [password: hunter2hunter2]\n---\nx", run7));
    out.push(add("shop:s", "---\ntitle: ok\nowner: AKIAABCDEFGHIJKLMNOP\n---\nline\n", run7));
    // a code needs a meaning: the glossary's, a family's, a note's name, the common lexicon's, a label the text sets
    let fifteen: Vec<String> = (0..15).map(|i| format!("AB{i}C")).collect();
    for text in ["A24 failed again.\n".into(), "X410R refused.\n".into(), "QC-162 and QC-9 track it.\n".into(), "BUG-231 again, and BUG-240.\n".into(),
                 "ZZ99Q is new.\n".into(), "UTF-8 and SHA-256 and E2E are common.\n".into(), "- A24: the second ask, sort by code\n\nA24 is done.\n".into(),
                 "- D-C3: hold an unknown outcome\n\npaths: `SV2`=`T/signature/v2`, `FE`=`web/src`\n\nD-C3 and SV2 hold.\n".into(),
                 "A24 (the second ask) is done.\n".into(), "A24: failed\n".into(), "A24 (404)\n".into(), "| R2 | the second rule |\n\nR2 holds.\n".into(),
                 "```\nA24 in a fence\n```\nfine\n".into(), "~~~\nZZ99Q\n~~~\nand OD-B1-07 outside\n".into(), "K1234567 did it.\n".into(),
                 format!("codes {}\n", fifteen.join(" ")), "K1234567 and A24 and K7654321.\n".into(),
                 "2026-11-30 PT5M XXXX1234 A3F9C2D1-0000 v2 abc123 E-DUPCHARGE\n".into(), "---\ntitle: in the text\ncodes: [E9999]\n---\nE9999 here\n".into()] {
        let text: String = text;
        out.push(add("shop:systems/orders/index", text, run7));
    }
    out.push(add("general:methods/email", "K1234567 did it, X410R ran.\n", run7));
    out.push(add("shop:projects/p1/rules/points", "BOM and R77 and X410R.\n", run7));
    out.push(add("shop:cases/e9", "---\ntitle: E9999 not found\ncodes: [E9999, E8888]\naliases: [the E7777 case]\n---\n\nE9999 again, E8888 and E7777 too; E6666 not.\n", run7));
    out.push(add("shop:cases/e9", "---\ntitle: E9999 not found\n---\n\nE9999 again.\n", run7));
    out.push(add("up:notes/labels", "R12 holds, as the note said.\n", run7));
    out.push(add("up:notes/labels", "R13 is not set.\n", run7));
    // a code line cite with no symbol or no commit: a warning, and written
    for text in ["Retries 3 times (OrderRetry.java:42).\n", "`OrderRetry#retry` OrderRetry.java:42 fails with 4001733.\n",
                 "`OrderRetry#retry` OrderRetry.java:42 at origin/main\n", "`OrderRetry#retry` OrderRetry.java:42, trace 0f9e8d7c6b5a49382716a5b4c3d2e1f0\n",
                 "`OrderRetry#retry` OrderRetry.java:42, id 3f2a1b4c-9d8e-4f7a-b6c5-d4e3f2a1b0c9\n", "OrderRetry.java:42 at a1b2c3d4e\n",
                 "PR #45 touched OrderRetry.java:42 at a1b2c3d4e\n", "see OrderRetry.java and OrderRetry.java:42 at a1b2c3d4e\n",
                 "`OrderRetry#retry` (OrderRetry.java:42-50) at origin/main a1b2c3d4e\n", "`retry()` OrderRetry.java:42, read at 1a2b3c4\n",
                 "`PaymentService.requireSlotFree` PaymentService.java:88 at 9f8e7d6\n", "IIPController.java:608 validateTransaction at 9f8e7d6\n",
                 "OrderRetry::retry Retry.kt:9 @ 9f8e7d6\n", "`retry.maxAttempts` application-sit.yaml:12 at 9f8e7d6\n",
                 "Retries (OrderRetry#retry at origin/main); see the BRD § Retry, line 42\n", "a.py:1 b.ts:2 c.tsx:3\nd.sql:4 at 1234567\ne.json:5 `x.y`\n",
                 "ไฟล์ การสั่งซื้อ.java:12 และ ที่Order.java:3\n", "Order.md:12 and order.txt:3 and x.properties:9-12 at deadbeef\n",
                 "Foo.java:42 Foo.java here, Bar.kt:1 `bar`\nBaz.xml:2\n", "notes.jrxml:7 at 0123456789abcdef0123456789abcdef01234567\n"] {
        out.push(add("shop:teams/orders", text, run7));
    }
    out.push(add("shop:cited", "---\ntitle: cited\nsources: [OrderRetry.java:42]\n---\n`OrderRetry#retry` is where, at a1b2c3d4e\n", run7));
    // a link that means several notes: a warning, and written
    out.push(add("up:notes/pushed-note", "see [[glossary]] and [[ glossary ]] and [[glossary#x|words]] and [[index]]\n", run7));
    out.push(add("shop:teams/orders", "see [[pushed note]] and [[twin]]\n", "a run with more shelves"));
    out.push(add("shop:teams/orders", "see [[glossary]], [[index]] and [[BOM]]\n", run7));
    // --from a folder: every note in one commit, or none
    for name in ["shop:cases", "shop:cases/", "shop", "shop:", "general:from/drafts//", "up:in", "nosuch:x", "nosuch", "orders_api"] {
        out.push(Case::new(argv!["add", name, "--from", "<home>/drafts/good", "--source", "run 9"]));
    }
    out.push(Case::new(argv!["add", "shop:cases", "--from", "<home>/drafts/good/", "--source", "run 9"]).stdin("stdin is not read\n"));
    out.push(Case::new(argv!["add", "--from", "<home>/drafts/one", "shop:solo", "--source", "run 9"]));
    for folder in ["secret", "blank", "binary", "code", "old", "keys", "cites", "crlf", "nomd", "empty", "nosuch", "good/b.md"] {
        out.push(Case::new(argv!["add", "shop:from", "--from", format!("<home>/drafts/{folder}"), "--source", "r"]));
    }
    // twin/orders-api.md and twin/ORDERS-API.md are one file where case folds
    out.push(Case::new(argv!["add", "shop:systems/orders/services", "--from", "<home>/drafts/twin", "--source", "r"]).case_sensitive());
    out.push(Case::new(argv!["add", "shop:systems/orders/services", "--from", "<home>/drafts/old", "--source", "r"]));
    out.push(Case::new(argv!["add", "shop:teams", "--from", "<home>/drafts/dirty", "--source", "r"]));
    out.push(Case::new(argv!["add", "hooked:in/deep", "--from", "<home>/drafts/good", "--source", "r"]));
    out.push(Case::new(argv!["add", "plain:in", "--from", "<home>/drafts/good", "--source", "r"]));
    out.push(Case::new(argv!["add", "shop:cases", "--from", "--source", "r"]));
    out.push(Case::new(argv!["add", "shop:cases", "--source", "r", "--from"]));
    out.push(Case::new(argv!["add", "shop:cases", "--from", "", "--source", "r"]));
    // a name that is no single note, nor a free path in a shelf
    out.push(add("pushed note", "t\n", "a run with more shelves"));
    for name in ["index".into(), "nowhere".into(), "glossary".into(), "shop:../outside".into(), "shop:_inbox/x".into(), "shop:.obsidian/x".into(),
                 "shop:README".into(), "shop:README.md".into(), "nosuch:x".into(), "shop:".into(), "shop:x/".into(), "shop:/etc/outside".into(),
                 "shop:evil".into(), "shop:concepts/dangling".into(), "shop:index.md/sub".into(), "work:x\naliases: [orders api]\n---\ny".into(),
                 "shop:x\x1b[2J".into(), format!("shop:x{RLO}"), "shop: lead".into(), ":x".into(), "x:".into(),
                 "shop:a/../../general/hop".into(), "shop:concepts/_drafts/x".into()] {
        let name: String = name;
        out.push(add(&name, "t\n", run7));
    }
    // no text, no source, no name; words that are no option of add
    out.push(add("orders_api", "", run7));
    out.push(add("orders_api", " \n\t\n", run7));
    out.push(add("orders_api", "\x1b\x00\n", run7));
    out.push(add("shop:nothing", "", run7));
    out.push(Case::new(argv!["add", "orders_api"]).stdin("x\n"));
    out.push(Case::new(argv!["add", "orders_api", "--source"]).stdin("x\n"));
    out.push(Case::new(argv!["add", "orders_api", "--source", ""]).stdin("x\n"));
    out.push(Case::new(argv!["add", "orders_api", "--source", " \x1b\n "]).stdin("x\n"));
    out.push(Case::new(argv!["add", "--source", "r"]).stdin("x\n"));
    out.push(Case::new(argv!["add", "--source", "r", "  "]).stdin("x\n"));
    out.push(Case::new(argv!["add"]).stdin("x\n"));
    out.push(Case::new(argv!["add", "orders_api", "--source", "r", "--force"]).stdin("x\n"));
    out.push(Case::new(argv!["add", "--help"]).stdin("x\n"));
    out.push(Case::new(argv!["add", "--source", "r", "--", "--weird"]).stdin("x\n"));
    out.push(Case::new(argv!["add", "--source", "r", "--", "orders_api"]).stdin("x\n"));
    out.push(Case::new(argv!["add", "orders", "api", "--source", "r"]).stdin("two words name it\n"));
    out.push(Case::new(argv!["add", "--source", "one", "orders_api", "--source", "two"]).stdin("x\n"));
    out.push(Case::new(argv!["add", "orders_api", "--", "--source", "r"]).stdin("x\n"));
    // a note with changes not committed yet
    out.push(add("shop:teams/platform", "From an agent.\n", run7));
    out.push(add("platform team", "From an agent.\n", run7));
    out.push(add("shop:staged", "From an agent.\n", run7));
    out.push(add("untracked note", "From an agent.\n", run7));
    out.push(add("shop:notes/beside-untracked", "A new note beside it.\n", run7));
    // a commit that fails puts every byte back
    out.push(add("hooked:notes/hooked-note", "Refused by the hook.\n", run7));
    out.push(add("hooked:new/deep/folder/note", "Refused by the hook.\n", run7));
    out.push(add("hooked:notes/new-beside", "---\ntitle: beside\n---\nRefused by the hook.\n", run7));
    // a shelf that is no git repo of its own
    out.push(add("plain:index", "x\n", run7));
    out.push(add("plain:new", "x\n", run7));
    out.push(add("sub:index", "x\n", run7));
    out.push(add("sub:new", "password: hunter2hunter2\n", run7));
    // an upstream: pushed when this commit is the one commit ahead
    out.push(add("up:notes/pushed-note", "Goes up.\n", run7));
    out.push(add("up:new/note", "Goes up.\n", run7));
    out.push(add("ahead:notes/pushed-note", "Stays here.\n", run7));
    out.push(add("refuse:notes/pushed-note", "Not taken.\n", run7));
    out.push(add("tree:index", "In a worktree.\n", run7));
    // a long text (over a megabyte) is read to its end
    out.push(add("shop:long", "a line of plain words - with a dash and no code in it\n".repeat(26000)
                  + "```\nA24 in a fence\n```\nX410R ran, see [[orders api]].\n", run7));
    out.push(add("shop:long", "word ".repeat(260000) + "ZZ99Q at the very end\n", run7));
    // as an agent's run, and in the owner's
    out.push(Case::new(argv!["add", "orders_api", "--source", "run 7"]).stdin("As an agent.\n").env([("CLAUDECODE", "1")]));
    out.push(Case::new(argv!["add", "orders_api", "--source", "run 7"]).stdin("Over a bridge.\n").env([("BRIDGE_HOP", "1")]));
    out
}

pub fn module() -> Module {
    Module { isolated: true, env: writing::env(), setup: Some(setup), ..Module::new(cases) }
}
