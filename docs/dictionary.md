# The dictionary

A question finds a note however either was worded: Thai or English, the technical word or the one people say. The
dictionary starts from a common lexicon of everyday work words and grows from the notes, with no one to approve
it; every pair can be traced to what says it (`jotjam dict <word>`). A Thai run in the question is cut into the
dictionary's words before it is searched (`เว็บค้าง` → `เว็บ ค้าง`). A shelf's glossary adds to
the common lexicon and overrides it: `เคส != ticket` keeps เคส away from the whole ticket line.
`JOTJAM_LEXICON=off` leaves the lexicon out, `JOTJAM_LEXICON=<file>` uses another; a change to the file is picked up on
the next run. Words every organisation would want belong in `library/lexicon.md` (by a pull request to this
repo); an organisation's, a team's or a project's own words belong in a `glossary.md` of its own.

Each vocabulary holds where it lives (`library/catalog.md`, Vocabularies): a project's `glossary.md` in that
project's folder, a team's in the team's, the shelf's on the whole shelf, the general shelf's and the common
lexicon everywhere. A search counts a word only for the notes where it holds, so BOM can be a bill of materials in
one project and a byte order mark in the next without the two meeting; a word reached through two vocabularies
holds where both do, and through two that are apart, nowhere. A glossary line may end with what its words mean,
`- BOM = bill of materials : รายการวัตถุดิบ…`; `jotjam context` lists the definitions of the question's words (and
where each holds) above the notes, and `jotjam terms --in <shelf:folder>` shows every word that holds there.
The lexicon holds what any team says; only the shelves know what yours does (that ตัดรอบ is your cutoff, what
you call your systems), so both feed the same dictionary.

| tier | from | example | weight | reach |
|---|---|---|---|---|
| confirmed | a note's title with its `aliases` (on its shelf); a line `a = b = c` of a `glossary.md` (in its folder) | `ราคา = price = pricing` | 0.6 | groups sharing a word join, where both hold |
| common | `library/lexicon.md`, shipped with jotjam: about 200 meanings of everyday work in both languages — technical terms (`repo = repository = รีโป`), slang (`ล่ม = outage = down`, `ค้าง = hang = stuck`, `ขึ้นโปรด = deploy`), loanwords as people spell them (`อัพเดท = อัปเดต = update`) | `เว็บค้าง` finds `the service hung` | 0.5 | joins the shelf's groups by a shared word |
| mined | what the notes themselves say: `ตัดรอบ (cutoff)` in two notes; `SLA (service level agreement)`, `X aka / หรือที่เรียกว่า Y`, `X ย่อมาจาก / stands for Y` in one; loanwords by the transliteration table in `library/thai/` (`ออร์เดอร์ → order`) | `gl ≈ general ledger` | 0.3–0.4 | one step: mined pairs never chain |
| spelling | a word the library has in fewer than three notes, matched to one it has within an edit (two for a long word) | `อีเมล์ ≈ อีเมล`, `ออเดอร์ ≈ ออร์เดอร์ → order` | 0.5 | one step |

- Thai is read one way however it was typed: no zero-width marks, `ํา` as `ำ`, `เเ` as `แ`, a tone mark after the
  vowel above. A dictionary word matches only a whole word of the question (`รอบ` never inside `ตัดรอบ`).
- A word in over 5% of the notes is never added to a search. A line `a != b` in a glossary stops a pair, whatever
  else says so; `jotjam lint` reports a block that a confirmed group contradicts, and a group grown past 12 words.
- A search that found fewer than three notes is noted beside the index (`gaps.tsv`: the question only, on this
  machine), and so is a context that found notes and still said the library may not answer. `jotjam dict --gaps`
  lists them, most asked first, with what they find now and near spellings: words worth a glossary line, or a
  question worth a line under a note's `### ตอบคำถาม`. After them it lists what agents went on to read with
  `show` after a context in a `jotjam mcp` session (`used.tsv`: `N  read after  <question>  <note §sections>`):
  the questions a note turned out to answer. Nothing is written to a note by itself. `jotjam dict --eval` measures the mined pairs against the confirmed groups (how many agree,
  which clash, how many confirmed Thai–English and abbreviation pairs the notes also state) and how many past gaps
  are answered now.
- A Thai word next to brackets is found by the word cutter (a three-letter one joined to the word before unless
  that is a stop word: `ระบบ|จะ|ตัด|รอบ (cutoff)` → `ตัดรอบ`). With `JOTJAM_THAI=off` it is taken only as a run of ten
  letters or fewer, and there is no loanword table.
