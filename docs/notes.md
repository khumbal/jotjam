# Notes and shelves

## A shelf

```bash
ln -sf "$PWD/bin/jotjam" ~/.local/bin/jotjam
jotjam init general ~/knowledge-shelves/general      # a new shelf: an empty git repo, registered in ~/.config/jotjam/shelves
jotjam shelves                                       # name · path · notes · remote
```

Each shelf's remote is the owner's choice: an organisation's shelf lives where that organisation allows its data to
live, or only on this machine. Any markdown editor can open a shelf, Obsidian included.

## A note

```markdown
---
title: order cutoff
aliases: [cutoff, ตัดรอบ]
tags: [concept]
as_of: 2026-11-23
sources: [orders-api CutoffService.java, BUG-12]
---

Free markdown. Link a note on the same shelf with [[order cutoff]] or [[cutoff|an alias]], a note on another
shelf with [[general:order cutoff]].
```

Frontmatter lists may be inline (`[a, b]`) or one `- item` a line. `aliases` are other names of the note's
subject: a link resolves by them and the dictionary takes them to mean the same as its title. `codes` are the
words that point to a note without being a name of it (error codes, message ids, a popup's text): `find`,
`context` and `recall` find the note by them, but they join no synonyms and resolve no link, so two notes may
share one. Three keys route a problem: `owner` (who owns
the subject), `fix_in` (where a change for it is made) and `ask` (whom to ask about what); a note that lacks one
takes it from the systems its text links to and the `index.md` of the folders above it (`library/catalog.md`
§ Routes).
The rest of the format and its rules are in `library/librarian.md`.
