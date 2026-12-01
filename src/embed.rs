//! The embedder of a meaning search: a text becomes a vector of 1,024 numbers, computed on this machine, so that
//! texts of the same meaning (in Thai or English) lie close together. The model is BAAI/bge-m3 (MIT; XLM-RoBERTa
//! large, 568M parameters), pinned to one revision; its dense vector is the first token's (CLS) last hidden state,
//! L2-normalised, as sentence-transformers makes it.
//!
//! `fetch` downloads the model once into a folder (by `curl`, as the program already runs `git`), checks every
//! byte against the sizes and SHA-256 sums below, and turns PyTorch's file into a safetensors one; `Embedder::open`
//! loads it through a memory map, and `Embedder::embed` runs it on every core. The download is the only traffic:
//! no text leaves the machine.
//!
//! What it costs on 4 cores (Xeon, AVX-512; the musl build about 20% slower): `open` 2.5–3 s with the file in the
//! page cache, 4.5 s without, then 2.5 GB of memory (4.7 GB at its peak, while the file is mapped); one short
//! question 0.5 s; 6.6 passages a second of 25–65 tokens, 2.8 of 60–120. Open it once in a process that lives.
//!
//! This file stands alone (it uses no other module of the program), so `examples/embed.rs` and `tests/embed.rs`
//! include it as it is.

use candle_core::{DType, Device, Tensor};
use candle_nn::VarBuilder;
use candle_transformers::models::xlm_roberta::{Config, XLMRobertaModel};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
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

/// The model, ready to embed.
pub struct Embedder {
    model: XLMRobertaModel,
    tokenizer: Tokenizer,
    device: Device,
    pad_id: u32,
}

/// How texts are grouped to be run together: at most this many texts, and at most this many tokens counting the
/// padding (a batch of long texts is small). Measured on 4 cores: about 1,500 tokens a batch ran fastest, for
/// passages of 25–65 tokens and of 60–120 alike; 8 texts or 3,000 tokens a batch were 10–40% slower.
const BATCH_TEXTS: usize = 32;
const BATCH_TOKENS: usize = 1536;

impl Embedder {
    /// Opens a model `fetch` put in `dir`. The weights file is memory-mapped while the model is built, and candle
    /// copies each tensor out of it into memory of its own (2.3 GB), so opening reads the whole file: seconds.
    pub fn open(dir: &Path) -> Res<Embedder> {
        if !is_fetched(dir) {
            return Err(format!("{}: no model fetched there (or its fetch did not finish)", dir.display()));
        }
        let config = fs::read_to_string(dir.join("config.json")).map_err(|e| format!("config.json: {e}"))?;
        let config: Config = serde_json::from_str(&config).map_err(|e| format!("config.json: {e}"))?;
        let mut tokenizer = Tokenizer::from_file(dir.join("tokenizer.json")).map_err(|e| format!("tokenizer.json: {e}"))?;
        tokenizer.with_padding(None);
        tokenizer
            .with_truncation(Some(TruncationParams {
                max_length: MAX_TOKENS,
                strategy: TruncationStrategy::LongestFirst,
                stride: 0,
                direction: TruncationDirection::Right,
            }))
            .map_err(|e| format!("tokenizer.json: {e}"))?;
        let device = Device::Cpu;
        let weights = dir.join(CONVERTED.name);
        // SAFETY: the file is mapped read-only, only while the model is built; it was checked when fetched, and
        // nothing rewrites it while it is mapped
        let vb = unsafe { VarBuilder::from_mmaped_safetensors(&[&weights], DType::F32, &device) }
            .map_err(|e| format!("{}: {e}", weights.display()))?;
        let model = XLMRobertaModel::new(&config, vb).map_err(|e| format!("{}: {e}", weights.display()))?;
        Ok(Embedder { model, tokenizer, device, pad_id: config.pad_token_id })
    }

    /// The vectors of the texts, in their order: each L2-normalised (`DIMS` numbers), from at most `MAX_TOKENS`
    /// tokens of its text. Texts of near lengths are run together, on every core.
    pub fn embed(&self, texts: &[&str]) -> Res<Vec<Vec<f32>>> {
        if texts.is_empty() {
            return Ok(Vec::new());
        }
        let encodings = self
            .tokenizer
            .encode_batch(texts.to_vec(), true)
            .map_err(|e| format!("tokenizing: {e}"))?;
        let ids: Vec<&[u32]> = encodings.iter().map(|e| e.get_ids()).collect();
        // longest first, so each batch is padded little and the largest memory is known at once
        let mut order: Vec<usize> = (0..texts.len()).collect();
        order.sort_by_key(|&i| std::cmp::Reverse(ids[i].len()));
        let mut out = vec![Vec::new(); texts.len()];
        let mut at = 0;
        while at < order.len() {
            let longest = ids[order[at]].len().max(1);
            let n = (BATCH_TOKENS / longest).clamp(1, BATCH_TEXTS).min(order.len() - at);
            let batch = &order[at..at + n];
            let vectors = self.run(&batch.iter().map(|&i| ids[i]).collect::<Vec<_>>(), longest)?;
            for (&i, v) in batch.iter().zip(vectors) {
                out[i] = v;
            }
            at += n;
        }
        Ok(out)
    }

    /// One batch through the model: right-padded to `len`, masked, the first token's vector normalised.
    fn run(&self, batch: &[&[u32]], len: usize) -> Res<Vec<Vec<f32>>> {
        let e = |e: candle_core::Error| format!("embedding: {e}");
        let mut input = vec![self.pad_id; batch.len() * len];
        let mut mask = vec![0u32; batch.len() * len];
        for (row, ids) in batch.iter().enumerate() {
            input[row * len..row * len + ids.len()].copy_from_slice(ids);
            mask[row * len..row * len + ids.len()].fill(1);
        }
        let input = Tensor::from_vec(input, (batch.len(), len), &self.device).map_err(e)?;
        let mask = Tensor::from_vec(mask, (batch.len(), len), &self.device).map_err(e)?;
        let types = input.zeros_like().map_err(e)?;
        let hidden = self.model.forward(&input, &mask, &types, None, None, None).map_err(e)?;
        let cls = hidden.narrow(1, 0, 1).map_err(e)?.squeeze(1).map_err(e)?;
        let norm = cls.sqr().map_err(e)?.sum_keepdim(1).map_err(e)?.sqrt().map_err(e)?;
        let norm = norm.clamp(1e-12, f64::MAX).map_err(e)?;
        cls.broadcast_div(&norm).map_err(e)?.to_vec2::<f32>().map_err(e)
    }
}
