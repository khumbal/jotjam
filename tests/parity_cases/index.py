"""kb index (the tables it writes are compared by tests/parity.py; here, what it says)."""

MASK = r"\d+\.\ds"     # how long it took


def cases(sample):
    yield from (["index", "--quick"], ["index", "--bogus"], ["index", "--quick", "x"])
