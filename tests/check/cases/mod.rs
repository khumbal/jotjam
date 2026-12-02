//! Each command's cases, a module a command (`<command>.rs`), and what they are made of.
//!
//! ```text
//! pub fn cases(sample: &Sample) -> Vec<Case> {
//!     vec![
//!         Case::new(argv!["show", "orders api"]),                  // the words after `jotjam`
//!         Case::new(argv!["add", "shop:x", "--source", "run 1"]).stdin("the text on stdin\n"),
//!         Case::steps(vec![argv!["find", "zzz"], argv!["dict", "--gaps"]]),   // several commands, one after another
//!                                                         // on the same index: every exit code and all they print
//!         Case::steps(…).stdins(vec!["", "{…}"]),           // … each with its own stdin
//!         Case::new(argv!["dict", "--gaps"]).env([("JOTJAM_STALE_DAYS", "30")])     // more environment for this case
//!             .cache([("gaps.tsv", "2026-01-01\t0\tzzz\n")]),  // files beside its index: a case with a cache (even
//!                                                         // empty) runs as `isolated` says
//!         Case::new(argv!["tree", "--format", "html"]).written("pages/*.html"),  // and the files it writes in the
//!                                                         // cache, by a pattern: it runs on a cache of its own (the
//!                                                         // cases run together), and those files' names and texts
//!                                                         // are compared too
//!     ]
//! }
//! ```
//! `argv![…]` takes words, and `..words` for the words of a list, as Python's `*words`. What else a module says of
//! its cases is in `Module`.

use crate::py::Obj;
use crate::run::{Dict, Respond};
use crate::sample::Sample;
use std::path::Path;

pub mod writing;

pub mod accept;
pub mod add;
pub mod atlas;
pub mod context;
pub mod dict;
pub mod eval;
pub mod find;
pub mod inbox;
pub mod index;
pub mod init;
pub mod links;
pub mod lint;
pub mod map;
pub mod mcp;
pub mod new;
pub mod propose;
pub mod recall;
pub mod recent;
pub mod reject;
pub mod related;
pub mod shelves;
pub mod show;
pub mod terms;
pub mod tree;

/// Every command with cases, by its name.
pub fn all() -> Vec<(&'static str, Module)> {
    vec![
        ("accept", accept::module()),
        ("add", add::module()),
        ("atlas", atlas::module()),
        ("context", context::module()),
        ("dict", dict::module()),
        ("eval", eval::module()),
        ("find", find::module()),
        ("inbox", inbox::module()),
        ("index", index::module()),
        ("init", init::module()),
        ("links", links::module()),
        ("lint", lint::module()),
        ("map", map::module()),
        ("mcp", mcp::module()),
        ("new", new::module()),
        ("propose", propose::module()),
        ("recall", recall::module()),
        ("recent", recent::module()),
        ("reject", reject::module()),
        ("related", related::module()),
        ("shelves", shelves::module()),
        ("show", show::module()),
        ("terms", terms::module()),
        ("tree", tree::module()),
    ]
}

/// The notes a module brings, a shelf's at a time: (path, its bytes).
pub type Notes = Vec<(&'static str, Vec<(String, Vec<u8>)>)>;

/// What a command's cases are, and how they run.
pub struct Module {
    pub cases: fn(&Sample) -> Vec<Case>,
    /// each case runs on its own copy of the shelves (a command that writes); what it left on the shelves (files,
    /// commits) is compared too
    pub isolated: bool,
    /// each case runs in a terminal (a command only the owner may run); what the terminal shows is compared,
    /// stdout and stderr together
    pub tty: bool,
    /// more environment for every case
    pub env: Dict,
    /// what in the output is no part of the answer (a time taken)
    pub mask: Option<&'static str>,
    /// more notes for these cases only (text, or bytes for a file that is not UTF-8), committed on the shelves each
    /// of them gets its copy of: it takes `isolated`
    pub notes: Option<fn() -> Notes>,
    /// with `isolated`: makes a copy ready before its case runs (home/shop, home/general, home/cache), with the case's
    /// words too: to put more on the shelves than the sample has (a proposal waiting, a hook that fails) and more
    /// shelves in `<home>/registry` (one with an upstream): that registry and every shelf it names are what is
    /// compared after. `<home>` in a case's words is the copy's folder
    pub setup: Option<fn(&Path, &[String])>,
    /// with `isolated`: what else a case left that is compared (a file beside the index)
    pub left: Option<fn(&Path) -> Obj>,
    /// with `tty`: called with what the terminal has shown since its last answer; what it returns (bytes) is typed,
    /// so a case can read the nonce it is asked for and type it back
    pub respond: Option<Respond>,
}

impl Module {
    pub fn new(cases: fn(&Sample) -> Vec<Case>) -> Module {
        Module { cases, isolated: false, tty: false, env: Dict::new(), mask: None, notes: None, setup: None, left: None, respond: None }
    }
}

/// A case's commands: one, or several to run one after another.
#[derive(Clone, Debug)]
pub enum Argv {
    One(Vec<String>),
    Steps(Vec<Vec<String>>),
}

impl Argv {
    pub fn steps(&self) -> Vec<&Vec<String>> {
        match self {
            Argv::One(words) => vec![words],
            Argv::Steps(steps) => steps.iter().collect(),
        }
    }
}

/// What a case types on stdin: one text, or one for each of its commands.
#[derive(Clone, Debug)]
pub enum Stdin {
    One(String),
    Each(Vec<String>),
}

/// One case: its commands, what they read on stdin, more environment and files beside the index of their own, the
/// files it writes in the cache that are compared, and whether it needs a folder where two names differing only in
/// case are two files.
#[derive(Clone, Debug)]
pub struct Case {
    pub argv: Argv,
    pub stdin: Stdin,
    pub env: Option<Dict>,
    pub cache: Option<Dict>,
    pub written: Option<&'static str>,
    pub case_sensitive: bool,
}

impl Case {
    pub fn new(argv: Vec<String>) -> Case {
        Case { argv: Argv::One(argv), stdin: Stdin::One(String::new()), env: None, cache: None, written: None, case_sensitive: false }
    }
    /// Runs only where the temporary folder keeps `a` and `A` apart (not macOS's by default); elsewhere it is skipped
    /// and its record kept.
    pub fn case_sensitive(mut self) -> Case {
        self.case_sensitive = true;
        self
    }
    pub fn steps(argvs: Vec<Vec<String>>) -> Case {
        Case { argv: Argv::Steps(argvs), ..Case::new(vec![]) }
    }
    pub fn stdin(mut self, text: impl Into<String>) -> Case {
        self.stdin = Stdin::One(text.into());
        self
    }
    pub fn stdins<S: Into<String>>(mut self, texts: impl IntoIterator<Item = S>) -> Case {
        self.stdin = Stdin::Each(texts.into_iter().map(Into::into).collect());
        self
    }
    pub fn env<K: AsRef<str>, V: AsRef<str>>(mut self, pairs: impl IntoIterator<Item = (K, V)>) -> Case {
        self.env = Some(Dict::of(pairs));
        self
    }
    pub fn cache<K: AsRef<str>, V: AsRef<str>>(mut self, files: impl IntoIterator<Item = (K, V)>) -> Case {
        self.cache = Some(Dict::of(files));
        self
    }
    pub fn written(mut self, pattern: &'static str) -> Case {
        self.written = Some(pattern);
        self
    }
}

/// What `argv!` takes: a word, or `..words`.
pub trait Spread {
    fn spread(self, into: &mut Vec<String>);
}

impl Spread for &str {
    fn spread(self, into: &mut Vec<String>) {
        into.push(self.to_string());
    }
}
impl Spread for &&str {
    fn spread(self, into: &mut Vec<String>) {
        into.push(self.to_string());
    }
}
impl Spread for String {
    fn spread(self, into: &mut Vec<String>) {
        into.push(self);
    }
}
impl Spread for &String {
    fn spread(self, into: &mut Vec<String>) {
        into.push(self.clone());
    }
}
impl<I> Spread for std::ops::RangeTo<I>
where
    I: IntoIterator,
    I::Item: AsRef<str>,
{
    fn spread(self, into: &mut Vec<String>) {
        into.extend(self.end.into_iter().map(|w| w.as_ref().to_string()));
    }
}

/// The words of a command: `argv!["atlas", "--in", s, ..how]` is Python's `["atlas", "--in", s, *how]`.
#[macro_export]
macro_rules! argv {
    ($($word:expr),* $(,)?) => {{
        #[allow(unused_mut)]
        let mut words: Vec<String> = Vec::new();
        $( $crate::cases::Spread::spread($word, &mut words); )*
        words
    }};
}

/// Python's `list[start::step]`.
pub fn every<T: Clone>(list: &[T], start: usize, step: usize) -> Vec<T> {
    list.iter().skip(start).step_by(step).cloned().collect()
}
