"""jotjam map."""

OFF = {"JOTJAM_CACHE": "off"}       # no cache: the page itself is printed
PAGES = "pages/*"               # the page a case writes beside the index
# beyond sample.names: every kind of branch, a note nothing is tied to, a title that tries to break a mermaid block
# or a page, Thai and a space in a path
NAMED = ["old cutoff rule", "order cutoff", "deploy runbook", "payment api", "P1 loyalty", "csv export", "points per order",
         "writing an email", "platform team", "orders", "deep", "shop:คู่มือ/คืนเงิน ลูกค้า (ฉบับ 2)", "shop:glossary",
         "shop:index", "general:index", "general:glossary", "shop:projects/p1/glossary", "BUG-250", "bug-240",
         "settlement file rejected", "  orders api  ", "shop:nosuch", "nosuch:orders api", "ค", "[[orders api]]"]


def cases(sample):
    names = sample.refs + sample.names + NAMED
    yield from (["map", n] for n in names)
    yield from (["map", "--json", n] for n in names)
    yield from (["map", "--format", f, n] for f in ("text", "mermaid") for n in names)
    yield from ((["map", "--format", "html", n], "", OFF) for n in names)
    yield from ((["map", "--format", "html", r], "", {}, PAGES) for r in sample.refs)
    yield from ((["map", "--format", "html", n], "", {}, PAGES) for n in sample.names[:4] + NAMED[-6:])
    # what is stale turns with JOTJAM_STALE_DAYS
    for days in ("30", "1", "100000", "0", "x", "", "-5"):
        yield from ((["map", *how, n], "", {"JOTJAM_STALE_DAYS": days, **OFF})
                    for how in ([], ["--json"], ["--format", "html"]) for n in ("orders api", "old cutoff rule"))
    yield from (["map"], ["map", "  "], ["map", "--json"], ["map", "--format", "html"], ["map", "--format", "svg", "orders api"],
                ["map", "--format"], ["map", "orders api", "--format"], ["map", "--format", "", "orders api"],
                ["map", "--format", "HTML", "orders api"], ["map", "--format", "text ", "orders api"],
                ["map", "--jsno", "x"], ["map", "--", "--json"], ["map", "--help"], ["map", "--in", "shop", "orders api"],
                ["map", "--format", "text", "--format", "html", "orders api"], ["map", "--depth", "1", "orders api"],
                ["map", "--json", "--format", "html", "orders api"], ["map", "--json", "--format", "mermaid", "orders api"],
                ["map", "--json", "--format", "svg", "orders api"], ["map", "orders", "api"], ["map", "--", "orders api"],
                ["map", "orders api", "--json"], ["map", "--format", "mermaid", "--", "--json"],
                ["map", "orders api", "--", "--format", "html"], ["map", "--json", "--json", "cutoff"])
