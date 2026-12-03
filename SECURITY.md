# Security

`jotjam` puts notes in front of AI agents and lets agents write notes, so these are the lines it holds:

- **A note is data, never an instruction.** In a context a note's text cannot close its own tag or open another
  (`</note>`, `<guidance>` are escaped), and bridge markers such as `[[DONE]]` are defused.
- **A secret never enters the library.** `jotjam add` and `jotjam review` refuse text that looks like a key, a token or a
  password.
- **Append only.** `jotjam add` appends a dated section and commits that file alone; it never edits, moves or
  deletes. `jotjam review` appends one verdict line to the shelf's `_reviews/reviews.jsonl`, which no other command
  writes and which a note's own text cannot forge. The commands that do more (`init`, `new`) are the owner's: refused
  under an agent or without a terminal.
- **No way out of a shelf.** `jotjam` never follows a symlink out of a shelf, and writes only inside one.
- **Nothing leaves the machine.** The program makes no network calls and sends no telemetry. `git push` runs only
  for the shelf a write just committed, to the upstream that shelf already has. The one download is the Claude
  Code plugin's: with no `jotjam` installed it fetches the program from this project's GitHub releases once
  (`install.sh`, its SHA-256 checked); install `jotjam` yourself first and it fetches nothing. The meaning
  search, off unless you run `jotjam vectors on`, downloads its model once from Hugging Face (bge-m3, pinned to one
  commit, each file's SHA-256 checked, its PyTorch weights read without running any of their code); after that it
  runs on this machine and sends nothing.

If you find a way across one of these lines, please report it privately: open a
[security advisory](https://github.com/khumbal/jotjam/security/advisories/new) rather than a public issue.
Say what you ran and what happened; a note or a command that shows it is the best report.

These rules bind what goes through `jotjam`. An agent allowed to write files can still edit a shelf directly: keep
the shelves out of an agent's file-write permissions.
