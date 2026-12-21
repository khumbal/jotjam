# The index and the search

## The index

The files are the only truth. `jotjam` searches a SQLite index of them, `~/.cache/jotjam/index.sqlite` (`JOTJAM_CACHE=dir`
moves it, `JOTJAM_CACHE=off` keeps it in memory for one run): full-text (FTS5) over names, tags, text and Thai words,
and tables of names, links, sources, dated sections, dictionary groups and ticket ids. It holds the notes' terms and
stays on this machine, like the shelves without a remote. Delete it any time; the next run builds it again.

Every command brings it in step first, reading only what changed:

- a shelf that is a git repo of its own: `git diff` from the commit the index last saw (so what `jotjam add` writes
  shows at once), and `git status` for what is not committed: on every call while a shelf has under 50,000 notes,
  at most every `JOTJAM_FRESH` seconds (60) above that. `jotjam index` checks every file now. A big shelf's `git status`
  is quicker with `git config core.untrackedCache true` (`jotjam init` sets it) and, on macOS and Windows,
  `git config core.fsmonitor true`.
- any other shelf: every file's mtime, size and inode.
- a file whose text did not change (same hash) is not worked out again; one changed within two seconds of being
  indexed is checked again (git's racy-clean rule). Many files at once (a first build) are worked out on every
  core. One `jotjam` updates the index at a time; another reads it as it is meanwhile. While another program holds
  the whole index, a `jotjam` waits for it (`JOTJAM_INDEX_WAIT` seconds, 30) and then says it is busy (exit 75); a locked
  index is never removed.

On a test shelf of 200,000 notes (577 MB of markdown, 4 cores): a first build in 34 s; back in step after a change
in 26 ms; `jotjam find` for a rare word in 15 ms, start-up included. A word in over a fifth of the library is looked
for in names and tags first, else its newest notes are taken, so even such a word answers in about 0.13 s.

## Thai

The index keeps Thai two ways. By words: cut by nlpO3 (the `newmm` cutter of PyThaiNLP, in Rust) with PyThaiNLP's
word list and the library's own Thai names, aliases and glossary words added to it, so `ตัดรอบ` is one word, not
`ตัด|รอบ`. And by three-letter pieces, so a word inside a longer run is still found: `ตัดรอบ` finds
`…หลังตัดรอบจะ…`, `ราคา` finds `ได้ราคา`. A search cuts the question by the words the index already holds.

`JOTJAM_THAI=off` leaves the word cutter out (pieces alone: a smaller index, a quicker first build). The index
remembers how it was built: after changing `JOTJAM_THAI`, `jotjam index --rebuild` builds it the new way.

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

## The meaning search

Off until you turn it on. The word search finds a note that uses the question's words, or words the dictionary
says mean the same; it does not find one that says the same thing in other words, or in the other language. The
meaning search does:

```bash
jotjam vectors on        # once: downloads the model (2.3 GB), then embeds every note
jotjam vectors           # on or off, the model, how many notes have vectors, the floor
jotjam vectors build     # embed the notes written or changed since (a search embeds a few by itself)
jotjam vectors off       # stop using it; the model and the vectors are kept
```

- **The model** is [BAAI/bge-m3](https://huggingface.co/BAAI/bge-m3) (MIT), run on this machine's CPU by jotjam
  itself: no Python, no server, and no text leaves the machine. `jotjam vectors on` downloads it once from Hugging
  Face, pinned to one commit, every file checked against its SHA-256 before it is used, into
  `~/.local/share/jotjam/models/bge-m3` (`JOTJAM_MODEL_DIR` moves it). The weights come as PyTorch's file; they are
  read by a reader that builds the tensors and runs none of the file's code, then kept as safetensors.
- **What is embedded**: each section of each note (a long one in pieces of about 1,500 characters), with the
  note's title and the section's heading. The vectors live in `vectors.sqlite` beside the index (a cache, but a dear
  one, which `jotjam index --rebuild` leaves alone), each passage once by the hash of its text.
- **The questions a note answers**: under a heading `### ตอบคำถาม` (or `### Questions answered`), each line
  `- question → answer` gives the note a passage that is the question alone. A question asked lies nearest a
  question, so such a line finds the note where its text, long or in other words, would not. Two questions lie
  nearer each other than a question and a text, whatever they ask: a stored question counts from 0.70, read as
  the floor of the passages.
- **Keeping up**: a note whose text changed is found by its words at once and by its meaning once it is embedded
  again. A search embeds up to 16 such notes of its scope itself, for at most `JOTJAM_VECTORS_FRESH` seconds (3);
  more than that (a shelf just added) waits for `jotjam vectors build`, which goes on where it stopped if it is cut
  short.
- **Joining the two**: `find`, `context` and `eval` (and the MCP tools that run them) put first a note the question
  names exactly, then the notes with a passage at or above the floor of similarity, nearest first, then the rest of
  the word search. `jotjam find` says on stderr which notes the meaning search found. A note with no vectors of
  its current text was not judged by the meaning search: when the word search takes it for an answer it keeps
  the place the word search gave it, and a context still shows it.
- **Multi-query fusion (`--also` / MCP `queries`)**: complex, colloquial Thai or multi-topic questions can pass up to
  four extra query angles (standard Thai rewrites, English/domain terms, or decomposed sub-questions) in one `context`
  call. Each angle is searched separately, fused via Reciprocal Rank Fusion (`1 / (60 + rank)`), and merged into one
  token budget so each distinct sub-topic keeps a seed slot and its best passages.
- **In a context** the notes found by meaning answer when they come within `JOTJAM_VECTOR_MARGIN` (0.05) of the
  nearest one; the rest are near the subject, not its answer. A note found by meaning counts as holding the
  question in `<coverage>`, and its nearest sections are shown first. Whether they answer it is decided in one
  place: [Whether the notes answer](#whether-the-notes-answer).
- **What it costs** (4 cores): a command that asks the meaning takes about a second more (most of it reading the
  model's vocabulary); a question itself 0.1 s. Embedding runs 6–15 passages a second, so 1,000 notes of a few
  sections take some minutes, and 100,000 several hours. The model takes 2.3 GB of disk and is read where it lies
  (shared page cache, not copied); the vectors about 1 KB a passage.
- **What it does not do**: below the floor it adds nothing, so a question the library cannot answer is still said
  not to be answered. The prompt hook (`jotjam recall --hook`) recalls by the words a prompt names, as before.
  `JOTJAM_VECTORS=off` turns it off for one run; `JOTJAM_VECTOR_FLOOR` sets the floor (0.49).

### Whether the notes answer

A context says whether the notes it shows answer the question (`<coverage weak="yes">` when they do not). Every
rule is in `src/verdict.rs`. 1 and 2 are for a question asked from several angles (with the meaning search off,
5 decides when no angle is sure); 3 to 5 for a question asked one way, where any of them makes the answer weak:

| # | when | the answer |
|---|------|------------|
| 1 | several angles were asked (`--also`) and one is sure of the note it put first | stands |
| 2 | several angles, none sure, the meaning search on | weak, by the words the notes write |
| 3 | every note is only near the question, none named by it, and they write under 80% of the question or under four of its words | weak, by the words they write |
| 4 | the meaning search judged every note and put each below its floor, and a word is missing or each note lists its questions and is not named | weak |
| 5 | the notes hold under half of the question's words, or lack a compound of it | weak |
| 6 | otherwise | stands |

- **An answer that stands** (1 or 6), the meaning search on: when the notes write half the question or more, the
  words none of them writes are named (`unsaid`), a lead to search next.
- **Sure** (1): the meaning search found the note and not as only near; or the angle names the note; or the word
  search took the note for an answer, it has no vectors of its current text (or the meaning search is off), and
  by the words it writes alone rule 5 would not make the angle weak (an angle that is all frame is sure).
- **Only near** (3): the note lists its questions, none of them within 0.64 of the one asked, and its text is under
  0.55 of it. A note with no such list is never only near.
- **Named**: the question writes the note's name, or a code or identifier it holds. Rule 3 needs every note
  unnamed; so does the second half of rule 4.
- **Judged** (4): the note has vectors of its current text. One that has none says nothing either way, and rule 4
  does not apply.
- **Holds** (5): a note found by meaning holds every word of the question; any other note holds the words it
  writes, or words the dictionary says mean the same. A word in over a fifth of the notes (and in over 20)
  counts 0.3. How the words are taken from the question (the frame peeled, a Thai compound kept whole) is in
  [jotjam for an agent](agents.md).

A weak answer is still shown: the reader is told what the notes lack and searches again.

How it was chosen, on 36 notes and 72 questions in Thai and English (the right note first):

| questions | words alone | with the meaning search |
|---|---|---|
| the same thing in other words, English | 7/19 | 17/19 |
| the same thing in other words, Thai | 4/15 | 13/15 |
| Thai question, English note | 6/10 | 10/10 |
| English question, Thai note | 8/10 | 9/10 |
| the note's own words | 10/10 | 10/10 |
| the library does not know (answered anyway) | 3/8 | 3/8 |
| `jotjam eval` on all 72 (found in the first 5, shown in the context, or said not known) | 37/72 | 70/72 |

bge-m3 was the best of seven multilingual models tried (MiniLM, multilingual-e5 small, base and large, granite-278m,
Qwen3-Embedding-0.6B): the only one strong both ways between Thai and English, and the one whose similarities
best keep a question the library cannot answer below the right answers. Measure it on your own library with
`jotjam eval` before you trust the floor.
