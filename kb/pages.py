"""Maps of the library: one note's ties, the health of each folder, the tree of a scope; text and HTML."""

import hashlib
import json
import re
from pathlib import Path

from .base import clean, fail, slug
from .index import index_path, library, where_scope
from .common import (
    age_days,
    attr,
    bad_in,
    emit_json,
    flag,
    free_text,
    is_reference,
    note_json,
    option,
    scoped,
    stale_days,
)
from .graph import Graph, summary
from .context import route_line, route_of
from .read import MAP_BRANCHES, MAP_SIZE, not_one
from .lint import problems


def map_of(lib, g, n):
    """({center, branches}, the neighbour notes): each neighbour on the branch of its strongest kind of tie, the
    others said beside it. A branch's `kind` is the reason prefix its notes share."""
    rank = {prefix: i for i, (prefix, _) in enumerate(MAP_BRANCHES)}
    branches, near = {}, []
    for m, w, why in g.related(n, similar=5)[:MAP_SIZE]:
        reasons = list(dict.fromkeys(why))
        kind = min((prefix for r in reasons for prefix, _ in MAP_BRANCHES if r.startswith(prefix)), key=rank.get)
        branches.setdefault(kind, []).append(note_json(m, weight=round(w, 3), why=reasons))
        near.append(m)
    center = note_json(n, tags=sorted(n.tags), route=route_line(route_of(lib, g, n)))
    label = dict(MAP_BRANCHES)
    return {"center": center, "branches": [{"label": label[kind], "kind": kind.strip(), "notes": branches[kind]}
                                          for kind in sorted(branches, key=rank.get)]}, near


MERMAID_UNSAFE = re.compile(r"[\[\](){}\"`<>#;:]+")


def mermaid_say(text):
    return " ".join(MERMAID_UNSAFE.sub(" ", clean(str(text))).split())[:80] or "-"


def map_mermaid(m):
    """A map as a Mermaid mind map, fenced, for a markdown note (Obsidian draws it)."""
    lines, k = ["```mermaid", "mindmap", f"  root(({mermaid_say(m['center']['title'])}))"], 0
    for b in m["branches"]:
        lines.append(f"    {mermaid_say(b['label'])}")
        for x in b["notes"]:     # one id per node, counted over the whole map
            lines.append(f"      n{k}[{mermaid_say(x['title'])}]")
            k += 1
    return "\n".join(lines + ["```"])


HTML_CSS = """
:root { --bg:#f6f6f4; --card:#fff; --ink:#1c1c1a; --mute:#6b6b66; --line:#e2e2dd; --accent:#2b59c3; --warn:#b42318;
        --sunk:#f1f1ee; }
@media (prefers-color-scheme: dark) { :root { --bg:#111214; --card:#1a1b1e; --ink:#ececf1; --mute:#9a9aa3;
        --line:#2c2d31; --accent:#7aa2ff; --warn:#ff7b72; --sunk:#141518; } }
* { box-sizing:border-box; }
body { margin:0; padding:16px; background:var(--bg); color:var(--ink);
       font:14px/1.5 -apple-system, "Sukhumvit Set", "Noto Sans Thai", system-ui, sans-serif; }
h1 { font-size:18px; margin:0 0 4px; } .mute { color:var(--mute); }
a { color:var(--accent); text-underline-offset:3px; }     /* an underscore stays visible under the line */
.card { background:var(--card); border:1px solid var(--line); border-radius:10px; padding:10px 14px; min-width:0; }
.trail { font-size:15px; margin:0 0 12px; overflow-wrap:anywhere; } .trail:empty { display:none; }
.map { display:grid; grid-template-columns:minmax(0,1fr) minmax(220px,320px) minmax(0,1fr); align-items:center;
       position:relative; }
.side { display:grid; gap:12px; min-width:0; } .left .card { margin-right:48px; } .right .card { margin-left:48px; }
.center { border:2px solid var(--accent); text-align:center; overflow-wrap:anywhere; z-index:1; }
.center h2 { font-size:17px; margin:2px 0; } .sub { font-size:12px; color:var(--mute); overflow-wrap:anywhere; }
.branch h3 { font-size:13px; margin:0 0 4px; }
.item { padding:3px 0; overflow-wrap:anywhere; } .item .sub { display:block; }
.lines { position:absolute; inset:0; width:100%; height:100%; pointer-events:none; overflow:visible; }
.lines path { fill:none; stroke:var(--mute); stroke-width:1.2; }
@media (max-width:899px) { .map { grid-template-columns:minmax(0,1fr); gap:12px; } .center { order:-1; }
  .left .card, .right .card { margin:0; } .lines { display:none; } }
.route { text-align:left; margin-top:4px; } .route summary { cursor:pointer; text-align:center; }
.piece { white-space:nowrap; } .group { margin-top:6px; } .group .item { padding-left:12px; }
.scroll { overflow-x:auto; max-width:100%; }
/* a list, not a table: no box, so short rows on a wide screen leave no empty card */
.card.tree { background:none; border:0; padding:4px 0; }
/* what a folder holds sits a step in from its name */
.tree details > :not(summary) { margin-left:16px; }
.tree summary { cursor:pointer; padding:3px 0; overflow-wrap:anywhere; }
.tree .leaf { padding:2px 0 2px 14px; overflow-wrap:anywhere; }     /* in line with a folder's name */
/* a date is one piece the line may break before, never inside, so it never drags the title's last word along; the
   space before it (in the markup) goes when it wraps, so a wrapped date starts where the title does */
.tree .leaf .sub { display:inline-block; white-space:nowrap; }
.tree summary::marker { color:var(--mute); }
/* separate borders: a sticky cell carries its own, so nothing scrolled under it shows at its edge */
table { border-collapse:separate; border-spacing:0; font-size:13px; }
th, td { border:solid var(--line); border-width:0 1px 1px 0; padding:6px 10px; text-align:right; vertical-align:top; }
tr > :first-child { border-left-width:1px; } thead th { border-top-width:1px; }
/* on a wide screen the table spans the card, the room left going to an empty last column, so a count stays by its
   folder and an opened list has the width */
.fill { display:none; }
th:first-child, td:first-child { text-align:left; position:sticky; left:0; z-index:1; background:var(--card);
  min-width:min(160px, 40vw); max-width:min(420px, 40vw); overflow-wrap:break-word; }
@media (max-width:899px) { th:first-child, td:first-child { box-shadow:4px 0 4px -3px rgba(0, 0, 0, .25); } }
@media (min-width:900px) { table { width:100%; }
  .fill { display:table-cell; width:100%; border:0; background:none; padding:0; }
  /* a folder on one line, as wide as it is (Chrome breaks at a <wbr> even under nowrap) */
  td:first-child, th { white-space:nowrap; } th:first-child, td:first-child { max-width:none; }
  td:first-child wbr { display:none; } }
thead th { background:var(--card); font-weight:600; }
td.hit { cursor:pointer; } td.hit small { display:block; font-size:11px; }
td.hit[aria-expanded="true"] { outline:2px solid var(--ink); outline-offset:-2px; }
tr.open td, tr.fold td { position:static; max-width:none; background:var(--sunk); text-align:left; white-space:normal;
  box-shadow:none; }
.fold button { font:inherit; color:var(--accent); background:none; border:0; padding:0; cursor:pointer; }
td .list { position:sticky; left:0; max-width:calc(100vw - 64px); }     /* in view however the table scrolls */
.open .grid { display:grid; grid-template-columns:repeat(auto-fill, minmax(200px, 1fr)); gap:2px 16px;
  margin-top:4px; overflow-wrap:anywhere; max-height:50vh; overflow-y:auto; }
.key { margin:6px 0 10px; font-size:13px; } .key div { margin:2px 0; } .key summary { cursor:pointer; }
.swatch { display:inline-block; width:12px; height:12px; border-radius:3px; vertical-align:-1px; margin:0 2px 0 8px; }
@media (max-width:599px) { th, td { padding:4px 6px; } table { font-size:12px; } }
"""


def html_page(title, body, data=None, script=""):
    """A page whole in one file, nothing fetched: its data in a JSON block no note's text can close."""
    blob = json.dumps(data, ensure_ascii=False).replace("<", "\\u003c") if data is not None else "null"
    return (f'<!doctype html>\n<html lang="th"><head><meta charset="utf-8"><meta name="viewport" '
            f'content="width=device-width, initial-scale=1"><title>{attr(title)}</title><style>{HTML_CSS}</style>'
            f'</head><body>{body}<script type="application/json" id="data">{blob}</script><script>{script}</script>'
            f"</body></html>")


def write_page(name, page):
    """A page goes beside the index (the cache, never a shelf: it carries the notes' words); its path is printed.
    With KB_CACHE=off there is no cache, so the page itself is printed."""
    at = index_path()
    if at == ":memory:":
        print(page)
        return
    # a file name is 255 bytes at most: the slug is cut at 200 (whole letters); the hash keeps apart two names the
    # slug or the cut would join
    stem = slug(name).encode()[:200].decode(errors="ignore")
    path = Path(at).parent / "pages" / f"{stem}-{hashlib.sha1(name.encode()).hexdigest()[:8]}.html"
    path.parent.mkdir(exist_ok=True)
    path.write_text(page, "utf-8")
    print(path)


MAP_JS = r"""
const MAPS = JSON.parse(document.getElementById("data").textContent), TRAIL = [];
const esc = s => String(s ?? "").replace(/[&<>"]/g, c => ({"&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;"})[c]);
const go = ref => MAPS[ref] ? `<a href="#" data-ref="${esc(ref)}">` : "<span>";
const end = ref => MAPS[ref] ? "</a>" : "</span>";
const named = w => w.replace(/\[\[([^\]|]*)(?:\|[^\]]*)?\]\]/g, "“$1”");
// the branches whose notes gather under the value they share, and how that line reads
const SHARED = { "via": "via ", "also mentions": "both mention ", "also cites": "both cite " };
// reason prefixes of MAP_BRANCHES (bin/kb): a branch's heading says SAID's already; a LISTS reason comes once per
// value, so it is said once, where its first value stands (`why` is strongest first), the values joined
const SAID = ["linked from", "links to", "similar"], LISTS = Object.keys(SHARED).map(k => k + " ");
const mr = v => v.replace(/^([A-Z0-9_.-]+)!(\d+)$/, (_, repo, n) => `${repo.toLowerCase()}!${n}`);  // as GitLab writes
function reasons(x, kind) {
  const out = [];
  for (const w of x.why) {
    if (SAID.includes(kind) && w.startsWith(kind)) continue;
    const p = LISTS.find(p => w.startsWith(p));
    if (!p) out.push(named(w));
    else if (!out.some(o => o.startsWith(p)))
      out.push(p + x.why.filter(v => v.startsWith(p)).map(v => named(mr(v.slice(p.length)))).join(", "));
  }
  return out;
}
function item(x, kind, shared = "") {
  // the value its group shares is said above it; a "via" outside its own branch is left to that branch; a neighbour
  // two steps out says why it does not open; a short piece never breaks inside
  const parts = [...reasons(x, kind).filter(p => p !== shared && (kind === "via" || !p.startsWith("via "))),
                 `as of ${x.as_of}`, ...(x.stale ? ["stale"] : []),
                 ...(MAPS[x.ref] ? [] : ["two steps out: its own map is not in this page"])];
  const meta = parts.map(p => p.length <= 40 ? `<span class="piece">${esc(p)}</span>` : esc(p)).join(" · ");
  return `<div class="item">${go(x.ref)}${esc(x.title)}${end(x.ref)}<span class="sub">${meta}</span></div>`;
}
function branch(b) {
  // a shared neighbour, source or ticket: two notes or more that share the same ones sit under one line that names
  // them; a note that shares them with no other says them on its own line
  let body = b.notes.map(x => item(x, b.kind)).join("");
  if (SHARED[b.kind]) {
    const p = b.kind + " ", groups = new Map();
    for (const x of b.notes) {
      const line = reasons(x, b.kind).find(r => r.startsWith(p));
      groups.set(line, [...(groups.get(line) || []), x]);
    }
    body = [...groups].map(([line, xs]) => xs.length < 2 ? item(xs[0], b.kind)
      : `<div class="group"><div class="sub"><b>${esc(SHARED[b.kind] + line.slice(p.length))}</b></div>${
        xs.map(x => item(x, b.kind, line)).join("")}</div>`).join("");
  }
  return `<div class="card branch"><h3>${esc(b.label)} (${b.notes.length})</h3>${body}</div>`;
}
function lines() {
  const map = document.querySelector(".map"), c = map?.querySelector(".center");
  map?.querySelector(".lines")?.remove();
  if (!c || getComputedStyle(map).gridTemplateColumns.split(" ").length < 3) return;
  const box = map.getBoundingClientRect(), r0 = c.getBoundingClientRect(), cy = r0.top + r0.height / 2 - box.top;
  const paths = [...map.querySelectorAll(".side")].flatMap((side, i) => [...side.children].map(b => {
    const r = b.getBoundingClientRect(), y = r.top + 14 - box.top;
    const [x1, x2] = i === 0 ? [r0.left - box.left, r.right - box.left] : [r0.right - box.left, r.left - box.left];
    const mid = (x1 + x2) / 2;
    return `<path d="M${x1},${cy} C${mid},${cy} ${mid},${y} ${x2},${y}"/>`;
  }));
  map.insertAdjacentHTML("beforeend", `<svg class="lines" aria-hidden="true">${paths.join("")}</svg>`);
}
function show(ref) {
  const m = MAPS[ref], at = TRAIL.indexOf(ref);
  if (at >= 0) TRAIL.splice(at + 1); else TRAIL.push(ref);
  // the walk back, once there is one: the centre card names where it stands
  document.getElementById("trail").innerHTML = TRAIL.length < 2 ? "" : TRAIL.map((r, i) => i === TRAIL.length - 1
    ? `<b>${esc(MAPS[r].center.title)}</b>`
    : `<a href="#" data-ref="${esc(r)}">${esc(MAPS[r].center.title)}</a>`).join(" › ");
  const c = m.center, half = Math.ceil(m.branches.length / 2);
  const center = `<div class="card center"><h2>${esc(c.title)}</h2>
    <div class="sub">as of ${esc(c.as_of)}${c.stale ? " · stale" : ""}${
      c.tags.length ? " · tags: " + esc(c.tags.join(", ")) : ""}</div><div class="sub">${esc(c.ref)}</div>
    ${c.route ? `<details class="sub route"><summary>route: owner · fix in · ask</summary>${esc(c.route)}</details>`
      : ""}</div>`;
  document.getElementById("out").innerHTML = m.branches.length
    ? `<div class="map"><div class="side left">${m.branches.slice(0, half).map(branch).join("")}</div>${center}
       <div class="side right">${m.branches.slice(half).map(branch).join("")}</div></div>`
    : `${center}<p class="mute">Nothing in the library is tied to it.</p>`;
  lines();
}
document.addEventListener("click", e => {
  const a = e.target.closest("a[data-ref]");
  if (a) { e.preventDefault(); show(a.dataset.ref); scrollTo(0, 0); }
});
addEventListener("resize", lines);
show(Object.keys(MAPS)[0]);
"""


def cmd_map(args):
    """One note at the centre and the notes tied to it, a branch for each kind of tie (replacements, links out and
    in, a source or a ticket both cite, a neighbour both link, similar text). --json for a program; --format mermaid
    for a markdown note; --format html for a page, written beside the index (its path printed), that walks a step
    out: each neighbour's own map is in it too."""
    as_json, args = flag(args, "--json")
    fmt, args = option(args, "--format")
    name = free_text(args)
    if fmt not in (None, "text", "mermaid", "html") or not name.strip():
        return fail("usage: kb map [--json] [--format text|mermaid|html] <note>")
    lib = library()
    found = lib.matches(name)
    if len(found) != 1:
        return not_one(lib, name, found)
    g = Graph(lib)
    m, near = map_of(lib, g, found[0])
    if as_json:
        emit_json(m)
    elif fmt == "mermaid":
        print(map_mermaid(m))
    elif fmt == "html":
        maps = {m["center"]["ref"]: m}
        for x in near:
            maps.setdefault(x.ref, map_of(lib, g, x)[0])
        frame = '<div id="trail" class="trail"></div><div id="out"></div>'
        write_page(f"map-{found[0].shelf}-{found[0].rel.removesuffix('.md')}",
                   html_page(f"kb map · {m['center']['title']}", frame, maps, MAP_JS))
    else:
        c = m["center"]
        print(clean(f"{c['title']}\t{c['ref']}\tas_of {c['as_of']}" + (f"\n  {c['route']}" if c["route"] else "")))
        for b in m["branches"]:
            print(f"{b['label']} ({len(b['notes'])})")
            for x in b["notes"]:
                print(clean(f"  {x['ref']}\t{x['title']}\tas_of {x['as_of']}\t{summary(x['why'])}"))
    return 0 if m["branches"] else 2


ATLAS_COLUMNS = (("unlinked", "no links", "no link of it reaches a note and no note's link reaches it: nothing "
                                          "walks to it"),
                 ("stale", "stale or undated", "older than {days} days, or no date at all: re-check its source"),
                 ("unrouted", "no owner", "nothing says who owns it, nor where a fix for it is made: not its own "
                                          "header, a system it links to, nor its folder's index"),
                 ("problems", "lint problems", "something in the note would mislead a reader, for example a date "
                                               "that is not one or is still to come, a link or name that means "
                                               "several notes, a code nothing defines, a header line that is "
                                               "skipped, a replacement that names no note, a secret, hidden "
                                               "characters"))
ATLAS_LISTED = 50   # the notes a cell names in --json; its count is whole
ATLAS_SHADES = ((20, 15, "1–20%"), (50, 35, "21–50%"), (100, 60, "over 50%"))   # % of the folder → mix %


def atlas_of(lib, where):
    """Each folder's notes and, per column, those that are a weak way in, folders in shelf order. Links count as
    the graph walks them: a link that resolves to no note, or to several, or to the note itself, reaches nothing."""
    g, rows, days = Graph(lib), {}, stale_days()
    for n in lib.all(where):
        folder = f"{n.shelf}:{n.rel.rsplit('/', 1)[0] if '/' in n.rel else ''}"
        row = rows.setdefault(folder, {"folder": folder, "notes": 0, **{k: [] for k, *_ in ATLAS_COLUMNS}})
        row["notes"] += 1
        age = age_days(n.as_of)
        route = {} if is_reference(n) else route_of(lib, g, n)     # a map or a glossary routes no problem
        weak = {"unlinked": not g.out(n) and g.back(n) == [],     # None: a hub too linked to count
                "stale": age is None or age > days,
                "unrouted": not is_reference(n) and not route.get("owner") and not route.get("fix_in"),
                "problems": bool(problems(n, lib))}
        for key, hit in weak.items():
            if hit:
                row[key].append(n.ref)
    return [rows[f] for f in sorted(rows, key=lambda f: (lib.order.get(f.partition(":")[0], 99), f))]


def atlas_pct(row, key):
    """A cell's share of its folder as the page and the text say it: 1% at least, so a cell with a note never says 0."""
    n = len(row[key])
    return max(1, round(100 * n / row["notes"])) if n else 0


def atlas_shade(pct):
    return next(mix for top, mix, _ in ATLAS_SHADES if pct <= top)


def atlas_weak(row):
    """The folder's notes weak in any column, each once."""
    return len({ref for k, *_ in ATLAS_COLUMNS for ref in row[k]})


def atlas_cell(row, key):
    return f"{len(row[key])} ({atlas_pct(row, key)}%)" if row[key] else "-"


ATLAS_JS = r"""
const A = JSON.parse(document.getElementById("data").textContent);
const esc = s => String(s ?? "").replace(/[&<>"]/g, c => ({"&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;"})[c]);
// a cell opens its notes in a row of their own under its folder, each a link to the file; again, it closes
function toggle(td) {
  const was = td.getAttribute("aria-expanded") === "true";
  document.querySelector("tr.open")?.remove();
  document.querySelectorAll('td[aria-expanded="true"]').forEach(x => x.setAttribute("aria-expanded", "false"));
  if (was) return;
  td.setAttribute("aria-expanded", "true");
  const row = A.rows[td.dataset.row], refs = row[td.dataset.key], inside = A.inside[td.dataset.row];
  const links = refs.map(r => `<a href="${esc(A.paths[r])}">${esc(r.slice(inside.length).replace(/\.md$/, ""))}</a>`);
  td.parentElement.insertAdjacentHTML("afterend", `<tr class="open"><td colspan="${A.span}"><div class="list"><b>${
    esc(A.labels[td.dataset.key])}</b> · ${refs.length} note${refs.length > 1 ? "s" : ""}<span class="scrolls"
    hidden>, the list scrolls</span><div class="grid">${links.join("")}</div></div></td></tr>`);
  scrolls();
}
function scrolls() {   // an opened list says it scrolls only while it does
  const grid = document.querySelector("tr.open .grid");
  if (grid) grid.previousElementSibling.hidden = grid.scrollHeight <= grid.clientHeight;
}
// a table wider than the screen says so until its last column is in view
const box = document.querySelector(".scroll"), more = document.getElementById("more");
const cue = () => { more.hidden = box.scrollLeft + box.clientWidth >= box.scrollWidth - 1; };
document.addEventListener("click", e => {
  const td = e.target.closest("td.hit"), fold = e.target.closest(".fold button");
  if (td) toggle(td);
  if (fold) {   // the folders with nothing to fix: one line until asked
    const clean = document.querySelector("tbody.clean");
    clean.hidden = !clean.hidden;
    fold.textContent = fold.dataset[clean.hidden ? "show" : "hide"];
    fold.setAttribute("aria-expanded", String(!clean.hidden));
  }
  if (td || fold) cue();   // a row in or out can widen the table
});
document.addEventListener("keydown", e => {
  const td = e.target.closest?.("td.hit");
  if (td && (e.key === "Enter" || e.key === " ")) { e.preventDefault(); toggle(td); cue(); }
});
box.addEventListener("scroll", cue);
addEventListener("resize", () => { cue(); scrolls(); });
cue();
"""


def atlas_html(rows, scope, paths):
    """The atlas as a heatmap: the folders with the most weak notes first; a cell's shade is its share of the
    folder, in the three steps the key shows; a cell opens to its notes, each a link to its file."""
    days = stale_days()
    rows = sorted(rows, key=lambda r: -atlas_weak(r))   # stable: shelf order kept among equals
    def cell(i, row, key):
        if not row[key]:
            return '<td class="mute">-</td>'
        pct = atlas_pct(row, key)
        return (f'<td class="hit" tabindex="0" role="button" aria-expanded="false" data-row="{i}" data-key="{key}" '
                f'style="background:color-mix(in srgb, var(--warn) {atlas_shade(pct)}%, var(--card))">'
                f"{len(row[key])}<small>{pct}%</small></td>")
    def where(folder):      # the scope is in the heading: a row names the rest, and may wrap after a slash
        if scope and folder.rstrip(":") == scope:
            return "(top)"
        inside = folder.removeprefix(scope + ("/" if ":" in scope else ":")) if scope else folder
        return attr(inside).replace("/", "/<wbr>")
    head = "".join(f'<th title="{attr(why.format(days=days))}">{attr(label)}</th>' for _, label, why in ATLAS_COLUMNS)
    def tr(i, r):
        return (f'<tr><td title="{attr(r["folder"])}">{where(r["folder"])}</td><td>{r["notes"]}</td>'
                + "".join(cell(i, r, k) for k, *_ in ATLAS_COLUMNS) + '<td class="fill"></td></tr>')
    def many(n, word):
        return f"{n} {word}" + ("" if n == 1 else "s")
    weak = "".join(tr(i, r) for i, r in enumerate(rows) if atlas_weak(r))
    clean = "".join(tr(i, r) for i, r in enumerate(rows) if not atlas_weak(r))
    n_clean = sum(1 for r in rows if not atlas_weak(r))
    span = 3 + len(ATLAS_COLUMNS)    # folder, notes, the columns, the empty one
    show = f"{many(n_clean, 'folder')} with nothing to fix: show {'it' if n_clean == 1 else 'them'}"
    hide = f"{many(n_clean, 'folder')} with nothing to fix: hide"
    fold = (f'<tbody><tr class="fold"><td colspan="{span}"><div class="list"><button type="button" '
            f'aria-expanded="false" data-show="{show}" data-hide="{hide}">{show}</button></div></td></tr></tbody>'
            f'<tbody class="clean" hidden>{clean}</tbody>' if n_clean else "")
    total = sum(r["notes"] for r in rows)
    key = "".join(f"<div><b>{attr(label)}</b>: {attr(why.format(days=days))}</div>" for _, label, why in ATLAS_COLUMNS)
    scale = "".join(f'<span class="piece"><span class="swatch" style="background:color-mix(in srgb, var(--warn) '
                    f'{mix}%, var(--card))"></span>{say}</span>' for _, mix, say in ATLAS_SHADES)
    data = {"rows": rows, "span": span, "labels": {k: label for k, label, _ in ATLAS_COLUMNS},
            "inside": [r["folder"] + ("" if r["folder"].endswith(":") else "/") for r in rows],
            "paths": {ref: paths[ref] for r in rows for k, *_ in ATLAS_COLUMNS for ref in r[k]}}
    title = f"Library health · {scope or 'every shelf'}"
    return html_page(title, f'<h1>{attr(title)}</h1><div class="mute">{many(total, "note")} in '
                     f"{many(len(rows), 'folder')}, the folders with the most weak notes first · a shaded cell "
                     f'opens to its notes</div><details class="key"><summary>what the columns mean</summary>'
                     f'{key}</details><div class="key">shade = share of the folder: {scale}</div>'
                     f'<div id="more" class="mute key" hidden>more columns to the right: swipe the table →</div>'
                     f'<div class="card scroll"><table><thead><tr><th>folder</th><th>notes</th>{head}'
                     f'<th class="fill"></th></tr></thead><tbody>{weak}</tbody>{fold}</table></div>', data, ATLAS_JS)


def cmd_atlas(args):
    """The library's health, folder by folder: its notes, and how many of them are a weak way in — no links,
    stale or undated, no owner and no fix_in, a lint problem — so the owner sees where to write or re-check next.
    --json lists each cell's notes; --format html is a heatmap page, beside the index, whose cells open to
    their notes."""
    as_json, args = flag(args, "--json")
    fmt, args = option(args, "--format")
    where, args = scoped(args)
    if where is False:
        return bad_in()
    if args or fmt not in (None, "text", "html"):
        return fail("usage: kb atlas [--in SHELF[:PATH]] [--json] [--format text|html]")
    lib = library()
    rows = atlas_of(lib, where)
    if as_json:
        emit_json([{**r, **{k: {"count": len(r[k]), "notes": r[k][:ATLAS_LISTED]} for k, *_ in ATLAS_COLUMNS}}
                   for r in rows])
    elif fmt == "html":
        paths = {n.ref: Path(n.path).absolute().as_uri() for n in lib.all(where)}
        write_page(f"atlas {where_scope(where)}".strip(), atlas_html(rows, where_scope(where), paths))
    else:
        print("folder\tnotes\t" + "\t".join(label for _, label, _ in ATLAS_COLUMNS))
        for r in rows:
            print(f"{r['folder']}\t{r['notes']}\t" + "\t".join(atlas_cell(r, k) for k, *_ in ATLAS_COLUMNS))
    return 0 if rows else 2


# the tree: every folder of a scope, each with the notes in it and below it: the shape of what the library holds

def tree_of(lib, where, depth=None):
    """The scope's folders as {name, total, notes, folders}: a note is its ref, title, date and file; a folder shows
    `depth` levels below the scope and keeps only its total beyond (`cut`). Without --in the shelves are the top."""
    inside = where[1].split("/") if where and where[1] else []
    root = {"name": where_scope(where) or "every shelf", "total": 0, "notes": [], "folders": {}}
    for n in lib.all(where):
        node = root
        node["total"] += 1
        for part in ([] if where else [n.shelf]) + n.rel.split("/")[:-1][len(inside):]:
            node = node["folders"].setdefault(part, {"name": part, "total": 0, "notes": [], "folders": {}})
            node["total"] += 1
        node["notes"].append(note_json(n, file=Path(n.path).absolute().as_uri()))
    def finish(node, left):      # the folders keep the order the notes came in: shelf order, then path
        # a folder's own index first
        node["notes"].sort(key=lambda x: x["ref"].partition(":")[2].rpartition("/")[2] != "index.md")
        node["folders"] = list(node["folders"].values())
        for f in node["folders"]:
            finish(f, None if left is None else left - 1)
        if left == 0:      # the folders at the last level shown keep their name and total, not their contents
            node["notes"], node["folders"], node["cut"] = [], [], True
    finish(root, depth)
    return root


def tree_text(node, indent=0):
    pad = "  " * indent
    for x in node["notes"]:
        yield clean(f"{pad}{x['title']}\t{x['ref']}")
    for f in node["folders"]:
        yield clean(f"{pad}{f['name']}/ ({f['total']})" + (" …" if f.get("cut") else ""))
        yield from tree_text(f, indent + 1)


def tree_mermaid(node):
    """Folders only, with how many notes each holds: a note a line would bury the shape (the text view lists them)."""
    lines = ["```mermaid", "mindmap", f"  root(({mermaid_say(node['name'])}))"]
    def walk(n, level):
        for f in n["folders"]:
            lines.append("  " * level + f"{mermaid_say(f['name'])} · {f['total']}")
            walk(f, level + 1)
    walk(node, 2)
    return "\n".join(lines + ["```"])


def tree_html(node):
    """The tree as a page: the scope's own notes, then its folders, each a shut <details> that opens to its notes
    (each a link to its file) and folders, so every top folder is in view at once; the heading names the scope."""
    def inside(n):
        notes = "".join(f'<div class="leaf"><a href="{attr(x["file"])}">{attr(x["title"])}</a> '
                        f'<span class="sub">{attr(x["as_of"] or "undated")}</span></div>' for x in n["notes"])
        return notes + "".join(
            f'<div class="leaf">{attr(f["name"])}/ <span class="mute">{f["total"]} · cut by --depth</span></div>'
            if f.get("cut") else f'<details><summary>{attr(f["name"])} <span class="mute">{f["total"]}</span>'
                                 f'</summary>{inside(f)}</details>' for f in n["folders"])
    folders = lambda n: sum(1 + folders(f) for f in n["folders"])     # those shown: the scope itself is not one
    title = f"Library tree · {node['name']}"
    many = lambda k, word: f"{k} {word}" + ("" if k == 1 else "s")
    return html_page(title, f'<h1>{attr(title)}</h1><div class="mute">{many(node["total"], "note")} in '
                     f'{many(folders(node), "folder")} · a folder opens to its notes</div>'
                     f'<div class="card tree">{inside(node)}</div>')


def cmd_tree(args):
    """The scope's folders, each with the notes in it, as the shape of what the library holds (kb map follows one
    note, kb atlas counts what is weak). --depth N shows N folder levels below the scope, the last one by name and
    total only; --json for a program; --format mermaid for a markdown note (folders only); --format html for a
    page, written beside the index, whose folders open to their notes."""
    as_json, args = flag(args, "--json")
    fmt, args = option(args, "--format")
    depth, args = option(args, "--depth")
    where, args = scoped(args)
    if where is False:
        return bad_in()
    if (args or fmt not in (None, "text", "mermaid", "html")
            or depth is not None and not (depth.isascii() and depth.isdigit() and int(depth) >= 1)):
        return fail("usage: kb tree [--in SHELF[:PATH]] [--depth N] [--json] [--format text|mermaid|html]")
    lib = library()
    tree = tree_of(lib, where, None if depth is None else int(depth))
    if as_json:
        emit_json(tree)
    elif fmt == "mermaid":
        print(tree_mermaid(tree))
    elif fmt == "html":
        write_page(f"tree {where_scope(where)}".strip(), tree_html(tree))
    else:
        print(clean(f"{tree['name']} ({tree['total']})"))
        for line in tree_text(tree, 1):
            print(line)
    return 0 if tree["total"] else 2
