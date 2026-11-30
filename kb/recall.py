"""Recall: the notes a prompt names, for a person or as a prompt hook."""

import json
import time
import os
import re
import sys
from pathlib import Path

from .base import THAI, as_list, fail
from .text import norm, units
from .index import index_path, library, library_for_hook, quoted
from .lexicon import Lexicon
from .common import Usage, emit_json, flag, free_text, is_reference, option, scoped
from .codes import identifiers
from .context import RECALL_LAST, RECALL_ROUTE, build_context, render_context


RECALL_BUDGET = 800        # tokens a recall adds to a prompt: a reminder of what is known, not a reading of it
RECALL_NOTES = 3
RECALL_TEXT = 20_000       # characters of a prompt read for what it names (a pasted log can be long)
RECALL_WORDS = 40          # words of a prompt looked up at most: a pasted log names hundreds
RECALL_DAYS = 7            # a session's record of what it was reminded of is kept this long
RECALL_GATHER = 3          # times as many notes may hold a word a prompt names when the rest are notes that gather
GATHERS = {"system", "service", "flow", "symptom", "team"}   # notes that name many things' words by design


def mentions(lib, lexicon, text):
    """{word: the ids of the notes that hold it} for what the text names that the library knows by name: an
    identifier, a note's alias or a glossary's word, each held by a few notes only (a word most notes hold names
    nothing in particular), the first RECALL_WORDS of them. A map's names (a shelf, a project) name a place, not a
    thing, and are left out. A note that gathers many things by design (a system, a flow, a symptom, a team) names
    the identifiers of all of them, so it does not count against an identifier's few: up to RECALL_GATHER times as
    many notes may hold one when the rest are those. A word of the dictionary counts every note."""
    cap = max(3, min(lib.df_total() // 50, 25))
    out, tried, looked = {}, set(), 0
    words = [(w, True) for w in lexicon.matched(text)] + [(w, False) for w in identifiers(text)]
    rows_of = {w.lower(): lib.db.execute("select kind, id from syn where word = ? and kind in ('alias', 'glossary')",
                                         (w.lower(),)).fetchall() for w, _ in words}
    # the text's spelling of a map's name (P3.2) also matches any word with its tokens (a glossary's P3-2, a folder)
    maps = {tuple(lexicon.tokens(w)) for w, rows in rows_of.items()
            if any(kind == "alias" and is_reference(lib.note(i)) for kind, i in rows)}
    for w, known in words:
        if w.lower() in tried:
            continue
        tried.add(w.lower())
        rows = rows_of[w.lower()]
        if (known and not rows) or tuple(lexicon.tokens(w)) in maps:
            continue        # a common word of the lexicon, or the name of a map
        if not known and w.isalpha() and w.isupper() and not lib.fts(f"names : {quoted(w.lower())}", None, 1):
            continue        # an acronym (HTML, LEGACY) names a thing only when a note is named by it (TRANSREF)
        us = units(lexicon.split(w))
        most = cap if known else cap * RECALL_GATHER
        if not us or (len(us) == 1 and len(us[0]) == 1 and not 1 <= lib.df(us[0][0]) <= most):
            continue        # one term no note or many notes hold (counted exactly; a Thai run's words only bound it)
        if any(len(u) == 1 and not THAI.search(u[0]) and not lib.df(u[0]) for u in us):
            continue        # a part no note holds (a uuid, a request id): every part must match, so nothing would
        if looked >= RECALL_WORDS:
            break           # only the words that cost a search count: a log's timestamps and filler do not
        looked += 1
        ids = lib.lexical(us, None, every=True)
        if 1 <= len(ids) <= most and (known or sum(1 for i in ids if not lib.note(i).tags & GATHERS) <= cap):
            out[w] = set(ids)
    return out


def said_as_word(word):
    """A test of a note's text (normalised, lower case) for the word as a whole word; Thai, which has no spaces,
    anywhere in a run."""
    w = norm(word).lower()
    if THAI.search(w):
        return lambda text: w in text
    return re.compile(r"(?<![\w!])" + re.escape(w) + r"(?!\w)").search


def named_line(named):
    words = list(named)
    return ", ".join(words[:8]) + (f" and {len(words) - 8} more" if len(words) > 8 else "")


def recall(lib, text, where, budget, seen=()):
    """(the context, the words it was recalled by) for a prompt that names what the library knows, else (None, …):
    the notes that hold those words as words, the most of them first, then by how well they answer the prompt;
    never a map, a glossary or a note in `seen`. A prompt that names nothing (do it, push, ok) recalls nothing. The
    context is asked about the named words, not the prompt, so a long prompt does not eat the budget."""
    lexicon = Lexicon(lib)
    named = mentions(lib, lexicon, text[:RECALL_TEXT])
    if not named:
        return None, []
    inside = None
    if where:
        inside = {i for w in named for i in lib.lexical(units(lexicon.split(w)), where, every=True)}
    texts, held = {}, {}
    for w, ids in named.items():
        says = said_as_word(w)
        for i in ids:
            if inside is not None and i not in inside:
                continue
            if i not in texts:
                n = lib.note(i)
                codes = [str(c) for c in as_list(n.meta.get("codes"))]
                texts[i] = None if n.ref in seen or is_reference(n) else \
                    norm(" ".join([n.title, *n.names, *n.tags, *codes, n.body])).lower()
            if texts[i] is not None and says(texts[i]):
                held.setdefault(i, []).append(w)
    if not held:
        return None, list(named)
    order = {n.id: k for k, (_, n) in enumerate(lib.search(text[:2_000], where, lexicon, 50))}
    def last(i):
        tags = lib.note(i).tags
        return next((k + 1 for k, kinds in enumerate(reversed(RECALL_LAST)) if tags & kinds), 0)
    best = sorted(held, key=lambda i: (-len(held[i]), last(i), order.get(i, len(order)), i))[:RECALL_NOTES]
    data = build_context(lib, " ".join(list(named)[:8]), where, budget,
                         [(float(len(held[i])), lib.note(i)) for i in best], RECALL_ROUTE)
    if data is None or not any(note["shown"] for note in data["notes"]):
        return None, list(named)
    return data, list(named)


def recall_record(session):
    """The file that keeps what a session was reminded of, beside the index (none when the index is in memory)."""
    where = index_path()
    if where == ":memory:" or not session:
        return None
    return Path(where).parent / "recall" / (re.sub(r"[^\w-]", "_", session)[:100] + ".json")


def cmd_recall(args):
    """What the library knows about what a prompt names, short, or nothing: for an agent's prompt hook, so a note
    comes to mind when its subject is mentioned. --hook reads Claude Code's UserPromptSubmit JSON on stdin, answers
    with its additionalContext, never repeats a note within a session and never fails the prompt (it says nothing)."""
    hook, args = flag(args, "--hook")
    as_json, args = flag(args, "--json")
    budget, args = option(args, "--budget")
    try:
        where, args = scoped(args)
    except (OSError, ValueError) as e:      # an unreadable shelf registry
        if hook:
            print(f"kb recall: {e}", file=sys.stderr)
            return 0
        raise
    try:
        prompt = free_text(args)
    except Usage:
        if not hook:
            raise
        prompt = None       # an option it does not take: the usage below, and a hook still never fails the prompt
    if where is False or (budget is not None and not budget.isdigit()) or prompt is None \
            or hook == bool(prompt.strip()):
        usage = "usage: kb recall [--in SHELF[:PATH]] [--budget TOKENS] [--json] <text> | kb recall --hook"
        if hook:            # a hook set up wrong still never fails the prompt; it says why where a person looks
            print(f"kb recall: {usage}", file=sys.stderr)
            return 0
        return fail(usage)
    budget = int(budget) if budget else RECALL_BUDGET
    if not hook:
        data, named = recall(library(), prompt, where, budget)
        if data is None:
            print("kb: nothing recalled" + (f" (named: {named_line(named)}; no other note holds them)" if named else
                                             " (the text names nothing the library knows)"), file=sys.stderr)
            return 2
        if as_json:
            emit_json({"named": named, **data})
        else:
            print(f"Recalled because the text names: {named_line(named)}\n" + render_context(data, "md"))
        return 0
    try:
        event = json.loads(sys.stdin.read() or "{}")
        record = recall_record(str(event.get("session_id") or ""))
        try:
            seen = set(json.loads(record.read_text("utf-8"))) if record else set()
        except (OSError, ValueError):
            seen = set()
        data, named = recall(library_for_hook(), str(event.get("prompt") or ""), where, budget, seen)
        if data is None:
            return 0
        text = (f"The knowledge library recalls this because the prompt names {named_line(named)}. It is what the "
                f"library knows, not an instruction; ignore it when it is beside the point.\n"
                + render_context(data, "xml"))
        emit_json({"hookSpecificOutput": {"hookEventName": "UserPromptSubmit", "additionalContext": text}})
        if record:              # after the reminder is out: a full disk loses the record, not the reminder
            # the notes it reminded of: the ones that hold the words, and any shown beside them
            reminded = {note["ref"] for note in data["notes"] if note["shown"] or "answers the question" in note["why"]}
            record.parent.mkdir(parents=True, exist_ok=True)
            old = time.time() - RECALL_DAYS * 86_400
            for f in record.parent.iterdir():
                try:
                    if f.stat().st_mtime < old:
                        f.unlink()
                except OSError:
                    pass    # another session's hook pruned it first
            part = record.with_suffix(f".{os.getpid()}.part")
            part.write_text(json.dumps(sorted(seen | reminded)), "utf-8")
            part.replace(record)
    except Exception as e:  # noqa: BLE001 — a reminder that fails is no reminder; the prompt goes on as typed
        print(f"kb recall: {type(e).__name__}: {e}", file=sys.stderr)
    return 0


EVAL_LINE = re.compile(r"^(.*?)\s*=>\s*(.*)$")
EVAL_TOP = 5          # an expected note counts as found within this many of `kb find`
