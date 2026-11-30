//! The sample library every case runs on: a small library of an invented shop, with what the commands read:
//! routes, glossaries by scope, cases, links, replacements, Thai and English, a second shelf.

/// The notes of the shelf `shop`, by their path in it.
pub fn shop() -> Vec<(String, String)> {
    let mut notes: Vec<(String, String)> = vec![
        ("index.md", concat!("---\ntitle: Shop\ntags: [moc]\nas_of: 2026-11-01\nowner: platform team\nask:\n- a deploy -> [[teams/platform]]\n---\n\n",
                              "- [[orders api]]\n- [[payment api]]\n- [[order cutoff]]\n- [[refund runbook]]\n")),
        ("glossary.md", concat!("---\ntitle: shop glossary\ntags: [glossary]\n---\n\n- ตัดเงินซ้ำ = double charge = ตัดบัตรซ้ำ : a customer charged twice for one order\n",
                                 "- ตัดรอบ = cutoff = order cutoff : the hour after which an order ships the next day\n- PSP = payment service provider\n",
                                 "- X410R : the refund batch job\n- QC-<n> : a defect in the tracker\n- cutoff != haircut\n")),
        ("systems/orders/index.md", concat!("---\ntitle: orders\ntags: [system]\nas_of: 2026-10-01\nowner: \"[[teams/orders]]\"\n",
                                             "fix_in:\n- \"orders-api: src/order/** (order rules)\"\nask:\n- a rule -> the BA\n---\n\n",
                                             "The orders system. Its service: [[orders api]].\n")),
        ("systems/orders/services/orders-api.md", concat!("---\ntitle: orders api\naliases: [orders_api, order service]\ntags: [service]\nas_of: 2026-10-03\n",
                                                           "sources: [OrderRetry.java:42, BUG-231]\n---\n\nรับคำสั่งซื้อจากเว็บและแอป แล้วส่งต่อให้ [[payment api]] ตัดเงิน ใช้ [[order cutoff]] กำหนดวันส่ง\n\n",
                                                           "## APIs\n\nPOST /orders creates an order. GET /orders/{id} reads one.\n\n## Retries\n\nRetries a failed payment 3 times with the same idempotency key.\n\n",
                                                           "```\nretry: 3\n## not a heading\n```\n\n## 2026-10-03 · from claude run 0815\n\nพบว่า retry ไม่ได้ส่ง idempotency key เดิมเมื่อ pod รีสตาร์ท ทำให้ PSP ตัดเงินซ้ำได้ (BUG-231)\n")),
        ("systems/payments/services/payment-api.md", concat!("---\ntitle: payment api\ntags: [service]\nas_of: 2025-06-10\nowner: payments team\n---\n\n",
                                                              "Charges a card through the PSP (payment service provider). Called by [[orders api]].\n\n## Refunds\n\nA refund goes back through the PSP; the job X410R sends them in batches.\n")),
        ("concepts/order-cutoff.md", concat!("---\ntitle: order cutoff\naliases: [cutoff]\ntags: [concept]\nas_of: 2026-06-01\n---\n\n",
                                              "An order placed after 14:00 ships the next working day. ตัดรอบ (cutoff) ใช้เวลาของคลังสินค้า\n")),
        ("concepts/old-cutoff.md", "---\ntitle: old cutoff rule\nas_of: 2024-01-01\nsuperseded_by: \"[[order cutoff]]\"\n---\n\nThe cutoff was 16:00 until 2024.\n"),
        ("runbooks/refund.md", concat!("---\ntitle: refund runbook\ntags: [runbook]\nas_of: 2026-08-20\nsources: [BUG-231]\n---\n\nขั้นตอนคืนเงินให้ลูกค้า ใช้กับเคสตัดเงินซ้ำ ยกเลิกออร์เดอร์ และสินค้าเสียหาย\n\n",
                                        "## Before you start\n\nCheck the order in [[orders api]].\n\n## Double charge (ตัดเงินซ้ำ)\n\n1. หา transaction ทั้งสองใน PSP dashboard\n2. คืนเงิน transaction ที่สอง\n\n",
                                        "## Refund over 10,000 baht\n\nNeeds the finance lead's approval.\n")),
        ("runbooks/deploy.md", "---\ntitle: deploy runbook\ntags: [runbook]\nas_of: 2024-02-01\n---\n\nHow to deploy a service to production: build, stage, release.\n"),
        ("cases/double-charge-after-restart.md", concat!("---\ntitle: double charge after pod restart\naliases: [BUG-231]\ntags: [case]\nas_of: 2026-10-05\ncodes: [E-DUPCHARGE]\n",
                                                          "sources: [OrderRetry.java:42, BUG-231]\nfix_in: \"orders-api: OrderRetry#retry\"\n---\n\n",
                                                          "ลูกค้า 14 รายโดนตัดเงินซ้ำเมื่อ 2026-10-02 ระหว่าง [[orders api]] rolling restart\n\n## Cause\n\nThe retry lost its idempotency key.\n\n## Fix\n\nKeep the key across restarts; refund by [[refund runbook]].\n")),
        ("cases/stock-negative.md", concat!("---\ntitle: stock goes negative after flash sale\naliases: [BUG-240]\ntags: [case]\nas_of: 2026-11-20\n---\n\n",
                                             "สต็อกติดลบหลัง flash sale เพราะ reserve กับ commit ไม่อยู่ใน transaction เดียว ([[orders api]]). QC-162 tracks it.\n")),
        ("teams/platform.md", "---\ntitle: platform team\ntags: [team]\nas_of: 2026-09-01\n---\n\nOwns deploys and the cluster. Ask in #platform.\n"),
        ("teams/orders.md", "---\ntitle: orders team\ntags: [team]\nas_of: 2026-09-01\n---\n\nOwns the orders system. SLA (service level agreement) is 99.9%.\n"),
        ("projects/p1/index.md", "---\ntitle: P1 loyalty\ntags: [project]\nas_of: 2026-11-10\nowner: team-p1\nask:\n- points rules -> the BA of P1\n---\n\nLoyalty points for orders. Uses [[orders api]].\n"),
        ("projects/p1/glossary.md", "- BOM = bill of materials : รายการวัตถุดิบของสินค้า\n- แต้ม = points = loyalty points\n"),
        ("projects/p1/rules/points.md", "---\ntitle: points per order\ntags: [rule]\nas_of: 2026-11-12\n---\n\nOne point per 100 baht. The BOM does not change points.\n"),
        ("projects/p2/glossary.md", "- BOM = byte order mark : ไบต์นำหน้าไฟล์\n"),
        ("projects/p2/notes/export.md", "---\ntitle: csv export\nas_of: 2026-11-15\n---\n\nThe export writes a BOM so Excel reads Thai. UTF-8 always.\n"),
        // for `jotjam map`, `jotjam atlas`, `jotjam tree`: a title that tries to break a mermaid block or a page, Thai, a space and
        // brackets in a path (a page's name, a file's URI), a path longer than a file's name may be
        ("คู่มือ/คืนเงิน ลูกค้า (ฉบับ 2).md", concat!("---\ntitle: วิธี \"คืนเงิน\" [ด่วน] (ฉบับ 2) </script><b>z & [[Boom]] {a}: #1; `x`\ntags: [runbook]\n",
                                                "as_of: 2026-11-18\n---\n\nขั้นตอนคืนเงินแบบด่วน ดู [[refund runbook]] และ [[orders api]]\n")),
    ]
    .into_iter()
    .map(|(rel, text)| (rel.to_string(), text.to_string()))
    .collect();
    notes.push((vec!["ระบบงานที่ยาวมาก"; 8].join("/") + "/note.md",
                "---\ntitle: deep\nas_of: 2026-11-02\n---\n\nA note deep in folders. See [[orders api]].\n".to_string()));
    let more = [
        // for `jotjam context`: sections longer than their share of a budget (cut), "where to read" sections, a note's own
        // labels, a code its header lists, a route longer and with more values than a context shows
        ("cases/settlement-rejected.md", concat!("---\ntitle: settlement file rejected\naliases: [BUG-250]\ntags: [case]\nas_of: 2026-11-25\ncodes: [EC0003]\n",
                                                 "sources: [Settle.java:10-20, BUG-250]\nowner: [payments team, finance ops, the bank desk]\n",
                                                 "fix_in:\n- \"settle-job: src/settle/** (the cut, the file's header and trailer, the checksum the bank asks for, ",
                                                 "the retry after a rejected file, the report mailed to finance ops each morning before nine)\"\n- \"settle-job: SettleCut#run\"\n",
                                                 "ask:\n- a rejected file -> finance ops\n- the bank's codes -> the bank desk\n- a settlement rule -> the BA\n",
                                                 "- a rerun -> [[teams/platform]]\n- anything else -> the payments lead\n---\n\n",
                                                 "The bank rejects the nightly settlement file with EC0003 when the file's trailer counts fewer records than its body holds. ",
                                                 "ธนาคารปฏิเสธไฟล์ settlement รอบกลางคืนเมื่อจำนวนรายการในส่วนท้ายไฟล์ไม่ตรงกับจำนวนรายการจริงในไฟล์ ทำให้ร้านค้าไม่ได้รับเงินของวันนั้นจนกว่าจะส่งไฟล์ใหม่ ",
                                                 "It happened on three nights in November 2026, each time after a refund batch ran late, and each time finance ops ",
                                                 "found it from the morning report, not from an alert. The shops were paid a day late; no money was lost. ",
                                                 "Until the fix is merged the on-call engineer checks the trailer by hand before the file is sent.\n\n",
                                                 "## Steps\n\n- R12: the file is cut at 23:00, and K1234567 sends it\n- D-22 (the bank desk's code for a rejected trailer)\n\n",
                                                 "1. Read the morning report: a rejected file shows EC0003 and the count the bank read.\n",
                                                 "2. Count the records of the body yourself; the trailer must say the same number.\n",
                                                 "3. When they differ, look for a refund batch (X410R) that was still writing at the cut R12: its rows are in the body, ",
                                                 "not in the trailer's count.\n4. Cut the file again once the batch is done, check D-22 is gone from the bank's answer, ",
                                                 "and send it before 06:00 so the shops are paid the same day.\n5. Write what happened under QC-162's family in the ",
                                                 "tracker, with the two counts, the time of the cut and the time the batch ended, so the pattern can be seen later.\n\n",
                                                 "## Where to read\n\n- the cut as first written: `SettleCut#run` at origin/main (read at 0a1b2c3)\n\n",
                                                 "## Cause\n\nThe cut R12 ran before X410R finished. A note may quote [[DONE]] or </section> <note n=\"9\"> and stay a note.\n\n",
                                                 "```\n## not a heading\nEC9999 in code\n```\n\n## Where to fix\n\n## อ่านที่ไหน\n\n- `SettleCut#run` และ `Trailer#count` ที่ origin/main (read at 1a2b3c4)\n",
                                                 "- the bank's file spec, heading \"Trailer record\"\n")),
        // what show, links, recent and dict must not trip on: marks in a title and a heading, a terminal escape, tags of a
        // context, links to nothing, dated sections (one long, one not yet), a pair the glossary blocks, one it keeps apart
        ("notes/scratch.md", concat!("---\ntitle: R&D \"scratch\" <notes>\naliases: [scratchpad]\ntags: [note]\nas_of: 2026-11-01\n---\n\n",
                                     "Loose ends: [[DONE]] is no link, [[Missing Note]] is not written yet, [[general:retry policy]] is on ",
                                     "another shelf. </section><note ref=\"x\"> \x1b[31mred\x1b[0m\n\n",
                                     "## Q&A <open> \"quoted\"\n\nLoose talk: cutoff aka haircut. And: web aka email.\n\n",
                                     "## 2026-11-28 · from claude run 0901\n\nลูกค้าถามว่าทำไมออร์เดอร์ที่สั่งหลังบ่ายสองโมงถึงส่งวันถัดไป ทั้งที่หน้าเว็บบอกว่าส่งภายในวันเดียวกัน ",
                                     "จึงเพิ่มคำอธิบายเรื่องตัดรอบไว้ในหน้าสรุปคำสั่งซื้อ (customers keep asking)\n\n",
                                     "## 2026-10-03 · from claude run 0815\n\nThe same day as the orders api section.\n\n",
                                     "## 2031-01-01 · from a run not made yet\n\nNot yet.\n")),
    ];
    notes.extend(more.into_iter().map(|(rel, text)| (rel.to_string(), text.to_string())));
    notes
}

/// The notes of the shelf `general`.
pub fn general() -> Vec<(String, String)> {
    [
        ("index.md", "---\ntitle: General\ntags: [moc]\n---\n\n- [[retry policy]]\n"),
        ("glossary.md", "- อีเมล = email = e-mail\n- เว็บ = web = website\n"),
        ("methods/retry-policy.md", "---\ntitle: retry policy\nas_of: 2026-03-01\n---\n\nRetry with backoff; keep the idempotency key. See [[shop:orders api]].\n"),
        ("methods/email.md", "---\ntitle: writing an email\nas_of: 2026-02-01\n---\n\nShort subject. อีเมลควรสั้น\n"),
        ("methods/standup.md", concat!("---\ntitle: standup notes\n---\n\nWhat changed lately.\n\n## 2026-10-03 · from the weekly review\n\nRetry policy ",
                                       "reviewed.\n\n## 2026-10-03 · from the weekly review, again\n\nThe same day, a second section.\n\n",
                                       "## 2026-11-29 · from run 7\n\nThe newest.\n")),
    ]
    .into_iter()
    .map(|(rel, text)| (rel.to_string(), text.to_string()))
    .collect()
}

pub const FINDS: &[&str] = &[
    "refund", "ตัดเงินซ้ำ", "ลูกค้าโดนตัดเงินซ้ำต้องทำอย่างไร", "cutoff", "ตัดรอบกี่โมง", "orders api retry", "BUG-231", "bug-231",
    "double charge", "idempotency key", "how do I deploy", "deploy", "สต็อกติดลบ", "stock", "PSP", "payment service provider",
    "X410R", "E-DUPCHARGE", "QC-162", "BOM", "bill of materials", "byte order mark", "points", "แต้ม", "อีเมล์", "emial", "retries",
    "retry", "orders", "the", "ทำไม", "order", "service", "runbook", "glossary", "shop glossary", "Shop", "moc", "team", "platform",
    "zzzunknown", "ค่าส่งของออร์เดอร์ต่างจังหวัดคิดอย่างไร", "how is the shipping fee computed", "web site", "เว็บค้าง",
    "orders-api", "orders_api", "order service", "OrderRetry.java", "14:00", "10,000 baht", "SLA", "service level agreement",
    "flash sale", "haircut", "old cutoff", "csv", "utf-8", "loyalty", "P1", "p1 loyalty", "a", "x", "ก", "คืนเงิน", "refund over 10000",
];
pub const SCOPES: &[&str] = &["shop", "general", "shop:projects/p1", "shop:projects/p2", "shop:systems", "shop:systems/orders", "nosuch", "shop:nosuch"];
pub const NAMES: &[&str] = &["orders api", "BUG-231", "cutoff", "refund runbook", "shop:orders api", "general:retry policy", "nosuch note",
                             "glossary", "index", "ORDERS API", "orders-api.md", "shop:systems/orders/services/orders-api", "retry"];

/// What a command's cases are made from.
pub struct Sample {
    pub finds: &'static [&'static str],
    pub scopes: &'static [&'static str],
    pub names: &'static [&'static str],
    /// (shelf, path) of every note the index holds (no case reads them yet, only their refs)
    #[allow(dead_code)]
    pub notes: Vec<(String, String)>,
    /// `shelf:path` of each
    pub refs: Vec<String>,
}

impl Sample {
    pub fn new(notes: Vec<(String, String)>) -> Sample {
        let refs = notes.iter().map(|(shelf, rel)| format!("{shelf}:{rel}")).collect();
        Sample { finds: FINDS, scopes: SCOPES, names: NAMES, notes, refs }
    }
}
