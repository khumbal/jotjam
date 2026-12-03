# Development

## The program

`jotjam` is one Rust program (`src/`, a single binary with SQLite and its full-text search built in). It began as a
Python program and was ported command by command, each checked against the Python one on the same library until
every answer and every row of the index was the same; the records of that are now the tests (below).

| module | holds |
|---|---|
| `py` | a few of Python's own habits the port keeps: what counts as blank, how a line ends, `repr`, `int` |
| `base` | the shelves' registry, a note's frontmatter and files |
| `text` | how text becomes terms: normalising, stemming, Thai pieces, glossary lines, mined pairs |
| `thai` | Thai cut into words (nlpO3 with the word lists in `library/thai/`) |
| `analyze` | one note worked out for the index, on every core |
| `index` | the SQLite index kept in step with git, `git` itself |
| `note`, `search` | a note as the index holds it; finding, ranking, resolving a name |
| `lexicon` | the dictionary: what means the same, where it holds |
| `common` | what every command shares: options, JSON, tokens, ages, safe text |
| `graph` | how notes tie to one another |
| `codes` | identifiers and codes, and whether the library says what a code means |
| `context` | `jotjam context`: passages, budget, coverage, routes, the tagged block |
| `recall` | `jotjam recall` and its prompt hook |
| `evaluate` | `jotjam eval` |
| `read` | `shelves`, `find`, `related`, `show`, `dict`, `terms`, `recent`, `links` |
| `lint` | `jotjam lint` |
| `pages` | `map`, `atlas`, `tree`, as text and HTML (`src/pages/` has the page's CSS and scripts) |
| `write` | `add`, `review`, `new`, `init` |
| `review` | the verdicts of `_reviews/reviews.jsonl`: which still hold, which entries wait for one |
| `mcp` | `jotjam mcp` (the tools are listed in `src/mcp_tools.json`) |
| `embed` | a text as a vector of its meaning: bge-m3 fetched once, pinned and checked, run on the CPU by its own forward pass over the memory-mapped weights |
| `vectors` | `jotjam vectors`: each note's passages embedded into `vectors.sqlite`, the meaning search, and how it joins the word search |
| `main` | the usage text (`src/usage.txt`), the table of commands |

```bash
cargo build --release                      # target/release/jotjam
```

`bin/jotjam` is a shell script for the Claude Code plugin: it finds the program (built here, installed by
`install.sh`, or on `PATH`) and runs it.

On a 200,000-note shelf (577 MB, 4 cores) a first index takes 34 s and a sync after a change 26 ms. A first
build writes the tables' indexes at its end and gives SQLite more memory (`JOTJAM_CACHE_MB`, 256; `JOTJAM_FTS_HASH_MB`,
64); what is left of its time is SQLite's full-text index, written on one thread.

Thai is cut into words by nlpO3 (PyThaiNLP's own cutter, in Rust) with the word lists in `library/thai/`: the
analyzer `jotjam+nlpo3`. `JOTJAM_THAI=off` indexes Thai by three-letter pieces alone (the analyzer `jotjam`). An index
keeps the analyzer it was built with until `jotjam index --rebuild`.

## Seams

For what comes later (embeddings, entities), the index keeps three seams:

1. The analyzer, by name and version, written in the index: an index from another one is never misread.
2. The `derived` table: what is drawn from a note beyond its words, by kind and version. `ref` (ticket and MR
   ids) is the first.
3. The content hash: a note whose text did not change is not worked out again, however its file was touched.

The meaning search (`src/vectors.rs`, [search.md](search.md#the-meaning-search)) is the second retriever: it keys its vectors by the
content hash, and joins the word search by order, not by adding scores (adding them was measured to lose more
than it gained).

## Tests

```bash
cargo test --release                                   # everything below, and the small functions
CARGO_PROFILE_RELEASE_LTO=false cargo test --release   # the same, built in half the time (no link-time optimisation)
cargo test --release --test program                    # jotjam as a program: what each behaviour is for
cargo test --release --test check                      # every command: about 5,000 cases against tests/golden/
cargo test --release --test check -- find -k refund    # one command, the cases that say "refund"
cargo test --release --test check_index                # the index of a sample shelf, every table, through rounds of changes
JOTJAM_MODEL_DIR=DIR cargo test --release --test embed # the embedder's vectors against sentence-transformers' own
```

Every test runs the `jotjam` binary cargo builds (or `$JOTJAM_BIN`) from outside, as a person or an agent would.

- `tests/program/` holds the tests of behaviour, each named for what it shows.
- `tests/check/` runs each command's cases (`tests/check/cases/<command>.rs`) on a sample library and compares
  stdout, stderr, the exit code and what was left on the shelves with the record in `tests/golden/`. The record
  began as what the Python program answered. When a change is meant to alter an answer, run it with `-- --record`
  and read the diff of `tests/golden/`: it is exactly what the change did. A long text is kept as its length and
  hash; `-- --full --golden DIR` keeps every text whole, to compare two builds.
- `tests/check_index.rs` does the same for the index's tables (`-- --dump DIR` writes the rows).
- Both run as on one fixed day (`JOTJAM_TODAY`) with the lexicon as it was recorded (`tests/lexicon.md`), so a new
  line in `library/lexicon.md` changes no record, and with no git config of the machine (Apple's git names a new
  branch `main` at its system level).
- A case whose notes differ only in case (`a.md`, `A.md`) is marked `.case_sensitive()`: where the temporary
  folder folds case (macOS by default) it is skipped, said so on the command's line, and its record kept.
- `tests/embed.rs` compares the vectors of `src/embed.rs` with those sentence-transformers made
  (`tests/embed_refs.json`). It needs the model (2.3 GB), so it checks them only when `JOTJAM_MODEL_DIR` names a
  folder `cargo run --release --example embed -- --fetch DIR` filled, and says when it did not; CI does not.

## Releasing

1. Move the `## Unreleased` notes of `CHANGELOG.md` under `## <version> — <date>` and set `version` in `Cargo.toml`
   (`cargo build` updates `Cargo.lock`); merge that to `main` with CI green.
2. On GitHub, publish a release with a new tag `v<version>` on `main`. `.github/workflows/release.yml` then builds
   the program for Linux (x86_64, arm64) and macOS (Apple silicon, Intel), adds each with its `.sha256` to the
   release, and puts that version's notes from `CHANGELOG.md` on it. `install.sh` and the plugin take the latest.
3. The same release publishes the crate to crates.io (`.github/workflows/crates.yml`, with the repository secret
   `CARGO_REGISTRY_TOKEN`), from the tag's own code; the tag must name the version `Cargo.toml` has. For a tag
   already released, run that workflow by hand with the tag.
