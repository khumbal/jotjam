"""Do the Rust kb and the Python kb build the same index? Builds one with each from the shelves $KB_SHELVES lists
and compares every table, row for row (less the times each wrote).

    KB_SHELVES=… python3 tests/parity.py [path/to/rust/kb]      exit 1 when they differ
    KB_SHELVES=… python3 tests/parity.py --edit                 and again after each of a round of changes to a
                                                                copy of the shelves (edit, add, delete, commit),
                                                                each kb keeping its own index in step by git
    python3 tests/parity.py --sample [--edit]                   on a shelf made here: every note the unit tests
                                                                write, and the hard cases below
    … --thai                                                    with Thai cut into words: PyThaiNLP in the Python kb
                                                                (it must be installed), nlpO3 in the Rust kb; the
                                                                two analyzers' names differ, nothing else may
"""
import os
import sqlite3
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
EDIT, SAMPLE, THAI = "--edit" in sys.argv[1:], "--sample" in sys.argv[1:], "--thai" in sys.argv[1:]
ARGS = [a for a in sys.argv[1:] if a not in ("--edit", "--sample", "--thai")]
RUST = ARGS[0] if ARGS else str(ROOT / "target" / "release" / "kb")
TABLES = {  # table → the columns compared (a time of writing is not one)
    "meta": "key, value", "shelf": "name, root, head, dirty, notes",
    "note": "id, shelf, rel, relkey, title, meta, names, tags, links, dates, top, mtime, size, ino, hash",
    "name": "name, id", "link": "src, shelf, key", "source": "src, id", "section": "id, date, source, first",
    "syn": "grp, word, first, id, scope, kind", "thai": "word", "pair": "a, b, kind, first, id, scope",
    "block": "a, b, id", "define": "grp, word, text, scope, id", "derived": "id, kind, version, value",
}


def build(command, cache, shelves=None):
    env = {**os.environ, "KB_CACHE": cache, "KB_LEXICON": str(ROOT / "library" / "lexicon.md"),
           "KB_THAI": "off" if not THAI else "words" if command[0] == RUST else "",
           **({"KB_SHELVES": shelves} if shelves else {})}
    start = time.time()
    run = subprocess.run(command, env=env, capture_output=True, text=True)
    if run.returncode != 0:
        sys.exit(f"{' '.join(command)} failed: {run.stderr[-2000:]}")
    return time.time() - start


def rows(db, table, columns):
    return db.execute(f"select {columns} from {table} order by {columns}").fetchall()


HARD = {    # what a tokenizer, a frontmatter reader or a miner of pairs gets wrong first
    "hard/crlf.md": "---\r\ntitle: CRLF note\r\naliases: [a b, 'c']\r\n---\r\n\r\nline one\r\n"
                    "## 2026-01-02 · from run\r\n\r\nfirst\r\n",
    "hard/bom.md": "\ufeff---\ntitle: \"quoted \\\"title\\\"\"\ntags: [Glossary, '#X']\ntitle: second title\n"
                   "as_of: [2026-01-01, x]\nsources:\n- A.java:12-14\n- \"B.md\"\n-\n- \n---\n"
                   "- เเบบ = แบบ : ทดสอบ   ความหมาย\n- a != b\n- x = y = z — meaning\n- only : defined alone\n"
                   "```\n- in = fence\n```\n~~~~\n- tilde = fence\n~~~~\n",
    "hard/thai.md": "---\ntitle: ไทย\n---\n\nน้ํา นํ้า ตั้้ง เเละ ก\u200bข ตัดรอบ (cutoff) และ cutoff (ตัดรอบ) "
                    "SLA (service level agreement) ย่อมาจาก Service Level Agreement.\nระบบ aka the system. API stands "
                    "for application programming interface; see BUG-12, orders-api!34, MR-7, PR9, X-1a.\n"
                    "service level agreement (SLA) and APIs (application programming interfaces) `code (x)` (ไทย) "
                    "word(ไทย)\n",
    "hard/pairs.md": "The point of sale (POS) terminal. mean time to repair (MTTR), also known as fix time. Known as: "
                     "R&D (research and development).\nศูนย์บริการ หรือที่เรียกว่า service center, เรียกอีกอย่างว่า "
                     "ศูนย์ซ่อม\nsee http://x.y/z (link) and file.txt (ไฟล์) 12:30 (เวลา)\n",
    "hard/links.md": "---\nowner: \"[[org:teams/a|A team]]\"\nfix_in: [[x]]\n---\n[[Note One]] "
                     "[[shelf:path/to.md#h|label]] [[ spaced ]] [[a|b]] [[GENERAL:x.md]] [[bad name:y]]\n",
    "hard/sections.md": "intro\n## 2026-01-01 · from a\n\n\n  first line here  \nmore\n## 2026-13-45 · from   b  \n"
                        "## not a section\n## 2026-02-02 · from c\r\n" + "x" * 300 + "\n",
    "hard/empty.md": "",
    "hard/onlyfm.md": "---\ntitle:\naliases: []\ntags:\n- one\n- Two\ncodes: [E-1, 'X 2']\n---\n",
    "hard/nofence.md": "---\ntitle: never closed\nbody here\n",
    "hard/words.md": "Retries retrying retried classes passes status analysis indeed agreed v1.2.3 orders-api foo_bar "
                     "a.b-c .hidden- x--y İstanbul ΣΑΣ ﬁne K\u212a 10.5 1,000 e.g. i.e.\n",
    "glossary.md": "- order = คำสั่งซื้อ = ออเดอร์ : a customer's order\n- QC-<n> : a defect key\n* ตัดรอบ = cutoff\n"
                   "+ a = b = c = d = e = f = g\n> quoted = line\n| table = row |\n# heading = line\n"
                   "- too many words in this one entry here = x\n- a!=b\n",
    "hard/bad.md": b"\xff\xfe bad bytes \xe0\xb8 ok \xc3\x28 end BUG-9\n",
}


def sample_shelf(root):
    """A shelf of every note the unit tests write (their literal texts) and the hard cases, as a git repo."""
    import ast
    tree, n = ast.parse((ROOT / "tests" / "test_kb.py").read_text("utf-8")), 0
    notes = dict(HARD)
    for node in ast.walk(tree):
        if isinstance(node, ast.Call) and getattr(node.func, "id", "") == "note" and len(node.args) == 3:
            try:
                rel, text = ast.literal_eval(node.args[1]), ast.literal_eval(node.args[2])
            except (ValueError, SyntaxError):
                continue        # a note built from variables
            notes[f"t{n:03d}/{rel if str(rel).endswith('.md') else 'note.md'}"] = text
            n += 1
    for rel, text in notes.items():
        path = Path(root) / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(text if isinstance(text, bytes) else text.encode("utf-8", "surrogatepass"))
    git(root, "init", "-q")
    git(root, "add", "-A")
    git(root, "commit", "-qm", "sample")
    return len(notes)


def compare(py, rs):
    """Print each table as the same or not; how many differ."""
    a, b = (sqlite3.connect(os.path.join(d, "index.sqlite")) for d in (py, rs))
    bad = 0
    for table, columns in TABLES.items():
        if THAI and table == "meta":
            columns += " from (select key, value from meta where key not like 'analyzer%')"
            ra, rb = (db.execute(f"select {columns}").fetchall() for db in (a, b))
        else:
            ra, rb = rows(a, table, columns), rows(b, table, columns)
        if ra == rb:
            print(f"same   {table:8} {len(ra)} rows")
            continue
        bad += 1
        only_a, only_b = sorted(set(ra) - set(rb)), sorted(set(rb) - set(ra))
        print(f"DIFFER {table:8} python {len(ra)} rows, rust {len(rb)}; only python {len(only_a)}, only rust {len(only_b)}")
        for r in only_a[:3]:
            print(f"   python: {str(r)[:400]}")
        for r in only_b[:3]:
            print(f"   rust:   {str(r)[:400]}")
    # the search index: every term, how many notes hold it and how often
    vocab = "create virtual table temp.v using fts5vocab(main, fts, 'col')"
    va, vb = (db.execute(vocab) and db.execute("select term, col, doc, cnt from temp.v order by 1, 2").fetchall()
              for db in (a, b))
    if va == vb:
        print(f"same   fts      {len(va)} terms by column")
    else:
        bad += 1
        only_a, only_b = sorted(set(va) - set(vb)), sorted(set(vb) - set(va))
        print(f"DIFFER fts      only python {len(only_a)}, only rust {len(only_b)}")
        for r in only_a[:5]:
            print(f"   python: {r}")
        for r in only_b[:5]:
            print(f"   rust:   {r}")
    a.close(), b.close()
    return bad


def git(root, *args):
    subprocess.run(["git", "-C", str(root), "-c", "user.name=parity", "-c", "user.email=parity@kb", *args],
                   check=True, capture_output=True)


def rounds(root):
    """Changes to a shelf, one round at a time: what a day of work does to it."""
    notes = sorted(p for p in Path(root).rglob("*.md") if ".git" not in p.parts)
    first, second, third = (notes + notes + notes)[:3]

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
    # seconds of its change), which depends on how fast each program ran: a full check sees it always
    yield "only a file's time moved, then a full check", nothing


def main():
    with tempfile.TemporaryDirectory() as tmp:
        py, rs, shelves = os.path.join(tmp, "py"), os.path.join(tmp, "rs"), None
        steps = []
        if SAMPLE:
            made = os.path.join(tmp, "sample")
            os.makedirs(made)
            print(f"a sample shelf of {sample_shelf(made)} notes")
            os.environ["KB_SHELVES"] = os.path.join(tmp, "sample-registry")
            Path(os.environ["KB_SHELVES"]).write_text(f"sample = {made}\n", "utf-8")
        if EDIT:        # never the user's shelves: a copy of each, with its git history
            import shutil
            registry = os.environ.get("KB_SHELVES") or str(Path.home() / ".config" / "kb" / "shelves")
            lines = []
            for line in Path(registry).read_text("utf-8").splitlines():
                name, sep, path = line.partition("=")
                if sep and not line.lstrip().startswith("#") and Path(path.strip()).is_dir():
                    copy = os.path.join(tmp, "shelves", name.strip())
                    shutil.copytree(path.strip(), copy, symlinks=True)
                    lines.append(f"{name.strip()} = {copy}")
                    steps += list(rounds(copy))
            shelves = os.path.join(tmp, "registry")
            Path(shelves).write_text("\n".join(lines) + "\n", "utf-8")
        t_py = build([sys.executable, str(ROOT / "bin" / "kb"), "index"], py, shelves)
        t_rs = build([RUST, "index"], rs, shelves)
        bad = compare(py, rs)
        print(f"python {t_py:.1f}s · rust {t_rs:.1f}s")
        for what, change in steps:
            change()
            how = ["index"] if "full check" in what else ["index", "--quick"]
            t_py = build([sys.executable, str(ROOT / "bin" / "kb"), *how], py, shelves)
            t_rs = build([RUST, *how], rs, shelves)
            print(f"-- after {what}")
            bad += compare(py, rs)
            print(f"python {t_py:.2f}s · rust {t_rs:.2f}s")
        sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
