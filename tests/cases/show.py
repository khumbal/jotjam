"""jotjam show."""


def cases(sample):
    names = sample.refs + sample.names + ["scratchpad", "standup notes", "old cutoff rule", "shop:glossary", "general:index",
                                          "shop:projects/p1/glossary.md", "shop:nosuch", "nosuch:orders api", "orders api",
                                          "zero​width", "it's", 'say "x"', "tab\there", "ออร์เดอร์", "ตัดรอบ"]
    yield from (["show", r] for r in names)
    yield from (["show", "--json", r] for r in names)
    # --section: one, several, one twice, none it has, another script's digits, and what is no list of numbers
    some = ("orders api", "refund runbook", "scratchpad", "shop:glossary", "nosuch", "glossary")
    yield from (["show", r, "--section", s] for r in some
                for s in ("0", "1", "2,3", "1,1", "0,9", "9", "๒", "00", "3,2,1", "99999999999999999999999", "1,", ",1", "a", "",
                          "-1", "1 2", "1;2", "1,,2"))
    yield from (["show", "--json", "--section", s, r] for r in some[:3] for s in ("0", "2,3", "9"))
    # §n in the name, read as Python's int() reads it. Left out: a part that is no number (`§x`, `§1,`, `§2§3`),
    # where the Python kb stops with a ValueError and jotjam says how to ask
    yield from (["show", f"{r}§{part}"] for r in some
                for part in ("0", "2", "2,3", "", " 2", "2 ", "+2", "-2", "1_0", "9", "๓", "-0", "99999999999999999999", "1, 2"))
    yield from (["show", "--json", "orders api§2"], ["show", "orders api§1", "--section", "2"], ["show", "§2"], ["show", "§"],
                ["show", "orders", "api§2"], ["show", "orders api §2"], ["show", "--section", "2", "--json", "orders api§0"])
    # the words: none, an option it does not take, text after --
    yield from (["show"], ["show", "  "], ["show", "--json"], ["show", "--bogus", "x"], ["show", "--help"], ["show", "x", "--section"],
                ["show", "--section", "1"], ["show", "--", "--json"], ["show", "--section", "1", "--", "--section"],
                ["show", "orders", "api"], ["show", " ORDERS   API "], ["show", "orders api", "--json", "--json"])
    # what is stale is the owner's to say
    yield from ((["show", r, *more], "", {"env": {"JOTJAM_STALE_DAYS": days}})
                for r in ("cutoff", "old cutoff rule", "scratchpad", "shop:glossary") for more in ([], ["--json"])
                for days in ("0", "1", "30", "100000", "abc", ""))
