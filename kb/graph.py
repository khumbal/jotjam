"""How notes tie to one another: links, replacements, shared sources and neighbours, similar text."""

import math
from collections import Counter

from .base import LINK, as_list
from .index import quoted
from .common import is_reference


class Graph:
    """How notes relate, read from the index around the notes asked about: links out and back, superseded_by,
    sources two notes both cite, ticket ids two notes both mention, notes linked through the same note."""

    def __init__(self, lib):
        self.lib, self.outs, self.backs = lib, {}, {}

    def out(self, n):
        if n.id not in self.outs:
            seen = []
            for link in n.links:
                t = self.lib.resolve(link, home=n.shelf)
                if t and t != n and t not in seen:
                    seen.append(t)
            self.outs[n.id] = seen
        return self.outs[n.id]

    def back(self, n, cap=2000):
        """The notes that link to n; None when more than `cap` might (a hub, not worth walking for a weak tie)."""
        if n.id not in self.backs:
            keys = sorted(n.names | {n.relkey})
            rows = self.lib.db.execute(
                f"select distinct src from link where key in ({','.join('?' * len(keys))}) and shelf in ('', ?) "
                f"limit ?", (*keys, n.shelf, cap + 1)).fetchall()
            if len(rows) > cap:
                return None
            found = [m for m in self.lib.notes(i for (i,) in rows) if m != n and n in self.out(m)]
            self.backs[n.id] = self.lib.ordered(found)
        return self.backs[n.id]

    def successor(self, n):
        for value in as_list(n.meta.get("superseded_by")):
            for name in LINK.findall(str(value)) or [str(value)]:
                t = self.lib.resolve(name.strip(), home=n.shelf)
                if t and t != n:
                    return t
        return None

    def related(self, n, similar=0):
        """[(note, weight, why)], strongest first. A link is strong; a link through a hub (a moc, or a note many
        link to) is weak; `similar` adds that many notes whose text is nearest, linked or not."""
        weight, why = Counter(), {}

        def add(m, w, reason):
            if m != n and (not is_reference(m) or reason.startswith("replace")):
                weight[m] += w
                why.setdefault(m, []).append(reason)
        succ = self.successor(n)
        if succ:
            add(succ, 2.0, "replaces it")
        backs = self.back(n) or []
        older = [m for m in backs if self.successor(m) == n]
        for m in older:
            add(m, 1.5, "replaced by it")
        for m in self.out(n):
            if m != succ:
                add(m, 1.0, "linked from it")
        for m in backs:
            if m not in older:
                add(m, 0.8, "links to it")
        direct = set(self.out(n)) | set(backs)
        db = self.lib.db
        for src in sorted(n.sources):
            for m in self.lib.notes(i for (i,) in db.execute("select id from source where src = ? limit 50", (src,))):
                add(m, 0.6, f"also cites {src}")
        mine = [v for (v,) in db.execute("select value from derived where id = ? and kind = 'ref'", (n.id,))]
        for ref in mine:
            ids = [i for (i,) in db.execute("select id from derived where kind = 'ref' and value = ? limit 51", (ref,))]
            if len(ids) <= 50:
                for m in self.lib.notes(ids):
                    add(m, 0.5, f"also mentions {ref}")
        for hub in self.out(n) + backs:
            if "moc" in hub.tags:
                continue
            hub_back = self.back(hub, cap=50)
            if hub_back is None:
                continue
            fan = hub_back + self.out(hub)
            if len(fan) > 50:
                continue
            for m in fan:
                if m not in direct:
                    add(m, 0.3 / math.log2(2 + len(fan)), f"via [[{hub.title}]]")
        if similar and n.top:
            common = max(50, self.lib.df_total() // 20)    # a term in over 5% of notes says little of likeness
            rare = sorted((t for t in n.top.split() if 1 < self.lib.df(t) <= common), key=self.lib.df)[:6]
            hits = self.lib.fts(" OR ".join(quoted(t) for t in rare), None, similar + 1) if rare else []
            near = [(sc, m) for sc, m in ((sc, self.lib.note(i)) for i, sc in hits) if m and m != n][:similar]
            for sc, m in near:
                add(m, 0.5 * sc / near[0][0], "similar text")
        return sorted(((m, w, why[m]) for m, w in weight.items() if w >= 0.01), key=lambda x: (-x[1], x[0].ref))


def summary(reasons):
    return "; ".join(dict.fromkeys(reasons))[:160]
