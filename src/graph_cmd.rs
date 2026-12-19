//! Graph, relationship, and curation commands: `path`, `impact`, `chain`, `graph`, `suggest-links`, `curate`.
//! Each command exposes a `run_*(&Library, …) -> (i32, String, String)` helper so both the CLI
//! and the in-process MCP server share the exact same implementation without spawning subprocesses.

use crate::analyze::{top_terms, READ_AT};
use crate::base::has_thai;
use crate::common::{bad_in, clean, fail, flag, is_reference, note_json, option, round3, scoped, title_words, Usage};
use crate::context::{route_line, route_of, ROUTE_MOST};
use crate::graph::{Graph, ImpactEntry};
use crate::index::Library;
use crate::mcp::dumps;
use crate::note::as_list;
use crate::py;
use crate::read::{library, not_one, Cmd};
use crate::search::Where;
use crate::text::terms;
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashSet};
use std::rc::Rc;

fn to_json(v: &Value) -> String {
    let mut out = String::new();
    dumps(v, &mut out);
    out
}

fn parse_usize(val: Option<String>, default: usize) -> Result<usize, String> {
    match val {
        None => Ok(default),
        Some(s) => py::strip(&s).parse::<usize>().map_err(|_| format!("invalid integer: {s}")),
    }
}

/// Collect repeated `--file <path>` options (also splitting comma-separated values) and return remaining args.
fn multi_option(args: &[String], name: &str) -> (Vec<String>, Vec<String>) {
    let mut values = Vec::new();
    let mut rest = Vec::new();
    let mut i = 0;
    let mut literal = false;
    while i < args.len() {
        if !literal && args[i] == "--" {
            literal = true;
            rest.push(args[i].clone());
            i += 1;
            continue;
        }
        if !literal && args[i] == name && i + 1 < args.len() {
            for part in args[i + 1].split(',') {
                let p = py::strip(part);
                if !p.is_empty() {
                    values.push(p.to_string());
                }
            }
            i += 2;
            continue;
        }
        rest.push(args[i].clone());
        i += 1;
    }
    (values, rest)
}

fn resolve_one(lib: &Library, name: &str) -> Result<Rc<crate::note::Note>, (i32, String)> {
    let found = lib.matches(name, None);
    if found.len() == 1 {
        return Ok(found.into_iter().next().unwrap());
    }
    if found.is_empty() {
        let near = lib.search(name, &None, Some(&crate::lexicon::Lexicon::new(lib)), 5);
        let meant = near.iter().take(5).map(|(_, n)| format!("{} ({})", n.ref_, n.title)).collect::<Vec<_>>().join(", ");
        let msg = format!(
            "jotjam: 0 notes are named {}{}",
            py::repr(name),
            if near.is_empty() { String::new() } else { format!(": did you mean {meant}") }
        );
        Err((2, msg))
    } else {
        let refs = found.iter().take(8).map(|n| n.ref_.as_str()).collect::<Vec<_>>().join(", ");
        Err((2, format!("jotjam: {} notes are named {}: {refs}", found.len(), py::repr(name))))
    }
}

pub fn run_path(lib: &Library, from_name: &str, to_name: &str, max_hops: usize, as_json: bool) -> (i32, String, String) {
    let from = match resolve_one(lib, from_name) {
        Ok(n) => n,
        Err((code, err)) => return (code, String::new(), err),
    };
    let to = match resolve_one(lib, to_name) {
        Ok(n) => n,
        Err((code, err)) => return (code, String::new(), err),
    };
    let g = Graph::new(lib);
    let Some(hops) = g.shortest_path(&from, &to, max_hops) else {
        let msg = format!("no path between {} and {} within {} hops", from.ref_, to.ref_, max_hops.clamp(1, 8));
        if as_json {
            return (2, to_json(&json!({"from": from.ref_, "to": to.ref_, "hops": [], "found": false})), msg);
        }
        return (2, String::new(), msg);
    };
    if as_json {
        let hop_json: Vec<Value> = hops
            .iter()
            .map(|h| {
                json!({
                    "from": h.from.ref_,
                    "from_title": h.from.title,
                    "to": h.to.ref_,
                    "to_title": h.to.title,
                    "rel": h.rel,
                    "direction": h.direction,
                    "section": h.section,
                })
            })
            .collect();
        return (0, to_json(&json!({"from": from.ref_, "to": to.ref_, "found": true, "hops": hop_json})), String::new());
    }
    if hops.is_empty() {
        return (0, format!("{} (same note)", from.ref_), String::new());
    }
    let mut lines = Vec::new();
    for h in &hops {
        let arrow = match h.direction {
            "out" => format!("--({})-->", h.rel),
            "in" => format!("<--({})--", h.rel),
            _ => format!("==({})==", h.rel),
        };
        let sec = if h.section > 0 { format!(" §{}", h.section) } else { String::new() };
        lines.push(clean(&format!("{} ({}) {arrow} {} ({}){sec}", h.from.ref_, h.from.title, h.to.ref_, h.to.title)));
    }
    (0, lines.join("\n"), String::new())
}

pub fn cmd_path(args: &[String]) -> Cmd {
    let (as_json, args) = flag(args, "--json");
    let (hops_opt, args) = option(&args, "--max-hops");
    let max_hops = match parse_usize(hops_opt, 4) {
        Ok(n) => n,
        Err(e) => return Ok(fail(&e, 64)),
    };
    let mut pos: Vec<&str> = Vec::new();
    let mut literal = false;
    for a in &args {
        if !literal && a == "--" {
            literal = true;
            continue;
        }
        if !literal && a.starts_with('-') {
            return Err(Usage(a.clone()));
        }
        pos.push(a);
    }
    if pos.len() != 2 {
        return Ok(fail("usage: jotjam path <note-a> <note-b> [--max-hops N] [--json]", 64));
    }
    let lib = match library() {
        Ok(lib) => lib,
        Err(code) => return Ok(code),
    };
    let (code, out, err) = run_path(&lib, pos[0], pos[1], max_hops, as_json);
    if !out.is_empty() {
        println!("{out}");
    }
    if !err.is_empty() {
        eprintln!("{err}");
    }
    Ok(code)
}

pub fn run_impact(
    lib: &Library,
    note_name: Option<&str>,
    files: &[String],
    symbol: Option<&str>,
    at: &Where,
    depth: usize,
    as_json: bool,
) -> (i32, String, String) {
    let g = Graph::new(lib);
    let mut seeds: Vec<(Rc<crate::note::Note>, String)> = Vec::new();
    let mut target_label: Vec<String> = Vec::new();
    if let Some(name) = note_name.filter(|s| !py::strip(s).is_empty()) {
        match resolve_one(lib, name) {
            Ok(n) => {
                target_label.push(n.ref_.clone());
                seeds.push((n, "target".into()));
            }
            Err((code, err)) => return (code, String::new(), err),
        }
    }
    for f in files {
        target_label.push(format!("file:{f}"));
        for n in g.notes_for_file(f, at) {
            seeds.push((n, format!("touches_file:{f}")));
        }
    }
    if let Some(sym) = symbol.filter(|s| !py::strip(s).is_empty()) {
        target_label.push(format!("symbol:{sym}"));
        for n in g.notes_for_symbol(sym, at) {
            seeds.push((n, format!("references_symbol:{sym}")));
        }
    }
    if seeds.is_empty() {
        let label = target_label.join(", ");
        if as_json {
            return (2, to_json(&json!({"target": label, "count": 0, "governing": [], "systems_and_flows": [], "cases_and_symptoms": [], "conflicts": [], "other": [], "routes": []})), String::new());
        }
        return (2, String::new(), format!("jotjam: no notes found impacting {label}"));
    }
    let entries = g.impact_from(&seeds, depth);
    // If queried by a single note, omit the target note itself from impacted list so blast radius shows dependents
    let single_note = note_name.is_some() && files.is_empty() && symbol.is_none();
    let entries: Vec<ImpactEntry> = if single_note {
        entries.into_iter().filter(|e| e.depth > 0).collect()
    } else {
        entries
    };
    if entries.is_empty() {
        let label = target_label.join(", ");
        if as_json {
            return (2, to_json(&json!({"target": label, "count": 0, "governing": [], "systems_and_flows": [], "cases_and_symptoms": [], "conflicts": [], "other": [], "routes": []})), String::new());
        }
        return (2, String::new(), format!("jotjam: no notes impacted by {label}"));
    }
    let mut routes: BTreeSet<String> = BTreeSet::new();
    for e in &entries {
        let r = route_line(&route_of(lib, &g, &e.note, ROUTE_MOST));
        if !r.is_empty() {
            routes.insert(r);
        }
    }
    if as_json {
        let pack = |bucket: &str| -> Vec<Value> {
            entries
                .iter()
                .filter(|e| e.bucket == bucket)
                .map(|e| {
                    let route = route_line(&route_of(lib, &g, &e.note, ROUTE_MOST));
                    let mut extra = vec![
                        ("depth", json!(e.depth)),
                        ("rel", json!(e.rel)),
                        ("via", json!(e.via)),
                        ("tags", json!(e.note.tags)),
                    ];
                    if !route.is_empty() {
                        extra.push(("route", json!(route)));
                    }
                    note_json(&e.note, extra)
                })
                .collect()
        };
        let obj = json!({
            "target": target_label.join(", "),
            "count": entries.len(),
            "governing": pack("governing"),
            "systems_and_flows": pack("systems_and_flows"),
            "cases_and_symptoms": pack("cases_and_symptoms"),
            "conflicts": pack("conflicts"),
            "other": pack("other"),
            "routes": routes.into_iter().collect::<Vec<_>>(),
        });
        return (0, to_json(&obj), String::new());
    }
    let mut lines = vec![format!("impact of {} ({} notes):", target_label.join(", "), entries.len())];
    for (bucket, label) in [
        ("governing", "Governing (decisions & rules)"),
        ("conflicts", "Conflicts"),
        ("systems_and_flows", "Systems & flows"),
        ("cases_and_symptoms", "Cases & symptoms"),
        ("other", "Other"),
    ] {
        let group: Vec<&ImpactEntry> = entries.iter().filter(|e| e.bucket == bucket).collect();
        if group.is_empty() {
            continue;
        }
        lines.push(format!("  {label}:"));
        for e in group {
            let via = e.via.as_deref().map(|v| format!(" via {v}")).unwrap_or_default();
            lines.push(clean(&format!(
                "    [d={}] {}\t{}\tas_of {}\t{}{via}",
                e.depth, e.note.ref_, e.note.title, e.note.as_of(), e.rel
            )));
        }
    }
    if !routes.is_empty() {
        lines.push("  Routes:".into());
        for r in routes {
            lines.push(format!("    {r}"));
        }
    }
    (0, lines.join("\n"), String::new())
}

pub fn cmd_impact(args: &[String]) -> Cmd {
    let (as_json, args) = flag(args, "--json");
    let (at, args) = scoped(&args);
    let Ok(at) = at else { return Ok(bad_in()) };
    let (depth_opt, args) = option(&args, "--depth");
    let depth = match parse_usize(depth_opt, 2) {
        Ok(n) => n,
        Err(e) => return Ok(fail(&e, 64)),
    };
    let (files, args) = multi_option(&args, "--file");
    let (symbol, args) = option(&args, "--symbol");
    let mut pos: Vec<String> = Vec::new();
    let mut literal = false;
    for a in &args {
        if !literal && a == "--" {
            literal = true;
            continue;
        }
        if !literal && a.starts_with('-') {
            return Err(Usage(a.clone()));
        }
        pos.push(a.clone());
    }
    let note_name = if pos.is_empty() { None } else { Some(pos.join(" ")) };
    if note_name.is_none() && files.is_empty() && symbol.is_none() {
        return Ok(fail("usage: jotjam impact (<note> | --file PATH... | --symbol SYM) [--in SCOPE] [--depth N] [--json]", 64));
    }
    let lib = match library() {
        Ok(lib) => lib,
        Err(code) => return Ok(code),
    };
    let (code, out, err) = run_impact(&lib, note_name.as_deref(), &files, symbol.as_deref(), &at, depth, as_json);
    if !out.is_empty() {
        println!("{out}");
    }
    if !err.is_empty() {
        eprintln!("{err}");
    }
    Ok(code)
}

pub fn run_chain(lib: &Library, note_name: &str, as_json: bool) -> (i32, String, String) {
    let n = match resolve_one(lib, note_name) {
        Ok(n) => n,
        Err((code, err)) => return (code, String::new(), err),
    };
    let g = Graph::new(lib);
    let chain = g.chain(&n);
    if as_json {
        let entries: Vec<Value> = chain
            .entries
            .iter()
            .map(|e| {
                let revs = crate::review::of(lib, &e.note);
                let verdicts: Vec<Value> = revs
                    .iter()
                    .map(|(sec, v)| json!({"section": sec, "verdict": v.verdict, "date": v.date, "source": v.source}))
                    .collect();
                note_json(
                    &e.note,
                    vec![
                        ("is_active", json!(e.is_active)),
                        ("is_target", json!(e.is_target)),
                        ("dated_sections", json!(e.dated_sections)),
                        ("reviews", Value::Array(verdicts)),
                    ],
                )
            })
            .collect();
        let obj = json!({
            "active": chain.active.ref_,
            "active_title": chain.active.title,
            "has_cycle": chain.has_cycle,
            "entries": entries,
        });
        return (0, to_json(&obj), String::new());
    }
    let mut lines = Vec::new();
    for (idx, e) in chain.entries.iter().enumerate() {
        let marker = if e.is_active { " [ACTIVE]" } else { " [REPLACED]" };
        let queried = if e.is_target { " <- queried" } else { "" };
        let prefix = if idx == 0 { "  " } else { "-> " };
        lines.push(clean(&format!(
            "{prefix}{}\t{}\tas_of {} ({} entries){marker}{queried}",
            e.note.ref_, e.note.title, e.latest_date, e.dated_sections
        )));
    }
    if chain.has_cycle {
        lines.push("warning: cycle detected in supersession chain".into());
    }
    (0, lines.join("\n"), String::new())
}

pub fn cmd_chain(args: &[String]) -> Cmd {
    let (as_json, args) = flag(args, "--json");
    let name = crate::common::free_text(&args)?;
    if py::strip(&name).is_empty() {
        return Ok(fail("usage: jotjam chain <note> [--json]", 64));
    }
    let lib = match library() {
        Ok(lib) => lib,
        Err(code) => return Ok(code),
    };
    let found = lib.matches(&name, None);
    if found.len() != 1 {
        return Ok(not_one(&lib, &name, &found));
    }
    let (code, out, err) = run_chain(&lib, &found[0].ref_, as_json);
    if !out.is_empty() {
        println!("{out}");
    }
    if !err.is_empty() {
        eprintln!("{err}");
    }
    Ok(code)
}

pub fn run_graph(lib: &Library, at: &Where, tag: Option<&str>, rel: Option<&str>, as_json: bool) -> (i32, String, String) {
    let g = Graph::new(lib);
    let sg = g.subgraph(at, tag, rel);
    if sg.nodes.is_empty() {
        if as_json {
            return (2, to_json(&json!({"nodes": [], "edges": [], "unresolved": [], "orphans": []})), String::new());
        }
        return (2, String::new(), "jotjam: no notes in scope".into());
    }
    if as_json {
        let nodes: Vec<Value> = sg
            .nodes
            .iter()
            .map(|n| {
                note_json(
                    n,
                    vec![
                        ("tags", json!(n.tags)),
                        ("code_files", json!(g.code_files_of(n))),
                    ],
                )
            })
            .collect();
        let edges: Vec<Value> = sg
            .edges
            .iter()
            .map(|(a, b, r, sec)| json!({"from": a.ref_, "to": b.ref_, "rel": r, "section": sec}))
            .collect();
        let unresolved: Vec<Value> = sg
            .unresolved
            .iter()
            .map(|(a, key, r, sec)| json!({"from": a.ref_, "target": key, "rel": r, "section": sec}))
            .collect();
        let orphans: Vec<String> = sg.orphans.iter().map(|n| n.ref_.clone()).collect();
        return (0, to_json(&json!({"nodes": nodes, "edges": edges, "unresolved": unresolved, "orphans": orphans})), String::new());
    }
    let mut lines = vec![format!(
        "graph: {} nodes · {} edges · {} unresolved · {} orphans",
        sg.nodes.len(), sg.edges.len(), sg.unresolved.len(), sg.orphans.len()
    )];
    for (a, b, r, sec) in &sg.edges {
        let s = if *sec > 0 { format!(" §{sec}") } else { String::new() };
        lines.push(clean(&format!("  {} --({r})--> {}{s}", a.ref_, b.ref_)));
    }
    if !sg.orphans.is_empty() {
        lines.push("  Orphans (no links):".into());
        for n in &sg.orphans {
            lines.push(clean(&format!("    {}\t{}", n.ref_, n.title)));
        }
    }
    (0, lines.join("\n"), String::new())
}

pub fn cmd_graph(args: &[String]) -> Cmd {
    let (as_json, args) = flag(args, "--json");
    let (at, args) = scoped(&args);
    let Ok(at) = at else { return Ok(bad_in()) };
    let (tag, args) = option(&args, "--tag");
    let (rel, args) = option(&args, "--rel");
    if !args.is_empty() {
        return Err(Usage(args[0].clone()));
    }
    let lib = match library() {
        Ok(lib) => lib,
        Err(code) => return Ok(code),
    };
    let (code, out, err) = run_graph(&lib, &at, tag.as_deref(), rel.as_deref(), as_json);
    if !out.is_empty() {
        println!("{out}");
    }
    if !err.is_empty() {
        eprintln!("{err}");
    }
    Ok(code)
}

pub fn run_suggest_links(lib: &Library, at: &Where, limit: usize, as_json: bool) -> (i32, String, String) {
    let g = Graph::new(lib);
    let items = g.suggest_links(at, limit.clamp(1, 100));
    if items.is_empty() {
        if as_json {
            return (2, "[]".into(), String::new());
        }
        return (2, String::new(), "jotjam: no missing link suggestions".into());
    }
    if as_json {
        let arr: Vec<Value> = items
            .iter()
            .map(|s| {
                json!({
                    "from": s.from.ref_,
                    "from_title": s.from.title,
                    "to": s.to.ref_,
                    "to_title": s.to.title,
                    "suggested_rel": s.suggested_rel,
                    "score": round3(s.score),
                    "reasons": s.reasons,
                })
            })
            .collect();
        return (0, to_json(&Value::Array(arr)), String::new());
    }
    let lines: Vec<String> = items
        .iter()
        .map(|s| {
            clean(&format!(
                "{} --({})--> {}\t[{:.1}]\t{}",
                s.from.ref_, s.suggested_rel, s.to.ref_, s.score, s.reasons.join("; ")
            ))
        })
        .collect();
    (0, lines.join("\n"), String::new())
}

pub fn cmd_suggest_links(args: &[String]) -> Cmd {
    let (as_json, args) = flag(args, "--json");
    let (at, args) = scoped(&args);
    let Ok(at) = at else { return Ok(bad_in()) };
    let (limit_opt, args) = option(&args, "--limit");
    let limit = match parse_usize(limit_opt, 20) {
        Ok(n) => n,
        Err(e) => return Ok(fail(&e, 64)),
    };
    if !args.is_empty() {
        return Err(Usage(args[0].clone()));
    }
    let lib = match library() {
        Ok(lib) => lib,
        Err(code) => return Ok(code),
    };
    let (code, out, err) = run_suggest_links(&lib, &at, limit, as_json);
    if !out.is_empty() {
        println!("{out}");
    }
    if !err.is_empty() {
        eprintln!("{err}");
    }
    Ok(code)
}

/// A note's heaviest terms without its "where to read" sections: those name repos, paths and commits that many
/// notes share, which says nothing of two notes being about the same thing. A note with no such section keeps the
/// terms the index holds.
fn subject_terms(n: &crate::note::Note) -> String {
    let secs = n.sections();
    if !secs.iter().any(|sec| READ_AT.is_match(&sec.heading)) {
        return n.top.clone();
    }
    let body: Vec<&str> = secs
        .iter()
        .filter(|sec| !READ_AT.is_match(&sec.heading))
        .flat_map(|sec| [sec.heading.as_str(), sec.text.as_str()])
        .collect();
    let mut names = vec![n.title.clone(), n.stem.clone()];
    names.extend(as_list(&n.meta, "aliases"));
    names.extend(as_list(&n.meta, "codes"));
    top_terms(&terms(&body.join("\n")), &terms(&names.join(" ")))
}

fn has_malformed_quote(val: &str) -> bool {
    let v = py::strip(val);
    if v.is_empty() {
        return false;
    }
    let starts_q = v.starts_with('"') || v.starts_with("\\\"");
    let ends_q = v.ends_with('"');
    // Unmatched quote at either end, or literal escaped quote inside a parsed YAML value
    (starts_q != ends_q) || v.contains("\\\"")
}

/// Read-only structural & data-quality audit for a shelf or folder: near-duplicates, missing `Where to read`,
/// malformed quoted frontmatter, orphans, missing typed links, and missing bilingual aliases.
pub fn run_curate(lib: &Library, at: &Where, as_json: bool) -> (i32, String, String) {
    let g = Graph::new(lib);
    let sg = g.subgraph(at, None, None);
    if sg.nodes.is_empty() {
        if as_json {
            return (
                2,
                to_json(&json!({
                    "notes": 0,
                    "near_duplicates": [],
                    "missing_where_to_read": [],
                    "malformed_meta": [],
                    "orphans": [],
                    "suggested_links": [],
                    "missing_bilingual_aliases": [],
                    "untyped_links_only": {"count": 0, "notes": []},
                })),
                String::new(),
            );
        }
        return (2, String::new(), "jotjam: no notes in scope".into());
    }
    let content_notes: Vec<Rc<crate::note::Note>> = sg.nodes.iter().filter(|n| !is_reference(n)).cloned().collect();

    // 1. Near-duplicate detection (title overlap or rare-term Jaccard, excluding notes already in a supersession pair)
    let mut superseded_pairs: HashSet<(i64, i64)> = HashSet::new();
    for (a, b, r, _) in &sg.edges {
        if r == "superseded_by" || r == "supersedes" {
            let pair = if a.id < b.id { (a.id, b.id) } else { (b.id, a.id) };
            superseded_pairs.insert(pair);
        }
    }
    let title_sets: Vec<HashSet<String>> = content_notes.iter().map(|n| title_words(&n.title)).collect();
    let top_sets: Vec<HashSet<String>> = content_notes
        .iter()
        .map(|n| {
            let top = subject_terms(n);
            py::split_ws(&top).into_iter().filter(|w| w.chars().count() >= 3).map(str::to_string).collect()
        })
        .collect();
    let mut near_dups: Vec<(f64, Rc<crate::note::Note>, Rc<crate::note::Note>, String)> = Vec::new();
    for i in 0..content_notes.len() {
        for j in (i + 1)..content_notes.len() {
            let (a, b) = (&content_notes[i], &content_notes[j]);
            let pair = if a.id < b.id { (a.id, b.id) } else { (b.id, a.id) };
            if superseded_pairs.contains(&pair) {
                continue;
            }
            let t_shared = title_sets[i].intersection(&title_sets[j]).count();
            let t_union = (title_sets[i].len() + title_sets[j].len()).saturating_sub(t_shared);
            let t_jacc = if t_union > 0 { t_shared as f64 / t_union as f64 } else { 0.0 };

            let k_shared = top_sets[i].intersection(&top_sets[j]).count();
            let k_union = (top_sets[i].len() + top_sets[j].len()).saturating_sub(k_shared);
            let k_jacc = if k_union > 0 { k_shared as f64 / k_union as f64 } else { 0.0 };

            if (t_shared >= 2 && t_jacc >= 0.55) || (k_shared >= 3 && k_jacc >= 0.45) {
                let score = t_jacc.max(k_jacc);
                let mut reasons = Vec::new();
                if t_shared >= 2 && t_jacc >= 0.55 {
                    reasons.push(format!("title overlap {:.0}% ({t_shared} words)", t_jacc * 100.0));
                }
                if k_shared >= 3 && k_jacc >= 0.45 {
                    reasons.push(format!("key-term overlap {:.0}% ({k_shared} terms)", k_jacc * 100.0));
                }
                near_dups.push((score, a.clone(), b.clone(), reasons.join("; ")));
            }
        }
    }
    near_dups.sort_by(|x, y| y.0.total_cmp(&x.0).then_with(|| x.1.ref_.cmp(&y.1.ref_)));
    near_dups.truncate(15);

    // 2. Missing "Where to read" / "อ่านที่ไหน" on actionable note types
    let mut missing_read_at: Vec<Rc<crate::note::Note>> = Vec::new();
    for n in &content_notes {
        const ACTIONABLE: [&str; 6] = ["decision", "rule", "case", "symptom", "service", "flow"];
        let actionable = n.tags.iter().any(|t| ACTIONABLE.contains(&t.as_str()))
            || !g.code_files_of(n).is_empty()
            || !g.symbols_of(n).is_empty();
        if !actionable {
            continue;
        }
        if !n.sections().iter().any(|sec| READ_AT.is_match(&sec.heading)) {
            missing_read_at.push(n.clone());
        }
    }

    // 3. Malformed quoted frontmatter values across all notes in scope (sources, fix_in, ask, owner)
    let mut malformed_meta: Vec<(String, &'static str, String)> = Vec::new();
    for n in &sg.nodes {
        for key in ["sources", "fix_in", "ask", "owner"] {
            for v in as_list(&n.meta, key) {
                if has_malformed_quote(&v) {
                    malformed_meta.push((n.ref_.clone(), key, py::first_chars(&clean(&v), 90).to_string()));
                    break;
                }
            }
        }
    }

    // 4. Suggested missing links
    let suggested = g.suggest_links(at, 10);

    // 5. Missing bilingual aliases
    let mut missing_aliases: Vec<(String, String, &'static str)> = Vec::new();
    for n in &content_notes {
        let aliases = as_list(&n.meta, "aliases");
        let title_has_th = has_thai(&n.title);
        let title_has_en = n.title.chars().any(|c| c.is_ascii_alphabetic());
        if aliases.is_empty() && (title_has_th != title_has_en) {
            missing_aliases.push((n.ref_.clone(), n.title.clone(), if title_has_th { "th-only" } else { "en-only" }));
        }
    }

    // 6. Notes with plain links_to only (no semantic typed relations yet)
    let mut untyped_only: Vec<String> = Vec::new();
    for n in &content_notes {
        let outs = g.out_typed(n);
        let has_plain = outs.iter().any(|e| e.rel == "links_to");
        let has_typed = outs.iter().any(|e| e.rel != "links_to" && e.rel != "superseded_by");
        if has_plain && !has_typed {
            untyped_only.push(n.ref_.clone());
        }
    }

    if as_json {
        let obj = json!({
            "notes": sg.nodes.len(),
            "content_notes": content_notes.len(),
            "near_duplicates": near_dups.iter().map(|(sc, a, b, why)| json!({
                "a": a.ref_, "a_title": a.title, "b": b.ref_, "b_title": b.title, "score": round3(*sc), "reason": why
            })).collect::<Vec<_>>(),
            "missing_where_to_read": missing_read_at.iter().map(|n| json!({
                "ref": n.ref_, "title": n.title, "tags": n.tags
            })).collect::<Vec<_>>(),
            "malformed_meta": malformed_meta.iter().map(|(r, k, s)| json!({
                "ref": r, "key": k, "sample": s
            })).collect::<Vec<_>>(),
            "orphans": sg.orphans.iter().map(|n| json!({"ref": n.ref_, "title": n.title})).collect::<Vec<_>>(),
            "suggested_links": suggested.iter().map(|s| json!({
                "from": s.from.ref_, "to": s.to.ref_, "suggested_rel": s.suggested_rel,
                "score": round3(s.score), "reasons": s.reasons
            })).collect::<Vec<_>>(),
            "missing_bilingual_aliases": missing_aliases.iter().map(|(r, t, l)| json!({
                "ref": r, "title": t, "lang": l
            })).collect::<Vec<_>>(),
            "untyped_links_only": {
                "count": untyped_only.len(),
                "notes": untyped_only.iter().take(15).collect::<Vec<_>>(),
            },
        });
        return (0, to_json(&obj), String::new());
    }

    let mut lines = vec![format!(
        "curate: {} notes ({} content) · {} near-duplicates · {} missing 'อ่านที่ไหน' · {} malformed meta · \
         {} orphans · {} link suggestions · {} missing bilingual aliases · {} untyped-only",
        sg.nodes.len(),
        content_notes.len(),
        near_dups.len(),
        missing_read_at.len(),
        malformed_meta.len(),
        sg.orphans.len(),
        suggested.len(),
        missing_aliases.len(),
        untyped_only.len(),
    )];
    if !near_dups.is_empty() {
        lines.push("  Near-duplicates (consider merging or superseding):".into());
        for (sc, a, b, why) in &near_dups {
            lines.push(clean(&format!("    [{:.2}] {} <-> {} ({why})", sc, a.ref_, b.ref_)));
        }
    }
    if !malformed_meta.is_empty() {
        lines.push("  Malformed frontmatter quotes:".into());
        for (r, k, sample) in malformed_meta.iter().take(20) {
            lines.push(clean(&format!("    {r}\t{k}: {sample}")));
        }
    }
    if !missing_read_at.is_empty() {
        lines.push("  Missing 'Where to read' / 'อ่านที่ไหน':".into());
        for n in missing_read_at.iter().take(15) {
            lines.push(clean(&format!("    {}\t{}", n.ref_, n.title)));
        }
    }
    if !sg.orphans.is_empty() {
        lines.push("  Orphans (no links):".into());
        for n in sg.orphans.iter().take(15) {
            lines.push(clean(&format!("    {}\t{}", n.ref_, n.title)));
        }
    }
    if !suggested.is_empty() {
        lines.push("  Suggested typed links:".into());
        for s in &suggested {
            let why = s.reasons.join("; ");
            lines.push(clean(&format!("    {} --({})--> {}\t({why})", s.from.ref_, s.suggested_rel, s.to.ref_)));
        }
    }
    if !missing_aliases.is_empty() {
        lines.push("  Missing bilingual aliases:".into());
        for (r, t, lang) in missing_aliases.iter().take(15) {
            lines.push(clean(&format!("    {r}\t{t} ({lang})")));
        }
    }
    if !untyped_only.is_empty() {
        lines.push(format!("  Plain links only (no semantic predicate yet, {} notes):", untyped_only.len()));
        for r in untyped_only.iter().take(10) {
            lines.push(format!("    {r}"));
        }
    }
    (0, lines.join("\n"), String::new())
}

pub fn cmd_curate(args: &[String]) -> Cmd {
    let (as_json, args) = flag(args, "--json");
    let (at, args) = scoped(&args);
    let Ok(at) = at else { return Ok(bad_in()) };
    if !args.is_empty() {
        return Err(Usage(args[0].clone()));
    }
    let lib = match library() {
        Ok(lib) => lib,
        Err(code) => return Ok(code),
    };
    let (code, out, err) = run_curate(&lib, &at, as_json);
    if !out.is_empty() {
        println!("{out}");
    }
    if !err.is_empty() {
        eprintln!("{err}");
    }
    Ok(code)
}
