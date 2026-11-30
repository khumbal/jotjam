"""Writing: add, new, init, propose, accept, reject — append only, screened, committed in the shelf."""

import datetime
import fcntl
import json
import os
import re
import secrets
import subprocess
import sys
from pathlib import Path

from .base import (
    BARE_LINK,
    CONTROL,
    DEFUSED,
    FENCE_END,
    LINK,
    SECTION,
    SHELF_NAME,
    as_list,
    clean,
    fail,
    note_path,
    parse,
    registry,
    shelves,
    slug,
    split_ref,
)
from .text import phrase
from .index import git, library
from .common import free_text, is_reference, option
from .codes import codes_in, undefined_codes, undefined_line
from .context import ROUTE
from .lint import secrets_in


INBOX = "_inbox"
GLOSSARY = """---
title: {name} glossary
tags: [glossary]
as_of: {today}
---

The organisation's vocabulary: words that mean the same, one meaning a line, joined by an equals sign, and after
` : ` what they mean; `!=` keeps two words apart. It holds on the whole shelf; a project's or a team's own words go
in a `glossary.md` in its folder. `kb terms --in {name}` lists them, `kb dict --gaps` what searches lacked. Grow
it with `kb add {name}:glossary --source …`, one line a meaning:

```
- ราคา = price = pricing
- BOM = bill of materials : รายการวัตถุดิบที่ใช้ผลิตสินค้าหนึ่งชิ้น
- ราคา != rate
```
"""
BLOCK = re.compile(r"^(`{3,})vault[^\n]*\n(.*?)^\1[ \t]*$", re.S | re.M)
PROPOSAL_ID = re.compile(r"\d{8}-\d{6}-\d+(?:-\d+)?")
# a code line cite; a BRD or spec (.md) is cited by heading, which no pattern can tell from a bare line number
CODE_CITE = re.compile(r"[\w-]+\.(?:java|kt|tsx?|jsx?|py|sql|xml|jrxml|json|ya?ml|properties):\d+(?:-\d+)?")
# a symbol beside it: #method, method(…), Class.method / Class::method, a camelCase method, `a.dotted.key`;
# never a constant, an error code or an issue number (#45)
SYMBOL = re.compile(r"#[a-z]\w*|\w\(|\b[A-Z]\w*(?:#|::|\.(?!(?:java|kt|tsx?|jsx?|py|sql|xml|jrxml|json|ya?ml|"
                    r"properties|md)\b))[a-z]\w*|\b[a-z]+[A-Z]\w*|`[a-z]\w*(?:\.\w+)*`")
# a commit: a short or full git id with a letter in it (4001733 is an error code), never part of a UUID or trace id
COMMIT = re.compile(r"(?<![\w-])(?=[0-9a-f]*[a-f])(?:[0-9a-f]{7,12}|[0-9a-f]{40})(?![\w-])")


# writing

def agent_run():
    """An agent's run (Claude Code's env, a bridged hop, or no terminal): it writes with `kb add` only."""
    return bool(os.environ.get("CLAUDECODE") or os.environ.get("BRIDGE_HOP")
                or not (sys.stdin.isatty() and sys.stdout.isatty()))


def by_user():
    """The owner in their own terminal, typing a nonce. It stops an agent's run by accident; an agent that can
    write files can still edit a shelf directly — the trust boundary the README states."""
    if agent_run():
        print("kb: writing to the library is the owner's, in their own terminal", file=sys.stderr)
        return False
    nonce = secrets.token_hex(2)
    return input(f"type {nonce} to confirm: ").strip() == nonce


def cmd_init(args):
    if len(args) != 2 or not SHELF_NAME.fullmatch(args[0]):
        return fail("usage: kb init <name: a-z 0-9 -> <path>")
    if agent_run():
        return fail("writing to the library is the owner's, in their own terminal", 1)
    name, root = args[0], Path(os.path.expanduser(args[1])).resolve()
    if name in shelves():
        return fail(f"a shelf named {name} is registered", 1)
    if root.exists() and any(root.iterdir()):
        return fail(f"{root} is not empty", 1)
    root.mkdir(parents=True, exist_ok=True)
    (root / ".gitignore").write_text(f"{INBOX}/\n.DS_Store\n.obsidian/workspace*.json\n", "utf-8")
    (root / ".gitattributes").write_text("* text=auto eol=lf\n", "utf-8")
    (root / "index.md").write_text(f"---\ntitle: {name}\naliases: [{name} index]\ntags: [moc]\n"
                                   f"as_of: {datetime.date.today().isoformat()}\n---\n\nแผนที่ของ shelf `{name}`\n",
                                   "utf-8")
    (root / "glossary.md").write_text(GLOSSARY.format(name=name, today=datetime.date.today().isoformat()), "utf-8")
    (root / "README.md").write_text(f"# {name}\n\nA shelf of the knowledge library: notes only. Read and grow it "
                                    f"with `kb` (the knowledge repo); its categories and rules are the library's "
                                    f"`library/catalog.md` and `library/librarian.md`.\n", "utf-8")
    subprocess.run(["git", "init", "-q", "-b", "main", str(root)], check=True)
    git(root, "config", "core.untrackedCache", "true")   # a quicker `git status` on a big shelf
    REGISTRY = registry()
    REGISTRY.parent.mkdir(parents=True, exist_ok=True)
    known = REGISTRY.read_text("utf-8") if REGISTRY.is_file() else ""
    with REGISTRY.open("a", encoding="utf-8") as f:
        f.write(("\n" if known and not known.endswith("\n") else "") + f"{name} = {root}\n")
    shelves.cache_clear()
    print(f"{name}\t{root}")
    return 0


def cmd_new(args):
    if len(args) < 2:
        return fail("usage: kb new <shelf:folder> <title>")
    shelf, folder = split_ref(args[0])
    title = free_text(args[1:]).strip()
    if shelf is None:
        return fail(f"name the shelf: {', '.join(n + ':' for n in shelves())}")
    if CONTROL.search(folder + title) or "\n" in folder + title:
        return fail("a folder or title has no control characters")
    root = shelves()[shelf]
    path = root / folder.strip("/") / f"{slug(title)}.md"
    if not note_path(root, path):
        return fail("a note lives inside its shelf, outside dot and underscore folders")
    if path.exists():
        return fail(f"{shelf}:{path.relative_to(root)} exists", 1)
    if agent_run():
        return fail("writing to the library is the owner's, in their own terminal", 1)
    path.parent.mkdir(parents=True, exist_ok=True)
    today = datetime.date.today().isoformat()
    path.write_text(f"---\ntitle: {title}\naliases: []\ntags: []\nas_of: {today}\nsources: []\n---\n\n", "utf-8")
    print(f"{shelf}:{path.relative_to(root)}")
    return 0


def target_of(note):
    """(shelf, existing note or None, path) for a proposal's `note:`; None when it names nothing writable."""
    if CONTROL.search(note) or "\n" in note:
        return None
    found = library().matches(note)
    if len(found) == 1:
        n = found[0]
        return (n.shelf, n, n.path) if note_path(n.root, n.path) and not n.path.is_symlink() else None
    if found:
        return None
    shelf, rest = split_ref(note)
    if shelf is None:
        return None
    root = shelves()[shelf]
    path = root / (rest if rest.endswith(".md") else rest + ".md")
    return (shelf, None, path) if note_path(root, path) and not path.exists() else None


def inbox_of(shelf, make=False):
    """The shelf's `_inbox/`, a real folder inside it that git ignores; None when it is anything else."""
    root = shelves()[shelf]
    inbox = root / INBOX
    if make and not inbox.exists() and not inbox.is_symlink():
        inbox.mkdir()
    if inbox.is_symlink() or not inbox.is_dir() or inbox.resolve().parent != root.resolve():
        return None
    if make and not (inbox / ".gitignore").exists():
        (inbox / ".gitignore").write_text("*\n", "utf-8")
    return inbox


def cmd_propose(args):
    """Each ```vault block: a `note:` header (shelf:path, file name, title or alias), a `---` line, the text."""
    i = args.index("--source") if "--source" in args else -1
    source = " ".join(clean(args[i + 1]).split()) if 0 <= i < len(args) - 1 else ""
    if not source:
        return fail("usage: kb propose --source <run / peer / date>")
    stamp = datetime.datetime.now().strftime("%Y%m%d-%H%M%S")
    stored = 0
    for n, (_, block) in enumerate(BLOCK.findall(clean(sys.stdin.read())), 1):
        head, sep, body = block.partition("\n---\n")
        meta, _ = parse("---\n" + head + "\n---\n")
        note = " ".join(str(meta.get("note") or "").split())
        target = target_of(note) if note else None
        if not sep or not body.strip() or not target:
            print(f"kb: block {n} needs `note:` naming one note (or shelf:path for a new one), a `---` line and "
                  f"the text — skipped", file=sys.stderr)
            continue
        found = secrets_in(body)
        if found:
            print(f"kb: block {n} line {found[0][0]} looks like {found[0][1]} — skipped: a secret never enters the "
                  f"library", file=sys.stderr)
            continue
        shelf, existing, path = target
        unclear = unexplained(shelf, path, existing, body, None, f"block {n}")
        if unclear:     # kept for the owner, who sees it again at accept: an agent's block is not lost for it
            print(f"kb: {unclear}", file=sys.stderr)
        inbox = inbox_of(shelf, make=True)
        if inbox is None:
            print(f"kb: {shelf}'s {INBOX} is not a plain folder inside it — block {n} skipped", file=sys.stderr)
            continue
        rel = path.relative_to(shelves()[shelf]).as_posix()
        clash = 0
        while True:
            pid = f"{stamp}-{n}" + (f"-{clash}" if clash else "")
            try:
                with (inbox / f"{pid}.md").open("x", encoding="utf-8") as f:
                    f.write(f"---\nnote: {shelf}:{rel}\nsource: {source}\nproposed: {stamp}\n---\n\n"
                            f"{body.replace(DEFUSED, '[[').strip()}\n")
                break
            except FileExistsError:
                clash += 1
        print(f"{shelf}:{pid}")
        stored += 1
    return 0 if stored else 2


def proposal(args):
    """(shelf, file) of an id from `kb inbox`; nothing else under any spelling."""
    if len(args) != 1:
        return None
    shelf, pid = split_ref(args[0])
    if shelf is None or not PROPOSAL_ID.fullmatch(pid):
        return None
    inbox = inbox_of(shelf)
    p = inbox / f"{pid}.md" if inbox else None
    return (shelf, p) if p and p.is_file() and not p.is_symlink() else None


def unforged(body):
    """A line of the text that looks like a section heading kb writes is kept as text, never read as one."""
    return SECTION.sub(lambda m: "\\" + m.group(0), body)


def read_proposal(p):
    """note, source and text of a proposal file, cleaned for the owner's terminal."""
    meta, body = parse(p.read_text("utf-8", errors="replace"))

    def one(key):
        return clean(" ".join(str(v) for v in as_list(meta.get(key)))).strip()
    return one("note"), one("source"), unforged(clean(body).strip())


def cmd_inbox(_args):
    for name, root in shelves().items():
        folder = inbox_of(name)
        for p in sorted(p for p in folder.glob("*.md") if p.is_file() and not p.is_symlink()) if folder else []:
            note, source, body = read_proposal(p)
            print(f"{name}:{p.stem}\t{note}\tfrom {source}\t{(body.splitlines() or [''])[0][:80]}")
    return 0


def own_repo(shelf):
    """None when the shelf is a git repo of its own, else why not (a commit must never land in a parent repo)."""
    root = shelves()[shelf]
    top = git(root, "rev-parse", "--show-toplevel")
    if top.returncode == 0 and Path(top.stdout.strip()).resolve() == root.resolve():
        return None
    return f"{shelf} ({root}) is not a git repo of its own: run `git init` there first"


HEADER_KEYS = ("title", "aliases", "codes", "tags", "sources", *ROUTE)


def split_header(body):
    """(the keys of a frontmatter block that opens the text, or None; the text after it)."""
    end = FENCE_END.search(body, 4) if body.startswith("---\n") else None
    if not end or any(line.strip() and not re.match(r"^(?:[A-Za-z_][\w-]*:|\s*-\s)", line)
                      for line in body[4:end.start()].splitlines()):
        return None, body
    def quoted_link(m):
        return m.group(1).rstrip() + " " + json.dumps(m.group(2), ensure_ascii=False)
    meta, rest = parse(body[:4] + BARE_LINK.sub(quoted_link, body[4:end.start()]) + body[end.start():])
    return meta, rest.strip()


def header_of(meta, path):
    """A new note's frontmatter from the keys an agent gave (title, aliases, tags, sources, and codes, owner, fix_in,
    ask when given), one line a value."""
    def one(v):
        v = " ".join(clean(str(v)).split())
        if v and (v[0] in "[]{}&*!|>'\"%@`#,?:-" or ": " in v or " #" in v or v.endswith(":")):
            return '"' + v.replace("\\", "\\\\").replace('"', '\\"') + '"'
        return v
    today = datetime.date.today().isoformat()
    lines = [f"title: {one((meta or {}).get('title') or '') or path.stem}"]
    for key in ("aliases", "codes", "tags", "as_of", "sources", *ROUTE):
        if key == "as_of":
            lines.append(f"as_of: {today}")
            continue
        items = [one(v) for v in as_list((meta or {}).get(key)) if one(v)]
        if key in ("codes", *ROUTE) and not items:
            continue
        lines.append(f"{key}: []" if not items else f"{key}:\n" + "\n".join(f"- {i}" for i in items))
    return "---\n" + "\n".join(lines) + "\n---\n"


def record(shelf, items, source, subject):
    """Append one dated section to each (note, path, text, header) — or start the note with its header and the
    section — and commit those files, and only them, in one commit of their shelf. On any failure every byte goes
    back and only what this call created is removed; returns the error, else None."""
    root = shelves()[shelf]
    rels = [path.relative_to(root).as_posix() for _, path, _, _ in items]
    where = git(root, "rev-parse", "--path-format=absolute", "--git-path", "kb.lock")
    if where.returncode != 0:
        return (where.stderr or where.stdout).strip()
    try:
        with open(where.stdout.strip(), "a") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX)
            pending = git(root, "status", "--porcelain", "-z", "--no-renames", "--", *rels)
            if pending.returncode != 0 or pending.stdout.strip("\0"):
                first = pending.stdout.split("\0")[0][3:] if pending.stdout.strip("\0") else rels[0]
                return f"{first} has changes not committed yet: commit or drop them first, so this commit is only its own"
            return write_sections(root, shelf, rels, items, source, subject)
    except OSError as e:
        return str(e)


def write_sections(root, shelf, rels, items, source, subject):
    section = f"\n## {datetime.date.today().isoformat()} · from {source}\n\n"
    before = {path: path.read_bytes() for note, path, _, _ in items if note}
    made = sorted({d for _, path, _, _ in items for d in [path.parent, *path.parent.parents]
                   if d.is_relative_to(root) and not d.exists()}, key=lambda d: -len(d.parts))
    created = []
    try:
        for note, path, body, header in items:
            path.parent.mkdir(parents=True, exist_ok=True)
            with path.open("a" if note else "x", encoding="utf-8", newline="") as f:
                if not note:
                    created.append(path)
                    f.write(header)
                f.write(f"{section}{body}\n")
        done = git(root, "add", "--", *rels)
        if done.returncode == 0:
            tops = {r.split("/")[0] if "/" in r else shelf for r in rels}
            scope = tops.pop() if len(tops) == 1 else shelf
            done = git(root, "commit", "-m", f"docs({scope}): {subject} from {source}", "--", *rels)
        error = None if done.returncode == 0 else (done.stderr or done.stdout).strip()
    except OSError as e:
        error = str(e)
    if error is not None:
        for path, data in before.items():
            path.write_bytes(data)
        for path in created:
            path.unlink(missing_ok=True)
        for d in made:
            if d.exists() and not any(d.iterdir()):
                d.rmdir()
        git(root, "reset", "-q", "--", *rels)
    return error


def push_if_alone(shelf):
    """Push only when the commit just made is the one commit ahead of the upstream."""
    root = shelves()[shelf]
    ahead = git(root, "rev-list", "--count", "@{u}..HEAD")
    if ahead.returncode != 0:
        print("kb: no upstream — not pushed")
    elif ahead.stdout.strip() != "1":
        print(f"kb: {ahead.stdout.strip()} commits are ahead of the upstream — push them yourself after a look")
    else:
        pushed = git(root, "push")
        print("pushed" if pushed.returncode == 0 else "kb: push failed — " + pushed.stderr.strip())


def screened(body, shelf, what):
    """Why the text must not be written (it looks like it holds a secret), else None; warns of an ambiguous link."""
    found = secrets_in(body)
    if found:
        return f"{what} line {found[0][0]} looks like {found[0][1]}: a secret never enters the library"
    lib = library()
    for link in dict.fromkeys(m.strip() for m in LINK.findall(body)):
        means = lib.matches(link, home=shelf)
        if len(means) > 1:
            print(f"kb: [[{link}]] means {len(means)} notes ({', '.join(m.ref for m in means[:4])}) — link by "
                  f"shelf:path; `kb lint` will flag it", file=sys.stderr)
    loose = unpinned(body)
    if loose:
        print(f"kb: {what}: {loose} — a line number moves with the code: point by Class#method at origin/<branch> "
              f"and the commit read, a config file by its key (library/librarian.md § Writing)", file=sys.stderr)
    return None


def unpinned(text):
    """What makes the code line cites (Foo.java:42) of a text a pointer that will move, else None: a cite with no
    symbol on its line, or cites in a text that names no commit."""
    cites = [(line, CODE_CITE.findall(line)) for line in text.splitlines() if CODE_CITE.search(line)]
    if not cites:
        return None
    bare = [c for line, found in cites if not SYMBOL.search(CODE_CITE.sub("", line)) for c in found]
    commit = COMMIT.search(text)
    if not bare and commit:
        return None
    example = (bare or cites[0][1])[0]
    return (f"{len(bare)} code line cite{'' if len(bare) == 1 else 's'} ({example}) with no symbol beside it"
            if bare else f"code line cites ({example})") + \
        ("" if commit else f"{',' if bare else ''} in a text that names no commit")


def add_item(name, text, what):
    """(shelf, (note, path, text, header), 0) for one `kb add`, or (None, why it cannot be written, exit code)."""
    meta, text = split_header(clean(text).replace(DEFUSED, "[["))
    body = unforged(text.strip())
    if not body:
        return None, f"kb add: no text {'on stdin' if what == 'the text' else 'in ' + what}", 64
    target = target_of(name)
    if not target:
        return None, f"{name} names no single note, nor a free shelf:path: name one by shelf:path", 64
    shelf, note, path = target
    if meta is not None and note:
        return None, f"{what}: a frontmatter block starts a new note only; {note.ref}'s header is the owner's", 64
    if meta and set(meta) - set(HEADER_KEYS):
        return None, f"{what}: a new note's header takes {', '.join(HEADER_KEYS)} only, not " \
                     f"{', '.join(sorted(set(meta) - set(HEADER_KEYS)))}", 64
    why = own_repo(shelf) or screened(body + "\n" + "\n".join(str(v) for v in (meta or {}).values()), shelf, what)
    if not why:
        why = unexplained(shelf, path, note, body, meta, what)
    return (None, why, 1) if why else (shelf, (note, path, body, None if note else header_of(meta, path)), 0)


def unexplained(shelf, path, note, body, meta, what):
    """Why new text may not be written because a reader could not tell what its codes are, else None. A glossary
    is where codes are defined; a new note is about the codes its own header names (in its title, aliases, codes).
    A frontmatter block opening the text is read as that header, never scanned as text."""
    rel = path.relative_to(shelves()[shelf]).as_posix()
    if path.stem == "glossary" or (note and is_reference(note)):
        return None
    header, body = split_header(body)
    meta = meta or header or {}
    named = [str(v) for key in ("title", "aliases", "codes") for v in as_list(meta.get(key))]
    own = {phrase(v) for v in named} | {phrase(c) for v in named for c in codes_in(v)}
    codes = [c for c in undefined_codes(library(), body, shelf, rel, ((note.raw if note else "") + "\n" + body))
             if phrase(c) not in own]
    return f"{what}: {undefined_line(codes)}" if codes else None


def cmd_add(args):
    """An agent's (or the owner's) knowledge, straight onto its shelf: stdin becomes one dated section of the note,
    or a new note at a free shelf:path, which may open with its own frontmatter (title, aliases, codes, tags,
    sources, owner, fix_in, ask).
    `--from DIR` does the same for every .md under DIR, at the same path under shelf[:folder], in one commit.
    Append only: nothing already written is changed."""
    source, args = option(args, "--source")
    folder, args = option(args, "--from")
    source = " ".join(clean(source or "").split())
    name = free_text(args).strip()
    if not source or not name or folder == "":
        return fail("usage: kb add <note | shelf:path> --source <run / peer / date>   (the text on stdin)\n"
                    "       kb add <shelf[:folder]> --from <dir> --source <run>   (every .md under dir, one commit)")
    if not folder:
        shelf, item, code = add_item(name, sys.stdin.read(), "the text")
        if shelf is None:
            return fail(item, code)
        items = [item]
    else:
        base, files = Path(folder), sorted(Path(folder).rglob("*.md"))
        files = [f for f in files if not any(p[:1] in "._" for p in f.relative_to(base).parts)
                 and not f.is_symlink() and f.is_file()]
        if not files:
            return fail(f"no .md files under {folder}")
        prefix = name if name.endswith(":") else name.rstrip("/") + ("/" if ":" in name else ":")
        items, shelf = [], None
        for f in files:
            rel = f.relative_to(base).with_suffix("").as_posix()
            try:
                text = f.read_text("utf-8")
            except (OSError, UnicodeDecodeError) as e:
                return fail(f"nothing written — {f}: {e.__class__.__name__}")
            got, item, code = add_item(prefix + rel, text, f.as_posix())
            if got is None:
                return fail(f"nothing written — {item}", code)
            shelf = got
            items.append(item)
        if len({path for _, path, _, _ in items}) != len(items):
            return fail("nothing written — two files name the same note", 1)
    subject = items[0][1].stem if len(items) == 1 else f"{len(items)} notes"
    error = record(shelf, items, source, subject)
    if error is not None:
        return fail(f"not committed, nothing changed — {error}", 1)
    root = shelves()[shelf]
    for _, p, _, _ in items:
        print(f"committed {shelf}:{p.relative_to(root).as_posix()}")
    push_if_alone(shelf)
    return 0


def cmd_accept(args):
    found = proposal(args)
    if not found:
        return fail("usage: kb accept <shelf:id from kb inbox>")
    shelf, p = found
    target_name, source, body = read_proposal(p)
    source = source or "a proposal"
    target = target_of(target_name)
    if not target or target[0] != shelf:
        return fail(f"{target_name} names no single note of {shelf}, nor a free path in it: fix the proposal")
    _, note, path = target
    why = own_repo(shelf) or screened(body, shelf, args[0])
    if why:
        return fail(why + " — reject it, or take the secret out of the proposal file first", 1)
    rel = path.relative_to(shelves()[shelf]).as_posix()
    print(f"{shelf}:{p.stem} -> {shelf}:{rel}{'' if note else ' (new note)'} · from {source}\n\n{body}\n")
    meta, _ = split_header(body)
    unclear = unexplained(shelf, path, note, body, meta, "warning")
    if unclear:         # the owner's call: accept it as it is, or reject and ask for the meanings first
        print(f"kb: {unclear}\n")
    if not by_user():
        return 1
    error = record(shelf, [(note, path, body, None if note else header_of(None, path))], source, path.stem)
    if error is not None:
        return fail(f"not committed, nothing changed — {error}", 1)
    p.unlink()
    print(f"committed {shelf}:{rel}")
    push_if_alone(shelf)
    return 0


def cmd_reject(args):
    found = proposal(args)
    if not found:
        return fail("usage: kb reject <shelf:id from kb inbox>")
    note, source, body = read_proposal(found[1])
    print(f"drop {args[0]} -> {note} · from {source}\n\n{(body.splitlines() or [''])[0][:200]}\n")
    if not by_user():
        return 1
    found[1].unlink()
    return 0


# the library as tools for an agent (Model Context Protocol, over stdio)

MCP_VERSIONS = ("2025-06-18", "2025-03-26", "2024-11-05")
