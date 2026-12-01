//! The embedder of a meaning search: a text becomes a vector of 1,024 numbers, computed on this machine, so that
//! texts of the same meaning (in Thai or English) lie close together. The model is BAAI/bge-m3 (MIT; XLM-RoBERTa
//! large, 568M parameters), pinned to one revision; its dense vector is the first token's (CLS) last hidden state,
//! L2-normalised, as sentence-transformers makes it.
//!
//! `fetch` downloads the model once into a folder (by `curl`, as the program already runs `git`), checks every
//! byte against the sizes and SHA-256 sums below, and turns PyTorch's file into a safetensors one; `Embedder::open`
//! maps that file into memory and reads its numbers where they lie, and `Embedder::embed` runs the model's forward
//! pass, written below, on every core: the tokens of several texts stacked into one matrix for the layers' matrix
//! products (the gemm crate's kernels), each text's attention computed on its own, so nothing is padded. The
//! download is the only traffic: no text leaves the machine.
//!
//! What it costs on 4 cores (Xeon, AVX-512): `open` takes a few milliseconds, and the tokenizer (0.8–1 s to read)
//! is read meanwhile on a thread of its own; one short question then takes 0.1–0.12 s, and a whole process that
//! opens the model, embeds one question and ends 1.1–1.3 s with the file in the page cache, 2 s without. The
//! process's own memory is 0.3 GB, nearly all of it the tokenizer's tables; the layers' 1.2 GB it reads stay in
//! the page cache, shared, not copied. It embeds 15 passages a second of 25–65 tokens and 6.6 of 60–120 (PyTorch
//! with sentence-transformers on the same cores: 12 and 5.1–5.8); the musl build 5–10% fewer, as musl's malloc
//! maps and unmaps gemm's packing buffers at every call.
//!
//! This file stands alone (it uses no other module of the program), so `examples/embed.rs` and `tests/embed.rs`
//! include it as it is.

use candle_core::{DType, Tensor};
use gemm::Parallelism;
use memmap2::Mmap;
use rayon::prelude::*;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, OnceLock};
use std::thread::JoinHandle;
use tokenizers::{Tokenizer, TruncationDirection, TruncationParams, TruncationStrategy};

type Res<T> = Result<T, String>;

/// The model's repository on Hugging Face, and the commit of it every file is taken from (never a pull request's
/// ref: a file under `refs/pr/` is anyone's).
pub const REPO: &str = "BAAI/bge-m3";
pub const REVISION: &str = "5617a9f61b028005a4858fdac845db406aefb181";
/// The numbers in a vector.
pub const DIMS: usize = 1024;
/// The tokens a text is cut to, the first and last (`<s>`, `</s>`) included: sentence-transformers' max_seq_length.
pub const MAX_TOKENS: usize = 512;

/// A file by its size and SHA-256.
pub struct Pinned {
    pub name: &'static str,
    pub size: u64,
    pub sha256: &'static str,
}

/// What is downloaded, from the repository's root at `REVISION`.
pub const DOWNLOADS: [Pinned; 3] = [
    Pinned { name: "config.json", size: 687,
             sha256: "26159e7ad065073448460117eb24b7a4572f6f4e78eadff65dc0a11c052449fa" },
    Pinned { name: "tokenizer.json", size: 17_098_108,
             sha256: "21106b6d7dab2952c1d496fb21d5dc9db75c28ed361a05f5020bbba27810dd08" },
    Pinned { name: "pytorch_model.bin", size: 2_271_145_830,
             sha256: "b5e0ce3470abf5ef3831aa1bd5553b486803e83251590ab7ff35a117cf6aad38" },
];

/// `pytorch_model.bin` as `convert` writes it: the same tensors by the same names, f32, in name order. The
/// conversion gives the same bytes every time, so they are pinned too. (They are also the bytes of the
/// `model.safetensors` Hugging Face's conversion bot offers in a pull request of the repository, which is not
/// taken from there: a pull request's file is anyone's.)
pub const CONVERTED: Pinned = Pinned {
    name: "model.safetensors", size: 2_271_064_456,
    sha256: "993b2248881724788dcab8c644a91dfd63584b6e5604ff2037cb5541e1e38e7e",
};

/// The file `fetch` writes last, saying what the folder holds; a folder without it is not a fetched model.
pub const MARKER: &str = "jotjam-embed.json";

const URL: &str = "https://huggingface.co";
const BIN: &str = "pytorch_model.bin";

fn marker_text() -> String {
    let file = |p: &Pinned| serde_json::json!({"size": p.size, "sha256": p.sha256});
    let files = serde_json::json!({
        "config.json": file(&DOWNLOADS[0]),
        "tokenizer.json": file(&DOWNLOADS[1]),
        "model.safetensors": file(&CONVERTED),
    });
    let marker = serde_json::json!({
        "model": REPO, "revision": REVISION, "dims": DIMS, "max_tokens": MAX_TOKENS,
        "converted_from": {"pytorch_model.bin": file(&DOWNLOADS[2])},
        "files": files,
    });
    serde_json::to_string_pretty(&marker).unwrap_or_default() + "\n"
}

fn size_of(path: &Path) -> Option<u64> {
    fs::metadata(path).ok().filter(|m| m.is_file()).map(|m| m.len())
}

/// Whether `dir` holds a whole fetched model: the marker as this program writes it, and each file it names at its
/// size (the sums were checked when it was written).
pub fn is_fetched(dir: &Path) -> bool {
    fs::read_to_string(dir.join(MARKER)).is_ok_and(|m| m == marker_text())
        && [&DOWNLOADS[0], &DOWNLOADS[1], &CONVERTED].iter().all(|p| size_of(&dir.join(p.name)) == Some(p.size))
}

/// The SHA-256 of a file, in hex.
pub fn sha256_file(path: &Path) -> Res<String> {
    let mut file = fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = file.read(&mut buf).map_err(|e| format!("{}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Whether the file is the one pinned, by size and then by sum.
fn matches(path: &Path, pinned: &Pinned) -> Res<bool> {
    Ok(size_of(path) == Some(pinned.size) && sha256_file(path)? == pinned.sha256)
}

fn part(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".part");
    path.with_file_name(name)
}

/// Downloads one pinned file to `dir`, through `<name>.part`: curl retries a dropped connection and goes on where it
/// stopped; a part that turns out wrong is thrown away and fetched once more from its start.
fn download(dir: &Path, pinned: &Pinned) -> Res<()> {
    let target = dir.join(pinned.name);
    let partial = part(&target);
    let url = format!("{URL}/{REPO}/resolve/{REVISION}/{}", pinned.name);
    for attempt in 1..=2 {
        eprintln!("jotjam: fetching {} ({:.1} MB) from {URL}/{REPO} at {}", pinned.name,
                  pinned.size as f64 / 1e6, &REVISION[..7]);
        if size_of(&partial).is_some_and(|n| n > pinned.size) {
            let _ = fs::remove_file(&partial);
        }
        let status = Command::new("curl")
            .args(["--fail", "--location", "--proto", "=https", "--progress-bar", "--continue-at", "-"])
            .args(["--retry", "8", "--retry-delay", "3", "--retry-all-errors", "--connect-timeout", "30"])
            .args(["--speed-limit", "1024", "--speed-time", "60"])
            .arg("--output").arg(&partial).arg(&url)
            .status()
            .map_err(|e| format!("could not run curl: {e}"))?;
        if !status.success() {
            // a part already whole can make curl's resume fail (nothing left to ask for): its sum decides
            if size_of(&partial) == Some(pinned.size) {
                eprintln!("jotjam: {} is whole already", pinned.name);
            } else {
                let _ = fs::remove_file(&partial);
                if attempt == 2 {
                    return Err(format!("could not download {url} (curl: {status})"));
                }
                continue;
            }
        }
        if matches(&partial, pinned)? {
            return fs::rename(&partial, &target).map_err(|e| format!("{}: {e}", target.display()));
        }
        let _ = fs::remove_file(&partial);
        if attempt == 2 {
            return Err(format!("{url}: not the pinned file (size {}, sha256 {})", pinned.size, pinned.sha256));
        }
        eprintln!("jotjam: {} is not the pinned file; fetching it again", pinned.name);
    }
    Ok(())
}

/// Downloads the model into `dir` (made if missing), checks it and converts it, so that `Embedder::open(dir)` can
/// run it. About 2.3 GB is downloaded and 2.3 GB kept. A folder fetched already is left as it is; a fetch that was
/// cut short goes on from what is whole, and the folder counts as fetched only once the marker is written, last.
pub fn fetch(dir: &Path) -> Res<()> {
    if is_fetched(dir) {
        eprintln!("jotjam: {REPO} at {} is in {} already", &REVISION[..7], dir.display());
        return Ok(());
    }
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let marker = dir.join(MARKER);
    if size_of(&marker).is_some() {
        fs::remove_file(&marker).map_err(|e| format!("{}: {e}", marker.display()))?;
    }
    let converted = dir.join(CONVERTED.name);
    let have_converted = matches(&converted, &CONVERTED)?;
    for pinned in &DOWNLOADS {
        let path = dir.join(pinned.name);
        if pinned.name == BIN && have_converted {
            continue;
        }
        if size_of(&path).is_some() && matches(&path, pinned)? {
            continue;
        }
        download(dir, pinned)?;
    }
    if !have_converted {
        convert(&dir.join(BIN), &converted)?;
        if !matches(&converted, &CONVERTED)? {
            let _ = fs::remove_file(&converted);
            return Err(format!("{}: the conversion did not give the pinned file", converted.display()));
        }
    }
    let bin = dir.join(BIN);
    if size_of(&bin).is_some() {
        fs::remove_file(&bin).map_err(|e| format!("{}: {e}", bin.display()))?;
    }
    let tmp = part(&marker);
    fs::write(&tmp, marker_text()).map_err(|e| format!("{}: {e}", tmp.display()))?;
    fs::rename(&tmp, &marker).map_err(|e| format!("{}: {e}", marker.display()))?;
    eprintln!("jotjam: {REPO} at {} is ready in {}", &REVISION[..7], dir.display());
    Ok(())
}

fn safetensors_dtype(dtype: DType) -> Res<(&'static str, DType)> {
    Ok(match dtype {
        DType::F16 | DType::BF16 | DType::F32 | DType::F64 => ("F32", DType::F32),
        DType::I64 => ("I64", DType::I64),
        DType::U8 => ("U8", DType::U8),
        DType::U32 => ("U32", DType::U32),
        other => return Err(format!("a tensor of {other:?}, which the conversion does not keep")),
    })
}

/// Writes the tensors of a PyTorch file as safetensors: floats as f32, the same names, in name order. The file is
/// read only by candle's own pickle reader, which builds the tensors' table and runs none of the file's code; the
/// tensors are copied one at a time (the largest, the word embeddings, is 1 GB), into `<out>.part` first.
pub fn convert(bin: &Path, out: &Path) -> Res<()> {
    let err = |e: candle_core::Error| format!("{}: {e}", bin.display());
    eprintln!("jotjam: converting {} to {}", bin.display(), out.display());
    let pth = candle_core::pickle::PthTensors::new(bin, None).map_err(err)?;
    let mut names: Vec<&String> = pth.tensor_infos().keys().collect();
    names.sort();
    if names.is_empty() {
        return Err(format!("{}: no tensors", bin.display()));
    }
    // the header: each tensor's type, shape and place
    let mut header = serde_json::Map::new();
    header.insert("__metadata__".into(), serde_json::json!({"format": "pt"}));
    let mut offset = 0usize;
    let mut kept = Vec::new();
    for name in &names {
        let info = &pth.tensor_infos()[*name];
        let (label, dtype) = safetensors_dtype(info.dtype)?;
        let shape = info.layout.dims().to_vec();
        let bytes = shape.iter().product::<usize>() * dtype.size_in_bytes();
        header.insert((*name).clone(), serde_json::json!({
            "dtype": label, "shape": shape, "data_offsets": [offset, offset + bytes],
        }));
        offset += bytes;
        kept.push((*name, dtype, bytes));
    }
    let mut head = serde_json::to_string(&serde_json::Value::Object(header)).map_err(|e| e.to_string())?;
    while head.len() % 8 != 0 {
        head.push(' '); // the data starts 8-aligned, as safetensors' own writer leaves it
    }
    let tmp = part(out);
    let write_err = |e: std::io::Error| format!("{}: {e}", tmp.display());
    let mut w = BufWriter::with_capacity(1 << 22, fs::File::create(&tmp).map_err(write_err)?);
    w.write_all(&(head.len() as u64).to_le_bytes()).map_err(write_err)?;
    w.write_all(head.as_bytes()).map_err(write_err)?;
    for (i, (name, dtype, bytes)) in kept.iter().enumerate() {
        let tensor = pth.get(name).map_err(err)?.ok_or_else(|| format!("{}: no tensor {name}", bin.display()))?;
        let tensor = tensor.to_dtype(*dtype).map_err(err)?;
        let written = write_tensor(&tensor, &mut w).map_err(|e| format!("{name}: {e}"))?;
        if written != *bytes {
            return Err(format!("{name}: {written} bytes where {bytes} were due"));
        }
        if (i + 1) % 50 == 0 || i + 1 == kept.len() {
            eprintln!("jotjam: converted {}/{} tensors", i + 1, kept.len());
        }
    }
    w.into_inner().map_err(|e| write_err(e.into_error()))?.sync_all().map_err(write_err)?;
    fs::rename(&tmp, out).map_err(|e| format!("{}: {e}", out.display()))
}

/// Writes a tensor's values, little-endian, a slice of rows at a time; the bytes written.
fn write_tensor(tensor: &Tensor, w: &mut impl Write) -> Res<usize> {
    let e = |e: candle_core::Error| e.to_string();
    let io = |e: std::io::Error| e.to_string();
    let tensor = tensor.contiguous().map_err(e)?;
    let rows = tensor.dims().first().copied().unwrap_or(1).max(1);
    let per_row = tensor.elem_count() / rows.max(1);
    let step = (4 << 20) / per_row.max(1) + 1; // about 4M values at a time
    let mut written = 0;
    let mut start = 0;
    while start < rows {
        let n = step.min(rows - start);
        let piece = if tensor.rank() == 0 { tensor.clone() } else { tensor.narrow(0, start, n).map_err(e)? };
        let piece = piece.flatten_all().map_err(e)?;
        let bytes: Vec<u8> = match tensor.dtype() {
            DType::F32 => piece.to_vec1::<f32>().map_err(e)?.iter().flat_map(|v| v.to_le_bytes()).collect(),
            DType::I64 => piece.to_vec1::<i64>().map_err(e)?.iter().flat_map(|v| v.to_le_bytes()).collect(),
            DType::U32 => piece.to_vec1::<u32>().map_err(e)?.iter().flat_map(|v| v.to_le_bytes()).collect(),
            DType::U8 => piece.to_vec1::<u8>().map_err(e)?,
            other => return Err(format!("cannot write {other:?}")),
        };
        w.write_all(&bytes).map_err(io)?;
        written += bytes.len();
        start += n;
    }
    Ok(written)
}

/// The architecture of bge-m3 (XLM-RoBERTa large), which the forward pass below is written for; `Embedder::open`
/// checks config.json and every weight's shape against it.
const LAYERS: usize = 24;
const HIDDEN: usize = 1024;
const HEADS: usize = 16;
const HEAD: usize = HIDDEN / HEADS;
const FFN: usize = 4096;
const VOCAB: usize = 250_002;
const POSITIONS: usize = 8194;
/// The padding token, which also offsets the positions: the first token's position is `PAD + 1`.
const PAD: u32 = 1;
const EPS: f32 = 1e-5;

/// How many tokens are run together at most: the tokens of several texts are stacked into one matrix for the
/// layers' matrix products (no padding: each text's attention is computed on its own), so a batch costs what its
/// tokens cost, and larger matrices keep the cores busier (measured: 1,024 tokens a batch ran 5–10% slower, 4,096
/// and 8,192 no faster).
const BATCH_TOKENS: usize = 2048;

/// A tensor's place in the weights file, counted in numbers (f32) from the start of its data.
#[derive(Clone, Copy)]
struct Span {
    at: usize,
    len: usize,
}

/// A linear layer: the weight is (out, in), row after row, as PyTorch keeps it, and is used as it lies.
#[derive(Clone, Copy)]
struct Linear {
    weight: Span,
    bias: Span,
}

#[derive(Clone, Copy)]
struct Norm {
    weight: Span,
    bias: Span,
}

struct Layer {
    query: Linear,
    key: Linear,
    value: Linear,
    attention_out: Linear,
    attention_norm: Norm,
    up: Linear,
    down: Linear,
    out_norm: Norm,
}

/// The weights file, memory-mapped: its numbers are read where they lie, in the page cache, never copied.
struct Weights {
    map: Mmap,
    /// Where the numbers start in the file, after the safetensors header (8-aligned, as `convert` writes it).
    start: usize,
}

/// The bytes as f32s, or None where they do not start at an f32's alignment or do not end on one.
fn as_floats(bytes: &[u8]) -> Option<&[f32]> {
    // SAFETY: any four bytes are a valid f32 (no invalid bit patterns), and `align_to` puts in its middle part only
    // whole, aligned f32s; the cast is refused unless that middle part is all the bytes.
    let (before, floats, after) = unsafe { bytes.align_to::<f32>() };
    (before.is_empty() && after.is_empty()).then_some(floats)
}

impl Weights {
    /// Maps the file and parses its header (a JSON table of each tensor's type, shape and place).
    fn open(path: &Path) -> Res<(Weights, serde_json::Map<String, serde_json::Value>)> {
        if cfg!(target_endian = "big") {
            return Err("the weights are little-endian, and this machine is not".into());
        }
        let file = fs::File::open(path).map_err(|e| e.to_string())?;
        // SAFETY: the map is read-only, and what it maps must not change while it is mapped. The file is this
        // program's own, checked when it was fetched; `fetch` never rewrites it in place (it writes `<name>.part`
        // and renames it over, which leaves a mapped file as it was), and nothing else of the program writes it.
        let map = unsafe { Mmap::map(&file) }.map_err(|e| e.to_string())?;
        let size = map.get(..8).ok_or("shorter than a safetensors header")?;
        let size = u64::from_le_bytes(size.try_into().map_err(|_| "no header")?) as usize;
        let start = size.checked_add(8).filter(|&s| s <= map.len()).ok_or("a header beyond the file's end")?;
        let header = serde_json::from_slice(&map[8..start]).map_err(|e| format!("its header: {e}"))?;
        let weights = Weights { map, start };
        if as_floats(&weights.map[start..]).is_none() {
            return Err("its numbers are not 4-aligned in memory, so they cannot be read where they lie".into());
        }
        Ok((weights, header))
    }

    /// Every number of the file, after the header.
    fn floats(&self) -> &[f32] {
        as_floats(&self.map[self.start..]).unwrap_or(&[]) // checked by `open`: never empty
    }

    fn get(&self, span: Span) -> &[f32] {
        &self.floats()[span.at..span.at + span.len]
    }

    /// A tensor's place, by its name in the header, checked to be f32 of the shape given and inside the file.
    fn span(&self, header: &serde_json::Map<String, serde_json::Value>, name: &str, shape: &[usize]) -> Res<Span> {
        let info = header.get(name).ok_or_else(|| format!("no tensor {name}"))?;
        let numbers = |key: &str| -> Option<Vec<usize>> {
            info.get(key)?.as_array()?.iter().map(|v| v.as_u64().map(|v| v as usize)).collect()
        };
        let len: usize = shape.iter().product();
        let bad = |what: String| format!("tensor {name}: {what}");
        if info.get("dtype").and_then(|d| d.as_str()) != Some("F32") {
            return Err(bad(format!("{} where F32 is due", info.get("dtype").unwrap_or(&serde_json::Value::Null))));
        }
        if numbers("shape").as_deref() != Some(shape) {
            return Err(bad(format!("shape {:?} where {shape:?} is due", numbers("shape"))));
        }
        match numbers("data_offsets").as_deref() {
            Some(&[from, to]) if from % 4 == 0 && to.checked_sub(from) == Some(len * 4)
                && to <= self.map.len() - self.start => Ok(Span { at: from / 4, len }),
            other => Err(bad(format!("data_offsets {other:?} do not hold {len} f32s inside the file"))),
        }
    }
}

/// Checks config.json against the architecture this file runs.
fn check_config(dir: &Path) -> Res<()> {
    let text = fs::read_to_string(dir.join("config.json")).map_err(|e| format!("config.json: {e}"))?;
    let config: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("config.json: {e}"))?;
    let want = serde_json::json!({
        "model_type": "xlm-roberta", "hidden_size": HIDDEN, "num_hidden_layers": LAYERS,
        "num_attention_heads": HEADS, "intermediate_size": FFN, "vocab_size": VOCAB,
        "max_position_embeddings": POSITIONS, "pad_token_id": PAD, "type_vocab_size": 1, "hidden_act": "gelu",
        "layer_norm_eps": 1e-5, "position_embedding_type": "absolute",
    });
    for (key, value) in want.as_object().into_iter().flatten() {
        if config.get(key) != Some(value) {
            return Err(format!("config.json: {key} is {}, where this embedder runs {value}",
                               config.get(key).unwrap_or(&serde_json::Value::Null)));
        }
    }
    Ok(())
}

/// The model, ready to embed.
pub struct Embedder {
    weights: Weights,
    /// The tokenizer, once read: `open` has a thread of its own read it (see there), and the first `embed` waits
    /// for that thread and keeps what it read here.
    tokenizer: OnceLock<Res<Tokenizer>>,
    reading: Mutex<Option<JoinHandle<Res<Tokenizer>>>>,
    word: Span,
    position: Span,
    token_type: Span,
    norm: Norm,
    layers: Vec<Layer>,
}

impl Drop for Embedder {
    /// Dropping the tokenizer takes a third of a second (its trie has a hash map in every node), so a thread of its
    /// own drops it: a process that ends meanwhile does not wait for it, and one that goes on is not held up.
    fn drop(&mut self) {
        let tokenizer = self.tokenizer.take();
        let reading = self.reading.get_mut().ok().and_then(Option::take);
        let _ = std::thread::Builder::new().spawn(move || drop((tokenizer, reading.map(JoinHandle::join))));
    }
}

/// The buffers a batch runs in, reused from layer to layer and from batch to batch (fresh memory costs a page
/// fault every 4 KB). Each holds a row of numbers per token, or in the last layer per text.
#[derive(Default)]
struct Work {
    x: Vec<f32>,
    q: Vec<f32>,
    k: Vec<f32>,
    v: Vec<f32>,
    heads: Vec<f32>,
    context: Vec<f32>,
    up: Vec<f32>,
    /// The input and the product of few rows, column after column (see `product`).
    columns: Vec<f32>,
}

impl Work {
    fn reserve(&mut self, tokens: usize) {
        for buffer in [&mut self.x, &mut self.q, &mut self.k, &mut self.v, &mut self.heads, &mut self.context] {
            if buffer.len() < tokens * HIDDEN {
                buffer.resize(tokens * HIDDEN, 0.0);
            }
        }
        if self.up.len() < tokens * FFN {
            self.up.resize(tokens * FFN, 0.0);
        }
    }
}

/// Reads tokenizer.json, set to cut a text at `MAX_TOKENS` and to pad nothing.
fn read_tokenizer(path: &Path) -> Res<Tokenizer> {
    let mut tokenizer = Tokenizer::from_file(path).map_err(|e| format!("tokenizer.json: {e}"))?;
    tokenizer.with_padding(None);
    tokenizer
        .with_truncation(Some(TruncationParams {
            max_length: MAX_TOKENS,
            strategy: TruncationStrategy::LongestFirst,
            stride: 0,
            direction: TruncationDirection::Right,
        }))
        .map_err(|e| format!("tokenizer.json: {e}"))?;
    Ok(tokenizer)
}

impl Embedder {
    /// Opens a model `fetch` put in `dir`. The weights are memory-mapped and read where they lie, so opening reads
    /// only the file's header; the numbers are paged in as they are first used (and the kernel is asked to read the
    /// layers' 1.2 GB ahead, which any text needs). Reading tokenizer.json is what takes time (0.6 s: the tokenizers
    /// crate builds a trie of its 250,002 pieces), so a thread of its own does it, while the caller goes on; the
    /// first `embed` waits for it, and reports its error if it had one.
    pub fn open(dir: &Path) -> Res<Embedder> {
        if !is_fetched(dir) {
            return Err(format!("{}: no model fetched there (or its fetch did not finish)", dir.display()));
        }
        let path = dir.join("tokenizer.json");
        let (tokenizer, reading) = match std::thread::Builder::new().spawn(move || read_tokenizer(&path)) {
            Ok(handle) => (OnceLock::new(), Some(handle)),
            Err(_) => (OnceLock::from(read_tokenizer(&dir.join("tokenizer.json"))), None),
        };
        check_config(dir)?;
        let path = dir.join(CONVERTED.name);
        let (weights, header) = Weights::open(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let span = |name: &str, shape: &[usize]| {
            weights.span(&header, name, shape).map_err(|e| format!("{}: {e}", path.display()))
        };
        let linear = |name: &str, out: usize, inp: usize| -> Res<Linear> {
            Ok(Linear { weight: span(&format!("{name}.weight"), &[out, inp])?, bias: span(&format!("{name}.bias"), &[out])? })
        };
        let norm = |name: &str| -> Res<Norm> {
            Ok(Norm { weight: span(&format!("{name}.weight"), &[HIDDEN])?, bias: span(&format!("{name}.bias"), &[HIDDEN])? })
        };
        let layers = (0..LAYERS)
            .map(|i| {
                let at = |part: &str| format!("encoder.layer.{i}.{part}");
                Ok(Layer {
                    query: linear(&at("attention.self.query"), HIDDEN, HIDDEN)?,
                    key: linear(&at("attention.self.key"), HIDDEN, HIDDEN)?,
                    value: linear(&at("attention.self.value"), HIDDEN, HIDDEN)?,
                    attention_out: linear(&at("attention.output.dense"), HIDDEN, HIDDEN)?,
                    attention_norm: norm(&at("attention.output.LayerNorm"))?,
                    up: linear(&at("intermediate.dense"), FFN, HIDDEN)?,
                    down: linear(&at("output.dense"), HIDDEN, FFN)?,
                    out_norm: norm(&at("output.LayerNorm"))?,
                })
            })
            .collect::<Res<Vec<Layer>>>()?;
        let word = span("embeddings.word_embeddings.weight", &[VOCAB, HIDDEN])?;
        let position = span("embeddings.position_embeddings.weight", &[POSITIONS, HIDDEN])?;
        let token_type = span("embeddings.token_type_embeddings.weight", &[1, HIDDEN])?;
        let norm = norm("embeddings.LayerNorm")?;
        #[cfg(unix)]
        {
            // the layers lie together after the embeddings: from the first layer's first tensor to the last's last
            let spans = layers.iter().flat_map(|l| [l.query, l.key, l.value, l.attention_out, l.up, l.down]).map(|l| l.weight);
            let from = spans.clone().map(|s| s.at).min().unwrap_or(0);
            let to = spans.map(|s| s.at + s.len).max().unwrap_or(0);
            let _ = weights.map.advise_range(memmap2::Advice::WillNeed, weights.start + from * 4, (to - from) * 4);
        }
        Ok(Embedder { weights, tokenizer, reading: Mutex::new(reading), word, position, token_type, norm, layers })
    }

    /// The tokenizer, waiting for the thread `open` started to have read it.
    fn tokenizer(&self) -> Res<&Tokenizer> {
        let read = self.tokenizer.get_or_init(|| {
            match self.reading.lock().ok().and_then(|mut reading| reading.take()) {
                Some(handle) => handle.join().unwrap_or_else(|_| Err("tokenizer.json: reading it failed".into())),
                None => Err("tokenizer.json: not read".into()),
            }
        });
        read.as_ref().map_err(|e| e.clone())
    }

    /// The vectors of the texts, in their order: each L2-normalised (`DIMS` numbers), from at most `MAX_TOKENS`
    /// tokens of its text. Texts are run together up to `BATCH_TOKENS` tokens, on every core.
    pub fn embed(&self, texts: &[&str]) -> Res<Vec<Vec<f32>>> {
        if texts.is_empty() {
            return Ok(Vec::new());
        }
        let encodings = self
            .tokenizer()?
            .encode_batch(texts.to_vec(), true)
            .map_err(|e| format!("tokenizing: {e}"))?;
        let ids: Vec<&[u32]> = encodings.iter().map(|e| e.get_ids()).collect();
        if ids.iter().any(|ids| ids.is_empty() || ids.len() > MAX_TOKENS || ids.iter().any(|&id| id as usize >= VOCAB)) {
            return Err("tokenizing: a text gave no tokens, too many, or one beyond the vocabulary".into());
        }
        let mut work = Work::default();
        let mut out = Vec::with_capacity(texts.len());
        let mut at = 0;
        while at < ids.len() {
            let (mut end, mut tokens) = (at + 1, ids[at].len());
            while end < ids.len() && tokens + ids[end].len() <= BATCH_TOKENS {
                tokens += ids[end].len();
                end += 1;
            }
            out.extend(self.run(&ids[at..end], &mut work));
            at = end;
        }
        Ok(out)
    }

    /// One batch through the model: the vectors of its texts, normalised.
    fn run(&self, texts: &[&[u32]], work: &mut Work) -> Vec<Vec<f32>> {
        let lens: Vec<usize> = texts.iter().map(|t| t.len()).collect();
        let starts: Vec<usize> = lens.iter().scan(0, |at, &n| { *at += n; Some(*at - n) }).collect();
        let tokens: usize = lens.iter().sum();
        work.reserve(tokens);
        self.embeddings(texts, &mut work.x[..tokens * HIDDEN]);
        for (i, layer) in self.layers.iter().enumerate() {
            // in the last layer only each text's first token goes on, the one its vector is: its row alone needs
            // the attention's output, the feed-forward and the norms (the keys and values still need every token)
            let rows = if i + 1 == LAYERS { texts.len() } else { tokens };
            let x = &mut work.x;
            let columns = &mut work.columns;
            self.linear(&x[..tokens * HIDDEN], HIDDEN, layer.key, &mut work.k[..tokens * HIDDEN], false, columns);
            self.linear(&x[..tokens * HIDDEN], HIDDEN, layer.value, &mut work.v[..tokens * HIDDEN], false, columns);
            if rows < tokens {
                for (text, &start) in starts.iter().enumerate() {
                    x.copy_within(start * HIDDEN..(start + 1) * HIDDEN, text * HIDDEN); // start >= text
                }
            }
            let x = &mut x[..rows * HIDDEN];
            self.linear(x, HIDDEN, layer.query, &mut work.q[..rows * HIDDEN], false, columns);
            attention(&work.q[..rows * HIDDEN], &work.k, &work.v, &lens, &starts, rows < tokens,
                      &mut work.heads[..rows * HIDDEN], &mut work.context[..rows * HIDDEN]);
            self.residual(x, &work.context[..rows * HIDDEN], HIDDEN, layer.attention_out, layer.attention_norm, columns);
            self.linear(x, HIDDEN, layer.up, &mut work.up[..rows * FFN], true, columns);
            self.residual(x, &work.up[..rows * FFN], FFN, layer.down, layer.out_norm, columns);
        }
        work.x[..texts.len() * HIDDEN]
            .chunks(HIDDEN)
            .map(|row| {
                let norm = dot(row, row).sqrt().max(1e-12);
                row.iter().map(|v| v / norm).collect()
            })
            .collect()
    }

    /// Each token's word, type and position embeddings, summed and normalised, into `x`.
    fn embeddings(&self, texts: &[&[u32]], x: &mut [f32]) {
        // a position counts the tokens up to it that are not padding, after an offset of `PAD`, as in
        // `create_position_ids_from_input_ids` (a padding token itself, which a text can name, gets `PAD`)
        let mut tokens = Vec::with_capacity(x.len() / HIDDEN);
        for text in texts {
            let mut count = PAD as usize;
            for &id in text.iter() {
                let position = if id == PAD { PAD as usize } else { count += 1; count };
                tokens.push((id as usize, position));
            }
        }
        let (word, position, token_type) =
            (self.weights.get(self.word), self.weights.get(self.position), self.weights.get(self.token_type));
        let (w, b) = (self.weights.get(self.norm.weight), self.weights.get(self.norm.bias));
        x.par_chunks_mut(HIDDEN).zip(tokens).for_each(|(row, (id, at))| {
            let (word, position) = (&word[id * HIDDEN..][..HIDDEN], &position[at * HIDDEN..][..HIDDEN]);
            for (i, x) in row.iter_mut().enumerate() {
                *x = word[i] + token_type[i] + position[i];
            }
            layer_norm(row, w, b);
        });
    }

    /// `out = input · weightᵀ + bias`, row by row (`input` has rows of `inp` numbers); with `gelu`, the GELU of it.
    fn linear(&self, input: &[f32], inp: usize, linear: Linear, out: &mut [f32], gelu: bool, columns: &mut Vec<f32>) {
        let weight = self.weights.get(linear.weight);
        let bias = self.weights.get(linear.bias);
        let outs = bias.len();
        product(out, false, input, weight, inp, columns);
        let arch = pulp::Arch::new();
        out.par_chunks_mut(outs).for_each(|row| {
            if gelu {
                arch.dispatch(AddGelu { row, bias });
            } else {
                row.iter_mut().zip(bias).for_each(|(x, b)| *x += b);
            }
        });
    }

    /// `x = norm(x + input · weightᵀ + bias)`: a linear layer added to what went in, then normalised.
    fn residual(&self, x: &mut [f32], input: &[f32], inp: usize, linear: Linear, norm: Norm, columns: &mut Vec<f32>) {
        let weight = self.weights.get(linear.weight);
        let bias = self.weights.get(linear.bias);
        x.par_chunks_mut(HIDDEN).for_each(|row| row.iter_mut().zip(bias).for_each(|(x, b)| *x += b));
        product(x, true, input, weight, inp, columns);
        let (w, b) = (self.weights.get(norm.weight), self.weights.get(norm.bias));
        x.par_chunks_mut(HIDDEN).for_each(|row| layer_norm(row, w, b));
    }
}

/// Multi-head attention, each text on its own (so no padding and no mask): for every head and text, the softmax of
/// its queries against its keys, scaled by 1/√64, times its values. `q` has a row per query (every token, or with
/// `first_only` each text's first), `k` and `v` a row per token; `heads` gets each head's rows apart, then
/// `context` the rows with the heads side by side.
#[allow(clippy::too_many_arguments)]
fn attention(q: &[f32], k: &[f32], v: &[f32], lens: &[usize], starts: &[usize], first_only: bool, heads: &mut [f32],
             context: &mut [f32]) {
    let rows = q.len() / HIDDEN;
    let mut tasks = Vec::with_capacity(HEADS * lens.len());
    for (head, mut out) in heads.chunks_mut(rows * HEAD).enumerate() {
        for (text, &len) in lens.iter().enumerate() {
            let n = if first_only { 1 } else { len };
            let (mine, rest) = std::mem::take(&mut out).split_at_mut(n * HEAD);
            tasks.push((head, text, mine));
            out = rest;
        }
    }
    tasks.into_par_iter().for_each(|(head, text, out)| {
        let (len, start) = (lens[text], starts[text]);
        let n = out.len() / HEAD;
        let q_at = if first_only { text } else { start } * HIDDEN + head * HEAD;
        let kv_at = start * HIDDEN + head * HEAD;
        // gemm is handed each operand column after column, the keys' rows padded with zeros to a multiple of 16:
        // so it needs no buffer of its own, which musl's malloc would map and unmap at every call (measured: the
        // attention took four times as long with musl, from the cores waiting on malloc's lock)
        let padded = len.next_multiple_of(16);
        SCRATCH.with_borrow_mut(|scratch| {
            if scratch.len() < (HEAD + n) * padded {
                scratch.resize((HEAD + n) * padded, 0.0);
            }
            let (keys, scores) = scratch[..(HEAD + n) * padded].split_at_mut(HEAD * padded);
            for (d, column) in keys.chunks_mut(padded).enumerate() {
                for (j, x) in column.iter_mut().enumerate() {
                    *x = if j < len { k[kv_at + j * HIDDEN + d] } else { 0.0 };
                }
            }
            // the scores' transpose, keys · queriesᵀ, lands as the scores row after row (rows `padded` apart)
            let keys = View { data: keys, rows: padded, cols: HEAD, rs: 1, cs: padded };
            let queries = View { data: &q[q_at..], rows: HEAD, cols: n, rs: 1, cs: HIDDEN };
            matmul(scores, 1, padded, keys, queries, 1.0 / (HEAD as f32).sqrt());
            let arch = pulp::Arch::new();
            scores.chunks_mut(padded).for_each(|row| arch.dispatch(Softmax(&mut row[..len])));
            // and the output's transpose, valuesᵀ · scoresᵀ, lands as the output row after row
            let values = View { data: &v[kv_at..], rows: HEAD, cols: len, rs: 1, cs: HIDDEN };
            let scores = View { data: scores, rows: len, cols: n, rs: 1, cs: padded };
            matmul(out, 1, HEAD, values, scores, 1.0);
        });
    });
    context.par_chunks_mut(HIDDEN).enumerate().for_each(|(r, row)| {
        for (head, part) in row.chunks_mut(HEAD).enumerate() {
            part.copy_from_slice(&heads[(head * rows + r) * HEAD..][..HEAD]);
        }
    });
}

thread_local! {
    /// The keys and the attention scores of one head of one text, kept from task to task on each thread.
    static SCRATCH: std::cell::RefCell<Vec<f32>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A matrix lying in a slice: element (i, j) is `data[i * rs + j * cs]`.
#[derive(Clone, Copy)]
struct View<'a> {
    data: &'a [f32],
    rows: usize,
    cols: usize,
    rs: usize,
    cs: usize,
}

impl<'a> View<'a> {
    /// Rows after rows, as they lie.
    fn rows(data: &'a [f32], rows: usize, cols: usize) -> View<'a> {
        View { data, rows, cols, rs: cols, cs: 1 }
    }

    /// The transpose of a (rows, cols) matrix lying row after row: a weight (out, in) as the (in, out) operand.
    fn transposed(data: &'a [f32], rows: usize, cols: usize) -> View<'a> {
        View { data, rows: cols, cols: rows, rs: 1, cs: cols }
    }

    /// Whether every element lies inside the slice.
    fn fits(&self) -> bool {
        self.rows == 0 || self.cols == 0 || (self.rows - 1) * self.rs + (self.cols - 1) * self.cs < self.data.len()
    }
}

/// `out += scale · a · b` (or `=`, without `add`) through gemm, where out's element (i, j) is at
/// `out + i·out_rs + j·out_cs`. The product is gemm's (kernels for the CPU it runs on, AVX-512, AVX2 or NEON).
///
/// # Safety
/// `out` must be valid for reads and writes at every (i, j) of the product (i < a.rows, j < b.cols), those
/// elements must be distinct, and nothing else may read or write them, or the operands, while it runs.
#[allow(clippy::too_many_arguments)]
unsafe fn gemm_raw(out: *mut f32, out_rs: usize, out_cs: usize, add: bool, a: View, b: View, scale: f32, par: Parallelism) {
    let (m, n, k) = (a.rows, b.cols, a.cols);
    assert!(b.rows == k && a.fits() && b.fits(), "matmul: operands that do not fit");
    if m == 0 || n == 0 || k == 0 {
        for i in 0..m {
            for j in 0..n {
                if !add {
                    *out.add(i * out_rs + j * out_cs) = 0.0;
                }
            }
        }
        return;
    }
    // SAFETY: gemm reads a (m, k) and b (k, n) through their pointers and strides, inside their slices as just
    // asserted, and writes out (m, n) as the caller vouches.
    gemm::gemm(m, n, k, out, out_cs as isize, out_rs as isize, add, a.data.as_ptr(), a.cs as isize, a.rs as isize,
               b.data.as_ptr(), b.cs as isize, b.rs as isize, 1.0, scale, false, false, false, par);
}

/// `out = scale · a · b` on this core, the product's element (i, j) at `out[i·out_rs + j·out_cs]`.
fn matmul(out: &mut [f32], out_rs: usize, out_cs: usize, a: View, b: View, scale: f32) {
    let (m, n) = (a.rows, b.cols);
    let fits = m == 0 || n == 0 || (m - 1) * out_rs + (n - 1) * out_cs < out.len();
    let distinct = out_rs >= n * out_cs || out_cs >= m * out_rs;
    assert!(fits && distinct, "matmul: an output that does not fit");
    // SAFETY: every (i, j) of the product lies in `out` and has an element of its own (just asserted), and `out` is
    // borrowed mutably here, so nothing else touches it
    unsafe { gemm_raw(out.as_mut_ptr(), out_rs, out_cs, false, a, b, scale, Parallelism::None) }
}

/// Up to this many rows (a question's tokens, or the texts of the last layer), `product` hands gemm the input and
/// the product column after column, through a buffer: gemm then reads the weight as it lies instead of packing it
/// (it is read once anyway), which made a 20-token question 1.2–2 times as fast (2.5 times with musl).
const FEW_ROWS: usize = 64;

/// `out = input · weightᵀ`, or with `add`, `out += input · weightᵀ`, on every core: `input` has rows of `k`
/// numbers, `weight` is (n, k) as it lies in the file, `out` has rows of n. The weight's rows (out's columns) are
/// cut into blocks, about four a core, and each block is one gemm on one core: each core packs only its part of the
/// weight, and the blocks even out between cores (measured: a fifth to a third faster than gemm's own threads).
fn product(out: &mut [f32], add: bool, input: &[f32], weight: &[f32], k: usize, columns: &mut Vec<f32>) {
    let (m, n) = (input.len() / k, weight.len() / k);
    assert!(input.len() == m * k && weight.len() == n * k && out.len() == m * n, "product: shapes that do not fit");
    if m == 0 || n == 0 {
        return;
    }
    let block = n.div_ceil(4 * rayon::current_num_threads()).next_multiple_of(16).min(n);
    if m <= FEW_ROWS {
        // the input column after column, its rows padded with zeros to a multiple of 16: gemm then needs no buffer
        // of its own (which musl's malloc would map and unmap at every call), and writes its product so too
        let rows = m.next_multiple_of(16);
        if columns.len() < rows * (k + n) {
            columns.resize(rows * (k + n), 0.0);
        }
        let (transposed, columns) = columns[..rows * (k + n)].split_at_mut(rows * k);
        transposed.par_chunks_mut(rows).enumerate().for_each(|(l, column)| {
            for (i, x) in column.iter_mut().enumerate() {
                *x = if i < m { input[i * k + l] } else { 0.0 };
            }
        });
        let transposed = View { data: transposed, rows, cols: k, rs: 1, cs: rows };
        columns.par_chunks_mut(block * rows).zip(weight.par_chunks(block * k)).for_each(|(part, weight)| {
            let cols = weight.len() / k;
            // SAFETY: the part's (rows, cols) elements, j·rows + i, all lie in `part`, are distinct, and `part` is
            // this task's alone (a mutable chunk)
            unsafe {
                gemm_raw(part.as_mut_ptr(), 1, rows, false, transposed, View::transposed(weight, cols, k), 1.0,
                         Parallelism::None)
            }
        });
        let columns = &*columns;
        out.par_chunks_mut(n).enumerate().for_each(|(i, row)| {
            for (j, x) in row.iter_mut().enumerate() {
                let v = columns[j * rows + i];
                *x = if add { *x + v } else { v };
            }
        });
    } else {
        let at = out.as_mut_ptr() as usize; // a pointer is not Send; its address is
        (0..n.div_ceil(block)).into_par_iter().for_each(|b| {
            let weight = &weight[b * block * k..((b + 1) * block).min(n) * k];
            let cols = weight.len() / k;
            // SAFETY: this block's elements (i, j) are out[i·n + b·block + j] for i < m and j < cols, inside `out`
            // (m·n numbers, b·block + cols <= n), and no other block's: the blocks' columns are disjoint, and
            // `out` stays borrowed mutably by this function until every block is done
            unsafe {
                gemm_raw((at as *mut f32).add(b * block), n, 1, add, View::rows(input, m, k),
                         View::transposed(weight, cols, k), 1.0, Parallelism::None)
            }
        });
    }
}

/// The sum of the products, in 16 lanes (so it vectorises).
fn dot(a: &[f32], b: &[f32]) -> f32 {
    let mut lanes = [0f32; 16];
    let (mut ca, mut cb) = (a.chunks_exact(16), b.chunks_exact(16));
    for (x, y) in (&mut ca).zip(&mut cb) {
        for i in 0..16 {
            lanes[i] += x[i] * y[i];
        }
    }
    let rest: f32 = ca.remainder().iter().zip(cb.remainder()).map(|(x, y)| x * y).sum();
    lanes.iter().sum::<f32>() + rest
}

/// The sum, in 16 lanes.
fn sum(a: &[f32]) -> f32 {
    let mut lanes = [0f32; 16];
    let mut chunks = a.chunks_exact(16);
    for x in &mut chunks {
        for i in 0..16 {
            lanes[i] += x[i];
        }
    }
    lanes.iter().sum::<f32>() + chunks.remainder().iter().sum::<f32>()
}

/// LayerNorm of a row: less its mean, over its standard deviation (with `EPS`), times `w`, plus `b`.
fn layer_norm(row: &mut [f32], w: &[f32], b: &[f32]) {
    let n = row.len() as f32;
    let mean = sum(row) / n;
    row.iter_mut().for_each(|x| *x -= mean);
    let scale = 1.0 / (dot(row, row) / n + EPS).sqrt();
    for ((x, w), b) in row.iter_mut().zip(w).zip(b) {
        *x = *x * scale * w + b;
    }
}

/// A row of attention scores made a distribution: exp(x - max) over its sum.
#[inline(always)]
fn softmax(row: &mut [f32]) {
    let max = row.iter().fold(f32::NEG_INFINITY, |m, &x| m.max(x));
    map(row, |x| exp(x - max));
    let scale = 1.0 / sum(row);
    row.iter_mut().for_each(|x| *x *= scale);
}

/// `row = gelu(row + bias)`, GELU as BERT has it: x/2 · (1 + erf(x/√2)).
#[inline(always)]
fn add_gelu(row: &mut [f32], bias: &[f32]) {
    row.iter_mut().zip(bias).for_each(|(x, b)| *x += b);
    map(row, |x| 0.5 * x * (1.0 + erf(x * std::f32::consts::FRAC_1_SQRT_2)));
}

/// `softmax` and `add_gelu` compiled for the widest vectors the CPU has (AVX-512, AVX2, NEON), which pulp picks at
/// run time; the release build itself targets the baseline x86-64, whose vectors are a quarter as wide. (A struct
/// with an inlined method, not a closure, so that the code is compiled inside pulp's target-feature function.)
struct Softmax<'a>(&'a mut [f32]);

impl pulp::WithSimd for Softmax<'_> {
    type Output = ();
    #[inline(always)]
    fn with_simd<S: pulp::Simd>(self, _: S) {
        softmax(self.0)
    }
}

struct AddGelu<'a> {
    row: &'a mut [f32],
    bias: &'a [f32],
}

impl pulp::WithSimd for AddGelu<'_> {
    type Output = ();
    #[inline(always)]
    fn with_simd<S: pulp::Simd>(self, _: S) {
        add_gelu(self.row, self.bias)
    }
}

/// Applies `f` to every number, 16 at a time (so that `f`, written without branches, vectorises).
#[inline(always)]
fn map(values: &mut [f32], f: impl Fn(f32) -> f32 + Copy) {
    let mut chunks = values.chunks_exact_mut(16);
    for chunk in &mut chunks {
        let chunk: &mut [f32; 16] = chunk.try_into().unwrap_or_else(|_| unreachable!());
        for x in chunk.iter_mut() {
            *x = f(*x);
        }
    }
    chunks.into_remainder().iter_mut().for_each(|x| *x = f(*x));
}

/// e^x for f32, within about 1 ulp, without a branch or a call (so it vectorises): x = n·ln2 + f, |f| <= ln2/2,
/// e^f by Cephes' polynomial, and 2^n put in the exponent's bits. Below -87 it gives about 0, as it should (and
/// it is not used above 88).
#[inline(always)]
#[allow(clippy::excessive_precision)] // the coefficients as published
fn exp(x: f32) -> f32 {
    const ROUND: f32 = 12_582_912.0; // 1.5 · 2^23: adding it rounds to an integer, kept in the low bits
    let x = x.clamp(-87.0, 88.0);
    let t = x * std::f32::consts::LOG2_E + ROUND;
    let n = t - ROUND;
    let f = x - n * 0.693_359_375 - n * -2.12194440e-4; // ln 2 in two parts, so n·ln2 is exact enough
    let mut p = 1.9875691500e-4;
    p = p * f + 1.3981999507e-3;
    p = p * f + 8.3334519073e-3;
    p = p * f + 4.1665795894e-2;
    p = p * f + 1.6666665459e-1;
    p = p * f + 5.0000001201e-1;
    let e = p * f * f + f + 1.0;
    let scale = f32::from_bits(((t.to_bits() as i32 - ROUND.to_bits() as i32 + 127) << 23) as u32);
    e * scale
}

/// erf for f32, within about 1.2 ulp (checked against libm's erf in f64 over every 13th f32 of |x| < 8), and
/// without a branch or a call so it vectorises: Norbert Juffa's minimax polynomials, erf(x) = x + x·p(x²) for
/// |x| <= 0.9277 and 1 - e^(-q(|x|)) beyond, both computed, one kept.
#[inline(always)]
#[allow(clippy::excessive_precision)]
fn erf(a: f32) -> f32 {
    let t = a.abs();
    let s = a * a;
    let mut r = -1.72853470e-5 * t + 3.83197126e-4;
    let u = -3.88396438e-3 * t + 2.42546219e-2;
    r = r * s + u;
    r = r * t - 1.06777877e-1;
    r = r * t - 6.34846687e-1;
    r = r * t - 1.28717512e-1;
    r = r * t - t;
    let far = (1.0 - exp(r)).copysign(a);
    let mut p = -5.96761703e-4;
    p = p * s + 4.99119423e-3;
    p = p * s - 2.67681349e-2;
    p = p * s + 1.12819925e-1;
    p = p * s - 3.76125336e-1;
    p = p * s + 1.28379166e-1;
    let near = p * a + a;
    if t > 0.927_734_375 { far } else { near }
}
