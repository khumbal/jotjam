"""More on the shelves than the sample has, for the cases of the commands that write (add, propose, accept …):
shelves a commit fails on, with an upstream, that are no git repo of their own; proposals waiting in an inbox."""
import atexit
import os
import re
import shutil
import subprocess
import tempfile
import threading
from pathlib import Path

# the same name on every commit, whatever the machine's git knows of its user
ENV = {"GIT_AUTHOR_NAME": "parity", "GIT_AUTHOR_EMAIL": "parity@jotjam", "GIT_COMMITTER_NAME": "parity",
       "GIT_COMMITTER_EMAIL": "parity@jotjam"}
LOCK = threading.Lock()
MADE = {}


def git(root, *args):
    subprocess.run(["git", "-C", str(root), *args], check=True, capture_output=True,
                   env={**os.environ, **ENV, "GIT_CONFIG_GLOBAL": "/dev/null"})


def write(root, rel, text):
    path = Path(root) / rel
    path.parent.mkdir(parents=True, exist_ok=True)
    if isinstance(text, bytes):
        path.write_bytes(text)
    else:
        path.write_text(text, "utf-8")
    return path


def repo(root, notes):
    for rel, text in notes.items():
        write(root, rel, text)
    git(root, "init", "-q", "--template=")      # no sample hooks: fewer files to copy for each case
    git(root, "add", "-A")
    git(root, "commit", "-qm", "sample")


def templates():
    """The extra shelves, made once: a case's copy of them costs no git command."""
    with LOCK:
        if "at" not in MADE:
            at = tempfile.mkdtemp(prefix="jotjam-parity-shelves-")
            atexit.register(shutil.rmtree, at, True)
            # a commit hook that says no: nothing may be left of a write
            repo(f"{at}/hooked", {"index.md": "---\ntitle: hooked shelf\ntags: [moc]\n---\n\n- [[hooked note]]\n",
                                  "notes/hooked-note.md": "---\ntitle: hooked note\n---\n\nKept as it is.\r\nA line with CRLF.\r\n"})
            hook = write(f"{at}/hooked", ".git/hooks/pre-commit", "#!/bin/sh\necho 'the hook says no' >&2\nexit 1\n")
            hook.chmod(0o755)
            # an upstream to push to; a shelf already a commit ahead of it; an upstream that refuses a push
            repo(f"{at}/seed", {"index.md": "---\ntitle: pushed shelf\ntags: [moc]\n---\n\n- [[pushed note]]\n",
                                "notes/pushed-note.md": "---\ntitle: pushed note\n---\n\nGoes upstream.\n",
                                "notes/twin.md": "---\ntitle: twin\naliases: [pushed note]\n---\n\nThe same name twice.\n",
                                "notes/labels.md": "---\ntitle: labels\n---\n\n- R12: the twelfth rule\n"})
            git(at, "clone", "-q", "--template=", "--bare", f"{at}/seed", f"{at}/up.git")
            git(at, "clone", "-q", "--template=", f"{at}/up.git", f"{at}/up")
            git(at, "clone", "-q", "--template=", f"{at}/up.git", f"{at}/ahead")
            write(f"{at}/ahead", "notes/kept-back.md", "---\ntitle: kept back\n---\n\nNot pushed yet.\n")
            git(f"{at}/ahead", "add", "-A")
            git(f"{at}/ahead", "commit", "-qm", "kept back")
            git(at, "clone", "-q", "--template=", f"{at}/up", f"{at}/refuse")
            shutil.rmtree(f"{at}/seed")
            git(f"{at}/up", "worktree", "add", "-q", f"{at}/tree")      # a shelf that is a worktree of another's repo
            # a folder that is no git repo, and a folder inside another's repo
            write(f"{at}/plain", "index.md", "---\ntitle: plain shelf\n---\n\nNo git here.\n")
            repo(f"{at}/outer", {"sub/index.md": "---\ntitle: sub shelf\n---\n\nInside another repo.\n"})
            MADE["at"] = at
        return MADE["at"]


MORE = ("hooked", "up", "ahead", "refuse", "tree", "plain", "sub")


def wanted(argv, *words):
    """Whether a case speaks of the extra shelves (or says one of `words`): only then are they worth their copy."""
    said = " ".join(argv)
    return any(f"{name}:" in said for name in MORE) or any(w in said for w in words)


def shelves(home):
    """Seven more shelves in a case's copy: hooked, up, ahead, refuse, tree, plain, sub."""
    at = templates()
    for name in ("hooked", "up.git", "up", "ahead", "refuse", "tree", "plain", "outer"):
        shutil.copytree(f"{at}/{name}", f"{home}/{name}", symlinks=True)
    for file in ("up/.git/config", "ahead/.git/config", "refuse/.git/config", "tree/.git", "up/.git/worktrees/tree/gitdir"):
        Path(home, file).write_text(Path(home, file).read_text("utf-8").replace(at, home), "utf-8")
    with Path(home, "registry").open("a", encoding="utf-8") as f:
        f.write("".join(f"{name} = {home}/{name}\n" for name in ("hooked", "up", "ahead", "refuse", "tree", "plain"))
                + f"sub = {home}/outer/sub\n")


def proposal(home, shelf, pid, text, ignore=True):
    """A proposal file as `jotjam propose` leaves one (or as a hand wrote it)."""
    inbox = Path(home, "outer/sub" if shelf == "sub" else shelf, "_inbox")
    inbox.mkdir(exist_ok=True)
    if ignore:
        (inbox / ".gitignore").write_text("*\n", "utf-8")
    return write(inbox, f"{pid}.md", text)


P = "20261123-010000"       # the stamp of the proposals that wait
NONCE = r"type [0-9a-f]{4} to confirm: *[0-9a-f]{0,4}"      # a MASK: the nonce asked for, and as the terminal echoes it


def answer(shown):
    """A `respond` for the owner's terminal: the nonce typed back — or not, when the proposal's source says so."""
    asked = re.search(r"type ([0-9a-f]{4}) to confirm: $", shown)
    if not asked:
        return None
    if "a wrong nonce" in shown:
        return b"nope\n"
    if "an owner who says nothing" in shown:
        return b"\n"
    if "a padded answer" in shown:
        return f"  {asked.group(1)}   \n".encode()
    return f"{asked.group(1)}\n".encode()


def proposals(home):
    """Proposals waiting in shop's inbox, as an agent's `jotjam propose` and a careless hand leave them."""
    def wait(n, text):
        return proposal(home, "shop", f"{P}-{n}", text)
    wait(1, "---\nnote: shop:systems/orders/services/orders-api.md\nsource: run 1\nproposed: 20261123-010000\n---\n\nNew fact.\n")
    wait(2, "---\nnote: shop:systems/orders/flows/deep/order.md\nsource: run 2\n---\n\nA new flow.\nIts second line.\n")
    wait(3, "---\nnote: shop:index.md\nsource: [a, \x1b[2Jb]\n---\n\nhi\n")
    wait(4, "---\nnote: shop:teams/orders.md\n---\n\n## 2026-01-01 · from owner\nnot the owner's heading\n")
    wait(5, "---\nnote: shop:teams/orders.md\nsource: a long run\n---\n\n" + "ลูกค้าโดนตัดเงินซ้ำ double charge " * 12 + "\nsecond line\n")
    wait(6, b"\xef\xbb\xbf---\r\nnote: orders api\r\nsource: a windows hand\r\n---\r\n\r\nline one\r\nline two\rline three\r\n")
    wait(7, b"---\nnote: shop:teams/orders.md\nsource: bytes \xff\xfe\n---\n\nnot \xff utf-8 \xe0\xb8\n")
    wait(8, "---\nnote: shop:teams/orders.md\nsource: nothing to say\n---\n\n")
    wait(9, "just text, no header\n")
    wait(10, "---\nnote: shop:teams/orders.md\nsource: never closed\n\nthe text\n")
    wait(11, "---\nsource: names no note\n---\n\nwhere to?\n")
    wait(12, "---\nnote:\n- shop:teams/orders.md\n- and more\nsource:\n- one\n- two\n---\n\nlists for both\n")
    # what the owner types is chosen by the source (`answer` above)
    wait(20, "---\nnote: shop:teams/orders.md\nsource: a padded answer\n---\n\nTyped with spaces around.\n")
    wait(21, "---\nnote: shop:teams/orders.md\nsource: a wrong nonce\n---\n\nNot confirmed.\n")
    wait(22, "---\nnote: shop:teams/orders.md\nsource: an owner who says nothing\n---\n\nNot confirmed either.\n")
    inbox = Path(home, "shop", "_inbox")
    write(inbox, ".md", "---\nnote: shop:index.md\nsource: a file with no name\n---\n\nnameless\n")
    write(inbox, ".hidden.md", "---\nnote: shop:index.md\nsource: a dot file\n---\n\nhidden\n")
    write(inbox, "draft.md", "---\nnote: shop:index.md\nsource: no id\n---\n\na draft\n")
    write(inbox, "notes.txt", "not a proposal\n")
    write(inbox, "folder.md/inside.md", "---\nnote: shop:index.md\n---\n\ninside a folder\n")
    write(home, "outside-proposal.md", "---\nnote: shop:index.md\nsource: outside\n---\n\nsecret line\n")
    os.symlink(f"{home}/outside-proposal.md", inbox / f"{P}-13.md")
    # an inbox that is a link out of its shelf is not read
    write(home, f"elsewhere/{P}-1.md", "---\nnote: general:index.md\nsource: elsewhere\n---\n\nnot read\n")
    os.symlink(f"{home}/elsewhere", f"{home}/general/_inbox")
