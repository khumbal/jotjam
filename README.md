# knowledge

The program and the rules of the owner's knowledge library: plain markdown notes in the Obsidian style, kept on
**shelves**. A shelf is its own git repo of notes (one per organisation, plus `general` and `personal`), so each body
of knowledge has its own home and its own access. **This repo holds no notes and no organisation data.**

| path | holds |
|---|---|
| `bin/kb` | the librarian: find, cite and grow notes across the shelves |
| `library/catalog.md` | how the library is arranged: the shelves, the folders inside one, the kinds of note |
| `library/librarian.md` | the rules for keeping it: shelving, writing, who writes |
| `templates/` | note skeletons per kind (Obsidian's Templates plugin can point here) |
| `shelves.example` | the shape of the shelf registry |

## Set up

```bash
ln -sf "$PWD/bin/kb" ~/.local/bin/kb
kb init general ~/knowledge-shelves/general      # a new shelf: an empty git repo, registered in ~/.config/kb/shelves
kb shelves                                       # name · path · notes · remote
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

Frontmatter lists may be inline (`[a, b]`) or one `- item` a line. The rest of the format and its rules are in
`library/librarian.md`.

## kb

`bin/kb` uses only the Python 3.11+ standard library. It keeps no index: it reads the files on every call.

```bash
kb find order cutoff                       # best notes first: shelf:path · title · as_of
kb find --in org-a cutoff                  # one shelf only; --in org-a:systems/orders for one folder
kb context --in org-a BUG-12               # the best notes + their links, as one block for an agent prompt
kb links "order cutoff"                    # links out and backlinks
kb lint                                    # what would mislead a reader; --in org-a for one shelf (exit 1 if any)
echo "Retries 3 times (OrderRetry.java:42)" | kb add orders-api --source "claude run 0042"   # agents write so
kb new org-a:systems/orders/services "orders api"     # a new note with the frontmatter skeleton
some-agent-run | kb propose --source "run 20261123-0042"   # ```vault blocks → <shelf>/_inbox/ for review
kb inbox                                   # proposals waiting, as shelf:id
kb accept org-a:<id>  /  kb reject org-a:<id>   # the owner only, in their own terminal
```

Agents write with `kb add`, append only: one dated section naming its source, committed in its shelf alone, so any
agent's commit can be reverted on its own. The other writes (`init`, `new`, `accept`, `reject`) are the owner's: `kb`
refuses them under Claude Code (`CLAUDECODE`), a bridged run (`BRIDGE_HOP`) or without a terminal, and accept / reject
need a typed nonce. These rules bind agents that write through `kb`; an agent allowed to write files can still edit a
shelf directly, so keep the shelves out of agents' file-write permissions. `kb` never follows a symlink out of a shelf.
Text that looks like it holds a secret (a key, a token, `password: …`) is refused by `add` and `accept` and
dropped by `propose`.
`add` and `accept` write one note at a time per shelf, refuse a note with changes not yet committed, commit only in a
shelf that is a git repo of its own, put every byte back when the commit fails, and push only when their commit is the
one commit ahead of the shelf's upstream.

## Tests

```bash
python3 -m unittest discover -s tests
```
