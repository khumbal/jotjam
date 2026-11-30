"""kb inbox: the proposals that wait. And the owner's commands (accept, reject, new, init) with no terminal: none
of them writes (their cases in a terminal are in their own files)."""
from parity_cases import _writing

ISOLATED = True
ENV = _writing.ENV
P = _writing.P


def setup(home, argv):
    if "empty" in argv:
        return
    _writing.proposals(home)
    if _writing.wanted(argv, "more shelves"):
        _writing.shelves(home)
        _writing.proposal(home, "plain", f"{P}-1", "---\nnote: plain:index.md\nsource: no git here\n---\n\nplain\n")
        _writing.proposal(home, "up", f"{P}-2", "---\nnote: up:index.md\nsource: run 2\n---\n\nup\n", ignore=False)
        _writing.write(home, "tree/_inbox", "a file\n")


def cases(sample):
    yield ["inbox"]
    yield ["inbox", "empty"]
    yield ["inbox", "more shelves"]
    yield ["inbox", "--json", "--in", "shop"]
    # the owner's commands, with no terminal
    for words in (["accept", f"shop:{P}-1"], ["accept", f"shop:{P}-2"], ["accept", f"shop:{P}-4"], ["reject", f"shop:{P}-1"],
                  ["reject", f"shop:{P}-5"], ["accept", f"shop:{P}-11"], ["accept", f"shop:{P}-99"], ["accept"], ["reject"],
                  ["reject", "shop:draft"], ["accept", f"general:{P}-1"], ["new", "shop:concepts", "a new idea"],
                  ["new", "shop:../x", "t"], ["new", "shop:teams", "platform"], ["new", "nowhere/x", "t"], ["new", "shop:concepts"],
                  ["new", "shop:concepts", "--bogus"], ["init", "team-x", "<home>/team-x"], ["init", "Bad Name", "<home>/bad"],
                  ["init", "shop", "<home>/other"], ["init", "team-x"]):
        yield words
        yield words, "ab12\n", {"CLAUDECODE": "1"}
