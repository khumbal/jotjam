# Catalog — how the library is arranged

The library is the set of shelves registered in `~/.config/kb/shelves`. A shelf is its own git repo of notes, so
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
glossary.md              the organisation's vocabulary (`kb init` starts it)
systems/<system>/        a system, whichever team owns it
  index.md               what it is, who owns it, its repos
  glossary.md            the system's own words, if it has any
  services/<service>.md  one note per microservice: its job, its APIs, who it calls [[…]]
  flows/<flow>.md        a path that runs across services
projects/<project>/      a piece of work the owner takes part in
  index.md               what, for whom, when, which systems [[…]]
  glossary.md            the project's own words: its jargon, what its abbreviations stand for
  cases/<id>.md          one defect, ticket or incident: symptom, cause, fix, links
  decisions/<date-topic>.md   a ruling: what, who, when, why
teams/<team>/            who owns what (roles, not private data)
  glossary.md            the team's own words
ways-of-working/         how this organisation works: message kinds, review and deploy steps
```

A system has one home; every project that touches it links to it. Below the shelf these are plain folders: `kb`
enforces none of them, so the layout can grow without a code change.

## Vocabularies

A file named `glossary.md` (or a note tagged `glossary`) is a vocabulary, and it holds where it lives: in its
folder and every folder below. The general shelf's glossaries and the common lexicon (`library/lexicon.md`) hold
everywhere; an organisation's `glossary.md` on all of its shelf; a team's, a system's or a project's in its folder
only. So one word can mean one thing in one project and another in the next (BOM: bill of materials, byte order
mark), and a search counts each meaning only for the notes where it holds. `kb terms --in org-a:projects/p1`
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
| `case` | records one defect, ticket or incident | `templates/case.md` |
| `decision` | records a ruling | `templates/decision.md` |
| `concept` | explains a term | `templates/note.md` |
| `runbook` | lists the steps to do something | `templates/note.md` |
| `work-kind` | says what a kind of work is and how to handle it | `templates/note.md` |
| `glossary` | lists words that mean the same, `a = b = c` one meaning a line; `a != b` keeps two apart | `templates/glossary.md` |
