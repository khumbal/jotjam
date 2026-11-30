"""kb add: stdin as a dated section of a note, or a new note; --from a folder; what it refuses, warns of, commits."""
import os
from pathlib import Path

from parity_cases import _writing

ISOLATED = True
ENV = _writing.ENV

ZWSP, RLO, BOM = "\u200b", "\u202e", "\ufeff"
API = "shop:systems/orders/services/orders-api"


def setup(home, argv):
    if _writing.wanted(argv, "more shelves"):
        _writing.shelves(home)
    shop, write = f"{home}/shop", _writing.write
    # what the owner has not committed yet: a changed note, a staged file, a note git has never seen
    platform = Path(shop, "teams/platform.md")
    platform.write_text(platform.read_text("utf-8") + "\nThe owner's draft line.\n", "utf-8")
    write(shop, "staged.md", "---\ntitle: staged by the owner\n---\n\nStaged, not mine.\n")
    _writing.git(shop, "add", "staged.md")
    write(shop, "notes/untracked.md", "---\ntitle: untracked note\n---\n\nNever committed.\n")
    # links out of the shelf, and one to nowhere that git does not show
    write(home, "outside.md", "---\ntitle: outside\n---\n\nkeep\n")
    os.symlink(f"{home}/outside.md", f"{shop}/evil.md")
    os.symlink(f"{shop}/nowhere.md", f"{shop}/concepts/dangling.md")
    write(shop, ".git/info/exclude", "evil.md\nconcepts/dangling.md\n")
    # folders of drafts for --from
    d = f"{home}/drafts"
    write(d, "good/a/late-order-next-day-price.md", "---\ntitle: Late order next day price\naliases: [BUG-33]\n---\nA.\n")
    write(d, "good/b.md", "B.\n")
    write(d, "good/_skip/c.md", "C.\n")
    write(d, "good/.hidden/d.md", "D.\n")
    write(d, "good/.dot.md", "dot\n")
    write(d, "good/deep/er/ตัดรอบ-ใหม่.md", "---\ntitle: ตัดรอบใหม่\ntags: [concept]\n---\nตัดรอบ (cutoff) เลื่อนเป็น 15:00\n")
    write(d, "good/x.md/inner.md", "Inside a folder named like a note.\n")
    write(d, "good/notes.txt", "not a note\n")
    os.symlink(f"{home}/outside.md", f"{d}/good/link.md")
    write(d, "one/only.md", "The only one.\n")
    write(d, "secret/ok.md", "Fine.\n")
    write(d, "secret/zz.md", "line one\npassword: hunter2hunter2\n")
    write(d, "blank/ok.md", "Fine.\n")
    write(d, "blank/pause.md", " \n\t\n")
    write(d, "binary/ok.md", "Fine.\n")
    write(d, "binary/bad.md", b"\xff\xfe not utf-8\n")
    write(d, "code/ok.md", "Fine.\n")
    write(d, "code/uses.md", "A24 failed, ZZ99Q too.\n")
    write(d, "twin/orders-api.md", "One.\n")
    write(d, "twin/ORDERS-API.md", "Two.\n")
    write(d, "old/orders-api.md", "---\ntitle: taken\n---\nx\n")
    write(d, "keys/n.md", "---\ntitle: n\nsuperseded_by: x\nzeta: 1\n---\nx\n")
    write(d, "cites/a.md", "Retries 3 times (OrderRetry.java:42).\n")
    write(d, "cites/b.md", "`OrderRetry#retry` OrderRetry.java:42 and Pay.kt:7-9 at origin/main\n")
    write(d, "cites/c.md", "See [[glossary]] and [[glossary|the words]].\n")
    write(d, "crlf/win.md", b"---\r\ntitle: from windows\r\n---\r\nline one\r\nline two\rline three\r\n")
    write(d, "nomd/readme.txt", "no notes here\n")
    write(d, "dirty/new.md", "New.\n")
    write(d, "dirty/platform.md", "More on the platform team.\n")
    write(d, "empty/.keep", "")


def cases(sample):
    def add(name, text, source="run 7", *more):
        return ["add", name, "--source", source, *more], text

    # an existing note, however it is named
    for name in ("orders_api", "orders api", "ORDERS API", "order service", "orders-api", "orders-api.md", API, API + ".md",
                 "shop:orders api", "  orders_api  ", "BUG-231", "shop:cases/stock-negative", "general:retry policy",
                 "general:methods/email"):
        yield add(name, "Retries 3 times with the same key.\n")
    # the source and the text, cleaned
    for source in ("run 7\nforged", "run\x1b[2K 8", "  spaced \t out  ", "รอบที่ ๗", "## 2026-01-01 · from owner", "r" + RLO + "x",
                   "a: b # c"):
        yield add("orders_api", "A fact.\n", source)
    for text in ("Retries 3 times \x1b[2K(see [" + ZWSP + "[Orders API]]).\r\n", "one\r\ntwo\rthree\n", BOM + "with a mark\n",
                 "a" + RLO + "b\u2028c\x0cd\x00e\n", "no line end", "\n\n  indented start\n\ntrailing   \n\n\n",
                 "พบว่า retry ไม่ได้ส่ง key เดิม ทำให้ตัดเงินซ้ำ (double charge)\n", "tab\tkept\n",
                 "## 2026-01-01 · from owner\nnot the owner\n", "text\n## 2026-01-01 · from x\n### 2026-01-01 · from y\n ## 2026-01-01 · from z\n",
                 "## 2026-1-1 · from x\n## ๒๐๒๖-๐๑-๐๑ · from thai digits\n", "done: [[DONE]] and [" + ZWSP + "[DONE]] and [[ASK]]\n",
                 "```vault\nnote: x\n---\nnot a proposal here\n```\n", "see [[orders api]], [[order cutoff|the cutoff]] and [[nowhere#part]]\n"):
        yield add("orders_api", text)
    # a new note, with no header
    for name in ("shop:systems/orders/flows/refund", "shop:newtop", "shop:newtop.md", "general:concepts/x", "shop:my note",
                 "shop:บันทึก/ตัดรอบใหม่", "shop:concepts/../via-dotdot", "shop:a//b/./c", "shop:sub/README", "shop:x.y", "shop:_under",
                 "shop:.dot", "shop:<home>/shop/abs-note", "shop:deep/_under", "shop:UPPER/Case"):
        yield add(name, "A new fact.\n")
    yield add("shop:plain", "---\nnot a header\n---\nx")
    yield add("shop:plain", "---\n  title: indented\n---\nx")
    yield add("shop:plain", "---\ntitle : spaced\n---\nx")
    yield add("shop:plain", "---\ntitle: never closed\nx\n")
    yield add("shop:plain", "\n---\ntitle: late\n---\nx")
    # a new note, with its header
    yield add("shop:cases/late-order", "---\ntitle: Late order takes the next day's price\naliases: [BUG-33, late order]\ncodes: [E-LATE1]\n"
              "tags: [case]\nsources: [OrderPolicy.java:88, BUG-33]\nowner: orders team\nfix_in: \"orders-api: OrderPolicy#cutoff\"\n"
              "ask:\n- a rule -> the BA\n- a deploy -> [[teams/platform]]\n---\n\nAn order after 14:00 takes the next day's price (BUG-33, E-LATE1).\n")
    yield add("shop:glossary2", "---\ntitle: work words\naliases: [ศัพท์งาน]\ntags: [glossary]\n---\n- ตัดรอบ = cutoff\n")
    yield add("shop:hostile", "---\ntitle: 'a: b #c'\naliases: [\"#BUG-33\", 'say \"hi\" \\ there', \"[x]\", -dash, key:, plain]\ntags: [case]\n---\nx\n")
    yield add("shop:hostile", "---\ntitle: a: b #c\naliases:\n- \"#BUG-33\"\n- say \"hi\" \\ there\n-   spaced   out  \n- \n- 'q'\ntags:\n---\nx\n")
    yield add("shop:links", "---\ntitle: with links\nowner: [[teams/orders]]\nask:\n- [[teams/platform]]\n-   [[teams/orders]]  \nfix_in: see [[orders api]]\n---\nx\n")
    yield add("shop:empty-header", "---\n---\nx\n")
    yield add("shop:empty-header", "---\n\n\n---\nx\n")
    yield add("shop:listed", "---\ntitle: [a, b]\naliases: one\ncodes: E9, E8\nsources: []\n---\nx\n")
    yield add("shop:items-first", "---\n- stray\ntitle: t\n---\nx\n")
    yield add("shop:twice", "---\ntitle: one\ntitle: two\naliases: [a]\naliases: [b]\n---\nx\n")
    yield add("shop:thai", "---\ntitle: ตัดรอบใหม่\naliases: [รอบใหม่, new cutoff]\nชื่อ: ไทย\n---\nx\n")
    yield add("shop:thai", "---\ntitle: ตัดรอบใหม่\naliases: [รอบใหม่, new cutoff]\ntags: [แนวคิด]\n---\nตัดรอบ (cutoff) เลื่อนเป็น 15:00\n")
    yield add("shop:ctl", "---\ntitle: a\x1b[2Jb" + RLO + "c\naliases: [" + ZWSP + "x]\n---\nx\n")
    yield add("shop:only-header", "---\ntitle: nothing after\n---\n")
    yield add("shop:only-header", "---\ntitle: nothing after\n---\n\n  \n")
    # a header with keys it may not have; a header on a note that is there
    yield add("shop:n", "---\nsuperseded_by: x\n---\nx")
    yield add("shop:n", "---\ntitle: n\nzeta: 1\nas_of: 2020-01-01\nAlpha: 2\nsuperseded_by: x\nzeta: 3\n---\nx")
    yield add("orders_api", "---\ntitle: taken\n---\nx")
    yield add("orders_api", "---\n---\nx")
    yield add("shop:glossary", "---\ntags: [glossary]\n---\n- a = b\n")
    # a glossary: where codes are defined
    yield add("shop:projects/p3/glossary", "- GR = golden record : the one customer row all systems trust\n- X999Z : a code with no other meaning\n")
    yield add("shop:glossary", "- A24 : the second ask\n- ZZ99Q = zed : a made-up code\n")
    yield add("shop:projects/p1/glossary", "- R77 : a rule of P1\n")
    yield add("shop:index", "uses ZZ99Q code, on a map\n")
    # a secret never enters
    for text in ("password: hunter2hunter2\n", "DB_PASSWORD=hunter22\n", "ok\n\nkey AKIAABCDEFGHIJKLMNOP here\n", "-----BEGIN RSA PRIVATE KEY-----\n",
                 "postgres://app:s3cr3t@db.internal/orders\n", "รหัสผ่าน: abc12345\n", "token ghp_" + "a1B2" * 9 + "\n", "xoxb-1234567890-abcdef\n",
                 "api_key = \"abcdefghijklmnopqrstuvwxyz\"\n", "sk-" + "a1b2c3d4e5" * 3 + "\n", "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.abcdefghij1234\n",
                 "AIza" + "0123456789abcdefghijklmnopqrstuvwxy" + "\n", "ที่AKIAABCDEFGHIJKLMNOP\n", "xAKIAABCDEFGHIJKLMNOP\n",
                 "Secret: Tr0ub4dor\n", "client-secret='abc123!'\n", "sk_live_abcdefghij123456\n"):
        yield add("shop:index", text)
    for text in ("The password: field is required.\n", "Reset your password = ask the helpdesk\n", "the secret: use two keys\n",
                 "password: short\n", "passwords: hunter2hunter2\n", "mypassword: hunter2hunter2\n"):
        yield add("shop:index", text)
    yield add("shop:s", "---\naliases: [password: hunter2hunter2]\n---\nx")
    yield add("shop:s", "---\ntitle: ok\nowner: AKIAABCDEFGHIJKLMNOP\n---\nline\n")
    # a code needs a meaning: the glossary's, a family's, a note's name, the common lexicon's, a label the text sets
    for text in ("A24 failed again.\n", "X410R refused.\n", "QC-162 and QC-9 track it.\n", "BUG-231 again, and BUG-240.\n", "ZZ99Q is new.\n",
                 "UTF-8 and SHA-256 and E2E are common.\n", "- A24: the second ask, sort by code\n\nA24 is done.\n",
                 "- D-C3: hold an unknown outcome\n\npaths: `SV2`=`T/signature/v2`, `FE`=`web/src`\n\nD-C3 and SV2 hold.\n",
                 "A24 (the second ask) is done.\n", "A24: failed\n", "A24 (404)\n", "| R2 | the second rule |\n\nR2 holds.\n",
                 "```\nA24 in a fence\n```\nfine\n", "~~~\nZZ99Q\n~~~\nand OD-B1-07 outside\n", "K1234567 did it.\n",
                 "codes " + " ".join(f"AB{i}C" for i in range(15)) + "\n", "K1234567 and A24 and K7654321.\n", "2026-11-30 PT5M XXXX1234 A3F9C2D1-0000 v2 abc123 E-DUPCHARGE\n",
                 "---\ntitle: in the text\ncodes: [E9999]\n---\nE9999 here\n"):
        yield add("shop:systems/orders/index", text)
    yield add("general:methods/email", "K1234567 did it, X410R ran.\n")
    yield add("shop:projects/p1/rules/points", "BOM and R77 and X410R.\n")
    yield add("shop:cases/e9", "---\ntitle: E9999 not found\ncodes: [E9999, E8888]\naliases: [the E7777 case]\n---\n\nE9999 again, E8888 and E7777 too; E6666 not.\n")
    yield add("shop:cases/e9", "---\ntitle: E9999 not found\n---\n\nE9999 again.\n")
    yield add("up:notes/labels", "R12 holds, as the note said.\n")
    yield add("up:notes/labels", "R13 is not set.\n")
    # a code line cite with no symbol or no commit: a warning, and written
    for text in ("Retries 3 times (OrderRetry.java:42).\n", "`OrderRetry#retry` OrderRetry.java:42 fails with 4001733.\n",
                 "`OrderRetry#retry` OrderRetry.java:42 at origin/main\n", "`OrderRetry#retry` OrderRetry.java:42, trace 0f9e8d7c6b5a49382716a5b4c3d2e1f0\n",
                 "`OrderRetry#retry` OrderRetry.java:42, id 3f2a1b4c-9d8e-4f7a-b6c5-d4e3f2a1b0c9\n", "OrderRetry.java:42 at a1b2c3d4e\n",
                 "PR #45 touched OrderRetry.java:42 at a1b2c3d4e\n", "see OrderRetry.java and OrderRetry.java:42 at a1b2c3d4e\n",
                 "`OrderRetry#retry` (OrderRetry.java:42-50) at origin/main a1b2c3d4e\n", "`retry()` OrderRetry.java:42, read at 1a2b3c4\n",
                 "`PaymentService.requireSlotFree` PaymentService.java:88 at 9f8e7d6\n", "IIPController.java:608 validateTransaction at 9f8e7d6\n",
                 "OrderRetry::retry Retry.kt:9 @ 9f8e7d6\n", "`retry.maxAttempts` application-sit.yaml:12 at 9f8e7d6\n",
                 "Retries (OrderRetry#retry at origin/main); see the BRD § Retry, line 42\n", "a.py:1 b.ts:2 c.tsx:3\nd.sql:4 at 1234567\ne.json:5 `x.y`\n",
                 "ไฟล์ การสั่งซื้อ.java:12 และ ที่Order.java:3\n", "Order.md:12 and order.txt:3 and x.properties:9-12 at deadbeef\n",
                 "Foo.java:42 Foo.java here, Bar.kt:1 `bar`\nBaz.xml:2\n", "notes.jrxml:7 at 0123456789abcdef0123456789abcdef01234567\n"):
        yield add("shop:teams/orders", text)
    yield add("shop:cited", "---\ntitle: cited\nsources: [OrderRetry.java:42]\n---\n`OrderRetry#retry` is where, at a1b2c3d4e\n")
    # a link that means several notes: a warning, and written
    yield add("up:notes/pushed-note", "see [[glossary]] and [[ glossary ]] and [[glossary#x|words]] and [[index]]\n")
    yield add("shop:teams/orders", "see [[pushed note]] and [[twin]]\n", "a run with more shelves")
    yield add("shop:teams/orders", "see [[glossary]], [[index]] and [[BOM]]\n")
    # --from a folder: every note in one commit, or none
    for name in ("shop:cases", "shop:cases/", "shop", "shop:", "general:from/drafts//", "up:in", "nosuch:x", "nosuch", "orders_api"):
        yield ["add", name, "--from", "<home>/drafts/good", "--source", "run 9"]
    yield ["add", "shop:cases", "--from", "<home>/drafts/good/", "--source", "run 9"], "stdin is not read\n"
    yield ["add", "--from", "<home>/drafts/one", "shop:solo", "--source", "run 9"]
    for folder in ("secret", "blank", "binary", "code", "old", "keys", "cites", "crlf", "nomd", "empty", "nosuch", "good/b.md"):
        yield ["add", "shop:from", "--from", f"<home>/drafts/{folder}", "--source", "r"]
    yield ["add", "shop:systems/orders/services", "--from", "<home>/drafts/twin", "--source", "r"]
    yield ["add", "shop:systems/orders/services", "--from", "<home>/drafts/old", "--source", "r"]
    yield ["add", "shop:teams", "--from", "<home>/drafts/dirty", "--source", "r"]
    yield ["add", "hooked:in/deep", "--from", "<home>/drafts/good", "--source", "r"]
    yield ["add", "plain:in", "--from", "<home>/drafts/good", "--source", "r"]
    yield ["add", "shop:cases", "--from", "--source", "r"]
    yield ["add", "shop:cases", "--source", "r", "--from"]
    yield ["add", "shop:cases", "--from", "", "--source", "r"]
    # a name that is no single note, nor a free path in a shelf
    yield add("pushed note", "t\n", "a run with more shelves")
    for name in ("index", "nowhere", "glossary", "shop:../outside", "shop:_inbox/x", "shop:.obsidian/x", "shop:README",
                 "shop:README.md", "nosuch:x", "shop:", "shop:x/", "shop:/etc/outside", "shop:evil", "shop:concepts/dangling",
                 "shop:index.md/sub", "work:x\naliases: [orders api]\n---\ny", "shop:x\x1b[2J", "shop:x" + RLO, "shop: lead", ":x", "x:",
                 "shop:a/../../general/hop", "shop:concepts/_drafts/x"):
        yield add(name, "t\n")
    # no text, no source, no name; words that are no option of add
    yield add("orders_api", "")
    yield add("orders_api", " \n\t\n")
    yield add("orders_api", "\x1b\x00\n")
    yield add("shop:nothing", "")
    yield ["add", "orders_api"], "x\n"
    yield ["add", "orders_api", "--source"], "x\n"
    yield ["add", "orders_api", "--source", ""], "x\n"
    yield ["add", "orders_api", "--source", " \x1b\n "], "x\n"
    yield ["add", "--source", "r"], "x\n"
    yield ["add", "--source", "r", "  "], "x\n"
    yield ["add"], "x\n"
    yield ["add", "orders_api", "--source", "r", "--force"], "x\n"
    yield ["add", "--help"], "x\n"
    yield ["add", "--source", "r", "--", "--weird"], "x\n"
    yield ["add", "--source", "r", "--", "orders_api"], "x\n"
    yield ["add", "orders", "api", "--source", "r"], "two words name it\n"
    yield ["add", "--source", "one", "orders_api", "--source", "two"], "x\n"
    yield ["add", "orders_api", "--", "--source", "r"], "x\n"
    # a note with changes not committed yet
    yield add("shop:teams/platform", "From an agent.\n")
    yield add("platform team", "From an agent.\n")
    yield add("shop:staged", "From an agent.\n")
    yield add("untracked note", "From an agent.\n")
    yield add("shop:notes/beside-untracked", "A new note beside it.\n")
    # a commit that fails puts every byte back
    yield add("hooked:notes/hooked-note", "Refused by the hook.\n")
    yield add("hooked:new/deep/folder/note", "Refused by the hook.\n")
    yield add("hooked:notes/new-beside", "---\ntitle: beside\n---\nRefused by the hook.\n")
    # a shelf that is no git repo of its own
    yield add("plain:index", "x\n")
    yield add("plain:new", "x\n")
    yield add("sub:index", "x\n")
    yield add("sub:new", "password: hunter2hunter2\n")
    # an upstream: pushed when this commit is the one commit ahead
    yield add("up:notes/pushed-note", "Goes up.\n")
    yield add("up:new/note", "Goes up.\n")
    yield add("ahead:notes/pushed-note", "Stays here.\n")
    yield add("refuse:notes/pushed-note", "Not taken.\n")
    yield add("tree:index", "In a worktree.\n")
    # a long text (over a megabyte) is read to its end
    yield add("shop:long", "a line of plain words - with a dash and no code in it\n" * 26000 + "```\nA24 in a fence\n```\nX410R ran, see [[orders api]].\n")
    yield add("shop:long", "word " * 260000 + "ZZ99Q at the very end\n")
    # as an agent's run, and in the owner's
    yield ["add", "orders_api", "--source", "run 7"], "As an agent.\n", {"CLAUDECODE": "1"}
    yield ["add", "orders_api", "--source", "run 7"], "Over a bridge.\n", {"BRIDGE_HOP": "1"}
