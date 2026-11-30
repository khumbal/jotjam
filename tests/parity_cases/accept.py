"""kb accept: the owner's yes to one proposal, in a terminal, with the nonce typed back (no terminal: inbox.py)."""
import os
from pathlib import Path

from parity_cases import _writing

ISOLATED = True
TTY = True
ENV = _writing.ENV
MASK = _writing.NONCE
P = _writing.P
respond = _writing.answer

ZWSP, RLO = "\u200b", "\u202e"
# more proposals in shop's inbox: n → (the note it names, its source, its text)
MORE = {
    30: ("shop:teams/orders.md", "hand", "line one\nAKIAABCDEFGHIJKLMNOP\n"),
    31: ("shop:teams/orders.md", "run 31", "Retries 3 times (OrderRetry.java:42), and `x()` Pay.kt:7.\n"),
    32: ("shop:teams/orders.md", "run 32", "A24 failed again, ZZ99Q too; X410R ran.\n"),
    33: ("shop:cases/e9.md", "run 33", "---\ntitle: E9999 not found\ncodes: [E9999]\n---\nE9999 again, E8888 too.\n"),
    34: ("shop:../outside", "run 34", "out\n"),
    35: ("shop:_inbox/x", "run 35", "in the inbox\n"),
    36: ("shop:.obsidian/x", "run 36", "in a dot folder\n"),
    37: ("shop:README", "run 37", "the shelf's readme\n"),
    38: ("index", "run 38", "two notes by that name\n"),
    39: ("nowhere", "run 39", "no note by that name\n"),
    40: ("general:methods/email.md", "run 40", "another shelf's note\n"),
    41: ("shop:evil", "run 41", "through a link out\n"),
    42: ("shop:teams/platform.md", "run 42", "onto the owner's draft\n"),
    43: ("shop:concepts/dangling", "run 43", "onto a link to nowhere\n"),
    44: ("shop:บันทึก/ตัดรอบใหม่", "รอบที่ ๗", "ตัดรอบ (cutoff) เลื่อนเป็น 15:00 ตามที่คลังสินค้าแจ้ง\n"),
    45: ("shop:glossary.md", "run 45", "- A24 : the second ask\n"),
    46: ("orders api", "run 46", "see [" + ZWSP + "[Orders API]] " + RLO + "x and [[DONE]]\n\x1b[2Jcleared?\n"),
    47: ("BUG-231", "run 47", "By its alias.\n\n\nWith blank lines.\n\n"),
    48: ("shop:newtop", "run 48", "A new note at the top of the shelf.\n"),
    49: ("shop:teams/orders.md", "run 49", "- A24: the second ask\n\nA24 is done, see [[orders api]] and [[nowhere]].\n"),
    50: ("shop:index.md", "run 50", "ZZ99Q on a map.\n"),
    51: ("shop:teams/orders.md", "run\x1b[2K 51\nforged: yes", "The source is cleaned.\n"),
    52: ("shop:teams/orders.md", "run 52", "password: hunter2hunter2\n"),
}


def setup(home, argv):
    _writing.proposals(home)
    for n, (note, source, text) in MORE.items():
        _writing.proposal(home, "shop", f"{P}-{n}", f"---\nnote: {note}\nsource: {source}\n---\n\n{text}")
    shop = f"{home}/shop"
    platform = Path(shop, "teams/platform.md")
    platform.write_text(platform.read_text("utf-8") + "\nThe owner's draft line.\n", "utf-8")
    _writing.write(shop, "staged.md", "---\ntitle: staged by the owner\n---\n\nStaged, not mine.\n")
    _writing.git(shop, "add", "staged.md")
    _writing.write(home, "outside.md", "---\ntitle: outside\n---\n\nkeep\n")
    os.symlink(f"{home}/outside.md", f"{shop}/evil.md")
    os.symlink(f"{shop}/nowhere.md", f"{shop}/concepts/dangling.md")
    _writing.write(shop, ".git/info/exclude", "evil.md\nconcepts/dangling.md\n")
    if _writing.wanted(argv):
        _writing.shelves(home)
        for shelf, note in (("hooked", "hooked:notes/hooked-note.md"), ("up", "up:notes/pushed-note.md"), ("ahead", "ahead:index.md"),
                            ("refuse", "refuse:notes/labels.md"), ("plain", "plain:index.md"), ("sub", "sub:index.md"), ("tree", "tree:index.md")):
            _writing.proposal(home, shelf, f"{P}-1", f"---\nnote: {note}\nsource: run 1\n---\n\nR12 holds.\n")
        _writing.proposal(home, "hooked", f"{P}-2", "---\nnote: hooked:new/deep/folder/note\nsource: run 2\n---\n\nA new note the hook refuses.\n")
        _writing.proposal(home, "up", f"{P}-2", "---\nnote: up:new/note\nsource: run 2\n---\n\nsee [[glossary]] and [[pushed note]] and [[index]]\n")
        _writing.proposal(home, "up", f"{P}-3", "---\nnote: shop:teams/orders.md\nsource: run 3\n---\n\nfor another shelf\n")


def cases(sample):
    for n in (1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 20, 21, 22, *MORE):
        yield ["accept", f"shop:{P}-{n}"]
    for env in ({"CLAUDECODE": "1"}, {"BRIDGE_HOP": "1"}, {"CLAUDECODE": "", "BRIDGE_HOP": ""}):
        yield ["accept", f"shop:{P}-1"], "", env
        yield ["accept", f"shop:{P}-32"], "", env
    # an id that is no proposal's
    for words in ([f"shop:{P}-99"], ["shop:../index"], ["shop:../../outside"], ["x"], [f"nosuch:{P}-1"], [f"general:{P}-1"], [f"{P}-1"],
                  [], [f"shop:{P}-1", "extra"], ["shop:draft"], ["shop:"], ["shop:.hidden"], [f"shop:{P}-1.md"], [f"shop:{P}-1\n"],
                  ["shop:๒๐๒๖๑๑๒๓-๐๑๐๐๐๐-๑"], [f"shop:_inbox/{P}-1"], [f" shop:{P}-1"], ["--help"]):
        yield ["accept", *words]
    # a commit that fails keeps the proposal; a shelf with no repo of its own; an upstream
    for shelf in ("hooked", "up", "ahead", "refuse", "plain", "sub", "tree"):
        yield ["accept", f"{shelf}:{P}-1"]
    yield ["accept", f"hooked:{P}-2"]
    yield ["accept", f"up:{P}-2"]
    yield ["accept", f"up:{P}-3"]
