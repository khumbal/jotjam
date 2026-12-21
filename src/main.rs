//! jotjam — the librarian of a knowledge library: plain markdown notes on shelves (git repos), one index, and the
//! commands an agent or a person reads and writes them with. It was ported from a Python program called kb, whose
//! answers it still gives (the comments say "the Python kb" where that decided something).
#![allow(dead_code)]

mod analyze;
mod base;
mod codes;
mod common;
mod context;
mod embed;
mod evaluate;
mod graph;
mod graph_cmd;
mod index;
mod lexicon;
mod lint;
mod mcp;
mod note;
mod pages;
mod py;
mod read;
mod recall;
mod review;
mod search;
mod text;
mod thai;
mod vectors;
mod verdict;
mod write;
#[cfg(test)] mod unit_tests;

use common::{fail, Usage};
use std::time::Instant;

fn usage() -> &'static str {
    include_str!("usage.txt").trim()
}

fn cmd_index(args: &[String]) -> i32 {
    let mode = args.first().map(String::as_str);
    if args.len() > 1 || !matches!(mode, None | Some("--rebuild") | Some("--quick")) {
        return fail("usage: jotjam index [--rebuild | --quick]", 64);
    }
    if mode == Some("--rebuild") {
        index::remove(&index::index_path());
    }
    let start = Instant::now();
    let mut lib = match index::Library::open() {
        Ok(lib) => lib,
        Err(e) => return fail(&e, 75),
    };
    if let Err(e) = lib.sync(mode != Some("--quick")) {
        return fail(&e, 1);
    }
    let shelves = base::shelves();
    let total: i64 = shelves.iter().map(|(name, _)| lib.count(name).unwrap_or(0)).sum();
    println!("{total} notes on {} shelves · analyzer {} · {:.1}s · {}", shelves.len(), lib.analyzer,
             start.elapsed().as_secs_f64(), lib.path);
    0
}

/// Every command, by name.
const COMMANDS: &[&str] = &["index", "find", "related", "mcp", "context", "shelves", "show", "links", "recent", "dict", "terms", "lint", "map", "atlas", "tree", "recall", "eval", "add", "review", "new", "init", "vectors", "path", "impact", "chain", "graph", "suggest-links", "curate"];
fn main() {
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);   // `jotjam find … | head`: the reader has what it wanted
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(command) = args.first().map(String::as_str) else {
        println!("{}", usage());
        std::process::exit(64);
    };
    let rest = &args[1..];
    let done: Result<i32, Usage> = match command {
        "index" => Ok(cmd_index(rest)),
        "find" => read::cmd_find(rest),
        "related" => read::cmd_related(rest),
        "mcp" => Ok(mcp::cmd_mcp(rest)),
        "context" => context::cmd_context(rest),
        "shelves" => read::cmd_shelves(rest),
        "show" => read::cmd_show(rest),
        "links" => read::cmd_links(rest),
        "recent" => read::cmd_recent(rest),
        "dict" => read::cmd_dict(rest),
        "terms" => read::cmd_terms(rest),
        "lint" => lint::cmd_lint(rest),
        "map" => pages::cmd_map(rest),
        "atlas" => pages::cmd_atlas(rest),
        "tree" => pages::cmd_tree(rest),
        "recall" => recall::cmd_recall(rest),
        "eval" => evaluate::cmd_eval(rest),
        "add" => write::cmd_add(rest),
        "review" => write::cmd_review(rest),
        "new" => write::cmd_new(rest),
        "init" => Ok(write::cmd_init(rest)),
        "vectors" => Ok(vectors::cmd_vectors(rest)),
        "path" => graph_cmd::cmd_path(rest),
        "impact" => graph_cmd::cmd_impact(rest),
        "chain" => graph_cmd::cmd_chain(rest),
        "graph" => graph_cmd::cmd_graph(rest),
        "suggest-links" => graph_cmd::cmd_suggest_links(rest),
        "curate" => graph_cmd::cmd_curate(rest),
        "--version" | "-V" => {
            println!("jotjam {}", env!("CARGO_PKG_VERSION"));
            Ok(0)
        }
        _ => {
            println!("{}", usage());
            Ok(64)
        }
    };
    let code = match done {
        Ok(code) => code,
        Err(Usage(odd)) if odd == "--help" => {
            println!("{}", usage());
            0
        }
        Err(Usage(odd)) => fail(
            &format!("{odd} is not an option of jotjam {command} here; text that starts with -- goes after a lone `--` (jotjam {command} … -- {odd})"),
            64,
        ),
    };
    std::process::exit(code);
}
