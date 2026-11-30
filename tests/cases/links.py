"""jotjam links."""


def cases(sample):
    names = sample.refs + sample.names + ["scratchpad", "standup notes", "shop:glossary", "general:index", "shop:nosuch",
                                          "nosuch:orders api", "orders api", "it's", "ตัดรอบ", "payment api", "P1 loyalty"]
    yield from (["links", r] for r in names)
    yield from (["links", "--json", r] for r in names)
    yield from (["links"], ["links", "--json"], ["links", "  "], ["links", "--bogus", "x"], ["links", "--help"], ["links", "--", "--json"],
                ["links", "scratchpad", "--json"], ["links", "orders", "api"], ["links", " ORDERS   API "],
                ["links", "--json", "--", "orders api"], ["links", "orders api§1"])
