"""The dictionary: words that mean the same, where each holds, and how a question is widened by them."""

import re

from .base import LATIN, THAI, WORD
from .text import norm, phrase, stem, terms, units
from .index import STRONG, TIERS, scope_holds, scope_meet


# ("paren" needs two: brackets hold many things besides a translation)


def distance(a, b, most):
    """Edit distance, given up past `most`."""
    if abs(len(a) - len(b)) > most:
        return most + 1
    row = list(range(len(b) + 1))
    for i, ca in enumerate(a, 1):
        prev, row[0] = row[0], i
        for j, cb in enumerate(b, 1):
            prev, row[j] = row[j], min(row[j] + 1, row[j - 1] + 1, prev + (ca != cb))
        if min(row) > most:
            return most + 1
    return row[-1]


class Lexicon:
    """The library's own dictionary, in tiers.

    same: a note's title with its aliases, and each line `ราคา = price = pricing` of a note tagged glossary. Groups
    that share a word become one (the closure is walked in the index from the words asked about).
    mined: what the notes themselves say — `ตัดรอบ (cutoff)`, `SLA (service level agreement)`, `X aka Y`,
    `X ย่อมาจาก Y`, and loanwords by PyThaiNLP's table (ออร์เดอร์ → order). A pair counts once two notes say it (one
    for an acronym, `ย่อมาจาก` or the table), at a lower weight, and reaches one step only: mined pairs never chain.
    spelling: a word the library hardly has is matched to one within an edit or two (อีเมล์ → อีเมล).
    A glossary line `a != b` stops a pair, whatever else says so. Nobody has to approve anything; every pair can be
    traced to the notes that say it (`kb dict <word>`)."""

    def __init__(self, lib):
        self.lib, self.db, self.memo = lib, lib.db, {}

    def reach(self, start, common=True, avoid=(), scope=""):
        """{word: where it holds} joined to these through confirmed groups (and the common lexicon's, unless
        `common` is off), never through a group (a line) that holds a word in `avoid`. Each group holds in its own
        scope; a word reached through two holds where both do (the narrower of nested scopes), and a path through
        scopes apart (one project's glossary and another's) leads nowhere."""
        best, todo = {w: scope for w in start}, list(start)
        only = "" if common else " and id != 0"
        while todo and len(best) < 200:
            w = todo.pop()
            for g, where in self.db.execute(f"select distinct grp, scope from syn where word = ?{only}",
                                            (w,)).fetchall():
                members = [x for (x,) in self.db.execute("select word from syn where grp = ?", (g,))]
                if avoid and any(x in avoid for x in members):
                    continue
                held = scope_meet(best[w], where or "")
                if held is None:
                    continue
                for x in members:
                    if x not in best or (best[x] != held and scope_holds(held, best[x])):
                        best[x] = held
                        todo.append(x)
        return best

    def closure(self, start, common=True, avoid=()):
        return sorted(self.reach(start, common, avoid))

    def blocked(self, w):
        return {b for (b,) in self.db.execute("select b from block where a = ?", (w,))}

    def mined(self, w):
        """[(word, kind, notes, scope)] the notes pair with w and that count: said by two notes, or once in a strong
        form. A pair said on one shelf holds on that shelf; said on several, everywhere."""
        best = {}
        for b, kind, n, where in self.db.execute(
                "select b, kind, count(distinct id), group_concat(distinct scope) from pair where a = ? "
                "group by b, kind", (w,)):
            where = where if where and "," not in where else ""
            if (n >= 2 or kind in STRONG) and (b not in best or TIERS[kind] > TIERS[best[b][0]]):
                best[b] = (kind, n, where)
        return [(b, k, n, sc) for b, (k, n, sc) in sorted(best.items())]

    def common(self, word):
        """A word in over 5% of the notes says little: it is never added to a search as meaning the same."""
        us = units(word)
        return bool(us) and all(self.lib.unit_df(u) > max(50, self.lib.df_total() // 20) for u in us)

    def known(self, w):
        return any(self.db.execute(f"select 1 from {t} where {c} = ? limit 1", (w,)).fetchone()
                   for t, c in (("syn", "word"), ("pair", "a")))

    def lookup(self, word):
        """The word as the dictionary knows it (by spelling, or by its terms: retries finds retry), else ''."""
        w = phrase(word)
        if self.known(w):
            return w
        seq = terms(w)
        for t, c, f in (("syn", "word", "first"), ("pair", "a", "first")):
            for (x,) in self.db.execute(f"select distinct {c} from {t} where {f} = ?", (seq[:1] or [""])[:1]):
                if terms(x) == seq:
                    return x
        return ""

    def tokens(self, text):
        """The words of a text as the dictionary compares them: English stemmed, Thai cut by the index's own
        vocabulary (else each run whole), so a word matches only a whole word — รอบ never inside ตัดรอบ."""
        out = []
        for t in WORD.findall(norm(text).lower()):
            for part in re.split(r"([\u0e00-\u0e7f]+)", t):
                if THAI.search(part):
                    out += self.lib.thai_query(part) or self.cut(part)
                elif part.strip(".-"):
                    out += [stem(x) for x in LATIN.findall(part)]
        return out

    def split(self, query):
        """The question with each Thai run spaced into the dictionary's words (เว็บค้าง → เว็บ ค้าง), so each is
        searched as a word of its own; a run it cannot cut stays whole."""
        out = []
        for w in norm(query).split():
            out.append(re.sub(r"[\u0e00-\u0e7f]+", lambda m: " ".join(
                self.lib.thai_query(m.group(0)) or self.cut(m.group(0))), w))
        return " ".join(out)

    def cut(self, run):
        """A Thai run cut by the dictionary's own Thai words, longest first, three letters at least; what is left
        between them stays whole (ระบบล่มตอนเช้า → ระบบ|ล่ม|ตอนเช้า when ระบบ and ล่ม are known)."""
        if not hasattr(self, "thai_known"):
            thai = ("\u0e00", "\u0e80")     # words that start with a Thai letter: a range of the word indexes
            found = {w for (w,) in self.db.execute(
                "select distinct word from syn where word >= ? and word < ?", thai)} | {w for (w,) in self.db.execute(
                "select distinct a from pair where a >= ? and a < ?", thai)}
            self.thai_known = {w for w in found if " " not in w}
            self.thai_longest = max(map(len, self.thai_known), default=0)
        out, rest, i = [], "", 0
        while i < len(run):
            for j in range(min(len(run), i + self.thai_longest), i + 2, -1):
                if run[i:j] in self.thai_known:
                    out += [rest] if rest else []
                    out.append(run[i:j])
                    rest, i = "", j
                    break
            else:
                rest += run[i]
                i += 1
        return out + ([rest] if rest else [])

    def partners(self, w, qt=(), scope=""):
        """[(word, weight, kind, scope)] that mean the same as w, each with where it holds: its confirmed groups, the
        common lexicon's, then its mined pairs, less what is blocked — within `scope` (the search's `--in`)."""
        blocked = self.blocked(w)
        stop = blocked | {w}
        inside = lambda x: bool(qt) and set(terms(x)) <= set(qt)
        mine = self.reach([w], common=False, avoid=blocked, scope=scope)
        out = [(x, TIERS["same"], "same", sc) for x, sc in sorted(mine.items()) if x not in stop and not inside(x)]
        out += [(x, TIERS["common"], "common", sc) for x, sc in sorted(self.reach([w], avoid=blocked,
                                                                                 scope=scope).items())
                if x not in mine and x not in stop and not inside(x) and not self.common(x)]
        have = {x for x, *_ in out} | stop
        for x, kind, _, where in self.mined(w):
            held = scope_meet(scope, where)
            if held is not None and x not in have and not inside(x) and not self.common(x):
                out.append((x, TIERS[kind], kind, held))
                have.add(x)
        return out

    def near(self, word):
        """Words of the library within an edit (two for a longer word) of one it hardly has: อีเมล์ → อีเมล."""
        if len(word) < 4 or re.search(r"\d", word):
            return []     # an id (BUG-12, n12345) has no spelling to be near
        most = 1 if len(word) <= 6 else 2
        lo, hi, start = len(word) - most, len(word) + most, word[:2]
        found = set()
        for table, col in (("syn", "word"), ("pair", "a"), ("name", "name"), ("thai", "word")):
            found |= {w for (w,) in self.db.execute(
                f"select distinct {col} from {table} where {col} >= ? and {col} < ? and length({col}) between ? and ? "
                f"limit 3000", (start, start[:-1] + chr(ord(start[-1]) + 1), lo, hi))}
        scored = sorted((distance(word, w, most), w) for w in found if w != word)
        return [w for d, w in scored if d <= most][:3]

    def matched(self, query):
        """The dictionary's words that are whole words of the question (รอบ never inside ตัดรอบ)."""
        qt = terms(query)
        firsts = sorted(set(qt))
        rows = set()
        if firsts:
            marks = ",".join("?" * len(firsts))
            for t, c in (("syn", "word"), ("pair", "a")):
                rows |= set(self.db.execute(f"select distinct {c}, first from {t} where first in ({marks})", firsts))
        qw = self.tokens(query)
        out = []
        for w, _ in sorted(rows):
            seq = self.tokens(w)
            if seq and w not in out and any(qw[i:i + len(seq)] == seq for i in range(len(qw) - len(seq) + 1)):
                out.append(w)
        return out

    def definitions(self, query, scope=""):
        """[(word, definition, scope, note or None)] of the question's words, by the glossaries that hold in
        `scope` (all of them when the search has no `--in`): what a project, a team or the organisation means."""
        out = []
        for w in self.matched(query):
            for head, text, where, i in self.db.execute(
                    "select distinct define.word, define.text, define.scope, define.id from define join syn on "
                    "syn.grp = define.grp where syn.word = ? order by define.scope", (w,)):
                if scope_meet(scope, where or "") is not None:
                    out.append((head, text, where or "", self.lib.note(i) if i else None))
        return list(dict.fromkeys(out))

    def expand(self, query, scope=""):
        """[(a word of the query, [(word, weight, kind, scope)])]: what else a search for it looks for, and where
        each holds, each word once."""
        if (query, scope) in self.memo:
            return self.memo[(query, scope)]
        qt, out, seen = terms(query), [], set()
        for w in self.matched(query):
            others = [p for p in self.partners(w, qt, scope) if p[0] not in seen]
            seen |= {x for x, *_ in others}
            if others:
                out.append((w, others))
        # the nearest spellings the library does have, of the words as typed (not their stems)
        typed = [t for w in WORD.findall(norm(query).lower()) for t in (self.cut(w) if THAI.search(w) else [w])]
        for token in dict.fromkeys(typed):
            # a word the library hardly has (fewer than three notes), known to the dictionary or not
            if len(token) < 4 or len(self.lib.lexical(units(token), None, limit=3)) >= 3:
                continue
            others = []
            for v in self.near(token):
                if v not in seen:
                    others.append((v, TIERS["spelling"], "spelling", scope))
                    others += [(x, min(wt, 0.3), k, sc) for x, wt, k, sc in self.partners(v, (), scope)
                               if x not in seen and x != token]
            seen |= {x for x, *_ in others}
            if others:
                out.append((token, others))
        merged = {}
        for w, others in out:   # one entry a word, whichever way its partners were found
            merged.setdefault(w, []).extend(others)
        out = list(merged.items())
        self.memo[(query, scope)] = out
        return out

    def said(self, words_):
        return self.lib.ordered(self.lib.notes(i for w in words_ for (i,) in self.db.execute(
            "select id from syn where word = ?", (w,))))

    def evidence(self, a, b):
        return self.lib.ordered(self.lib.notes(i for (i,) in self.db.execute(
            "select distinct id from pair where a = ? and b = ?", (a, b))))

    def groups(self, common=False):
        """Every group of the library's own (aliases, glossaries); with `common`, the lexicon's too."""
        parent = {}

        def find(x):
            parent.setdefault(x, x)
            while parent[x] != x:
                parent[x] = parent[parent[x]]
                x = parent[x]
            return x
        last = {}
        for g, w in self.db.execute(f"select grp, word from syn{'' if common else ' where id != 0'} order by grp"):
            find(w)
            if g in last:
                parent[find(w)] = find(last[g])
            last[g] = w
        out = {}
        for w in parent:
            out.setdefault(find(w), []).append(w)
        return sorted(tuple(sorted(g)) for g in out.values() if len(g) > 1)

    def active_pairs(self):
        """{(a, b)} of every mined pair that counts, a < b, less the blocked ones."""
        out = set()
        for a, b, kind, n in self.db.execute(
                "select a, b, kind, count(distinct id) from pair where a < b group by a, b, kind"):
            if (n >= 2 or kind in STRONG) and not self.db.execute(
                    "select 1 from block where a = ? and b = ?", (a, b)).fetchone():
                out.add((a, b, kind))
        return out
