# Changelog

What changed for someone who uses `jotjam`, newest first. Versions follow [semantic versioning](https://semver.org/):
before 1.0, any version may change a command's output or the index (which rebuilds itself); this file says when.

## Unreleased

### Reading
- `jotjam recall` (and the prompt hook) brings up more of what a report names: an error code written as a number
  (`4001733`) names the notes whose header lists it in `codes`, and two or more identifiers that many notes hold
  (a host leg and an environment) name together the few notes that hold them all. One such identifier alone, or
  a number no header lists, still recalls nothing.
- **The meaning search**, off until `jotjam vectors on`: notes found by what they mean, not only by their words,
  between Thai and English too. It runs bge-m3 on this machine (downloaded once, 2.3 GB, pinned and checked) and
  keeps each note's vectors in `vectors.sqlite` beside the index. `find`, `context` and `eval` put the notes it
  finds above a floor of similarity first, then the rest of the word search; a question the library cannot answer
  finds no more than before. On a set of 72 Thai and English questions the right note came first for 59 of 64
  (37 by the words alone), and `jotjam eval` passed 70 of 72 (37). It costs about a second a command, and
  embedding runs 6–15 passages a second on 4 cores. `jotjam vectors build` embeds what changed; a search embeds a few notes by itself.
- With the meaning search off, every command answers as before.

### MCP
- The MCP tools are named as the commands, without the server's name: `context`, `find`, `show`, `related`, `recent`,
  `terms`, `dict`, `add` (were `jotjam_context` …). A client already puts the server in front (`mcp__jotjam__context`,
  `jotjam-context`), so the old names said `jotjam` twice. An agent setting or allowlist that names a tool needs the new
  name.
- New tools `pending` and `review`: the entries waiting for a review, and a verdict on one.

### Writing
- **Agents write first; another agent reviews later.** `jotjam review <shelf:path§n> --verdict
  checked|wrong|unverifiable --source S` records a verdict on an entry (a dated `<date> · from <writer>` section and
  those under it), the evidence on stdin, as one committed line of the shelf's `_reviews/reviews.jsonl`; the note
  never changes. `jotjam review --pending` lists the entries no review has spoken of, oldest first. A writer cannot
  review its own entry; a verdict lapses when its §n no longer opens the same entry.
- `context` and `show` mark each reviewed section `review="…"`; an entry reviewed `wrong` is left out of `context`
  (with its "where to read") and named in `<omitted>`.
- `jotjam add` refuses text that leaves a code fence open.
- **Removed:** `propose`, `inbox`, `accept` and `reject`. Proposals left in a shelf's `_inbox/` are not read any more
  and not deleted; a new shelf's `.gitignore` no longer lists `_inbox/`.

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
