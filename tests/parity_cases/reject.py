"""kb reject: the owner's no to one proposal, in a terminal, with the nonce typed back (no terminal: inbox.py)."""
from parity_cases import _writing

ISOLATED = True
TTY = True
ENV = _writing.ENV
MASK = _writing.NONCE
P = _writing.P
respond = _writing.answer


def setup(home, argv):
    _writing.proposals(home)
    if _writing.wanted(argv):
        _writing.shelves(home)
        _writing.proposal(home, "plain", f"{P}-1", "---\nnote: plain:index.md\nsource: no git here\n---\n\nplain\n")
        _writing.write(home, "tree/_inbox", "a file\n")


def cases(sample):
    for n in (1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 20, 21, 22):
        yield ["reject", f"shop:{P}-{n}"]
    for env in ({"CLAUDECODE": "1"}, {"BRIDGE_HOP": "1"}, {"CLAUDECODE": "", "BRIDGE_HOP": ""}):
        yield ["reject", f"shop:{P}-1"], "", env
    for words in ([f"shop:{P}-99"], ["shop:../index"], ["shop:../../outside"], ["x"], [f"nosuch:{P}-1"], [f"general:{P}-1"], [f"{P}-1"],
                  [], [f"shop:{P}-1", "extra"], ["shop:draft"], ["shop:"], ["shop:.hidden"], [f"shop:{P}-1.md"], ["--help"],
                  [f"plain:{P}-1"], [f"tree:{P}-1"], [f"up:{P}-1"]):
        yield ["reject", *words]
