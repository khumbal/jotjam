# Changelog

What changed for someone who uses `jotjam`, newest first. Versions follow [semantic versioning](https://semver.org/):
before 1.0, any version may change a command's output or the index (which rebuilds itself); this file says when.

## Unreleased

- The MCP tools are named as the commands, without the server's name: `context`, `find`, `show`, `related`, `recent`,
  `terms`, `dict`, `add` (were `jotjam_context` …). A client already puts the server in front (`mcp__jotjam__context`,
  `jotjam-context`), so the old names said `jotjam` twice. An agent setting or allowlist that names a tool needs the new
  name.

## 0.0.1 — 2026-11-30

The first version meant for others to use.

### The program
- `jotjam` is one Rust binary (SQLite FTS5 inside). It was ported from a Python program called `kb`, answer for
  answer: every command was checked against it on the same library, and those answers are now the tests.
- A first index of 200,000 notes in 34 s (was 91 s); back in step after a change in 26 ms.
- Thai is cut into words by the program itself (nlpO3 with PyThaiNLP's word list); `JOTJAM_THAI=off` leaves that
  out.
- The names from when it was called `kb` are still read: `KB_*` settings where no `JOTJAM_*` one is set,
  `~/.config/kb/shelves` while there is no `~/.config/jotjam/shelves`, an index built under the old name. The
  index now lives in `~/.cache/jotjam` (it is a cache: it builds itself again). The MCP tools are `jotjam_*`.

### Reading
- `jotjam context` says how much of a question the answering notes hold (`<coverage>`), marks a weak answer, and
  names whom to ask (`<ask>`) when the library does not know.
- `jotjam recall --hook` brings a note to mind when a prompt names its subject, within a time limit.
- `jotjam map`, `jotjam atlas`, `jotjam tree`: one note's ties, each folder's health, the shape of a scope.
- `jotjam eval` measures the finding on questions whose answers are known.

### Writing
- `jotjam add` appends one dated, sourced section and commits it; `--from DIR` writes many notes in one commit; a
  new note may open with a frontmatter header.
- A secret is refused; a code nothing defines is refused until a glossary says what it is (the codes of any work,
  `UTF-8`, `SHA-256`, `E2E`, are in the shipped lexicon).

### For agents
- A Claude Code plugin: the MCP server, the recall hook, a skill, a read-only `librarian` subagent.
- `jotjam mcp`: `jotjam_context`, `jotjam_find`, `jotjam_show`, `jotjam_related`, `jotjam_recent`, `jotjam_terms`, `jotjam_dict`, `jotjam_add`.
