# Commands

```bash
kb find order cutoff                       # best notes first: shelf:path · title · as_of
kb find --in org-a cutoff                  # one shelf only; --in org-a:systems/orders for one folder
kb context --in org-a BUG-12               # the best notes + the notes around them, mapped, for an agent prompt
kb show org-a:systems/orders/index§2        # one section of a note (what a context left out), with its lines
kb mcp                                     # the same, as tools an agent calls (Model Context Protocol, stdio)
kb related "orders api"                    # the notes around one note, strongest first, and why
kb map "orders api"                        # the same as a mind map: a branch per kind of tie (--format mermaid|html)
kb atlas --in org-a                        # by folder: notes with no links, stale, no owner / fix_in, lint problems
kb tree --in org-a:projects/p1 --depth 2   # the folders and their notes: the shape of a project (--format mermaid|html)
kb recent --days 7                         # the dated sections written lately, newest first
kb dict ตัดรอบ                              # the library's dictionary: what means the same, and which notes say so
kb dict --gaps                             # searches that found little: words the library lacks
kb dict --eval                             # how far the mined pairs agree with the confirmed ones
kb eval org-a/_eval/questions.txt          # measure the finding on questions whose answers are known (exit 1 if any fails)
kb terms --in org-a:projects/p1            # the vocabulary that holds in a project: its own, its team's, the org's
kb links "order cutoff"                    # links out and backlinks
kb lint                                    # what would mislead a reader; --in org-a for one shelf (exit 1 if any)
kb index [--rebuild]                       # check every file now / build the index again from nothing (--quick: by git alone)
echo "Retries (OrderRetry#retry, origin/main 1a2b3c4)" | kb add orders-api --source "claude run 0042"  # agents write so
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
