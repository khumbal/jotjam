"""jotjam recall: what a text names, for a person, and as a prompt hook (the event on stdin, a record of each session
beside the index). Most cases are several commands in turn on one copy of the library: a copy and its index cost
more than a command."""
import json
import os
import time
from pathlib import Path

ISOLATED = True     # the hook keeps a record beside the index: each case has its own
ENV = {"JOTJAM_HOOK_SYNC": "60"}    # the hook's three seconds for git can run out on a busy machine: here they never do

BUDGETS = ["0", "1", "60", "120", "300", "4000"]
# beyond sample.finds: what a prompt names — an identifier, an error code, a ticket, an MR, an alias, a glossary
# word, a map's name — and what names nothing
NAMED = [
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
]
SCOPED = ["BUG-231", "X410R", "cutoff", "BOM", "PSP", "แต้ม", "อีเมล", "OrderRetry.java", "double charge",
          "orders_api and the retry policy", "QC-162", "do it"]
# what a recall tells apart, beyond the sample library: a word few notes hold and one most do, notes that gather
# many things' words by design (a system, a symptom, a team), an acronym a note is named by, a map's name and a
# glossary's word with the same terms, a code a header lists, Thai a glossary cuts, a word in exactly as many notes
# as may hold a name
MORE = {
    "cases/doc-id.md": "---\ntitle: card order misses its doc id\naliases: [BUG-740]\n---\n\n"
                       "TX120R left customerDocId empty; the host said E-BADMAKERID. Fixed in !784. Built as HTML.\n",
    "cases/transref.md": "---\ntitle: TRANSREF on every leg\n---\n\nSend it on buy and sell.\n",
    "projects/px12/index.md": "---\ntitle: project px12\naliases: [PX12]\ntags: [moc]\n---\n\n- [[card order misses its doc id]]\n",
    "cases/px12-scope.md": "---\ntitle: scope\n---\n\nPX12 covers card orders.\n",
    **{f"cases/common-{k}.md": f"---\ntitle: common {k}\n---\n\nEvery one says ZZ_EVERYWHERE.\n" for k in range(5)},
    "projects/p3.2/index.md": "---\ntitle: P3.2 fund\naliases: [P3.2]\ntags: [moc]\n---\n\n- x\n",
    "docs/glossary.md": "---\ntitle: docs glossary\ntags: [glossary]\n---\n\n- P3-2 : the docs folder\n- เลขที่ใบอนุญาต = licence no\n",
    "teams/dev.md": "---\ntitle: dev team\ntags: [team]\n---\n\nWe read the BRD under P3-2.\n",
    "docs/licence.md": "---\ntitle: licence on the form\n---\n\nแบบฟอร์มต้องมีเลขที่ใบอนุญาตของผู้แนะนำ\n",
    "docs/src-file.md": "---\ntitle: policy class\n---\n\nSee OrderPolicy.java for the rule.\n",
    **{f"cases/hold-{k}.md": f"---\ntitle: hold case {k}\n---\n\nHOLD_REASON_X was empty. HOLD_REASON_Y too.\n" for k in range(3)},
    **{f"symptoms/hold-{k}.md": f"---\ntitle: hold symptom {k}\ntags: [symptom]\n---\n\nSee HOLD_REASON_X and HOLD_REASON_Y.\n"
       for k in range(3)},
    "cases/hold-3.md": "---\ntitle: hold case 3\n---\n\nHOLD_REASON_Y again.\n",
    "teams/gw-team.md": "---\ntitle: GWREFUSEX team\ntags: [team]\n---\n\nAsk us about GWREFUSEX.\n",
    "systems/gw/index.md": "---\ntitle: gw\ntags: [system]\nowner: [gw-team]\nfix_in: [a: 1, b: 2]\nask: [x → p, y → q, z → r]\n---\n\n"
                           "The gateway answers GWREFUSEX.\n",
    "cases/refused.md": "---\ntitle: refused\n---\n\n[[gw]] said GWREFUSEX on a long day of many words that make this note rank "
                        "below the short ones.\n",
    "symptoms/refused.md": "---\ntitle: host refused the order\ncodes: [EC9997, E-INVFID]\n---\n\nRead the host reply first.\n",
    "symptoms/unknown.md": "---\ntitle: outcome unknown\ncodes: [EC9997]\n---\n\nAsk the status.\n",
    **{f"cap/{k}.md": f"---\ntitle: cap {k}\n---\n\nZZ_CAPPED here.\n" for k in range(3)},
}
# the prompts that tell those apart
TOLD = [
    "นอกจาก customerDocId มี field อื่นไหม", "why E-BADMAKERID again", "fix ตาม !784", "BUG-740 ยังไม่ปิด", "ECHANNEL TRANSREF",
    "commit + push + Draft MR", "ทำ HTML ให้หน่อย", "!7840", "ปรับ PX12 ด้วย", "ZZ_EVERYWHERE อีกแล้ว",
    "[P3.2][BUY] ระบบแสดง error ตอนจ่าย", "[P3.2][BUY] BUG-740 อีกแล้ว", "the BRD under P3-2", "ดูcustomerDocIdหน่อย", "ตามBUG-740",
    "!784ครับ", "E-BADMAKERIDอีกแล้ว", "ก" * 2_500 + " customerDocId",
    "".join(f"10:00:{k:02d}.{k}23Z INFO u{k}x{k} ok\n" for k in range(60)) + "ERROR customerDocId",
    "".join(f"trace {k:08x}-8b52-4c1d-a{k:03d}-{k:012x} req-{k}a-x9\n" for k in range(60)) + "ERROR customerDocId",
    "ใส่เลขที่ใบอนุญาตด้วย", "licence no", "แก้ src/main/java/OrderPolicy.java",
    "นอกจาก customerDocId " + "ข้อความยาวมาก " * 400 + " ".join(f"ZQ{k}X_{k}" for k in range(300)),
    "ZZ_CAPPED", "why HOLD_REASON_X", "why HOLD_REASON_Y", "HOLD_REASON_X and HOLD_REASON_Y", "GWREFUSEX again", "why E-INVFID",
    "EC9997", "TX120R and customerDocId and E-BADMAKERID and !784 and BUG-740",
    "BUG-231 BUG-240 BUG-250 BUG-740 X410R EC0003 EC9997 E-INVFID GWREFUSEX TRANSREF customerDocId ZZ_CAPPED PSP",
]
# a pasted log: timestamps, ids and filler name nothing; the code and the class do
LOG = "\n".join(
    f"2026-10-02T10:{m:02d}:{s:02d}.{m * s:03d}Z INFO  [req-{m:04x}{s:04x}-4a5b-8c9d-{m * 7919 + s:012x}] c.s.o.OrderRetry "
    f"attempt={s % 3 + 1} orderId=ORD-{m * 100 + s} customerDocId=DOC{m}{s} status=PAYMENT_PENDING http_status={200 + s} took={m + s}ms"
    for m in range(0, 30, 7) for s in range(0, 60, 11)) + "\n2026-10-02T10:31:07.000Z ERROR c.s.o.OrderRetry E-DUPCHARGE charge sent twice\n"
MANY = " ".join(f"FIELD_{k} item{k}Id KEY-{k}" for k in range(60))      # more words than a recall looks up
FAR = "x " * 10_050      # past the characters of a prompt a recall reads
# what is no event, and what Python's JSON reads that JSON does not have
NO_EVENT = [
    "", " ", "\n", "{}", "[]", "null", "7", "1.5", "true", '"BUG-231"', "not json", "{", "[", '{"prompt"', '{"prompt": }',
    '{"prompt": "BUG-231",}', "[1,]", '{"prompt": "BUG-231"} x', "{'prompt': 'BUG-231'}", '{"prompt": "BUG-231',
    '{"prompt": "a\\x"}', '{"prompt": "\\u12"}', '{"prompt": "\\ud83d\\u12"}', '{"prompt": "\\u12', '{"prompt": "\\',
    '{"prompt": "line\nbreak"}', '{"a": 1 "b": 2}', '{"a" 1}', "{1: 2}", "[1 2]", "nul", "nulls", "-", "01", "1.", "1e", "-x",
    '\ufeff{"prompt": "BUG-231"}', '{"prompt": "BUG-231"}\r\n', '\r\n{\r\n"prompt":\r\n"BUG-231"\r\n}',
    '{\r"prompt": "BUG-231",\r"x": tru}', '{\n"prompt": "BUG-231",\n"x": tru\n}', '{"prompt": "BUG-231"}{"prompt": "X410R"}',
    "NaN", "-Infinity", "[NaN, Infinity]", '{"prompt": NaN}', '{"prompt": "BUG-231", "n": [1, {"a": [true, false, null]}, -0.5e-3]}',
    "9" * 5000, "[" * 20_000,
]
# an event of other kinds than a prompt's text
NO_TEXT = [None, 0, 7, 1.5, 1e16, 1e-5, 123456789.125, -0.0, True, False, [], ["BUG-231", 1, None, 2.50],
           {"text": "BUG-231", "n": [1]}, "BUG-231\nX410R\tEC0003", "BUG\u2011231", "\uff22\uff35\uff27-231"]


def event(prompt, session="s1", **more):
    return json.dumps({"session_id": session, "hook_event_name": "UserPromptSubmit", "cwd": "/work", "prompt": prompt, **more},
                      ensure_ascii=False)


def setup(home):
    """More notes on the shop's shelf (not committed), and records of sessions before this one: one a hook wrote, some
    that are no JSON, some that are JSON of another kind, one older than a record is kept."""
    for rel, text in MORE.items():
        path = Path(home, "shop", rel)
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, "utf-8")
    folder = Path(home, "cache", "recall")
    folder.mkdir(parents=True)
    (folder / "before.json").write_text(json.dumps(["shop:cases/double-charge-after-restart.md"]), "utf-8")
    (folder / "broken.json").write_text('["shop:cases/double-charge-after-restart.md"', "utf-8")
    (folder / "latin.json").write_bytes(b'["caf\xe9"]')
    (folder / "number.json").write_text("7", "utf-8")
    (folder / "nested.json").write_text('[["shop:cases/double-charge-after-restart.md"]]', "utf-8")
    (folder / "object.json").write_text('{"shop:cases/double-charge-after-restart.md": 1}', "utf-8")
    (folder / "word.json").write_text('"abc"', "utf-8")
    (folder / "old.json").write_text(json.dumps(["shop:cases/double-charge-after-restart.md"]), "utf-8")
    old = time.time() - 8 * 86_400
    os.utime(folder / "old.json", (old, old))


def left(home):
    """The records the hook left: each session's file and what it holds (a part file is named by its process)."""
    folder = Path(home, "cache", "recall")
    return sorted((f.name if f.suffix == ".json" else "a part file", f.read_bytes()) for f in folder.iterdir())


def batches(commands, n=10):
    """Cases of n commands each, run in turn on one copy of the library (n = 1 to see which command differs)."""
    commands = [c if isinstance(c, tuple) else (c, "") for c in commands]
    for k in range(0, len(commands), n):
        part = commands[k:k + n]
        yield [argv for argv, _ in part], [stdin for _, stdin in part]


def cases(sample):
    hook, ready = ["recall", "--hook"], ["recall", "zzzunknown"]
    # the index read as it is, and a jotjam left running behind (`jotjam index --quick`): the index is in step before (the
    # first command) and the hook is the last command, so whenever the jotjam behind does its work the hook reads the same
    yield [ready, hook], ["", event("BUG-231 and X410R")], {"JOTJAM_HOOK_SYNC": "0"}
    yield hook, event("BUG-231"), {"JOTJAM_HOOK_SYNC": "0", "JOTJAM_CACHE": "off"}     # an index in memory, read empty
    for late in ("0.0", "-1", "nan", "x", "", " 2 ", "1e3", "inf"):
        yield [ready, hook], ["", event("the PSP dashboard and BUG-250")], {"JOTJAM_HOOK_SYNC": late}
    # for a person
    prompts = sample.finds + NAMED + TOLD
    yield from batches(["recall", q] for q in prompts)
    yield from batches(["recall", "--json", q] for q in prompts[::4] + TOLD[1::2])
    yield from batches(["recall", "--budget", b, q] for b in BUDGETS for q in NAMED[:44:6] + TOLD[-11:-8])
    yield from batches(["recall", "--budget", b, "--json", q] for b in ("60", "300") for q in NAMED[1:44:7])
    yield from batches(["recall", "--in", s, q] for s in sample.scopes for q in SCOPED)
    yield from batches(["recall", "--in", s, "--json", "--budget", "400", q] for s in sample.scopes for q in SCOPED[::5])
    yield from batches([
        ["recall", LOG], ["recall", "--json", LOG], ["recall", "--budget", "200", LOG], ["recall", MANY],
        ["recall", MANY + " BUG-231"], ["recall", "BUG-231 " + MANY], ["recall", FAR + "BUG-231"],
        ["recall", "X410R " + FAR + "BUG-231"], ["recall", LOG + MANY + " the PSP said EC0003"],
        ["recall", "--in", "shop:cases", LOG]])
    yield from batches([
        ["recall"], ["recall", "  "], ["recall", "--json"], ["recall", "--budget", "x", "BUG-231"],
        ["recall", "BUG-231", "--budget"], ["recall", "--budget", "", "BUG-231"], ["recall", "--budget", "-5", "BUG-231"],
        ["recall", "--budget", "1.5", "BUG-231"], ["recall", "--budget", "007", "BUG-231"],
        ["recall", "--budget", "99999999999", "BUG-231"], ["recall", "--budget", "300", "--budget", "9", "BUG-231"],
        ["recall", "--jsno", "BUG-231"], ["recall", "--format", "md", "BUG-231"], ["recall", "--help"],
        ["recall", "--", "--json"], ["recall", "--", "--hook"], ["recall", "--", "BUG-231", "--json"],
        ["recall", "--in"], ["recall", "--in", "nosuch", "BUG-231"], ["recall", "--in", "nosuch", "--jsno", "BUG-231"],
        ["recall", "--in", "shop:", "BUG-231"], ["recall", "--in", "shop:/cases/", "BUG-231"],
        ["recall", "BUG-231", "--in", "shop", "--budget", "300", "--json"], ["recall", "BUG-231", "and", "X410R"],
        ["recall", "--hook", "BUG-231"], ["recall", "--hook", "--", "BUG-231"], ["recall", "--json", "--json", "BUG-231"]])
    # the hook: an event in, the reminder out, each command a session of its own
    asked = [(hook, q) for q in prompts[::4] + TOLD[::2]]
    asked += [(hook + ["--budget", b], q) for b in ("0", "120", "4000") for q in NAMED[:44:7]]
    asked += [(hook + ["--in", s], q) for s in sample.scopes for q in SCOPED[:4]]
    asked += [(hook, q) for q in (LOG, MANY + " BUG-231", FAR + "BUG-231", "")]
    asked += [(hook + ["--json"], "BUG-231"), (hook + ["--budget", "200", "--in", "shop:cases"], "X410R and EC0003")]
    yield from batches((argv, event(q, f"s{k}")) for k, (argv, q) in enumerate(asked))
    # a session is reminded of a note once
    yield [hook] * 2, [event("BUG-231")] * 2
    yield [hook] * 3, [event("BUG-231"), event("BUG-231", "s2"), event("BUG-231", "s2")]
    yield [hook] * 4, [event("BUG-231"), event("the order cutoff"), event("BUG-231 and X410R and the cutoff"), event("X410R")]
    yield [hook] * 3, [event("X410R and EC0003"), event("the PSP dashboard and BUG-250"), event("PSP")]
    yield [hook] * 3, [event("BUG-231", ""), event("BUG-231", ""), event("BUG-231", None)]       # no session: no record
    yield [hook] * 2, [event("BUG-231")] * 2, {"JOTJAM_CACHE": "off"}                               # nowhere to keep one
    yield [hook] * 2, [event("BUG-231", "../../etc/x y"), event("BUG-231", "../../etc/x y")]
    yield [hook] * 2, [event("BUG-231", "ก-ข_1" + "x" * 200), event("BUG-231", "ก-ข_1" + "x" * 120)]
    yield from batches((hook, event("BUG-231", s)) for s in (7, 0, 1.5, True, False, ["a", 1], {"a": None}, "S 1", "a/b", "é", "😀"))
    yield [hook, hook + ["--budget", "300"]], [event("BUG-231 and BUG-250", 7), event("BUG-250", "7")]
    # the records of sessions before: read, unreadable, of another kind, too old to keep
    yield from batches((hook, event("BUG-231 and the refund runbook", s))
                       for s in ("before", "broken", "latin", "number", "nested", "object", "word", "old"))
    yield [hook] * 2, [event("EC0003", "s9"), event("BUG-231 and the refund runbook", "old")]   # the first prunes the old one
    # what is no event
    yield from batches(((hook, text) for text in NO_EVENT), 16)
    yield from batches((hook, json.dumps({"session_id": f"k{k}", "prompt": prompt})) for k, prompt in enumerate(NO_TEXT))
    yield from batches([
        (hook, '{"session_id": "s1", "prompt": "X410R", "prompt": "BUG-231"}'),
        (hook, '{"prompt": "BUG\\u002d231 \\ud83d\\ude00 \\u0e15\\u0e31\\u0e14\\u0e23\\u0e2d\\u0e1a \\"q\\" \\/ \\b\\f\\n\\r\\t"}'),
        (hook, json.dumps({"prompt": "BUG-231"}) + "\n" + " " * 10)])
    # set up wrong: it says how, and the prompt goes on
    yield from batches([(argv, event("BUG-231")) for argv in (
        hook + ["--jsno"], hook + ["--help"], hook + ["--in"], hook + ["--in", "nosuch"], hook + ["--budget", "x"],
        hook + ["--budget"], hook + ["--format", "md"], hook + ["--in", "nosuch", "--jsno"], hook + ["extra"], hook + ["--", "x"],
        ["recall", "--budget", "300", "--hook"], ["recall", "--hook", "--hook"])], 12)
