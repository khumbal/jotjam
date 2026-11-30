"""jotjam index (the tables it writes are checked by tests/check_index.py; here, what it says)."""

MASK = r"\d+\.\ds"     # how long it took


def cases(sample):
    yield from (["index", "--quick"], ["index", "--bogus"], ["index", "--quick", "x"])
