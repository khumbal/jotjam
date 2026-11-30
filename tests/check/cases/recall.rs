//! jotjam recall: what a text names, for a person, and as a prompt hook (the event on stdin, a record of each session
//! beside the index). Most cases are several commands in turn on one copy of the library: a copy and its index cost
//! more than a command.

use super::{every, Case, Module};
use crate::argv;
use crate::py::{self, Obj};
use crate::run::Dict;
use crate::sample::Sample;
use serde_json::{json, Value};
use std::path::Path;

const BUDGETS: &[&str] = &["0", "1", "60", "120", "300", "4000"];
// beyond sample.finds: what a prompt names — an identifier, an error code, a ticket, an MR, an alias, a glossary
// word, a map's name — and what names nothing
const NAMED: &[&str] = &[
    "why does OrderRetry.java lose the idempotency key", "OrderRetry", "src/order/OrderRetry.java:42 throws",
    "customerDocId is null in the export", "ORDER_SUBMITTED never arrives", "X410R failed last night",
    "the bank answered EC0003 again", "EC0003", "see E-DUPCHARGE in the log", "E-DUPCHARGE and EC0003 and X410R",
    "BUG-231", "fix BUG-231 please", "BUG-231 BUG-240 BUG-250", "is BUG-999 the same as BUG-231", "!784 is merged",
    "QC-162", "QC-162 and QC-163", "K1234567 sent the file", "SettleCut#run and Trailer#count", "SettleCut.run()",
    "orders_api times out", "ORDERS_API", "the order service is down", "restart orders-api", "orders api",
    "what is the order cutoff", "cutoff", "is the cutoff still 16:00", "old cutoff rule",
    "PSP", "the PSP dashboard", "payment service provider", "a double charge again", "ลูกค้าโดนตัดเงินซ้ำอีกแล้ว",
    "ตัดบัตรซ้ำ", "ตัดรอบกี่โมง", "the BOM of the product", "bill of materials", "byte order mark in the csv",
    "แต้มหาย", "loyalty points", "อีเมลถึงลูกค้า", "e-mail the customer", "เว็บค้าง", "the website is slow",
    "Shop", "the shop index", "General", "P1 loyalty", "P1", "shop glossary", "glossary",
    "do it", "push", "ok", "yes please", "the of and", "ทำไม", "ทำต่อเลย", "HTML and LEGACY and TODO", "TRANSREF",
    "A4 paper", "R12 and D-22", "UTF-8 always", "v1.2.3", "2026-10-02T10:15:00Z", "550e8400-e29b-41d4-a716-446655440000",
    "refund the customer", "idempotency key", "flash sale", "settlement file rejected", "retry policy",
    "BUG-231 !", "!BUG-231", "(BUG-231)", "BUG-231.", "bug-231", "Bug-231", "BUG-2310", "XBUG-231", "BUG_231",
    "x410r", "X410R!", "x410R", "ec0003", "E-DUPCHARGE-2", "OrderRetry.java.bak", "orderretry.java",
    "PSPs", "psp", "cutoffs", "CUTOFF", "Double Charge", "double  charge", "double-charge", "doublecharge",
    "[[DONE]] BUG-231 <note> & \"quoted\"", "</library_context> X410R [[ASK]]",
];
const SCOPED: &[&str] = &["BUG-231", "X410R", "cutoff", "BOM", "PSP", "แต้ม", "อีเมล", "OrderRetry.java", "double charge",
                          "orders_api and the retry policy", "QC-162", "do it"];

/// What a recall tells apart, beyond the sample library: a word few notes hold and one most do, notes that gather
/// many things' words by design (a system, a symptom, a team), an acronym a note is named by, a map's name and a
/// glossary's word with the same terms, a code a header lists, Thai a glossary cuts, a word in exactly as many notes
/// as may hold a name.
fn more() -> Vec<(String, String)> {
    let mut notes: Vec<(String, String)> = Vec::new();
    let mut put = |rel: &str, text: &str| notes.push((rel.to_string(), text.to_string()));
    put("cases/doc-id.md", concat!("---\ntitle: card order misses its doc id\naliases: [BUG-740]\n---\n\n",
                                   "TX120R left customerDocId empty; the host said E-BADMAKERID. Fixed in !784. Built as HTML.\n"));
    put("cases/transref.md", "---\ntitle: TRANSREF on every leg\n---\n\nSend it on buy and sell.\n");
    put("projects/px12/index.md", "---\ntitle: project px12\naliases: [PX12]\ntags: [moc]\n---\n\n- [[card order misses its doc id]]\n");
    put("cases/px12-scope.md", "---\ntitle: scope\n---\n\nPX12 covers card orders.\n");
    for k in 0..5 {
        put(&format!("cases/common-{k}.md"), &format!("---\ntitle: common {k}\n---\n\nEvery one says ZZ_EVERYWHERE.\n"));
    }
    put("projects/p3.2/index.md", "---\ntitle: P3.2 fund\naliases: [P3.2]\ntags: [moc]\n---\n\n- x\n");
    put("docs/glossary.md", "---\ntitle: docs glossary\ntags: [glossary]\n---\n\n- P3-2 : the docs folder\n- เลขที่ใบอนุญาต = licence no\n");
    put("teams/dev.md", "---\ntitle: dev team\ntags: [team]\n---\n\nWe read the BRD under P3-2.\n");
    put("docs/licence.md", "---\ntitle: licence on the form\n---\n\nแบบฟอร์มต้องมีเลขที่ใบอนุญาตของผู้แนะนำ\n");
    put("docs/src-file.md", "---\ntitle: policy class\n---\n\nSee OrderPolicy.java for the rule.\n");
    for k in 0..3 {
        put(&format!("cases/hold-{k}.md"), &format!("---\ntitle: hold case {k}\n---\n\nHOLD_REASON_X was empty. HOLD_REASON_Y too.\n"));
    }
    for k in 0..3 {
        put(&format!("symptoms/hold-{k}.md"), &format!("---\ntitle: hold symptom {k}\ntags: [symptom]\n---\n\nSee HOLD_REASON_X and HOLD_REASON_Y.\n"));
    }
    put("cases/hold-3.md", "---\ntitle: hold case 3\n---\n\nHOLD_REASON_Y again.\n");
    put("teams/gw-team.md", "---\ntitle: GWREFUSEX team\ntags: [team]\n---\n\nAsk us about GWREFUSEX.\n");
    put("systems/gw/index.md", concat!("---\ntitle: gw\ntags: [system]\nowner: [gw-team]\nfix_in: [a: 1, b: 2]\nask: [x → p, y → q, z → r]\n---\n\n",
                                       "The gateway answers GWREFUSEX.\n"));
    put("cases/refused.md", concat!("---\ntitle: refused\n---\n\n[[gw]] said GWREFUSEX on a long day of many words that make this note rank ",
                                    "below the short ones.\n"));
    put("symptoms/refused.md", "---\ntitle: host refused the order\ncodes: [EC9997, E-INVFID]\n---\n\nRead the host reply first.\n");
    put("symptoms/unknown.md", "---\ntitle: outcome unknown\ncodes: [EC9997]\n---\n\nAsk the status.\n");
    for k in 0..3 {
        put(&format!("cap/{k}.md"), &format!("---\ntitle: cap {k}\n---\n\nZZ_CAPPED here.\n"));
    }
    notes
}

/// The prompts that tell those apart.
fn told() -> Vec<String> {
    let mut told: Vec<String> = [
        "นอกจาก customerDocId มี field อื่นไหม", "why E-BADMAKERID again", "fix ตาม !784", "BUG-740 ยังไม่ปิด", "ECHANNEL TRANSREF",
        "commit + push + Draft MR", "ทำ HTML ให้หน่อย", "!7840", "ปรับ PX12 ด้วย", "ZZ_EVERYWHERE อีกแล้ว",
        "[P3.2][BUY] ระบบแสดง error ตอนจ่าย", "[P3.2][BUY] BUG-740 อีกแล้ว", "the BRD under P3-2", "ดูcustomerDocIdหน่อย", "ตามBUG-740",
        "!784ครับ", "E-BADMAKERIDอีกแล้ว",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    told.push("ก".repeat(2_500) + " customerDocId");
    told.push((0..60).map(|k| format!("10:00:{k:02}.{k}23Z INFO u{k}x{k} ok\n")).collect::<String>() + "ERROR customerDocId");
    told.push((0..60).map(|k| format!("trace {k:08x}-8b52-4c1d-a{k:03}-{k:012x} req-{k}a-x9\n")).collect::<String>() + "ERROR customerDocId");
    told.extend(["ใส่เลขที่ใบอนุญาตด้วย", "licence no", "แก้ src/main/java/OrderPolicy.java"].map(String::from));
    told.push(format!("นอกจาก customerDocId {}{}", "ข้อความยาวมาก ".repeat(400),
                      (0..300).map(|k| format!("ZQ{k}X_{k}")).collect::<Vec<_>>().join(" ")));
    told.extend(["ZZ_CAPPED", "why HOLD_REASON_X", "why HOLD_REASON_Y", "HOLD_REASON_X and HOLD_REASON_Y", "GWREFUSEX again", "why E-INVFID",
                 "EC9997", "TX120R and customerDocId and E-BADMAKERID and !784 and BUG-740",
                 "BUG-231 BUG-240 BUG-250 BUG-740 X410R EC0003 EC9997 E-INVFID GWREFUSEX TRANSREF customerDocId ZZ_CAPPED PSP"].map(String::from));
    told
}

/// A pasted log: timestamps, ids and filler name nothing; the code and the class do.
fn log() -> String {
    let mut lines = Vec::new();
    for m in (0..30).step_by(7) {
        for s in (0..60).step_by(11) {
            lines.push(format!("2026-10-02T10:{m:02}:{s:02}.{:03}Z INFO  [req-{m:04x}{s:04x}-4a5b-8c9d-{:012x}] c.s.o.OrderRetry \
                                attempt={} orderId=ORD-{} customerDocId=DOC{m}{s} status=PAYMENT_PENDING http_status={} took={}ms",
                               m * s, m * 7919 + s, s % 3 + 1, m * 100 + s, 200 + s, m + s));
        }
    }
    lines.join("\n") + "\n2026-10-02T10:31:07.000Z ERROR c.s.o.OrderRetry E-DUPCHARGE charge sent twice\n"
}

/// More words than a recall looks up.
fn many() -> String {
    (0..60).map(|k| format!("FIELD_{k} item{k}Id KEY-{k}")).collect::<Vec<_>>().join(" ")
}

/// Past the characters of a prompt a recall reads.
fn far() -> String {
    "x ".repeat(10_050)
}

/// What is no event, and what Python's JSON reads that JSON does not have.
fn no_event() -> Vec<String> {
    let mut texts: Vec<String> = [
        "", " ", "\n", "{}", "[]", "null", "7", "1.5", "true", r#""BUG-231""#, "not json", "{", "[", r#"{"prompt""#, r#"{"prompt": }"#,
        r#"{"prompt": "BUG-231",}"#, "[1,]", r#"{"prompt": "BUG-231"} x"#, "{'prompt': 'BUG-231'}", r#"{"prompt": "BUG-231"#,
        r#"{"prompt": "a\x"}"#, r#"{"prompt": "\u12"}"#, r#"{"prompt": "\ud83d\u12"}"#, r#"{"prompt": "\u12"#, r#"{"prompt": "\"#,
        "{\"prompt\": \"line\nbreak\"}", r#"{"a": 1 "b": 2}"#, r#"{"a" 1}"#, "{1: 2}", "[1 2]", "nul", "nulls", "-", "01", "1.", "1e", "-x",
        "\u{feff}{\"prompt\": \"BUG-231\"}", "{\"prompt\": \"BUG-231\"}\r\n", "\r\n{\r\n\"prompt\":\r\n\"BUG-231\"\r\n}",
        "{\r\"prompt\": \"BUG-231\",\r\"x\": tru}", "{\n\"prompt\": \"BUG-231\",\n\"x\": tru\n}", r#"{"prompt": "BUG-231"}{"prompt": "X410R"}"#,
        "NaN", "-Infinity", "[NaN, Infinity]", r#"{"prompt": NaN}"#, r#"{"prompt": "BUG-231", "n": [1, {"a": [true, false, null]}, -0.5e-3]}"#,
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    texts.push("9".repeat(5000));
    texts.push("[".repeat(20_000));
    texts
}

/// An event of other kinds than a prompt's text.
fn no_text() -> Vec<Value> {
    vec![json!(null), json!(0), json!(7), json!(1.5), json!(1e16), json!(1e-5), json!(123456789.125), json!(-0.0), json!(true), json!(false),
         json!([]), json!(["BUG-231", 1, null, 2.50]), json!({"text": "BUG-231", "n": [1]}), json!("BUG-231\nX410R\tEC0003"),
         json!("BUG\u{2011}231"), json!("\u{ff22}\u{ff35}\u{ff27}-231")]
}

fn event_in(prompt: &str, session: Value) -> String {
    py::dumps(&json!({"session_id": session, "hook_event_name": "UserPromptSubmit", "cwd": "/work", "prompt": prompt}))
}

fn event(prompt: &str) -> String {
    event_in(prompt, json!("s1"))
}

/// More notes on the shop's shelf (not committed), and records of sessions before this one: one a hook wrote, some
/// that are no JSON, some that are JSON of another kind, one older than a record is kept.
fn setup(home: &Path, _argv: &[String]) {
    for (rel, text) in more() {
        crate::run::write(home.join("shop"), &rel, text);
    }
    let folder = home.join("cache").join("recall");
    std::fs::create_dir_all(&folder).unwrap();
    let write = |name: &str, text: &[u8]| std::fs::write(folder.join(name), text).unwrap();
    write("before.json", py::dumps_ascii(&json!(["shop:cases/double-charge-after-restart.md"])).as_bytes());
    write("broken.json", br#"["shop:cases/double-charge-after-restart.md""#);
    write("latin.json", b"[\"caf\xe9\"]");
    write("number.json", b"7");
    write("nested.json", br#"[["shop:cases/double-charge-after-restart.md"]]"#);
    write("object.json", br#"{"shop:cases/double-charge-after-restart.md": 1}"#);
    write("word.json", br#""abc""#);
    write("old.json", py::dumps_ascii(&json!(["shop:cases/double-charge-after-restart.md"])).as_bytes());
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(8 * 86_400);
    let file = std::fs::File::options().write(true).open(folder.join("old.json")).unwrap();
    file.set_times(std::fs::FileTimes::new().set_accessed(old).set_modified(old)).unwrap();
}

/// The records the hook left: each session's file and what it holds (a part file is named by its process).
fn left(home: &Path) -> Obj {
    let folder = home.join("cache").join("recall");
    let mut found: Vec<Obj> = std::fs::read_dir(folder)
        .unwrap()
        .flatten()
        .map(|f| {
            let name = f.file_name().to_string_lossy().into_owned();
            let name = if suffix(&name) == ".json" { name } else { "a part file".to_string() };
            Obj::Tuple(vec![Obj::Str(name), Obj::Bytes(std::fs::read(f.path()).unwrap())])
        })
        .collect();
    found.sort();
    Obj::List(found)
}

/// `Path.suffix`: the last `.…` of a name, unless the name starts or ends with it.
fn suffix(name: &str) -> &str {
    match name.rfind('.') {
        Some(i) if i > 0 && i < name.len() - 1 => &name[i..],
        _ => "",
    }
}

/// Cases of n commands each, run in turn on one copy of the library (n = 1 to see which command differs).
fn batches(commands: Vec<(Vec<String>, String)>, n: usize) -> Vec<Case> {
    commands
        .chunks(n)
        .map(|part| Case::steps(part.iter().map(|c| c.0.clone()).collect()).stdins(part.iter().map(|c| c.1.clone())))
        .collect()
}

/// Commands with nothing on stdin.
fn plain(commands: impl IntoIterator<Item = Vec<String>>) -> Vec<(Vec<String>, String)> {
    commands.into_iter().map(|argv| (argv, String::new())).collect()
}

fn cases(sample: &Sample) -> Vec<Case> {
    let mut out = Vec::new();
    let (hook, ready) = (argv!["recall", "--hook"], argv!["recall", "zzzunknown"]);
    let hook_and = |more: &[&str]| argv![..&hook, ..more];
    let (told, log, many, far) = (told(), log(), many(), far());
    // the index read as it is, and a jotjam left running behind (`jotjam index --quick`): the index is in step before (the
    // first command) and the hook is the last command, so whenever the jotjam behind does its work the hook reads the same
    out.push(Case::steps(vec![ready.clone(), hook.clone()]).stdins(["".to_string(), event("BUG-231 and X410R")]).env([("JOTJAM_HOOK_SYNC", "0")]));
    out.push(Case::new(hook.clone()).stdin(event("BUG-231")).env([("JOTJAM_HOOK_SYNC", "0"), ("JOTJAM_CACHE", "off")])); // an index in memory, read empty
    for late in ["0.0", "-1", "nan", "x", "", " 2 ", "1e3", "inf"] {
        out.push(Case::steps(vec![ready.clone(), hook.clone()]).stdins(["".to_string(), event("the PSP dashboard and BUG-250")])
            .env([("JOTJAM_HOOK_SYNC", late)]));
    }
    // for a person
    let prompts: Vec<String> = sample.finds.iter().chain(NAMED).map(|s| s.to_string()).chain(told.iter().cloned()).collect();
    out.extend(batches(plain(prompts.iter().map(|q| argv!["recall", q])), 10));
    let json_ones: Vec<String> = every(&prompts, 0, 4).into_iter().chain(every(&told, 1, 2)).collect();
    out.extend(batches(plain(json_ones.iter().map(|q| argv!["recall", "--json", q])), 10));
    let budgeted: Vec<String> = every(&NAMED[..44], 0, 6).iter().map(|s| s.to_string()).chain(told[told.len() - 11..told.len() - 8].iter().cloned()).collect();
    out.extend(batches(plain(BUDGETS.iter().flat_map(|b| budgeted.iter().map(move |q| argv!["recall", "--budget", b, q]))), 10));
    out.extend(batches(plain(["60", "300"].iter().flat_map(|b| every(&NAMED[1..44], 0, 7).into_iter().map(move |q| argv!["recall", "--budget", b, "--json", q]))), 10));
    out.extend(batches(plain(sample.scopes.iter().flat_map(|s| SCOPED.iter().map(move |q| argv!["recall", "--in", s, q]))), 10));
    out.extend(batches(plain(sample.scopes.iter().flat_map(|s| every(SCOPED, 0, 5).into_iter().map(move |q| argv!["recall", "--in", s, "--json", "--budget", "400", q]))), 10));
    out.extend(batches(plain([
        argv!["recall", &log], argv!["recall", "--json", &log], argv!["recall", "--budget", "200", &log], argv!["recall", &many],
        argv!["recall", format!("{many} BUG-231")], argv!["recall", format!("BUG-231 {many}")], argv!["recall", format!("{far}BUG-231")],
        argv!["recall", format!("X410R {far}BUG-231")], argv!["recall", format!("{log}{many} the PSP said EC0003")],
        argv!["recall", "--in", "shop:cases", &log]]), 10));
    out.extend(batches(plain([
        argv!["recall"], argv!["recall", "  "], argv!["recall", "--json"], argv!["recall", "--budget", "x", "BUG-231"],
        argv!["recall", "BUG-231", "--budget"], argv!["recall", "--budget", "", "BUG-231"], argv!["recall", "--budget", "-5", "BUG-231"],
        argv!["recall", "--budget", "1.5", "BUG-231"], argv!["recall", "--budget", "007", "BUG-231"],
        argv!["recall", "--budget", "99999999999", "BUG-231"], argv!["recall", "--budget", "300", "--budget", "9", "BUG-231"],
        argv!["recall", "--jsno", "BUG-231"], argv!["recall", "--format", "md", "BUG-231"], argv!["recall", "--help"],
        argv!["recall", "--", "--json"], argv!["recall", "--", "--hook"], argv!["recall", "--", "BUG-231", "--json"],
        argv!["recall", "--in"], argv!["recall", "--in", "nosuch", "BUG-231"], argv!["recall", "--in", "nosuch", "--jsno", "BUG-231"],
        argv!["recall", "--in", "shop:", "BUG-231"], argv!["recall", "--in", "shop:/cases/", "BUG-231"],
        argv!["recall", "BUG-231", "--in", "shop", "--budget", "300", "--json"], argv!["recall", "BUG-231", "and", "X410R"],
        argv!["recall", "--hook", "BUG-231"], argv!["recall", "--hook", "--", "BUG-231"], argv!["recall", "--json", "--json", "BUG-231"]]), 10));
    // the hook: an event in, the reminder out, each command a session of its own
    let mut asked: Vec<(Vec<String>, String)> = every(&prompts, 0, 4).into_iter().chain(every(&told, 0, 2)).map(|q| (hook.clone(), q)).collect();
    for b in ["0", "120", "4000"] {
        asked.extend(every(&NAMED[..44], 0, 7).into_iter().map(|q| (hook_and(&["--budget", b]), q.to_string())));
    }
    for s in sample.scopes {
        asked.extend(SCOPED[..4].iter().map(|q| (hook_and(&["--in", s]), q.to_string())));
    }
    asked.extend([log.clone(), format!("{many} BUG-231"), format!("{far}BUG-231"), String::new()].into_iter().map(|q| (hook.clone(), q)));
    asked.push((hook_and(&["--json"]), "BUG-231".into()));
    asked.push((hook_and(&["--budget", "200", "--in", "shop:cases"]), "X410R and EC0003".into()));
    out.extend(batches(asked.into_iter().enumerate().map(|(k, (argv, q))| (argv, event_in(&q, json!(format!("s{k}"))))).collect(), 10));
    // a session is reminded of a note once
    let hooks = |n: usize| Case::steps(vec![hook.clone(); n]);
    out.push(hooks(2).stdins(vec![event("BUG-231"); 2]));
    out.push(hooks(3).stdins([event("BUG-231"), event_in("BUG-231", json!("s2")), event_in("BUG-231", json!("s2"))]));
    out.push(hooks(4).stdins([event("BUG-231"), event("the order cutoff"), event("BUG-231 and X410R and the cutoff"), event("X410R")]));
    out.push(hooks(3).stdins([event("X410R and EC0003"), event("the PSP dashboard and BUG-250"), event("PSP")]));
    out.push(hooks(3).stdins([event_in("BUG-231", json!("")), event_in("BUG-231", json!("")), event_in("BUG-231", json!(null))])); // no session: no record
    out.push(hooks(2).stdins(vec![event("BUG-231"); 2]).env([("JOTJAM_CACHE", "off")])); // nowhere to keep one
    out.push(hooks(2).stdins(vec![event_in("BUG-231", json!("../../etc/x y")); 2]));
    out.push(hooks(2).stdins([event_in("BUG-231", json!(format!("ก-ข_1{}", "x".repeat(200)))), event_in("BUG-231", json!(format!("ก-ข_1{}", "x".repeat(120))))]));
    let sessions = [json!(7), json!(0), json!(1.5), json!(true), json!(false), json!(["a", 1]), json!({"a": null}), json!("S 1"), json!("a/b"),
                    json!("é"), json!("😀")];
    out.extend(batches(sessions.into_iter().map(|s| (hook.clone(), event_in("BUG-231", s))).collect(), 10));
    out.push(Case::steps(vec![hook.clone(), hook_and(&["--budget", "300"])])
        .stdins([event_in("BUG-231 and BUG-250", json!(7)), event_in("BUG-250", json!("7"))]));
    // the records of sessions before: read, unreadable, of another kind, too old to keep
    out.extend(batches(["before", "broken", "latin", "number", "nested", "object", "word", "old"].iter()
        .map(|s| (hook.clone(), event_in("BUG-231 and the refund runbook", json!(s)))).collect(), 10));
    out.push(hooks(2).stdins([event_in("EC0003", json!("s9")), event_in("BUG-231 and the refund runbook", json!("old"))])); // the first prunes the old one
    // what is no event
    out.extend(batches(no_event().into_iter().map(|text| (hook.clone(), text)).collect(), 16));
    out.extend(batches(no_text().into_iter().enumerate()
        .map(|(k, prompt)| (hook.clone(), py::dumps_ascii(&json!({"session_id": format!("k{k}"), "prompt": prompt})))).collect(), 10));
    out.extend(batches(vec![
        (hook.clone(), r#"{"session_id": "s1", "prompt": "X410R", "prompt": "BUG-231"}"#.to_string()),
        (hook.clone(), r#"{"prompt": "BUG\u002d231 \ud83d\ude00 \u0e15\u0e31\u0e14\u0e23\u0e2d\u0e1a \"q\" \/ \b\f\n\r\t"}"#.to_string()),
        (hook.clone(), py::dumps_ascii(&json!({"prompt": "BUG-231"})) + "\n" + &" ".repeat(10))], 10));
    // set up wrong: it says how, and the prompt goes on
    let wrong = [hook_and(&["--jsno"]), hook_and(&["--help"]), hook_and(&["--in"]), hook_and(&["--in", "nosuch"]), hook_and(&["--budget", "x"]),
                 hook_and(&["--budget"]), hook_and(&["--format", "md"]), hook_and(&["--in", "nosuch", "--jsno"]), hook_and(&["extra"]),
                 hook_and(&["--", "x"]), argv!["recall", "--budget", "300", "--hook"], argv!["recall", "--hook", "--hook"]];
    out.extend(batches(wrong.into_iter().map(|argv| (argv, event("BUG-231"))).collect(), 12));
    out
}

pub fn module() -> Module {
    Module {
        isolated: true, // the hook keeps a record beside the index: each case has its own
        env: Dict::of([("JOTJAM_HOOK_SYNC", "60")]), // the hook's three seconds for git can run out on a busy machine: here they never do
        setup: Some(setup),
        left: Some(left),
        ..Module::new(cases)
    }
}
