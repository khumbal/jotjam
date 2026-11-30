"""jotjam related."""


def cases(sample):
    yield from (["related", r] for r in sample.refs + sample.names)
    yield from (["related", "--json", r] for r in sample.refs[:12] + sample.names[:4])
    yield from (["related"], ["related", "--bogus", "x"])
