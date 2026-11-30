//! jotjam lint. The sample library lints almost clean, so these cases bring their own notes (`notes`): one at least for
//! every problem `problems`, `frontmatter_problems`, `secrets_in` and `dictionary_problems` can report, and beside
//! each the near miss that is no problem.

use super::{Case, Module, Notes};
use crate::argv;
use crate::sample::Sample;

fn note(title: &str, more: &str, body: &str) -> String {
    format!("---\ntitle: {title}\n{more}---\n\n{body}")
}

// what a secret looks like, put together here so that no line of this file is one
fn secret_lines() -> Vec<String> {
    let aws = ["AKIA", "IOSFODNN7EXAMPLE"].concat();
    let github = ["gh", "p_", &"a1B2c3D4e5".repeat(3), "f6G7h8"].concat();
    let slack = ["xox", "b-", "1234567890-abcdef"].concat();
    let google = ["AI", "za", "Sy", &"a1B2c3D4e5".repeat(3), "f6G"].concat();
    let jwt = [["ey", "J", "hbGciOiJIUzI1NiJ9"].concat(), ["ey", "J", "zdWIiOiIxMjM0In0"].concat(), "c2lnbmF0dXJlX2hlcmU".into()].join(".");
    let but_last = |s: &str| s[..s.len() - 1].to_string();
    vec![
        // a private key
        ["-----BEGIN RSA ", "PRIVATE KEY-----"].concat(), ["x -----BEGIN ", "PRIVATE KEY----- y"].concat(), ["-----BEGIN OPENSSH ", "PRIVATE KEY-----"].concat(),
        ["-----BEGIN rsa ", "PRIVATE KEY-----"].concat(), "-----BEGIN PUBLIC KEY-----".into(),
        // an AWS access key: a whole word, and a Thai vowel or tone mark is no letter of one
        format!("aws {aws}"), format!("aws ASIA{}.", &aws[4..]), format!("x{aws}"), format!("{aws}0"), format!("ที่{aws}"), format!("ก{aws}"),
        format!("{aws}่"), format!("{aws}ก"), format!("_{aws}"), format!("({aws})"), aws.to_lowercase(),
        // a GitHub token
        github.clone(), ["github_", "pat_", &"a1B2_c3D4e".repeat(4)].concat(), but_last(&github), format!("x{github}"), format!("ghx_{}", &github[4..]),
        format!("token={github}"),
        // a Slack token
        slack.clone(), ["xox", "b-123"].concat(), format!("a{slack}"), format!("ริ{slack}"),
        // a Google API key: 35 after AIza, then the end of a word
        google.clone(), but_last(&google) + "-", but_last(&google) + "-x", but_last(&google) + "-ก", but_last(&google) + "-่", format!("{google}x"),
        but_last(&google),
        // an API key
        ["sk", "_live_", "a1B2c3D4e5f6G7h8"].concat(), ["pk", "_test_", "a1B2c3D4e5f6G7h8"].concat(), ["rk", "_live_", "a1B2c3D4e5f6G7h"].concat(),
        ["sk", "-", "a1B2c3D4e5-f6G7h8_i9"].concat(), ["task-", "a1B2c3D4e5f6G7h8i9j0"].concat(), ["ริsk-", "a1B2c3D4e5f6G7h8i9j0"].concat(),
        ["risk_live_", "a1B2c3D4e5f6G7h8"].concat(),
        // a JWT
        jwt.clone(), format!("bearer {jwt} end"), format!("x{jwt}"), jwt.rsplit_once('.').unwrap().0.to_string() + ".short",
        // a password in a URL
        "postgres://user:hunter2@db.internal/shop".into(), "https://example.com/a@b".into(), "http://host:8080/path@x".into(), "db://user:pa\x1fss@host".into(),
        "ก็db://u:p@h".into(), "กdb://u:p@h".into(), "see redis://:pw@cache:6379 and more".into(), "git+ssh://git:x@host".into(), "x://[::1]:p@h".into(),
        "A://u:p@h".into(), "http://user:p\u{a0}w@host".into(), "mailto:someone@example.com".into(),
        // a password or key
        "DB_PASSWORD=hunter22".into(), "password: Required".into(), "รหัสผ่าน: ต้องเปลี่ยนทุก 90 วัน".into(), "DB_PASSWORD=${DB_PASS}".into(),
        "api_key: <redacted>".into(), "secret: true".into(), "password: correcthorsebatterystaple".into(), "รหัสผ่าน: abc123".into(),
        "รหัสผ่าน = 'p@ssw0rd'".into(), "client-secret = \"abcdef12\"".into(), "PASSWORD: Hunter22".into(), "Api-Key=abcde1".into(), "apikey:abcde".into(),
        "access_token :  tok123".into(), "passwd\t=\tabc/def".into(), "secret=abcdef".into(), "secret=abcde1".into(), "passwords: abc123".into(),
        "mypassword=abc123".into(), "my_password=abc123".into(), "password2=abc123".into(), "the password is abc123".into(),
        "password\x1f:\x1fhunter22".into(), "password\u{a0}:\u{3000}hunter22".into(), "password :: hunter22".into(), "password: 'hunter22'".into(),
        "password: ''hunter22".into(),
        // under Python's (?i) four more letters are letters of a-z: İ ı ſ and the Kelvin sign
        "ap\u{131}_key: abc123".into(), "AP\u{130}_KEY=abc123".into(), "api_\u{212a}ey=abc123".into(), "pa\u{17f}\u{17f}word=abc123".into(),
        "password\u{130}=abc123".into(), "\u{131}password=abc123".into(), "secret=\u{17f}\u{17f}\u{17f}\u{17f}\u{17f}1".into(),
        format!("secret={}", "\u{131}".repeat(16)), format!("secret={}", "\u{130}".repeat(15)), "secret=\u{e5}bcdef1".into(), "sécret=abc123".into(),
        // the first kind a line matches is the one it is called by
        format!("{aws} and postgres://u:p@h and password=abc123"), format!("password=abc123 {jwt}"),
    ]
}

const DATES: &[&str] = &[ // as_of values: a date, or what is said of one that is none
    "2026-13-01", "2026-02-30", "2024-02-29", "2023-02-29", "yesterday", "[2026-01-01, x]", "２０２６-01-01", "2026-0１-01",
    "2999-01-01", "9999-12-31", "0000-01-01", "2026-1-1", "2026-01-01   ", "+026-01-01", "2026-01-01T00:00", "20260101",
    "2026-01-01\u{200b}", "it's", "say \"it's\"", "back\\slash", "a\u{a0}b", "😀 2026", "\u{e0001}x", "\u{378}", "a\x7fb", "a\x1bb",
    "a\tb", "'2026-06-01'", "\"2026-06-31\"", "[]", "[2999-01-01]", "-", "ไม่ทราบ", "\u{2029}x", "x\u{ad}x", "x\u{feff}x", "\u{3000}",
];

fn shop() -> Vec<(String, Vec<u8>)> {
    let x = "x\n";
    let mut notes: Vec<(String, String)> = Vec::new();
    let mut put = |rel: &str, text: String| notes.push((rel.to_string(), text));
    // --- frontmatter
    put("lint/fm/open.md", "---\ntitle: open\n\nnever closed\n".into());
    put("lint/fm/only-fence.md", "---\n".into());
    put("lint/fm/not-a-fence.md", "--- \ntitle: no frontmatter here\n---\nx\n".into());
    put("lint/fm/empty.md", "---\n---\nbody of empty\n".into());
    put("lint/fm/eof.md", "---\ntitle: eof fence\nbad line\n---".into());
    put("lint/fm/lines.md", concat!("---\ntitle: fm lines\n# a comment\n\nowner: [[teams/orders]]\nask: \"[[teams/platform]]\"\nfix_in:\n",
                                    "- [[orders api]]\n-   [[payment api]]  \t\n- \"[[refund runbook]]\"\n  - [[nested item]]\n-[[tight]]\n",
                                    "kทท: [[letters]]\nkที่: [[marks]]\nชื่อ: [[thai key]]\n_k-9: [[ok key]]\t \n9k: [[digit first]]\n",
                                    "k: x [[not bare]]\nk2: [[a]] and [[b]]\nk3:[[no space]]\nk4: [[unclosed]\n  team: BE\nno colon here\n",
                                    ": no key\n   : spaced no key\n\u{a0}- [[nbsp dash]]\n\u{3000}lead: wide space\n-\n- \nlast: 1\n   \n\t# tabbed comment\n",
                                    "---\n\nx\n").into());
    put("lint/fm/orphans.md", "---\n- orphan item\n  - deeper\n- [[bare orphan]]\n- orphan: with colon\n- fine now\nplain\n---\n\nx\n".into());
    put("lint/fm/crlf.md", "\u{feff}---\r\ntitle: crlf fm\r\nowner: [[teams/orders]]\r\n  nested: x\r\n---   \r\n\r\nbody\r\n".into());
    put("lint/fm/crcrlf.md", "---\r\r\ntitle: crcrlf\r\r\nno colon\r\r\n---\r\r\n\r\r\nbody\r\r\n".into());
    put("lint/fm/boms.md", "\u{feff}\u{feff}---\ntitle: two boms\nstray\n---\n\nx\n".into());
    put("lint/fm/breaks.md", concat!("---\ntitle: breaks\x0cno colon after ff\nowner: x\u{2028}stray line\rcr line\n---\n\nbody\x0b\x1c\x1d\x1e\u{85}\u{2029}",
                                     "DB_PASSWORD=hunter22\n").into());
    // a lone \r: a line end where Python reads the note as text (its body), none where it reads bytes (the index)
    put("lint/fm/lone-cr.md", "---\ntitle: lone cr\nas_of: 2999-01-01\r---\n\nZZ9 here\r## 2999-02-02 · from x\rmore\n".into());
    put("lint/fm/cr-only.md", "---\rtitle: cr only\ras_of: 2999-03-03\r---\r\rBody QX7 here\r## 2999-04-04 · from y\r".into());
    // --- hidden and control characters
    put("lint/control.md", note("control", "owner: a\u{200f}b\n",
                                concat!("rlo \u{202e}x\nesc \x1b[31m\ndel \x7f\nc1 \u{9b}\nlrm \u{200e}\nbom mid \u{feff}\nwj \u{2060}\nmvs \u{180e}\n",
                                        "iaa \u{fff9}\nus \x1f\nalm \u{61c}\nlri \u{2066} pdi \u{2069}\ntwo \u{202e} and \u{200e}\nbs \x08\n",
                                        "fine: zwsp \u{200b} zwj \u{200d} shy \u{ad} tab \t nbsp \u{a0} ok\n")));
    put("lint/nul.md", note("nul", "", "a nul \x00 here\n"));
    // --- secrets
    put("lint/secrets.md", note("secrets", "", &(secret_lines().join("\n") + "\n")));
    put("lint/secret-in-header.md", "---\ntitle: secret in header\npassword: hunter22\n---\n\nx\n".into());
    // --- dates
    for (k, v) in DATES.iter().enumerate() {
        put(&format!("lint/dates/v{k:02}.md"), format!("---\ntitle: date value {k}\nas_of: {v}\n---\n\nx\n"));
    }
    put("lint/dates/sections.md", note("dated sections", "as_of: 2026-01-01\n",
                                       concat!("intro\n\n## 2999-01-01 · from x\n\nlater\n\n## 2026-99-99 · from y\n\n## 2020-01-01 · from z\n\n",
                                               "## ２９９９-01-01 · from wide\n\n ## 2999-02-02 · from indented\n## 2999-03-03 · From capital\n",
                                               "## 2999-04-04 · from \n## 2999-01-01 · from x again\n\n```\n## 2999-05-05 · from a fence\n```\n")));
    put("lint/dates/both.md", note("future twice", "as_of: 2999-06-01\n", "## 2999-06-02 · from x\n"));
    // --- names two notes share, and links that then mean both
    put("lint/dup/a.md", note("dup one", "aliases: [twin name, Shared Alias, it's a name, non\u{a0}breaking]\n", x));
    put("lint/dup/b.md", note("dup two", "aliases: [twin name, shared alias, it's a name, non\u{a0}breaking, '']\n", x));
    for k in 0..6 {
        put(&format!("lint/dup/m{k}.md"), note(&format!("many {k}"), "aliases: [many twins]\n", x));
    }
    put("lint/dup/thai1.md", note("ใบแจ้งหนี้", "", x));
    put("lint/dup/thai2.md", note("ใบแจ้งหนี้", "", x));
    put("lint/dup/upper1.md", note("İstanbul ΟΔΟΣ", "", x));
    put("lint/dup/upper2.md", note("İSTANBUL οδοσ", "aliases: [İstanbul ΟΔΟΣ]\n", x));
    put("lint/dup/list1.md", note("[Same, List]", "", x));
    put("lint/dup/list2.md", note("[Same, List]", "aliases: same\n", x));
    put("lint/dup/both.md", note("shop side", "aliases: [both shelves]\n", x));
    put("lint/dup/self.md", note("self twice", "aliases: [self twice, Self Twice]\n", x));
    put("lint/dup/linker.md", note("linker", "", concat!("[[twin name]] [[Twin Name]] [[twin name]] [[many twins]] [[shop:twin name]] [[lint/dup/a]] ",
                                                         "[[nowhere at all]] [[twin name#heading|label]] [[ shared alias ]] [[both shelves]] ",
                                                         "[[general:both shelves]] [[ใบแจ้งหนี้]] [[dup one]] [[a.md]] [[it's a name]]\n")));
    // --- superseded_by
    put("lint/over/dead.md", note("over dead", "superseded_by: \"[[newer cutoff]]\"\n", x));
    put("lint/over/text.md", note("over text", "superseded_by: nothing here\n", x));
    put("lint/over/alive.md", note("over alive", "superseded_by: order cutoff\n", x));
    put("lint/over/list.md", note("over list", "superseded_by:\n- \"[[order cutoff]]\"\n- \"[[gone one]]\"\n- it's gone\n- \"[[ payment api ]]\"\n", x));
    put("lint/over/any.md", note("over any", "superseded_by: \"[[gone]] or [[order cutoff]]\"\n", x));
    put("lint/over/none.md", note("over none", "superseded_by: \"[[gone]] or [[gone too|label]]\"\n", x));
    put("lint/over/twins.md", note("over twins", "superseded_by: \"[[twin name]]\"\n", x));
    put("lint/over/inline.md", note("over inline", "superseded_by: [gone a, \"gone\u{200b} b\", shop:order cutoff, general:order cutoff]\n", x));
    put("lint/over/empty.md", note("over empty", "superseded_by:\n", x));
    put("lint/over/bare.md", note("over bare", "superseded_by: [[order cutoff]]\n", x));
    // --- codes nothing defines
    put("lint/codes/case.md", note("refresh status not found", "",
                                   concat!("A24 answered 404; X410R refused; see QC-162 and EC9997.\nAsked by K1234567.\n\n- R12: sort the branch list\n\n",
                                           "Not codes: 2026-11-04T07, PT5M, sha 882597da2, ORDER_SUBMITTED, P3.2, notes/QC-9.md, and a code fence:\n\n",
                                           "```\nX16R\n```\n\nB7 (the second ask) and `SV2`=`T/signature/v2`; ZZ1 and LC500 and ที่TX120Rตอบ.\n")));
    put("lint/codes/many.md", note("many codes", "", &((10..25).map(|k| format!("AB{k}")).collect::<Vec<_>>().join(" ") + " K7654321\n")));
    put("lint/codes/twelve.md", note("twelve codes", "", &((10..22).map(|k| format!("CD{k}")).collect::<Vec<_>>().join(" ") + "\n")));
    put("lint/codes/glossary.md", "- ZZ1 : defined for this folder only\n- YY2 = the other name\n".into());
    put("lint/codes/map.md", note("a map", "tags: [moc]\n", "QQ9 and QQ8 are used here.\n"));
    put("lint/codes/tagged.md", note("tagged glossary", "tags: [Glossary]\n", "- QQ7 = seven : defined\n\nQQ6 too.\n"));
    put("lint/codes/listed.md", note("the LC500 error", "codes: [LC500]\n", x));
    put("lint/other.md", note("outside the folder", "", "ZZ1 is not defined out here, nor YY2; LC500 is.\n"));
    // --- the dictionary: a group too big to mean one thing, a block that a group contradicts
    put("lint/dict/glossary.md", concat!("- w01 = w02 = w03 = w04 = w05 = w06 = w07\n- w07 = w08 = w09 = w10 = w11 = w12 = w13 = w14\n",
                                         "- cutoff != order cutoff\n- double charge != ตัดเงินซ้ำ\n- w14 != w01\n- psp != payment service provider\n",
                                         "- zeta != alpha\n- ก01 = ก02 = ข03 = w20\n- ตัดรอบ != cutoff\n- W03 != W02\n- w01 != w13\n- w01 != w02\n").into());
    put("lint/aaa/glossary.md", "- w01 != w05\n- w12 != w01\n".into()); // the same word blocked in three glossaries
    put("zz/glossary.md", "- w01 != w03\n- w01 != w14\n".into());
    put("lint/dict/aliased.md", note("thirteen names", "aliases: [n02, n03, n04, n05, n06, n07, n08, n09, n10, n11, n12, N13]\n", x));
    put("lint/dict/twelve.md", note("twelve names", "aliases: [t02, t03, t04, t05, t06, t07, t08, t09, t10, t11, t12]\n", x));
    // --- a big note: a search that gives up after a million steps (fancy_regex's own limit; Python's `re` has none)
    // stops on this one, in the index and in the codes
    put("lint/big.md", note("a big note", "", &format!("BUG-12 opens this note. {}It ends with ZQ9.\n", "; ".repeat(300_000))));
    // --- one problem, to be said as one
    put("lint/one/only.md", note("only one problem", "as_of: 2999-01-01\n", x));
    put("lin_/like.md", note("an underscore folder name", "", x));
    let mut notes: Vec<(String, Vec<u8>)> = notes.into_iter().map(|(rel, text)| (rel, text.into_bytes())).collect();
    // --- a file that is not UTF-8
    notes.push(("lint/bad-bytes.md".into(), b"---\ntitle: bad bytes\npassword: hunter22\n---\n\n\xff\xfe bad \xe0\xb8 ok \xc3\x28 end\n".to_vec()));
    notes
}

fn general() -> Vec<(String, Vec<u8>)> {
    let x = "x\n";
    let mut notes: Vec<(String, Vec<u8>)> = [
        ("lint/people.md", note("people", "", "Asked by K1234567 about ZQ77, then K7654321.\n")),
        ("lint/login.md", note("a login only", "", "Asked by K1234567.\n")),
        ("lint/links.md", note("links from general", "", "[[twin name]] [[shop:many twins]] [[both shelves]] [[orders api]] [[dup one]]\n")),
        ("lint/both1.md", note("general side one", "aliases: [both shelves]\n", x)),
        ("lint/both2.md", note("general side two", "aliases: [both shelves]\n", x)),
        ("lint/over.md", note("over there", "superseded_by: \"[[shop:gone]]\"\n", x)),
        ("lint/glossary.md", "- email != อีเมล\n- web != website\n- retry policy != email\n".into()),
        ("lint/old.md", "---\ntitle: old\nsuperseded_by: \"[[newer cutoff]]\"\n---\n\nDB_PASSWORD=hunter22 \u{202e}x\n".into()),
    ]
    .into_iter()
    .map(|(rel, text)| (rel.to_string(), text.into_bytes()))
    .collect();
    notes.push(("lint/cp874.md".into(), b"\xb5\xd1\xb4\xc3\xcd\xba".to_vec())); // "ตัดรอบ".encode("cp874")
    notes
}

fn notes() -> Notes {
    vec![("shop", shop()), ("general", general())]
}

fn cases(sample: &Sample) -> Vec<Case> {
    let mut out = vec![Case::new(argv!["lint"])];
    out.extend(sample.scopes.iter().map(|s| Case::new(argv!["lint", "--in", s])));
    for s in ["shop:lint", "shop:lint/fm", "shop:lint/dup", "shop:lint/dates", "shop:lint/over", "shop:lint/codes", "shop:lint/dict",
              "shop:lint/one", "general:lint", "shop:lint/", "shop:/lint/fm/", "shop:", "general:", ":lint", "", "shop:lint/secrets.md",
              "shop:lin_", "shop:lint/%", "SHOP", "shop:LINT"] {
        out.push(Case::new(argv!["lint", "--in", s]));
    }
    for words in [&["lint", "stray"][..], &["lint", "--bogus"], &["lint", "--help"], &["lint", "--json"], &["lint", "--in"],
                  &["lint", "--in", "shop", "x"], &["lint", "--"], &["lint", "--", "--in", "shop"], &["lint", "--in", "shop", "--"],
                  &["lint", "--in", "shop", "--in", "general"], &["lint", "x", "--in"], &["lint", "--in", "nosuch", "x"], &["lint", ""]] {
        out.push(Case::new(argv![..words]));
    }
    out
}

pub fn module() -> Module {
    Module { isolated: true, notes: Some(notes), ..Module::new(cases) }
}
