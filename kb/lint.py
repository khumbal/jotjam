"""Checking: what in a note would mislead a reader."""

import datetime
import re
import sys

from .base import BARE_LINK, CONTROL, FENCE_END, LINK, SECTION, as_list, clean, fail
from .index import library
from .lexicon import Lexicon
from .common import bad_in, is_reference, scoped
from .codes import undefined_codes, undefined_line
from .read import DATE, SECRETS


def secrets_in(text):
    """(line, what) for each line that looks like it holds a secret; the value itself is never repeated."""
    out = []
    for i, line in enumerate(text.splitlines(), 1):
        what = next((what for what, pattern in SECRETS if pattern.search(line)), None)
        if what:
            out.append((i, what))
    return out


def is_date(value):
    try:
        return bool(DATE.fullmatch(value)) and bool(datetime.date.fromisoformat(value))
    except ValueError:
        return False


def frontmatter_problems(text):
    """What `parse` would pass over in silence: an unclosed fence, a line it cannot read, nested YAML."""
    text = text.lstrip("﻿").replace("\r\n", "\n")
    if not text.startswith("---\n"):
        return []
    end = FENCE_END.search(text, 4)
    if not end:
        return [(1, "frontmatter", "no closing --- line: kb reads the whole file as text")]
    out, last = [], None
    for i, line in enumerate(text[4:end.start()].splitlines(), 2):
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        if BARE_LINK.match(line):
            out.append((i, "frontmatter", 'a link in a value needs quotes ("[[note]]"): YAML reads [[note]] as a list'))
        if re.match(r"^\s*-\s+", line) and last is not None:
            continue
        key, sep, _ = line.partition(":")
        if line[:1].isspace():
            out.append((i, "frontmatter", "nested YAML: kb reads flat `key: value` and lists only"))
        elif not sep or not key.strip():
            out.append((i, "frontmatter", "not `key: value`: kb skips this line"))
        else:
            last = key
    return out


def problems(n, lib):
    """(line or 0, kind, detail) for one note, its links resolved through the index."""
    try:
        raw = n.path.read_bytes()
    except OSError as e:
        return [(0, "read", str(e))]
    try:
        text = raw.decode("utf-8")
    except UnicodeDecodeError:
        return [(0, "encoding", "not UTF-8: kb reads it with replacement characters")]
    text = text.lstrip("﻿").replace("\r\n", "\n")
    out = frontmatter_problems(text)
    for i, line in enumerate(text.splitlines(), 1):
        if CONTROL.search(line.replace("\r", "")):
            out.append((i, "control", "invisible or control characters (a bidi override hides what is read)"))
    out += [(i, "secret", f"looks like {what}: take it out, and out of git history once committed")
            for i, what in secrets_in(text)]
    today = datetime.date.today().isoformat()
    as_of = str(n.meta.get("as_of") or "")
    if as_of and not is_date(as_of):
        out.append((0, "as_of", f"{as_of!r} is not a date YYYY-MM-DD"))
    for d in ([as_of] if is_date(as_of) else []) + SECTION.findall(n.body):
        if d > today:
            out.append((0, "as_of", f"{d} is in the future"))
    for link in dict.fromkeys(n.links):
        found = lib.matches(link, home=n.shelf)
        if len(found) > 1:
            out.append((0, "link", f"[[{link}]] means {len(found)} notes: "
                                   f"{', '.join(f.ref for f in found[:4])} — link by shelf:path"))
    for value in as_list(n.meta.get("superseded_by")):
        names = LINK.findall(str(value)) or [str(value)]
        if not any(lib.matches(name.strip(), home=n.shelf) for name in names):
            out.append((0, "superseded", f"superseded_by {value!r} names no note"))
    declared = [n.meta.get("title"), *as_list(n.meta.get("aliases"))]
    for name in dict.fromkeys(str(d).lower() for d in declared if d):
        others = [f"{n.shelf}:{r}" for (r,) in lib.db.execute(
            "select note.rel from name join note on note.id = name.id where name.name = ? and note.shelf = ? "
            "and note.id != ? order by note.rel", (name, n.shelf, n.id))]
        if others:
            out.append((0, "name", f"{name!r} is also the name of {', '.join(others[:4])}"))
    if not is_reference(n):     # a glossary or a map is where codes are defined, not used
        codes = undefined_codes(lib, n.body, n.shelf, n.rel, n.raw)
        if codes:
            out.append((0, "code", undefined_line(codes)))
    return out


def dictionary_problems(lib):
    """A confirmed group so big that a word likely joins two meanings, and a block that a group contradicts."""
    lexicon, out = Lexicon(lib), []
    groups = lexicon.groups()
    for g in groups:
        if len(g) > 12:
            out.append(("group", f"{' = '.join(g[:6])} … holds {len(g)} words: does one word join two meanings? "
                                 f"`a != b` in a glossary keeps two apart"))
    group_of = {w: k for k, g in enumerate(groups) for w in g}
    for a, b in lib.db.execute("select distinct a, b from block where a < b"):
        if a in group_of and group_of.get(a) == group_of.get(b):
            out.append(("block", f"{a} != {b}, yet aliases or a glossary say they mean the same (the block wins)"))
    return out


def cmd_lint(args):
    where, args = scoped(args)
    if where is False:
        return bad_in()
    if args:
        return fail("usage: kb lint [--in SHELF[:PATH]]")
    lib, found, seen = library(), 0, 0
    for n in lib.all(where):
        seen += 1
        for line, kind, detail in problems(n, lib):
            print(f"{n.ref}{f':{line}' if line else ''}\t{kind}\t{clean(detail)}")
            found += 1
    if where is None:
        for kind, detail in dictionary_problems(lib):
            print(f"dictionary\t{kind}\t{clean(detail)}")
            found += 1
    print(f"kb: {seen} notes, {found or 'no'} problem{'' if found == 1 else 's'}", file=sys.stderr)
    return 1 if found else 0
