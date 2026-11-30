"""jotjam context."""

BUDGETS = ["120", "300", "800", "4000", "20000"]
# beyond sample.finds: questions of several words, answered in part or not at all, Thai runs nothing cuts into
# words, codes a passage uses, a replaced note, a stale one, text a context must make safe
ASKED = [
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
]
SCOPED = ["BOM", "cutoff", "retry", "อีเมล", "refund", "points", "แต้ม", "deploy", "zzzunknown",
          "how is the shipping fee computed", "ค่าส่งของออร์เดอร์ต่างจังหวัดคิดอย่างไร", "orders api retry", "settlement"]


def cases(sample):
    questions = sample.finds + ASKED
    yield from (["context", q] for q in questions)
    yield from (["context", "--json", q] for q in questions)
    yield from (["context", "--format", "md", q] for q in questions)
    yield from (["context", "--budget", b, q] for b in BUDGETS for q in questions)
    yield from (["context", "--budget", b, "--json", q] for b in ("120", "800") for q in questions[::3])
    yield from (["context", "--budget", b, "--format", "md", q] for b in ("300", "20000") for q in questions[1::3])
    yield from (["context", "--budget", b, q] for b in ("0", "1", "60", "200", "450", "600", "1200", "2400")
                for q in questions[2::4])
    yield from (["context", "--in", s, q] for s in sample.scopes for q in SCOPED)
    yield from (["context", "--in", s, "--json", q] for s in sample.scopes for q in SCOPED[::2])
    yield from (["context", "--in", s, "--format", "md", "--budget", "500", q] for s in sample.scopes for q in SCOPED[1::2])
    yield from (["context"], ["context", "  "], ["context", "--json"], ["context", "--budget", "x", "refund"],
                ["context", "refund", "--budget"], ["context", "--budget", "", "refund"],
                ["context", "--budget", "-5", "refund"], ["context", "--budget", "1.5", "refund"],
                ["context", "--budget", "+5", "refund"], ["context", "--budget", "007", "refund"],
                ["context", "--budget", "99999999999", "refund"], ["context", "--budget", "4000", "--budget", "9", "refund"],
                ["context", "--format", "html", "refund"], ["context", "refund", "--format"],
                ["context", "--format", "xml", "refund"], ["context", "--format", "MD", "refund"],
                ["context", "--json", "--format", "md", "refund"], ["context", "--jsno", "x"],
                ["context", "--", "--json"], ["context", "--", "--budget", "5", "refund"], ["context", "--help"],
                ["context", "--in"], ["context", "--in", "nosuch", "x"], ["context", "--in", "shop:", "refund"],
                ["context", "--in", "shop:/runbooks/", "refund"], ["context", "--in", "shop", "--json", "--", "-x"],
                ["context", "refund", "--in", "shop", "--budget", "300", "--json"],
                ["context", "double", "charge", "after", "restart"])
