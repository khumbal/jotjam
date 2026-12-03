//! More on the shelves than the sample has, for the cases of the commands that write (add, new, init …):
//! shelves a commit fails on, with an upstream, that are no git repo of their own.

use crate::run::{self, Dict};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The same name on every commit, whatever the machine's git knows of its user.
pub fn env() -> Dict {
    Dict::of([
        ("GIT_AUTHOR_NAME", "parity"),
        ("GIT_AUTHOR_EMAIL", "parity@jotjam"),
        ("GIT_COMMITTER_NAME", "parity"),
        ("GIT_COMMITTER_EMAIL", "parity@jotjam"),
    ])
}

pub fn git(root: impl AsRef<Path>, args: &[&str]) {
    run::git(root, args, &run::environ().with(env().0).with([("GIT_CONFIG_GLOBAL", "/dev/null"), ("GIT_CONFIG_NOSYSTEM", "1")]));
}

pub fn write(root: impl AsRef<Path>, rel: &str, text: impl AsRef<[u8]>) -> PathBuf {
    run::write(root, rel, text)
}

fn repo(root: &str, notes: &[(&str, &str)]) {
    for (rel, text) in notes {
        write(root, rel, text);
    }
    git(root, &["init", "-q", "--template="]); // no sample hooks: fewer files to copy for each case
    git(root, &["add", "-A"]);
    git(root, &["commit", "-qm", "sample"]);
}

/// The extra shelves, made once: a case's copy of them costs no git command.
fn templates() -> &'static str {
    static MADE: OnceLock<String> = OnceLock::new();
    MADE.get_or_init(|| {
        let at = run::mkdtemp("jotjam-parity-shelves-").to_string_lossy().into_owned();
        // a commit hook that says no: nothing may be left of a write
        repo(&format!("{at}/hooked"), &[("index.md", "---\ntitle: hooked shelf\ntags: [moc]\n---\n\n- [[hooked note]]\n"),
                                        ("notes/hooked-note.md", "---\ntitle: hooked note\n---\n\nKept as it is.\r\nA line with CRLF.\r\n")]);
        let hook = write(format!("{at}/hooked"), ".git/hooks/pre-commit", "#!/bin/sh\necho 'the hook says no' >&2\nexit 1\n");
        std::fs::set_permissions(hook, std::fs::Permissions::from_mode(0o755)).unwrap();
        // an upstream to push to; a shelf already a commit ahead of it; an upstream that refuses a push
        repo(&format!("{at}/seed"), &[("index.md", "---\ntitle: pushed shelf\ntags: [moc]\n---\n\n- [[pushed note]]\n"),
                                      ("notes/pushed-note.md", "---\ntitle: pushed note\n---\n\nGoes upstream.\n"),
                                      ("notes/twin.md", "---\ntitle: twin\naliases: [pushed note]\n---\n\nThe same name twice.\n"),
                                      ("notes/labels.md", "---\ntitle: labels\n---\n\n- R12: the twelfth rule\n")]);
        git(&at, &["clone", "-q", "--template=", "--bare", &format!("{at}/seed"), &format!("{at}/up.git")]);
        git(&at, &["clone", "-q", "--template=", &format!("{at}/up.git"), &format!("{at}/up")]);
        git(&at, &["clone", "-q", "--template=", &format!("{at}/up.git"), &format!("{at}/ahead")]);
        write(format!("{at}/ahead"), "notes/kept-back.md", "---\ntitle: kept back\n---\n\nNot pushed yet.\n");
        git(format!("{at}/ahead"), &["add", "-A"]);
        git(format!("{at}/ahead"), &["commit", "-qm", "kept back"]);
        git(&at, &["clone", "-q", "--template=", &format!("{at}/up"), &format!("{at}/refuse")]);
        std::fs::remove_dir_all(format!("{at}/seed")).unwrap();
        git(format!("{at}/up"), &["worktree", "add", "-q", &format!("{at}/tree")]); // a shelf that is a worktree of another's repo
        // a folder that is no git repo, and a folder inside another's repo
        write(format!("{at}/plain"), "index.md", "---\ntitle: plain shelf\n---\n\nNo git here.\n");
        repo(&format!("{at}/outer"), &[("sub/index.md", "---\ntitle: sub shelf\n---\n\nInside another repo.\n")]);
        at
    })
}

const MORE: [&str; 7] = ["hooked", "up", "ahead", "refuse", "tree", "plain", "sub"];

/// Whether a case speaks of the extra shelves (or says one of `words`): only then are they worth their copy.
pub fn wanted(argv: &[String], words: &[&str]) -> bool {
    let said = argv.join(" ");
    MORE.iter().any(|name| said.contains(&format!("{name}:"))) || words.iter().any(|w| said.contains(w))
}

/// Seven more shelves in a case's copy: hooked, up, ahead, refuse, tree, plain, sub.
pub fn shelves(home: &Path) {
    let at = templates();
    for name in ["hooked", "up.git", "up", "ahead", "refuse", "tree", "plain", "outer"] {
        run::copytree(format!("{at}/{name}"), home.join(name));
    }
    let h = home.to_string_lossy();
    for file in ["up/.git/config", "ahead/.git/config", "refuse/.git/config", "tree/.git", "up/.git/worktrees/tree/gitdir"] {
        let path = home.join(file);
        std::fs::write(&path, run::read_text(&path).replace(at, &h)).unwrap();
    }
    let mut registry = std::fs::read_to_string(home.join("registry")).unwrap();
    for name in ["hooked", "up", "ahead", "refuse", "tree", "plain"] {
        registry += &format!("{name} = {h}/{name}\n");
    }
    registry += &format!("sub = {h}/outer/sub\n");
    std::fs::write(home.join("registry"), registry).unwrap();
}
