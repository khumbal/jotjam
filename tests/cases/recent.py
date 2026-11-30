"""jotjam recent. What it lists depends on the day it is run: the sample's sections are dated 2026-10-03 to 2026-11-29
(and one in 2031), so the long spans are what still lists them years on."""


def cases(sample):
    spans = ("0", "1", "2", "3", "7", "30", "57", "58", "59", "60", "365", "3650", "100000", "700000", "๓๖๕๐", "007")
    yield from (["recent"], ["recent", "--json"])
    yield from (["recent", "--days", d] for d in spans)
    yield from (["recent", "--json", "--days", d] for d in spans)
    scopes = sample.scopes + ["shop:notes", "shop:systems/orders/services", "general:methods", "shop:", "shop:/notes/", "shop:note",
                              "shop:no%es", "shop:n_tes"]
    yield from (["recent", "--in", s, *more] for s in scopes
                for more in ([], ["--days", "3650"], ["--days", "3650", "--json"]))
    # the words: a span that is none, a word it does not take. Left out: digits `int()` does not read (--days ²) and a
    # span that reaches before the year 1 (--days 800000), where the Python kb stops with an error of Python's own
    yield from (["recent", "--days"], ["recent", "--days", "x"], ["recent", "--days", "-1"], ["recent", "--days", "1.5"],
                ["recent", "--days", "+7"], ["recent", "--days", " 7"], ["recent", "--days", ""], ["recent", "--days", "7", "x"],
                ["recent", "x"], ["recent", "x", "--days", "7"], ["recent", "--in"], ["recent", "--in", "shop", "--in", "general"],
                ["recent", "--bogus"], ["recent", "--help"], ["recent", "--", "--days", "3650"], ["recent", "--days", "3650", "--"],
                ["recent", "--days", "3650", "--in", "shop"], ["recent", "--days", "3650", "--json", "--in", "general"],
                ["recent", "--json", "--days", "3650", "--json"], ["recent", "--days", "--json", "3650"])
