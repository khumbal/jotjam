"""What everything else stands on: the constants, the shelves' registry, a note's frontmatter and files."""

import functools
import os
import re
import stat
import sys
from pathlib import Path


REGISTRY = Path(os.environ.get("KB_SHELVES") or Path.home() / ".config" / "kb" / "shelves")
ROOT_FILES = {"README.md", "AGENTS.md"}
SHELF_NAME = re.compile(r"[a-z0-9][a-z0-9-]*")
LINK = re.compile(r"\[\[([^\]|#]+)(?:#[^\]|]*)?(?:\|[^\]]*)?\]\]")
WORD = re.compile(r"[0-9A-Za-z_\u0e00-\u0e7f][0-9A-Za-z_.\-\u0e00-\u0e7f]*")
THAI = re.compile(r"[\u0e00-\u0e7f]")
CONTROL = re.compile(r"[\x00-\x08\x0b-\x1f\x7f-\x9f"
                     r"\u2028\u2029\u202a-\u202e\u2066-\u2069\u200e\u200f\u061c\u2060-\u2064"
                     r"\ufeff\u206a-\u206f\ufff9-\ufffb\u180e]")
DEFUSED = "[\u200b["
SECTION = re.compile(r"^## (\d{4}-\d{2}-\d{2}) · from ", re.M)
THAI_RUN = re.compile(r"[\u0e00-\u0e7f]+")
LATIN = re.compile(r"[0-9a-z_]+")
CODE_FENCE = re.compile(r"^(`{3,}|~{3,}).*?^\1[ \t]*$", re.S | re.M)
FENCE_END = re.compile(r"^---[ \t]*$", re.M)
CONTEXT_BUDGET = 4_000     # tokens (estimated) for `kb context` unless --budget says otherwise


def fail(message, code=64):
    print(f"kb: {message}", file=sys.stderr)
    return code


def clean(text):
    """Text an agent wrote, safe to show the owner: no terminal escapes, Unix line ends."""
    return CONTROL.sub("", text.lstrip("\ufeff").replace("\r\n", "\n"))


# shelves

def registry():
    """The file that lists the shelves ($KB_SHELVES, else ~/.config/kb/shelves)."""
    return REGISTRY


@functools.cache
def shelves():
    """name → path, in the registry's order; a line that names no folder is skipped, `#` starts a comment line."""
    out = {}
    if REGISTRY.is_file():
        for line in REGISTRY.read_text("utf-8").splitlines():
            if line.lstrip().startswith("#"):
                continue
            name, sep, path = line.partition("=")
            name, path = name.strip(), Path(os.path.expanduser(path.strip()))
            if sep and SHELF_NAME.fullmatch(name) and path.is_dir():
                out[name] = path
    return out


def split_ref(ref):
    """`shelf:rest` → (shelf, rest) when shelf is registered, else (None, ref)."""
    head, sep, rest = ref.partition(":")
    return (head, rest) if sep and head in shelves() else (None, ref)


# notes

def unquote(value):
    value = value.strip()
    if len(value) >= 2 and value[0] == value[-1] == '"':
        return re.sub(r'\\(["\\])', r"\1", value[1:-1])
    if len(value) >= 2 and value[0] == value[-1] == "'":
        return value[1:-1]
    return value


def parse(text):
    """Flat `key: value` frontmatter, lists inline `[a, b]` or as `- item` lines (Obsidian's form); the body."""
    text = text.lstrip("\ufeff").replace("\r\n", "\n")
    meta = {}
    if not text.startswith("---\n"):
        return meta, text
    end = FENCE_END.search(text, 4)
    if not end:
        return meta, text
    last = None
    for line in text[4:end.start()].splitlines():
        item = re.match(r"^\s*-\s+(.*)$", line)
        if item and last is not None:
            if not isinstance(meta[last], list):
                meta[last] = [] if meta[last] == "" else [meta[last]]
            meta[last].append(unquote(item.group(1)))
            continue
        key, sep, value = line.partition(":")
        if not sep or not key.strip() or line[:1].isspace():
            continue
        value = value.strip()
        if value.startswith("[") and value.endswith("]"):
            value = [unquote(v) for v in value[1:-1].split(",") if v.strip()]
        else:
            value = unquote(value)
        last = key.strip()
        meta[last] = value
    return meta, text[end.end():].lstrip("\n")


def as_list(value):
    if not value:
        return []
    return value if isinstance(value, list) else [value]


def is_note(root, path):
    """A note: a .md inside the shelf, not its README / AGENTS, not under a dot or underscore folder."""
    parts = path.relative_to(root).parts
    return path.suffix == ".md" and not (len(parts) == 1 and parts[0] in ROOT_FILES) \
        and not any(p.startswith((".", "_")) for p in parts[:-1])


def is_note_rel(rel):
    """The same rule on a shelf-relative path as git prints it."""
    parts = rel.split("/")
    return rel.endswith(".md") and not (len(parts) == 1 and parts[0] in ROOT_FILES) \
        and not any(p.startswith((".", "_")) or p in ("", "..") for p in parts[:-1])


def walk(root):
    """(rel, path, stat) of each note of a shelf, by rel: regular .md files only, never through a symlink (to a file
    or a folder), never under a dot or underscore folder, not the shelf's README / AGENTS."""
    base, out = str(root.resolve()), []
    for here, dirs, files in os.walk(base):
        dirs[:] = [d for d in dirs if not d.startswith((".", "_"))]
        prefix = os.path.relpath(here, base).replace(os.sep, "/")
        prefix = "" if prefix == "." else prefix + "/"
        for f in files:
            if not f.endswith(".md") or (not prefix and f in ROOT_FILES):
                continue
            full = os.path.join(here, f)
            st = os.lstat(full)
            if stat.S_ISREG(st.st_mode):
                out.append((prefix + f, os.path.join(str(root), prefix + f), st))
    return sorted(out, key=lambda x: x[0])


def note_path(root, path):
    """True when `path` is a note path of the shelf at `root`, with no way out of it."""
    real, base = path.resolve(), root.resolve()
    return real.is_relative_to(base) and len(real.relative_to(base).parts) >= 1 and is_note(base, real)


def slug(title):
    s = re.sub(r"[^\w\u0e00-\u0e7f.-]+", "-", title.strip()).strip("-.")
    return s or "note"


BARE_LINK = re.compile(r"^((?:[A-Za-z_][\w-]*:|\s*-)[ \t]*)(\[\[[^\n]*\]\])[ \t]*$", re.M)   # YAML reads it as a list
