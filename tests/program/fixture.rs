//! What every test of jotjam as a program starts from: throwaway shelves of its own, and the jotjam binary run from
//! outside. Each test has its own temp dir, registry, cache and environment (handed to each command, never set on
//! this process), removed when the test ends, also when it fails.

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::ffi::{CString, OsString};
use std::fs;
use std::io::Write;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{RwLock, RwLockReadGuard, RwLockWriteGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

pub const CONTEXT_BUDGET: usize = 4_000; // the tokens `jotjam context` keeps to unless --budget says otherwise
pub const ROUTE_CHARS: usize = 160; // a route's value longer than this is cut; its note has it whole
pub const WORDS: &[(&str, &str)] = &[("JOTJAM_THAI", "words")]; // Thai cut into words while indexing
pub const MAP_BRANCHES: [&str; 7] = [
    "replaces / replaced by",
    "links out",
    "links in",
    "cites the same source",
    "mentions the same ticket or MR",
    "through a shared neighbour",
    "similar text",
]; // in a map's order
pub const ATLAS_COLUMNS: [&str; 4] = ["unlinked", "stale", "unrouted", "problems"]; // the cells of an atlas row

/// The owner's answer to `type <nonce> to confirm:`: the nonce the jotjam shows, or a word of their own.
#[derive(Clone, Debug)]
pub enum Answer {
    Nonce,
    Text(String),
}
pub const NONCE: Answer = Answer::Nonce;
pub fn typed(word: &str) -> Answer {
    Answer::Text(word.to_string())
}

/// The repository this test target belongs to (plugin files, src/mcp_tools.json, library/lexicon.md …).
pub fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// The jotjam under test: $JOTJAM_BIN, else the one cargo built for this target.
pub fn jotjam_bin() -> PathBuf {
    match std::env::var_os("JOTJAM_BIN") {
        Some(b) if !b.is_empty() => PathBuf::from(b),
        _ => PathBuf::from(env!("CARGO_BIN_EXE_jotjam")),
    }
}

/// Tests run side by side; the few that measure time or wait for what a jotjam left running run alone.
static GATE: RwLock<()> = RwLock::new(());

enum Gate {
    Shared(RwLockReadGuard<'static, ()>),
    Alone(RwLockWriteGuard<'static, ()>),
}

static COUNTER: AtomicUsize = AtomicUsize::new(0);

pub struct T {
    pub base: PathBuf,
    pub registry: PathBuf,
    pub index: PathBuf,
    pub work: PathBuf,
    pub general: PathBuf,
    pub personal: PathBuf,
    pub env: Vec<(String, String)>,
    err: RefCell<String>,
    _gate: Gate,
}

pub fn note(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, text).unwrap();
}

pub fn read(p: &Path) -> String {
    fs::read_to_string(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

pub fn write(p: &Path, text: &str) {
    fs::write(p, text).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

pub fn ps(p: &Path) -> String {
    p.to_str().unwrap().to_string()
}

pub fn pair(code: i32, out: &str) -> (i32, String) {
    (code, out.to_string())
}

pub fn chmod(p: &Path, mode: u32) {
    fs::set_permissions(p, fs::Permissions::from_mode(mode)).unwrap();
}

pub fn symlink(target: &Path, link: &Path) {
    std::os::unix::fs::symlink(target, link).unwrap();
}

pub fn is_symlink(p: &Path) -> bool {
    fs::symlink_metadata(p).map(|m| m.file_type().is_symlink()).unwrap_or(false)
}

/// The names in a folder that start so (what `folder.glob("<start>*")` lists).
pub fn glob_start(folder: &Path, start: &str) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = match fs::read_dir(folder) {
        Ok(entries) => entries
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with(start))
            .map(|e| e.path())
            .collect(),
        Err(_) => vec![],
    };
    found.sort();
    found
}

/// The files of a folder whose name ends so (what `folder.glob("*<end>")` lists).
pub fn glob_end(folder: &Path, end: &str) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = match fs::read_dir(folder) {
        Ok(entries) => entries
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(end))
            .map(|e| e.path())
            .collect(),
        Err(_) => vec![],
    };
    found.sort();
    found
}

/// The measure a budget is counted in: about four English letters a token, about two Thai.
pub fn tokens_of(text: &str) -> usize {
    let thai = text.chars().filter(|c| ('\u{0E00}'..='\u{0E7F}').contains(c)).count();
    let all = text.chars().count();
    (thai + 1) / 2 + (all - thai + 3) / 4
}

/// Python's str.splitlines: every line boundary it knows, no empty line after the last end.
pub fn splitlines(s: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                lines.push(std::mem::take(&mut cur));
            }
            '\n' | '\x0b' | '\x0c' | '\x1c' | '\x1d' | '\x1e' | '\u{85}' | '\u{2028}' | '\u{2029}' => {
                lines.push(std::mem::take(&mut cur))
            }
            _ => cur.push(c),
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

/// The first column of each line: the refs a listing names.
pub fn refs(out: &str) -> Vec<String> {
    splitlines(out).iter().map(|l| l.split('\t').next().unwrap().to_string()).collect()
}

/// Python's truth of a JSON value.
pub fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

/// Python's `needle in value` for a JSON string (a part of it) or list (one of its items).
pub fn json_in(needle: &str, v: &Value) -> bool {
    match v {
        Value::String(s) => s.contains(needle),
        Value::Array(a) => a.iter().any(|x| x.as_str() == Some(needle)),
        Value::Object(o) => o.contains_key(needle),
        other => panic!("`in` of {other}"),
    }
}

pub fn parse(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|e| panic!("not JSON ({e}): {text:?}"))
}

/// What Python's text mode makes of a program's bytes: UTF-8, every line end a \n.
fn text_of(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace("\r\n", "\n").replace('\r', "\n")
}

/// `Path.as_uri()`: file:// and the path, each byte outside the unreserved ones quoted.
pub fn as_uri(p: &Path) -> String {
    let mut uri = String::from("file://");
    for &b in p.as_os_str().as_bytes() {
        if b.is_ascii_alphanumeric() || b"/_.-~".contains(&b) {
            uri.push(b as char);
        } else {
            uri.push_str(&format!("%{b:02X}"));
        }
    }
    uri
}

/// The first program of that name on $PATH (`shutil.which`).
pub fn which(name: &str) -> PathBuf {
    let path = std::env::var_os("PATH").unwrap_or_default();
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join(name);
        if let Ok(m) = fs::metadata(&candidate) {
            if m.is_file() && m.permissions().mode() & 0o111 != 0 {
                return candidate;
            }
        }
    }
    panic!("no {name} on PATH")
}

/// Set a file's access and change times to the nanosecond (`os.utime`), not following a symlink's target away.
pub fn utime_ns(p: &Path, atime: (i64, i64), mtime: (i64, i64)) {
    let c = CString::new(p.as_os_str().as_bytes()).unwrap();
    let times = [
        libc::timespec { tv_sec: atime.0 as libc::time_t, tv_nsec: atime.1 as _ },
        libc::timespec { tv_sec: mtime.0 as libc::time_t, tv_nsec: mtime.1 as _ },
    ];
    let rc = unsafe { libc::utimensat(libc::AT_FDCWD, c.as_ptr(), times.as_ptr(), 0) };
    assert_eq!(rc, 0, "utime {}: {}", p.display(), std::io::Error::last_os_error());
}

pub fn utime(p: &Path, secs: i64) {
    utime_ns(p, (secs, 0), (secs, 0));
}

/// The text in the Thai code page cp874 (TIS-620): each Thai letter one byte.
pub fn cp874(text: &str) -> Vec<u8> {
    text.chars()
        .map(|c| {
            let k = c as u32;
            assert!((0x0E01..=0x0E5B).contains(&k), "{c} is not in cp874");
            (k - 0x0E00 + 0xA0) as u8
        })
        .collect()
}

// the day as this machine's clock tells it (`datetime.date.today()`)

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn local_today() -> (i64, i64, i64) {
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&now, &mut tm);
        (tm.tm_year as i64 + 1900, tm.tm_mon as i64 + 1, tm.tm_mday as i64)
    }
}

/// The day `n` days before today, as an ISO date.
pub fn days_ago(n: i64) -> String {
    let (y, m, d) = local_today();
    let (y, m, d) = civil_from_days(days_from_civil(y, m, d) - n);
    format!("{y:04}-{m:02}-{d:02}")
}

pub fn today() -> String {
    days_ago(0)
}

/// Seconds between now and a local time written `%Y%m%d-%H%M%S` (`datetime.strptime`, then `now - said`).
pub fn seconds_since_stamp(stamp: &str) -> f64 {
    let ok = regex::Regex::new(r"^\d{8}-\d{6}$").unwrap();
    assert!(ok.is_match(stamp), "time data {stamp:?} does not match format '%Y%m%d-%H%M%S'");
    let n = |a: usize, b: usize| stamp[a..b].parse::<i32>().unwrap();
    unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        tm.tm_year = n(0, 4) - 1900;
        tm.tm_mon = n(4, 6) - 1;
        tm.tm_mday = n(6, 8);
        tm.tm_hour = n(9, 11);
        tm.tm_min = n(11, 13);
        tm.tm_sec = n(13, 15);
        tm.tm_isdst = -1;
        let said = libc::mktime(&mut tm);
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs_f64();
        now - said as f64
    }
}

/// What `git` gave back.
pub struct Git {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

/// The answers of `jotjam mcp` by their id (`None`: the JSON null, a message with no id).
pub struct Got(pub HashMap<String, Value>);

impl Got {
    pub fn at(&self, id: impl Into<Value>) -> &Value {
        let key = id.into().to_string();
        self.0.get(&key).unwrap_or_else(|| panic!("no answer with id {key}: {:?}", self.0.keys()))
    }
    pub fn ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = self.0.keys().cloned().collect();
        ids.sort();
        ids
    }
}

/// A tools/call message.
pub fn call(mid: impl Into<Value>, name: &str, arguments: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": mid.into(), "method": "tools/call", "params": {"name": name, "arguments": arguments}})
}

/// One run of the jotjam, as a test sets it up.
pub struct Run<'a> {
    t: &'a T,
    args: Vec<String>,
    stdin: String,
    tty: bool,
    env: Vec<(String, String)>,
    answer: Option<Answer>,
}

impl Run<'_> {
    pub fn stdin(mut self, text: &str) -> Self {
        self.stdin = text.to_string();
        self
    }
    pub fn env(mut self, kv: &[(&str, &str)]) -> Self {
        self.env.extend(kv.iter().map(|(k, v)| (k.to_string(), v.to_string())));
        self
    }
    /// In a terminal of its own, which shows stdout and stderr as one.
    pub fn tty(mut self) -> Self {
        self.tty = true;
        self
    }
    /// What the owner types when asked to confirm (in a terminal).
    pub fn answer(mut self, a: Answer) -> Self {
        self.answer = Some(a);
        self
    }
    /// (exit code, stdout); stderr in t.err(). In a terminal: what it showed, in both.
    pub fn go(self) -> (i32, String) {
        let full = self.t.environ(&self.env);
        if self.tty {
            let (code, shown) = run_in_terminal(&self.args, &full, self.answer.as_ref());
            *self.t.err.borrow_mut() = shown.clone();
            return (code, shown);
        }
        let (code, out, err) = run_piped(&jotjam_bin(), &self.args, &full, &self.stdin, None);
        *self.t.err.borrow_mut() = err;
        (code, out)
    }
}

fn exit_code(status: std::process::ExitStatus) -> i32 {
    status.code().unwrap_or_else(|| -status.signal().unwrap_or(0))
}

/// A program with its own environment, stdin given, stdout and stderr read as Python's text mode reads them.
fn run_piped(
    program: &Path,
    args: &[String],
    env: &BTreeMap<OsString, OsString>,
    stdin: &str,
    timeout: Option<Duration>,
) -> (i32, String, String) {
    let mut child = Command::new(program)
        .args(args)
        .env_clear()
        .envs(env)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("{}: {e}", program.display()));
    let mut input = child.stdin.take().unwrap();
    let bytes = stdin.as_bytes().to_vec();
    let writer = std::thread::spawn(move || {
        let _ = input.write_all(&bytes); // one that does not read it all is no failure
    });
    let pid = child.id() as libc::pid_t;
    let (tx, rx) = std::sync::mpsc::channel();
    let waiter = std::thread::spawn(move || {
        let _ = tx.send(child.wait_with_output());
    });
    let done = match timeout {
        Some(most) => match rx.recv_timeout(most) {
            Ok(done) => done,
            Err(_) => {
                unsafe { libc::kill(pid, libc::SIGKILL) };
                let _ = waiter.join();
                panic!("{} {args:?} timed out after {most:?}", program.display());
            }
        },
        None => rx.recv().unwrap(),
    }
    .unwrap();
    let _ = waiter.join();
    let _ = writer.join();
    (exit_code(done.status), text_of(&done.stdout), text_of(&done.stderr))
}

/// The jotjam in a terminal of its own (a pty): what it shows (stdout and stderr as one), and its exit code. When it
/// asks `type <nonce> to confirm: `, `answer` is typed back once; then the terminal is shut, and a jotjam still asking
/// is told there is no one left to answer.
fn run_in_terminal(args: &[String], env: &BTreeMap<OsString, OsString>, answer: Option<&Answer>) -> (i32, String) {
    let bin = CString::new(jotjam_bin().into_os_string().into_vec()).unwrap();
    let mut argv_c: Vec<CString> = vec![bin.clone()];
    argv_c.extend(args.iter().map(|a| CString::new(a.as_bytes()).unwrap()));
    let envp_c: Vec<CString> = env
        .iter()
        .map(|(k, v)| {
            let mut kv = k.as_bytes().to_vec();
            kv.push(b'=');
            kv.extend_from_slice(v.as_bytes());
            CString::new(kv).unwrap()
        })
        .collect();
    let mut argv: Vec<*const libc::c_char> = argv_c.iter().map(|c| c.as_ptr()).collect();
    argv.push(std::ptr::null());
    let mut envp: Vec<*const libc::c_char> = envp_c.iter().map(|c| c.as_ptr()).collect();
    envp.push(std::ptr::null());
    let ask = regex::bytes::Regex::new(r"type ([0-9a-f]+) to confirm: ").unwrap();
    unsafe {
        // the terminal's master end is never inherited (close-on-exec), and its other end is opened by the child alone:
        // no program another test starts meanwhile keeps this terminal open
        let (master, slave_name) = open_terminal();
        let mut empty: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut empty);
        let pid = libc::fork();
        assert!(pid >= 0, "fork: {}", std::io::Error::last_os_error());
        if pid == 0 {
            // the child: only what is safe between fork and exec
            libc::setsid();
            let slave = libc::open(slave_name.as_ptr(), libc::O_RDWR);
            if slave < 0 {
                libc::_exit(127);
            }
            libc::ioctl(slave, libc::TIOCSCTTY as _, 0);
            libc::dup2(slave, 0);
            libc::dup2(slave, 1);
            libc::dup2(slave, 2);
            if slave > 2 {
                libc::close(slave);
            }
            libc::signal(libc::SIGPIPE, libc::SIG_DFL);
            libc::sigprocmask(libc::SIG_SETMASK, &empty, std::ptr::null_mut());
            libc::execve(bin.as_ptr(), argv.as_ptr(), envp.as_ptr());
            libc::_exit(127);
        }
        let mut shown: Vec<u8> = Vec::new();
        let mut asked = false;
        let mut buf = vec![0u8; 65536];
        loop {
            let mut pfd = libc::pollfd { fd: master, events: libc::POLLIN, revents: 0 };
            let ready = libc::poll(&mut pfd, 1, 20_000);
            if ready < 0 {
                if std::io::Error::last_os_error().raw_os_error() == Some(libc::EINTR) {
                    continue;
                }
                break;
            }
            if ready == 0 {
                break; // 20 s and nothing more shown
            }
            let n = libc::read(master, buf.as_mut_ptr() as *mut libc::c_void, buf.len());
            if n < 0 {
                if std::io::Error::last_os_error().raw_os_error() == Some(libc::EINTR) {
                    continue;
                }
                break; // EIO: the other end is closed
            }
            if n == 0 {
                break;
            }
            shown.extend_from_slice(&buf[..n as usize]);
            if let (Some(found), Some(answer), false) = (ask.captures(&shown), answer, asked) {
                asked = true;
                let mut typed = match answer {
                    Answer::Nonce => found[1].to_vec(),
                    Answer::Text(word) => word.as_bytes().to_vec(),
                };
                typed.push(b'\n');
                let mut at = 0;
                while at < typed.len() {
                    let w = libc::write(master, typed[at..].as_ptr() as *const libc::c_void, typed.len() - at);
                    if w <= 0 {
                        break;
                    }
                    at += w as usize;
                }
            }
        }
        libc::close(master);
        let mut status = 0;
        while libc::waitpid(pid, &mut status, 0) < 0 {
            assert_eq!(std::io::Error::last_os_error().raw_os_error(), Some(libc::EINTR));
        }
        let code = if libc::WIFEXITED(status) {
            libc::WEXITSTATUS(status)
        } else if libc::WIFSIGNALED(status) {
            -libc::WTERMSIG(status)
        } else {
            status
        };
        (code, String::from_utf8_lossy(&shown).replace("\r\n", "\n"))
    }
}

#[cfg(target_os = "linux")]
unsafe fn open_terminal() -> (libc::c_int, CString) {
    let master = libc::posix_openpt(libc::O_RDWR | libc::O_NOCTTY | libc::O_CLOEXEC);
    assert!(master >= 0, "posix_openpt: {}", std::io::Error::last_os_error());
    assert_eq!(libc::grantpt(master), 0);
    assert_eq!(libc::unlockpt(master), 0);
    let mut name = [0 as libc::c_char; 256];
    assert_eq!(libc::ptsname_r(master, name.as_mut_ptr(), name.len()), 0);
    (master, std::ffi::CStr::from_ptr(name.as_ptr()).to_owned())
}

#[cfg(not(target_os = "linux"))]
unsafe fn open_terminal() -> (libc::c_int, CString) {
    static PTSNAME: std::sync::Mutex<()> = std::sync::Mutex::new(()); // ptsname's buffer is shared
    let master = libc::posix_openpt(libc::O_RDWR | libc::O_NOCTTY);
    assert!(master >= 0, "posix_openpt: {}", std::io::Error::last_os_error());
    libc::fcntl(master, libc::F_SETFD, libc::FD_CLOEXEC);
    assert_eq!(libc::grantpt(master), 0);
    assert_eq!(libc::unlockpt(master), 0);
    let _one = PTSNAME.lock().unwrap_or_else(|e| e.into_inner());
    let name = libc::ptsname(master);
    assert!(!name.is_null());
    (master, std::ffi::CStr::from_ptr(name).to_owned())
}

/// Whether a program still runs with this setting in its environment (a jotjam of this test: its registry).
fn running_with(setting: &[u8]) -> bool {
    let Ok(procs) = fs::read_dir("/proc") else { return false };
    for entry in procs.flatten() {
        if !entry.file_name().as_bytes().iter().all(u8::is_ascii_digit) {
            continue;
        }
        // gone meanwhile, or another user's: not one of this test's
        if let Ok(environ) = fs::read(entry.path().join("environ")) {
            if environ.split(|&b| b == 0).any(|kv| kv == setting) {
                return true;
            }
        }
    }
    false
}

impl T {
    /// A test that may run beside others.
    pub fn new() -> T {
        T::setup(Gate::Shared(GATE.read().unwrap_or_else(|e| e.into_inner())))
    }

    /// A test that measures time, or waits for what a jotjam left running: it runs with no other test beside it.
    pub fn alone() -> T {
        T::setup(Gate::Alone(GATE.write().unwrap_or_else(|e| e.into_inner())))
    }

    fn setup(gate: Gate) -> T {
        let bin = jotjam_bin();
        assert!(
            bin.is_file(),
            "no jotjam to test at {}: `cargo build --release` first, or name one in $JOTJAM_BIN",
            bin.display()
        );
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().subsec_nanos();
        let base = std::env::temp_dir().join(format!(
            "jotjam-test-{}-{}-{stamp:x}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        fs::create_dir(&base).unwrap();
        let registry = base.join("shelves");
        let env = vec![
            ("GIT_AUTHOR_NAME", "t".to_string()),
            ("GIT_AUTHOR_EMAIL", "t@t".to_string()),
            ("GIT_COMMITTER_NAME", "t".to_string()),
            ("GIT_COMMITTER_EMAIL", "t@t".to_string()),
            ("GIT_CONFIG_GLOBAL", "/dev/null".to_string()),
            ("GIT_CONFIG_NOSYSTEM", "1".to_string()),
            ("GIT_CEILING_DIRECTORIES", ps(&base)),
            ("JOTJAM_SHELVES", ps(&registry)),
            ("JOTJAM_CACHE", ps(&base.join("cache"))),
            ("JOTJAM_THAI", "off".to_string()), // Thai by pieces; the tests of Thai words turn the cutter on (WORDS)
            ("JOTJAM_LEXICON", "off".to_string()), // the library's own words only; the lexicon's tests turn it on
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
        let t = T {
            index: base.join("cache").join("index.sqlite"),
            work: base.join("work"),
            general: base.join("general"),
            personal: base.join("personal"),
            registry,
            env,
            err: RefCell::new(String::new()),
            base,
            _gate: gate,
        };
        write(
            &t.registry,
            &format!(
                "# test shelves\nwork = {}\ngeneral = {}\npersonal = {}\nghost = {}\n",
                ps(&t.work),
                ps(&t.general),
                ps(&t.personal),
                ps(&t.base.join("missing"))
            ),
        );
        note(
            &t.work,
            "systems/orders/services/orders-api.md",
            "---\ntitle: orders api\naliases: [orders_api, order api]\ntags: [billing]\nas_of: 2026-11-01\n\
             owner: BE\n---\n\n\
             Order service. Cutoff rules in [[general:order cutoff]]. Done marker: [[DONE]].\n",
        );
        note(&t.work, "index.md", "---\ntitle: Work\n---\n\nsee [[orders_api]]\n");
        note(&t.work, "README.md", "# work\n\nnot a note\n");
        note(
            &t.work,
            "ways-of-working/teams-ask-kinds.md",
            "---\ntitle: ประเภทข้อความ Teams ที่ถึงฉัน\n---\n\nขอความช่วยเหลือ คำถาม คำตอบกลับ\n",
        );
        note(
            &t.general,
            "concepts/order-cutoff.md",
            "---\ntitle: order cutoff\naliases: [cutoff]\n---\n\nAfter 15:30 an order takes the next day's price.\n",
        );
        note(&t.general, "index.md", "---\ntitle: general\n---\n\nmap\n");
        note(&t.personal, "projects/side-tool.md", "# side tool\n\nA POC that reads the cutoff too.\n");
        t
    }

    /// What stderr (or, in a terminal, the whole screen) said in the last run.
    pub fn err(&self) -> String {
        self.err.borrow().clone()
    }

    /// What a jotjam of this test runs in: the tests' own shelves and cache, and not an agent's run unless `extra`
    /// says so (these tests may themselves be run by one). $JOTJAM_BIN and the rest pass through.
    pub fn environ(&self, extra: &[(String, String)]) -> BTreeMap<OsString, OsString> {
        let mut full: BTreeMap<OsString, OsString> =
            std::env::vars_os().filter(|(k, _)| k != "CLAUDECODE" && k != "BRIDGE_HOP").collect();
        for (k, v) in self.env.iter().chain(extra) {
            full.insert(k.into(), v.into());
        }
        full
    }

    /// The jotjam as a program, set up step by step: `.stdin(…)`, `.env(…)`, `.tty()`, `.answer(…)`, then `.go()`.
    pub fn jj(&self, args: &[&str]) -> Run<'_> {
        Run {
            t: self,
            args: args.iter().map(|a| a.to_string()).collect(),
            stdin: String::new(),
            tty: false,
            env: vec![],
            answer: None,
        }
    }

    /// (exit code, stdout); stderr in t.err().
    pub fn run(&self, args: &[&str]) -> (i32, String) {
        self.jj(args).go()
    }

    pub fn code(&self, args: &[&str]) -> i32 {
        self.run(args).0
    }

    pub fn out(&self, args: &[&str]) -> String {
        self.run(args).1
    }

    /// The jotjam run with an environment built whole by the test (nothing of this one's added).
    pub fn run_env(&self, args: &[&str], env: &BTreeMap<OsString, OsString>) -> (i32, String, String) {
        let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        run_piped(&jotjam_bin(), &args, env, "", None)
    }

    pub fn git(&self, root: &Path, args: &[&str]) -> Git {
        let mut env: BTreeMap<OsString, OsString> = std::env::vars_os().collect();
        for (k, v) in &self.env {
            env.insert(k.into(), v.into());
        }
        let mut all = vec!["-C".to_string(), ps(root)];
        all.extend(args.iter().map(|a| a.to_string()));
        let (code, stdout, stderr) = run_piped(Path::new("git"), &all, &env, "", None);
        Git { code, stdout, stderr }
    }

    /// Make a shelf a git repo of its own, with everything in it committed.
    pub fn repo(&self, root: &Path) {
        self.git(root, &["init", "-q"]);
        self.git(root, &["add", "-A"]);
        self.git(root, &["commit", "-q", "-m", "init"]);
    }

    /// Rows of the index the jotjam keeps ($JOTJAM_CACHE/index.sqlite), read beside it: a JSON list of lists.
    pub fn db(&self, query: &str, args: &[&str]) -> Value {
        let con = rusqlite::Connection::open(&self.index).unwrap();
        let mut st = con.prepare(query).unwrap();
        let n = st.column_count();
        let rows = st
            .query_map(rusqlite::params_from_iter(args.iter()), |row| {
                (0..n).map(|i| row.get::<_, rusqlite::types::Value>(i)).collect::<Result<Vec<_>, _>>()
            })
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        Value::Array(
            rows.into_iter()
                .map(|row| {
                    Value::Array(
                        row.into_iter()
                            .map(|v| match v {
                                rusqlite::types::Value::Null => Value::Null,
                                rusqlite::types::Value::Integer(i) => json!(i),
                                rusqlite::types::Value::Real(f) => json!(f),
                                rusqlite::types::Value::Text(s) => json!(s),
                                rusqlite::types::Value::Blob(b) => json!(b),
                            })
                            .collect(),
                    )
                })
                .collect(),
        )
    }

    /// Change the index beside the jotjam: what another program, or another version of this one, would have left.
    pub fn tamper(&self, statements: &[&str]) {
        let mut con = rusqlite::Connection::open(&self.index).unwrap();
        let tx = con.transaction().unwrap();
        for statement in statements {
            tx.execute(statement, []).unwrap();
        }
        tx.commit().unwrap();
    }

    /// A note's frontmatter as the jotjam read it into its index (ref: shelf:path.md); the index is in step.
    pub fn header(&self, ref_: &str) -> Value {
        let (shelf, rel) = ref_.split_once(':').unwrap_or((ref_, ""));
        let (code, _) = self.run(&["index"]);
        assert_eq!(code, 0, "{}", self.err());
        let rows = self.db("select meta from note where shelf = ? and rel = ?", &[shelf, rel]);
        let rows = rows.as_array().unwrap();
        assert_eq!(rows.len(), 1, "rows of {ref_}: {rows:?}");
        parse(rows[0][0].as_str().unwrap())
    }

    /// A note's text after its frontmatter, as `jotjam show` gives it.
    pub fn body(&self, name: &str) -> String {
        let (code, out) = self.run(&["show", "--json", name]);
        assert_eq!(code, 0, "{}", self.err());
        parse(&out)["sections"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["text"].as_str().unwrap().to_string())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// [(line, what)] `jotjam lint` says of a note's frontmatter (ref: shelf:path.md).
    pub fn frontmatter_problems(&self, ref_: &str) -> Vec<(i64, String)> {
        let shelf = ref_.split(':').next().unwrap();
        let (_, out) = self.run(&["lint", "--in", shelf]);
        splitlines(&out)
            .iter()
            .map(|l| l.split('\t').map(String::from).collect::<Vec<_>>())
            .filter(|r| r[0].starts_with(&format!("{ref_}:")) && r[1] == "frontmatter")
            .map(|r| (r[0].rsplit(':').next().unwrap().parse().unwrap(), r[2].clone()))
            .collect()
    }

    pub fn shelf_names(&self) -> Vec<String> {
        let (code, out) = self.run(&["shelves"]);
        assert_eq!(code, 0, "{}", self.err());
        refs(&out)
    }

    /// `jotjam lint`: its exit code and the sorted [where, kind] of each line.
    pub fn lint(&self, args: &[&str]) -> (i32, Vec<Vec<String>>) {
        let mut all = vec!["lint"];
        all.extend_from_slice(args);
        let (code, out) = self.run(&all);
        let mut rows: Vec<Vec<String>> =
            splitlines(&out).iter().map(|l| l.split('\t').take(2).map(String::from).collect()).collect();
        rows.sort();
        (code, rows)
    }

    /// `jotjam mcp` given these messages (a JSON string goes as it is, anything else as a line of JSON): its answers
    /// by id. It runs in this process's environment plus the test's, as an agent's client would start it.
    pub fn mcp(&self, messages: &[Value], env: &[(&str, &str)]) -> Got {
        let mut full: BTreeMap<OsString, OsString> = std::env::vars_os().collect();
        for (k, v) in &self.env {
            full.insert(k.into(), v.into());
        }
        for (k, v) in env {
            full.insert(k.into(), v.into());
        }
        let input: String = messages
            .iter()
            .map(|m| match m {
                Value::String(raw) => raw.clone(),
                other => other.to_string() + "\n",
            })
            .collect();
        let (code, out, err) =
            run_piped(&jotjam_bin(), &["mcp".to_string()], &full, &input, Some(Duration::from_secs(60)));
        assert_eq!(code, 0, "{err}");
        let mut got = HashMap::new();
        for line in splitlines(&out) {
            let m = parse(&line);
            let id = m.get("id").cloned().unwrap_or(Value::Null);
            got.insert(id.to_string(), m);
        }
        Got(got)
    }

    /// Give every note a time long past. A file changed within 2 s of being indexed is read again (it may have
    /// changed twice in one tick of the clock): a test of what is not read again starts past that.
    pub fn settle(&self) {
        fn walk(dir: &Path) {
            for entry in fs::read_dir(dir).unwrap().flatten() {
                let p = entry.path();
                let kind = entry.file_type().unwrap();
                if kind.is_symlink() {
                    continue;
                }
                if p.extension().is_some_and(|e| e == "md") {
                    utime(&p, 1_700_000_000);
                }
                if kind.is_dir() {
                    walk(&p);
                }
            }
        }
        walk(&self.base);
    }

    /// Wait for every jotjam of this test that still runs (a prompt hook leaves one behind to bring the index in
    /// step) to end: they are known by the registry they were given, which is in this test's own temp dir.
    pub fn left_behind(&self) {
        let mine = format!("JOTJAM_SHELVES={}", ps(&self.registry)).into_bytes();
        if !Path::new("/proc/self/environ").exists() {
            std::thread::sleep(Duration::from_secs(2)); // no /proc to ask: long enough for four small shelves
            return;
        }
        let end = Instant::now() + Duration::from_secs(60);
        while Instant::now() < end {
            if !running_with(&mine) {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        panic!("a jotjam of this test is still running");
    }
}

impl Drop for T {
    fn drop(&mut self) {
        // a jotjam left running behind would write into the folder as it goes: give it a moment to end first
        let mine = format!("JOTJAM_SHELVES={}", ps(&self.registry)).into_bytes();
        let end = Instant::now() + Duration::from_secs(10);
        while Instant::now() < end && running_with(&mine) {
            std::thread::sleep(Duration::from_millis(50));
        }
        for _ in 0..3 {
            if fs::remove_dir_all(&self.base).is_ok() || !self.base.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}
