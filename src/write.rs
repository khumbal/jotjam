//! Writing: add, new, init, propose, inbox, accept, reject — append only, screened, committed in the shelf.
//! As `kb/write.py`: the same words said, the same files written, the same git commands in the same order.
//!
//! Where the Python kb would stop on an error it does not expect (a traceback, exit 1), this jotjam says the error in
//! one line and leaves with 1 too (`die`).

use crate::base::{self, is_shelf_name, parse, Meta, ROOT_FILES};
use crate::codes::{codes_in, undefined_codes, undefined_line};
use crate::common::{clean, fail, free_text, is_reference, option, today, Usage, DEFUSED};
use crate::graph::LINK;
use crate::index::Library;
use crate::lint::secrets_in;
use crate::note::Note;
use crate::py;
use crate::text::phrase;
use regex::Regex;
use std::cell::OnceCell;
use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, ErrorKind, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::LazyLock;

const INBOX: &str = "_inbox";
/// Who owns a subject, where it is fixed, whom to ask about what: `ROUTE` of jotjam/context.py, kept here until the
/// context is ported.
const ROUTE: [&str; 3] = ["owner", "fix_in", "ask"];
/// The keys a new note's header may take: these, then the route.
const HEADER_OWN: [&str; 5] = ["title", "aliases", "codes", "tags", "sources"];

/// Python's `\w` and `\s`, inside a class (Rust's `\w` takes combining marks too, its `\s` not the separators
/// U+001C to U+001F).
const W: &str = r"\p{L}\p{N}_";
const S: &str = r"\t-\r\x1c-\x1f \x{85}\x{a0}\x{1680}\x{2000}-\x{200a}\x{2028}\x{2029}\x{202f}\x{205f}\x{3000}";
/// The files a code line cite names.
const CODE_EXT: &str = "java|kt|tsx?|jsx?|py|sql|xml|jrxml|json|ya?ml|properties";

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).unwrap()
}

/// A pattern with a look-around or a backreference; it may go back as often as a long text asks for.
fn fancy(pattern: &str) -> fancy_regex::Regex {
    fancy_regex::RegexBuilder::new(pattern).backtrack_limit(usize::MAX).build().unwrap()
}

static BLOCK: LazyLock<fancy_regex::Regex> = LazyLock::new(|| fancy(r"(?sm)^(`{3,})vault[^\n]*\n(.*?)^\1[ \t]*$"));
static PROPOSAL_ID: LazyLock<Regex> = LazyLock::new(|| re(r"^\d{8}-\d{6}-\d+(?:-\d+)?$"));
// a code line cite; a BRD or spec (.md) is cited by heading, which no pattern can tell from a bare line number
static CODE_CITE: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"[{W}-]+\.(?:{CODE_EXT}):\d+(?:-\d+)?")));
// a symbol beside it: #method, method(…), Class.method / Class::method, a camelCase method, `a.dotted.key`;
// never a constant, an error code or an issue number (#45)
static SYMBOL: LazyLock<fancy_regex::Regex> = LazyLock::new(|| {
    let of_class = format!(r"(?<![{W}])[A-Z][{W}]*(?:#|::|\.(?!(?:{CODE_EXT}|md)(?![{W}])))[a-z][{W}]*");
    fancy(&format!(r"#[a-z][{W}]*|[{W}]\(|{of_class}|(?<![{W}])[a-z]+[A-Z][{W}]*|`[a-z][{W}]*(?:\.[{W}]+)*`"))
});
// a commit: a short or full git id with a letter in it (4001733 is an error code), never part of a UUID or trace id
static COMMIT: LazyLock<fancy_regex::Regex> = LazyLock::new(|| {
    fancy(&format!(r"(?<![{W}-])(?=[0-9a-f]*[a-f])(?:[0-9a-f]{{7,12}}|[0-9a-f]{{40}})(?![{W}-])"))
});
/// A section heading as jotjam writes it (`SECTION` of jotjam/base.py).
static SECTION: LazyLock<Regex> = LazyLock::new(|| re(r"(?m)^## (\d{4}-\d{2}-\d{2}) · from "));
/// A line a frontmatter block may hold: `key:` or a list item.
static HEADER_LINE: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"^(?:[A-Za-z_][{W}-]*:|[{S}]*-[{S}])")));
/// A link as a whole value, which YAML reads as a list (`BARE_LINK` of jotjam/base.py).
static BARE_LINK: LazyLock<Regex> =
    LazyLock::new(|| re(&format!(r"(?m)^((?:[A-Za-z_][{W}-]*:|[{S}]*-)[ \t]*)(\[\[[^\n]*\]\])[ \t]*$")));
static NOT_SLUG: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"[^{W}\x{{0e00}}-\x{{0e7f}}.-]+")));

/// The glossary a new shelf starts with.
fn glossary(name: &str, today: &str) -> String {
    include_str!("shelf_glossary.md").replace("{name}", name).replace("{today}", today)
}

// --- what Python's pathlib, files and processes do

/// Where the Python kb stops with a traceback: the error in a line, and the same exit code.
fn die(message: &str) -> ! {
    eprintln!("jotjam: {message}");
    std::process::exit(1)
}

/// A path as pathlib keeps it: no `.` part, no doubled or trailing `/`.
fn tidy(path: &Path) -> PathBuf {
    let out: PathBuf = path.components().filter(|c| !matches!(c, Component::CurDir)).collect();
    if out.as_os_str().is_empty() { PathBuf::from(".") } else { out }
}

fn shown(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn name_of(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Where a file name's suffix starts, as pathlib has it: its last dot, when that is neither first nor last.
fn suffix_at(name: &str) -> usize {
    match name.rfind('.') {
        Some(i) if i > 0 && i < name.len() - 1 => i,
        _ => name.len(),
    }
}

/// `path.stem`.
fn stem_of(path: &Path) -> String {
    let name = name_of(path);
    name[..suffix_at(&name)].to_string()
}

/// `path.relative_to(root).as_posix()`.
fn rel_of(root: &Path, path: &Path) -> String {
    match path.strip_prefix(root) {
        Ok(rel) => shown(rel),
        Err(_) => die(&format!("{} is not in the subpath of {}", py::repr(&shown(path)), py::repr(&shown(root)))),
    }
}

fn is_symlink(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink())
}

/// `Path.resolve()`: absolute, every symlink followed, `..` taken out; what does not exist stays as it is named.
fn resolve(path: &Path) -> PathBuf {
    let text = shown(path);
    let mut rest: Vec<Option<String>> = text.split('/').rev().map(|p| Some(p.to_string())).collect();
    let mut left = rest.len();
    let mut at = if text.starts_with('/') {
        "/".to_string()
    } else {
        std::env::current_dir().map(|d| shown(&d)).unwrap_or_else(|_| "/".into())
    };
    // a symlink's path → where it leads, None while it is being followed (met again then: a loop)
    let mut seen: HashMap<String, Option<String>> = HashMap::new();
    while left > 0 {
        let Some(name) = rest.pop().flatten() else {
            if let Some(Some(link)) = rest.pop() {
                seen.insert(link, Some(at.clone()));
            }
            continue;
        };
        left -= 1;
        if name.is_empty() || name == "." {
            continue;
        }
        if name == ".." {
            at.truncate(at.rfind('/').unwrap_or(0));
            if at.is_empty() {
                at.push('/');
            }
            continue;
        }
        let new = if at == "/" { format!("/{name}") } else { format!("{at}/{name}") };
        if !is_symlink(Path::new(&new)) {
            at = new;
            continue;
        }
        if let Some(known) = seen.get(&new) {
            at = known.clone().unwrap_or(new);
            continue;
        }
        let Ok(target) = fs::read_link(&new) else {
            at = new;
            continue;
        };
        let target = shown(&target);
        if target.starts_with('/') {
            at = "/".into();
        }
        seen.insert(new.clone(), None);
        rest.push(Some(new));
        rest.push(None);
        let parts: Vec<&str> = target.split('/').collect();
        left += parts.len();
        rest.extend(parts.into_iter().rev().map(|p| Some(p.to_string())));
    }
    PathBuf::from(at)
}

/// The home folder the password file gives a user (None: this user).
fn home_of(user: Option<&str>) -> Option<String> {
    unsafe {
        let entry = match user {
            None => libc::getpwuid(libc::getuid()),
            Some(name) => libc::getpwnam(std::ffi::CString::new(name).ok()?.as_ptr()),
        };
        if entry.is_null() || (*entry).pw_dir.is_null() {
            return None;
        }
        Some(std::ffi::CStr::from_ptr((*entry).pw_dir).to_string_lossy().into_owned())
    }
}

/// `os.path.expanduser`: `~` and `~user` at the start of a path.
fn expand_user(path: &str) -> String {
    if !path.starts_with('~') {
        return path.to_string();
    }
    let i = path.find('/').unwrap_or(path.len());
    let home = if i == 1 {
        match std::env::var_os("HOME") {
            Some(home) => Some(home.to_string_lossy().into_owned()),
            None => home_of(None),
        }
    } else {
        home_of(Some(&path[1..i]))
    };
    let Some(home) = home else { return path.to_string() };
    let out = format!("{}{}", home.trim_end_matches('/'), &path[i..]);
    if out.is_empty() { "/".into() } else { out }
}

/// `str(e)` of the OSError Python raises for a call that failed, on `path` when the call names one.
fn os_error(e: &std::io::Error, path: Option<&Path>) -> String {
    let Some(n) = e.raw_os_error() else { return e.to_string() };
    let said = unsafe { std::ffi::CStr::from_ptr(libc::strerror(n)).to_string_lossy().into_owned() };
    match path {
        Some(p) => format!("[Errno {n}] {said}: {}", py::repr(&shown(p))),
        None => format!("[Errno {n}] {said}"),
    }
}

/// `path.mkdir(parents=True, exist_ok=True)`, its error as Python says it.
fn mkdirs(dir: &Path) -> Result<(), String> {
    if dir.as_os_str().is_empty() {
        return Ok(());
    }
    match fs::create_dir(dir) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == ErrorKind::NotFound => {
            let Some(parent) = dir.parent().filter(|p| *p != dir) else { return Err(os_error(&e, Some(dir))) };
            mkdirs(parent)?;
            match fs::create_dir(dir) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() != ErrorKind::NotFound && dir.is_dir() => Ok(()),
                Err(e) => Err(os_error(&e, Some(dir))),
            }
        }
        Err(_) if dir.is_dir() => Ok(()),
        Err(e) => Err(os_error(&e, Some(dir))),
    }
}

/// What Python reads from a file or a command in text mode: `\r\n` and a lone `\r` are `\n`.
fn text_mode(text: &str) -> String {
    if text.contains('\r') { text.replace("\r\n", "\n").replace('\r', "\n") } else { text.to_string() }
}

/// `sys.stdin.read()`: all of it as it is (stdin's line ends are not translated), bytes that are no UTF-8 replaced.
fn read_stdin() -> String {
    let mut raw = Vec::new();
    let _ = std::io::stdin().lock().read_to_end(&mut raw);
    String::from_utf8_lossy(&raw).into_owned()
}

/// `path.read_text("utf-8", errors="replace")`.
fn read_text(path: &Path) -> String {
    match fs::read(path) {
        Ok(raw) => text_mode(&String::from_utf8_lossy(&raw)),
        Err(e) => die(&os_error(&e, Some(path))),
    }
}

/// A git command's answer: whether it ended well, what it printed.
struct Git {
    ok: bool,
    stdout: String,
    stderr: String,
}

impl Git {
    /// `(done.stderr or done.stdout).strip()`.
    fn said(&self) -> String {
        py::strip(if self.stderr.is_empty() { &self.stdout } else { &self.stderr }).to_string()
    }
}

fn git(root: &Path, args: &[&str]) -> Git {
    match Command::new("git").arg("-C").arg(root).args(args).stdin(Stdio::inherit()).output() {
        Ok(o) => Git {
            ok: o.status.success(),
            stdout: text_mode(&String::from_utf8_lossy(&o.stdout)),
            stderr: text_mode(&String::from_utf8_lossy(&o.stderr)),
        },
        Err(e) => Git { ok: false, stdout: String::new(), stderr: os_error(&e, Some(Path::new("git"))) },
    }
}

/// A git command on some files of a shelf: its words, then the files.
fn git_on(root: &Path, words: &[&str], rels: &[String]) -> Git {
    git(root, &words.iter().copied().chain(rels.iter().map(String::as_str)).collect::<Vec<_>>())
}

/// Now, here, as 20261130-101500.
fn stamp() -> String {
    unsafe {
        // the exact clock: time() reads a coarse one, which just after a second begins may still say the one before
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) as libc::time_t;
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&now, &mut tm);
        format!("{:04}{:02}{:02}-{:02}{:02}{:02}", tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min, tm.tm_sec)
    }
}

/// `secrets.token_hex(2)`.
fn nonce() -> String {
    let mut raw = [0u8; 2];
    if fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut raw)).is_err() {
        die("no random bytes for a nonce");
    }
    format!("{:02x}{:02x}", raw[0], raw[1])
}

// --- the shelves and the index of this run

/// The registered shelves, and the index: opened (and brought in step) when a command first asks for it.
struct Writer {
    shelves: Vec<(String, PathBuf)>,
    lib: OnceCell<Library>,
}

impl Writer {
    fn new() -> Writer {
        Writer { shelves: base::shelves().into_iter().map(|(name, root)| (name, tidy(&root))).collect(), lib: OnceCell::new() }
    }

    fn has(&self, shelf: &str) -> bool {
        self.shelves.iter().any(|(name, _)| name == shelf)
    }

    fn root(&self, shelf: &str) -> &Path {
        self.shelves.iter().find(|(name, _)| name == shelf).map(|(_, root)| root.as_path()).unwrap_or(Path::new("/nonexistent"))
    }

    /// `shelf:rest` → (shelf, rest) when shelf is registered, else (None, the whole).
    fn split_ref<'a>(&self, name: &'a str) -> (Option<&'a str>, &'a str) {
        match name.split_once(':') {
            Some((head, rest)) if self.has(head) => (Some(head), rest),
            _ => (None, name),
        }
    }

    fn lib(&self) -> &Library {
        self.lib.get_or_init(|| crate::read::library().unwrap_or_else(|code| std::process::exit(code)))
    }
}

/// True when `path` is a note path of the shelf at `root`, with no way out of it. A path that is not there yet is
/// one too (`note_path` of jotjam/base.py; the one in base.rs asks for a file that is there).
fn note_path(root: &Path, path: &Path) -> bool {
    let (real, base) = (resolve(path), resolve(root));
    let Ok(rel) = real.strip_prefix(&base) else { return false };
    let parts: Vec<String> = rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    let Some(name) = parts.last() else { return false };
    &name[suffix_at(name)..] == ".md"
        && !(parts.len() == 1 && ROOT_FILES.contains(&name.as_str()))
        && !parts[..parts.len() - 1].iter().any(|p| p.starts_with('.') || p.starts_with('_'))
}

/// A control or invisible character (`CONTROL` of jotjam/base.py: what `clean` takes out).
fn has_control(text: &str) -> bool {
    clean(text).len() != text.len()
}

// --- writing

/// An agent's run (Claude Code's env, a bridged hop, or no terminal): it writes with `jotjam add` only.
fn agent_run() -> bool {
    let set = |name: &str| std::env::var_os(name).is_some_and(|v| !v.is_empty());
    set("CLAUDECODE") || set("BRIDGE_HOP") || !unsafe { libc::isatty(0) == 1 && libc::isatty(1) == 1 }
}

/// The owner in their own terminal, typing a nonce. It stops an agent's run by accident; an agent that can write
/// files can still edit a shelf directly — the trust boundary the README states.
fn by_user() -> bool {
    if agent_run() {
        eprintln!("jotjam: writing to the library is the owner's, in their own terminal");
        return false;
    }
    let nonce = nonce();
    let _ = std::io::stdout().flush();
    eprint!("type {nonce} to confirm: ");   // Python's input() asks on stderr when it reads a terminal
    let mut line = Vec::new();
    if std::io::stdin().lock().read_until(b'\n', &mut line).unwrap_or(0) == 0 {
        return false;   // the terminal closed: Python stops on EOFError, with the same exit code
    }
    py::strip(&String::from_utf8_lossy(&line)) == nonce
}

pub fn cmd_init(args: &[String]) -> i32 {
    if args.len() != 2 || !is_shelf_name(&args[0]) {
        return fail("usage: jotjam init <name: a-z 0-9 -> <path>", 64);
    }
    if agent_run() {
        return fail("writing to the library is the owner's, in their own terminal", 1);
    }
    let (name, root) = (&args[0], resolve(&tidy(Path::new(&expand_user(&args[1])))));
    if base::shelves().iter().any(|(n, _)| n == name) {
        return fail(&format!("a shelf named {name} is registered"), 1);
    }
    if root.exists() {
        match fs::read_dir(&root) {
            Ok(mut inside) => {
                if inside.next().is_some() {
                    return fail(&format!("{} is not empty", shown(&root)), 1);
                }
            }
            Err(e) => die(&os_error(&e, Some(&root))),
        }
    }
    if let Err(e) = mkdirs(&root) {
        die(&e);
    }
    let today = today();
    let files = [
        (".gitignore", format!("{INBOX}/\n.DS_Store\n.obsidian/workspace*.json\n")),
        (".gitattributes", "* text=auto eol=lf\n".to_string()),
        (
            "index.md",
            format!("---\ntitle: {name}\naliases: [{name} index]\ntags: [moc]\nas_of: {today}\n---\n\nแผนที่ของ shelf `{name}`\n"),
        ),
        ("glossary.md", glossary(name, &today)),
        ("README.md", format!(
            "# {name}\n\nA shelf of the knowledge library: notes only. Read and grow it with `jotjam` (the knowledge repo); its \
             categories and rules are the library's `library/catalog.md` and `library/librarian.md`.\n"
        )),
    ];
    for (file, text) in &files {
        if let Err(e) = fs::write(root.join(file), text) {
            die(&os_error(&e, Some(&root.join(file))));
        }
    }
    if !Command::new("git").args(["init", "-q", "-b", "main"]).arg(&root).status().is_ok_and(|s| s.success()) {
        die(&format!("git init -q -b main {} failed", shown(&root)));
    }
    git(&root, &["config", "core.untrackedCache", "true"]);   // a quicker `git status` on a big shelf
    let registry = base::registry();
    if let Some(Err(e)) = registry.parent().map(mkdirs) {
        die(&e);
    }
    let known = if registry.is_file() { fs::read(&registry).unwrap_or_default() } else { Vec::new() };
    let line = format!("{}{name} = {}\n", if !known.is_empty() && !known.ends_with(b"\n") { "\n" } else { "" }, shown(&root));
    if let Err(e) = OpenOptions::new().append(true).create(true).open(&registry).and_then(|mut f| f.write_all(line.as_bytes())) {
        die(&os_error(&e, Some(&registry)));
    }
    println!("{name}\t{}", shown(&root));
    0
}

/// A title as a file name: letters, numbers, Thai, `_`, `.` and `-`, the rest a `-`.
fn slug(title: &str) -> String {
    let s = NOT_SLUG.replace_all(py::strip(title), "-");
    let s = s.trim_matches(|c| c == '-' || c == '.');
    if s.is_empty() { "note".into() } else { s.to_string() }
}

pub fn cmd_new(args: &[String]) -> Result<i32, Usage> {
    if args.len() < 2 {
        return Ok(fail("usage: jotjam new <shelf:folder> <title>", 64));
    }
    let w = Writer::new();
    let (shelf, folder) = w.split_ref(&args[0]);
    let title = py::strip(&free_text(&args[1..])?).to_string();
    let Some(shelf) = shelf else {
        let names: Vec<String> = w.shelves.iter().map(|(n, _)| format!("{n}:")).collect();
        return Ok(fail(&format!("name the shelf: {}", names.join(", ")), 64));
    };
    let both = format!("{folder}{title}");
    if has_control(&both) || both.contains('\n') {
        return Ok(fail("a folder or title has no control characters", 64));
    }
    let root = w.root(shelf);
    let path = tidy(&root.join(folder.trim_matches('/')).join(format!("{}.md", slug(&title))));
    if !note_path(root, &path) {
        return Ok(fail("a note lives inside its shelf, outside dot and underscore folders", 64));
    }
    if path.exists() {
        return Ok(fail(&format!("{shelf}:{} exists", rel_of(root, &path)), 1));
    }
    if agent_run() {
        return Ok(fail("writing to the library is the owner's, in their own terminal", 1));
    }
    if let Some(Err(e)) = path.parent().map(mkdirs) {
        die(&e);
    }
    let text = format!("---\ntitle: {title}\naliases: []\ntags: []\nas_of: {}\nsources: []\n---\n\n", today());
    if let Err(e) = fs::write(&path, text) {
        die(&os_error(&e, Some(&path)));
    }
    println!("{shelf}:{}", rel_of(root, &path));
    Ok(0)
}

/// What a proposal's or an add's `note:` names: its shelf, the note when there is one, its path.
struct Target {
    shelf: String,
    note: Option<Rc<Note>>,
    path: PathBuf,
}

/// (shelf, existing note or None, path) for a proposal's `note:`; None when it names nothing writable.
fn target_of(w: &Writer, note: &str) -> Option<Target> {
    if has_control(note) || note.contains('\n') {
        return None;
    }
    let mut found = w.lib().matches(note, None);
    if found.len() == 1 {
        let n = found.pop()?;
        let path = tidy(&n.path);
        return (note_path(w.root(&n.shelf), &path) && !is_symlink(&path)).then(|| Target { shelf: n.shelf.clone(), note: Some(n), path });
    }
    if !found.is_empty() {
        return None;
    }
    let (shelf, rest) = w.split_ref(note);
    let root = w.root(shelf?);
    let path = tidy(&root.join(if rest.ends_with(".md") { rest.to_string() } else { format!("{rest}.md") }));
    (note_path(root, &path) && !path.exists()).then(|| Target { shelf: shelf.unwrap_or_default().to_string(), note: None, path })
}

/// The shelf's `_inbox/`, a real folder inside it that git ignores; None when it is anything else.
fn inbox_of(w: &Writer, shelf: &str, make: bool) -> Option<PathBuf> {
    let root = w.root(shelf);
    let inbox = root.join(INBOX);
    if make && !inbox.exists() && !is_symlink(&inbox) {
        if let Err(e) = fs::create_dir(&inbox) {
            die(&os_error(&e, Some(&inbox)));
        }
    }
    if is_symlink(&inbox) || !inbox.is_dir() || resolve(&inbox).parent() != Some(resolve(root).as_path()) {
        return None;
    }
    let ignore = inbox.join(".gitignore");
    if make && !ignore.exists() {
        if let Err(e) = fs::write(&ignore, "*\n") {
            die(&os_error(&e, Some(&ignore)));
        }
    }
    Some(inbox)
}

/// Each ```vault block: a `note:` header (shelf:path, file name, title or alias), a `---` line, the text.
pub fn cmd_propose(args: &[String]) -> i32 {
    let source = match args.iter().position(|a| a == "--source") {
        Some(i) if i + 1 < args.len() => py::squeeze(&clean(&args[i + 1])),
        _ => String::new(),
    };
    if source.is_empty() {
        return fail("usage: jotjam propose --source <run / peer / date>", 64);
    }
    let w = Writer::new();
    let stamp = stamp();
    let mut stored = 0;
    let text = clean(&read_stdin());
    let blocks: Vec<&str> = BLOCK.captures_iter(&text).flatten().map(|c| c.get(2).map_or("", |m| m.as_str())).collect();
    for (k, block) in blocks.into_iter().enumerate() {
        let n = k + 1;
        let (head, body) = match block.split_once("\n---\n") {
            Some((head, body)) => (head, Some(body)),
            None => (block, None),
        };
        let (meta, _) = parse(&format!("---\n{head}\n---\n"));
        let note = py::squeeze(&meta.text_or_empty("note"));
        let target = if note.is_empty() { None } else { target_of(&w, &note) };
        let (Some(body), Some(target)) = (body.filter(|b| !py::strip(b).is_empty()), target) else {
            eprintln!("jotjam: block {n} needs `note:` naming one note (or shelf:path for a new one), a `---` line and the text — skipped");
            continue;
        };
        if let Some((line, what)) = secrets_in(body).first() {
            eprintln!("jotjam: block {n} line {line} looks like {what} — skipped: a secret never enters the library");
            continue;
        }
        let shelf = target.shelf.as_str();
        // kept for the owner, who sees it again at accept: an agent's block is not lost for it
        if let Some(unclear) = unexplained(&w, shelf, &target.path, target.note.as_deref(), body, None, &format!("block {n}")) {
            eprintln!("jotjam: {unclear}");
        }
        let Some(inbox) = inbox_of(&w, shelf, true) else {
            eprintln!("jotjam: {shelf}'s {INBOX} is not a plain folder inside it — block {n} skipped");
            continue;
        };
        let rel = rel_of(w.root(shelf), &target.path);
        let text = py::strip(&body.replace(DEFUSED, "[[")).to_string();
        let text = format!("---\nnote: {shelf}:{rel}\nsource: {source}\nproposed: {stamp}\n---\n\n{text}\n");
        let mut clash = 0;
        let pid = loop {
            let pid = if clash == 0 { format!("{stamp}-{n}") } else { format!("{stamp}-{n}-{clash}") };
            let file = inbox.join(format!("{pid}.md"));
            match OpenOptions::new().write(true).create_new(true).open(&file) {
                Ok(mut f) => {
                    if let Err(e) = f.write_all(text.as_bytes()) {
                        die(&os_error(&e, None));
                    }
                    break pid;
                }
                Err(e) if e.kind() == ErrorKind::AlreadyExists => clash += 1,
                Err(e) => die(&os_error(&e, Some(&file))),
            }
        };
        println!("{shelf}:{pid}");
        stored += 1;
    }
    if stored > 0 { 0 } else { 2 }
}

/// (shelf, file) of an id from `jotjam inbox`; nothing else under any spelling.
fn proposal(w: &Writer, args: &[String]) -> Option<(String, PathBuf)> {
    if args.len() != 1 {
        return None;
    }
    let (shelf, pid) = w.split_ref(&args[0]);
    let shelf = shelf.filter(|_| PROPOSAL_ID.is_match(pid))?;
    let p = inbox_of(w, shelf, false)?.join(format!("{pid}.md"));
    (p.is_file() && !is_symlink(&p)).then(|| (shelf.to_string(), p))
}

/// A line of the text that looks like a section heading jotjam writes is kept as text, never read as one.
fn unforged(body: &str) -> String {
    SECTION.replace_all(body, "\\${0}").into_owned()
}

/// note, source and text of a proposal file, cleaned for the owner's terminal.
fn read_proposal(p: &Path) -> (String, String, String) {
    let (meta, body) = parse(&read_text(p));
    let one = |key: &str| py::strip(&clean(&meta.list(key).join(" "))).to_string();
    (one("note"), one("source"), unforged(py::strip(&clean(&body))))
}

/// The first line of a text, at most `most` characters of it.
fn first_line(body: &str, most: usize) -> &str {
    py::first_chars(py::splitlines(body).first().copied().unwrap_or(""), most)
}

pub fn cmd_inbox(_args: &[String]) -> i32 {
    let w = Writer::new();
    for (name, _) in &w.shelves {
        let Some(folder) = inbox_of(&w, name, false) else { continue };
        let mut found: Vec<PathBuf> = match fs::read_dir(&folder) {
            Ok(inside) => inside.flatten().map(|e| e.path()).filter(|p| name_of(p).ends_with(".md")).collect(),
            Err(_) => Vec::new(),
        };
        found.retain(|p| p.is_file() && !is_symlink(p));
        found.sort();
        for p in found {
            let (note, source, body) = read_proposal(&p);
            println!("{name}:{}\t{note}\tfrom {source}\t{}", stem_of(&p), first_line(&body, 80));
        }
    }
    0
}

/// None when the shelf is a git repo of its own, else why not (a commit must never land in a parent repo).
fn own_repo(w: &Writer, shelf: &str) -> Option<String> {
    let root = w.root(shelf);
    let top = git(root, &["rev-parse", "--show-toplevel"]);
    if top.ok && resolve(&tidy(Path::new(py::strip(&top.stdout)))) == resolve(root) {
        return None;
    }
    Some(format!("{shelf} ({}) is not a git repo of its own: run `git init` there first", shown(root)))
}

fn header_keys() -> Vec<&'static str> {
    HEADER_OWN.iter().chain(ROUTE.iter()).copied().collect()
}

/// (the keys of a frontmatter block that opens the text, or None; the text after it).
fn split_header(body: &str) -> (Option<Meta>, String) {
    let end = if body.starts_with("---\n") { base::fence_end(body, 4) } else { None };
    let Some((end, _)) = end else { return (None, body.to_string()) };
    if py::splitlines(&body[4..end]).iter().any(|line| !py::strip(line).is_empty() && !HEADER_LINE.is_match(line)) {
        return (None, body.to_string());
    }
    let head = BARE_LINK.replace_all(&body[4..end], |c: &regex::Captures| {
        let mut out = format!("{} ", py::rstrip(&c[1]));
        py::json_str(&c[2], false, &mut out);
        out
    });
    let (meta, rest) = parse(&format!("---\n{head}{}", &body[end..]));
    (Some(meta), py::strip(&rest).to_string())
}

/// A new note's frontmatter from the keys an agent gave (title, aliases, tags, sources, and codes, owner, fix_in,
/// ask when given), one line a value.
fn header_of(meta: Option<&Meta>, path: &Path) -> String {
    let one = |v: &str| -> String {
        let v = py::squeeze(&clean(v));
        let quoted = v.chars().next().is_some_and(|c| "[]{}&*!|>'\"%@`#,?:-".contains(c));   // what YAML would not read as a word
        if quoted || v.contains(": ") || v.contains(" #") || v.ends_with(':') {
            return format!("\"{}\"", v.replace('\\', "\\\\").replace('"', "\\\""));
        }
        v
    };
    let title = one(&meta.map(|m| m.text_or_empty("title")).unwrap_or_default());
    let mut lines = vec![format!("title: {}", if title.is_empty() { stem_of(path) } else { title })];
    for key in ["aliases", "codes", "tags", "as_of", "sources"].into_iter().chain(ROUTE) {
        if key == "as_of" {
            lines.push(format!("as_of: {}", today()));
            continue;
        }
        let items: Vec<String> = meta.map(|m| m.list(key)).unwrap_or_default().iter().map(|v| one(v)).filter(|v| !v.is_empty()).collect();
        if items.is_empty() && (key == "codes" || ROUTE.contains(&key)) {
            continue;
        }
        lines.push(if items.is_empty() {
            format!("{key}: []")
        } else {
            format!("{key}:\n{}", items.iter().map(|i| format!("- {i}")).collect::<Vec<_>>().join("\n"))
        });
    }
    format!("---\n{}\n---\n", lines.join("\n"))
}

/// One note to write: the note when it is there already, its path, the text, the header a new note starts with.
struct Item {
    note: Option<Rc<Note>>,
    path: PathBuf,
    body: String,
    header: Option<String>,
}

/// Append one dated section to each item — or start the note with its header and the section — and commit those
/// files, and only them, in one commit of their shelf. On any failure every byte goes back and only what this call
/// created is removed; returns the error, else None.
fn record(w: &Writer, shelf: &str, items: &[Item], source: &str, subject: &str) -> Option<String> {
    let root = w.root(shelf);
    let rels: Vec<String> = items.iter().map(|item| rel_of(root, &item.path)).collect();
    let at = git(root, &["rev-parse", "--path-format=absolute", "--git-path", "jotjam.lock"]);
    if !at.ok {
        return Some(at.said());
    }
    let file = PathBuf::from(py::strip(&at.stdout));
    let lock = match OpenOptions::new().append(true).create(true).open(&file) {
        Ok(lock) => lock,
        Err(e) => return Some(os_error(&e, Some(&file))),
    };
    if let Err(e) = lock.lock() {
        return Some(os_error(&e, None));
    }
    let pending = git_on(root, &["status", "--porcelain", "-z", "--no-renames", "--"], &rels);
    let dirty = !pending.stdout.trim_matches('\0').is_empty();
    if !pending.ok || dirty {
        let first = if dirty { pending.stdout.split('\0').next().unwrap_or("").chars().skip(3).collect() } else { rels[0].clone() };
        return Some(format!("{first} has changes not committed yet: commit or drop them first, so this commit is only its own"));
    }
    write_sections(root, shelf, &rels, items, source, subject)
}

fn write_sections(root: &Path, shelf: &str, rels: &[String], items: &[Item], source: &str, subject: &str) -> Option<String> {
    let section = format!("\n## {} · from {source}\n\n", today());
    let mut before: Vec<(&Path, Vec<u8>)> = Vec::new();
    for item in items.iter().filter(|item| item.note.is_some()) {
        match fs::read(&item.path) {
            Ok(data) => before.push((&item.path, data)),
            Err(e) => return Some(os_error(&e, Some(&item.path))),
        }
    }
    // the folders this call makes, the deepest first
    let mut made: Vec<&Path> = Vec::new();
    for item in items {
        let mut above = item.path.parent();
        while let Some(d) = above {
            if d.starts_with(root) && !d.exists() && !made.contains(&d) {
                made.push(d);
            }
            above = d.parent();
        }
    }
    made.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
    let mut created: Vec<&Path> = Vec::new();
    let mut write = || -> Result<Git, String> {
        for item in items {
            if let Some(dir) = item.path.parent() {
                mkdirs(dir)?;
            }
            let mut options = OpenOptions::new();
            if item.note.is_some() { options.append(true).create(true) } else { options.write(true).create_new(true) };
            let mut f = options.open(&item.path).map_err(|e| os_error(&e, Some(&item.path)))?;
            let mut text = String::new();
            if item.note.is_none() {
                created.push(&item.path);
                text.push_str(item.header.as_deref().unwrap_or(""));
            }
            text.push_str(&format!("{section}{}\n", item.body));
            f.write_all(text.as_bytes()).map_err(|e| os_error(&e, None))?;
        }
        let done = git_on(root, &["add", "--"], rels);
        if !done.ok {
            return Ok(done);
        }
        let mut tops: Vec<&str> = rels.iter().map(|r| r.split_once('/').map_or(shelf, |(top, _)| top)).collect();
        tops.sort();
        tops.dedup();
        let scope = if tops.len() == 1 { tops[0] } else { shelf };
        Ok(git_on(root, &["commit", "-m", &format!("docs({scope}): {subject} from {source}"), "--"], rels))
    };
    let error = match write() {
        Ok(done) if done.ok => None,
        Ok(done) => Some(done.said()),
        Err(e) => Some(e),
    };
    if error.is_some() {
        for (path, data) in &before {
            if let Err(e) = fs::write(path, data) {
                return Some(os_error(&e, Some(path)));
            }
        }
        for path in &created {
            match fs::remove_file(path) {
                Err(e) if e.kind() != ErrorKind::NotFound => return Some(os_error(&e, Some(path))),
                _ => {}
            }
        }
        for d in &made {
            if d.exists() {
                match fs::read_dir(d).map(|mut inside| inside.next().is_none()) {
                    Ok(true) => {
                        if let Err(e) = fs::remove_dir(d) {
                            return Some(os_error(&e, Some(d)));
                        }
                    }
                    Ok(false) => {}
                    Err(e) => return Some(os_error(&e, Some(d))),
                }
            }
        }
        git_on(root, &["reset", "-q", "--"], rels);
    }
    error
}

/// Push only when the commit just made is the one commit ahead of the upstream.
fn push_if_alone(w: &Writer, shelf: &str) {
    let root = w.root(shelf);
    let ahead = git(root, &["rev-list", "--count", "@{u}..HEAD"]);
    let count = py::strip(&ahead.stdout);
    if !ahead.ok {
        println!("jotjam: no upstream — not pushed");
    } else if count != "1" {
        println!("jotjam: {count} commits are ahead of the upstream — push them yourself after a look");
    } else {
        let pushed = git(root, &["push"]);
        if pushed.ok {
            println!("pushed");
        } else {
            println!("jotjam: push failed — {}", py::strip(&pushed.stderr));
        }
    }
}

/// Why the text must not be written (it looks like it holds a secret), else None; warns of an ambiguous link.
fn screened(w: &Writer, body: &str, shelf: &str, what: &str) -> Option<String> {
    if let Some((line, looks)) = secrets_in(body).first() {
        return Some(format!("{what} line {line} looks like {looks}: a secret never enters the library"));
    }
    let lib = w.lib();
    let mut links: Vec<&str> = Vec::new();
    for c in LINK.captures_iter(body) {
        let link = py::strip(c.get(1).map_or("", |m| m.as_str()));
        if !links.contains(&link) {
            links.push(link);
        }
    }
    for link in links {
        let means = lib.matches(link, Some(shelf));
        if means.len() > 1 {
            eprintln!(
                "jotjam: [[{link}]] means {} notes ({}) — link by shelf:path; `jotjam lint` will flag it",
                means.len(),
                means.iter().take(4).map(|m| m.ref_.as_str()).collect::<Vec<_>>().join(", ")
            );
        }
    }
    if let Some(loose) = unpinned(body) {
        eprintln!(
            "jotjam: {what}: {loose} — a line number moves with the code: point by Class#method at origin/<branch> and the commit \
             read, a config file by its key (library/librarian.md § Writing)"
        );
    }
    None
}

/// What makes the code line cites (Foo.java:42) of a text a pointer that will move, else None: a cite with no
/// symbol on its line, or cites in a text that names no commit.
fn unpinned(text: &str) -> Option<String> {
    let cites: Vec<(&str, Vec<&str>)> = py::splitlines(text)
        .into_iter()
        .filter(|line| CODE_CITE.is_match(line))
        .map(|line| (line, CODE_CITE.find_iter(line).map(|m| m.as_str()).collect()))
        .collect();
    let first = cites.first()?.1[0];
    let bare: Vec<&str> = cites
        .iter()
        .filter(|(line, _)| !SYMBOL.is_match(&CODE_CITE.replace_all(line, "")).unwrap_or(false))
        .flat_map(|(_, found)| found.iter().copied())
        .collect();
    let commit = COMMIT.is_match(text).unwrap_or(false);
    if bare.is_empty() && commit {
        return None;
    }
    let (n, s) = (bare.len(), if bare.len() == 1 { "" } else { "s" });
    let what = match bare.first() {
        Some(example) => format!("{n} code line cite{s} ({example}) with no symbol beside it"),
        None => format!("code line cites ({first})"),
    };
    let no_commit = match (commit, bare.is_empty()) {
        (true, _) => "",
        (false, true) => " in a text that names no commit",
        (false, false) => ", in a text that names no commit",
    };
    Some(format!("{what}{no_commit}"))
}

/// (shelf, the item) for one `jotjam add`, or (why it cannot be written, the exit code).
fn add_item(w: &Writer, name: &str, text: &str, what: &str) -> Result<(String, Item), (String, i32)> {
    let (meta, text) = split_header(&clean(text).replace(DEFUSED, "[["));
    let body = unforged(py::strip(&text));
    if body.is_empty() {
        let at = if what == "the text" { "on stdin".to_string() } else { format!("in {what}") };
        return Err((format!("jotjam add: no text {at}"), 64));
    }
    let Some(Target { shelf, note, path }) = target_of(w, name) else {
        return Err((format!("{name} names no single note, nor a free shelf:path: name one by shelf:path"), 64));
    };
    if let (Some(_), Some(note)) = (&meta, &note) {
        return Err((format!("{what}: a frontmatter block starts a new note only; {}'s header is the owner's", note.ref_), 64));
    }
    let keys = header_keys();
    let mut odd: Vec<&str> = meta.iter().flat_map(|m| m.0.iter().map(|(k, _)| k.as_str())).filter(|k| !keys.contains(k)).collect();
    if !odd.is_empty() {
        odd.sort();
        odd.dedup();
        return Err((format!("{what}: a new note's header takes {} only, not {}", keys.join(", "), odd.join(", ")), 64));
    }
    let values: Vec<String> = meta.iter().flat_map(|m| m.0.iter().map(|(_, v)| v.text())).collect();
    let why = own_repo(w, &shelf)
        .or_else(|| screened(w, &format!("{body}\n{}", values.join("\n")), &shelf, what))
        .or_else(|| unexplained(w, &shelf, &path, note.as_deref(), &body, meta.as_ref(), what));
    if let Some(why) = why {
        return Err((why, 1));
    }
    let header = if note.is_some() { None } else { Some(header_of(meta.as_ref(), &path)) };
    Ok((shelf, Item { note, path, body, header }))
}

/// Why new text may not be written because a reader could not tell what its codes are, else None. A glossary is
/// where codes are defined; a new note is about the codes its own header names (in its title, aliases, codes).
/// A frontmatter block opening the text is read as that header, never scanned as text.
fn unexplained(w: &Writer, shelf: &str, path: &Path, note: Option<&Note>, body: &str, meta: Option<&Meta>, what: &str) -> Option<String> {
    let rel = rel_of(w.root(shelf), path);
    if stem_of(path) == "glossary" || note.is_some_and(is_reference) {
        return None;
    }
    let (header, body) = split_header(body);
    let filled = |m: &&Meta| !m.0.is_empty();
    let named: Vec<String> = match meta.filter(filled).or(header.as_ref().filter(filled)) {
        Some(m) => ["title", "aliases", "codes"].iter().flat_map(|key| m.list(key)).collect(),
        None => Vec::new(),
    };
    let own: Vec<String> = named.iter().map(|v| phrase(v)).chain(named.iter().flat_map(|v| codes_in(v)).map(|c| phrase(&c))).collect();
    let whole = format!("{}\n{body}", note.map_or("", |n| n.raw()));
    let codes: Vec<String> =
        undefined_codes(w.lib(), &body, shelf, &rel, Some(&whole)).into_iter().filter(|c| !own.contains(&phrase(c))).collect();
    if codes.is_empty() { None } else { Some(format!("{what}: {}", undefined_line(&codes))) }
}

/// Every `*.md` under a folder, as `sorted(Path(folder).rglob("*.md"))` finds them less those under a dot or
/// underscore name: no folder reached through a symlink.
fn drafts(base: &Path) -> Vec<PathBuf> {
    fn inside(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = fs::read_dir(dir) else { return };
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || name.starts_with('_') {
                continue;
            }
            if name.ends_with(".md") {
                out.push(e.path());
            }
            if e.file_type().is_ok_and(|kind| kind.is_dir()) {
                inside(&e.path(), out);
            }
        }
    }
    let mut out = Vec::new();
    inside(base, &mut out);
    let mut out: Vec<PathBuf> = out.iter().map(|f| tidy(f)).collect();
    out.sort();
    out
}

/// What Python calls the error of a file it could not read.
fn error_class(e: &std::io::Error) -> &'static str {
    match e.kind() {
        ErrorKind::NotFound => "FileNotFoundError",
        ErrorKind::PermissionDenied => "PermissionError",
        ErrorKind::IsADirectory => "IsADirectoryError",
        ErrorKind::NotADirectory => "NotADirectoryError",
        ErrorKind::Interrupted => "InterruptedError",
        ErrorKind::TimedOut => "TimeoutError",
        _ => "OSError",
    }
}

/// An agent's (or the owner's) knowledge, straight onto its shelf: stdin becomes one dated section of the note, or
/// a new note at a free shelf:path, which may open with its own frontmatter (title, aliases, codes, tags, sources,
/// owner, fix_in, ask). `--from DIR` does the same for every .md under DIR, at the same path under shelf[:folder],
/// in one commit. Append only: nothing already written is changed.
pub fn cmd_add(args: &[String]) -> Result<i32, Usage> {
    let (source, args) = option(args, "--source");
    let (folder, args) = option(&args, "--from");
    let source = py::squeeze(&clean(&source.unwrap_or_default()));
    let name = py::strip(&free_text(&args)?).to_string();
    if source.is_empty() || name.is_empty() || folder.as_deref() == Some("") {
        return Ok(fail(
            "usage: jotjam add <note | shelf:path> --source <run / peer / date>   (the text on stdin)\n       \
             jotjam add <shelf[:folder]> --from <dir> --source <run>   (every .md under dir, one commit)",
            64,
        ));
    }
    let w = Writer::new();
    let (shelf, items) = match folder {
        None => match add_item(&w, &name, &read_stdin(), "the text") {
            Ok((shelf, item)) => (shelf, vec![item]),
            Err((why, code)) => return Ok(fail(&why, code)),
        },
        Some(folder) => {
            let base = tidy(Path::new(&folder));
            let files: Vec<PathBuf> = drafts(&base).into_iter().filter(|f| !is_symlink(f) && f.is_file()).collect();
            if files.is_empty() {
                return Ok(fail(&format!("no .md files under {folder}"), 64));
            }
            let prefix = if name.ends_with(':') {
                name.clone()
            } else {
                format!("{}{}", name.trim_end_matches('/'), if name.contains(':') { "/" } else { ":" })
            };
            let (mut items, mut shelf): (Vec<Item>, String) = (Vec::new(), String::new());
            for f in &files {
                let inside = f.strip_prefix(&base).map(shown).unwrap_or_else(|_| shown(f));
                let rel = &inside[..inside.len() - 3];
                let text = match fs::read(f) {
                    Err(e) => return Ok(fail(&format!("nothing written — {}: {}", shown(f), error_class(&e)), 64)),
                    Ok(raw) => match String::from_utf8(raw) {
                        Err(_) => return Ok(fail(&format!("nothing written — {}: UnicodeDecodeError", shown(f)), 64)),
                        Ok(text) => text_mode(&text),
                    },
                };
                match add_item(&w, &format!("{prefix}{rel}"), &text, &shown(f)) {
                    Err((why, code)) => return Ok(fail(&format!("nothing written — {why}"), code)),
                    Ok((got, item)) => {
                        shelf = got;
                        items.push(item);
                    }
                }
            }
            if items.iter().enumerate().any(|(k, item)| items[..k].iter().any(|other| other.path == item.path)) {
                return Ok(fail("nothing written — two files name the same note", 1));
            }
            (shelf, items)
        }
    };
    let subject = if items.len() == 1 { stem_of(&items[0].path) } else { format!("{} notes", items.len()) };
    if let Some(error) = record(&w, &shelf, &items, &source, &subject) {
        return Ok(fail(&format!("not committed, nothing changed — {error}"), 1));
    }
    let root = w.root(&shelf);
    for item in &items {
        println!("committed {shelf}:{}", rel_of(root, &item.path));
    }
    push_if_alone(&w, &shelf);
    Ok(0)
}

pub fn cmd_accept(args: &[String]) -> i32 {
    let w = Writer::new();
    let Some((shelf, p)) = proposal(&w, args) else {
        return fail("usage: jotjam accept <shelf:id from jotjam inbox>", 64);
    };
    let (target_name, source, body) = read_proposal(&p);
    let source = if source.is_empty() { "a proposal".to_string() } else { source };
    let Some(Target { note, path, .. }) = target_of(&w, &target_name).filter(|t| t.shelf == shelf) else {
        return fail(&format!("{target_name} names no single note of {shelf}, nor a free path in it: fix the proposal"), 64);
    };
    if let Some(why) = own_repo(&w, &shelf).or_else(|| screened(&w, &body, &shelf, &args[0])) {
        return fail(&format!("{why} — reject it, or take the secret out of the proposal file first"), 1);
    }
    let rel = rel_of(w.root(&shelf), &path);
    println!("{shelf}:{} -> {shelf}:{rel}{} · from {source}\n\n{body}\n", stem_of(&p), if note.is_some() { "" } else { " (new note)" });
    let (meta, _) = split_header(&body);
    // the owner's call: accept it as it is, or reject and ask for the meanings first
    if let Some(unclear) = unexplained(&w, &shelf, &path, note.as_deref(), &body, meta.as_ref(), "warning") {
        println!("jotjam: {unclear}\n");
    }
    if !by_user() {
        return 1;
    }
    let header = if note.is_some() { None } else { Some(header_of(None, &path)) };
    let subject = stem_of(&path);
    if let Some(error) = record(&w, &shelf, &[Item { note, path, body, header }], &source, &subject) {
        return fail(&format!("not committed, nothing changed — {error}"), 1);
    }
    if let Err(e) = fs::remove_file(&p) {
        die(&os_error(&e, Some(&p)));
    }
    println!("committed {shelf}:{rel}");
    push_if_alone(&w, &shelf);
    0
}

pub fn cmd_reject(args: &[String]) -> i32 {
    let w = Writer::new();
    let Some((_, p)) = proposal(&w, args) else {
        return fail("usage: jotjam reject <shelf:id from jotjam inbox>", 64);
    };
    let (note, source, body) = read_proposal(&p);
    println!("drop {} -> {note} · from {source}\n\n{}\n", args[0], first_line(&body, 200));
    if !by_user() {
        return 1;
    }
    if let Err(e) = fs::remove_file(&p) {
        die(&os_error(&e, Some(&p)));
    }
    0
}
