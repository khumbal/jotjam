//! Running jotjam as a case asks (with pipes, or in a terminal of its own), and the files and folders the cases
//! stand on: temporary folders removed at the end, shelves written and copied, what is left on them.
#![allow(dead_code)]

use crate::py::{self, Obj};
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::Mutex;

/// An ordered map of strings, as a Python dict is: an environment, the files of a cache.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dict(pub Vec<(String, String)>);

impl Dict {
    pub fn new() -> Dict {
        Dict(Vec::new())
    }
    pub fn of<K: AsRef<str>, V: AsRef<str>>(pairs: impl IntoIterator<Item = (K, V)>) -> Dict {
        let mut d = Dict::new();
        d.update(pairs);
        d
    }
    /// `d[key] = value`: a key it has keeps its place.
    pub fn set(&mut self, key: impl AsRef<str>, value: impl AsRef<str>) {
        let (key, value) = (key.as_ref().to_string(), value.as_ref().to_string());
        match self.0.iter_mut().find(|(k, _)| *k == key) {
            Some(pair) => pair.1 = value,
            None => self.0.push((key, value)),
        }
    }
    /// `d.update(pairs)`, and `{**d, **pairs}` on a copy (`with`).
    pub fn update<K: AsRef<str>, V: AsRef<str>>(&mut self, pairs: impl IntoIterator<Item = (K, V)>) {
        for (k, v) in pairs {
            self.set(k, v);
        }
    }
    pub fn with<K: AsRef<str>, V: AsRef<str>>(&self, pairs: impl IntoIterator<Item = (K, V)>) -> Dict {
        let mut d = self.clone();
        d.update(pairs);
        d
    }
    pub fn remove(&mut self, key: &str) {
        self.0.retain(|(k, _)| k != key);
    }
    pub fn get(&self, key: &str) -> Option<&str> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn json(&self) -> serde_json::Value {
        serde_json::Value::Object(self.0.iter().map(|(k, v)| (k.clone(), serde_json::Value::String(v.clone()))).collect())
    }
}

// ---- temporary folders

static MADE: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// `tempfile.mkdtemp(prefix=…)`: a new folder in the system's temporary folder, its name the prefix and eight of
/// `[a-z0-9_]` (what the records' `<eval>`, `<shelves>` stand for), removed by `remove_all` when the run ends.
pub fn mkdtemp(prefix: &str) -> PathBuf {
    const LETTERS: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789_";
    loop {
        let mut hasher = RandomState::new().build_hasher();
        hasher.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
        let mut n = hasher.finish();
        let name: String = (0..8)
            .map(|_| {
                let c = LETTERS[(n % LETTERS.len() as u64) as usize] as char;
                n /= LETTERS.len() as u64;
                c
            })
            .collect();
        let path = std::env::temp_dir().join(format!("{prefix}{name}"));
        if std::fs::create_dir(&path).is_ok() {
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700)).unwrap(); // as mkdtemp makes it
            // the real path: macOS's temporary folder is under /var, a link to /private/var, and jotjam writes a
            // shelf's real path, so a record would read /private<home>
            let path = std::fs::canonicalize(&path).unwrap();
            MADE.lock().unwrap().push(path.clone());
            return path;
        }
    }
}

/// Every folder `mkdtemp` made, removed.
pub fn remove_all() {
    for path in MADE.lock().unwrap_or_else(|e| e.into_inner()).drain(..) {
        let _ = std::fs::remove_dir_all(path);
    }
}

// ---- days

/// Days since 1970-01-01 of a date `YYYY-MM-DD`, and back.
pub fn days(date: &str) -> i64 {
    let mut parts = date.split('-').map(|p| p.parse::<i64>().unwrap());
    let (y, m, d) = (parts.next().unwrap(), parts.next().unwrap(), parts.next().unwrap());
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
}

pub fn date(days: i64) -> String {
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}")
}

/// `time.strftime("%Y%m%d-%H%M%S", time.gmtime(secs))`.
pub fn stamp(secs: i64) -> String {
    let (day, rest) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    format!("{}-{:02}{:02}{:02}", date(day).replace('-', ""), rest / 3600, rest / 60 % 60, rest % 60)
}

// ---- files

/// Writes a file, and the folders it is in.
pub fn write(root: impl AsRef<Path>, rel: &str, text: impl AsRef<[u8]>) -> PathBuf {
    let path = root.as_ref().join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    path
}

/// `Path.read_text("utf-8")`: every line end read as `\n`.
pub fn read_text(path: impl AsRef<Path>) -> String {
    py::text(&std::fs::read(path).unwrap())
}

pub fn symlink(target: impl AsRef<Path>, link: impl AsRef<Path>) {
    std::os::unix::fs::symlink(target, link).unwrap();
}

fn copy_times(from: &std::fs::Metadata, to: &Path) {
    let spec = |s: i64, ns: i64| libc::timespec { tv_sec: s as _, tv_nsec: ns as _ };
    let times = [spec(from.atime(), from.atime_nsec()), spec(from.mtime(), from.mtime_nsec())];
    let c = std::ffi::CString::new(to.as_os_str().as_encoded_bytes()).unwrap();
    unsafe { libc::utimensat(libc::AT_FDCWD, c.as_ptr(), times.as_ptr(), 0) };
}

/// `shutil.copytree(src, dst, symlinks=True)`: links copied as links, files with their mode and times.
pub fn copytree(src: impl AsRef<Path>, dst: impl AsRef<Path>) {
    let (src, dst) = (src.as_ref(), dst.as_ref());
    std::fs::create_dir_all(dst).unwrap();
    for entry in std::fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let (from, to) = (entry.path(), dst.join(entry.file_name()));
        let kind = entry.file_type().unwrap();
        if kind.is_symlink() {
            symlink(std::fs::read_link(&from).unwrap(), &to);
        } else if kind.is_dir() {
            copytree(&from, &to);
        } else {
            std::fs::copy(&from, &to).unwrap();
            copy_times(&entry.metadata().unwrap(), &to);
        }
    }
    let meta = std::fs::metadata(src).unwrap();
    std::fs::set_permissions(dst, std::fs::Permissions::from_mode(meta.mode())).unwrap();
    copy_times(&meta, dst);
}

/// git in a folder, with the environment given; it must succeed.
pub fn git(root: impl AsRef<Path>, args: &[&str], env: &Dict) {
    let done = Command::new("git")
        .arg("-C")
        .arg(root.as_ref())
        .args(args)
        .env_clear()
        .envs(env.0.iter().map(|(k, v)| (k, v)))
        .output()
        .unwrap();
    if !done.status.success() {
        panic!("git {args:?} in {}: {}", root.as_ref().display(), String::from_utf8_lossy(&done.stderr));
    }
}

/// The environment of this process, as a Dict.
pub fn environ() -> Dict {
    Dict(std::env::vars().collect())
}

// ---- running jotjam

/// How a case's commands exited: one code, or each one's.
#[derive(Clone, Debug)]
pub enum Exit {
    One(i32),
    Each(Vec<i32>),
}

fn code(status: ExitStatus) -> i32 {
    status.code().unwrap_or_else(|| -status.signal().unwrap_or(0))
}

/// One command with pipes: (exit code, stdout, stderr), read as `subprocess.run(…, text=True, errors="replace")`
/// reads them.
pub fn run(program: &Path, argv: &[String], env: &Dict, stdin: &str) -> (i32, String, String) {
    let mut child = Command::new(program)
        .args(argv)
        .env_clear()
        .envs(env.0.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("{}: {e}", program.display()));
    let mut input = child.stdin.take().unwrap();
    let text = stdin.as_bytes().to_vec();
    let writer = std::thread::spawn(move || {
        let _ = input.write_all(&text);
    });
    let done = child.wait_with_output().unwrap();
    let _ = writer.join();
    (code(done.status), py::text(&done.stdout), py::text(&done.stderr))
}

/// What a terminal case types back to what it was shown since its last answer.
pub type Respond = fn(&str) -> Option<Vec<u8>>;

/// One command in a terminal of its own (as `pty.fork` makes one): (exit code, what the terminal showed, "").
/// `respond` types an answer to what was shown since the last one.
pub fn run_tty(program: &Path, argv: &[String], env: &Dict, stdin: &str, respond: Option<Respond>) -> (i32, String, String) {
    let (mut master, mut slave) = (0, 0);
    let made = unsafe { libc::openpty(&mut master, &mut slave, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) };
    assert_eq!(made, 0, "openpty");
    unsafe {
        // no other case's command may inherit this terminal: its end would come only when that one ends
        libc::fcntl(master, libc::F_SETFD, libc::FD_CLOEXEC);
        libc::fcntl(slave, libc::F_SETFD, libc::FD_CLOEXEC);
    }
    let (master, slave) = unsafe { (OwnedFd::from_raw_fd(master), OwnedFd::from_raw_fd(slave)) };
    let mut command = Command::new(program);
    command
        .args(argv)
        .env_clear()
        .envs(env.0.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::from(slave.try_clone().unwrap()))
        .stdout(Stdio::from(slave.try_clone().unwrap()))
        .stderr(Stdio::from(slave.try_clone().unwrap()));
    unsafe {
        command.pre_exec(|| {
            // a session of its own, with this terminal as its controlling one
            if libc::setsid() < 0 || libc::ioctl(0, libc::TIOCSCTTY as _, 0) < 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let mut child = command.spawn().unwrap_or_else(|e| panic!("{}: {e}", program.display()));
    drop(command);
    // the slave stays open here until the command has ended and all it wrote is read: macOS throws away what a
    // terminal still holds when its last slave closes, so the command's last lines would be lost on a slow machine
    let mut file = std::fs::File::from(master);
    if !stdin.is_empty() {
        file.write_all(stdin.as_bytes()).unwrap();
    }
    let (mut out, mut answered, mut idle, mut ended) = (Vec::new(), 0, 0, None);
    let mut buf = vec![0u8; 65536];
    loop {
        let mut poll = libc::pollfd { fd: file.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        let ready = unsafe { libc::poll(&mut poll, 1, 50) };
        if ready == 0 {
            // nothing more to read: done once the command has ended, or after 20 s of a command that says nothing
            if ended.is_some() {
                break;
            }
            ended = child.try_wait().unwrap();
            idle += 50;
            if idle >= 20_000 {
                break;
            }
            continue;
        }
        if ready < 0 {
            if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            break;
        }
        let n = match file.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => n,
        };
        idle = 0;
        out.extend_from_slice(&buf[..n]);
        if let Some(answer) = respond.and_then(|r| r(&String::from_utf8_lossy(&out[answered..]))) {
            answered = out.len();
            file.write_all(&answer).unwrap();
        }
    }
    drop(slave);
    let status = match ended {
        Some(status) => status,
        None => child.wait().unwrap(),
    };
    (code(status), String::from_utf8_lossy(&out).replace("\r\n", "\n"), String::new())
}

// ---- what is on the shelves

/// Every path under a folder, links not followed into, sorted as Python sorts paths (part by part); `.git` and
/// what is under it left out.
fn walk(root: &Path, rel: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(root.join(rel)) else { return };
    for entry in entries.flatten() {
        if entry.file_name() == ".git" {
            continue;
        }
        let path = rel.join(entry.file_name());
        let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
        out.push(path.clone());
        if is_dir {
            walk(root, &path, out);
        }
    }
}

/// What is on the shelves: every file's text, each shelf's commits and what is not committed.
pub fn state(shelves: &[String], env: &Dict) -> Vec<Obj> {
    let mut out = Vec::new();
    for root in shelves {
        let root = Path::new(root);
        let mut paths = Vec::new();
        walk(root, Path::new(""), &mut paths);
        paths.sort();
        for rel in paths {
            let path = root.join(&rel);
            if path.is_file() {
                let text = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned();
                out.push(Obj::Tuple(vec![Obj::Str(rel.to_string_lossy().into_owned()), Obj::Str(text)]));
            }
        }
        for args in [&["log", "--format=%s%n%b"][..], &["status", "--porcelain", "--branch"]] {
            let done = Command::new("git")
                .arg("-C")
                .arg(root)
                .args(args)
                .env_clear()
                .envs(env.0.iter().map(|(k, v)| (k, v)))
                .output()
                .unwrap();
            out.push(Obj::Tuple(vec![Obj::Str(args.join(" ")), Obj::Str(py::text(&done.stdout))]));
        }
    }
    out
}
