"""What every command shares: its options, its JSON, tokens, ages, and text made safe for a context."""

import datetime
import json
import os
import re
from pathlib import Path

from .base import DEFUSED, THAI_RUN, clean, fail, shelves
from .index import index_path


OUR_TAGS = re.compile(r"<(/?)(library_context|guidance|also_searched|terms|term|map|note|section|omitted|meta|route|coverage|ask)\b",
                      re.I)


def described(found):
    """`ราคา = price = pricing; sla ≈ service level agreement (abbr); bom = bill of materials [org-a:projects/p1]`
    — what the dictionary added to a search, and where a word holds when not everywhere."""
    parts = []
    for w, others in found:
        at = lambda x, sc: f"{x} [{sc}]" if sc else x
        same = [at(x, sc) for x, _, k, sc in others if k == "same"]
        rest = [f"{at(x, sc)} ({k})" for x, _, k, sc in others if k != "same"]
        parts.append(w + (" = " + " = ".join(same) if same else "") + (" ≈ " + ", ".join(rest) if rest else ""))
    return "; ".join(parts)


def is_reference(n):
    """A map of a shelf (moc) or a glossary: a way into notes, not a note that answers or sits beside one."""
    return bool({"moc", "glossary"} & n.tags) or n.stem == "glossary"


def neutral(text):
    """A note quoting a bridge marker ([[DONE]], [[ASK]] …) must not read as one inside a prompt, nor close or open
    one of the context's own tags (<note>, </section> …) to pass itself off as something else."""
    return OUR_TAGS.sub(lambda m: "&lt;" + m.group(1) + m.group(2), re.sub(r"\[\[(?=[A-Z])", DEFUSED, text))


def attr(value):
    value = re.sub(r"\[\[(?=[A-Z])", DEFUSED, str(value))
    return value.replace("&", "&amp;").replace('"', "&quot;").replace("<", "&lt;").replace(">", "&gt;")


def tokens_of(text):
    """An estimate of a model's tokens: about four English letters a token, about two Thai."""
    thai = sum(len(r) for r in THAI_RUN.findall(text))
    return (thai + 1) // 2 + (len(text) - thai + 3) // 4


def age_days(as_of):
    try:
        return (datetime.date.today() - datetime.date.fromisoformat(as_of)).days
    except (TypeError, ValueError):
        return None


def stale_days():
    try:
        return int(os.environ.get("KB_STALE_DAYS") or 365)
    except ValueError:
        return 365


def opts(args):
    """(the words that may be options, the rest from `--` on): after `--` every word is text."""
    i = args.index("--") if "--" in args else len(args)
    return args[:i], args[i:]


def flag(args, name):
    head, rest = opts(args)
    return name in head, [a for a in head if a != name] + rest


class Usage(Exception):
    """A word like an option (`--jsno`) that the command does not take: said, never searched for as text."""


def free_text(args):
    """The words a command reads as text, once it has taken its own options. `--` ends the options, so
    `kb find -- --force` searches for --force; before it, a word that starts with `--` is an option this command
    does not take (a typo, --help), and searching for it would answer the wrong question."""
    head, rest = opts(args)
    for a in head:
        if a.startswith("--"):
            raise Usage(a)
    return " ".join(head + rest[1:])


def option(args, name):
    """(the value after `name`, the other args); (None, args) when it is not there, ('', …) when it has no value."""
    head, rest = opts(args)
    if name not in head:
        return None, args
    i = head.index(name)
    return (head[i + 1] if i + 1 < len(head) else ""), head[:i] + head[i + 2:] + rest


def emit_json(obj):
    print(json.dumps(obj, ensure_ascii=False, separators=(",", ":")))     # compact: an agent pays per token


def note_json(note, **more):
    days = age_days(note.as_of)
    return {"ref": note.ref, "title": note.title, "as_of": note.as_of, "age_days": days,
            "stale": days is not None and days > stale_days(), **more}


def scoped(args):
    """`--in SHELF[:PATH]` → ((shelf, folder) or None, the rest of the words); (False, args) for an unknown shelf."""
    where, args = option(args, "--in")
    if where is None:
        return None, args
    shelf, _, folder = where.partition(":")
    if shelf not in shelves():
        return False, args
    return (shelf, folder.strip("/")), args


def bad_in():
    return fail(f"--in takes a shelf ({', '.join(shelves()) or 'none registered'}), optionally :folder")


def gaps_file():
    path = index_path()
    return None if path == ":memory:" else Path(path).with_name("gaps.tsv")


def log_gap(query, hits):
    """A search that found fewer than three notes is noted beside the index (the question only, on this machine), so
    `kb dict --gaps` can show what the library lacks words for."""
    f = gaps_file()
    if f is None or hits >= 3 or not query.strip():
        return
    try:
        if f.exists() and f.stat().st_size > 1_000_000:
            f.write_text("".join(f.read_text("utf-8").splitlines(True)[-5000:]), "utf-8")
        with f.open("a", encoding="utf-8") as out:
            out.write(f"{datetime.date.today().isoformat()}\t{hits}\t{' '.join(clean(query).split())}\n")
    except OSError:
        pass
