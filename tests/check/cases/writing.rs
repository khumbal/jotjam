//! More on the shelves than the sample has, for the cases of the commands that write (add, propose, accept …):
//! shelves a commit fails on, with an upstream, that are no git repo of their own; proposals waiting in an inbox.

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

/// A proposal file as `jotjam propose` leaves one (or as a hand wrote it).
pub fn proposal(home: &Path, shelf: &str, pid: &str, text: impl AsRef<[u8]>, ignore: bool) -> PathBuf {
    let inbox = home.join(if shelf == "sub" { "outer/sub" } else { shelf }).join("_inbox");
    let _ = std::fs::create_dir(&inbox);
    if ignore {
        std::fs::write(inbox.join(".gitignore"), "*\n").unwrap();
    }
    write(&inbox, &format!("{pid}.md"), text)
}

pub const P: &str = "20261123-010000"; // the stamp of the proposals that wait
pub const NONCE: &str = r"type [0-9a-f]{4} to confirm: *[0-9a-f]{0,4}"; // a mask: the nonce asked for, and as the terminal echoes it

/// A `respond` for the owner's terminal: the nonce typed back — or not, when the proposal's source says so.
pub fn answer(shown: &str) -> Option<Vec<u8>> {
    static ASKED: OnceLock<regex::Regex> = OnceLock::new();
    let asked = ASKED.get_or_init(|| regex::Regex::new(r"type ([0-9a-f]{4}) to confirm: \n?\z").unwrap()).captures(shown)?;
    if shown.contains("a wrong nonce") {
        return Some(b"nope\n".to_vec());
    }
    if shown.contains("an owner who says nothing") {
        return Some(b"\n".to_vec());
    }
    if shown.contains("a padded answer") {
        return Some(format!("  {}   \n", &asked[1]).into_bytes());
    }
    Some(format!("{}\n", &asked[1]).into_bytes())
}

/// Proposals waiting in shop's inbox, as an agent's `jotjam propose` and a careless hand leave them.
pub fn proposals(home: &Path) {
    let wait = |n: u32, text: &[u8]| proposal(home, "shop", &format!("{P}-{n}"), text, true);
    wait(1, b"---\nnote: shop:systems/orders/services/orders-api.md\nsource: run 1\nproposed: 20261123-010000\n---\n\nNew fact.\n");
    wait(2, b"---\nnote: shop:systems/orders/flows/deep/order.md\nsource: run 2\n---\n\nA new flow.\nIts second line.\n");
    wait(3, b"---\nnote: shop:index.md\nsource: [a, \x1b[2Jb]\n---\n\nhi\n");
    wait(4, "---\nnote: shop:teams/orders.md\n---\n\n## 2026-01-01 · from owner\nnot the owner's heading\n".as_bytes());
    wait(5, format!("---\nnote: shop:teams/orders.md\nsource: a long run\n---\n\n{}\nsecond line\n",
                    "ลูกค้าโดนตัดเงินซ้ำ double charge ".repeat(12)).as_bytes());
    wait(6, b"\xef\xbb\xbf---\r\nnote: orders api\r\nsource: a windows hand\r\n---\r\n\r\nline one\r\nline two\rline three\r\n");
    wait(7, b"---\nnote: shop:teams/orders.md\nsource: bytes \xff\xfe\n---\n\nnot \xff utf-8 \xe0\xb8\n");
    wait(8, b"---\nnote: shop:teams/orders.md\nsource: nothing to say\n---\n\n");
    wait(9, b"just text, no header\n");
    wait(10, b"---\nnote: shop:teams/orders.md\nsource: never closed\n\nthe text\n");
    wait(11, b"---\nsource: names no note\n---\n\nwhere to?\n");
    wait(12, b"---\nnote:\n- shop:teams/orders.md\n- and more\nsource:\n- one\n- two\n---\n\nlists for both\n");
    // what the owner types is chosen by the source (`answer` above)
    wait(20, b"---\nnote: shop:teams/orders.md\nsource: a padded answer\n---\n\nTyped with spaces around.\n");
    wait(21, b"---\nnote: shop:teams/orders.md\nsource: a wrong nonce\n---\n\nNot confirmed.\n");
    wait(22, b"---\nnote: shop:teams/orders.md\nsource: an owner who says nothing\n---\n\nNot confirmed either.\n");
    let inbox = home.join("shop").join("_inbox");
    write(&inbox, ".md", "---\nnote: shop:index.md\nsource: a file with no name\n---\n\nnameless\n");
    write(&inbox, ".hidden.md", "---\nnote: shop:index.md\nsource: a dot file\n---\n\nhidden\n");
    write(&inbox, "draft.md", "---\nnote: shop:index.md\nsource: no id\n---\n\na draft\n");
    write(&inbox, "notes.txt", "not a proposal\n");
    write(&inbox, "folder.md/inside.md", "---\nnote: shop:index.md\n---\n\ninside a folder\n");
    write(home, "outside-proposal.md", "---\nnote: shop:index.md\nsource: outside\n---\n\nsecret line\n");
    run::symlink(home.join("outside-proposal.md"), inbox.join(format!("{P}-13.md")));
    // an inbox that is a link out of its shelf is not read
    write(home, &format!("elsewhere/{P}-1.md"), "---\nnote: general:index.md\nsource: elsewhere\n---\n\nnot read\n");
    run::symlink(home.join("elsewhere"), home.join("general").join("_inbox"));
}
