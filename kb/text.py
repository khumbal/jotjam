"""How text becomes terms: normalising, stemming, Thai pieces and words, mined pairs, a note's analysis."""

import hashlib
import os
import re
import sys
from collections import Counter
from pathlib import Path

from .base import CODE_FENCE, LATIN, LINK, THAI, THAI_RUN, WORD, as_list, parse


SECTION_LINE = re.compile(r"^## (\d{4}-\d{2}-\d{2}) · from (.*)$", re.M)
GLOSSARY_ITEM = re.compile(r"^[ \t]*(?:[-*+][ \t]+)?(.+?)[ \t]*$")
DEFINED_AS = re.compile(r"[ \t]+(?::|—|–)[ \t]+")


# how text becomes terms

def words(text):
    return {w.lower() for w in WORD.findall(text)}


def stem(w):
    """A light English stem, so retries / retrying / retry meet; short words and non-letters stay as they are."""
    if len(w) <= 4 or not w.isalpha():
        return w
    for end, put in (("ies", "y"), ("ied", "y"), ("sses", "ss"), ("ing", ""), ("ed", ""), ("es", ""), ("s", "")):
        if w.endswith(end) and len(w) - len(end) >= 3 and not (end == "s" and w.endswith(("ss", "us", "is"))) \
                and not (end == "ed" and w.endswith("eed")):
            w = w[:-len(end)] + put
            break
    return w[:-1] if w.endswith("e") and len(w) > 4 else w


def grams(run):
    """Thai has no spaces between words: a run of Thai is matched by its three-letter pieces."""
    return [run] if len(run) <= 3 else [run[i:i + 3] for i in range(len(run) - 2)]


ZERO_WIDTH = re.compile("[\u200b-\u200d\u2060\ufeff\u00ad]")
TONE_FIRST = re.compile("([\u0e48-\u0e4b])([\u0e31\u0e34-\u0e37\u0e47])")
DOUBLED = re.compile("([\u0e31-\u0e3a\u0e47-\u0e4e])\\1+")


def norm(text):
    """Thai typed many ways reads one way: no zero-width or soft-hyphen marks, ํา as ำ, เเ as แ, a tone mark after the
    vowel above it, no doubled marks. Both the notes and the questions pass through it."""
    text = ZERO_WIDTH.sub("", text).replace("\u0e4d\u0e32", "\u0e33").replace("\u0e40\u0e40", "\u0e41")
    return DOUBLED.sub(r"\1", TONE_FIRST.sub(r"\2\1", text))


def units(text):
    """The query's units: one English word (and its parts) or one Thai run, each a list of terms."""
    out = []
    for w in WORD.findall(norm(text).lower()):
        for run in THAI_RUN.findall(w):
            out.append(grams(run))
        for part in LATIN.findall(THAI_RUN.sub(" ", w)):
            out.append([stem(part)])
        latin = THAI_RUN.sub("", w).strip(".-")
        if latin and not LATIN.fullmatch(latin):
            out.append([latin])
    return out


def terms(text):
    return [t for u in units(text) for t in u]


# words that say how a question is asked, not what it is about: left out of a search (never out of the index)
STOP_EN = set("""a an the of to in on at by for with from as and or but if then than so not no is are was were be been
being do does did done can could will would shall should may might must have has had i you he she it we they me us
them my your our their this that these those what which who whom whose when where why how there here about into over
under again more most some any all each other such only own same too very just also please""".split())
STOP_TH = set("""ที่ และ ของ ใน การ ความ เป็น มี จะ ให้ ว่า แล้ว ก็ กับ จาก โดย ต้อง ได้ ไหม มั้ย หรือ ทำไม อย่างไร ยังไง
ทำยังไง ทำอย่างไร อะไร ไร เมื่อไหร่ เมื่อไร ที่ไหน ไหน ใคร บ้าง ครับ ค่ะ คะ นะ หน่อย ช่วย อยาก ขอ เรา ผม ฉัน""".split())
STOP_TERMS = {stem(w) for w in STOP_EN}


def is_stop(unit):
    """A unit of a question that is only how it is asked (of, can, ทำไม, ยังไง)."""
    if THAI.search(unit[0]):
        return (unit[0] + "".join(g[-1] for g in unit[1:])) in STOP_TH
    return len(unit) == 1 and unit[0] in STOP_TERMS


def phrase(text):
    return " ".join(norm(str(text)).lower().split()).strip(" .,;:`*_\"'()")


BLOCK_LINE = re.compile(r"^[ \t]*(?:[-*+][ \t]+)?([^=!\n]{1,80}?)[ \t]*!=[ \t]*([^=!\n]{1,80}?)[ \t]*$", re.M)


def glossary_entries(body):
    """(groups, blocks) of a glossary note. A line `a = b = c` says the words mean the same; ending it with
    ` : what it means` (or ` — `) defines them, and a line `term : what it means` defines a word alone. A line
    `a != b` says two words never mean the same, whatever else says so. Lines inside code fences are examples; a
    word is at most 80 letters, so prose is not taken for an entry. Groups are (words, definition)."""
    text = CODE_FENCE.sub("", body)
    blocks = BLOCK_LINE.findall(text)
    groups = []
    for line in BLOCK_LINE.sub("", text).splitlines():
        m = GLOSSARY_ITEM.match(line)
        if not m or line.lstrip().startswith(("#", ">", "|")):
            continue
        parts = DEFINED_AS.split(m.group(1), 1)
        head, meaning = (parts[0].strip(), parts[1]) if len(parts) == 2 else (m.group(1).strip(), "")
        words_ = [w for w in head.split("=")] if "=" in head else ([head] if meaning else [])
        if not words_ or len(meaning) > 500 or any(
                not w.strip() or len(w.strip()) > 80 or len(w.split()) > 6 for w in words_):
            continue      # a word of six words at most: a sentence that happens to hold `=` is not an entry
        groups.append((words_, " ".join(meaning.split())))
    return groups, blocks


# words a note itself says mean the same (mined, not confirmed: they count less and reach one step only)

STOP = {"the", "a", "an", "of", "and", "or", "for", "to", "in", "on", "at", "by", "with", "is", "are", "be", "as",
        "from", "see", "e.g", "i.e", "eg", "ie"}
DEF_PAREN = re.compile(r"[(（][ \t]*([^()（）\n]{1,60}?)[ \t]*[)）]")
DEF_WORDS = re.compile(r"[ \t]*(หรือที่เรียกว่า|หรือเรียกว่า|เรียกอีกอย่างว่า|ย่อมาจาก|"
                       r"also known as|a\.k\.a\.|aka|stands for|short for)[ \t]*", re.I)
STRONG_WORDS = {"ย่อมาจาก", "stands for", "short for"}


def is_acronym(text):
    return bool(re.fullmatch(r"[A-Z][A-Z0-9&]{1,7}s?", text))


def spells(words_, acronym):
    """The words' initials spell the acronym, with or without its small words (SLA, MTTR, POS)."""
    a = (acronym[:-1] if acronym.endswith("s") else acronym).lower()    # APIs → api; POS stays pos
    return bool(words_) and words_[0].lower() not in STOP and a in (
        "".join(w[0] for w in words_ if w.lower() not in STOP).lower(), "".join(w[0] for w in words_).lower())


SENTENCE = re.compile(r".*[.,;:!?)\]][ \t]+")


def latin_tail(text, most=4):
    """The last English words before a point, within its sentence (at most `most`, no stop word first), or ''. An
    acronym last is taken alone."""
    text = SENTENCE.sub("", text.rstrip(" \t,;:"))
    m = re.search(r"([A-Za-z][\w'-]*(?:[ \t]+[A-Za-z][\w'-]*){0,%d})[ \t]*$" % (most - 1), text)
    ws = m.group(1).split() if m else []
    if ws and is_acronym(ws[-1]) and most > 1 and not all(is_acronym(w) for w in ws):
        return ws[-1]
    while ws and ws[0].lower() in STOP:
        ws = ws[1:]
    return " ".join(ws)


def latin_head(text, most=4):
    m = re.match(r"[ \t]*([A-Za-z][\w'-]*(?:[ \t]+[A-Za-z][\w'-]*){0,%d})" % (most - 1), text)
    ws = m.group(1).split() if m else []
    while ws and ws[-1].lower() in STOP:
        ws = ws[:-1]
    return " ".join(ws)


def thai_end(text, analyzer, last):
    """The Thai word at the end (`last`) or start of a text: without a word cutter, a run of ten letters or fewer
    whole; with one, its last (first) word, joined by the word beside it when it is three letters or fewer and that
    one is no stop word (ระบบ|จะ|ตัด|รอบ → ตัดรอบ, ใน|คิว → คิว); '' when it cannot tell."""
    text = text.rstrip(" \t,;:") if last else text.lstrip(" \t,;:")
    m = re.search(r"([\u0e00-\u0e7f]+)$", text) if last else re.match(r"([\u0e00-\u0e7f]+)", text)
    if not m:
        return ""
    run = norm(m.group(1))
    if analyzer is None:
        return run if len(run) <= 10 else ""
    ws = analyzer.cut_run(run)
    if not last:
        ws = ws[::-1]
    if not ws or ws[-1] in analyzer.stopwords:
        return ""
    pick = ws[-1:]
    if len(ws[-1]) <= 3 and len(ws) > 1 and ws[-2] not in analyzer.stopwords:
        pick = ws[-2:]
    return "".join(pick if last else pick[::-1])


def term_of(text):
    """A dictionary word from mined text, or '' when it is not one: 2–40 letters, at most five words, no path,
    URL, file name, number or code."""
    t = phrase(text)
    if not (2 <= len(t) <= 40) or len(t.split()) > 5:
        return ""
    if re.search(r"https?:|[/\\:@#=<>{}\[\]|]|\.\w{1,4}$|^[\d\s.,:-]+$", t):
        return ""
    return t


def mine_pairs(body, analyzer=None):
    """Pairs of words a note itself says mean the same, as (a, b, kind):
    `ตัดรอบ (cutoff)` and `cutoff (ตัดรอบ)` (paren: Thai and English side by side), `SLA (service level agreement)`
    and back (abbr: the initials spell it), `X หรือที่เรียกว่า Y` / `X aka Y` (aka), `X ย่อมาจาก Y` / `X stands for Y`
    (stands). Code is left out."""
    text = re.sub(r"`[^`\n]*`", " ", CODE_FENCE.sub("", body))
    out = []
    for line in text.splitlines():
        for m in DEF_PAREN.finditer(line):
            inner, left = m.group(1).strip(), line[:m.start()]
            found = None
            if is_acronym(inner):
                ws = SENTENCE.sub("", left.rstrip(" \t,;:")).split()[-8:]
                found = next(((" ".join(ws[k:]), inner, "abbr") for k in range(len(ws)) if spells(ws[k:], inner)),
                             None)
            elif is_acronym(latin_tail(left, 1)) and spells(inner.split(), latin_tail(left, 1)):
                found = (latin_tail(left, 1), inner, "abbr")
            elif THAI.search(inner) and not re.search("[A-Za-z]", inner) and not THAI.search(left[-1:] or "x"):
                found = (latin_tail(left), inner, "paren")
            elif re.search("[A-Za-z]", inner) and not THAI.search(inner) and THAI.search(left.rstrip()[-1:] or "x"):
                found = (thai_end(left, analyzer, True), inner, "paren")
            if found:
                out.append(found)
        for m in DEF_WORDS.finditer(line):
            left, right, word = line[:m.start()], line[m.end():], m.group(1).lower()
            a = thai_end(left, analyzer, True) if THAI.search(left.rstrip()[-1:] or "x") else latin_tail(left)
            b = thai_end(right, analyzer, False) if THAI.search(right.lstrip()[:1] or "x") else latin_head(right, 6)
            kind = "stands" if word in STRONG_WORDS else "aka"
            if (is_acronym(a) and spells(b.split(), a)) or (is_acronym(b) and spells(a.split(), b)):
                kind = "abbr"
            out.append((a, b, kind))
    pairs = []
    for a, b, kind in out:
        a, b = term_of(a), term_of(b)
        if a and b and a != b:
            pairs.append((a, b, kind))
    return list(dict.fromkeys(pairs))


class Analyzer:
    """How a note's text becomes index terms (extension point 1). Its name and version are kept in the index: an
    index made by another analyzer is rebuilt, never read with the wrong terms. This one needs nothing outside
    Python: English words lightly stemmed, Thai by three-letter pieces."""
    name, version = "kb", 2

    def words(self, text):
        """Thai words of the text, for an analyzer that can cut Thai into words; this one cannot."""
        return []

    def cut_run(self, run):
        return []

    def translit(self, words_):
        """(Thai, English) pairs of loanwords among the words, from a transliteration table; this one has none."""
        return []


class ThaiWords(Analyzer):
    """Plan B: PyThaiNLP's newmm cuts Thai into words, with the library's own Thai names and glossary words added to
    its dictionary. Used only while indexing; a search never imports it (see Library.thai_query)."""
    name, version = "kb+pythainlp", 2

    def __init__(self, extra=()):
        from pythainlp.corpus import thai_words
        from pythainlp.tokenize import word_tokenize
        from pythainlp.util import dict_trie
        self.cut = word_tokenize
        from pythainlp.corpus import thai_stopwords
        self.trie = dict_trie(set(thai_words()) | {norm(w) for w in extra if THAI.search(w)})
        self.stopwords = set(thai_stopwords())
        try:   # Wannaphong's Thai–English transliteration dictionary, shipped with PyThaiNLP
            from pythainlp.corpus.th_en_translit import TRANSLITERATE_DICT, TRANSLITERATE_EN
            self.table = {norm(k): [phrase(e) for e in v[TRANSLITERATE_EN]] for k, v in TRANSLITERATE_DICT.items()}
        except (ImportError, KeyError, TypeError, AttributeError):
            self.table = {}

    def cut_run(self, run):
        return [w for w in self.cut(norm(run), custom_dict=self.trie, engine="newmm", keep_whitespace=False)
                if THAI.search(w)]

    def words(self, text):
        out = []
        for run in THAI_RUN.findall(norm(text).lower()):
            out += self.cut_run(run)
        return out

    def translit(self, words_):
        """ออร์เดอร์ → order, เซิร์ฟเวอร์ → server: loanwords, by the table (about 3,800 words)."""
        return [(w, e) for w in sorted(set(words_)) for e in self.table.get(w, []) if term_of(e)]


def thai_available():
    if os.environ.get("KB_THAI", "") == "off":
        return False
    import importlib.util
    try:
        return importlib.util.find_spec("pythainlp") is not None
    except (ImportError, ValueError):
        return False


ANALYZERS = {Analyzer.name: Analyzer, ThaiWords.name: ThaiWords}


# what is drawn from a note beyond its words (extension point 2): kind → (version, extract(meta, body))

REF = re.compile(r"(?<![\w/])(?:[A-Z][A-Z0-9]{1,9}-\d{1,7}|[\w.-]*![0-9]{1,7}|MR-?\d{1,7}|PR-?\d{1,7})(?![\w-])")


def refs_in(meta, body):
    """Ticket and merge-request ids a note mentions (BUG-12, PAY-1043, orders-api!34, MR-7): two notes that mention
    the same one are about the same piece of work."""
    text = body + " " + " ".join(str(v) for v in as_list(meta.get("sources")))
    return sorted({m.group(0).upper().lstrip(".-") for m in REF.finditer(CODE_FENCE.sub("", text))
                   if not m.group(0).startswith("!")})


ENRICHERS = {"ref": (1, refs_in)}


def analyze(item):
    """Everything the index keeps of one note file, worked out apart from the index (so many can run at once):
    (rel, error) when the file cannot be read, else (rel, dict)."""
    rel, full, known = item
    try:
        raw = Path(full).read_bytes()
        st = os.lstat(full)
    except OSError as e:
        return rel, str(e)
    digest = hashlib.sha1(raw).hexdigest()
    if digest == known:
        # the same text, only the file's stat moved (extension point 3: nothing is worked out again)
        return rel, {"same": True, "mtime": st.st_mtime_ns, "size": st.st_size, "ino": st.st_ino, "hash": digest}
    text = raw.decode("utf-8", errors="replace")
    meta, body = parse(text)
    stem_ = rel.rsplit("/", 1)[-1].removesuffix(".md")
    title = str(meta.get("title") or stem_)
    aliases = [str(a) for a in as_list(meta.get("aliases")) if str(a).strip()]
    codes = [str(c) for c in as_list(meta.get("codes")) if str(c).strip()]   # found by, never a name or a synonym
    names = sorted({n.lower() for n in [stem_, title, *aliases] if n})
    tags = sorted({str(t).lower().lstrip("#") for t in as_list(meta.get("tags"))})
    values = " ".join(str(v) for value in meta.values() for v in as_list(value))
    links = [m.strip() for m in LINK.findall(values + "\n" + body)]
    marks = list(SECTION_LINE.finditer(body))
    sections = []
    for k, m in enumerate(marks):
        end = marks[k + 1].start() if k + 1 < len(marks) else len(body)
        first = next((l.strip() for l in body[m.end():end].splitlines() if l.strip()), "")
        sections.append((m.group(1), m.group(2).strip(), first[:200]))
    groups, blocks = ([([title, *aliases], "", "shelf")] if aliases else []), []
    if "glossary" in tags or stem_ == "glossary":     # a glossary by its tag, or by its file name
        more, blocks = glossary_entries(body)
        groups += [(g, meaning, "folder") for g, meaning in more]
    groups = [(ws, meaning, kind) for ws, meaning, kind in (
        ([w for w in dict.fromkeys(phrase(x) for x in g) if len(w) >= 2 and terms(w)], meaning, kind)
        for g, meaning, kind in groups) if ws]
    blocks = [(phrase(a), phrase(b)) for a, b in blocks if phrase(a) and phrase(b) and phrase(a) != phrase(b)]
    body_terms = terms(body)
    name_terms = terms(" ".join([title, *aliases, stem_, *codes]))
    weight = Counter(body_terms)
    for t in name_terms:
        weight[t] += 3
    analyzer = current_analyzer()
    thai = analyzer.words(body + "\n" + " ".join(names + codes))
    pairs = mine_pairs(body, analyzer if isinstance(analyzer, ThaiWords) else None)
    pairs += [(a, b, "translit") for a, b in analyzer.translit(thai)]
    return rel, {
        "mtime": st.st_mtime_ns, "size": st.st_size, "ino": st.st_ino, "hash": digest,
        "title": title, "meta": meta, "names": names, "tags": tags, "links": links,
        "dates": [str(meta.get("as_of") or "")] + [s[0] for s in sections], "sections": sections, "groups": groups,
        "pairs": pairs, "blocks": blocks,
        "sources": sorted({re.sub(r":\d+(?:-\d+)?$", "", str(v).strip().lower())
                           for v in as_list(meta.get("sources")) if str(v).strip()}),
        "derived": {kind: (version, fn(meta, body)) for kind, (version, fn) in ENRICHERS.items()},
        "fts": (" ".join(name_terms), " ".join(terms(" ".join(tags))), " ".join(body_terms), " ".join(thai)),
        "thai": sorted(set(thai)),
        "top": " ".join(t for t, _ in weight.most_common(12)),
    }


ANALYZER_NOW = None
ANALYZER_SPEC = (Analyzer.name, list)


def start_worker(name, extra):
    """Say which analyzer to use; it is set up on the first note that needs working out (PyThaiNLP's dictionary
    takes a moment to load, and a run that finds nothing changed should not pay for it)."""
    global ANALYZER_NOW, ANALYZER_SPEC
    ANALYZER_NOW, ANALYZER_SPEC = None, (name, extra if callable(extra) else (lambda: extra))


def current_analyzer():
    global ANALYZER_NOW
    if ANALYZER_NOW is None:
        name, extra = ANALYZER_SPEC
        try:
            ANALYZER_NOW = ANALYZERS[name](extra()) if name != Analyzer.name else Analyzer()
        except ImportError:
            print(f"kb: {name} cannot be loaded here: Thai is indexed by pieces only", file=sys.stderr)
            ANALYZER_NOW = Analyzer()
    return ANALYZER_NOW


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
