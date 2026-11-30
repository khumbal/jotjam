//! Finding fast, weaving related notes: the index, related notes, maps, the atlas, the tree, recent.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use indexmap::IndexMap;
use serde_json::{json, Map, Value};

use crate::fixture::*;

/// The JSON a page carries in its `<script id="data">`.
fn page_data(page: &str) -> Value {
    let found = regex::Regex::new(r#"(?s)id="data">(.*?)</script>"#).unwrap().captures(page).expect("no data in the page");
    parse(&found[1])
}

#[test]
fn test_a_rare_word_outranks_a_common_one_and_word_forms_meet() {
    let t = T::new();
    for i in 0..6 {
        note(&t.general, &format!("filler/f{i}.md"), &format!("---\ntitle: filler {i}\n---\n\nthe order went through\n"));
    }
    note(&t.general, "retry.md", "---\ntitle: retry policy\n---\n\nAn order retries three times.\n");
    assert_eq!(refs(&t.out(&["find", "order", "retrying"]))[0], "general:retry.md");
    note(&t.general, "thai.md", "---\ntitle: หมายเหตุ\n---\n\nคำสั่งซื้อที่เข้ามาหลังตัดรอบจะได้ราคาวันถัดไป\n");
    assert!(refs(&t.out(&["find", "ตัดรอบ"])).contains(&"general:thai.md".to_string()));
    assert!(!refs(&t.out(&["find", "รอบเดือน"])).contains(&"general:thai.md".to_string()));
}

#[test]
fn test_the_index_reads_only_what_changed_and_never_trusts_itself_over_a_file() {
    let t = T::new();
    t.settle();
    t.run(&["find", "cutoff"]);
    assert!(t.base.join("cache").join("index.sqlite").exists());
    // a file whose time, size and inode did not move is not read again. To see that from outside, one's text
    // is changed underneath with all three kept: were it read, the new word would be found
    let side = t.personal.join("projects/side-tool.md");
    let was = fs::metadata(&side).unwrap();
    {
        use std::io::Write;
        let mut f = fs::OpenOptions::new().read(true).write(true).open(&side).unwrap();
        let text = fs::read(&side).unwrap();
        let changed = String::from_utf8(text).unwrap().replace("cutoff", "zzmark");
        f.write_all(changed.as_bytes()).unwrap();
    }
    utime_ns(&side, (was.atime(), was.atime_nsec()), (was.mtime(), was.mtime_nsec()));
    let now = fs::metadata(&side).unwrap();
    let ns = |m: &fs::Metadata| m.mtime() as i128 * 1_000_000_000 + m.mtime_nsec() as i128;
    assert_eq!((ns(&now), now.size(), now.ino()), (ns(&was), was.size(), was.ino()));
    assert_eq!(refs(&t.out(&["find", "cutoff"]))[0], "general:concepts/order-cutoff.md");
    assert_eq!(t.code(&["find", "zzmark"]), 2); // nothing changed: no note is read again
    note(&t.general, "concepts/order-cutoff.md", "---\ntitle: order cutoff\n---\n\nnow 16:45 pricing\n");
    let (_, out) = t.run(&["find", "pricing"]);
    assert_eq!(refs(&out), ["general:concepts/order-cutoff.md"]);
    assert_eq!(t.code(&["find", "zzmark"]), 2); // only the note that changed
    assert!(refs(&t.out(&["find", "cutoff"])).contains(&"personal:projects/side-tool.md".to_string()));
    fs::remove_file(t.general.join("concepts/order-cutoff.md")).unwrap();
    assert!(!t.out(&["find", "cutoff"]).contains("general:concepts/order-cutoff.md"));
    fs::write(t.base.join("cache").join("index.sqlite"), b"not a database".repeat(100)).unwrap();
    for f in glob_start(&t.base.join("cache"), "index.sqlite-") {
        fs::remove_file(f).unwrap();
    }
    assert_eq!(t.code(&["find", "orders_api"]), 0);
    assert!(t.err().contains("could not be read"), "{}", t.err());
    for f in glob_start(&t.base.join("cache"), "index.sqlite") {
        fs::remove_file(f).unwrap();
    }
    t.jj(&["find", "cutoff"]).env(&[("JOTJAM_CACHE", "off")]).go();
    assert_eq!(glob_start(&t.base.join("cache"), "index.sqlite"), Vec::<PathBuf>::new());
}

#[test]
fn test_an_index_another_jotjam_is_writing_is_waited_for_never_removed() {
    let t = T::alone(); // it measures how long a jotjam waited: no other test takes the machine meanwhile
    t.run(&["find", "cutoff"]);
    let index = t.base.join("cache").join("index.sqlite");

    // Another program holding the whole index: no other connection reads or writes it meanwhile.
    let hold = || {
        let holder = rusqlite::Connection::open(&index).unwrap();
        holder.query_row("pragma locking_mode = exclusive", [], |_| Ok(())).unwrap();
        holder.execute_batch("begin exclusive").unwrap();
        holder
    };

    // held past SQLite's own wait (2 s), then let go: the jotjam tried again rather than give up or start anew
    let holder = hold();
    let free = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(3));
        drop(holder);
    });
    let started = Instant::now();
    let (code, out) = t.run(&["find", "cutoff"]);
    let waited = started.elapsed();
    free.join().unwrap();
    assert_eq!(code, 0, "{}", t.err());
    assert!(waited > Duration::from_secs(2), "{waited:?}");
    assert_eq!(refs(&out)[0], "general:concepts/order-cutoff.md");
    assert!(!t.err().contains("could not be read")); // waited, not rebuilt
    assert!(index.exists());
    // held for good: the jotjam says busy when its wait is over ($JOTJAM_INDEX_WAIT seconds, 30 unless said), and
    // the index is still there for the program that holds it
    let holder = hold();
    let code = t.jj(&["find", "cutoff"]).env(&[("JOTJAM_INDEX_WAIT", "1")]).go().0;
    drop(holder);
    assert_eq!(code, 75);
    assert!(t.err().contains("busy"), "{}", t.err());
    assert!(!t.err().contains("could not be read"));
    assert!(index.exists()); // still there for the jotjam that holds it
    assert_eq!(t.code(&["find", "cutoff"]), 0);
}

#[test]
fn test_a_reader_reads_the_index_while_another_jotjam_syncs_it() {
    let t = T::new();
    t.run(&["find", "cutoff"]);
    let index = t.base.join("cache").join("index.sqlite");
    // another jotjam mid-sync: it holds the sync lock file and the database's write lock
    let (code, out) = {
        use std::os::unix::io::AsRawFd;
        let lock = fs::OpenOptions::new().append(true).create(true).open(format!("{}.lock", ps(&index))).unwrap();
        let rc = unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
        assert_eq!(rc, 0, "{}", std::io::Error::last_os_error());
        let writer = rusqlite::Connection::open(&index).unwrap();
        writer.execute_batch("begin immediate").unwrap();
        let ran = t.run(&["find", "cutoff"]);
        writer.execute_batch("rollback").unwrap();
        drop(writer);
        drop(lock);
        ran
    };
    assert_eq!(code, 0);
    assert!(refs(&out).contains(&"general:concepts/order-cutoff.md".to_string()));
    assert!(t.err().contains("another jotjam is updating the index"), "{}", t.err()); // it read as it is
    assert!(!t.err().contains("could not be read"));
}

#[test]
fn test_a_git_shelf_is_followed_by_its_commits_and_its_status() {
    let t = T::new();
    t.git(&t.work, &["init", "-q"]);
    t.git(&t.work, &["add", "-A"]);
    t.git(&t.work, &["commit", "-q", "-m", "init"]);
    assert!(refs(&t.out(&["find", "orders_api"])).contains(&"work:index.md".to_string()));
    note(&t.work, "late.md", "---\ntitle: late\n---\n\nzebracorn\n"); // untracked: git status
    assert_eq!(refs(&t.out(&["find", "zebracorn"])), ["work:late.md"]);
    t.git(&t.work, &["add", "late.md"]);
    t.git(&t.work, &["commit", "-q", "-m", "late"]); // committed: git diff
    note(&t.work, "late.md", "---\ntitle: late\n---\n\nunicornzebra\n");
    assert_eq!(refs(&t.out(&["find", "unicornzebra"])), ["work:late.md"]);
    t.git(&t.work, &["checkout", "--", "late.md"]); // back as committed
    assert_eq!(refs(&t.out(&["find", "zebracorn"])), ["work:late.md"]);
    assert_eq!(t.code(&["find", "unicornzebra"]), 2);
    t.git(&t.work, &["rm", "-q", "late.md"]);
    t.git(&t.work, &["commit", "-q", "-m", "gone"]);
    assert_eq!(t.code(&["find", "zebracorn"]), 2);
    let (code, out) = t.run(&["index"]);
    assert_eq!(code, 0);
    assert!(out.contains("notes on 3 shelves"), "{out}");
}

#[test]
fn test_related_says_why_each_note_belongs() {
    let t = T::new();
    note(
        &t.work,
        "cases/bug-12.md",
        "---\ntitle: bug 12\nsources: [orders-api CutoffService.java:88]\n---\n\nLate orders priced wrong. See [[orders api]].\n",
    );
    note(
        &t.work,
        "systems/orders/services/orders-api.md",
        "---\ntitle: orders api\naliases: [orders_api]\nsources: [orders-api CutoffService.java:40]\n---\n\n\
         Applies [[general:order cutoff]].\n",
    );
    note(&t.general, "concepts/old-cutoff.md", "---\ntitle: old cutoff\nsuperseded_by: \"[[order cutoff]]\"\n---\n\nwas 16:00\n");
    let (code, out) = t.run(&["related", "orders api"]);
    assert_eq!(code, 0);
    let why: HashMap<String, String> = splitlines(&out)
        .iter()
        .map(|l| {
            let cells: Vec<&str> = l.split('\t').collect();
            (cells[0].to_string(), cells[3].to_string())
        })
        .collect();
    assert!(why["general:concepts/order-cutoff.md"].contains("linked from it"));
    assert!(why["work:cases/bug-12.md"].contains("links to it"));
    assert!(why["work:cases/bug-12.md"].contains("also cites orders-api cutoffservice.java"));
    assert!(why["general:concepts/old-cutoff.md"].contains("via [[order cutoff]]"));
    let (_, out) = t.run(&["related", "old cutoff"]);
    assert!(splitlines(&out)[0].contains("replaces it"), "{out}");
    assert_eq!(t.code(&["related", "index"]), 2);
}

#[test]
fn test_a_map_puts_each_neighbour_on_the_branch_of_its_strongest_tie() {
    let t = T::new();
    note(
        &t.work,
        "cases/bug-12.md",
        "---\ntitle: bug 12\nsources: [orders-api CutoffService.java:88]\n---\n\nLate orders priced wrong. See [[orders api]].\n",
    );
    note(
        &t.work,
        "systems/orders/services/orders-api.md",
        "---\ntitle: orders api\naliases: [orders_api]\nowner: BE\nsources: [orders-api CutoffService.java:40]\
         \n---\n\nApplies [[general:order cutoff]].\n",
    );
    note(&t.general, "concepts/old-cutoff.md", "---\ntitle: old cutoff\nsuperseded_by: \"[[order cutoff]]\"\n---\n\nwas 16:00\n");
    let (code, out) = t.run(&["map", "--json", "orders api"]);
    assert_eq!(code, 0);
    let m = parse(&out);
    assert_eq!(m["center"]["route"], json!("owner: BE"));
    let branches = m["branches"].as_array().unwrap();
    let mut on: HashMap<String, (Value, Value)> = HashMap::new();
    for b in branches {
        for x in b["notes"].as_array().unwrap() {
            on.insert(x["ref"].as_str().unwrap().to_string(), (b["label"].clone(), x["why"].clone()));
        }
    }
    // bug 12 both links to it and cites the same file: a link is the stronger tie, the other is said beside it
    assert_eq!(on["work:cases/bug-12.md"].0, json!("links in"));
    assert!(json_in("also cites orders-api cutoffservice.java", &on["work:cases/bug-12.md"].1));
    assert_eq!(on["general:concepts/order-cutoff.md"].0, json!("links out"));
    assert_eq!(on["general:concepts/old-cutoff.md"].0, json!("through a shared neighbour"));
    let kinds: HashMap<String, Value> =
        branches.iter().map(|b| (b["label"].as_str().unwrap().to_string(), b["kind"].clone())).collect(); // the page reads them
    assert_eq!(
        (kinds["links in"].clone(), kinds["through a shared neighbour"].clone()),
        (json!("links to"), json!("via"))
    );
    let labels: Vec<String> = branches.iter().map(|b| b["label"].as_str().unwrap().to_string()).collect();
    let mut sorted = labels.clone();
    sorted.sort_by_key(|l| MAP_BRANCHES.iter().position(|b| b == l).unwrap_or_else(|| panic!("{l:?} is not in the list")));
    assert_eq!(labels, sorted);
    let (_, out) = t.run(&["map", "--json", "old cutoff"]);
    assert_eq!(parse(&out)["branches"][0]["label"], json!("replaces / replaced by"));
    assert_eq!(t.code(&["map", "index"]), 2); // nothing tied to it
    assert_eq!(t.code(&["map", "--format", "svg", "orders api"]), 64);
}

#[test]
fn test_a_map_as_mermaid_or_a_page_cannot_be_broken_by_a_title() {
    let t = T::new();
    let title = "cut \"off\" [x] (y) </script><b>z";
    note(&t.work, "cases/odd.md", &format!("---\ntitle: {title}\n---\n\nSee [[orders api]] and [[order cutoff]].\n"));
    let (_, out) = t.run(&["map", "--format", "mermaid", "work:cases/odd"]);
    let lines = splitlines(&out);
    assert_eq!(lines[..2], ["```mermaid", "mindmap"]);
    assert_eq!(lines[2], "  root((cut off x y /script b z))");
    let id = regex::Regex::new(r"^\s+(n\d+)\[").unwrap();
    let ids: Vec<String> = lines.iter().filter_map(|l| id.captures(l).map(|c| c[1].to_string())).collect();
    assert_eq!(ids.len(), ids.iter().collect::<HashSet<_>>().len()); // one id once in the whole map
    let (_, out) = t.run(&["map", "--format", "html", "work:cases/odd"]);
    let path = PathBuf::from(out.trim());
    assert_eq!(path.parent().unwrap(), t.base.join("cache").join("pages")); // the cache, not a shelf
    assert!(path.file_name().unwrap().to_str().unwrap().starts_with("map-work-cases-odd-"));
    let page = read(&path);
    assert!(!page.contains("</script><b>"));
    let data = page_data(&page);
    assert_eq!(data["work:cases/odd.md"]["center"]["title"], json!(title));
    assert!(json_in("work:systems/orders/services/orders-api.md", &data)); // a neighbour's own map, a step out
}

#[test]
fn test_the_atlas_counts_each_folders_weak_ways_in() {
    let t = T::new();
    note(&t.work, "cases/bad-date.md", "---\ntitle: bad date\nas_of: soon\n---\n\nSee [[orders api]].\n");
    note(&t.work, "ways-of-working/glossary.md", "---\ntitle: glossary\n---\n\n- ask = request\n");
    let (code, out) = t.run(&["atlas", "--in", "work", "--json"]);
    assert_eq!(code, 0);
    let rows: HashMap<String, Value> =
        parse(&out).as_array().unwrap().iter().map(|r| (r["folder"].as_str().unwrap().to_string(), r.clone())).collect();
    let count: HashMap<String, Value> = rows
        .iter()
        .map(|(f, r)| {
            let cells: Map<String, Value> = ATLAS_COLUMNS.iter().map(|k| (k.to_string(), r[*k]["count"].clone())).collect();
            (f.clone(), Value::Object(cells))
        })
        .collect();
    // linked to by work:index, owned, dated within the year, clean
    assert_eq!(count["work:systems/orders/services"], json!({"unlinked": 0, "stale": 0, "unrouted": 0, "problems": 0}));
    // no link either way, undated, no route; the glossary: undated, linked by nothing, but routes no problem
    assert_eq!(count["work:ways-of-working"], json!({"unlinked": 2, "stale": 2, "unrouted": 1, "problems": 0}));
    assert_eq!(rows["work:ways-of-working"]["unrouted"]["notes"], json!(["work:ways-of-working/teams-ask-kinds.md"]));
    assert_eq!(count["work:cases"]["problems"], json!(1)); // `as_of: soon` is no date
    assert_eq!(rows["work:"]["notes"], json!(1)); // the shelf's own index
    let (_, out) = t.run(&["atlas", "--in", "general", "--json"]);
    assert_eq!(parse(&out)[0]["unlinked"]["count"], json!(1)); // general:index; the cutoff is linked to
    assert_eq!(t.code(&["atlas", "--in", "nowhere"]), 64);
    let (_, out) = t.run(&["atlas", "--in", "work"]);
    assert_eq!(splitlines(&out)[0], "folder\tnotes\tno links\tstale or undated\tno owner\tlint problems");
    assert!(out.contains("work:ways-of-working\t2\t2 (100%)\t2 (100%)\t1 (50%)\t-"), "{out}");
    // one note weak four ways against two notes weak one way each: two weak notes outrank one
    note(&t.work, "s/all-weak.md", "---\ntitle: all weak\nas_of: soon\n---\n\nnothing\n");
    for name in ["one", "two"] {
        note(&t.work, &format!("t/{name}.md"), &format!("---\ntitle: t {name}\nowner: BE\n---\n\nSee [[orders api]].\n"));
    }
    let (_, out) = t.run(&["atlas", "--in", "work", "--format", "html"]);
    let page = read(&PathBuf::from(out.trim()));
    assert!(page.contains("older than 365 days")); // the legend says the number
    assert!(page.contains("a code nothing defines")); // and the kinds lint reports
    assert!(page.contains("<h1>Library health · work</h1>"));
    assert!(page.contains("aria-expanded=\"false\" data-show=\"1 folder with nothing to fix: show it\""));
    assert!(regex::Regex::new(r#"class="mute">\d+ notes in \d+ folders,"#).unwrap().is_match(&page)); // many: plural
    let span = 3 + ATLAS_COLUMNS.len(); // folder, notes, the columns, the room
    assert!(page.contains(&format!("<tr class=\"fold\"><td colspan=\"{span}\">")));
    assert_eq!(page.matches("<td class=\"fill\"></td></tr>").count(), page.matches("<tr><td title=").count());
    let data = page_data(&page);
    let folders: Vec<String> = data["rows"].as_array().unwrap().iter().map(|r| r["folder"].as_str().unwrap().to_string()).collect();
    assert_eq!(folders[..2], ["work:t", "work:ways-of-working"]); // the most weak notes first
    let at = |f: &str| folders.iter().position(|x| x == f).unwrap_or_else(|| panic!("{f} is not in the list"));
    assert!(at("work:t") < at("work:s"));
    assert_eq!(folders[folders.len() - 1], "work:systems/orders/services");
    assert_eq!(data["inside"][1], json!("work:ways-of-working/")); // a cell names its notes inside it
    assert_eq!(data["paths"]["work:cases/bad-date.md"], json!(as_uri(&t.work.join("cases/bad-date.md"))));
    assert!(page.contains("<tbody class=\"clean\" hidden><tr><td title=\"work:systems/orders/services\">"));
    let (_, out) = t.jj(&["atlas", "--in", "work", "--format", "html"]).env(&[("JOTJAM_CACHE", "off")]).go();
    assert!(out.starts_with("<!doctype html>")); // no cache: the page itself
}

#[test]
fn test_the_tree_shows_each_folder_with_its_notes_and_cuts_by_depth() {
    let t = T::new();
    note(&t.work, "systems/orders/index.md", "---\ntitle: orders\n---\n\nsee [[orders api]]\n");
    note(&t.work, "systems/orders/services/zeta.md", "---\ntitle: zeta\nas_of: 2026-10-01\n---\n\nz\n");
    note(&t.work, "systems/billing/a.md", "---\ntitle: <script>x</script> [[Boom]]\n---\n\nb\n");
    let (code, out) = t.run(&["tree", "--in", "work", "--json"]);
    assert_eq!(code, 0);
    let tree = parse(&out);
    let names = |v: &Value| -> Vec<Value> { v.as_array().unwrap().iter().map(|f| f["name"].clone()).collect() };
    let note_refs = |v: &Value| -> Vec<Value> { v.as_array().unwrap().iter().map(|n| n["ref"].clone()).collect() };
    assert_eq!((tree["name"].clone(), tree["total"].clone()), (json!("work"), json!(6)));
    assert_eq!(note_refs(&tree["notes"]), [json!("work:index.md")]);
    assert_eq!(names(&tree["folders"]), [json!("systems"), json!("ways-of-working")]); // path order
    let systems = &tree["folders"][0];
    assert_eq!(names(&systems["folders"]), [json!("billing"), json!("orders")]);
    let orders = &systems["folders"][1];
    assert_eq!(note_refs(&orders["notes"]), [json!("work:systems/orders/index.md")]); // its index first
    assert_eq!(names(&orders["folders"]), [json!("services")]);
    assert_eq!(orders["total"], json!(3)); // the notes below it count too
    let zeta = orders["folders"][0]["notes"].as_array().unwrap().iter().find(|n| n["title"] == json!("zeta")).unwrap();
    assert_eq!(
        (zeta["as_of"].clone(), zeta["file"].clone()),
        (json!("2026-10-01"), json!(as_uri(&t.work.join("systems/orders/services/zeta.md"))))
    );
    // a folder's own index leads, whatever sorts before it
    note(&t.work, "systems/orders/aaa.md", "---\ntitle: aaa\n---\n\na\n");
    let (_, out) = t.run(&["tree", "--in", "work:systems/orders", "--json"]);
    let inside = parse(&out);
    assert_eq!(inside["name"], json!("work:systems/orders"));
    assert_eq!(note_refs(&inside["notes"]), [json!("work:systems/orders/index.md"), json!("work:systems/orders/aaa.md")]);
    // --depth N: N folder levels below the scope; the last keeps its name and total, and says it was cut
    let (_, out) = t.run(&["tree", "--in", "work", "--depth", "1", "--json"]);
    let cut = parse(&out)["folders"][0].clone();
    assert_eq!(
        json!([cut["name"], cut["total"], cut["notes"], cut["folders"], cut["cut"]]),
        json!(["systems", 5, [], [], true])
    );
    let (_, out) = t.run(&["tree", "--in", "work", "--depth", "2", "--json"]);
    let deep = parse(&out)["folders"][0]["folders"].clone();
    let got: Vec<Value> = deep
        .as_array()
        .unwrap()
        .iter()
        .map(|f| json!([f["name"], f["total"], f.get("cut").cloned().unwrap_or(Value::Null)]))
        .collect();
    assert_eq!(Value::Array(got), json!([["billing", 1, true], ["orders", 4, true]]));
    let (_, out) = t.run(&["tree", "--in", "work", "--depth", "9"]);
    assert!(!out.contains('…')); // nothing cut: no mark
    // every shelf: the shelves are the top, in shelf order
    let (_, out) = t.run(&["tree", "--json"]);
    let every = parse(&out);
    assert_eq!(
        (every["name"].clone(), names(&every["folders"])),
        (json!("every shelf"), vec![json!("work"), json!("general"), json!("personal")])
    );
    let sum: i64 = every["folders"].as_array().unwrap().iter().map(|f| f["total"].as_i64().unwrap()).sum();
    assert_eq!(every["total"], json!(sum));
    // text: the scope, then each folder's notes (title, ref) and folders with their totals, one level deeper
    let (_, out) = t.run(&["tree", "--in", "work", "--depth", "1"]);
    assert_eq!(splitlines(&out)[..3], ["work (7)", "  Work\twork:index.md", "  systems/ (5) …"]);
    // an unknown shelf, an empty folder, and a --depth that is not a whole number above 0, are refused
    assert_eq!(t.code(&["tree", "--in", "nowhere"]), 64);
    assert_eq!(t.run(&["tree", "--in", "work:nowhere"]), pair(2, "work:nowhere (0)\n")); // no blank line
    for bad in ["0", "-1", "x", "²", "", "1.5"] {
        assert_eq!(t.code(&["tree", "--depth", bad]), 64, "{bad}");
    }
    assert_eq!(t.code(&["tree", "extra"]), 64);
    assert_eq!(t.code(&["tree", "--format", "pdf"]), 64);
}

#[test]
fn test_the_tree_in_mermaid_and_html_keeps_a_title_from_breaking_the_page() {
    let t = T::new();
    note(&t.work, "systems/billing/a.md", "---\ntitle: <script>x</script> [[Boom]]\n---\n\nb\n");
    let (_, out) = t.run(&["tree", "--in", "work", "--format", "mermaid"]);
    assert_eq!(splitlines(&out)[..4], ["```mermaid", "mindmap", "  root((work))", "    systems · 2"]);
    assert!(!out.contains("script")); // folders only: a title is not in it
    assert!(out.contains("      billing · 1"));
    let (_, out) = t.run(&["tree", "--in", "work", "--depth", "1", "--format", "html"]);
    let page = read(&PathBuf::from(out.trim()));
    assert!(page.contains("<h1>Library tree · work</h1>"));
    assert!(regex::Regex::new(r#"class="mute">\d+ notes in \d+ folders · a folder opens"#).unwrap().is_match(&page));
    let one = t.jj(&["tree", "--in", "general", "--format", "html"]).env(&[("JOTJAM_CACHE", "off")]).go().1;
    assert!(one.contains("2 notes in 1 folder ·")); // the scope is not counted as a folder
    assert!(page.contains("<div class=\"card tree\"><div class=\"leaf\"><a ")); // no row for the scope: its heading
    assert!(page.contains("<div class=\"leaf\">systems/ <span class=\"mute\">2 · cut by --depth</span></div>"));
    assert!(page.contains(&format!("<a href=\"{}\">Work</a>", as_uri(&t.work.join("index.md")))));
    let (_, out) = t.jj(&["tree", "--in", "work:systems", "--format", "html"]).env(&[("JOTJAM_CACHE", "off")]).go();
    assert!(!out.contains("<script>x")); // a title is text, never markup
    assert!(out.contains("&lt;script&gt;x&lt;/script&gt;"));
    // billing · orders · services, each shut: every top folder in view at once
    assert_eq!((out.matches("<details>").count(), out.matches("<details").count()), (3, 3));
    assert!(out.contains("<details><summary>orders <span class=\"mute\">1</span></summary>"));
}

#[test]
fn test_an_atlas_cell_says_its_share_and_shades_by_what_it_says() {
    let t = T::new();
    // folders made to the shares (the sums themselves: src/unit_tests.rs)
    let today = today();

    let folder = |name: &str, notes: usize, unlinked: usize, unrouted: usize, undated: usize| {
        for k in 0..notes {
            let head = format!(
                "---\ntitle: {name} {k}\n{}{}---\n\n",
                if k < undated { String::new() } else { format!("as_of: {today}\n") },
                if k < unrouted { "" } else { "owner: BE\n" }
            );
            note(
                &t.work,
                &format!("{name}/n{k:03}.md"),
                &(head + if k < unlinked { "alone\n" } else { "See [[orders api]].\n" }),
            );
        }
    };

    folder("two-hundred", 200, 41, 101, 0);
    folder("three-hundred", 300, 1, 0, 0);
    folder("hundred", 100, 21, 51, 100);
    folder("b-three", 3, 0, 3, 0); // three notes, each weak one way
    folder("a-two", 2, 0, 2, 0); // two notes, one of them weak four ways
    note(&t.work, "a-two/n000.md", "---\ntitle: a-two 0\nas_of: soon\n---\n\nalone\n");
    let (_, out) = t.run(&["atlas", "--in", "work"]);
    let cells: HashMap<String, Vec<String>> = splitlines(&out)
        .iter()
        .map(|line| {
            let cut: Vec<String> = line.split('\t').map(String::from).collect();
            (cut[0].clone(), cut[1..].to_vec())
        })
        .collect();
    assert_eq!(cells["work:two-hundred"], ["200", "41 (20%)", "-", "101 (50%)", "-"]); // 20.5, 50.5: to even
    assert_eq!(cells["work:three-hundred"], ["300", "1 (1%)", "-", "-", "-"]); // a cell with a note: never 0%
    assert_eq!(cells["work:hundred"], ["100", "21 (21%)", "100 (100%)", "51 (51%)", "-"]);
    assert_eq!(cells["work:a-two"], ["2", "1 (50%)", "1 (50%)", "2 (100%)", "1 (50%)"]);
    let (_, out) = t.run(&["atlas", "--in", "work", "--format", "html"]);
    let mut shades: IndexMap<String, Vec<(i64, i64, i64)>> = IndexMap::new(); // folder → [(mix %, notes, share %)]
    let rows = regex::Regex::new(r#"<tr><td title="([^"]+)">(.*?)</tr>"#).unwrap();
    let cell = regex::Regex::new(r#"var\(--warn\) (\d+)%, var\(--card\)\)">(\d+)<small>(\d+)%</small>"#).unwrap();
    let page = read(&PathBuf::from(out.trim()));
    for found in rows.captures_iter(&page) {
        let these = cell
            .captures_iter(&found[2])
            .map(|c| (c[1].parse().unwrap(), c[2].parse().unwrap(), c[3].parse().unwrap()))
            .collect();
        shades.insert(found[1].to_string(), these);
    }
    assert_eq!(shades["work:three-hundred"], [(15, 1, 1)]);
    assert_eq!(shades["work:two-hundred"], [(15, 41, 20), (35, 101, 50)]);
    assert_eq!(shades["work:hundred"], [(35, 21, 21), (60, 100, 100), (60, 51, 51)]);
    let folders: Vec<&String> = shades.keys().collect(); // the most weak notes first, each note once:
    let at = |f: &str| folders.iter().position(|x| *x == f).unwrap_or_else(|| panic!("{f} is not in the list"));
    assert!(at("work:b-three") < at("work:a-two")); // 3 notes before 2, of 5 cells
}

#[test]
fn test_a_page_name_keeps_thai_and_stays_a_file_name() {
    let t = T::new();
    let rel = vec!["ระบบงานที่ยาวมาก"; 8].join("/") + "/note.md";
    note(&t.work, &rel, "---\ntitle: deep\n---\n\n[[orders api]]\n");
    let (_, out) = t.run(&["map", "--format", "html", "deep"]);
    let name = PathBuf::from(out.trim()).file_name().unwrap().to_str().unwrap().to_string();
    assert!(name.contains("ระบบงานที่ยาวมาก"), "{name}");
    assert!(name.len() < 256);
    note(&t.work, "p/x y.md", "---\ntitle: spaced\n---\n\nx\n");
    note(&t.work, "p/x-y.md", "---\ntitle: dashed\n---\n\nx\n");
    let pages: HashSet<String> = ["spaced", "dashed"]
        .iter()
        .map(|title| {
            let out = t.out(&["map", "--format", "html", title]);
            PathBuf::from(out.trim()).file_name().unwrap().to_str().unwrap().to_string()
        })
        .collect();
    assert_eq!(pages.len(), 2); // one slug, two pages: the hash keeps them apart
}

#[test]
fn test_the_atlas_counts_a_link_only_where_it_reaches_a_note() {
    let t = T::new();
    note(&t.work, "a/x.md", "---\ntitle: dup\n---\n\nhere\n");
    note(&t.general, "b/y.md", "---\ntitle: dup\n---\n\nthere\n");
    note(&t.work, "d/index.md", "---\ntitle: d map\n---\n\nsub\n");
    note(&t.work, "c/linker.md", "---\ntitle: linker\n---\n\n[[dup]] and [[index]]\n");
    note(&t.work, "d/selfish.md", "---\ntitle: selfish\n---\n\n[[selfish]] and [[no such note]]\n");
    note(&t.work, "e/one.md", "---\ntitle: twin\n---\n\none\n");
    note(&t.work, "e/two.md", "---\ntitle: twin\n---\n\ntwo\n");
    note(&t.work, "c/twins.md", "---\ntitle: twins\n---\n\n[[twin]]\n");
    let unlinked_of = |out: &str| -> HashSet<String> {
        parse(out)
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|r| r["unlinked"]["notes"].as_array().unwrap().iter().map(|n| n.as_str().unwrap().to_string()))
            .collect()
    };
    let (_, out) = t.run(&["atlas", "--json"]);
    let unlinked = unlinked_of(&out);
    assert!(!unlinked.contains("work:a/x.md")); // [[dup]] on its shelf reaches it first
    assert!(unlinked.contains("general:b/y.md")); // the same name on another shelf: shadowed
    assert!(unlinked.contains("work:d/index.md")); // a path wins over a name: [[index]] reaches work:index
    assert!(unlinked.contains("work:d/selfish.md")); // a link to itself and a dead one reach nothing
    assert!(unlinked.contains("work:e/one.md") && unlinked.contains("work:e/two.md")); // [[twin]] names two: neither
    // a hub: more notes link to it than are worth walking (2000), so who they are is not looked up
    for k in 0..2001 {
        note(&t.personal, &format!("fans/n{k:04}.md"), &format!("---\ntitle: fan {k}\n---\n\n[[general:hub]]\n"));
    }
    note(&t.general, "hub.md", "---\ntitle: hub\n---\n\nno link of its own\n");
    let (_, out) = t.run(&["atlas", "--in", "general", "--json"]);
    let unlinked = unlinked_of(&out);
    assert!(!unlinked.contains("general:hub.md")); // they link to it: a hub counts
    assert!(!unlinked.contains("general:concepts/order-cutoff.md")); // orders api links to it
    assert!(unlinked.contains("general:b/y.md"));
}

#[test]
fn test_context_maps_the_notes_it_weaves_and_points_past_a_replaced_one() {
    let t = T::new();
    note(
        &t.general,
        "concepts/old-cutoff.md",
        "---\ntitle: old cutoff rule\nsuperseded_by: \"[[order cutoff]]\"\n---\n\nCutoff was 16:00.\n",
    );
    let (_, out) = t.run(&["context", "old cutoff rule"]);
    let (head, notes) = out.split_once("</map>").unwrap_or((&out, ""));
    assert!(head.contains("1. old cutoff rule — general:concepts/old-cutoff.md"), "{head}");
    assert!(head.contains("REPLACED by general:concepts/order-cutoff.md"));
    assert!(head.contains("order cutoff — general:concepts/order-cutoff.md"));
    assert!(!out.contains("16:00"));
    assert!(notes.contains("Replaced by general:concepts/order-cutoff.md"), "{notes}");
    let (_, out) = t.run(&["context", "orders_api"]);
    assert!(
        regex::Regex::new(r#"<note n="1" ref="work:\S+" title="orders api" as_of="2026-11-01" age_days="\d+" links="→ 2"#)
            .unwrap()
            .is_match(&out),
        "{out}"
    );
    let (_, out) = t.run(&["context", "--format", "md", "orders_api"]);
    assert!(regex::Regex::new(r"### 1\. orders api — work:\S+ · as_of 2026-11-01 · → 2").unwrap().is_match(&out), "{out}");
}

#[test]
fn test_recent_lists_what_was_learned_lately_newest_first() {
    let t = T::new();
    let day = days_ago;
    note(
        &t.work,
        "a.md",
        &format!("---\ntitle: a\n---\n\nx\n\n## {} · from run 1\n\nfirst fact\n\n## {} · from run 0\n\nold fact\n", day(1), day(30)),
    );
    note(&t.general, "b.md", &format!("---\ntitle: b\n---\n\n## {} · from run 2\n\n\nnewest fact\n", day(0)));
    let (code, out) = t.run(&["recent"]);
    assert_eq!(code, 0);
    let rows: Vec<Vec<String>> = splitlines(&out).iter().map(|l| l.split('\t').map(String::from).collect()).collect();
    assert_eq!(
        rows,
        [
            [day(0), "general:b.md".to_string(), "from run 2".to_string(), "newest fact".to_string()],
            [day(1), "work:a.md".to_string(), "from run 1".to_string(), "first fact".to_string()]
        ]
    );
    assert_eq!(splitlines(&t.out(&["recent", "--days", "40"])).len(), 3);
    assert_eq!(refs(&t.out(&["recent", "--in", "work"])), [day(1)]);
    assert_eq!(t.code(&["recent", "--days", "x"]), 64);
}
