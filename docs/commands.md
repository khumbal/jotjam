# Commands

```bash
jotjam find order cutoff                       # best notes first: shelf:path · title · as_of
jotjam find --in org-a cutoff                  # one shelf only; --in org-a:systems/orders for one folder
jotjam context --in org-a BUG-12               # the best notes + the notes around them, mapped, for an agent prompt
jotjam show org-a:systems/orders/index§2        # one section of a note (what a context left out), with its lines
jotjam mcp                                     # the same, as tools an agent calls (Model Context Protocol, stdio)
jotjam related "orders api"                    # the notes around one note, strongest first, and why
jotjam map "orders api"                        # the same as a mind map: a branch per kind of tie (--format mermaid|html)
jotjam atlas --in org-a                        # by folder: notes with no links, stale, no owner / fix_in, lint problems
jotjam tree --in org-a:projects/p1 --depth 2   # the folders and their notes: the shape of a project (--format mermaid|html)
jotjam recent --days 7                         # the dated sections written lately, newest first
jotjam dict ตัดรอบ                              # the library's dictionary: what means the same, and which notes say so
jotjam dict --gaps                             # searches that found little: words the library lacks
jotjam dict --eval                             # how far the mined pairs agree with the confirmed ones
jotjam eval org-a/_eval/questions.txt          # measure the finding on questions whose answers are known (exit 1 if any fails)
jotjam terms --in org-a:projects/p1            # the vocabulary that holds in a project: its own, its team's, the org's
jotjam links "order cutoff"                    # links out and backlinks
jotjam lint                                    # what would mislead a reader; --in org-a for one shelf (exit 1 if any)
jotjam index [--rebuild]                       # check every file now / build the index again from nothing (--quick: by git alone)
jotjam vectors on                              # the meaning search: download its model once (2.3 GB), embed every note
jotjam vectors [build | off]                   # how far it is / embed what changed / stop using it (docs/search.md)
echo "Retries (OrderRetry#retry, origin/main 1a2b3c4)" | jotjam add orders-api --source "claude run 0042"  # agents write so
jotjam new org-a:systems/orders/services "orders api"     # a new note with the frontmatter skeleton
some-agent-run | jotjam propose --source "run 20261123-0042"   # ```vault blocks → <shelf>/_inbox/ for review
jotjam inbox                                   # proposals waiting, as shelf:id
jotjam accept org-a:<id>  /  jotjam reject org-a:<id>   # the owner only, in their own terminal
```

Agents write with `jotjam add`, append only: one dated section naming its source, committed in its shelf alone, so any
agent's commit can be reverted on its own. The other writes (`init`, `new`, `accept`, `reject`) are the owner's: `jotjam`
refuses them under Claude Code (`CLAUDECODE`), a bridged run (`BRIDGE_HOP`) or without a terminal, and accept / reject
need a typed nonce. These rules bind agents that write through `jotjam`; an agent allowed to write files can still edit a
shelf directly, so keep the shelves out of agents' file-write permissions. `jotjam` never follows a symlink out of a shelf.
Text that looks like it holds a secret (a key, a token, `password: …`) is refused by `add` and `accept` and
dropped by `propose`.
`add` and `accept` write one note at a time per shelf, refuse a note with changes not yet committed, commit only in a
shelf that is a git repo of its own, put every byte back when the commit fails, and push only when their commit is the
one commit ahead of the shelf's upstream.
