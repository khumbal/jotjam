"""jotjam atlas."""

OFF = {"JOTJAM_CACHE": "off"}       # no cache: the page itself is printed
PAGES = "pages/*"               # the page a case writes beside the index
# beyond sample.scopes: a folder with one note, with none weak, with Thai in its name, deep; a scope written oddly
SCOPES = ["shop:", "shop:/runbooks/", "shop:cases", "shop:teams", "shop:concepts", "shop:systems/orders/services",
          "shop:systems/payments", "general:methods", "shop:คู่มือ", "shop:ระบบงานที่ยาวมาก", "shop:ระบบงานที่ยาวมาก/ระบบงานที่ยาวมาก",
          "shop:PROJECTS", "shop:projects/p", "shop:proj%", "shop:pro_ects", "shop:projects/p1/rules", "general:nosuch",
          "shop:systems:orders", "Shop", ""]
HOW = ([], ["--json"], ["--format", "text"])


def cases(sample):
    scopes = sample.scopes + SCOPES
    yield from (["atlas", *how] for how in HOW)
    yield from (["atlas", "--in", s, *how] for s in scopes for how in HOW)
    yield ["atlas", "--format", "html"], "", OFF
    yield from ((["atlas", "--in", s, "--format", "html"], "", OFF) for s in scopes)
    yield ["atlas", "--format", "html"], "", {}, PAGES
    yield from ((["atlas", "--in", s, "--format", "html"], "", {}, PAGES) for s in scopes)
    # what is stale turns with JOTJAM_STALE_DAYS
    for days in ("30", "1", "100", "100000", "0", "x", "", "-5"):
        yield from ((["atlas", *where, *how], "", {"JOTJAM_STALE_DAYS": days, **OFF})
                    for where in ([], ["--in", "shop"], ["--in", "general"], ["--in", "shop:projects"])
                    for how in ([], ["--json"], ["--format", "html"]))
    yield from (["atlas", "x"], ["atlas", "--format", "mermaid"], ["atlas", "--format"], ["atlas", "--format", ""],
                ["atlas", "--format", "HTML"], ["atlas", "--in"], ["atlas", "--in", ""], ["atlas", "--jsno"],
                ["atlas", "--help"], ["atlas", "--", "x"], ["atlas", "--"], ["atlas", "--", "--json"],
                ["atlas", "--json", "--format", "html"], ["atlas", "--json", "--format", "svg"],
                ["atlas", "--in", "nosuch", "--format", "bad"], ["atlas", "--in", "nosuch", "x"],
                ["atlas", "--in", "shop", "--in", "general"], ["atlas", "--in", "shop", "x"],
                ["atlas", "--depth", "1"], ["atlas", "--json", "--json"], ["atlas", "--format", "text", "--format", "html"],
                ["atlas", "--format", "html", "--in", "shop", "--json"], ["atlas", "shop"])
