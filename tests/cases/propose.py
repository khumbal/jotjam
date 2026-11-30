"""jotjam propose: the ```vault blocks on stdin, each stored as a proposal in its shelf's _inbox/."""
import os
import time
from pathlib import Path

from cases import _writing

ISOLATED = True
ENV = _writing.ENV
# when it was proposed (a proposal's id and its `proposed:` line), and the ids `setup` took: how many of them come
# before the proposal that had to step past one depends on the second it was made in
MASK = r"(?:\('_inbox/\d{8}-\d{6}-1\.md', 'taken\\n'\), )+|\d{8}-\d{6}"

ZWSP, RLO, LSEP, BOM = "\u200b", "\u202e", "\u2028", "\ufeff"


def setup(home, argv):
    if _writing.wanted(argv, "more shelves"):
        _writing.shelves(home)
        # inboxes that are no plain folder inside their shelf: a link out, a link to nowhere, a link inside, a file
        os.mkdir(f"{home}/elsewhere")
        os.symlink(f"{home}/elsewhere", f"{home}/hooked/_inbox")
        os.symlink(f"{home}/gone", f"{home}/up/_inbox")
        os.symlink("notes", f"{home}/refuse/_inbox")
        _writing.write(home, "tree/_inbox", "a file\n")
        # every id this minute and the next two is taken: the proposal gets the next free one
        now = time.time()
        for k in range(-5, 180):
            _writing.proposal(home, "ahead", time.strftime("%Y%m%d-%H%M%S", time.gmtime(now + k)) + "-1", "taken\n")
    else:
        _writing.write(home, "shop/_inbox/keep.txt", "the inbox is there already, with no .gitignore\n")
        os.symlink(f"{home}/gone", f"{home}/general/_inbox")


def block(note, body, fence="```", head=""):
    return f"{fence}vault\nnote: {note}\n{head}---\n{body}\n{fence}\n"


def cases(sample):
    def propose(text, source="run 1", *more):
        return ["propose", "--source", source, *more], text

    # each whole block, in its shelf, with its source
    yield propose("text\r\n```vault\r\nnote: orders_api\r\n---\r\nCutoff moved to 16:00 \x1b[2Kfaked (BUG-12).\r\n```\r\n"
                  "````vault\nnote: shop:systems/orders/flows/order\n---\nrun:\n```sh\njotjam find x\n```\nafter\n````\n"
                  "```vault\nnote: orders_api\nno separator\n```\n"
                  "```vault\nnote: index\n---\nambiguous\n```\n"
                  "```vault\nnote: shop:../escape\n---\nout\n```\n", "run 1\nnote: x")
    for note in ("orders_api", "orders api", "ORDERS API", "BUG-231", "shop:cases/stock-negative.md", "general:retry policy",
                 "shop:new/note", "shop:new/note.md", "shop:index", "shop:glossary", "shop:projects/p3/glossary", "\"orders api\"",
                 "'orders api'", "  orders   api  ", "[orders api]", "[orders, api]", "shop:บันทึก/ตัดรอบใหม่", "shop:my note"):
        yield propose(block(note, "A fact about it.\nAnd a second line."))
    for note in ("index", "nowhere", "nosuch:x", "shop:../outside", "shop:_inbox/x", "shop:.obsidian/x", "shop:README", "shop:",
                 "", "shop:x" + RLO, "shop:teams/platform\x1b[2J"):
        yield propose(block(note, "A fact."))
    # the source and the text, cleaned
    for source in ("r " + LSEP + "note: forged", "run\x1b[2K 8", "  spaced \t out  ", "รอบที่ ๗", "a: b # c", "[a, b]"):
        yield propose(block("orders_api", "A fact."), source)
    for body in ("see [" + ZWSP + "[Orders API]] " + RLO + "x", "พบว่า retry ไม่ได้ส่ง key เดิม ทำให้ตัดเงินซ้ำ", "\n\n  padded  \n\n",
                 "first\n---\nsecond part after another rule\n---\nthird", "## 2026-01-01 · from owner\nnot the owner",
                 "done [[DONE]] and [" + ZWSP + "[DONE]]", "tab\tkept and a\x0cform feed\x00", "```sh\njotjam find x\n```"):
        yield propose(block("orders_api", body))
    yield propose(BOM + block("orders_api", "After a mark."))
    yield propose("lead in\n" + block("orders_api", "one") + "between\n" + block("shop:new/two", "two") + block("general:methods/email", "three") + "after\n")
    # a block that is not whole: skipped, and said
    yield propose("```vault\nnote: orders_api\n---\n\n```\n")
    yield propose("```vault\nnote: orders_api\n---\n \t\n```\n")
    yield propose("```vault\nnote: orders_api\n```\n")
    yield propose("```vault\n---\nno note named\n```\n")
    yield propose("```vault\nsource: someone\n---\nno note named\n```\n")
    yield propose("```vault\nnote:\n---\nan empty name\n```\n")
    yield propose("```vault\nNote: orders_api\n---\na capital key\n```\n")
    yield propose("```vault\nnote: orders_api\nnote: shop:index\n---\nnamed twice: the last\n```\n")
    yield propose("```vault\nnote: orders_api\n- shop:index\n---\na list of two\n```\n")
    yield propose("```vault\ntitle: x\nnote: orders_api\nsource: in the block\n---\nother keys beside it\n```\n")
    yield propose("```vault\nnote: orders_api\n---\nfine\n```\n```vault\nnote: nowhere\n---\nskipped\n```\n```vault\nnote: shop:index\n---\nfine too\n```\n")
    # what is a vault block, and what is not
    yield propose("```vault with more words\nnote: orders_api\n---\nwords after the fence\n```\n")
    yield propose("```vaults\nnote: orders_api\n---\nletters after the word\n```\n")
    yield propose("``` vault\nnote: orders_api\n---\na space before the word\n```\n")
    yield propose(" ```vault\nnote: orders_api\n---\nan indented fence\n```\n")
    yield propose("~~~vault\nnote: orders_api\n---\ntildes\n~~~\n")
    yield propose("```Vault\nnote: orders_api\n---\na capital\n```\n")
    yield propose("```vault\nnote: orders_api\n---\nnever closed\n")
    yield propose("```vault\nnote: orders_api\n---\nclosed with spaces after\n```  \t\n")
    yield propose("```vault\nnote: orders_api\n---\nnot closed by this\n``` x\nbut by this\n```\n")
    yield propose("```vault\nnote: orders_api\n---\nfour do not close three\n````\nthree do\n```\n")
    yield propose("`````vault\nnote: orders_api\n---\nfive\n````\nfour inside\n`````\n")
    yield propose("```vault\nnote: orders_api\n---\nclosed at the end of the text\n```")
    yield propose("```vault\nnote: orders_api\n---\none\n```\n```vault\nnote: orders_api\n---\nthe same note again\n```\n")
    yield propose("text ```vault\nnote: orders_api\n---\nnot at the start of a line\n```\n")
    yield propose("```vault\n```\n")
    yield propose("```vault")
    yield propose("no blocks at all\n")
    yield propose("")
    # a secret never enters; a code with no meaning is said, and kept for the owner
    yield propose(block("shop:index", "login with password: hunter2") + block("shop:index", "fine"))
    yield propose(block("shop:teams/orders", "line one\nline two AKIAABCDEFGHIJKLMNOP"))
    yield propose("```vault\nnote: shop:teams/orders\nsource: password: hunter2hunter2\n---\nthe secret is in the head, not the text\n```\n")
    yield propose(block("shop:teams/orders", "A24 failed again, with X410R."))
    yield propose(block("shop:teams/orders", "- A24: the second ask\n\nA24 is done."))
    yield propose(block("shop:index", "ZZ99Q on a map."))
    yield propose(block("shop:cases/e9", "---\ntitle: E9999 not found\ncodes: [E9999]\n---\nE9999 again, E8888 too."))
    yield propose(block("general:methods/email", "K1234567 did it."))
    yield propose(block("shop:teams/orders", "Retries 3 times (OrderRetry.java:42), see [[glossary]]."))
    # a long block (over a megabyte) is read to its end
    yield propose(block("shop:long", "a line of plain words - with a dash\n" * 40000 + "```sh\njotjam find x\n```\nand ZZ99Q after", fence="````"))
    # no source
    yield ["propose"], block("orders_api", "x")
    yield ["propose", "--source"], block("orders_api", "x")
    yield ["propose", "--source", ""], block("orders_api", "x")
    yield ["propose", "--source", " \x1b\n"], block("orders_api", "x")
    yield ["propose", "x", "--source", "after a word", "y"], block("orders_api", "x")
    yield ["propose", "--source", "one", "--source", "two"], block("orders_api", "x")
    yield ["propose", "--", "--source", "after two dashes"], block("orders_api", "x")
    yield ["propose", "--bogus", "--source", "r"], block("orders_api", "x")
    # an inbox that is no plain folder inside its shelf; a shelf with no git; an id that is taken
    yield propose(block("hooked:index", "into a link out") + block("up:index", "into a link to nowhere") + block("refuse:index", "into a link inside")
                  + block("tree:index", "into a file") + block("plain:index", "no git here") + block("sub:new", "inside another repo")
                  + block("ahead:index", "the id is taken"), "a run with more shelves")
    yield propose(block("ahead:index", "one") + block("ahead:notes/pushed-note", "two"), "a run with more shelves")
    yield propose(block("general:index", "the inbox is a link to nowhere") + block("shop:index", "the inbox is there, not ignored yet"))
