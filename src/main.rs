//! kb — the knowledge library's program, in Rust. It keeps the same index as the Python kb, so the two work side
#![allow(dead_code)] // while the port goes on: what a command not ported yet will read
//! by side while the port goes on: a command ported runs here, any other is handed to the Python kb.

mod analyze;
mod base;
mod codes;
mod common;
mod context;
mod evaluate;
mod graph;
mod index;
mod lexicon;
mod lint;
mod mcp;
mod note;
mod pages;
mod py;
mod read;
mod recall;
mod search;
mod text;
mod thai;
mod write;

use common::{fail, Usage};
use std::os::unix::process::CommandExt;
use std::time::Instant;

/// The usage text is the Python kb's own (the docstring of kb/cli.py): one text, never two that drift.
fn usage() -> &'static str {
    let source = include_str!("../kb/cli.py");
    let start = source.find("\"\"\"").map(|k| k + 3).unwrap_or(0);
    let end = source[start..].find("\"\"\"").map(|k| start + k).unwrap_or(source.len());
    source[start..end].trim()
}

fn cmd_index(args: &[String]) -> i32 {
    let mode = args.first().map(String::as_str);
    if args.len() > 1 || !matches!(mode, None | Some("--rebuild") | Some("--quick")) {
        return fail("usage: kb index [--rebuild | --quick]", 64);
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

/// The commands ported so far, by name.
const PORTED: &[&str] = &["index", "find", "related", "mcp", "context", "shelves", "show", "links", "recent", "dict", "terms", "lint", "map", "atlas", "tree", "recall", "eval", "add", "new", "init", "propose", "inbox", "accept", "reject"];
/// Every command kb has: one not ported yet runs in the Python kb.
const COMMANDS: &[&str] = &["shelves", "init", "find", "context", "show", "links", "related", "recent", "dict", "terms", "recall",
    "eval", "map", "atlas", "tree", "lint", "index", "mcp", "add", "new", "propose", "inbox", "accept", "reject"];

/// A command not ported yet runs in the Python kb: `$KB_PYTHON` (a `bin/kb`), else the one beside this program's
/// build (`<repo>/bin/kb` from `<repo>/target/release/kb`).
fn python_kb(args: &[String]) -> i32 {
    let beside = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.parent()?.parent()?.join("bin").join("kb")));
    let script = std::env::var_os("KB_PYTHON").map(std::path::PathBuf::from).or(beside);
    match script.filter(|p| p.is_file()) {
        Some(p) => {
            let failed = std::process::Command::new("python3").arg(p).args(args).exec();
            fail(&format!("python3: {failed}"), 1)
        }
        None => fail(&format!("kb {} is not in the Rust kb yet, and the Python kb was not found (set KB_PYTHON to its bin/kb)", args[0]), 69),
    }
}

fn main() {
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);   // `kb find … | head`: the reader has what it wanted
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
        "new" => write::cmd_new(rest),
        "init" => Ok(write::cmd_init(rest)),
        "propose" => Ok(write::cmd_propose(rest)),
        "inbox" => Ok(write::cmd_inbox(rest)),
        "accept" => Ok(write::cmd_accept(rest)),
        "reject" => Ok(write::cmd_reject(rest)),
        "--ported" => {
            println!("{}", PORTED.join("\n"));
            Ok(0)
        }
        other if COMMANDS.contains(&other) => Ok(python_kb(&args)),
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
            &format!("{odd} is not an option of kb {command} here; text that starts with -- goes after a lone `--` (kb {command} … -- {odd})"),
            64,
        ),
    };
    std::process::exit(code);
}
