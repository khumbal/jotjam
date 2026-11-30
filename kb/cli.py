"""kb: the librarian of a knowledge library — plain markdown notes, Obsidian-style, on shelves.

A shelf is its own git repo of notes (one per organisation, project or subject). This program holds no notes; it
finds, cites and grows the shelves registered in ~/.config/kb/shelves (or $KB_SHELVES): one `name = /path` a line.

    kb shelves                      the shelves: name · path · notes · remote
    kb init <name> <path>           a new empty shelf (git repo) at path, registered under name
    kb find [--in SHELF[:PATH]] [--json] <text>   notes that match, best first: shelf:path · title · as_of
    kb context [--in …] [--budget TOKENS] [--format xml|md] [--json] <text>
                                    the notes that answer and the notes woven around them, as one tagged block for
                                    an agent: why each, how they link, the passages that answer best (cited
                                    shelf:path§n with lines), age and staleness, the question's terms defined,
                                    which of the question's words no note holds (weak: it may not be answered)
                                    and, then or when nothing is found (exit 2), whom the scope's index says to ask
    kb eval [--in …] [--budget TOKENS] [--json] <file>   measure the finding: each line `question => note` of the
                                    file must find that note in the first 5 and show it in the context; `question
                                    => -` must be said not to be answered; exit 1 when any fails
    kb show <note>[§n] [--section N[,N]] [--json]   a note or some of its sections, numbered and with lines
    kb links <note>                 what a note links to, and what links to it
    kb related <note>               the notes around it, strongest first, and why: links, replacements, shared
                                    sources, shared neighbours, similar text
    kb map [--json] [--format text|mermaid|html] <note>   a mind map: the note at the centre, a branch for each
                                    kind of tie (replacements, links out and in, a shared source or ticket, a
                                    shared neighbour, similar text); html: a page in the cache, a step out too
    kb atlas [--in …] [--json] [--format text|html]   the library's health by folder: how many notes have no
                                    links, are stale or undated, have no owner or fix_in, or a lint problem
    kb tree [--in …] [--depth N] [--json] [--format text|mermaid|html]   the folders of a scope with the notes in
                                    each: the shape of what it holds; --depth N: N levels, the last by total only
    kb recent [--in …] [--days N]   the dated sections written in the last N days (7), newest first
    kb dict [word]                  the library's dictionary: what means the same as a word — confirmed (aliases,
                                    glossary lines), mined from the notes, near spellings — and which notes say so
    kb dict --gaps | --eval         searches that found little / how far the mined pairs agree with the glossary
    kb terms [--in SHELF[:PATH]]    the vocabulary that holds there: the glossaries of that folder, the folders
                                    above it, its shelf and the general shelf, with definitions (--common: and the
                                    common lexicon)
    kb recall [--in …] [--budget TOKENS] [--json] <text>   what the library knows about what a text names (a
                                    field, an error code, a constant, a ticket or MR, a note's alias, a glossary
                                    word), short (800); nothing (exit 2) for a text that names nothing it knows
    kb recall --hook                the same for Claude Code's UserPromptSubmit hook: its JSON on stdin, the notes as
                                    additionalContext, each note once a session, never a failed prompt
    kb mcp                          serve the library to an agent as MCP tools over stdio (kb_context, kb_find,
                                    kb_show, kb_related, kb_recent, kb_terms, kb_dict, kb_add)
    kb index [--rebuild | --quick]  bring the search index in step now, checking every file (it keeps itself in
                                    step on every call; --rebuild builds it again from nothing)
    kb lint [--in SHELF[:PATH]]     what would mislead a reader: unreadable frontmatter, ambiguous links, dead
                                    superseded_by, clashing names, bad or future dates, secrets, hidden characters
    kb add <note> --source S        stdin as a dated section of the note (or a new note at a free shelf:path),
                                    committed in its shelf — how an agent writes; a new note's text may open with
                                    a frontmatter block of title, aliases, codes, tags, sources, owner, fix_in, ask
    kb add <shelf[:folder]> --from DIR --source S   every .md under DIR as that note under shelf[:folder], all
                                    checked before any is written, in one commit
    kb new <shelf:folder> <title>   a new note with the frontmatter skeleton (the owner, in a terminal)
    kb propose --source S           store the ```vault blocks read on stdin as proposals in <shelf>/_inbox/
    kb inbox                        the proposals waiting, as shelf:id
    kb accept <shelf:id> | kb reject <shelf:id>   the owner's word on one proposal (in a terminal, typed nonce)

A note is named by its path (`org-a:systems/orders/index`), file name, title or alias; a link to another shelf
names it (`[[org-a:orders-api]]`). Notes are only appended to: a dated section, committed in its shelf alone and
pushed only when that commit is the one commit ahead. No note's text is ever changed or deleted.
"""

import os
import sys

from .base import fail
from .index import IndexBusy, close_library
from .common import Usage
from .context import cmd_context
from .recall import cmd_recall
from .evaluate import cmd_eval
from .read import cmd_dict, cmd_find, cmd_index, cmd_links, cmd_recent, cmd_related, cmd_shelves, cmd_show, cmd_terms
from .lint import cmd_lint
from .pages import cmd_atlas, cmd_map, cmd_tree
from .write import cmd_accept, cmd_add, cmd_inbox, cmd_init, cmd_new, cmd_propose, cmd_reject
from .mcp import cmd_mcp


COMMANDS = {"shelves": cmd_shelves, "init": cmd_init, "find": cmd_find, "context": cmd_context, "show": cmd_show,
            "links": cmd_links, "related": cmd_related, "recent": cmd_recent, "dict": cmd_dict, "terms": cmd_terms,
            "recall": cmd_recall, "eval": cmd_eval, "map": cmd_map, "atlas": cmd_atlas, "tree": cmd_tree,
            "lint": cmd_lint, "index": cmd_index, "mcp": cmd_mcp, "add": cmd_add, "new": cmd_new,
            "propose": cmd_propose, "inbox": cmd_inbox, "accept": cmd_accept, "reject": cmd_reject}


def main(argv):
    for stream in (sys.stdin, sys.stdout, sys.stderr):
        if hasattr(stream, "reconfigure"):
            stream.reconfigure(encoding="utf-8", errors="replace")
    if not argv or argv[0] not in COMMANDS:
        print(__doc__.strip())
        return 64
    try:
        return COMMANDS[argv[0]](argv[1:])
    except IndexBusy as busy:
        return fail(str(busy), 75)  # EX_TEMPFAIL: the same call later works
    except Usage as odd:
        if str(odd) == "--help":
            print(__doc__.strip())
            return 0
        return fail(f"{odd} is not an option of kb {argv[0]} here; text that starts with -- goes after a lone "
                    f"`--` (kb {argv[0]} … -- {odd})")
    finally:
        close_library()


def run():
    """`kb` as a program: its exit code, and quiet when the reader of its output has left."""
    try:
        sys.exit(main(sys.argv[1:]))
    except BrokenPipeError:     # `kb find … | head`: the reader has what it wanted
        os.dup2(os.open(os.devnull, os.O_WRONLY), sys.stdout.fileno())
        sys.exit(1)
