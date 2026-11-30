"""kb dict. `--gaps` and `--eval` read gaps.tsv beside the index, which `kb find` writes: each of their cases has an
index of its own (`cache`), so that no other case's search is in it."""
import datetime
import os
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
OWN = {"cache": {}}     # an index of its own, nothing beside it yet


def gaps():
    """A gaps.tsv as searches would have left it over the last months, and lines no kb wrote."""
    # the kbs run with TZ=UTC; a recorded run fixes the day (KB_TODAY)
    today = datetime.date.fromisoformat(os.environ["KB_TODAY"]) if os.environ.get("KB_TODAY") \
        else datetime.datetime.now(datetime.timezone.utc).date()
    ago = lambda days: (today - datetime.timedelta(days=days)).isoformat()
    lines = [f"{ago(0)}\t0\tzzzunknown", f"{ago(3)}\t0\tZZZunknown", f"{ago(1)}\t0\t zzzunknown. ", f"{ago(30)}\t1\temial",
             f"{ago(31)}\t2\tweb site", f"{ago(31)}\t2\tweb  site", f"{ago(90)}\t0\tสต็อกติดล", f"{ago(91)}\t0\tan old question",
             f"{ago(2)}\t1\tอีเมล์", f"{ago(2)}\t2\trefund", f"{ago(5)}\t0\thaircut price", f"{ago(4)}\t0\tordrs apii retries",
             # what no kb wrote: no tab, one tab, no question, no date, a date that is none, tabs in the question
             "no tabs here", f"{ago(0)}\tonly-one-tab", f"{ago(0)}\t0\t", "", "\t0\tno date", "9999-99-99\t0\ta date that is none",
             f"{ago(0)}\t0\ta question\twith\ttabs", "yesterday\t0\tworded date",
             # line ends of other machines, and the marks Python's splitlines takes for one
             f"{ago(0)}\t0\tcrlf line\r", f"{ago(0)}\t0\tcr one\r{ago(0)}\t0\tcr two", f"{ago(0)}\t0\tform\x0cfeed",
             f"{ago(0)}\t0\tline separator\x1cfile separator"]
    # more questions than it lists (50), asked a different number of times: most asked first, then by the question
    lines += [f"{ago(k % 9)}\t0\tgap question {k:02}" for k in range(60) for _ in range(1 + k % 4)]
    # asked most: misspelt words the library has near spellings of, a question that finds notes now, Thai
    lines += [f"{ago(k)}\t{k % 3}\t{q}" for k in range(6) for q in ("emial", "อีเมล์  ค้าง", "refund", "ordrs apii retries", "ตัดรอ")]
    return "\n".join(lines) + "\n"


def cases(sample):
    # every group, and how the mined pairs agree with them
    yield from (["dict"], ["dict", "  "], ["dict", "--"], (["dict", "--eval"], "", OWN))
    # a word: known by a glossary, an alias, the notes' own pairs, the common lexicon, by its terms (retries), nearly
    # (emial), not at all; several meanings (bom); a blocked pair (cutoff, haircut); Thai and English; marks around it
    words = sample.finds + sample.names + [
        "Orders API", " cutoff ", "cutoff.", "(cutoff)", "`cutoff`", "cut off", "cut-off", "CUTOFF", "ตัดรอบ", "ตัดเงินซ้ำ", "ตัดบัตรซ้ำ",
        "อีเมล", "เว็บ", "เเต้ม", "web", "email", "e-mail", "website", "sla", "psp", "points", "loyalty points", "bill of materials",
        "byte order mark", "order cutoff", "scratchpad", "haircut", "hair cut", "double charge after pod restart", "bug-240",
        "retries", "retrying", "ordering", "emails", "pointz", "cutof", "cutofff", "อีเมล์", "ตัดรอ", "orders api", "zero​width",
        "it's", 'say "x"', "tab\there", "qc-<n>", "x410r", "QC-162", "n12345", "abc", "ab", "a b c d e f g", "ตัดรอบ (cutoff)",
        "price", "ราคา", "customer", "ลูกค้า", "server", "login", "backup"]
    yield from (["dict", w] for w in words)
    yield from (["dict", "cut", "off"], ["dict", "--", "--eval"], ["dict", "--", "--gaps"], ["dict", "cutoff", "--", "x"])
    # the words: an option it does not take, an option that is not where it is read
    yield from (["dict", "--bogus"], ["dict", "--help"], ["dict", "--json"], ["dict", "--json", "cutoff"], ["dict", "--eval", "x"],
                ["dict", "x", "--eval"], ["dict", "x", "--gaps"], ["dict", "--eval", "--eval"], ["dict", "--in", "shop", "cutoff"])
    # --gaps: none yet; what the searches of this run left; a file of several months
    spans = (["dict", "--gaps"], ["dict", "--gaps", "--days", "0"], ["dict", "--gaps", "--days", "1"], ["dict", "--gaps", "--days", "29"],
             ["dict", "--gaps", "--days", "30"], ["dict", "--gaps", "--days", "31"], ["dict", "--gaps", "--days", "90"],
             ["dict", "--gaps", "--days", "91"], ["dict", "--gaps", "--days", "100000"], ["dict", "--gaps", "--days", "๓๑"],
             ["dict", "--eval"])
    yield from ((argv, "", OWN) for argv in (["dict", "--gaps"], ["dict", "--gaps", "--days", "100000"]))
    yield [["find", "zzzunknown"], ["find", "emial"], ["find", "อีเมล์"], ["find", "ZZZunknown  now"], ["find", " zzzunknown. "],
           ["find", "--in", "general", "refund"], ["find", "refund"], ["find", "--json", "how is the shipping fee computed"],
           ["find", "\x1b[31mred\x1b[0m   alert"], ["dict", "--gaps"], ["dict", "--gaps", "--days", "0"], ["dict", "--eval"]], "", OWN
    yield from ((argv, "", {"cache": {"gaps.tsv": gaps()}}) for argv in spans)
    yield from ((argv, "", {"cache": {"gaps.tsv": text}}) for argv in spans[:1] + spans[-1:]
                for text in ("", "\n\n", "no question in it\n", "﻿9999-12-31\t0\tbyte order mark first\n"))
    # Left out: digits `int()` does not read (--days ²), a span that reaches before the year 1 (--days 800000) and a
    # gaps.tsv that is not UTF-8, where the Python kb stops with an error of Python's own
    yield from (["dict", "--gaps", "x"], ["dict", "--gaps", "--days"], ["dict", "--gaps", "--days", "x"], ["dict", "--gaps", "--days", "-1"],
                ["dict", "--gaps", "--days", "7", "x"], ["dict", "--gaps", "--json"], ["dict", "--gaps", "--"],
                ["dict", "--gaps", "--gaps"], ["dict", "--gaps", "--eval"], ["dict", "--gaps", "--days", ""])
    # the common lexicon: none, the one built in (named by where the Python kb has it: the Rust kb must be the one
    # built in this repository), one named the long way, one in the home folder
    for env, more in (({"KB_LEXICON": "off"}, OWN), ({"KB_LEXICON": ""}, OWN), ({"KB_LEXICON": f"{ROOT}//library/./lexicon.md"}, OWN),
                      ({"KB_LEXICON": "~/cache//lexicon.md"}, {"cache": {"lexicon.md": "- cutoff = cut-off = closing time : when it closes\n"}}),
                      ({"KB_LEXICON": "/nonexistent/lexicon.md"}, OWN)):
        yield from ((argv, "", {"env": env, **more}) for argv in (["dict"], ["dict", "cutoff"], ["dict", "web"], ["dict", "--eval"]))
    # no shelf registered: nothing of the library's own
    none = {"KB_SHELVES": "/nonexistent/kb/shelves"}
    yield from ((argv, "", {"env": env, **OWN}) for env in (none, {**none, "KB_LEXICON": "off"})
                for argv in (["dict"], ["dict", "cutoff"], ["dict", "--eval"], ["dict", "--gaps"]))
