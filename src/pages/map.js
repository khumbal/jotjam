
const MAPS = JSON.parse(document.getElementById("data").textContent), TRAIL = [];
const esc = s => String(s ?? "").replace(/[&<>"]/g, c => ({"&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;"})[c]);
const go = ref => MAPS[ref] ? `<a href="#" data-ref="${esc(ref)}">` : "<span>";
const end = ref => MAPS[ref] ? "</a>" : "</span>";
const named = w => w.replace(/\[\[([^\]|]*)(?:\|[^\]]*)?\]\]/g, "“$1”");
// the branches whose notes gather under the value they share, and how that line reads
const SHARED = { "via": "via ", "also mentions": "both mention ", "also cites": "both cite " };
// reason prefixes of MAP_BRANCHES (bin/jotjam): a branch's heading says SAID's already; a LISTS reason comes once per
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
