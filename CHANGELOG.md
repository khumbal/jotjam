# Changelog

What changed for someone who uses `jotjam`, newest first. Versions follow [semantic versioning](https://semver.org/):
before 1.0, any version may change a command's output or the index (which rebuilds itself); this file says when.

## Unreleased

### Reading
- **Filler is no longer cut out of the middle of a Thai word:** a Thai run nothing cuts into words used to lose
  the filler words inside it, which left pieces no note could hold (`ันตี` of การันตี); `context`'s coverage now
  names the run whole. Which answers are weak did not change on the 265 questions measured.
- **A word found by meaning but written nowhere is named:** when the meaning search finds the answering notes,
  `context` still says which of the question's words none of them writes (`Found by meaning; no note here writes:
  tmux.`; `coverage.unsaid` in `--json`), when they write at least half of the question. It is a lead for the next
  search, not a verdict: the answer is not marked weak. The agent guidance (AGENTS.md, the skill, the MCP guide) now
  says a search is not one shot: search a missing subject word alone, or ask again in other words.
- **A Thai compound is one subject:** in `context`'s coverage, a compound on ค่า, ใบ, ผู้, นัก or ช่าง (ค่าขนส่ง,
  ผู้เยาว์) counts as one word, held where a note writes it, a word meaning the same (ค่าจัดส่ง), or the word after
  the head when that is more than one short syllable (มัดจำ for ค่ามัดจำ; never ส่ง for ค่าส่ง); one cut whole is held
  also by the head written with the start of what follows (ผู้ใช้ for ผู้ใช้งาน). A compound no note
  shown holds makes the answer weak however many of the other words the notes have, and is named as missing.
- **A request is not weak for how it is asked:** `context` no longer counts the frame of a question or request at
  its start or end (`อธิบายขั้นตอน…`, `ช่วยสรุปเรื่อง…ให้หน่อย`, `…คืออะไร`, `กี่โมง`, `explain …`) as words the
  notes must hold, so a command whose subject the notes do hold is no longer marked weak. An `--also` angle is
  judged by the same words when it decides whether its top note is a confident seed.
- **Deep Thai retrieval (multi-query `context` & Thai tokenization/OOD hardening):**
  - `jotjam context` accepts up to 4 extra query angles (`--also "<query>"` on CLI, `queries: [...]` on MCP `context`),
    fusing results via Reciprocal Rank Fusion, guaranteeing seed slots for each sub-topic, merging per-section vector
    similarities, and deduplicating into one token budget.
  - Added everyday Thai fallback word-cutting (`everyday_thai`) for unknown runs, expanded colloquial and formal Thai
    stopwords (`STOP_TH`) plus 58 Thai synonym groups in `library/lexicon.md`, made `all_below` weak gating monotonic
    for notes with stored questions, and protected rich natural-language queries with strong lexical + semantic agreement
    from false `unsure()` weak flags.
- **The questions a note answers:** lines `- question → answer` under `### ตอบคำถาม` (or `### Questions
  answered`) are embedded each as a passage of its own, so a question finds the note by the question it was
  written to answer. In a context, notes that list their questions and hold none near the one asked, with text
  only somewhat near, are marked weak (never a note that holds a field, constant or ticket the question writes).
  Notes without such a list read as before. `jotjam add` hints, without refusing, when a note has no such list.
- **Learning from use:** a context that found notes and said the library may not answer is kept with the gaps,
  and a section read with `show` after a context in a `jotjam mcp` session is kept as the question that note
  answered (`used.tsv`, on this machine); `jotjam dict --gaps` lists both.
- **Typed knowledge graph & code-entity impact (index version 5):**
  - Frontmatter relation keys (`depends_on`, `calls`, `governed_by`, `constrained_by`, `backed_by`, `evidence`,
    `affects`, `implements`, `supersedes`, `superseded_by`, `conflicts_with`, `relates_to`) and inline
    `predicate:: [[target]]` links are indexed in an `edge` table with section numbers; code files and symbols from
    `sources`, `fix_in`, and `Where to read` / `อ่านที่ไหน` are indexed in `derived`.
  - New graph & curation commands: `jotjam path <from> <to>`, `jotjam impact [<note> | --file <path> | --symbol <sym>]`,
    `jotjam chain <note>` (transitive `superseded_by` resolution), `jotjam graph [--in ...] [--tag ...] [--rel ...]`,
    `jotjam suggest-links [--in ...]`, and `jotjam curate [--in ...]` (structural audit: near-duplicates, missing
    `อ่านที่ไหน`, malformed frontmatter quotes, orphans, missing bilingual aliases, and untyped-only notes).
  - `jotjam context` surfaces `<relations>` for typed links between chosen notes, uses 1-step Personalized PageRank
    when typed links are present, resolves direct code-file mentions and transitive replacements, slightly favours the
    newest dated entry in multi-entry notes, and marks partial lexical overlap (a coverage share under 1, also when
    the part lacking is too short to name under `missing`) weak when meaning search is active and returned zero
    semantic hits.
  - File-aware recall: `jotjam recall --files <path,...>` and `jotjam recall --hook-tool` (`PostToolUse`/`PreToolUse`)
    surface decisions and cases referencing files being read or edited, once per note per session.
- With the meaning search on, a note whose current text has no vectors yet (written since, or a build cut short)
  keeps the place the word search gave it in `find` and `context`, in place of falling below every note found by
  meaning and out of the context: a store half built no longer finds less than no store at all.
- `jotjam context` shows each answering note's best passage before any note's second: one long note no longer
  leaves the other answers with nothing shown.
- `jotjam recall` (and the prompt hook) brings up more of what a report names: an error code written as a number
  (`4001733`) names the notes whose header lists it in `codes`, and two or more identifiers that many notes hold
  (a host leg and an environment) name together the few notes that hold them all. One such identifier alone, or
  a number no header lists, still recalls nothing.
- **The meaning search**, off until `jotjam vectors on`: notes found by what they mean, not only by their words,
  between Thai and English too. It runs bge-m3 on this machine (downloaded once, 2.3 GB, pinned and checked) and
  keeps each note's vectors in `vectors.sqlite` beside the index. `find`, `context` and `eval` put the notes it
  finds above a floor of similarity first, then the rest of the word search (with a bounded lexical-agreement
  tie-breaker); a question the library cannot answer
  finds no more than before. On a set of 72 Thai and English questions the right note came first for 59 of 64
  (37 by the words alone), and `jotjam eval` passed 70 of 72 (37). It costs about a second cold or ~150 ms warm
  inside `jotjam mcp`, and
  embedding runs 6–15 passages a second on 4 cores. `jotjam vectors build` embeds what changed; a search embeds a few notes by itself.
- With the meaning search off, every command answers as before.

### MCP
- **Warm in-process MCP server:** `jotjam mcp` keeps one warm `Library`, packed vector cache, and loaded embedding
  model across the session, syncing incrementally with git and invalidating caches automatically via SQLite
  `PRAGMA data_version` when another process modifies the index.
- Added tools `shelves`, `links`, `map`, `tree`, `atlas`, `path`, `impact`, `chain`, `graph`, `suggest_links`, `curate`;
  `context` now accepts `format: "xml" | "md" | "json"`; added read-only MCP resources `jotjam://shelves`,
  `jotjam://atlas`, and `jotjam://recent`.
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
- `jotjam add` accepts typed relation frontmatter keys (`depends_on`, `calls`, `governed_by`, `constrained_by`,
  `backed_by`, `evidence`, `affects`, `implements`, `supersedes`, `conflicts_with`, `relates_to`; `superseded_by` and
  `as_of` stay owner-only) on new notes, and emits non-blocking quality hints on stderr when a similar note already
  exists, a substantial new note has no `[[links]]`, or code is cited without a `Where to read` / `อ่านที่ไหน` section.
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
