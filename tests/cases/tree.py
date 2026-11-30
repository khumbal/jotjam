"""jotjam tree."""

OFF = {"JOTJAM_CACHE": "off"}       # no cache: the page itself is printed
PAGES = "pages/*"               # the page a case writes beside the index
# beyond sample.scopes: a folder with one note, with Thai in its name, deep; a scope written oddly
SCOPES = ["shop:", "shop:/runbooks/", "shop:cases", "shop:systems/orders/services", "general:methods", "shop:คู่มือ",
          "shop:ระบบงานที่ยาวมาก", "shop:ระบบงานที่ยาวมาก/ระบบงานที่ยาวมาก", "shop:PROJECTS", "shop:projects/p", "shop:proj%",
          "shop:pro_ects/p1", "general:nosuch", "shop:systems:orders", "Shop", ""]
HOW = ([], ["--json"], ["--format", "text"], ["--format", "mermaid"])
DEPTHS = ["1", "2", "9"]
BAD_DEPTHS = ["0", "-1", "x", "²", "", "1.5", "00", "+1", " 1", "1 ", "٣", "１", "1e2", "0x2", "1_0"]
GOOD_DEPTHS = ["3", "8", "007", "10", "99999999999999999999999"]


def cases(sample):
    scopes = sample.scopes + SCOPES
    wheres = [[]] + [["--in", s] for s in scopes]
    yield from (["tree", *where, *how] for where in wheres for how in HOW)
    yield from (["tree", *where, "--depth", d, *how] for where in wheres for d in DEPTHS for how in HOW)
    yield from ((["tree", *where, *depth, "--format", "html"], "", OFF)
                for where in wheres for depth in [[]] + [["--depth", d] for d in DEPTHS])
    yield from ((["tree", *where, "--format", "html"], "", {}, PAGES) for where in wheres)
    yield from ((["tree", *where, "--depth", d, "--format", "html"], "", {}, PAGES)
                for where in wheres[:4] for d in DEPTHS)
    yield from (["tree", "--depth", d, *how] for d in BAD_DEPTHS + GOOD_DEPTHS for how in HOW)
    yield from (["tree", "--in", "shop", *how, "--depth", d] for d in BAD_DEPTHS + GOOD_DEPTHS for how in HOW[:2])
    # what is stale turns with JOTJAM_STALE_DAYS
    for days in ("30", "100000", "0", "x", ""):
        yield from ((["tree", *where, *how], "", {"JOTJAM_STALE_DAYS": days, **OFF})
                    for where in ([], ["--in", "shop:projects"]) for how in ([], ["--json"], ["--format", "html"]))
    yield from (["tree", "extra"], ["tree", "--format", "pdf"], ["tree", "--format"], ["tree", "--format", ""],
                ["tree", "--format", "HTML"], ["tree", "--in"], ["tree", "--in", ""], ["tree", "--jsno"], ["tree", "--help"],
                ["tree", "--", "x"], ["tree", "--"], ["tree", "--", "--json"], ["tree", "--depth"], ["tree", "--depth", "--json"],
                ["tree", "--json", "--format", "html"], ["tree", "--json", "--format", "mermaid", "--depth", "1"],
                ["tree", "--json", "--format", "svg"], ["tree", "--in", "nosuch", "--format", "bad"],
                ["tree", "--in", "nosuch", "--depth", "0"], ["tree", "--in", "shop", "--in", "general"],
                ["tree", "--in", "shop", "x"], ["tree", "--depth", "1", "--depth", "2"], ["tree", "--json", "--json"],
                ["tree", "--format", "text", "--format", "html"], ["tree", "--depth", "2", "--in", "shop", "--json"],
                ["tree", "shop"], ["tree", "--in", "shop", "--", "--depth", "1"])
