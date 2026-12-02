//! The embedder outside the program (not built into the released binary).
//!
//!     cargo run --release --example embed -- --fetch <model dir>   # download and convert bge-m3 there
//!     cargo run --release --example embed -- <model dir> < lines   # one JSON vector a line, for each line read
//!     cargo run --release --example embed -- --json <model dir>    # each line read is a JSON string (a text of
//!                                                                  # several lines on one)

#[path = "../src/embed.rs"]
#[allow(dead_code)]
mod embed;

use std::io::{BufRead, Write};
use std::path::Path;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["--fetch", dir] => {
            let start = Instant::now();
            embed::fetch(Path::new(dir)).map(|_| eprintln!("fetched in {:.1}s", start.elapsed().as_secs_f64()))
        }
        ["--convert", bin, out] => embed::convert(Path::new(bin), Path::new(out))
            .and_then(|_| embed::sha256_file(Path::new(out)))
            .map(|sum| eprintln!("{} bytes, sha256 {sum}", std::fs::metadata(out).map(|m| m.len()).unwrap_or(0))),
        [dir] if !dir.starts_with('-') => run(Path::new(dir), false),
        ["--json", dir] => run(Path::new(dir), true),
        _ => Err("usage: embed [--json] <model dir> < lines  |  embed --fetch <model dir>".into()),
    };
    if let Err(e) = code {
        eprintln!("embed: {e}");
        std::process::exit(1);
    }
}

fn run(dir: &Path, json: bool) -> Result<(), String> {
    let start = Instant::now();
    let embedder = embed::Embedder::open(dir)?;
    eprintln!("opened in {:.3}s", start.elapsed().as_secs_f64());
    let lines: Vec<String> = std::io::stdin()
        .lock()
        .lines()
        .map(|line| {
            let line = line.map_err(|e| e.to_string())?;
            if json { serde_json::from_str(&line).map_err(|e| format!("{line}: {e}")) } else { Ok(line) }
        })
        .collect::<Result<_, String>>()?;
    let start = Instant::now();
    let vectors = embedder.embed(&lines.iter().map(String::as_str).collect::<Vec<_>>())?;
    let took = start.elapsed().as_secs_f64();
    eprintln!("embedded {} texts in {took:.3}s ({:.1}/s)", lines.len(), lines.len() as f64 / took);
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    for v in vectors {
        writeln!(out, "{}", serde_json::to_string(&v).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    }
    out.flush().map_err(|e| e.to_string())
}
