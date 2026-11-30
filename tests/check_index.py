"""Is the index still what it was? Builds the index of a shelf made here (tests/index_sample.json: every note the
unit tests once wrote, and the cases a tokenizer, a frontmatter reader or a miner of pairs gets wrong first), keeps
it in step through rounds of changes (an edit, a commit, a delete and a move, a file whose time alone moved), and
after each round compares every table and the search index with what was recorded in tests/golden/index.json.
Twice: with Thai cut into words (as jotjam does unless told otherwise) and by pieces alone (JOTJAM_THAI=off).

    python3 tests/check_index.py [path/to/jotjam]       exit 1 when a table differs
    python3 tests/check_index.py --record           write the record again, once a change is the right one
    python3 tests/check_index.py --dump DIR         write every table's rows as text, a file a round: the diff of
                                                    two builds' dumps shows what a change did to the index

The record began as the index the Python kb, the reference then, built of the same shelf: row for row the same.
"""
import hashlib
import json
import os
import sqlite3
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ARGS = sys.argv[1:]
RECORD = "--record" in ARGS
DUMP = ARGS[ARGS.index("--dump") + 1] if "--dump" in ARGS else None
REST = [a for a in ARGS if a != "--record" and a != "--dump" and a != DUMP]
KB = REST[0] if REST else os.environ.get("JOTJAM_BIN") or str(ROOT / "target" / "release" / "jotjam")
GOLDEN = ROOT / "tests" / "golden" / "index.json"
TABLES = {  # table → the columns compared: not a time of writing, a file's time or number, a path of this machine
    "meta": "key, value", "shelf": "name, dirty, notes",
    "note": "id, shelf, rel, relkey, title, meta, names, tags, links, dates, top, size, hash",
    "name": "name, id", "link": "src, shelf, key", "source": "src, id", "section": "id, date, source, first",
    "syn": "grp, word, first, id, scope, kind", "thai": "word", "pair": "a, b, kind, first, id, scope",
    "block": "a, b, id", "define": "grp, word, text, scope, id", "derived": "id, kind, version, value",
}


def git(root, *args):
    subprocess.run(["git", "-C", str(root), "-c", "user.name=check", "-c", "user.email=check@jotjam", *args],
                   check=True, capture_output=True)


def sample_shelf(root):
    notes = json.loads((ROOT / "tests" / "index_sample.json").read_text("utf-8"))
    for rel, text in notes.items():
        path = Path(root) / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(bytes.fromhex(text["hex"]) if isinstance(text, dict) else text.encode("utf-8"))
    git(root, "init", "-q")
    git(root, "add", "-A")
    git(root, "commit", "-qm", "sample")
    return len(notes)


def rounds(root):
    """Changes to a shelf, one round at a time: what a day of work does to it."""
    notes = sorted(p for p in Path(root).rglob("*.md") if ".git" not in p.parts)
    first, second, third = notes[:3]

    def edit():
        first.write_text(first.read_text("utf-8", errors="replace") + "\n## 2026-11-30 · from parity\n\nedited BUG-777 (แก้ไข)\n", "utf-8")
        (Path(root) / "parity-new.md").write_text("---\ntitle: parity new\naliases: [PN-1]\n---\n\nnew [[x]] ตัดรอบ\n", "utf-8")
    yield "an edit and a new file, not committed", edit

    def commit():
        git(root, "add", "-A")
        git(root, "commit", "-qm", "parity one")
    yield "the same, committed", commit

    def delete():
        second.unlink()
        (Path(root) / "parity-new.md").rename(Path(root) / "parity-moved.md")
        git(root, "add", "-A")
        git(root, "commit", "-qm", "parity two")
        third.write_text("---\ntitle: rewritten\ntags: [glossary]\n---\n\n- parity = ความเท่ากัน : the two agree\n", "utf-8")
    yield "a delete and a move committed, a rewrite not", delete

    def nothing():
        os.utime(first)
    # git does not see this one, and a quick sync sees it only while the file is "racy" (indexed within two
    # seconds of its change): a full check sees it always
    yield "only a file's time moved, then a full check", nothing


def tables(cache):
    """Every table's rows, and the search index's terms (how many notes hold each, how often), in order."""
    db = sqlite3.connect(os.path.join(cache, "index.sqlite"))
    out = {table: db.execute(f"select {columns} from {table} order by {columns}").fetchall() for table, columns in TABLES.items()}
    db.execute("create virtual table temp.v using fts5vocab(main, fts, 'col')")
    out["fts"] = db.execute("select term, col, doc, cnt from temp.v order by 1, 2").fetchall()
    db.close()
    return out


def digest(rows):
    text = "\n".join(json.dumps(r, ensure_ascii=False) for r in rows)
    return f"{len(rows)} rows, sha256 {hashlib.sha256(text.encode('utf-8', 'surrogatepass')).hexdigest()}"


def main():
    then = json.loads(GOLDEN.read_text("utf-8")) if GOLDEN.exists() else {}
    now, bad = {}, 0
    for thai in ("words", "off"):
        with tempfile.TemporaryDirectory() as tmp:
            shelf, cache = os.path.join(tmp, "sample"), os.path.join(tmp, "cache")
            os.makedirs(shelf)
            count = sample_shelf(shelf)
            Path(tmp, "registry").write_text(f"sample = {shelf}\n", "utf-8")
            env = {**os.environ, "JOTJAM_SHELVES": os.path.join(tmp, "registry"), "JOTJAM_CACHE": cache, "JOTJAM_THAI": thai,
                   "JOTJAM_LEXICON": str(ROOT / "tests" / "lexicon.md"), "TZ": "UTC", "JOTJAM_TODAY": "2026-11-30"}
            print(f"== Thai {'cut into words' if thai == 'words' else 'by pieces alone'}: a shelf of {count} notes")
            for what, change in [("the first build", None), *rounds(shelf)]:
                if change:
                    change()
                how = ["index"] if not change or "full check" in what else ["index", "--quick"]
                start = time.time()
                run = subprocess.run([KB, *how], env=env, capture_output=True, text=True)
                if run.returncode != 0:
                    sys.exit(f"jotjam {' '.join(how)} failed: {run.stderr[-2000:]}")
                took, got = time.time() - start, tables(cache)
                name = f"Thai {thai} · {what}"
                now[name] = {table: digest(rows) for table, rows in got.items()}
                if DUMP:
                    os.makedirs(DUMP, exist_ok=True)
                    Path(DUMP, name.replace(" ", "_").replace("·", "-").replace("'", "") + ".txt").write_text(
                        "".join(f"{table}\t{json.dumps(r, ensure_ascii=False)}\n" for table, rows in got.items() for r in rows),
                        "utf-8", errors="surrogatepass")
                differ = [t for t in got if now[name][t] != then.get(name, {}).get(t)]
                bad += len(differ) if not RECORD else 0
                print(f"{'recorded' if RECORD else 'DIFFER  ' if differ else 'same    '} after {what} ({took:.2f}s)"
                      + "".join(f"\n   {t}: recorded {then.get(name, {}).get(t, 'nothing')}\n   {t}: now      {now[name][t]}"
                                for t in differ if not RECORD))
    if RECORD:
        GOLDEN.write_text(json.dumps(now, ensure_ascii=False, indent=1) + "\n", "utf-8")
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
