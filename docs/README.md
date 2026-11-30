# jotjam documentation

| page | what it says |
|---|---|
| [notes.md](notes.md) | shelves, a note's header, links |
| [commands.md](commands.md) | every command, and who may run the ones that write |
| [agents.md](agents.md) | what an agent reads (`jotjam context`), the Claude Code plugin, MCP, the recall hook |
| [dictionary.md](dictionary.md) | the lexicon, glossaries and where each holds, pairs mined from the notes, spelling |
| [search.md](search.md) | the index and how it follows git, Thai, ranking and the graph |
| [measuring.md](measuring.md) | `jotjam eval`: questions whose answers are known |
| [development.md](development.md) | the code, the tests, extension points |

The rules of a library, which `jotjam` enforces where a program can, are in [`../library/`](../library/):
`catalog.md` (how a library is arranged), `librarian.md` (how it is kept), `lexicon.md` (the shipped dictionary).
[`../AGENTS.md`](../AGENTS.md) is the instruction file to give an agent that has only a shell.
