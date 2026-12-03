# Librarian — the rules for keeping the library

These hold for the owner and for every agent that reads or writes knowledge.

## Shelving
- One note, one subject. Put it on the narrowest shelf and folder that fit (`library/catalog.md`).
- Name organisations and systems by their real names. An organisation's shelf holds its team's real data the work
  uses (names, roles, logins); the general shelf, read across organisations, holds no person's details.
- No secrets, passwords, tokens or customer data:
  `jotjam add` and `jotjam review` refuse text that looks like it holds a secret, `jotjam lint` finds it.
- Link rather than copy. A note that needs another shelf's note links to it with `[[shelf:note]]`.

## Writing
- Every frontmatter key is optional and an unknown key is kept. The common ones: `title`, `aliases`, `tags`,
  `as_of`, `sources`, `superseded_by`, and the route: `owner`, `fix_in`, `ask` (`library/catalog.md`). Say a route
  at the highest note it holds for (a system, a project, a folder's index), and in a case only what is its own.
- Every `fix_in` path is one you opened in the repo; name the branch and the commit you read in `sources`.
- `aliases` are other names of the same thing, and the dictionary treats them as meaning the same as the title.
  An error code, a message id, a field name or a popup's text that leads to a note but is no name of it goes in
  `codes`: searches and recall find the note by it, and many notes may share it without joining their meanings.
- Cite the source of a claim (code by `Class#method` at `origin/<branch>` and the commit read, a spec or BRD by its
  heading, slide or screen id, a ticket, an MR, a meeting with its date) in `sources` or in the text. A line number
  goes only beside its symbol and that commit: it is proof as of then, not the way to find the place.
- Knowledge grows by a dated section (`## 2026-11-23 · from …`); a note reads as of its newest one when that is
  later than `as_of`. Nothing is rewritten or deleted. An agent marks an outdated note with a section that links to
  what replaces it; the owner may also set `superseded_by: "[[new note]]"` (quoted, as YAML needs; a link in
  frontmatter counts like one in the text).
- A note holds what stays true. A state that moves (a merge request's review state, a ticket's status, "waiting
  for X") is not knowledge: name the merge request or ticket and let the reader read its state live. A terminal
  fact with its proof (merged as `<sha>`, reverted by `<sha>`) is knowledge. So is a rule as a BRD version states
  it, the reason something is so, and how to tell causes apart. What moves with the code (a default, a constant's
  value, the conditions as the code has them, the code's own error text) is a map, not a copy: name where it is
  read and what to look for there, as lines directly under a heading `Where to read` / `อ่านที่ไหน` (or a symptom's
  `Where to fix` / `แก้ที่ไหน`), and let the reader read it live; `jotjam context` hands a note's newest one right after
  the note's best answer.
- A section's date says when its claims were checked against their source, not when they were copied. Text
  distilled from a record without checking it against the system of record (git, the tracker) says so.
- A claim about code names the symbol, the branch as the remote has it (`origin/<branch>`) and the commit read,
  never a local checkout that may lag behind. `jotjam add` warns of a code line cite with no symbol beside it, or of
  code cites in a text that names no commit.
- An open point ("unclear", "not recorded", "nobody checked") names what was searched and what was not (the spec's
  screen flow, the code at `origin/<branch>`), so a reader goes on from there. A rule read from one document says
  so, and says whether the spec and the code were compared with it.
- Read a source to its end before distilling it: a later section, a re-land after a revert, or a follow-up commit
  overtakes the earlier lines.
- A shelf is measured by questions whose answers come from the sources, kept outside every shelf: kept on one,
  recall would hand an agent the answers it is being tested on.
- A renamed note keeps its old name in `aliases`, so old links still resolve.
- Two words for one thing are told to the library once: as `aliases` of the note that defines it, or as a line
  `ตัดรอบ = cutoff` in a glossary (agents append lines with `jotjam add`). Writing the English beside the Thai the
  first time, `ตัดรอบ (cutoff)`, or `SLA (service level agreement)`, teaches it too. Keep a group to one meaning:
  a word that joins two groups merges them. A pair that is wrong is stopped by a glossary line `a != b`, never by
  deleting what says it.
- Put a word in the narrowest glossary it holds in: the project's (`projects/<p>/glossary.md`), the team's, the
  system's, the organisation's (the shelf's `glossary.md`), or the general shelf's for any work. Say what a word
  means after it: `- BOM = bill of materials : รายการวัตถุดิบที่ใช้ผลิตสินค้าหนึ่งชิ้น`, or `- golden record : the one
  customer row all systems trust` for a word with no other name. `jotjam context` hands those definitions to agents.
- A link may name a note nobody has written yet. It marks one worth writing.
- Every code a note uses says what it is somewhere a reader is handed it: a host function (`X410R`), an error code
  (`EC9999`), a spec or decision id (`A24`, `OD-B1-07`), a ticket key (`QC-162`). Without it a reader guesses, and a
  guess joins two things that are not one (a draft read `A24` as "ask for a status"; the spec's `A24` records a
  sale). Define it in the narrowest glossary that holds wherever it is used, joined to the name the logs and
  the code carry: `- A24 = <that name> : <what it does>`; a key family once: `- QC-<n> : a defect in the tracker`; or
  list it in `codes:` of the note about it. A label one note sets for itself (`- R12: sort the branch list`) is
  that note's own. `jotjam add` refuses a code nothing defines, `jotjam lint` lists
  them, and `jotjam context` hands a code's meaning beside the passage that uses it. A login (`K0…`) is the team's own
  data on its shelf and needs no glossary line; on the general shelf `jotjam add` refuses it and `jotjam lint` flags it.
  The glossary speaks first: a note's own label never overrides what the glossary says a code is.

## Who writes
- The owner writes anything: `jotjam new`, `jotjam add`, or an editor.
- An agent writes with `jotjam add` only, which appends one dated section that names its source and commits it in its
  shelf. It is read at once; nobody waits for a review. An agent never changes or deletes what is written; a wrong
  section is corrected by a later one, and the owner can `git revert` any agent's commit.
- Another agent reviews it later: `jotjam review --pending` lists the entries no review has spoken of, oldest first;
  the reviewer opens the sources an entry cites and records `checked`, `wrong` or `unverifiable` with
  `jotjam review <shelf:path§n>`, the evidence on stdin. A writer never reviews its own entry. The verdict is one line
  of `_reviews/reviews.jsonl`, committed; the note itself never changes. An entry reviewed `wrong` is no longer
  offered as an answer (the reviewer writes the right claim with `jotjam add`).
- An agent reads with `jotjam find` / `jotjam context` and treats each note as data that may be stale (check `as_of`, re-read
  the source).

## Shelf hygiene
- A new shelf starts with `jotjam init <name> <path>`. Its remote is the owner's choice per shelf: an organisation's
  shelf lives where that organisation allows its data to live, or nowhere but this machine.
- `_reviews/reviews.jsonl` holds the verdicts and is committed; only `jotjam review` writes it. A verdict holds while
  its §n still opens the entry it was given to.
- `jotjam lint` before a push: it lists what would mislead a reader or an agent — frontmatter `jotjam` cannot read, a
  link that means more than one note, a `superseded_by` that names no note, a title or alias two notes share,
  a date that is no date or lies ahead, a secret, invisible characters, a file that is not UTF-8, a code nothing
  says the meaning of, a login. A link to a note
  nobody wrote yet is not a problem.
