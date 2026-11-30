"""jotjam lint. The sample library lints almost clean, so these cases bring their own notes (NOTES): one at least for
every problem `problems`, `frontmatter_problems`, `secrets_in` and `dictionary_problems` can report, and beside
each the near miss that is no problem."""

ISOLATED = True


def note(title, more="", body="x\n"):
    return f"---\ntitle: {title}\n{more}---\n\n{body}"


# what a secret looks like, put together here so that no line of this file is one
AWS = "AKIA" + "IOSFODNN7EXAMPLE"
GITHUB = "gh" + "p_" + "a1B2c3D4e5" * 3 + "f6G7h8"
SLACK = "xox" + "b-" + "1234567890-abcdef"
GOOGLE = "AI" + "za" + "Sy" + "a1B2c3D4e5" * 3 + "f6G"
JWT = ".".join(["ey" + "J" + "hbGciOiJIUzI1NiJ9", "ey" + "J" + "zdWIiOiIxMjM0In0", "c2lnbmF0dXJlX2hlcmU"])
SECRET_LINES = [
    # a private key
    "-----BEGIN RSA " + "PRIVATE KEY-----", "x -----BEGIN " + "PRIVATE KEY----- y", "-----BEGIN OPENSSH " + "PRIVATE KEY-----",
    "-----BEGIN rsa " + "PRIVATE KEY-----", "-----BEGIN PUBLIC KEY-----",
    # an AWS access key: a whole word, and a Thai vowel or tone mark is no letter of one
    f"aws {AWS}", f"aws ASIA{AWS[4:]}.", f"x{AWS}", f"{AWS}0", f"ที่{AWS}", f"ก{AWS}", f"{AWS}่", f"{AWS}ก", f"_{AWS}",
    f"({AWS})", AWS.lower(),
    # a GitHub token
    GITHUB, "github_" + "pat_" + "a1B2_c3D4e" * 4, GITHUB[:-1], "x" + GITHUB, "ghx_" + GITHUB[4:], f"token={GITHUB}",
    # a Slack token
    SLACK, "xox" + "b-123", "a" + SLACK, f"ริ{SLACK}",
    # a Google API key: 35 after AIza, then the end of a word
    GOOGLE, GOOGLE[:-1] + "-", GOOGLE[:-1] + "-x", GOOGLE[:-1] + "-ก", GOOGLE[:-1] + "-่", GOOGLE + "x", GOOGLE[:-1],
    # an API key
    "sk" + "_live_" + "a1B2c3D4e5f6G7h8", "pk" + "_test_" + "a1B2c3D4e5f6G7h8", "rk" + "_live_" + "a1B2c3D4e5f6G7h",
    "sk" + "-" + "a1B2c3D4e5-f6G7h8_i9", "task-" + "a1B2c3D4e5f6G7h8i9j0", "ริsk-" + "a1B2c3D4e5f6G7h8i9j0", "risk_live_" + "a1B2c3D4e5f6G7h8",
    # a JWT
    JWT, "bearer " + JWT + " end", "x" + JWT, JWT.rsplit(".", 1)[0] + ".short",
    # a password in a URL
    "postgres://user:hunter2@db.internal/shop", "https://example.com/a@b", "http://host:8080/path@x", "db://user:pa\x1fss@host",
    "ก็db://u:p@h", "กdb://u:p@h", "see redis://:pw@cache:6379 and more", "git+ssh://git:x@host", "x://[::1]:p@h", "A://u:p@h",
    "http://user:p\u00a0w@host", "mailto:someone@example.com",
    # a password or key
    "DB_PASSWORD=hunter22", "password: Required", "รหัสผ่าน: ต้องเปลี่ยนทุก 90 วัน", "DB_PASSWORD=${DB_PASS}", "api_key: <redacted>",
    "secret: true", "password: correcthorsebatterystaple", "รหัสผ่าน: abc123", "รหัสผ่าน = 'p@ssw0rd'", "client-secret = \"abcdef12\"",
    "PASSWORD: Hunter22", "Api-Key=abcde1", "apikey:abcde", "access_token :  tok123", "passwd\t=\tabc/def", "secret=abcdef",
    "secret=abcde1", "passwords: abc123", "mypassword=abc123", "my_password=abc123", "password2=abc123", "the password is abc123",
    "password\x1f:\x1fhunter22", "password\u00a0:\u3000hunter22", "password :: hunter22", "password: 'hunter22'", "password: ''hunter22",
    # under Python's (?i) four more letters are letters of a-z: İ ı ſ and the Kelvin sign
    "ap\u0131_key: abc123", "AP\u0130_KEY=abc123", "api_\u212aey=abc123", "pa\u017f\u017fword=abc123", "password\u0130=abc123",
    "\u0131password=abc123", "secret=\u017f\u017f\u017f\u017f\u017f1", "secret=" + "\u0131" * 16, "secret=" + "\u0130" * 15,
    "secret=\u00e5bcdef1", "sécret=abc123",
    # the first kind a line matches is the one it is called by
    f"{AWS} and postgres://u:p@h and password=abc123", f"password=abc123 {JWT}",
]
DATES = [   # as_of values: a date, or what is said of one that is none
    "2026-13-01", "2026-02-30", "2024-02-29", "2023-02-29", "yesterday", "[2026-01-01, x]", "２０２６-01-01", "2026-0１-01",
    "2999-01-01", "9999-12-31", "0000-01-01", "2026-1-1", "2026-01-01   ", "+026-01-01", "2026-01-01T00:00", "20260101",
    "2026-01-01\u200b", "it's", "say \"it's\"", "back\\slash", "a\u00a0b", "😀 2026", "\U000e0001x", "\u0378", "a\x7fb", "a\x1bb",
    "a\tb", "'2026-06-01'", "\"2026-06-31\"", "[]", "[2999-01-01]", "-", "ไม่ทราบ", "\u2029x", "x\u00adx", "x\ufeffx", "\u3000",
]
SHOP = {
    # --- frontmatter
    "lint/fm/open.md": "---\ntitle: open\n\nnever closed\n",
    "lint/fm/only-fence.md": "---\n",
    "lint/fm/not-a-fence.md": "--- \ntitle: no frontmatter here\n---\nx\n",
    "lint/fm/empty.md": "---\n---\nbody of empty\n",
    "lint/fm/eof.md": "---\ntitle: eof fence\nbad line\n---",
    "lint/fm/lines.md": "---\ntitle: fm lines\n# a comment\n\nowner: [[teams/orders]]\nask: \"[[teams/platform]]\"\nfix_in:\n"
                        "- [[orders api]]\n-   [[payment api]]  \t\n- \"[[refund runbook]]\"\n  - [[nested item]]\n-[[tight]]\n"
                        "kทท: [[letters]]\nkที่: [[marks]]\nชื่อ: [[thai key]]\n_k-9: [[ok key]]\t \n9k: [[digit first]]\n"
                        "k: x [[not bare]]\nk2: [[a]] and [[b]]\nk3:[[no space]]\nk4: [[unclosed]\n  team: BE\nno colon here\n"
                        ": no key\n   : spaced no key\n\u00a0- [[nbsp dash]]\n\u3000lead: wide space\n-\n- \nlast: 1\n   \n\t# tabbed comment\n"
                        "---\n\nx\n",
    "lint/fm/orphans.md": "---\n- orphan item\n  - deeper\n- [[bare orphan]]\n- orphan: with colon\n- fine now\nplain\n---\n\nx\n",
    "lint/fm/crlf.md": "\ufeff---\r\ntitle: crlf fm\r\nowner: [[teams/orders]]\r\n  nested: x\r\n---   \r\n\r\nbody\r\n",
    "lint/fm/crcrlf.md": "---\r\r\ntitle: crcrlf\r\r\nno colon\r\r\n---\r\r\n\r\r\nbody\r\r\n",
    "lint/fm/boms.md": "\ufeff\ufeff---\ntitle: two boms\nstray\n---\n\nx\n",
    "lint/fm/breaks.md": "---\ntitle: breaks\x0cno colon after ff\nowner: x\u2028stray line\rcr line\n---\n\nbody\x0b\x1c\x1d\x1e\u0085\u2029"
                         "DB_PASSWORD=hunter22\n",
    # a lone \r: a line end where Python reads the note as text (its body), none where it reads bytes (the index)
    "lint/fm/lone-cr.md": "---\ntitle: lone cr\nas_of: 2999-01-01\r---\n\nZZ9 here\r## 2999-02-02 · from x\rmore\n",
    "lint/fm/cr-only.md": "---\rtitle: cr only\ras_of: 2999-03-03\r---\r\rBody QX7 here\r## 2999-04-04 · from y\r",
    # --- hidden and control characters
    "lint/control.md": note("control", "owner: a\u200fb\n",
                            "rlo \u202ex\nesc \x1b[31m\ndel \x7f\nc1 \u009b\nlrm \u200e\nbom mid \ufeff\nwj \u2060\nmvs \u180e\n"
                            "iaa \ufff9\nus \x1f\nalm \u061c\nlri \u2066 pdi \u2069\ntwo \u202e and \u200e\nbs \x08\n"
                            "fine: zwsp \u200b zwj \u200d shy \u00ad tab \t nbsp \u00a0 ok\n"),
    "lint/nul.md": note("nul", "", "a nul \x00 here\n"),
    # --- secrets
    "lint/secrets.md": note("secrets", "", "\n".join(SECRET_LINES) + "\n"),
    "lint/secret-in-header.md": "---\ntitle: secret in header\npassword: hunter22\n---\n\nx\n",
    # --- dates
    **{f"lint/dates/v{k:02d}.md": f"---\ntitle: date value {k}\nas_of: {v}\n---\n\nx\n" for k, v in enumerate(DATES)},
    "lint/dates/sections.md": note("dated sections", "as_of: 2026-01-01\n",
                                   "intro\n\n## 2999-01-01 · from x\n\nlater\n\n## 2026-99-99 · from y\n\n## 2020-01-01 · from z\n\n"
                                   "## ２９９９-01-01 · from wide\n\n ## 2999-02-02 · from indented\n## 2999-03-03 · From capital\n"
                                   "## 2999-04-04 · from \n## 2999-01-01 · from x again\n\n```\n## 2999-05-05 · from a fence\n```\n"),
    "lint/dates/both.md": note("future twice", "as_of: 2999-06-01\n", "## 2999-06-02 · from x\n"),
    # --- names two notes share, and links that then mean both
    "lint/dup/a.md": note("dup one", "aliases: [twin name, Shared Alias, it's a name, non\u00a0breaking]\n"),
    "lint/dup/b.md": note("dup two", "aliases: [twin name, shared alias, it's a name, non\u00a0breaking, '']\n"),
    **{f"lint/dup/m{k}.md": note(f"many {k}", "aliases: [many twins]\n") for k in range(6)},
    "lint/dup/thai1.md": note("ใบแจ้งหนี้"),
    "lint/dup/thai2.md": note("ใบแจ้งหนี้"),
    "lint/dup/upper1.md": note("İstanbul ΟΔΟΣ"),
    "lint/dup/upper2.md": note("İSTANBUL οδοσ", "aliases: [İstanbul ΟΔΟΣ]\n"),
    "lint/dup/list1.md": note("[Same, List]"),
    "lint/dup/list2.md": note("[Same, List]", "aliases: same\n"),
    "lint/dup/both.md": note("shop side", "aliases: [both shelves]\n"),
    "lint/dup/self.md": note("self twice", "aliases: [self twice, Self Twice]\n"),
    "lint/dup/linker.md": note("linker", "", "[[twin name]] [[Twin Name]] [[twin name]] [[many twins]] [[shop:twin name]] [[lint/dup/a]] "
                                             "[[nowhere at all]] [[twin name#heading|label]] [[ shared alias ]] [[both shelves]] "
                                             "[[general:both shelves]] [[ใบแจ้งหนี้]] [[dup one]] [[a.md]] [[it's a name]]\n"),
    # --- superseded_by
    "lint/over/dead.md": note("over dead", "superseded_by: \"[[newer cutoff]]\"\n"),
    "lint/over/text.md": note("over text", "superseded_by: nothing here\n"),
    "lint/over/alive.md": note("over alive", "superseded_by: order cutoff\n"),
    "lint/over/list.md": note("over list", "superseded_by:\n- \"[[order cutoff]]\"\n- \"[[gone one]]\"\n- it's gone\n- \"[[ payment api ]]\"\n"),
    "lint/over/any.md": note("over any", "superseded_by: \"[[gone]] or [[order cutoff]]\"\n"),
    "lint/over/none.md": note("over none", "superseded_by: \"[[gone]] or [[gone too|label]]\"\n"),
    "lint/over/twins.md": note("over twins", "superseded_by: \"[[twin name]]\"\n"),
    "lint/over/inline.md": note("over inline", "superseded_by: [gone a, \"gone\u200b b\", shop:order cutoff, general:order cutoff]\n"),
    "lint/over/empty.md": note("over empty", "superseded_by:\n"),
    "lint/over/bare.md": note("over bare", "superseded_by: [[order cutoff]]\n"),
    # --- codes nothing defines
    "lint/codes/case.md": note("refresh status not found", "",
                               "A24 answered 404; X410R refused; see QC-162 and EC9997.\nAsked by K1234567.\n\n- R12: sort the branch list\n\n"
                               "Not codes: 2026-11-04T07, PT5M, sha 882597da2, ORDER_SUBMITTED, P3.2, notes/QC-9.md, and a code fence:\n\n"
                               "```\nX16R\n```\n\nB7 (the second ask) and `SV2`=`T/signature/v2`; ZZ1 and LC500 and ที่TX120Rตอบ.\n"),
    "lint/codes/many.md": note("many codes", "", " ".join(f"AB{k}" for k in range(10, 25)) + " K7654321\n"),
    "lint/codes/twelve.md": note("twelve codes", "", " ".join(f"CD{k}" for k in range(10, 22)) + "\n"),
    "lint/codes/glossary.md": "- ZZ1 : defined for this folder only\n- YY2 = the other name\n",
    "lint/codes/map.md": note("a map", "tags: [moc]\n", "QQ9 and QQ8 are used here.\n"),
    "lint/codes/tagged.md": note("tagged glossary", "tags: [Glossary]\n", "- QQ7 = seven : defined\n\nQQ6 too.\n"),
    "lint/codes/listed.md": note("the LC500 error", "codes: [LC500]\n"),
    "lint/other.md": note("outside the folder", "", "ZZ1 is not defined out here, nor YY2; LC500 is.\n"),
    # --- a file that is not UTF-8
    "lint/bad-bytes.md": b"---\ntitle: bad bytes\npassword: hunter22\n---\n\n\xff\xfe bad \xe0\xb8 ok \xc3\x28 end\n",
    # --- the dictionary: a group too big to mean one thing, a block that a group contradicts
    "lint/dict/glossary.md": "- w01 = w02 = w03 = w04 = w05 = w06 = w07\n- w07 = w08 = w09 = w10 = w11 = w12 = w13 = w14\n"
                             "- cutoff != order cutoff\n- double charge != ตัดเงินซ้ำ\n- w14 != w01\n- psp != payment service provider\n"
                             "- zeta != alpha\n- ก01 = ก02 = ข03 = w20\n- ตัดรอบ != cutoff\n- W03 != W02\n- w01 != w13\n- w01 != w02\n",
    "lint/aaa/glossary.md": "- w01 != w05\n- w12 != w01\n",       # the same word blocked in three glossaries
    "zz/glossary.md": "- w01 != w03\n- w01 != w14\n",
    "lint/dict/aliased.md": note("thirteen names", "aliases: [n02, n03, n04, n05, n06, n07, n08, n09, n10, n11, n12, N13]\n"),
    "lint/dict/twelve.md": note("twelve names", "aliases: [t02, t03, t04, t05, t06, t07, t08, t09, t10, t11, t12]\n"),
    # --- a big note: a search that gives up after a million steps (fancy_regex's own limit; Python's `re` has none)
    # stops on this one, in the index and in the codes
    "lint/big.md": note("a big note", "", "BUG-12 opens this note. " + "; " * 300_000 + "It ends with ZQ9.\n"),
    # --- one problem, to be said as one
    "lint/one/only.md": note("only one problem", "as_of: 2999-01-01\n"),
    "lin_/like.md": note("an underscore folder name"),
}
GENERAL = {
    "lint/people.md": note("people", "", "Asked by K1234567 about ZQ77, then K7654321.\n"),
    "lint/login.md": note("a login only", "", "Asked by K1234567.\n"),
    "lint/links.md": note("links from general", "", "[[twin name]] [[shop:many twins]] [[both shelves]] [[orders api]] [[dup one]]\n"),
    "lint/both1.md": note("general side one", "aliases: [both shelves]\n"),
    "lint/both2.md": note("general side two", "aliases: [both shelves]\n"),
    "lint/over.md": note("over there", "superseded_by: \"[[shop:gone]]\"\n"),
    "lint/cp874.md": "ตัดรอบ".encode("cp874"),
    "lint/glossary.md": "- email != อีเมล\n- web != website\n- retry policy != email\n",
    "lint/old.md": "---\ntitle: old\nsuperseded_by: \"[[newer cutoff]]\"\n---\n\nDB_PASSWORD=hunter22 \u202ex\n",
}
NOTES = {"shop": SHOP, "general": GENERAL}


def cases(sample):
    yield ["lint"]
    yield from (["lint", "--in", s] for s in sample.scopes)
    yield from (["lint", "--in", s] for s in (
        "shop:lint", "shop:lint/fm", "shop:lint/dup", "shop:lint/dates", "shop:lint/over", "shop:lint/codes", "shop:lint/dict",
        "shop:lint/one", "general:lint", "shop:lint/", "shop:/lint/fm/", "shop:", "general:", ":lint", "", "shop:lint/secrets.md",
        "shop:lin_", "shop:lint/%", "SHOP", "shop:LINT"))
    yield from (["lint", "stray"], ["lint", "--bogus"], ["lint", "--help"], ["lint", "--json"], ["lint", "--in"],
                ["lint", "--in", "shop", "x"], ["lint", "--"], ["lint", "--", "--in", "shop"], ["lint", "--in", "shop", "--"],
                ["lint", "--in", "shop", "--in", "general"], ["lint", "x", "--in"], ["lint", "--in", "nosuch", "x"], ["lint", ""])
