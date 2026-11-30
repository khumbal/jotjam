"""The reading commands: shelves, index, find, related, show, dict, terms, recent, links."""

import datetime
import time
import re
import subprocess
import sys
from collections import Counter

from .base import THAI, WORD, as_list, clean, fail, registry, shelves
from .text import norm, phrase, spells
from .index import (
    Library,
    lexicon_path,
    library,
    scope_holds,
    scope_meet,
    scope_name,
    scope_sql,
    use_library,
    where_scope,
)
from .lexicon import Lexicon
from .common import (
    age_days,
    attr,
    bad_in,
    described,
    emit_json,
    flag,
    free_text,
    gaps_file,
    log_gap,
    neutral,
    note_json,
    option,
    scoped,
    stale_days,
)
from .graph import Graph, summary


# reading

def cmd_shelves(_args):
    lib = library()
    for name, root in shelves().items():
        remote = subprocess.run(["git", "-C", str(root), "remote", "get-url", "origin"], capture_output=True,
                                text=True).stdout.strip() or "no remote"
        print(f"{name}\t{root}\t{lib.count(name)} notes\t{remote}")
    return 0 if shelves() else fail(f"no shelf registered in {registry()}", 2)


def cmd_index(args):
    """Bring the index in step now, checking every file (`--rebuild`: build it again from nothing; `--quick`: by
    git alone, as every command does — what a hook that ran out of time leaves running behind it)."""
    if args not in ([], ["--rebuild"], ["--quick"]):
        return fail("usage: kb index [--rebuild | --quick]")
    if args == ["--rebuild"]:
        old = Library(sync=False)
        old.db.close()
        old.remove()
    start = time.time()
    lib = use_library(Library(sync=False))
    lib.sync(force=args != ["--quick"])
    total = sum(lib.count(name) for name in shelves())
    print(f"{total} notes on {len(shelves())} shelves · analyzer {lib.analyzer} · {time.time() - start:.1f}s · "
          f"{lib.path}")
    return 0


def said_too(lexicon, query, scope=""):
    """Tell what the dictionary added to a search, so a reader knows why a note without the word was found."""
    found = lexicon.expand(query, scope)
    if found:
        print(clean(f"kb: also searched, from the library's dictionary: {described(found)}"), file=sys.stderr)
    return found


def cmd_find(args):
    as_json, args = flag(args, "--json")
    where, args = scoped(args)
    if where is False:
        return bad_in()
    query = free_text(args)
    if not query.strip():
        return fail("usage: kb find [--in SHELF[:PATH]] [--json] <text>")
    lib = library()
    lexicon = Lexicon(lib)
    said_too(lexicon, query, where_scope(where))
    hits = lib.search(query, where, lexicon, 20)[:20]
    log_gap(query, len(hits))
    if as_json:
        emit_json([note_json(n, score=round(score, 3)) for score, n in hits])
    for _, n in hits if not as_json else []:
        print(f"{n.ref}\t{n.title}\tas_of {n.as_of}")
    return 0 if hits else 2


def cmd_related(args):
    as_json, args = flag(args, "--json")
    name = free_text(args)
    lib = library()
    found = lib.matches(name)
    if len(found) != 1:
        return not_one(lib, name, found)
    rows = Graph(lib).related(found[0], similar=5)[:20]
    if as_json:
        emit_json([note_json(m, weight=round(w, 3), why=list(dict.fromkeys(why))) for m, w, why in rows])
    for m, w, why in rows if not as_json else []:
        print(f"{m.ref}\t{m.title}\tas_of {m.as_of}\t{summary(why)}")
    return 0 if rows else 2


# maps: one note and the notes tied to it, a branch for each kind of tie; the library's health, folder by folder

MAP_BRANCHES = (("replace", "replaces / replaced by"), ("linked from", "links out"), ("links to", "links in"),
                ("also cites", "cites the same source"), ("also mentions", "mentions the same ticket or MR"),
                ("via ", "through a shared neighbour"), ("similar", "similar text"))
# ^ Graph.related's reasons (REASON_RANK) in a finer order: out before in, a source before a ticket. A reason added
#   there needs its branch here: an unknown one stops `map_of` rather than land on a wrong branch.
MAP_SIZE = 20       # the neighbours a map shows, as many as `related` lists


def not_one(lib, name, found):
    """No note, or several, by that name: say which notes were likely meant, so an agent can name one."""
    if not found:
        found = [n for _, n in lib.search(name, None, Lexicon(lib), 5)[:5]]
        print(f"kb: 0 notes are named {name!r}" + (": did you mean " + ", ".join(f"{n.ref} ({n.title})" for n in found)
                                                   if found else ""), file=sys.stderr)
    else:
        print(f"kb: {len(found)} notes are named {name!r}: " + ", ".join(n.ref for n in found[:8]), file=sys.stderr)
    return 2


def cmd_show(args):
    """A note, or some of its sections, as `kb context` cites them: each section with its number and lines. An agent
    reads with it what a context left out: `kb show <ref> --section 3` (several: 1,3)."""
    as_json, args = flag(args, "--json")
    wanted, args = option(args, "--section")
    name = free_text(args)
    if not name.strip() or (wanted is not None and not re.fullmatch(r"\d+(,\d+)*", wanted)):
        return fail("usage: kb show <note> [--section N[,N…]] [--json]")
    if "§" in name:
        name, _, part = name.partition("§")
        wanted = wanted or part
    lib = library()
    found = lib.matches(name)
    if len(found) != 1:
        return not_one(lib, name, found)
    n = found[0]
    picks = {int(x) for x in wanted.split(",")} if wanted else None
    secs = [sec for sec in n.sections if picks is None or sec["n"] in picks]
    if picks and not secs:
        return fail(f"{n.ref} has sections {', '.join(str(sec['n']) for sec in n.sections)}", 2)
    meta = {k: n.meta[k] for k in ("aliases", "tags", "sources", "superseded_by") if n.meta.get(k)}
    if as_json:
        emit_json(note_json(n, meta=meta, sections=secs))
        return 0
    days = age_days(n.as_of)
    out = [f'<note ref="{attr(n.ref)}" title="{attr(n.title)}" as_of="{attr(n.as_of)}"' +
           (f' age_days="{days}"' if days is not None else "") +
           (' stale="yes"' if days is not None and days > stale_days() else "") + ">"]
    if meta:
        out.append("<meta>" + neutral(clean("; ".join(f"{k}: {', '.join(map(str, as_list(v)))}"
                                                      for k, v in meta.items()))) + "</meta>")
    for sec in secs:
        out.append(f'<section n="{sec["n"]}"' + (f' heading="{attr(sec["heading"])}"' if sec["heading"] else "") +
                   f' lines="{sec["lines"][0]}-{sec["lines"][1]}">\n{neutral(clean(sec["text"]))}\n</section>')
    out.append("</note>")
    print("\n".join(out))
    return 0


def cmd_dict(args):
    """The library's dictionary. `kb dict <word>`: its confirmed group and where that is said, the pairs the notes
    themselves make with it (and in which notes), what is blocked, near spellings, and the notes that define it.
    `kb dict`: every confirmed group. `kb dict --gaps [--days N]`: searches that found little. `kb dict --eval`: how
    the mined pairs agree with the confirmed ones, and how many past gaps are answered now."""
    lib = library()
    lexicon = Lexicon(lib)
    if args[:1] == ["--gaps"]:
        return dict_gaps(lib, lexicon, args[1:])
    if args == ["--eval"]:
        return dict_eval(lib, lexicon)
    word = free_text(args).strip()
    if not word:
        groups = lexicon.groups()
        for g in groups:
            print(clean(" = ".join(g)))
        mined = lexicon.active_pairs()
        common = lib.db.execute("select count(distinct grp) from syn where id = 0").fetchone()[0]
        print(f"kb: {len(groups)} groups of the library's own; {len(mined)} pairs mined from the notes; {common} "
              f"lines of the common lexicon (`kb dict <word>` shows any word)", file=sys.stderr)
        return 0 if groups or mined else 2
    w = lexicon.lookup(word)
    near = [] if w else lexicon.near(phrase(word))
    if not w and not near:
        print(f"kb: {word!r} is not in the library's dictionary. Add a line `{phrase(word)} = …` to a shelf's glossary "
              f"(kb add <shelf>:glossary), or an alias to the note that defines it.", file=sys.stderr)
        return 2
    if not w:
        print(clean(f"{phrase(word)} — not in the dictionary; near spellings: {', '.join(near)}"))
        return 0
    group = lexicon.closure([w])
    blocked = lexicon.blocked(w)
    held = sorted({sc or "" for (sc,) in lib.db.execute("select distinct scope from syn where word = ?", (w,))})
    apart = any(scope_meet(a, b) is None for a in held for b in held)
    # one meaning: the words that mean the same; meanings in scopes apart (two projects): say so, never merge them
    print(clean(f"{w} — {len(held)} meanings, each where it holds" if apart else " = ".join(group)))
    for line in meanings_of(lib, w):
        print(clean(line))
    for x, kind, n, where in lexicon.mined(w):
        if x in group:
            continue
        refs = ", ".join(m.ref for m in lexicon.evidence(w, x)[:3])
        state = "blocked" if x in blocked else ("too common" if lexicon.common(x) else "used")
        print(clean(f"  ≈ {x}\t{kind}, {n} note{'s' if n != 1 else ''}: {refs}\t{state}"))
    for b in sorted(blocked):
        print(clean(f"  != {b}"))
    defined = lib.notes(i for x in group for (i,) in lib.db.execute("select id from name where name = ?", (x,)))
    for n in lib.ordered(defined):
        if "glossary" not in n.tags:
            first = next((l.strip() for l in n.body.splitlines() if l.strip() and not l.startswith("#")), "")
            print(clean(f"  {n.ref}\t{n.title}\tas_of {n.as_of}\t{first[:120]}"))
    return 0


def meanings_of(lib, word):
    """Each group a word is on, as `  [where it holds] a = b : what it means (where it is said)`."""
    out = []
    for g, where, i in lib.db.execute("select distinct grp, scope, id from syn where word = ? order by scope, grp",
                                      (word,)).fetchall():
        members = [x for (x,) in lib.db.execute("select word from syn where grp = ?", (g,))]
        meaning = lib.db.execute("select text from define where grp = ?", (g,)).fetchone()
        n = lib.note(i) if i else None
        source = n.ref if n else f"common lexicon {lexicon_path()}"
        out.append(f"  [{scope_name(where or '')}] {' = '.join(members)}" + (f" : {meaning[0]}" if meaning else "")
                   + f"\t{source}")
    return out


def cmd_terms(args):
    """The vocabulary that holds in a scope: the glossaries of the folder named, of every folder above it, of its
    shelf and of the general shelf, with what each word means and where it is said — a project's, a team's or an
    organisation's own words. `--common` adds the common lexicon; without `--in`, every glossary of the library."""
    common, args = flag(args, "--common")
    as_json, args = flag(args, "--json")
    where, args = scoped(args)
    if where is False or args:
        return bad_in() if where is False else fail("usage: kb terms [--in SHELF[:PATH]] [--common]")
    lib = library()
    scope = where_scope(where)
    rows = []
    kinds = "('glossary', 'lexicon')" if common else "('glossary')"
    for g, where_, i in lib.db.execute(f"select distinct grp, scope, id from syn where kind in {kinds}").fetchall():
        where_ = where_ or ""
        if scope and not scope_holds(where_, scope):
            continue          # only what holds here: this folder's glossary and those above it
        members = [x for (x,) in lib.db.execute("select word from syn where grp = ?", (g,))]
        meaning = lib.db.execute("select text from define where grp = ?", (g,)).fetchone()
        n = lib.note(i) if i else None
        rows.append((where_, members[0], " = ".join(members), meaning[0] if meaning else "",
                     n.ref if n else "common lexicon"))
    if as_json:
        emit_json([{"holds_in": where_, "words": words_.split(" = "), "definition": meaning, "source": source}
                   for where_, _, words_, meaning, source in sorted(rows)])
    for where_, _, words_, meaning, source in sorted(rows) if not as_json else []:
        print(clean(f"{scope_name(where_)}\t{words_}" + (f" : {meaning}" if meaning else "") + f"\t{source}"))
    return 0 if rows else 2


def read_gaps(days):
    f = gaps_file()
    since = (datetime.date.today() - datetime.timedelta(days=days)).isoformat()
    seen = {}
    try:
        lines = f.read_text("utf-8").splitlines() if f and f.exists() else []
    except OSError:
        lines = []
    for line in lines:
        date, _, rest = line.partition("\t")
        hits, _, query = rest.partition("\t")
        if date >= since and query:
            key = phrase(query)
            count, last = seen.get(key, (0, ""))
            seen[key] = (count + 1, max(last, date))
    return seen


def dict_gaps(lib, lexicon, args):
    """The searches that found fewer than three notes, most asked first, with what they find now and near
    spellings the library has: words worth a glossary line."""
    days = 30
    if args[:1] == ["--days"] and len(args) == 2 and args[1].isdigit():
        days, args = int(args[1]), []
    if args:
        return fail("usage: kb dict --gaps [--days N]")
    seen = read_gaps(days)
    rows = sorted(seen.items(), key=lambda kv: (-kv[1][0], kv[0]))[:50]
    for query, (count, last) in rows:
        now = len(lib.search(query, None, lexicon, 20))
        near = sorted({v for t in WORD.findall(norm(query).lower()) for v in lexicon.near(t)})
        print(clean(f"{count}\t{last}\tfinds {now} now\t{query}" + (f"\tnear: {', '.join(near)}" if near else "")))
    return 0 if rows else 2


def dict_eval(lib, lexicon):
    """How far to trust the mined pairs, measured on the library itself: the confirmed groups (aliases, glossary)
    are the answer key."""
    group_of = {w: k for k, g in enumerate(lexicon.groups()) for w in g}
    mined = lexicon.active_pairs()
    by_kind = Counter(kind for _, _, kind in mined)
    judged = [(a, b, kind) for a, b, kind in mined if a in group_of and b in group_of]
    agree = [p for p in judged if group_of[p[0]] == group_of[p[1]]]
    clash = [p for p in judged if group_of[p[0]] != group_of[p[1]]]
    cross = set()
    for g in lexicon.groups():
        for a in g:
            for b in g:
                if a < b and (bool(THAI.search(a)) != bool(THAI.search(b)) or
                              (" " not in a and spells(b.split(), a.upper())) or
                              (" " not in b and spells(a.split(), b.upper()))):
                    cross.add((a, b))
    found = {(a, b) for a, b, _ in mined}
    print(f"mined pairs in use: {len(mined)} ({', '.join(f'{k} {n}' for k, n in sorted(by_kind.items())) or 'none'})")
    if judged:
        print(f"  agree with the confirmed groups: {len(agree)}/{len(judged)} ({100 * len(agree) // len(judged)}%)")
    else:
        print("  none of them can be checked yet: no confirmed group holds both words")
    for a, b, kind in clash[:10]:
        print(clean(f"  clash: {a} ≈ {b} ({kind}) — the glossary keeps them apart; `{a} != {b}` stops it"))
    if cross:
        print(f"confirmed cross-language or abbreviation pairs the notes also state: {len(cross & found)}/{len(cross)} "
              f"({100 * len(cross & found) // len(cross)}%)")
    gaps = read_gaps(90)
    if gaps:
        answered = sum(1 for q in gaps if lib.search(q, None, lexicon, 3))
        print(f"searches that found little in the last 90 days: {len(gaps)}; finding something now: {answered}")
    return 0


def cmd_recent(args):
    """What the library learned lately: each dated section newer than --days (7), newest first."""
    as_json, args = flag(args, "--json")
    where, args = scoped(args)
    if where is False:
        return bad_in()
    days = 7
    if args[:1] == ["--days"] and len(args) == 2 and args[1].isdigit():
        days, args = int(args[1]), []
    if args:
        return fail("usage: kb recent [--in SHELF[:PATH]] [--days N]")
    lib = library()
    today = datetime.date.today()
    since = (today - datetime.timedelta(days=days)).isoformat()
    sql, extra = scope_sql(where, "note.")
    rows = lib.db.execute(
        f"select section.date, note.shelf, note.rel, section.source, section.first from section join note "
        f"on note.id = section.id where section.date between ? and ?{' and note.shelf = ?' if where else ''}{sql} "
        f"order by section.date desc, note.shelf desc, note.rel desc limit 1000",
        (since, today.isoformat(), *((where[0],) if where else ()), *extra)).fetchall()
    if as_json:
        emit_json([{"date": date, "ref": f"{shelf}:{rel}", "source": source, "first_line": first}
                   for date, shelf, rel, source, first in rows])
    for date, shelf, rel, source, first in rows if not as_json else []:
        print(clean(f"{date}\t{shelf}:{rel}\tfrom {source}\t{first[:100]}"))
    return 0 if rows else 2


def cmd_links(args):
    as_json, args = flag(args, "--json")
    name = free_text(args)
    lib = library()
    found = lib.matches(name)
    if len(found) != 1:
        return not_one(lib, name, found)
    note, g = found[0], Graph(lib)
    if as_json:
        targets = [(link, lib.resolve(link, home=note.shelf)) for link in note.links]
        emit_json({"ref": note.ref, "out": [{"link": link, "ref": t.ref if t else None} for link, t in targets],
                   "back": [n.ref for n in g.back(note, cap=100_000) or []]})
        return 0
    for link in note.links:
        target = lib.resolve(link, home=note.shelf)
        print(f"-> {target.ref if target else link + ' (not written yet)'}")
    for n in g.back(note, cap=100_000) or []:
        print(f"<- {n.ref}")
    return 0


# checking

SECRETS = [
    ("a private key", re.compile(r"-----BEGIN [A-Z ]*PRIVATE KEY-----")),
    ("an AWS access key", re.compile(r"\b(?:AKIA|ASIA)[0-9A-Z]{16}\b")),
    ("a GitHub token", re.compile(r"\b(?:gh[pousr]_[A-Za-z0-9]{36,}|github_pat_[A-Za-z0-9_]{40,})")),
    ("a Slack token", re.compile(r"\bxox[abprs]-[A-Za-z0-9-]{10,}")),
    ("a Google API key", re.compile(r"\bAIza[0-9A-Za-z_-]{35}\b")),
    ("an API key", re.compile(r"\b(?:sk|pk|rk)_(?:live|test)_[A-Za-z0-9]{16,}|\bsk-[A-Za-z0-9_-]{20,}")),
    ("a JWT", re.compile(r"\beyJ[A-Za-z0-9_-]{10,}\.eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}")),
    ("a password in a URL", re.compile(r"\b[a-z][a-z0-9+.-]*://[^\s/:@\[\]]+:[^\s/@]+@")),
    # a value after `password:` that reads like one: ASCII, six or more, with a digit or a sign — or a long word
    ("a password or key", re.compile(
        r"(?i)(?:(?<![a-z])(?:password|passwd|secret|api[_-]?key|access[_-]?token|client[_-]?secret)(?![a-z])|รหัสผ่าน)"
        r"[\"']?\s*[:=]\s*[\"']?(?:(?=[!#%&+\-./0-9=?@A-Z^_a-z~]*[0-9!#%&+/=?@^~])[!#%&+\-./0-9=?@A-Z^_a-z~]{6,}"
        r"|[A-Za-z]{16,})")),
]
DATE = re.compile(r"\d{4}-\d{2}-\d{2}")
