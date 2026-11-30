"""Identifiers and codes: what a text names, and whether the library says what each code means."""

import re

from .base import CODE_FENCE, as_list
from .text import phrase
from .index import scope_holds, scope_of


CANDIDATE = re.compile(r"!?[0-9A-Za-z_][0-9A-Za-z_.\-/]*")
CODE_FILE = re.compile(r"[\w-]+\.(?:java|kt|tsx?|jsx?|py|md|sql|xml|json|ya?ml|properties|html)$")
IDENT = re.compile(r"![0-9]{2,7}|[A-Z][A-Z0-9]{1,9}-\d{1,7}|(?=.*(?:\d[A-Za-z]|[A-Za-z]\d|_|[a-z][A-Z]))[A-Za-z0-9][\w-]*[A-Za-z0-9]|"
                   r"[A-Z](?:[A-Z0-9]*-)?[A-Z][A-Z0-9]{2,}(?:-[A-Z0-9]+)*")


def identifiers(text):
    """The words of a text written as a program or a tracker writes them: a field (customerDocId), a constant
    (ORDER_SUBMITTED), a code with digits (TX120R, EC0005), an acronym or error code (LEGACY, E-BADMAKERID), a ticket
    (BUG-740) or an MR (!784), a code file (src/OrderPolicy.java gives OrderPolicy.java). A dotted name counts by its
    parts (creditCard.transactionDate); Thai typed against a word (ตามBUG-740) is not part of it."""
    out = []
    for token in CANDIDATE.findall(text):
        for part in token.split("/"):
            part = part.strip(".-")
            if CODE_FILE.fullmatch(part):
                out.append(part)
                continue
            out += [p for p in part.split(".") if IDENT.fullmatch(p) and (len(p) >= 4 or p[0] == "!")]  # not A4
    return list(dict.fromkeys(out))


# a code: capitals and digits, both, written as a system, a spec or a tracker writes it (X410R, A24, OD-B1-07,
# EC0003, QC-162); never a word, a number, a field, a file name, a date or a duration
CODE = re.compile(r"(?<![A-Za-z0-9_.@#<-])[A-Z][A-Z0-9]*(?:-[A-Z0-9]+)*(?![A-Za-z0-9_@<-]|[.:][A-Za-z0-9_])")
# a date, a duration (PT5M), a masked number (XXXX1234), a hex id or a UUID in capitals (A3F9C2D1-…)
NOT_CODE = re.compile(r".*\d{4}-\d\d-\d\d.*|P(?:T?\d+[YMWDHS])+|.*X{3,}.*|[0-9A-F]{8}(?:-[0-9A-F]{4,})+|[0-9A-F]{12,}")
LABEL = re.compile(r"[A-Z]{1,2}-?[A-Z]?\d{1,2}")  # A1, R12, D-22, D-C3, A24: one note's own label, or a spec's id
EMPLOYEE = re.compile(r"K\d{7}")  # a bank login (K1234567): a team's own data on its shelf, never on general
FAMILY = "<n>"                               # `- QC-<n> : a defect in the tracker` says what every QC-162 is
CODES_SHOWN = 12                             # codes a lint row or a refusal names


def codes_in(text):
    """The codes a text uses, each once, outside code fences: at least three characters, a capital first, a digit
    in it. A number, a lower-case id (a sha, a request id), a constant with no digit (ORDER_SUBMITTED) is none."""
    out = []
    for token in CODE.findall(CODE_FENCE.sub("", text)):
        if len(token) >= 3 and any(c.isdigit() for c in token) and not NOT_CODE.fullmatch(token):
            out.append(token)
    return list(dict.fromkeys(out))


def label_meaning(code, text):
    """What a note says its own label means where it sets it — a list, table or heading line (`- A1: …`,
    `| R2 | …`), `A24 (what it is)`, `` `SV2`=`path` `` — else None. A line that only uses it (`A24: failed`,
    `A24 (404)`) sets nothing. Only a short label (a letter or two and a number) may be one note's own; any other
    code is the library's to define."""
    if not LABEL.fullmatch(code):
        return None
    m = re.search(rf"(?m)^[ \t]*(?:[-*+][ \t]+|\|[ \t]*|#+[ \t]+|\d+\.[ \t]+)(?:\*\*|`)?{code}(?:\*\*|`)?"
                  rf"[ \t]*(?:[:|—–]|-[ \t])[ \t]*(.+)$"
                  rf"|(?<![A-Za-z0-9_-]){code}`?[ \t]*\((?![\d\s])((?=[^()\n]*(?: \S|[^\x00-\x7f]))[^()\n]{{3,200}})\)"
                  rf"|(?<![A-Za-z0-9_-])`{code}`[ \t]*=[ \t]*([^,;·\n]{{3,200}})", text)
    return " ".join(next(g for g in m.groups() if g).split())[:200] if m else None


def code_meaning(lib, code, scope, shelf):
    """(definition, source ref, where it holds) the library gives `code` where `scope` reads, else None: a
    glossary line that holds there (`- X410R : …`, `- A24 = REFRESHORDERSTATUS : …`), a family line
    (`- QC-<n> : …`), the same in the common lexicon (the codes of any work: UTF-8, SHA-256, E2E), or a note named by it or listing it in `codes:` on the same shelf or the general one (its
    title says what it is; such a note speaks for its whole shelf)."""
    word = phrase(code)
    words_ = [word] + ([f"{word.split('-', 1)[0]}-{FAMILY}"] if "-" in word else [])
    for w in words_:
        for text, where, i in lib.db.execute(
                "select define.text, syn.scope, define.id from syn join define on define.grp = syn.grp "
                "where syn.word = ? and syn.kind in ('glossary', 'lexicon') and define.text != '' "
                "order by define.id = 0", (w,)):    # a shelf's own meaning before the common lexicon's
            if scope_holds(where or "", scope):
                return text, lib.note(i).ref if i else "common lexicon", where or ""
    for (i,) in lib.db.execute("select id from name where name = ?", (word,)):
        n = lib.note(i)
        if n.shelf in (shelf, "general"):
            return n.title, n.ref, scope_of(n.shelf, "glossary.md")    # the shelf, as its glossary holds
    if not hasattr(lib, "listed_codes"):
        lib.listed_codes = {}
        # only the notes whose header lists codes are read: a library of a million notes has a few hundred of them
        for n in lib.ordered(lib.notes(i for (i,) in lib.db.execute(
                "select id from note where meta like '%\"codes\"%'"))):
            for c in as_list(n.meta.get("codes")):
                lib.listed_codes.setdefault(phrase(str(c)), []).append(n)
    n = next((n for n in lib.listed_codes.get(word, []) if n.shelf in (shelf, "general")), None)
    return (n.title, n.ref, scope_of(n.shelf, "glossary.md")) if n else None


def undefined_codes(lib, text, shelf, rel, whole=None):
    """The codes `text` uses that nothing tells a reader the meaning of, where a note at shelf:rel reads: no
    glossary, no note named by or listing it, no label the note itself sets (in `whole`, the note's text)."""
    scope, out = scope_of(shelf, rel), []
    for code in codes_in(text):
        if EMPLOYEE.fullmatch(code):
            if shelf == "general":
                out.append(code)
        elif not (code_meaning(lib, code, scope, shelf) or label_meaning(code, whole or text)):
            out.append(code)
    return out


def undefined_line(codes):
    people = [c for c in codes if EMPLOYEE.fullmatch(c)]
    others = [c for c in codes if c not in people]
    parts = []
    if others:
        parts.append(f"says no meaning of {', '.join(others[:CODES_SHOWN])}"
                     f"{f' and {len(others) - CODES_SHOWN} more' if len(others) > CODES_SHOWN else ''} — add a line "
                     f"to the narrowest glossary.md that holds here (`- X410R : what it does`, `- A24 = <the name logs "
                     f"and code use> : what it is`, `- QC-<n> : what such a key is`), or list it in `codes:` of the "
                     f"note about it")
    if people:
        parts.append(f"{', '.join(people)} looks like a person's login: it belongs on that team's shelf, not general")
    return "; ".join(parts)
