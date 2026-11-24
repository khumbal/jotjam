# knowledge

The program and the rules of the owner's knowledge library: plain markdown notes in the Obsidian style, kept on
**shelves**. A shelf is its own git repo of notes (one per organisation, plus `general` and `personal`), so each body
of knowledge has its own home and its own access. **This repo holds no notes and no organisation data.**

| path | holds |
|---|---|
| `bin/kb` | the librarian: find, cite and grow notes across the shelves |
| `library/catalog.md` | how the library is arranged: the shelves, the folders inside one, the kinds of note |
| `library/librarian.md` | the rules for keeping it: shelving, writing, who writes |
| `library/lexicon.md` | the common lexicon: everyday Thai and English work words, technical terms and slang, one meaning a line |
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

`bin/kb` uses only the Python 3.11+ standard library (SQLite with FTS5 comes with it). PyThaiNLP is optional.

### The index

The files are the only truth. `kb` searches a SQLite index of them, `~/.cache/kb/index.sqlite` (`KB_CACHE=dir`
moves it, `KB_CACHE=off` keeps it in memory for one run): full-text (FTS5) over names, tags, text and Thai words,
and tables of names, links, sources, dated sections, dictionary groups and ticket ids. It holds the notes' terms and
stays on this machine, like the shelves without a remote. Delete it any time; the next run builds it again.

Every command brings it in step first, reading only what changed:

- a shelf that is a git repo of its own: `git diff` from the commit the index last saw (so `kb add` and `accept`
  show at once), and `git status` for what is not committed: on every call while a shelf has under 50,000 notes,
  at most every `KB_FRESH` seconds (60) above that. `kb index` checks every file now. A big shelf's `git status`
  is quicker with `git config core.untrackedCache true` (`kb init` sets it) and, on macOS and Windows,
  `git config core.fsmonitor true`.
- any other shelf: every file's mtime, size and inode.
- a file whose text did not change (same hash) is not worked out again; one changed within two seconds of being
  indexed is checked again (git's racy-clean rule). Many files at once (a first build) are worked out in several
  processes (`KB_PARALLEL`, 2000 files). One `kb` updates the index at a time; another reads it as it is meanwhile.

On a test shelf of 200,000 notes (4 cores): a first build in 90 s (107 s with PyThaiNLP), 540 MB of index; then
`find`, `context`, `links`, `dict`, `recent` in 0.1–0.15 s and `related` in 0.15–0.2 s, start-up included. A word in
over a fifth of the library is looked for in names and tags first, else its newest notes are taken, so even such a
word answers in about 0.25 s.

### Thai

Without PyThaiNLP, Thai matches by three-letter pieces: `ตัดรอบ` finds `…หลังตัดรอบจะ…`. With it installed
(`pip install pythainlp`; `KB_THAI=off` leaves it out), the index also keeps Thai words, cut by PyThaiNLP's `newmm`
with the library's own Thai names, aliases and glossary words added to its dictionary, so `ตัดรอบ` is one word, not
`ตัด|รอบ`. Only indexing uses PyThaiNLP. A search never imports it: it cuts the question by the words the index
already holds, and still falls back to the pieces (`ราคา` finds `ได้ราคา`). The index remembers how it was built;
after installing or removing PyThaiNLP, `kb index --rebuild` builds it the new way.

### Ranking and weaving

- `find` ranks by BM25: a name or alias hit first, then a tag, then the words, a rare word counting more than a
  common one. It looks for every word first, then for any word when that finds too few, leaving out a word in
  over 5% of the notes. English words meet across forms (retry / retries / retrying).
- `related` and `context` read a graph of the library: links out and back, `superseded_by`, the sources two notes
  both cite (a file without its `:line`), the ticket and MR ids two notes both mention (BUG-12, orders-api!34),
  notes linked through the same note (`via`, weak through a moc or hub), and similar text. `context` takes the best
  answers, pulls in the notes most tied to them, prints a map of the lot
  with the reason for each, then each note with its links to the others (`→ 2 ← 5`). A replaced note shows only the
  pointer to its successor.
- The library is its own dictionary (below): `find` and `context` also search the words it says mean the same as
  the ones asked, and say what they added.

### The dictionary

A question finds a note however either was worded: Thai or English, the technical word or the one people say. The
dictionary starts from a common lexicon of everyday work words and grows from the notes, with no one to approve
it; every pair can be traced to what says it (`kb dict <word>`). A Thai run in the question is cut into the
dictionary's words before it is searched (`เว็บค้าง` → `เว็บ ค้าง`), PyThaiNLP or not. A shelf's glossary adds to
the common lexicon and overrides it: `เคส != ticket` keeps เคส away from the whole ticket line.
`KB_LEXICON=off` leaves the lexicon out, `KB_LEXICON=<file>` uses another; a change to the file is picked up on
the next run. Words every organisation would want belong in `library/lexicon.md` (by a pull request to this
repo); an organisation's, a team's or a project's own words belong in a `glossary.md` of its own.

Each vocabulary holds where it lives (`library/catalog.md`, Vocabularies): a project's `glossary.md` in that
project's folder, a team's in the team's, the shelf's on the whole shelf, the general shelf's and the common
lexicon everywhere. A search counts a word only for the notes where it holds, so BOM can be a bill of materials in
one project and a byte order mark in the next without the two meeting; a word reached through two vocabularies
holds where both do, and through two that are apart, nowhere. A glossary line may end with what its words mean,
`- BOM = bill of materials : รายการวัตถุดิบ…`; `kb context` lists the definitions of the question's words (and
where each holds) above the notes, and `kb terms --in <shelf:folder>` shows every word that holds there.
The lexicon holds what any team says; only the shelves know what yours does (that ตัดรอบ is your cutoff, what
you call your systems), so both feed the same dictionary.

| tier | from | example | weight | reach |
|---|---|---|---|---|
| confirmed | a note's title with its `aliases` (on its shelf); a line `a = b = c` of a `glossary.md` (in its folder) | `ราคา = price = pricing` | 0.6 | groups sharing a word join, where both hold |
| common | `library/lexicon.md`, shipped with kb: about 200 meanings of everyday work in both languages — technical terms (`repo = repository = รีโป`), slang (`ล่ม = outage = down`, `ค้าง = hang = stuck`, `ขึ้นโปรด = deploy`), loanwords as people spell them (`อัพเดท = อัปเดต = update`) | `เว็บค้าง` finds `the service hung` | 0.5 | joins the shelf's groups by a shared word |
| mined | what the notes themselves say: `ตัดรอบ (cutoff)` in two notes; `SLA (service level agreement)`, `X aka / หรือที่เรียกว่า Y`, `X ย่อมาจาก / stands for Y` in one; loanwords by PyThaiNLP's table (`ออร์เดอร์ → order`) | `gl ≈ general ledger` | 0.3–0.4 | one step: mined pairs never chain |
| spelling | a word the library has in fewer than three notes, matched to one it has within an edit (two for a long word) | `อีเมล์ ≈ อีเมล`, `ออเดอร์ ≈ ออร์เดอร์ → order` | 0.5 | one step |

- Thai is read one way however it was typed: no zero-width marks, `ํา` as `ำ`, `เเ` as `แ`, a tone mark after the
  vowel above. A dictionary word matches only a whole word of the question (`รอบ` never inside `ตัดรอบ`).
- A word in over 5% of the notes is never added to a search. A line `a != b` in a glossary stops a pair, whatever
  else says so; `kb lint` reports a block that a confirmed group contradicts, and a group grown past 12 words.
- A search that found fewer than three notes is noted beside the index (`gaps.tsv`: the question only, on this
  machine). `kb dict --gaps` lists them, most asked first, with what they find now and near spellings: words
  worth a glossary line. `kb dict --eval` measures the mined pairs against the confirmed groups (how many agree,
  which clash, how many confirmed Thai–English and abbreviation pairs the notes also state) and how many past gaps
  are answered now.
- Without PyThaiNLP a Thai word next to brackets is taken only as a run of ten letters or fewer, and there is no
  loanword table; with it, the word cutter finds the word (a three-letter one joined to the word before unless
  that is a stop word: `ระบบ|จะ|ตัด|รอบ (cutoff)` → `ตัดรอบ`).

```bash
kb find order cutoff                       # best notes first: shelf:path · title · as_of
kb find --in org-a cutoff                  # one shelf only; --in org-a:systems/orders for one folder
kb context --in org-a BUG-12               # the best notes + the notes around them, mapped, for an agent prompt
kb related "orders api"                    # the notes around one note, strongest first, and why
kb recent --days 7                         # the dated sections written lately, newest first
kb dict ตัดรอบ                              # the library's dictionary: what means the same, and which notes say so
kb dict --gaps                             # searches that found little: words the library lacks
kb dict --eval                             # how far the mined pairs agree with the confirmed ones
kb terms --in org-a:projects/p1            # the vocabulary that holds in a project: its own, its team's, the org's
kb links "order cutoff"                    # links out and backlinks
kb lint                                    # what would mislead a reader; --in org-a for one shelf (exit 1 if any)
kb index [--rebuild]                       # check every file now / build the index again from nothing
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

### Extension points

For what comes later (embeddings, entities), the index has four seams, each in `bin/kb`:

1. `ANALYZERS`: how text becomes terms, by name and version. An index from another one is rebuilt, never misread.
2. `ENRICHERS`: what is drawn from a note beyond its words, kept by kind and version in the `derived` table.
   `ref` (ticket and MR ids) is the first.
3. The content hash: a note whose text did not change is not worked out again, however its file was touched.
4. `RETRIEVERS`: each ranks on its own; with more than one, their lists are fused by rank (reciprocal rank
   fusion), so a semantic retriever can be added beside the text one without retuning it.

## Tests

```bash
python3 -m unittest discover -s tests      # the Thai-word test runs where PyThaiNLP is installed
```
