"""kb init: a new empty shelf, a git repo, registered — by the owner in a terminal (no terminal: inbox.py)."""
import os
from pathlib import Path

from parity_cases import _writing

ISOLATED = True
TTY = True
ENV = _writing.ENV


def setup(home, argv):
    os.mkdir(f"{home}/empty-dir")
    os.mkdir(f"{home}/real-dir")
    os.symlink(f"{home}/real-dir", f"{home}/link-dir")
    os.symlink(f"{home}/not-there-yet", f"{home}/link-on")
    _writing.write(home, "full-dir/.hidden", "a dot file is a file\n")
    if "bare-team" in argv:     # a registry whose last line has no line end
        registry = Path(home, "registry")
        registry.write_text(registry.read_text("utf-8").rstrip("\n"), "utf-8")


def cases(sample):
    for path in ("<home>/team-x", "~/team-x", "<home>/a/../team-y/", "<home>/x/y/z", "<home>//team//x/.", "<home>/empty-dir", "<home>/link-dir",
                 "<home>/link-dir/inside", "<home>/link-on", "<home>/shop", "<home>/full-dir", "~", "<home>/shop/projects/p9", "<home>/ชั้นใหม่"):
        yield ["init", "team-x", path]
    yield ["init", "bare-team", "<home>/bare-team"]
    yield ["init", "1-2-3", "<home>/n"]
    yield ["init", "x", "<home>/x"]
    # a name that is taken, or no name
    for name in ("shop", "general", "Bad Name", "UPPER", "-x", "", "team_x", "team.x", "ทีม", "team-x\n", " team-x", "shop:x"):
        yield ["init", name, "<home>/other"]
    yield ["init", "team-x"]
    yield ["init"]
    yield ["init", "team-x", "<home>/team-x", "extra"]
    yield ["init", "--help"]
    # an agent's run does not make one, even in a terminal
    for env in ({"CLAUDECODE": "1"}, {"BRIDGE_HOP": "1"}, {"CLAUDECODE": "", "BRIDGE_HOP": ""}):
        yield ["init", "team-x", "<home>/team-x"], "", env
        yield ["init", "shop", "<home>/other"], "", env
        yield ["init", "Bad Name", "<home>/other"], "", env
