//! The reading commands. As `kb/read.py`.

use crate::common::{bad_in, clean, described, emit_json, fail, flag, free_text, log_gap, note_json, round3, scoped, Usage};
use crate::graph::{summary, Graph};
use crate::index::Library;
use crate::lexicon::Lexicon;
use crate::note::Note;
use crate::py;
use crate::search::where_scope;
use serde_json::{json, Value};
use std::rc::Rc;

pub type Cmd = Result<i32, Usage>;

/// The index of this run, or why there is none (said, with the exit code to leave with).
pub fn library() -> Result<Library, i32> {
    Library::ready().map_err(|e| fail(&e, if e.contains("busy") { 75 } else { 1 }))
}

/// Tell what the dictionary added to a search, so a reader knows why a note without the word was found.
pub fn said_too(lexicon: &Lexicon, query: &str, scope: &str) {
    let found = lexicon.expand(query, scope);
    if !found.is_empty() {
        eprintln!("{}", clean(&format!("kb: also searched, from the library's dictionary: {}", described(&found))));
    }
}

/// No note, or several, by that name: say which notes were likely meant, so an agent can name one.
pub fn not_one(lib: &Library, name: &str, found: &[Rc<Note>]) -> i32 {
    if found.is_empty() {
        let near = lib.search(name, &None, Some(&Lexicon::new(lib)), 5);
        let meant = near.iter().take(5).map(|(_, n)| format!("{} ({})", n.ref_, n.title)).collect::<Vec<_>>().join(", ");
        eprintln!("kb: 0 notes are named {}{}", py::repr(name), if near.is_empty() { String::new() } else { format!(": did you mean {meant}") });
    } else {
        eprintln!("kb: {} notes are named {}: {}", found.len(), py::repr(name),
                  found.iter().take(8).map(|n| n.ref_.as_str()).collect::<Vec<_>>().join(", "));
    }
    2
}

pub fn cmd_find(args: &[String]) -> Cmd {
    let (as_json, args) = flag(args, "--json");
    let (at, args) = scoped(&args);
    let Ok(at) = at else { return Ok(bad_in()) };
    let query = free_text(&args)?;
    if py::strip(&query).is_empty() {
        return Ok(fail("usage: kb find [--in SHELF[:PATH]] [--json] <text>", 64));
    }
    let lib = match library() {
        Ok(lib) => lib,
        Err(code) => return Ok(code),
    };
    let lexicon = Lexicon::new(&lib);
    said_too(&lexicon, &query, &where_scope(&at));
    let hits = lib.search(&query, &at, Some(&lexicon), 20);
    log_gap(&query, hits.len());
    if as_json {
        emit_json(&Value::Array(hits.iter().map(|(score, n)| note_json(n, vec![("score", json!(round3(*score)))])).collect()));
    } else {
        for (_, n) in &hits {
            println!("{}\t{}\tas_of {}", n.ref_, n.title, n.as_of());
        }
    }
    Ok(if hits.is_empty() { 2 } else { 0 })
}

pub fn cmd_related(args: &[String]) -> Cmd {
    let (as_json, args) = flag(args, "--json");
    let name = free_text(&args)?;
    let lib = match library() {
        Ok(lib) => lib,
        Err(code) => return Ok(code),
    };
    let found = lib.matches(&name, None);
    if found.len() != 1 {
        return Ok(not_one(&lib, &name, &found));
    }
    let mut rows = Graph::new(&lib).related(&found[0], 5);
    rows.truncate(20);
    if as_json {
        emit_json(&Value::Array(
            rows.iter()
                .map(|(m, w, why)| {
                    let mut once: Vec<&String> = Vec::new();
                    for r in why {
                        if !once.contains(&r) {
                            once.push(r);
                        }
                    }
                    note_json(m, vec![("weight", json!(round3(*w))), ("why", json!(once))])
                })
                .collect(),
        ));
    } else {
        for (m, _, why) in &rows {
            println!("{}\t{}\tas_of {}\t{}", m.ref_, m.title, m.as_of(), summary(why));
        }
    }
    Ok(if rows.is_empty() { 2 } else { 0 })
}
