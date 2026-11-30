"""Measuring the finding on questions whose answers are known."""

from pathlib import Path

from .base import CONTEXT_BUDGET, clean, fail
from .index import library
from .lexicon import Lexicon
from .common import bad_in, emit_json, flag, free_text, option, scoped
from .context import build_context
from .recall import EVAL_LINE, EVAL_TOP


def eval_cases(text):
    """[(line number, question, the notes expected — none: the library should not know)] of a questions file: one
    `question => note[, note]` a line, a note by shelf:path, name or alias; `question => -` for a question the
    library should say it cannot answer. Blank lines and lines starting with # are skipped; a line with no `=>`
    is an error (None in place of the notes)."""
    out = []
    for k, line in enumerate(clean(text).splitlines(), 1):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        m = EVAL_LINE.match(line)
        if not m or not m.group(1).strip() or not m.group(2).strip():
            out.append((k, line, None))
            continue
        names = [x.strip() for x in m.group(2).split(",") if x.strip()]
        out.append((k, m.group(1).strip(), [] if names == ["-"] else names))
    return out


def cmd_eval(args):
    """How well the library finds what it should, measured on questions whose answers are known: for each line
    `question => note` of the file, where the note comes in `kb find` and whether `kb context` shows it within
    the budget; for `question => -`, whether the context says the library does not answer. A question passes when
    a note it expects is in the first 5 found and is shown (or, for `-`, when nothing is claimed to answer). Exit 1
    when any fails: run it before and after a change to the notes, the glossaries or kb itself."""
    as_json, args = flag(args, "--json")
    budget, args = option(args, "--budget")
    where, args = scoped(args)
    if where is False:
        return bad_in()
    path = free_text(args).strip()
    if not path or (budget is not None and not budget.isdigit()):
        return fail("usage: kb eval [--in SHELF[:PATH]] [--budget TOKENS] [--json] <file>   "
                    "(lines: question => note[, note] | question => -)")
    try:
        cases = eval_cases(Path(path).read_text("utf-8"))
    except (OSError, UnicodeDecodeError) as e:
        return fail(f"{path}: {e.__class__.__name__}", 1)
    if not cases:
        return fail(f"{path}: no `question => note` lines", 1)
    lib = library()
    lexicon, budget, rows = Lexicon(lib), int(budget) if budget else CONTEXT_BUDGET, []
    for k, question, names in cases:
        row = {"line": k, "question": question, "expects": names, "rank": None, "shown": False, "ok": False,
               "why": ""}
        rows.append(row)
        if names is None:
            row["why"] = "no `=>` in the line"
            continue
        wanted = set()
        for name in names:
            found = lib.matches(name)
            if len(found) != 1:
                row["why"] = f"{name} names {'no' if not found else 'more than one'} note"
                break
            wanted.add(found[0].ref)
        if row["why"]:
            continue
        hits = [n.ref for _, n in lib.search(question, where, lexicon, 20)]
        data = build_context(lib, question, where, budget, log=False)
        if not names:       # the library should not know: nothing found, or a context that says so
            row["ok"] = data is None or bool(data["coverage"] and data["coverage"]["weak"])
            row["why"] = "" if row["ok"] else "claims an answer: " + ", ".join(
                note["ref"] for note in data["notes"] if "answers the question" in note["why"])
            continue
        row["rank"] = next((i for i, ref in enumerate(hits, 1) if ref in wanted), None)
        row["shown"] = bool(data) and any(note["ref"] in wanted and note["shown"] and note["sections"]
                                          for note in data["notes"])
        row["weak"] = bool(data and data["coverage"] and data["coverage"]["weak"])
        row["ok"] = row["rank"] is not None and row["rank"] <= EVAL_TOP and row["shown"] and not row["weak"]
        row["why"] = "" if row["ok"] else (
            "not found" if row["rank"] is None else f"found at {row['rank']}, below the first {EVAL_TOP}"
            if row["rank"] > EVAL_TOP else "found, not shown in the context" if not row["shown"]
            else "shown, but the context says the library may not answer")
    known = [r for r in rows if r["expects"]]
    unknown = [r for r in rows if r["expects"] == []]
    summary = {"questions": len(rows), "passed": sum(r["ok"] for r in rows),
               "first": sum(r["rank"] == 1 for r in known),
               "top": sum(r["rank"] is not None and r["rank"] <= EVAL_TOP for r in known),
               "shown": sum(r["shown"] for r in known), "known": len(known),
               "unknown": len(unknown), "unknown_said": sum(r["ok"] for r in unknown)}
    if as_json:
        emit_json({"summary": summary, "rows": rows})
    else:
        for r in rows:
            rank = "-" if r["rank"] is None else str(r["rank"])
            print(clean(f"{'ok  ' if r['ok'] else 'FAIL'}\t{rank}\t{r['question']}" + (f"\t{r['why']}" if r["why"] else "")))
        print(f"{summary['passed']}/{summary['questions']} passed" + (
            f" · of {summary['known']} with an answer: first {summary['first']}, in the first {EVAL_TOP} "
            f"{summary['top']}, shown in the context {summary['shown']}" if known else "") + (
            f" · of {summary['unknown']} the library should not know: said so {summary['unknown_said']}"
            if unknown else ""))
    return 0 if summary["passed"] == len(rows) else 1
