"""jotjam find."""


def cases(sample):
    yield from (["find", q] for q in sample.finds)
    yield from (["find", "--json", q] for q in sample.finds[:25])
    yield from (["find", "--in", s, q] for s in sample.scopes for q in ("BOM", "cutoff", "retry", "อีเมล", "refund"))
    yield from (["find"], ["find", "--jsno", "x"], ["find", "--", "--json"], ["find", "--help"], ["find", "--in"],
                ["find", "--json"], ["find", "  "], ["find", "--in", "shop", "--json", "--", "-x"])
