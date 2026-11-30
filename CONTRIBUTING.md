# Contributing

Thank you for helping. Two rules first:

- **No notes, no organisation data.** This repository holds the program and the rules of a library. Notes live on
  shelves, which are other repositories. A test makes its own notes in a temporary folder.
- **A note is never edited, moved or deleted by the program.** A change that would let `jotjam` rewrite what is
  already written will not be merged.

## A word for the lexicon

The easiest contribution. `library/lexicon.md` holds the words of everyday work in Thai and English, one meaning
a line: `- deploy = deployment = ดีพลอย = ขึ้นโปรด`. Add a line (or a word to a line) for what any team would say;
a word that also means something else in daily speech stays out. A test checks that no word is on two lines.
The recorded tests use their own copy of the lexicon, so a new line changes none of them.

## Code

```bash
cargo build --release                       # target/release/jotjam
python3 tests/check_index.py                # the index: every table, through rounds of changes
python3 tests/check.py                      # every command: stdout, stderr, exit code, what it left on the shelves
python3 -m unittest discover -s tests       # jotjam as a program
cargo test --release                        # small functions
```

`docs/development.md` says how the code is laid out and how it is kept honest. A change to what a command prints
needs its case in `tests/cases/` (then `python3 tests/check.py --record`, and the diff of `tests/golden/` in the
pull request shows what changed) or a test in `tests/test_jotjam.py`, and a line in `CHANGELOG.md`.

Commit messages say what changed and why, in plain words: `fix(jotjam): a map's name spelled another way recalls
nothing`.

## Reporting a problem

Say what you ran, what `jotjam` printed, and what you expected. `jotjam lint` and `jotjam index --rebuild` are worth a try
first. For anything that could expose a secret or let a note act as an instruction, see `SECURITY.md`.
