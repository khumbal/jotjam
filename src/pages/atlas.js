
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
