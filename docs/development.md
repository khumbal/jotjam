# Development

## The program

`bin/kb` only finds the `kb/` package and runs `kb.cli.run()`. The modules stand on one another in this order: a
module imports only from the ones above it, so there is no cycle, and Python keeps each one's bytecode
(a command starts about a quarter faster than when the program was one file).

| module | holds |
|---|---|
| `base` | constants, the shelves' registry, a note's frontmatter and files |
| `text` | how text becomes terms: normalising, stemming, Thai, mined pairs, a note's analysis |
| `index` | the SQLite index kept in step with git, the search over it, `git` itself |
| `lexicon` | the dictionary: what means the same, where it holds |
| `common` | what every command shares: options, JSON, tokens, ages, safe text |
| `graph` | how notes tie to one another |
| `codes` | identifiers and codes, and whether the library says what a code means |
| `context` | `kb context`: passages, budget, coverage, routes, the tagged block |
| `recall` | `kb recall` and its prompt hook |
| `evaluate` | `kb eval` |
| `read` | `shelves`, `index`, `find`, `related`, `show`, `dict`, `terms`, `recent`, `links` |
| `lint` | `kb lint` |
| `pages` | `map`, `atlas`, `tree`, as text and HTML |
| `write` | `add`, `new`, `init`, `propose`, `accept`, `reject` |
| `mcp` | `kb mcp` |
| `cli` | the usage text, the table of commands, `main` |

`import kb` gives every name as `kb.<name>`. `python -m kb …` runs it too.

## The Rust kb (being ported)

`kb` is being written again in Rust for speed on big libraries. The port goes a part at a time, and the two
programs keep **one index**: the Rust kb writes the very tables and rows the Python kb writes (`tests/parity.py`
builds an index with each and compares every table, then again after rounds of edits, adds, deletes and
commits), so either can keep the index in step and the other read it.

```bash
cargo build --release                      # target/release/kb
target/release/kb index                    # the same index, built by Rust
python3 tests/parity.py --sample --edit    # do the two agree? (KB_SHELVES=… for your own shelves, read only)
```

| ported | on a 200k-note shelf (577 MB), 4 cores |
|---|---|
| `kb index` (all three forms): frontmatter, terms, Thai pieces, glossaries, mined pairs, ticket ids, git sync | first build 91 s → 34 s; in step after a change 70 ms → 26 ms |

Thai is cut into words without Python too: `KB_THAI=words` makes a Rust-built index use nlpO3 (PyThaiNLP's own
cutter, in Rust) with the word lists in `library/thai/`; on the test shelves it writes the same words, pairs and
terms as PyThaiNLP does. It is its own analyzer (`kb+nlpo3`): the Rust kb does not write an index PyThaiNLP built. A first build in Rust writes the tables' indexes at the end
and gives SQLite more memory (`KB_CACHE_MB`, 256; `KB_FTS_HASH_MB`, 64); what is left of its time is SQLite's
full-text index, written on one thread.

## Extension points

For what comes later (embeddings, entities), the index has four seams (`ANALYZERS` in `kb/text.py`, the rest in `kb/index.py`):

1. `ANALYZERS`: how text becomes terms, by name and version. An index from another one is rebuilt, never misread.
2. `ENRICHERS`: what is drawn from a note beyond its words, kept by kind and version in the `derived` table.
   `ref` (ticket and MR ids) is the first.
3. The content hash: a note whose text did not change is not worked out again, however its file was touched.
4. `RETRIEVERS`: each ranks on its own; with more than one, their lists are fused by rank (reciprocal rank
   fusion), so a semantic retriever can be added beside the text one without retuning it.

## Tests

```bash
cargo build --release                                       # the kb the tests run: target/release/kb
python3 -m unittest discover -s tests                       # kb as a program, on throwaway shelves
KB_BIN=$PWD/bin/kb python3 -m unittest discover -s tests    # the same tests, put to another kb (the Python one)
cargo test --release                                        # the small pure functions: src/unit_tests.rs
```

`tests/test_kb.py` imports nothing of the program: each test runs the binary (`$KB_BIN`, else
`target/release/kb`) and reads what it prints, how it exits, and what it leaves on the shelves and in the index
(`$KB_CACHE/index.sqlite`). What a test needs from the world it makes for real: a terminal of its own with the
nonce typed back, a commit hook that refuses, a `git` first on `PATH` that does not answer, a lock held on the
index, an index row changed beside the kb. A function too small to show in a command's output (how frontmatter,
identifiers, Thai typing, stems are read) has its test in `src/unit_tests.rs`. The two tests of Thai cut into
words (`KB_THAI=words`) need a kb that cuts them: the Rust kb does itself, the Python kb with PyThaiNLP installed.
