//! The embedder (src/embed.rs) against the vectors sentence-transformers made with the same model and revision
//! (tests/embed_refs.json: English, Thai, mixed, a code, the empty text, one letter, and two texts beyond 512 tokens).
//!
//! ```text
//! cargo run --release --example embed -- --fetch DIR                   once: download and convert bge-m3 (2.3 GB)
//! JOTJAM_MODEL_DIR=DIR cargo test --release --test embed               the vectors, compared
//! ```
//!
//! Without JOTJAM_MODEL_DIR naming a fetched model (as in CI, which does not download 2.3 GB) only the checks that
//! need no model run, and it says so.

#[path = "../src/embed.rs"]
#[allow(dead_code)]
mod embed;

use std::path::{Path, PathBuf};

fn cosine(a: &[f32], b: &[f32]) -> f64 {
    let dot: f64 = a.iter().zip(b).map(|(x, y)| *x as f64 * *y as f64).sum();
    let na: f64 = a.iter().map(|x| (*x as f64).powi(2)).sum::<f64>().sqrt();
    let nb: f64 = b.iter().map(|x| (*x as f64).powi(2)).sum::<f64>().sqrt();
    dot / (na * nb)
}

fn check(failures: &mut Vec<String>, ok: bool, what: String) {
    if !ok {
        failures.push(what);
    }
}

/// What needs no model: a folder is fetched only with the marker and every file it names.
fn without_model(failures: &mut Vec<String>) {
    let dir = std::env::temp_dir().join(format!("jotjam-embed-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    check(failures, !embed::is_fetched(&dir), "an empty folder counts as fetched".into());
    check(failures, embed::Embedder::open(&dir).is_err(), "an empty folder opens".into());
    std::fs::write(dir.join(embed::MARKER), "{}").unwrap();
    check(failures, !embed::is_fetched(&dir), "a folder with a marker and no model counts as fetched".into());
    std::fs::write(dir.join("config.json"), "{}").unwrap();
    check(failures, embed::sha256_file(&dir.join("config.json")).ok().as_deref()
              == Some("44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a"), "sha256 of {}".into());
    let _ = std::fs::remove_dir_all(&dir);
}

fn with_model(dir: &Path, failures: &mut Vec<String>) {
    let refs: serde_json::Value =
        serde_json::from_str(include_str!("embed_refs.json")).expect("tests/embed_refs.json");
    let texts: Vec<&str> = refs["texts"].as_array().unwrap().iter().map(|t| t.as_str().unwrap()).collect();
    let want: Vec<Vec<f32>> = refs["vectors"].as_array().unwrap().iter()
        .map(|v| v.as_array().unwrap().iter().map(|x| x.as_f64().unwrap() as f32).collect())
        .collect();
    let embedder = match embed::Embedder::open(dir) {
        Ok(e) => e,
        Err(e) => return failures.push(format!("open: {e}")),
    };
    let got = match embedder.embed(&texts) {
        Ok(v) => v,
        Err(e) => return failures.push(format!("embed: {e}")),
    };
    check(failures, got.len() == texts.len(), format!("{} vectors for {} texts", got.len(), texts.len()));
    let mut cosines = Vec::new();
    for (i, (g, w)) in got.iter().zip(&want).enumerate() {
        let norm: f32 = g.iter().map(|x| x * x).sum::<f32>().sqrt();
        check(failures, g.len() == embed::DIMS, format!("text {i}: {} numbers", g.len()));
        check(failures, (norm - 1.0).abs() < 1e-4, format!("text {i}: norm {norm}"));
        let c = cosine(g, w);
        check(failures, c >= 0.999, format!("text {i} ({:?}…): cosine {c:.6} with the reference",
                                              texts[i].chars().take(30).collect::<String>()));
        cosines.push(c);
    }
    cosines.sort_by(f64::total_cmp);
    if !cosines.is_empty() {
        println!("embed: {} texts, cosine with sentence-transformers: min {:.6}, median {:.6}", cosines.len(),
                 cosines[0], cosines[cosines.len() / 2]);
    }
    // alone, a text gets the vector it got among others (padding and its mask change nothing)
    for i in [0, 4, 5] {
        match embedder.embed(&texts[i..=i]) {
            Ok(v) => {
                let c = cosine(&v[0], &got[i]);
                check(failures, c > 0.99999, format!("text {i} alone: cosine {c:.7} with it in a batch"));
            }
            Err(e) => failures.push(format!("embed: {e}")),
        }
    }
    check(failures, embedder.embed(&[]).is_ok_and(|v| v.is_empty()), "no texts, some vectors".into());
}

fn main() {
    let mut failures = Vec::new();
    without_model(&mut failures);
    match std::env::var_os("JOTJAM_MODEL_DIR").map(PathBuf::from) {
        Some(dir) if embed::is_fetched(&dir) => with_model(&dir, &mut failures),
        Some(dir) => println!("embed: the vectors were NOT checked: JOTJAM_MODEL_DIR ({}) holds no fetched model \
                               (cargo run --release --example embed -- --fetch DIR)", dir.display()),
        None => println!("embed: the vectors were NOT checked: no model (set JOTJAM_MODEL_DIR to a folder \
                          `cargo run --release --example embed -- --fetch DIR` filled)"),
    }
    for f in &failures {
        println!("embed: FAILED: {f}");
    }
    if !failures.is_empty() {
        std::process::exit(1);
    }
    println!("embed: ok");
}
