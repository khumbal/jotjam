"""The index: every shelf's notes in one SQLite file kept in step with git, and the search over it."""

import datetime
import fcntl
import functools
import hashlib
import json
import time
import os
import re
import sqlite3
import stat
import subprocess
import sys
from collections import Counter
from pathlib import Path

from .base import FENCE_END, SHELF_NAME, THAI, as_list, is_note_rel, note_path, parse, shelves, split_ref, walk
from .text import (
    ANALYZERS,
    Analyzer,
    ThaiWords,
    analyze,
    glossary_entries,
    is_stop,
    phrase,
    start_worker,
    stem,
    terms,
    thai_available,
    units,
    words,
)


# the index

INDEX_WAIT_S = 30          # how long a kb waits for another to finish writing the index before it says busy
INDEX_RETRY_S = 0.25       # between tries meanwhile (each also waits sqlite's own connect timeout)
INDEX_BUSY = re.compile(r"locked|busy", re.I)  # sqlite's words for a lock another connection holds
INDEX_VERSION = 4          # what the index keeps, and how: another version is rebuilt from the files
RACY_NS = 2_000_000_000    # a file changed within 2 s of being indexed is checked again (git's racy-clean rule)
BIG_SHELF = 50_000         # a shelf this big runs `git status` at most every KB_FRESH seconds, not every call
PARALLEL = 2_000           # this many files to index at once are worked out in several processes
SCHEMA = """
create table if not exists meta(key text primary key, value text);
create table if not exists shelf(name text primary key, root text, head text, checked integer, dirty text,
  notes integer);
create table if not exists note(id integer primary key, shelf text, rel text, relkey text, title text, meta text,
  names text, tags text, links text, dates text, top text, mtime integer, size integer, ino integer, hash text,
  indexed integer, unique(shelf, rel));
create index if not exists note_relkey on note(relkey);
create index if not exists note_racy on note(shelf, rel) where mtime >= indexed - 2000000000;
create table if not exists name(name text, id integer);
create index if not exists name_name on name(name);
create index if not exists name_id on name(id);
create table if not exists link(src integer, shelf text, key text);
create index if not exists link_key on link(key);
create index if not exists link_src on link(src);
create table if not exists source(src text, id integer);
create index if not exists source_src on source(src);
create index if not exists source_id on source(id);
create table if not exists section(id integer, date text, source text, first text);
create index if not exists section_date on section(date);
create index if not exists section_id on section(id);
create table if not exists syn(grp integer, word text, first text, id integer, scope text, kind text);
create index if not exists syn_kind on syn(kind);
create index if not exists syn_word on syn(word);
create index if not exists syn_first on syn(first);
create index if not exists syn_grp on syn(grp);
create index if not exists syn_id on syn(id);
create table if not exists thai(word text primary key);
create table if not exists pair(a text, b text, kind text, first text, id integer, scope text);
create index if not exists pair_a on pair(a);
create index if not exists pair_first on pair(first);
create index if not exists pair_id on pair(id);
create table if not exists block(a text, b text, id integer);
create table if not exists define(grp integer primary key, word text, text text, scope text, id integer);
create index if not exists define_id on define(id);
create index if not exists block_a on block(a);
create index if not exists block_id on block(id);
create table if not exists derived(id integer, kind text, version integer, value text);
create index if not exists derived_value on derived(kind, value);
create index if not exists derived_id on derived(id);
"""
FTS = "create virtual table if not exists fts using fts5(names, tags, body, words, " \
      "tokenize=\"ascii tokenchars '_.-'\"{extra})"
HEADING = re.compile(r"^(#{1,4})[ \t]+(.+?)[ \t]*$")
FENCE_LINE = re.compile(r"^[ \t]*(`{3,}|~{3,})")


def index_path():
    """Where the index lives ($KB_CACHE, else ~/.cache/kb; `off` keeps it in memory for one run). It is only a copy
    of what the shelves say: delete it any time and the next run builds it again from the files."""
    where = os.environ.get("KB_CACHE") or ""
    if where == "off":
        return ":memory:"
    base = Path(where) if where else Path(os.environ.get("XDG_CACHE_HOME") or Path.home() / ".cache") / "kb"
    base.mkdir(parents=True, exist_ok=True)
    return str(base / "index.sqlite")


def quoted(term):
    return '"' + term.replace('"', '""') + '"'


class Note:
    """One note as the index knows it; its text is read from the file only when asked for."""

    def __init__(self, row):
        (self.id, self.shelf, self.rel, self.title, meta, names, tags, links, dates, self.top) = row
        self.root = shelves().get(self.shelf, Path("/nonexistent"))
        self.path = self.root / self.rel
        self.ref = f"{self.shelf}:{self.rel}"
        self.meta, self.names, self.tags = json.loads(meta), set(json.loads(names)), set(json.loads(tags))
        self.links, self.dates = json.loads(links), json.loads(dates)
        self.stem = self.rel.rsplit("/", 1)[-1].removesuffix(".md")
        self.relkey = self.rel.lower().removesuffix(".md")

    def __hash__(self):
        return self.id

    def __eq__(self, other):
        return isinstance(other, Note) and other.id == self.id

    @functools.cached_property
    def raw(self):
        try:
            return self.path.read_text(encoding="utf-8", errors="replace").lstrip("\ufeff").replace("\r\n", "\n")
        except OSError:
            return ""

    @functools.cached_property
    def body(self):
        return parse(self.raw)[1]

    @functools.cached_property
    def sections(self):
        """The note in sections, as an agent cites them: §0 is what comes before the first heading; each heading
        (outside code) starts the next. Each: n, heading, first and last line of the file, text."""
        text, start = self.raw, 1
        if text.startswith("---\n"):
            end = FENCE_END.search(text, 4)
            if end:
                start = text[:end.end()].count("\n") + 2
                text = text[end.end() + 1:]
        lines = text.split("\n")
        out, cur, fence = [], {"n": 0, "heading": "", "first": start, "lines": []}, None
        for k, line in enumerate(lines):
            m = FENCE_LINE.match(line)
            if m:
                fence = None if fence and m.group(1)[0] == fence else (fence or m.group(1)[0])
            h = None if fence or m else HEADING.match(line)
            if h:
                out.append(cur)
                cur = {"n": len(out), "heading": h.group(2), "first": start + k, "lines": []}
            cur["lines"].append(line)
        out.append(cur)
        secs = []
        for sec in out:
            body = "\n".join(sec["lines"][1:] if sec["heading"] else sec["lines"]).strip("\n")
            if not body.strip() and not sec["heading"]:
                continue
            first, last = sec["first"], sec["first"] + len(sec["lines"]) - 1
            while first < last and not lines[first - start].strip():
                first += 1
            while last > first and not lines[last - start].strip():
                last -= 1
            secs.append({"n": sec["n"], "heading": sec["heading"], "lines": [first, last], "text": body})
        return secs

    @property
    def as_of(self):
        """The newer of `as_of` and the newest dated section (`## 2026-11-23 · from …`) appended since."""
        today = datetime.date.today().isoformat()
        return max((d for d in self.dates if d and d <= today), default="") or "-"

    @property
    def sources(self):
        """The files, tickets and MRs it cites, a file without its :line, lower case."""
        return {re.sub(r":\d+(?:-\d+)?$", "", str(v).strip().lower()) for v in as_list(self.meta.get("sources"))
                if str(v).strip()}

    @functools.cached_property
    def name_terms(self):
        return [(name, set(terms(name))) for name in self.names if len(name) > 2]


NOTE_COLUMNS = "note.id, note.shelf, note.rel, note.title, note.meta, note.names, note.tags, note.links, " \
               "note.dates, note.top"


class IndexBusy(Exception):
    """Another kb held the index past INDEX_WAIT_S: a command says so (exit 75), an MCP call answers it as an error."""


class Library:
    """Every shelf's notes, as one SQLite index kept in step with the files: by `git diff` from the commit it last
    saw and `git status` for what is not committed (every call on a shelf under BIG_SHELF notes, at most every
    KB_FRESH seconds above), or by comparing every file's mtime, size and inode on a shelf that is not a git repo
    of its own. A file whose text did not change (same hash) is not worked out again."""

    def __init__(self, sync=True):
        self.path = index_path()
        self.db = self.open()
        self.cache = {}
        self.order = {name: i for i, name in enumerate(shelves())}
        self.analyzer = self.setting("analyzer") or Analyzer.name
        if sync:
            self.sync()

    def open(self):
        """The index, waited for while another kb writes it (a lock is no broken index: removing it then would take
        the index from under that kb), built again only when it cannot be read."""
        deadline = time.monotonic() + INDEX_WAIT_S
        while True:
            try:
                db = self.connect()
                version = dict(db.execute("select key, value from meta").fetchall()).get("version")
                if version not in (None, str(INDEX_VERSION)):
                    print(f"kb: the index is from another kb (version {version}): building it again",
                          file=sys.stderr)
                    db.close()
                    self.remove()
                    db = self.connect()
                return db
            except sqlite3.OperationalError as error:
                if not INDEX_BUSY.search(str(error)):
                    return self.rebuild()
                if time.monotonic() >= deadline:
                    raise IndexBusy("the index is busy: another kb is writing it; try again")
                time.sleep(INDEX_RETRY_S)
            except sqlite3.DatabaseError:
                return self.rebuild()

    def rebuild(self):
        print("kb: the index could not be read: building it again", file=sys.stderr)
        self.remove()
        return self.connect()

    def remove(self):
        for suffix in ("", "-wal", "-shm"):
            if self.path != ":memory:":
                Path(self.path + suffix).unlink(missing_ok=True)

    def connect(self):
        db = sqlite3.connect(self.path, timeout=2, isolation_level=None)
        try:
            db.execute("pragma journal_mode=wal")
            db.execute("pragma synchronous=normal")
            db.executescript(SCHEMA)
            try:
                db.execute(FTS.format(extra=", content='', contentless_delete=1"))
            except sqlite3.OperationalError:
                db.execute(FTS.format(extra=""))   # an older SQLite: the index keeps the terms' text too
            # only a new index writes here: a reader never waits for the write lock a syncing kb holds
            if not db.execute("select 1 from meta where key = 'version'").fetchone():
                db.execute("insert or ignore into meta values ('version', ?)", (str(INDEX_VERSION),))
            return db
        except BaseException:
            db.close()
            raise

    def setting(self, key, value=None):
        if value is not None:
            self.db.execute("insert or replace into meta values (?, ?)", (key, value))
        row = self.db.execute("select value from meta where key = ?", (key,)).fetchone()
        return row[0] if row else None

    # keeping in step

    def analyzer_name(self):
        """The index's analyzer: chosen when it is first built (PyThaiNLP if it can be imported), kept after."""
        name = self.setting("analyzer")
        want = ThaiWords.name if thai_available() else Analyzer.name
        if name is None:
            self.setting("analyzer_version", str(ANALYZERS[want].version))
            return self.setting("analyzer", want)
        if name in ANALYZERS and self.setting("analyzer_version") != str(ANALYZERS[name].version):
            print(f"kb: {name} has changed since the index was built: building it again", file=sys.stderr)
            for table in ("note", "name", "link", "source", "section", "syn", "thai", "derived", "fts", "shelf",
                          "pair", "block", "define"):
                self.db.execute(f"delete from {table}")
            self.db.execute("delete from meta where key = 'lexicon'")
            self.setting("analyzer_version", str(ANALYZERS[want].version))
            return self.setting("analyzer", want)
        if name != want:
            print(f"kb: the index was built with {name}; `kb index --rebuild` builds it with {want}",
                  file=sys.stderr)
        return name

    def sync(self, force=False):
        """Bring the index in step with every registered shelf; `force` checks every file of every shelf. One kb
        updates the index at a time (a lock file beside it); another reads it as it is meanwhile."""
        lock = None
        if self.path != ":memory:":
            lock = open(self.path + ".lock", "a")
            try:
                fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            except BlockingIOError:
                lock.close()
                print("kb: another kb is updating the index: reading it as it is", file=sys.stderr)
                return
        try:
            self.db.execute("begin immediate")
            self.update(force)
        finally:
            if lock:
                lock.close()

    def update(self, force):
        try:
            registered = {name: str(root.resolve()) for name, root in shelves().items()}
            for name, root in self.db.execute("select name, root from shelf").fetchall():
                if registered.get(name) != root:
                    self.drop_shelf(name)
            self.analyzer = self.analyzer_name()
            self.load_lexicon()
            # plan every shelf first: the word cutter's dictionary takes the library's words from every file about
            # to be indexed, on whichever shelf (a glossary on general cuts the Thai of a note on org-a)
            plans = [self.plan_shelf(name, root, force) for name, root in shelves().items()]
            self.pending = [str(p[1] / rel) for p in plans for rel in p[2]]
            self.extra = None
            for plan in plans:
                self.apply(*plan)
            self.db.execute("commit")
        except BaseException:
            self.db.execute("rollback")
            raise

    def load_lexicon(self):
        """The common lexicon (library/lexicon.md, or KB_LEXICON) as groups and blocks of note 0, loaded again only
        when the file changes."""
        path = lexicon_path()
        try:
            text = path.read_text("utf-8") if path else ""
        except OSError:
            text = ""
        stamp = hashlib.sha1(text.encode()).hexdigest()
        if self.setting("lexicon") == stamp:
            return
        self.db.execute("delete from syn where id = 0")
        self.db.execute("delete from block where id = 0")
        self.db.execute("delete from define where id = 0")
        groups, blocks = glossary_entries(text)
        rows, meanings = [], []
        for k, (g, meaning) in enumerate(groups):
            ws = [w for w in dict.fromkeys(phrase(x) for x in g) if len(w) >= 2 and terms(w)]
            rows += [(-(k + 1), w, terms(w)[0], 0, "", "lexicon") for w in ws]
            if ws and meaning:
                meanings.append((-(k + 1), ws[0], meaning, "", 0))
        self.db.executemany("insert into syn values (?, ?, ?, ?, ?, ?)", rows)
        self.db.executemany("insert into define values (?, ?, ?, ?, ?)", meanings)
        self.db.executemany("insert into block values (?, ?, 0)",
                            [r for a, b in blocks for r in ((phrase(a), phrase(b)), (phrase(b), phrase(a)))])
        self.setting("lexicon", stamp)

    def drop_shelf(self, name):
        for (i,) in self.db.execute("select id from note where shelf = ?", (name,)).fetchall():
            self.forget(i)
        self.db.execute("delete from shelf where name = ?", (name,))

    def extra_words(self):
        if self.extra is None:
            self.extra = self.library_words(self.pending) if self.analyzer != Analyzer.name else []
        return self.extra

    def plan_shelf(self, name, root, force):
        """(name, root, files to index, files gone, head, when checked, dirty files, the shelf's row)."""
        row = self.db.execute("select head, checked, dirty, notes from shelf where name = ?", (name,)).fetchone()
        now = time.time_ns()
        # one call for both: the top line, then HEAD's sha (nothing on a repo with no commit yet)
        top = git(root, "rev-parse", "--show-toplevel", "--verify", "-q", "HEAD")
        lines = top.stdout.splitlines()
        own = top.returncode == 0 and bool(lines) and Path(lines[0]).resolve() == root.resolve()
        head = lines[1].strip() if own and len(lines) == 2 else ""
        known = {r: (m, s, i, h, x) for r, m, s, i, h, x in self.db.execute(
            "select rel, mtime, size, ino, hash, indexed from note where shelf = ?", (name,))} if (
            force or row is None or not own) else None
        if known is not None:
            # every file: a new shelf, a forced check, or a shelf git cannot tell us about
            if row and not own and not force and row[3] >= BIG_SHELF and now - row[1] < fresh_ns():
                todo, gone = self.racy(name), []
            else:
                found = {rel: st for rel, _, st in walk(root)}
                todo = [rel for rel, st in found.items() if self.changed(known.get(rel), st)]
                gone = [rel for rel in known if rel not in found]
            dirty, checked = [], now
        else:
            paths = set(self.racy(name)) | set(json.loads(row[2] or "[]"))
            if head and row[0] and head != row[0]:
                diff = git(root, "diff", "--name-only", "-z", "--no-renames", row[0], head, "--")
                if diff.returncode != 0:
                    return self.plan_shelf(name, root, True)
                paths |= set(p for p in diff.stdout.split("\0") if p)
            elif head != (row[0] or ""):
                return self.plan_shelf(name, root, True)
            dirty, checked = json.loads(row[2] or "[]"), row[1]
            if row[3] < BIG_SHELF or now - row[1] >= fresh_ns():
                status = git(root, "status", "--porcelain=v1", "-z", "-uall", "--no-renames")
                if status.returncode == 0:
                    dirty = [p[3:] for p in status.stdout.split("\0") if len(p) > 3]
                    paths |= set(dirty)
                    checked = now
            todo, gone = [], []
            for rel in sorted(p for p in paths if is_note_rel(p)):
                full = root / rel
                try:
                    st = os.lstat(full)
                except OSError:
                    st = None
                if st is None or not stat.S_ISREG(st.st_mode) or not note_path(root, full):
                    gone.append(rel)
                    continue
                old = self.db.execute("select mtime, size, ino, hash, indexed from note where shelf = ? and rel = ?",
                                      (name, rel)).fetchone()
                if self.changed(old, st):
                    todo.append(rel)
        return name, root, todo, gone, head, checked, dirty, row

    def apply(self, name, root, todo, gone, head, checked, dirty, row):
        for rel in gone:
            i = self.db.execute("select id from note where shelf = ? and rel = ?", (name, rel)).fetchone()
            if i:
                self.forget(i[0])
        self.index_files(name, root, todo)
        count = row[3] if row and not todo and not gone else \
            self.db.execute("select count(*) from note where shelf = ?", (name,)).fetchone()[0]
        self.db.execute("insert or replace into shelf values (?, ?, ?, ?, ?, ?)",
                        (name, str(root.resolve()), head, checked, json.dumps(sorted(set(dirty))), count))

    def racy(self, name):
        return [r for (r,) in self.db.execute(
            "select rel from note where shelf = ? and mtime >= indexed - 2000000000", (name,))]

    @staticmethod
    def changed(old, st):
        if old is None:
            return True
        mtime, size, ino, _, indexed = old
        return (mtime, size, ino) != (st.st_mtime_ns, st.st_size, st.st_ino) or mtime >= indexed - RACY_NS

    def library_words(self, files=()):
        """Thai names, aliases and glossary words of the library (and of the files about to be indexed, which the
        index does not hold yet), for the word cutter's dictionary."""
        found = {w for (w,) in self.db.execute("select word from syn")} | \
                {w for (w,) in self.db.execute("select name from name")}
        for full in files:
            try:
                meta, body = parse(Path(full).read_text("utf-8", errors="replace"))
            except OSError:
                continue
            found |= {phrase(x) for x in [meta.get("title") or "", *as_list(meta.get("aliases"))]}
            if "glossary" in {str(t).lower() for t in as_list(meta.get("tags"))} or Path(full).stem == "glossary":
                found |= {phrase(x) for g, _ in glossary_entries(body)[0] for x in g}
        return sorted(w for w in found if THAI.search(w))

    def index_files(self, name, root, rels):
        """Work out each file (in several processes when there are many) and store it."""
        if not rels:
            return
        known = dict(self.db.execute(
            f"select rel, hash from note where shelf = ? and rel in ({','.join('?' * len(rels))})",
            (name, *rels)).fetchall()) if len(rels) < 900 else {
            r: h for r, h in self.db.execute("select rel, hash from note where shelf = ?", (name,))}
        items = [(rel, str(root / rel), known.get(rel)) for rel in rels]
        results = None
        if len(rels) >= parallel_from() and (os.cpu_count() or 1) > 1:
            try:
                import concurrent.futures
                with concurrent.futures.ProcessPoolExecutor(initializer=start_worker,
                                                            initargs=(self.analyzer, self.extra_words())) as pool:
                    results = pool.map(analyze, items, chunksize=64)
                    self.store_all(name, results, len(rels))
                return
            except Exception as e:     # no worker processes here (a sandbox, a module that cannot be pickled …)
                print(f"kb: indexing in one process ({e.__class__.__name__})", file=sys.stderr)
        start_worker(self.analyzer, self.extra_words)
        self.store_all(name, map(analyze, items), len(rels))

    def store_all(self, name, results, total):
        for k, (rel, data) in enumerate(results, 1):
            if isinstance(data, dict):
                self.store(name, rel, data)
            if k % 5000 == 0:
                self.db.execute("commit")       # a long build keeps what it has done if it is stopped
                self.db.execute("begin immediate")
                print(f"kb: indexing {name}: {k}/{total}", file=sys.stderr, flush=True)

    def store(self, name, rel, d):
        old = self.db.execute("select id, hash from note where shelf = ? and rel = ?", (name, rel)).fetchone()
        now = time.time_ns()
        if old and (d.get("same") or old[1] == d["hash"]):
            self.db.execute("update note set mtime = ?, size = ?, ino = ?, indexed = ? where id = ?",
                            (d["mtime"], d["size"], d["ino"], now, old[0]))
            return
        if old:
            self.forget(old[0])
        cur = self.db.execute(
            "insert into note(shelf, rel, relkey, title, meta, names, tags, links, dates, top, mtime, size, ino, "
            "hash, indexed) values (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            (name, rel, rel.lower().removesuffix(".md"), d["title"], json.dumps(d["meta"], ensure_ascii=False),
             json.dumps(d["names"], ensure_ascii=False), json.dumps(d["tags"], ensure_ascii=False),
             json.dumps(d["links"], ensure_ascii=False), json.dumps(d["dates"]), d["top"], d["mtime"], d["size"],
             d["ino"], d["hash"], now))
        i = cur.lastrowid
        self.db.execute("insert into fts(rowid, names, tags, body, words) values (?, ?, ?, ?, ?)", (i, *d["fts"]))
        self.db.executemany("insert into name values (?, ?)", [(n, i) for n in d["names"]])
        rows = []
        for link in d["links"]:
            key = link.strip().lower().removesuffix(".md")
            rows.append((i, "", key))
            head, sep, rest = key.partition(":")
            if sep and SHELF_NAME.fullmatch(head):
                rows.append((i, head, rest.strip().removesuffix(".md")))
        self.db.executemany("insert into link values (?, ?, ?)", rows)
        self.db.executemany("insert into source values (?, ?)", [(s, i) for s in d["sources"]])
        self.db.executemany("insert into section values (?, ?, ?, ?)", [(i, *s) for s in d["sections"]])
        scopes = {"shelf": scope_of(name), "folder": scope_of(name, rel)}
        self.db.executemany("insert into syn values (?, ?, ?, ?, ?, ?)",
                            [(i * 1000 + k, w, terms(w)[0], i, scopes[kind], "alias" if kind == "shelf" else "glossary")
                             for k, (g, _, kind) in enumerate(d["groups"]) for w in g])
        self.db.executemany("insert into define values (?, ?, ?, ?, ?)",
                            [(i * 1000 + k, g[0], meaning, scopes[kind], i)
                             for k, (g, meaning, kind) in enumerate(d["groups"]) if meaning])
        self.db.executemany("insert or ignore into thai values (?)", [(w,) for w in d["thai"]])
        self.db.executemany("insert into pair values (?, ?, ?, ?, ?, ?)",
                            [row for a, b, kind in d["pairs"]
                             for row in ((a, b, kind, terms(a)[0], i, scopes["shelf"]),
                                         (b, a, kind, terms(b)[0], i, scopes["shelf"]))
                             if terms(a) and terms(b)])
        self.db.executemany("insert into block values (?, ?, ?)",
                            [row for a, b in d["blocks"] for row in ((a, b, i), (b, a, i))])
        self.db.executemany("insert into derived values (?, ?, ?, ?)",
                            [(i, kind, version, v) for kind, (version, values) in d["derived"].items()
                             for v in values])

    def forget(self, i):
        self.db.execute("delete from fts where rowid = ?", (i,))
        for table, key in (("note", "id"), ("name", "id"), ("link", "src"), ("source", "id"), ("section", "id"),
                           ("syn", "id"), ("derived", "id"), ("pair", "id"), ("block", "id"), ("define", "id")):
            self.db.execute(f"delete from {table} where {key} = ?", (i,))

    # reading

    def note(self, i):
        if i not in self.cache:
            row = self.db.execute(f"select {NOTE_COLUMNS} from note where id = ?", (i,)).fetchone()
            self.cache[i] = Note(row) if row else None
        return self.cache[i]

    def notes(self, ids):
        out = [self.note(i) for i in dict.fromkeys(ids)]
        return [n for n in out if n]

    def ordered(self, found):
        return sorted(found, key=lambda n: (self.order.get(n.shelf, 99), n.rel))

    def all(self, where=None):
        """Every note in a scope (shelf, folder), in shelf order then path — one at a time."""
        sql, args = scope_sql(where)
        for name in sorted(shelves(), key=lambda s: self.order[s]):
            if where and where[0] != name:
                continue
            for (i,) in self.db.execute(f"select id from note where shelf = ?{sql} order by rel", (name, *args)):
                n = self.note(i)
                if n:
                    yield n
                self.cache.pop(i, None)

    def count(self, shelf):
        return self.db.execute("select count(*) from note where shelf = ?", (shelf,)).fetchone()[0]

    def matches(self, name, home=None):
        """The notes a name means: `shelf:` narrows to that shelf; a path wins over a name; the home shelf first."""
        shelf, rest = split_ref(name.strip())
        key = rest.strip().lower().removesuffix(".md")
        only = " and note.shelf = ?" if shelf else ""
        args = (key, shelf) if shelf else (key,)
        found = self.notes(i for (i,) in self.db.execute(f"select id from note where relkey = ?{only}", args))
        if not found:
            found = self.notes(i for (i,) in self.db.execute(
                f"select note.id from name join note on note.id = name.id where name.name = ?{only}", args))
        found = self.ordered(found)
        if home and len(found) > 1:
            found = [n for n in found if n.shelf == home] or found
        return found

    def resolve(self, name, home=None):
        found = self.matches(name, home)
        return found[0] if len(found) == 1 else None

    # searching (extension point 4: each retriever ranks on its own; their lists are fused)

    def search(self, query, where=None, lexicon=None, limit=50):
        lists = [retriever(self, query, where, lexicon, limit) for _, retriever in RETRIEVERS]
        if len(lists) == 1:
            return lists[0][:limit]
        return fuse(lists)[:limit]

    def fts(self, expr, where=None, limit=500):
        """(id, score) of the notes an FTS5 expression matches, best first: names count 3, tags 2, text 1. FTS
        runs first; the note table is joined only to keep to a shelf or folder."""
        rank = "bm25(fts, 3.0, 2.0, 1.0, 1.0)"
        try:
            if not where:
                return [(i, -s) for i, s in self.db.execute(
                    f"select rowid, {rank} from fts where fts match ? order by {rank} limit ?", (expr, limit))]
            sql, args = scope_sql(where, "note.")
            return [(i, -s) for i, s in self.db.execute(
                f"select fts.rowid, {rank} from fts cross join note on note.id = fts.rowid "
                f"where fts match ? and note.shelf = ?{sql} order by {rank} limit ?",
                (expr, where[0], *args, limit))]
        except sqlite3.OperationalError:
            return []

    def newest(self, expr, where=None, limit=200):
        sql, args = scope_sql(where, "note.")
        try:
            if not where:
                return [i for (i,) in self.db.execute(
                    "select rowid from fts where fts match ? order by rowid desc limit ?", (expr, limit))]
            return [i for (i,) in self.db.execute(
                f"select fts.rowid from fts cross join note on note.id = fts.rowid where fts match ? and "
                f"note.shelf = ?{sql} order by fts.rowid desc limit ?", (expr, where[0], *args, limit))]
        except sqlite3.OperationalError:
            return []

    def df(self, term):
        """How many notes hold a term (FTS5's own vocabulary; a fraction of a millisecond)."""
        if not hasattr(self, "_vocab"):
            self.db.execute("create virtual table if not exists temp.vocab using fts5vocab(main, fts, 'row')")
            self._vocab = {}
            self._total = self.db.execute("select count(*) from note").fetchone()[0] or 1
        if term not in self._vocab:
            row = self.db.execute("select doc from temp.vocab where term = ?", (term,)).fetchone()
            self._vocab[term] = row[0] if row else 0
        return self._vocab[term]

    def thai_query(self, run):
        """A Thai run as index words, cut by the library's own vocabulary (longest word first), or None when the
        index has no words for it — then its three-letter pieces are searched."""
        if self.analyzer == Analyzer.name:
            return None
        out, i = [], 0
        while i < len(run):
            for j in range(min(len(run), i + 24), i, -1):
                if self.db.execute("select 1 from thai where word = ?", (run[i:j],)).fetchone():
                    out.append(run[i:j])
                    i = j
                    break
            else:
                return None
        return out

    def unit_expr(self, unit, fast):
        """One query unit as FTS5: an English term anywhere, a Thai run as a phrase of words (fast) or pieces."""
        if len(unit) == 1 and not THAI.search(unit[0]):
            return quoted(unit[0])
        run = unit[0] if len(unit) == 1 else unit[0] + "".join(g[-1] for g in unit[1:])
        if fast:
            cut = self.thai_query(run)
            if cut:
                return "words : " + quoted(" ".join(cut))
        if len(unit) == 1 and len(unit[0]) == 2 and THAI.search(unit[0]):
            return quoted(unit[0]) + "*"     # a two-letter Thai word: the start of a three-letter piece (ทำ → ทำใ)
        return "body : " + quoted(" ".join(unit)) if len(unit) > 1 else quoted(unit[0])

    def lexical(self, qunits, where, limit=500, every=False):
        """BM25 over the units. Every unit first (AND: precise, and fast however big the library); when that finds
        too few, any unit (OR), leaving out a unit so common it says little (in over 5% of the notes) unless it is
        the only one. `every` keeps to AND (a phrase from the dictionary). Thai goes by words when the index has
        them, else by its three-letter pieces."""
        if not qunits:
            return {}
        thai = any(THAI.search(t) for u in qunits for t in u)
        hits = {}
        if all(self.unit_df(u) > max(1000, self.df_total() // 5) for u in qunits):
            # every word is in over a fifth of the library: it tells notes apart only where it names one, and
            # scoring every note that holds it would be slow — so names and tags first
            expr = " AND ".join(f"({{names tags}} : {quoted(' '.join(u))})" for u in qunits)
            hits = dict(self.fts(expr, where, limit))
            if hits:
                return hits
            # nowhere in a name: every note holding it matches about as weakly — the newest first, without
            # scoring them all (FTS5 walks its rows newest first and stops at the limit)
            expr = " AND ".join(f"({self.unit_expr(u, True)})" for u in qunits)
            return {i: 1.0 - k / (2 * limit) for k, i in enumerate(self.newest(expr, where, limit))}
        for fast in ([True, False] if thai else [True]):
            exprs = [f"({self.unit_expr(u, fast)})" for u in qunits]
            for i, s in self.fts(" AND ".join(exprs), where, limit):
                hits[i] = max(hits.get(i, 0), s)
            if len(hits) >= 20:
                break
            if every or len(qunits) == 1:
                continue
            common = max(1000, self.df_total() // 20)
            rarity = [min(self.df(t) for t in u) for u in qunits]
            keep = [e for e, r in zip(exprs, rarity) if r <= common] or [exprs[rarity.index(min(rarity))]]
            for i, s in self.fts(" OR ".join(keep), where, limit):
                hits[i] = max(hits.get(i, 0), s)
            if len(hits) >= 20:
                break
        return hits

    def unit_df(self, unit):
        """How many notes hold a query unit at most: its rarest term (a Thai run: its rarest word, else piece)."""
        if THAI.search(unit[0]):
            run = unit[0] if len(unit) == 1 else unit[0] + "".join(g[-1] for g in unit[1:])
            cut = self.thai_query(run)
            if cut:
                return min(self.df(w) for w in cut)
        return min(self.df(t) for t in unit)

    def df_total(self):
        self.df("")
        return self._total

    def bonuses(self, ids, where):
        """(id, names, tags) of candidate notes in the scope, one query per thousand: no note is built yet."""
        ids = list(ids)
        sql, args = scope_sql(where)
        out = []
        for k in range(0, len(ids), 900):
            chunk = ids[k:k + 900]
            out += self.db.execute(
                f"select id, names, tags from note where id in ({','.join('?' * len(chunk))})"
                f"{' and shelf = ?' if where else ''}{sql}",
                (*chunk, *((where[0],) if where else ()), *args)).fetchall()
        return out


LIBRARY = None


def library():
    """The one index of this run, in step with the shelves as of its first use."""
    global LIBRARY
    if LIBRARY is None:
        LIBRARY = Library()
    return LIBRARY


def use_library(lib):
    """Make `lib` the index of this run (a command that opens it its own way)."""
    global LIBRARY
    LIBRARY = lib
    return lib


def close_library():
    """Close the index of this run, if one was opened: the next command opens its own."""
    global LIBRARY
    if LIBRARY is not None:
        LIBRARY.db.close()
        LIBRARY = None


def scope_of(shelf, rel=None):
    """Where a word of the dictionary holds. The general shelf and the common lexicon: everywhere (""). A glossary:
    its folder and below ("org-a:projects/p1", or "org-a" at the shelf's top). Aliases and mined pairs: their shelf."""
    if not shelf or shelf == "general":
        return ""
    folder = rel.rsplit("/", 1)[0] if rel and "/" in rel else ""
    return f"{shelf}:{folder}" if folder else shelf


def scope_holds(outer, inner):
    """`outer` holds `inner`: everywhere holds all; a shelf its folders; a folder its sub-folders."""
    if outer == "" or outer == inner:
        return True
    return inner.startswith(outer + (":" if ":" not in outer else "/"))


def scope_meet(a, b):
    """Where both hold: the narrower of two nested scopes; None when they are apart (p1 and p2 never meet)."""
    return b if scope_holds(a, b) else a if scope_holds(b, a) else None


def scope_where(scope):
    """A scope as `--in`'s (shelf, folder), None for everywhere."""
    if not scope:
        return None
    shelf, _, folder = scope.partition(":")
    return shelf, folder


def where_scope(where):
    return "" if not where else where[0] + (f":{where[1]}" if where[1] else "")


def scope_name(scope):
    return scope or "everywhere"


def scope_sql(where, prefix=""):
    """`--in shelf:folder` as SQL on note.rel (the shelf is matched apart)."""
    if not where or not where[1]:
        return "", ()
    folder = where[1].replace("\\", "\\\\").replace("%", "\\%").replace("_", "\\_")
    return f" and {prefix}rel like ? escape '\\'", (folder + "/%",)


def text_retriever(lib, query, where, lexicon, limit):
    """(score, note), best first. A name or alias hit leads, then a tag hit, then BM25 (FTS5) over the terms; a word
    the library's dictionary says means the same counts by its tier (0.6 confirmed, 0.3–0.5 mined or a spelling). A
    note tagged glossary is not an answer."""
    q = " ".join(query.lower().split())
    qunits = units(lexicon.split(q) if lexicon else q)
    qunits = [u for u in qunits if not is_stop(u)] or qunits
    qset = {t for u in qunits for t in u}
    qw = words(q)
    if not qset:
        return []
    score = Counter(lib.lexical(qunits, where))
    # names: an exact name, a name inside the question, the question inside a name
    names_expr = " OR ".join(f"(names : {quoted(' '.join(u))})" for u in qunits)
    for i, _ in lib.fts(names_expr, where, 2000):
        score.setdefault(i, 0.0)
    for (i,) in lib.db.execute("select id from name where name = ?", (q,)):
        score.setdefault(i, 0.0)
    if qw:
        for i, _ in lib.fts(" OR ".join(f"(tags : {quoted(stem(w))})" for w in qw), where, 2000):
            score.setdefault(i, 0.0)
    slots = []
    for _, others in (lexicon.expand(q, where_scope(where)) if lexicon else []):
        alt = Counter()
        for w, weight, _, held in others:
            # a word counts only for the notes where it holds: one project's BOM is not another's
            inside_ = scope_where(held) if held else where
            for i, s in lib.lexical(units(w), inside_, every=True).items():
                alt[i] = max(alt[i], weight * s)
            sql, args = scope_sql(inside_, "note.")
            for (i,) in lib.db.execute(
                    f"select name.id from name join note on note.id = name.id where name.name = ?"
                    f"{' and note.shelf = ?' if inside_ else ''}{sql}", (w, *((inside_[0],) if inside_ else ()),
                                                                          *args)):
                alt[i] += 20 * weight
        slots.append(alt)
        for i in alt:
            score.setdefault(i, 0.0)
    ranked = []
    for i, names, tags in lib.bonuses(score, where):
        names, tags = set(json.loads(names)), set(json.loads(tags))
        if ("glossary" in tags or "glossary" in names) and q not in names:   # the dictionary, not an answer
            continue
        demote = 0.3 if "moc" in tags and q not in names else 1.0           # a map of links, not an answer
        s = score[i] + (100.0 if q in names else 0.0)
        for name in names:
            nset = set(terms(name)) if len(name) > 2 else set()
            if nset and (nset <= qset or qset <= nset):
                s += 20
        s += 10 * len(qw & tags)
        s += sum(slot.get(i, 0) for slot in slots)
        if s > 0:
            ranked.append((s * demote, i))
    ranked.sort(key=lambda x: -x[0])
    top = [(s, lib.note(i)) for s, i in ranked[:max(limit, 50) * 2]]
    top.sort(key=lambda x: (-x[0], x[1].ref))
    return top[:max(limit, 50)]


RETRIEVERS = [("text", text_retriever)]


def fuse(lists, k=60):
    """Reciprocal rank fusion: each retriever's list counts by rank, not by its own score's scale."""
    score, notes_ = Counter(), {}
    for ranked in lists:
        for rank_, (_, n) in enumerate(ranked):
            score[n.id] += 1 / (k + rank_ + 1)
            notes_[n.id] = n
    return sorted(((s, notes_[i]) for i, s in score.items()), key=lambda x: (-x[0], x[1].ref))


def parallel_from():
    """How many files to index at once before several processes are worth starting (KB_PARALLEL)."""
    try:
        return int(os.environ.get("KB_PARALLEL") or PARALLEL)
    except ValueError:
        return PARALLEL


def lexicon_path():
    """The common lexicon: KB_LEXICON names another file, `off` leaves it out; else library/lexicon.md beside kb."""
    where = os.environ.get("KB_LEXICON") or ""
    if where == "off":
        return None
    return Path(where).expanduser() if where else Path(__file__).resolve().parent.parent / "library" / "lexicon.md"


def fresh_ns():
    try:
        return int(os.environ.get("KB_FRESH") or 60) * 1_000_000_000
    except ValueError:
        return 60_000_000_000


TIERS = {"same": 0.6, "common": 0.5, "spelling": 0.5, "abbr": 0.4, "stands": 0.4, "paren": 0.3, "aka": 0.3,
         "translit": 0.3}
STRONG = {"abbr", "stands", "aka", "translit"}   # one note (or PyThaiNLP's table) says it plainly enough


SYNC_BY = None            # a hook's sync must be done by this (time.monotonic()); None: as long as it takes


class SyncLate(Exception):
    """The shelves could not be checked within a hook's time: the index is read as it is."""


def git(root, *args):
    if SYNC_BY is None:
        return subprocess.run(["git", "-C", str(root), *args], capture_output=True, text=True)
    left = SYNC_BY - time.monotonic()
    if left <= 0:
        raise SyncLate
    try:
        return subprocess.run(["git", "-C", str(root), *args], capture_output=True, text=True, timeout=left)
    except subprocess.TimeoutExpired:
        raise SyncLate from None


def hook_sync_s():
    """Seconds a prompt hook may spend bringing the index in step (KB_HOOK_SYNC, 3): a big shelf's `git status`
    on a cold disk takes far longer than a prompt should wait."""
    try:
        return max(0.0, float(os.environ.get("KB_HOOK_SYNC", "3")))
    except ValueError:
        return 3.0


def library_for_hook():
    """The index for a prompt hook: in step when that takes under hook_sync_s(), else as it is — and a kb left
    running behind (`kb index --quick`) brings it in step for the next prompt."""
    global SYNC_BY, LIBRARY
    if LIBRARY is not None:
        return LIBRARY
    SYNC_BY = time.monotonic() + hook_sync_s()
    try:
        LIBRARY = lib = Library(sync=False)
        try:
            lib.sync()
        except SyncLate:
            print("kb recall: the shelves were not checked in time: the index is read as it is", file=sys.stderr)
            try:
                subprocess.Popen([sys.executable, str(Path(__file__).resolve().parent.parent / "bin" / "kb"),
                                  "index", "--quick"],
                                 stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                                 start_new_session=True)
            except OSError:
                pass
    finally:
        SYNC_BY = None
    return LIBRARY
