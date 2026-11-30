# The index and the search

## The index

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
  While another program holds the whole index, a `kb` waits for it (`KB_INDEX_WAIT` seconds, 30) and then says it
  is busy (exit 75); a locked index is never removed.

On a test shelf of 200,000 notes (4 cores): a first build in 90 s (107 s with PyThaiNLP), 540 MB of index; then
`find`, `context`, `links`, `dict`, `recent` in 0.1–0.15 s and `related` in 0.15–0.2 s, start-up included. A word in
over a fifth of the library is looked for in names and tags first, else its newest notes are taken, so even such a
word answers in about 0.25 s.

## Thai

Without PyThaiNLP, Thai matches by three-letter pieces: `ตัดรอบ` finds `…หลังตัดรอบจะ…`. With it installed
(`pip install pythainlp`; `KB_THAI=off` leaves it out), the index also keeps Thai words, cut by PyThaiNLP's `newmm`
with the library's own Thai names, aliases and glossary words added to its dictionary, so `ตัดรอบ` is one word, not
`ตัด|รอบ`. Only indexing uses PyThaiNLP. A search never imports it: it cuts the question by the words the index
already holds, and still falls back to the pieces (`ราคา` finds `ได้ราคา`). The index remembers how it was built;
after installing or removing PyThaiNLP, `kb index --rebuild` builds it the new way.

## Ranking and weaving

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
