"""kb new: a note with the frontmatter skeleton, made by the owner in a terminal (no terminal: inbox.py)."""
import os

from parity_cases import _writing

ISOLATED = True
TTY = True
ENV = _writing.ENV

RLO = "\u202e"


def setup(home, argv):
    os.mkdir(f"{home}/elsewhere")
    os.symlink(f"{home}/elsewhere", f"{home}/shop/out")
    os.symlink("teams", f"{home}/shop/crew")
    if _writing.wanted(argv):
        _writing.shelves(home)


def cases(sample):
    # the title as a file name
    for title in (["monthly report"], ["monthly", "report"], ["  Monthly   Report  "], ["ประเภทข้อความ Teams ที่ถึงฉัน"], ["ตัดรอบ (cutoff) ใหม่!"],
                  ["v1.2 notes."], ["--- dashes ---"], ["...dots..."], ["!!!"], ["a/b\\c:d"], ["under_score and-dash"], ["UPPER lower"],
                  ["é ü ñ 日本語 ①"], ["a: b #c"], ["[[linked]]"], ["tab\there"], ["x" * 200], ["README"], ["index"], ["glossary"]):
        yield ["new", "shop:projects/p1", *title]
    # the folder
    for folder in ("shop:", "shop:/", "shop:concepts", "shop:concepts/", "shop:/concepts//deep/./er/", "shop:new/folder", "shop:concepts/../teams",
                   "shop:crew", "general:concepts", "general:", "shop:x.md", "shop:deep/_under", "shop:deep/.dot", "shop:_inbox", "shop:.obsidian",
                   "shop:../x", "shop:..", "shop:out", "shop:../general", "shop:บันทึก/ไทย", "shop:a b/c d",
                   "plain:notes", "sub:", "tree:notes"):
        yield ["new", folder, "a new idea"]
    yield ["new", "shop:", "README"]
    yield ["new", "shop:sub", "README"]
    yield ["new", "shop:", "index"]
    yield ["new", "shop:teams", "platform"]
    yield ["new", "shop:teams", "Platform"]
    yield ["new", "shop:teams/", "  platform  "]
    yield ["new", "shop:concepts", "order cutoff"]
    # no shelf, no title; what is no folder or title
    for words in (["nowhere/x", "t"], ["x", "t"], ["nosuch:x", "t"], [":x", "t"], ["shop", "t"], ["shop:concepts"], [], ["shop:concepts", ""],
                  ["shop:concepts", "  "], ["general:concepts", "t\n---\nforged"], ["shop:con\x1b[2Jcepts", "t"], ["shop:concepts", "t" + RLO + "x"],
                  ["shop:concepts\n", "t"], ["shop:concepts", "t\x7fx"], ["shop:concepts", "\ufefft"]):
        yield ["new", *words]
    # words that are no option of new
    yield ["new", "shop:concepts", "--bogus"]
    yield ["new", "shop:concepts", "a", "--force", "b"]
    yield ["new", "shop:concepts", "--help"]
    yield ["new", "shop:concepts", "--", "--title"]
    yield ["new", "shop:concepts", "a", "--", "b", "--c"]
    yield ["new", "--help"]
    yield ["new", "nowhere", "--bogus"]
    # an agent's run does not make one, even in a terminal
    for env in ({"CLAUDECODE": "1"}, {"BRIDGE_HOP": "1"}, {"CLAUDECODE": "", "BRIDGE_HOP": ""}):
        yield ["new", "shop:concepts", "a new idea"], "", env
        yield ["new", "shop:teams", "platform"], "", env
        yield ["new", "shop:../x", "t"], "", env
