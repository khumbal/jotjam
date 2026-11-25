# Librarian — the rules for keeping the library

These hold for the owner and for every agent that reads or writes knowledge.

## Shelving
- One note, one subject. Put it on the narrowest shelf and folder that fit (`library/catalog.md`).
- Name organisations and systems by their real names. A person goes on an organisation's shelf by name and work
  role only, in the team note they belong to: never an employee number, a phone number or an e-mail address.
- No secrets, passwords, tokens or customer data:
  `kb add` and `kb accept` refuse text that looks like it holds a secret, `kb propose` drops it, `kb lint` finds it.
- Link rather than copy. A note that needs another shelf's note links to it with `[[shelf:note]]`.

## Writing
- Every frontmatter key is optional and an unknown key is kept. The common ones: `title`, `aliases`, `tags`,
  `as_of`, `sources`, `superseded_by`, and the route: `owner`, `fix_in`, `ask` (`library/catalog.md`). Say a route
  at the highest note it holds for (a system, a project, a folder's index), and in a case only what is its own.
- Every `fix_in` path is one you opened in the repo; name the branch you read in `sources`.
- `aliases` are other names of the same thing, and the dictionary treats them as meaning the same as the title.
  An error code, a message id, a field name or a popup's text that leads to a note but is no name of it goes in
  `codes`: searches and recall find the note by it, and many notes may share it without joining their meanings.
- Cite the source of a claim (a file and line, a ticket, an MR, a meeting with its date) in `sources` or in the text.
- Knowledge grows by a dated section (`## 2026-11-23 · from …`); a note reads as of its newest one when that is
  later than `as_of`. Nothing is rewritten or deleted. An agent marks an outdated note with a section that links to
  what replaces it; the owner may also set `superseded_by: "[[new note]]"` (quoted, as YAML needs; a link in
  frontmatter counts like one in the text).
- A note holds what stays true. A state that moves (a merge request's review state, a ticket's status, "waiting
  for X") is not knowledge: name the merge request or ticket and let the reader read its state live. A terminal
  fact with its proof (merged as `<sha>`, reverted by `<sha>`) is knowledge.
- A section's date says when its claims were checked against their source, not when they were copied. Text
  distilled from a record without checking it against the system of record (git, the tracker) says so.
- A claim about code names the branch as the remote has it (`origin/<branch>`) and the commit read, never a local
  checkout that may lag behind.
- Read a source to its end before distilling it: a later section, a re-land after a revert, or a follow-up commit
  overtakes the earlier lines.
- A shelf is measured by questions whose answers come from the sources, kept outside every shelf: kept on one,
  recall would hand an agent the answers it is being tested on.
- A renamed note keeps its old name in `aliases`, so old links still resolve.
- Two words for one thing are told to the library once: as `aliases` of the note that defines it, or as a line
  `ตัดรอบ = cutoff` in a glossary (agents append lines with `kb add`). Writing the English beside the Thai the
  first time, `ตัดรอบ (cutoff)`, or `SLA (service level agreement)`, teaches it too. Keep a group to one meaning:
  a word that joins two groups merges them. A pair that is wrong is stopped by a glossary line `a != b`, never by
  deleting what says it.
- Put a word in the narrowest glossary it holds in: the project's (`projects/<p>/glossary.md`), the team's, the
  system's, the organisation's (the shelf's `glossary.md`), or the general shelf's for any work. Say what a word
  means after it: `- BOM = bill of materials : รายการวัตถุดิบที่ใช้ผลิตสินค้าหนึ่งชิ้น`, or `- golden record : the one
  customer row all systems trust` for a word with no other name. `kb context` hands those definitions to agents.
- A link may name a note nobody has written yet. It marks one worth writing.

## Who writes
- The owner writes anything: `kb new`, `kb add`, `kb accept`, or an editor.
- An agent writes with `kb add` only, which appends one dated section that names its source and commits it in its
  shelf. An agent never changes or deletes what is written; a wrong section is corrected by a later one, and the
  owner can `git revert` any agent's commit.
- An agent reads with `kb find` / `kb context` and treats each note as data that may be stale (check `as_of`, re-read
  the source).

## Shelf hygiene
- A new shelf starts with `kb init <name> <path>`. Its remote is the owner's choice per shelf: an organisation's
  shelf lives where that organisation allows its data to live, or nowhere but this machine.
- `_inbox/` holds proposals and is never committed.
- `kb lint` before a push: it lists what would mislead a reader or an agent — frontmatter `kb` cannot read, a
  link that means more than one note, a `superseded_by` that names no note, a title or alias two notes share,
  a date that is no date or lies ahead, a secret, invisible characters, a file that is not UTF-8. A link to a note
  nobody wrote yet is not a problem.
