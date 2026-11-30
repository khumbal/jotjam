//! kb — the knowledge library's program, in Rust. It keeps the same index as the Python kb (`bin/kb`), so the two
//! work side by side: what is ported runs here, the rest still runs there.

mod analyze;
mod base;
mod index;
mod py;
mod text;

use std::time::Instant;

const USAGE: &str = "kb (Rust) — the commands ported so far; the others are in the Python kb (bin/kb)

    kb index [--rebuild | --quick]  bring the search index in step now, checking every file (--rebuild: build it
                                    again from nothing; --quick: by git alone, as every command does)
    kb terms-of <text>              the index terms of a text, one a line (for comparing with the Python kb)";

fn fail(message: &str, code: i32) -> i32 {
    eprintln!("kb: {message}");
    code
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

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match args.first().map(String::as_str) {
        Some("index") => cmd_index(&args[1..]),
        Some("terms-of") => {
            for t in text::terms(&args[1..].join(" ")) {
                println!("{t}");
            }
            0
        }
        _ => {
            println!("{USAGE}");
            64
        }
    };
    std::process::exit(code);
}
