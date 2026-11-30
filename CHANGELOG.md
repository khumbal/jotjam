# Changelog

What changed for someone who uses `kb`, newest first. Versions follow [semantic versioning](https://semver.org/):
until 1.0, a minor version may change a command's output or the index (which rebuilds itself).

## Unreleased

The first version meant for others to use.

### The program
- `kb` is one Rust binary (SQLite FTS5 inside). It replaces the Python program it was ported from, answer for
  answer: each command was checked against it on the same library.
- A first index of 200,000 notes in 34 s (was 91 s); back in step after a change in 26 ms.
- Thai is cut into words without Python (nlpO3 with PyThaiNLP's word list).

### Reading
- `kb context` says how much of a question the answering notes hold (`<coverage>`), marks a weak answer, and
  names whom to ask (`<ask>`) when the library does not know.
- `kb recall --hook` brings a note to mind when a prompt names its subject, within a time limit.
- `kb map`, `kb atlas`, `kb tree`: one note's ties, each folder's health, the shape of a scope.
- `kb eval` measures the finding on questions whose answers are known.

### Writing
- `kb add` appends one dated, sourced section and commits it; `--from DIR` writes many notes in one commit; a
  new note may open with a frontmatter header.
- A secret is refused; a code nothing defines is refused until a glossary says what it is (the codes of any work,
  `UTF-8`, `SHA-256`, `E2E`, are in the shipped lexicon).

### For agents
- A Claude Code plugin: the MCP server, the recall hook, a skill, a read-only `librarian` subagent.
- `kb mcp`: `kb_context`, `kb_find`, `kb_show`, `kb_related`, `kb_recent`, `kb_terms`, `kb_dict`, `kb_add`.
