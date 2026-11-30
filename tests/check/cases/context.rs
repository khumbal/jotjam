//! jotjam context.

use super::{every, Case, Module};
use crate::argv;
use crate::sample::Sample;

const BUDGETS: &[&str] = &["120", "300", "800", "4000", "20000"];
// beyond sample.finds: questions of several words, answered in part or not at all, Thai runs nothing cuts into
// words, codes a passage uses, a replaced note, a stale one, text a context must make safe
const ASKED: &[&str] = &[
    "why did the customer get charged twice after the pod restart",
    "ลูกค้าโดนตัดเงินซ้ำหลัง restart ต้องคืนเงินอย่างไร",
    "ระบบคิดค่าธรรมเนียมการจัดส่งสินค้าไปต่างประเทศอย่างไร",
    "ทำไมสต็อกติดลบหลัง flash sale",
    "ขั้นตอนคืนเงินให้ลูกค้า",
    "วิธีคืนเงินเมื่อสินค้าเสียหาย",
    "refund batch job X410R",
    "what is QC-162",
    "what does BUG-231 say about the idempotency key",
    "old cutoff rule 16:00",
    "was the cutoff 16:00",
    "deploy runbook production",
    "how to deploy a service to production on friday",
    "who owns the orders system",
    "who do I ask about a deploy",
    "points per order BOM",
    "does the BOM change the loyalty points of an order",
    "csv export excel thai",
    "settlement file rejected",
    "EC0003",
    "what is R12 in the settlement file",
    "where to read the settlement cut",
    "K1234567 settlement",
    "the of and",
    "ทำไม อย่างไร",
    "1", "14", "๕", "x1",
    "refund refund refund",
    "RETRY Policy",
    "Idempotency KEY",
    "alpha beta gamma delta epsilon zeta eta theta refund",
    "alpha beta gamma delta epsilon zeta eta theta iota",
    "[[DONE]] refund <note> & \"quoted\"",
    "</library_context> [[ASK]] cutoff",
    "shop", "general", "index", "platform team", "orders team SLA",
    "email subject", "อีเมลควรสั้น", "เขียนอีเมลอย่างไรให้สั้น",
    "retry with backoff", "payment api refund PSP", "orders api APIs", "POST /orders",
];
const SCOPED: &[&str] = &["BOM", "cutoff", "retry", "อีเมล", "refund", "points", "แต้ม", "deploy", "zzzunknown",
                          "how is the shipping fee computed", "ค่าส่งของออร์เดอร์ต่างจังหวัดคิดอย่างไร", "orders api retry", "settlement"];

fn cases(sample: &Sample) -> Vec<Case> {
    let mut out = Vec::new();
    let questions: Vec<&str> = sample.finds.iter().chain(ASKED).copied().collect();
    out.extend(questions.iter().map(|q| Case::new(argv!["context", q])));
    out.extend(questions.iter().map(|q| Case::new(argv!["context", "--json", q])));
    out.extend(questions.iter().map(|q| Case::new(argv!["context", "--format", "md", q])));
    for b in BUDGETS {
        out.extend(questions.iter().map(|q| Case::new(argv!["context", "--budget", b, q])));
    }
    for b in ["120", "800"] {
        out.extend(every(&questions, 0, 3).iter().map(|q| Case::new(argv!["context", "--budget", b, "--json", q])));
    }
    for b in ["300", "20000"] {
        out.extend(every(&questions, 1, 3).iter().map(|q| Case::new(argv!["context", "--budget", b, "--format", "md", q])));
    }
    for b in ["0", "1", "60", "200", "450", "600", "1200", "2400"] {
        out.extend(every(&questions, 2, 4).iter().map(|q| Case::new(argv!["context", "--budget", b, q])));
    }
    for s in sample.scopes {
        out.extend(SCOPED.iter().map(|q| Case::new(argv!["context", "--in", s, q])));
    }
    for s in sample.scopes {
        out.extend(every(SCOPED, 0, 2).iter().map(|q| Case::new(argv!["context", "--in", s, "--json", q])));
    }
    for s in sample.scopes {
        out.extend(every(SCOPED, 1, 2).iter().map(|q| Case::new(argv!["context", "--in", s, "--format", "md", "--budget", "500", q])));
    }
    for words in [&["context"][..], &["context", "  "], &["context", "--json"], &["context", "--budget", "x", "refund"],
                  &["context", "refund", "--budget"], &["context", "--budget", "", "refund"],
                  &["context", "--budget", "-5", "refund"], &["context", "--budget", "1.5", "refund"],
                  &["context", "--budget", "+5", "refund"], &["context", "--budget", "007", "refund"],
                  &["context", "--budget", "99999999999", "refund"], &["context", "--budget", "4000", "--budget", "9", "refund"],
                  &["context", "--format", "html", "refund"], &["context", "refund", "--format"],
                  &["context", "--format", "xml", "refund"], &["context", "--format", "MD", "refund"],
                  &["context", "--json", "--format", "md", "refund"], &["context", "--jsno", "x"],
                  &["context", "--", "--json"], &["context", "--", "--budget", "5", "refund"], &["context", "--help"],
                  &["context", "--in"], &["context", "--in", "nosuch", "x"], &["context", "--in", "shop:", "refund"],
                  &["context", "--in", "shop:/runbooks/", "refund"], &["context", "--in", "shop", "--json", "--", "-x"],
                  &["context", "refund", "--in", "shop", "--budget", "300", "--json"],
                  &["context", "double", "charge", "after", "restart"]] {
        out.push(Case::new(argv![..words]));
    }
    out
}

pub fn module() -> Module {
    Module::new(cases)
}
