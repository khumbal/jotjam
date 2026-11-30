"""jotjam terms."""


def cases(sample):
    yield from (["terms"], ["terms", "--common"], ["terms", "--json"], ["terms", "--common", "--json"], ["terms", "--json", "--common"])
    scopes = sample.scopes + ["shop:projects", "shop:projects/p1/rules", "shop:projects/p1/", "shop:/projects/p2", "shop:projects/p",
                              "general:methods", "shop:", "shop:concepts"]
    yield from (["terms", "--in", s, *more] for s in scopes for more in ([], ["--common"], ["--json"], ["--common", "--json"]))
    # the words: it takes none of its own
    yield from (["terms", "x"], ["terms", "--bogus"], ["terms", "--help"], ["terms", "--"], ["terms", "--in"], ["terms", "--in", "shop", "x"],
                ["terms", "--", "--in", "shop"], ["terms", "--common", "--in"], ["terms", "--in", "shop", "--in", "general"],
                ["terms", "--json", "x"])
    # no shelf registered, and no lexicon: an index of its own (in memory), never the other cases'
    none = {"JOTJAM_CACHE": "off", "JOTJAM_SHELVES": "/nonexistent/jotjam/shelves"}
    yield from ((argv, "", {"env": env}) for env in (none, {**none, "JOTJAM_LEXICON": "off"})
                for argv in (["terms"], ["terms", "--common"], ["terms", "--json"], ["terms", "--common", "--json"], ["terms", "--in", "shop"]))
