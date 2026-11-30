# Contributing

Thank you for helping. Two rules first:

- **No notes, no organisation data.** This repository holds the program and the rules of a library. Notes live on
  shelves, which are other repositories. A test makes its own notes in a temporary folder.
- **A note is never edited, moved or deleted by the program.** A change that would let `kb` rewrite what is
  already written will not be merged.

## A word for the lexicon

The easiest contribution. `library/lexicon.md` holds the words of everyday work in Thai and English, one meaning
a line: `- deploy = deployment = ดีพลอย = ขึ้นโปรด`. Add a line (or a word to a line) for what any team would say;
a word that also means something else in daily speech stays out. A test checks that no word is on two lines.

## Code

```bash
cargo build --release                       # target/release/kb
python3 -m unittest discover -s tests       # the unit tests
python3 tests/parity.py --sample --edit     # the index: every table, through rounds of edits
python3 tests/parity_cmd.py                 # every command: stdout, stderr, exit code, what it left on the shelves
```

`docs/development.md` says how the code is laid out and how it is kept honest. A change to what a command prints
needs its case in `tests/parity_cases/` or a unit test in `tests/test_kb.py`, and a line in `CHANGELOG.md`.

Commit messages say what changed and why, in plain words: `fix(kb): a map's name spelled another way recalls
nothing`.

## Reporting a problem

Say what you ran, what `kb` printed, and what you expected. `kb lint` and `kb index --rebuild` are worth a try
first. For anything that could expose a secret or let a note act as an instruction, see `SECURITY.md`.
