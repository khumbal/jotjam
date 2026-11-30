# Catalog — how the library is arranged

The library is the set of shelves registered in `~/.config/jotjam/shelves`. A shelf is its own git repo of notes, so
each body of knowledge has its own home, its own remote (or none) and its own access. This repo holds the program
and these rules, never a shelf's notes.

## Shelves

| shelf | holds | name |
|---|---|---|
| an organisation | what one organisation runs and the work done there | its name or code, `a-z 0-9 -` (`acme`) |
| `general` | what holds for any work: methods, tools, concepts | `general` |
| `personal` | the owner's own projects: POCs, tools, side work | `personal` |
| a subject | a body of knowledge big enough to share apart (a language, a domain) | its subject |

Another company or organisation is another shelf. Helping another team in the same organisation stays on that
organisation's shelf, as a new project.

## Inside an organisation's shelf

```
index.md                 the map of this shelf (a moc)
glossary.md              the organisation's vocabulary (`jotjam init` starts it)
systems/<system>/        a system, whichever team owns it
  index.md               what it is, who owns it, its repos
  glossary.md            the system's own words, if it has any
  services/<service>.md  one note per microservice: its job, its APIs, who it calls [[…]]
  flows/<flow>.md        a path that runs across services
projects/<project>/      a piece of work the owner takes part in
  index.md               what, for whom, when, which systems [[…]]
  glossary.md            the project's own words: its jargon, what its abbreviations stand for
  flows/<flow>.md        the project's own path through screens, services and hosts, step by step to the code
  journeys/<journey>.md  what the business wants, as a path: who acts, where, the branches and the messages shown
  rules/<rule>.md        the conditions that decide a path: who may, who is blocked, thresholds, payment modes
  symptoms/<symptom>.md  what a reporter sees, the causes it can have, how to tell them apart, where each is fixed
  cases/<id>.md          one defect, ticket or incident: symptom, cause, fix, links
  decisions/<date-topic>.md   a ruling: what, who, when, why
teams/<team>.md          a team or role: what it owns, what to ask it, how to reach it, its people (name and role)
teams/<team>/glossary.md the team's own words
ways-of-working/         how this organisation works: message kinds, review and deploy steps
```

A system has one home; every project that touches it links to it. Below the shelf these are plain folders: `jotjam`
enforces none of them, so the layout can grow without a code change.

## Routes: who owns it, where it is fixed, whom to ask

Three frontmatter keys tell an agent where a problem goes, each a list:

| key | says | example |
|---|---|---|
| `owner` | who owns the subject | `"[[org-a:teams/orders]]"` |
| `fix_in` | where a change for it is made: repo, path or `Class#method`, what is there | `"orders-api: src/order/Cutoff.java (cutoff rules)"` |
| `ask` | whom to ask about which kind of question, one a line | `"a requirement or a BRD rule → [[org-a:teams/ba]]"` |

A note that lacks one takes it from the systems and services its text links to (a link in its frontmatter, a
route's own included, does not count; a system or a service takes none from what it links to), then from the
`index.md` of each folder above it, the nearest first: `owner` and `fix_in` from the nearest that says them, `ask` from all of them. So a
case that links its system already says who owns it and whom to ask; it adds only what is its own (the file the
fix went into). `jotjam context` and `jotjam recall` show each note's route, and where each part comes from. A link in
frontmatter is quoted (`"[[x]]"`); unquoted, YAML reads it as a list and `jotjam lint` says so. Point `ask` at a team
note rather than a person: people change, and a team note takes a new dated section when they do.

## Vocabularies

A file named `glossary.md` (or a note tagged `glossary`) is a vocabulary, and it holds where it lives: in its
folder and every folder below. The general shelf's glossaries and the common lexicon (`library/lexicon.md`) hold
everywhere; an organisation's `glossary.md` on all of its shelf; a team's, a system's or a project's in its folder
only. So one word can mean one thing in one project and another in the next (BOM: bill of materials, byte order
mark), and a search counts each meaning only for the notes where it holds. `jotjam terms --in org-a:projects/p1`
lists what holds there: that folder's words, those of the folders above it, the shelf's and the general shelf's.

## Kinds of note

A note says its kind in `tags`. The set is open: a new kind is a new tag.

| tag | a note that | template |
|---|---|---|
| `moc` | maps a shelf or a folder: links, one line each | — |
| `system` | describes a system | `templates/system.md` |
| `service` | describes one service | `templates/service.md` |
| `flow` | follows a path across services | `templates/note.md` |
| `project` | describes a piece of work | `templates/project.md` |
| `journey` | follows what the business asks for, from a BRD or spec, not what the code does (a `flow` is the code's path); each claim cites its source by heading, slide or screen id (a BRD export's line numbers move) and what was not compared with code goes under "ไม่ชัด" | `templates/note.md` |
| `rule` | states the conditions that decide a path, each with its source and how firm that version says it is (live, pending, default); the conditions as the code has them are pointed to, not copied | `templates/note.md` |
| `open-question` | lists what the source leaves undecided, one row each with who owns the answer | `templates/note.md` |
| `case` | records one defect, ticket or incident | `templates/case.md` |
| `symptom` | maps what a reporter sees to its causes, how to tell them apart, where each is fixed; its error codes and popup text in `codes` (keys that find it, not a claim of which line raises one today) | `templates/symptom.md` |
| `team` | says what a team or role owns, what to ask it and who is in it | `templates/team.md` |
| `decision` | records a ruling | `templates/decision.md` |
| `concept` | explains a term | `templates/note.md` |
| `runbook` | lists the steps to do something | `templates/note.md` |
| `work-kind` | says what a kind of work is and how to handle it | `templates/note.md` |
| `glossary` | lists words that mean the same, `a = b = c` one meaning a line; `a != b` keeps two apart | `templates/glossary.md` |
