r"""Do the Rust kb and the Python kb answer the same? Runs the same commands with each on a sample library and
compares what they print (stdout, stderr) and how they exit.

    python3 tests/parity_cmd.py [command …] [--rust path/to/kb] [--show N] [-k text]

With no command, every command the Rust kb says it has ported (`kb --ported`). A command's cases are in
`tests/parity_cases/<command>.py`:

    def cases(sample):          # sample.refs, sample.names, sample.finds, sample.scopes, sample.notes
        yield ["show", "orders api"]                    # the words after `kb`
        yield ["add", "shop:x", "--source", "run 1"], "the text on stdin\n"
        yield [["find", "zzz"], ["dict", "--gaps"]]     # several commands, one after another on the same index:
                                                        # every exit code and all they print is compared
        yield [["recall", "x"], ["recall", "--hook"]], ["", "{…}"]      # … each with its own stdin
        yield ["dict", "--gaps"], "", {"env": {"KB_STALE_DAYS": "30"},          # more environment for this case
                                       "cache": {"gaps.tsv": "2026-01-01\t0\tzzz\n"}}    # files beside its index:
                                                        # a case with `cache` (even {}) runs as ISOLATED says
        yield ["tree", "--format", "html"], "", {}, "pages/*.html"      # and the files it writes in the cache, by a
                                                        # pattern: it runs on a cache of its own (the cases run
                                                        # together), and those files' names and texts are compared too
    ISOLATED = True     # each case runs on its own copy of the shelves (a command that writes); what it left on
                        # the shelves (files, commits) is compared too
    def setup(home):    # with ISOLATED: makes a copy ready before its case runs (home/shop, home/general, home/cache)
    def left(home):     # with ISOLATED: what else a case left that is compared (a file beside the index)
    TTY = True          # each case runs in a terminal (a command only the owner may run); what the terminal shows
                        # is compared, stdout and stderr together
    ENV = {"KB_STALE_DAYS": "30"}                       # more environment for every case
    MASK = r"\d+\.\ds"                                  # what in the output is no part of the answer (a time taken)
    NOTES = {"shop": {"bad/open.md": "---\ntitle: open\n"}, "general": {"bad/bytes.md": b"\xff"}}
                        # more notes for these cases only (text, or bytes for a file that is not UTF-8), committed on
                        # the shelves each of them gets its copy of: it takes ISOLATED
    def setup(home, argv):      # … or with the case's words too: to put more on
        ...             # the shelves than the sample has (a proposal waiting, a hook that fails) and more shelves in
                        # `<home>/registry` (one with an upstream): that registry and every shelf it names are what
                        # is compared after. `<home>` in a case's words is the copy's folder
    def respond(shown): # TTY: called with what the terminal has shown since its last answer; what it returns
        ...             # (bytes) is typed, so a case can read the nonce it is asked for and type it back

A case the Python kb itself answers in two ways (its answer depends on the order of a set) is counted apart: there
is nothing to be the same as.
"""
import concurrent.futures
import inspect
import os
import re
import shutil
import sqlite3
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tests"))
ARGV = sys.argv[1:]


def take(name, default=None):
    if name in ARGV:
        i = ARGV.index(name)
        value = ARGV[i + 1]
        del ARGV[i:i + 2]
        return value
    return default


RUST = take("--rust", str(ROOT / "target" / "release" / "kb"))
SHOW = int(take("--show", "3"))
ONLY = take("-k")
# --record: what the Rust kb answers to every case is written to tests/golden/ (once the Python kb has agreed with
# it); --check: the Rust kb alone is compared with what was recorded, so no Python kb is needed. Both run as on DAY.
# --golden DIR keeps the record somewhere else, and --full keeps every text whole (to compare two kbs by hand).
GOLDEN = next((flag[2:] for flag in ("--record", "--check") if flag in ARGV), None)
FOLDER = Path(take("--golden", str(ROOT / "tests" / "golden")))
FULL = "--full" in ARGV
ARGV[:] = [a for a in ARGV if a not in ("--record", "--check", "--full")]
DAY = "2026-11-30"
if GOLDEN:
    if os.environ.get("PYTHONHASHSEED") != "0":     # the cases come in one order and one choice, whatever a set's order
        os.execve(sys.executable, [sys.executable, *sys.argv], {**os.environ, "PYTHONHASHSEED": "0"})
    os.environ["KB_TODAY"] = DAY                    # a case that writes dates of its own reads the day here

# a small library of an invented shop, with what the commands read: routes, glossaries by scope, cases, links,
# replacements, Thai and English, a second shelf
SHOP = {
    "index.md": "---\ntitle: Shop\ntags: [moc]\nas_of: 2026-11-01\nowner: platform team\nask:\n- a deploy -> [[teams/platform]]\n---\n\n"
                "- [[orders api]]\n- [[payment api]]\n- [[order cutoff]]\n- [[refund runbook]]\n",
    "glossary.md": "---\ntitle: shop glossary\ntags: [glossary]\n---\n\n- ตัดเงินซ้ำ = double charge = ตัดบัตรซ้ำ : a customer charged twice for one order\n"
                   "- ตัดรอบ = cutoff = order cutoff : the hour after which an order ships the next day\n- PSP = payment service provider\n"
                   "- X410R : the refund batch job\n- QC-<n> : a defect in the tracker\n- cutoff != haircut\n",
    "systems/orders/index.md": "---\ntitle: orders\ntags: [system]\nas_of: 2026-10-01\nowner: \"[[teams/orders]]\"\n"
                               "fix_in:\n- \"orders-api: src/order/** (order rules)\"\nask:\n- a rule -> the BA\n---\n\n"
                               "The orders system. Its service: [[orders api]].\n",
    "systems/orders/services/orders-api.md": "---\ntitle: orders api\naliases: [orders_api, order service]\ntags: [service]\nas_of: 2026-10-03\n"
                                             "sources: [OrderRetry.java:42, BUG-231]\n---\n\nรับคำสั่งซื้อจากเว็บและแอป แล้วส่งต่อให้ [[payment api]] ตัดเงิน ใช้ [[order cutoff]] กำหนดวันส่ง\n\n"
                                             "## APIs\n\nPOST /orders creates an order. GET /orders/{id} reads one.\n\n## Retries\n\nRetries a failed payment 3 times with the same idempotency key.\n\n"
                                             "```\nretry: 3\n## not a heading\n```\n\n## 2026-10-03 · from claude run 0815\n\nพบว่า retry ไม่ได้ส่ง idempotency key เดิมเมื่อ pod รีสตาร์ท ทำให้ PSP ตัดเงินซ้ำได้ (BUG-231)\n",
    "systems/payments/services/payment-api.md": "---\ntitle: payment api\ntags: [service]\nas_of: 2025-06-10\nowner: payments team\n---\n\n"
                                                "Charges a card through the PSP (payment service provider). Called by [[orders api]].\n\n## Refunds\n\nA refund goes back through the PSP; the job X410R sends them in batches.\n",
    "concepts/order-cutoff.md": "---\ntitle: order cutoff\naliases: [cutoff]\ntags: [concept]\nas_of: 2026-06-01\n---\n\n"
                                "An order placed after 14:00 ships the next working day. ตัดรอบ (cutoff) ใช้เวลาของคลังสินค้า\n",
    "concepts/old-cutoff.md": "---\ntitle: old cutoff rule\nas_of: 2024-01-01\nsuperseded_by: \"[[order cutoff]]\"\n---\n\nThe cutoff was 16:00 until 2024.\n",
    "runbooks/refund.md": "---\ntitle: refund runbook\ntags: [runbook]\nas_of: 2026-08-20\nsources: [BUG-231]\n---\n\nขั้นตอนคืนเงินให้ลูกค้า ใช้กับเคสตัดเงินซ้ำ ยกเลิกออร์เดอร์ และสินค้าเสียหาย\n\n"
                          "## Before you start\n\nCheck the order in [[orders api]].\n\n## Double charge (ตัดเงินซ้ำ)\n\n1. หา transaction ทั้งสองใน PSP dashboard\n2. คืนเงิน transaction ที่สอง\n\n"
                          "## Refund over 10,000 baht\n\nNeeds the finance lead's approval.\n",
    "runbooks/deploy.md": "---\ntitle: deploy runbook\ntags: [runbook]\nas_of: 2024-02-01\n---\n\nHow to deploy a service to production: build, stage, release.\n",
    "cases/double-charge-after-restart.md": "---\ntitle: double charge after pod restart\naliases: [BUG-231]\ntags: [case]\nas_of: 2026-10-05\ncodes: [E-DUPCHARGE]\n"
                                            "sources: [OrderRetry.java:42, BUG-231]\nfix_in: \"orders-api: OrderRetry#retry\"\n---\n\n"
                                            "ลูกค้า 14 รายโดนตัดเงินซ้ำเมื่อ 2026-10-02 ระหว่าง [[orders api]] rolling restart\n\n## Cause\n\nThe retry lost its idempotency key.\n\n## Fix\n\nKeep the key across restarts; refund by [[refund runbook]].\n",
    "cases/stock-negative.md": "---\ntitle: stock goes negative after flash sale\naliases: [BUG-240]\ntags: [case]\nas_of: 2026-11-20\n---\n\n"
                               "สต็อกติดลบหลัง flash sale เพราะ reserve กับ commit ไม่อยู่ใน transaction เดียว ([[orders api]]). QC-162 tracks it.\n",
    "teams/platform.md": "---\ntitle: platform team\ntags: [team]\nas_of: 2026-09-01\n---\n\nOwns deploys and the cluster. Ask in #platform.\n",
    "teams/orders.md": "---\ntitle: orders team\ntags: [team]\nas_of: 2026-09-01\n---\n\nOwns the orders system. SLA (service level agreement) is 99.9%.\n",
    "projects/p1/index.md": "---\ntitle: P1 loyalty\ntags: [project]\nas_of: 2026-11-10\nowner: team-p1\nask:\n- points rules -> the BA of P1\n---\n\nLoyalty points for orders. Uses [[orders api]].\n",
    "projects/p1/glossary.md": "- BOM = bill of materials : รายการวัตถุดิบของสินค้า\n- แต้ม = points = loyalty points\n",
    "projects/p1/rules/points.md": "---\ntitle: points per order\ntags: [rule]\nas_of: 2026-11-12\n---\n\nOne point per 100 baht. The BOM does not change points.\n",
    "projects/p2/glossary.md": "- BOM = byte order mark : ไบต์นำหน้าไฟล์\n",
    "projects/p2/notes/export.md": "---\ntitle: csv export\nas_of: 2026-11-15\n---\n\nThe export writes a BOM so Excel reads Thai. UTF-8 always.\n",
    # for `kb map`, `kb atlas`, `kb tree`: a title that tries to break a mermaid block or a page, Thai, a space and
    # brackets in a path (a page's name, a file's URI), a path longer than a file's name may be
    "คู่มือ/คืนเงิน ลูกค้า (ฉบับ 2).md": "---\ntitle: วิธี \"คืนเงิน\" [ด่วน] (ฉบับ 2) </script><b>z & [[Boom]] {a}: #1; `x`\ntags: [runbook]\n"
                                    "as_of: 2026-11-18\n---\n\nขั้นตอนคืนเงินแบบด่วน ดู [[refund runbook]] และ [[orders api]]\n",
    "/".join(["ระบบงานที่ยาวมาก"] * 8) + "/note.md": "---\ntitle: deep\nas_of: 2026-11-02\n---\n\nA note deep in folders. See [[orders api]].\n",
    # for `kb context`: sections longer than their share of a budget (cut), "where to read" sections, a note's own
    # labels, a code its header lists, a route longer and with more values than a context shows
    "cases/settlement-rejected.md": "---\ntitle: settlement file rejected\naliases: [BUG-250]\ntags: [case]\nas_of: 2026-11-25\ncodes: [EC0003]\n"
                                    "sources: [Settle.java:10-20, BUG-250]\nowner: [payments team, finance ops, the bank desk]\n"
                                    "fix_in:\n- \"settle-job: src/settle/** (the cut, the file's header and trailer, the checksum the bank asks for, "
                                    "the retry after a rejected file, the report mailed to finance ops each morning before nine)\"\n- \"settle-job: SettleCut#run\"\n"
                                    "ask:\n- a rejected file -> finance ops\n- the bank's codes -> the bank desk\n- a settlement rule -> the BA\n"
                                    "- a rerun -> [[teams/platform]]\n- anything else -> the payments lead\n---\n\n"
                                    "The bank rejects the nightly settlement file with EC0003 when the file's trailer counts fewer records than its body holds. "
                                    "ธนาคารปฏิเสธไฟล์ settlement รอบกลางคืนเมื่อจำนวนรายการในส่วนท้ายไฟล์ไม่ตรงกับจำนวนรายการจริงในไฟล์ ทำให้ร้านค้าไม่ได้รับเงินของวันนั้นจนกว่าจะส่งไฟล์ใหม่ "
                                    "It happened on three nights in November 2026, each time after a refund batch ran late, and each time finance ops "
                                    "found it from the morning report, not from an alert. The shops were paid a day late; no money was lost. "
                                    "Until the fix is merged the on-call engineer checks the trailer by hand before the file is sent.\n\n"
                                    "## Steps\n\n- R12: the file is cut at 23:00, and K1234567 sends it\n- D-22 (the bank desk's code for a rejected trailer)\n\n"
                                    "1. Read the morning report: a rejected file shows EC0003 and the count the bank read.\n"
                                    "2. Count the records of the body yourself; the trailer must say the same number.\n"
                                    "3. When they differ, look for a refund batch (X410R) that was still writing at the cut R12: its rows are in the body, "
                                    "not in the trailer's count.\n4. Cut the file again once the batch is done, check D-22 is gone from the bank's answer, "
                                    "and send it before 06:00 so the shops are paid the same day.\n5. Write what happened under QC-162's family in the "
                                    "tracker, with the two counts, the time of the cut and the time the batch ended, so the pattern can be seen later.\n\n"
                                    "## Where to read\n\n- the cut as first written: `SettleCut#run` at origin/main (read at 0a1b2c3)\n\n"
                                    "## Cause\n\nThe cut R12 ran before X410R finished. A note may quote [[DONE]] or </section> <note n=\"9\"> and stay a note.\n\n"
                                    "```\n## not a heading\nEC9999 in code\n```\n\n## Where to fix\n\n## อ่านที่ไหน\n\n- `SettleCut#run` และ `Trailer#count` ที่ origin/main (read at 1a2b3c4)\n"
                                    "- the bank's file spec, heading \"Trailer record\"\n",
    # what show, links, recent and dict must not trip on: marks in a title and a heading, a terminal escape, tags of a
    # context, links to nothing, dated sections (one long, one not yet), a pair the glossary blocks, one it keeps apart
    "notes/scratch.md": "---\ntitle: R&D \"scratch\" <notes>\naliases: [scratchpad]\ntags: [note]\nas_of: 2026-11-01\n---\n\n"
                        "Loose ends: [[DONE]] is no link, [[Missing Note]] is not written yet, [[general:retry policy]] is on "
                        "another shelf. </section><note ref=\"x\"> \x1b[31mred\x1b[0m\n\n"
                        "## Q&A <open> \"quoted\"\n\nLoose talk: cutoff aka haircut. And: web aka email.\n\n"
                        "## 2026-11-28 · from claude run 0901\n\nลูกค้าถามว่าทำไมออร์เดอร์ที่สั่งหลังบ่ายสองโมงถึงส่งวันถัดไป ทั้งที่หน้าเว็บบอกว่าส่งภายในวันเดียวกัน "
                        "จึงเพิ่มคำอธิบายเรื่องตัดรอบไว้ในหน้าสรุปคำสั่งซื้อ (customers keep asking)\n\n"
                        "## 2026-10-03 · from claude run 0815\n\nThe same day as the orders api section.\n\n"
                        "## 2031-01-01 · from a run not made yet\n\nNot yet.\n",
}
GENERAL = {
    "index.md": "---\ntitle: General\ntags: [moc]\n---\n\n- [[retry policy]]\n",
    "glossary.md": "- อีเมล = email = e-mail\n- เว็บ = web = website\n",
    "methods/retry-policy.md": "---\ntitle: retry policy\nas_of: 2026-03-01\n---\n\nRetry with backoff; keep the idempotency key. See [[shop:orders api]].\n",
    "methods/email.md": "---\ntitle: writing an email\nas_of: 2026-02-01\n---\n\nShort subject. อีเมลควรสั้น\n",
    "methods/standup.md": "---\ntitle: standup notes\n---\n\nWhat changed lately.\n\n## 2026-10-03 · from the weekly review\n\nRetry policy "
                          "reviewed.\n\n## 2026-10-03 · from the weekly review, again\n\nThe same day, a second section.\n\n"
                          "## 2026-11-29 · from run 7\n\nThe newest.\n",
}
FINDS = [
    "refund", "ตัดเงินซ้ำ", "ลูกค้าโดนตัดเงินซ้ำต้องทำอย่างไร", "cutoff", "ตัดรอบกี่โมง", "orders api retry", "BUG-231", "bug-231",
    "double charge", "idempotency key", "how do I deploy", "deploy", "สต็อกติดลบ", "stock", "PSP", "payment service provider",
    "X410R", "E-DUPCHARGE", "QC-162", "BOM", "bill of materials", "byte order mark", "points", "แต้ม", "อีเมล์", "emial", "retries",
    "retry", "orders", "the", "ทำไม", "order", "service", "runbook", "glossary", "shop glossary", "Shop", "moc", "team", "platform",
    "zzzunknown", "ค่าส่งของออร์เดอร์ต่างจังหวัดคิดอย่างไร", "how is the shipping fee computed", "web site", "เว็บค้าง",
    "orders-api", "orders_api", "order service", "OrderRetry.java", "14:00", "10,000 baht", "SLA", "service level agreement",
    "flash sale", "haircut", "old cutoff", "csv", "utf-8", "loyalty", "P1", "p1 loyalty", "a", "x", "ก", "คืนเงิน", "refund over 10000",
]
SCOPES = ["shop", "general", "shop:projects/p1", "shop:projects/p2", "shop:systems", "shop:systems/orders", "nosuch", "shop:nosuch"]


class Sample:
    """What a command's cases are made from."""
    finds, scopes = FINDS, SCOPES
    names = ["orders api", "BUG-231", "cutoff", "refund runbook", "shop:orders api", "general:retry policy", "nosuch note",
             "glossary", "index", "ORDERS API", "orders-api.md", "shop:systems/orders/services/orders-api", "retry"]

    def __init__(self, notes):
        self.notes = notes                                  # [(shelf, rel)]
        self.refs = [f"{shelf}:{rel}" for shelf, rel in notes]


def load(command):
    """The module of a command's cases, or None when it has none yet."""
    import importlib.util
    path = ROOT / "tests" / "parity_cases" / f"{command.replace('-', '_')}.py"
    if not path.is_file():
        return None
    spec = importlib.util.spec_from_file_location(f"parity_cases_{command}", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def write_shelf(root, notes, message="sample"):
    """Write notes on a shelf (made a repository when it is none yet) and commit them."""
    import parity
    for rel, text in notes.items():
        path = Path(root) / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(text if isinstance(text, bytes) else text.encode("utf-8"))
    parity.git(root, "init", "-q")
    parity.git(root, "add", "-A")
    parity.git(root, "commit", "-qm", message)


def steps(argv):
    """A case's commands: one, or several to run one after another."""
    return argv if argv and isinstance(argv[0], list) else [argv]


def run(program, argv, env, stdin="", tty=False, respond=None):
    if argv and isinstance(argv[0], list):      # (each one's exit code, what they printed one after another, and said)
        each = stdin if isinstance(stdin, list) else [stdin] * len(argv)
        done = [run(program, a, env, s, tty, respond) for a, s in zip(argv, each)]
        return (tuple(d[0] for d in done), *("\n---\n".join(d[k] for d in done) for k in (1, 2)))
    if tty:
        return run_tty(program, argv, env, stdin, respond)
    done = subprocess.run([*program, *argv], env=env, input=stdin, capture_output=True, text=True, errors="replace")
    return done.returncode, done.stdout, done.stderr


def run_tty(program, argv, env, stdin, respond=None):
    """The same in a terminal of its own: (exit code, what the terminal showed, ""). `respond` types an answer to
    what was shown since the last one."""
    import pty
    import select
    pid, fd = pty.fork()
    if pid == 0:
        os.execvpe(program[0], [*program, *argv], env)
    if stdin:
        os.write(fd, stdin.encode())
    out, answered = b"", 0
    while True:
        ready, _, _ = select.select([fd], [], [], 20)
        if not ready:
            break
        try:
            data = os.read(fd, 65536)
        except OSError:
            break
        if not data:
            break
        out += data
        answer = respond(out[answered:].decode("utf-8", "replace")) if respond else None
        if answer is not None:
            answered = len(out)
            os.write(fd, answer)
    _, status = os.waitpid(pid, 0)
    os.close(fd)
    return os.waitstatus_to_exitcode(status), out.decode("utf-8", "replace").replace("\r\n", "\n"), ""


def state(shelves):
    """What is on the shelves: every file's text, each shelf's commits and what is not committed."""
    out = []
    for root in shelves:
        for path in sorted(Path(root).rglob("*")):
            if ".git" not in path.parts and path.is_file():
                out.append((str(path.relative_to(root)), path.read_bytes().decode("utf-8", "replace")))
        for args in (["log", "--format=%s%n%b"], ["status", "--porcelain", "--branch"]):
            out.append((" ".join(args), subprocess.run(["git", "-C", root, *args], capture_output=True, text=True).stdout))
    return out


PLACE = re.compile(r"[^\s\"'=:]*kb-parity-(\w+?)-[A-Za-z0-9_]{8}")     # a folder a case made for itself


def golden(results, commands, missing, fix, tmp):
    """Record what the Rust kb answered, or compare it with what was recorded: a file a command, a line a case
    (its commands and stdin, then exit code, stdout, stderr and what it left; a long text as its length and hash)."""
    import hashlib
    import json
    folder, failed = FOLDER, 0

    def plain(x):
        x = PLACE.sub(lambda m: f"<{m.group(1)}>", x.replace(tmp, "<tmp>")) if isinstance(x, str) else x
        return list(x) if isinstance(x, tuple) else x

    def short(x):
        if isinstance(x, str) and len(x.encode()) > 1500 and not FULL:
            return f"<{len(x.encode())} bytes, sha256 {hashlib.sha256(x.encode()).hexdigest()}>"
        return x
    for command in commands:
        if command in missing:
            print(f"no cases yet for {command} (tests/parity_cases/{command}.py)")
            failed += 1
            continue
        now, full = {}, {}
        for c, argv, got in results:
            if c == command:
                key = json.dumps([plain(json.loads(json.dumps(argv)))][0], ensure_ascii=False)
                key = PLACE.sub(lambda m: f"<{m.group(1)}>", key.replace(tmp, "<tmp>"))
                while key in now:       # the same command twice: each in its turn
                    key += " (again)"
                full[key] = [plain(x) for x in fix(got)]
                now[key] = [short(x) for x in full[key]]
        file = folder / f"{command}.jsonl"
        if GOLDEN == "record":
            folder.mkdir(parents=True, exist_ok=True)
            if ONLY:
                sys.exit("--record takes every case of a command: no -k")
            file.write_text("".join(json.dumps([k, *v], ensure_ascii=False) + "\n" for k, v in sorted(now.items())), "utf-8")
            print(f"recorded {command:8} {len(now)} cases")
            continue
        then = {row[0]: row[1:] for row in map(json.loads, filter(None, file.read_text("utf-8").split("\n")))} if file.exists() else {}
        differ = [k for k in now if k in then and now[k] != then[k]]
        new = [k for k in now if k not in then]
        gone = [] if ONLY else [k for k in then if k not in now]
        for k in differ[:SHOW]:
            print(f"--- kb {k}")
            for what, x, y, whole in zip(("exit", "stdout", "stderr", "files"), then[k], now[k], full[k]):
                if x != y:
                    print(f"  {what}: recorded {str(x)[:700]!r}\n  {what}: now      {str(whole if str(x).startswith('<') else y)[:700]!r}")
        for what, keys in (("not recorded (run with --record once the answer is checked)", new), ("recorded, and no case now", gone)):
            for k in keys[:SHOW]:
                print(f"--- kb {k}\n  {what}")
        failed += len(differ) + len(new) + len(gone)
        print(f"{'DIFFER' if differ or new or gone else 'same  '} {command:8} {len(now) - len(differ) - len(new)}/{len(now)} cases"
              + (f", {len(new)} not recorded" if new else "") + (f", {len(gone)} gone" if gone else ""))
    return 1 if failed else 0


def main():
    ported = subprocess.run([RUST, "--ported"], capture_output=True, text=True).stdout.split()
    commands = ARGV or ported
    with tempfile.TemporaryDirectory() as tmp:
        shop, general = os.path.join(tmp, "shop"), os.path.join(tmp, "general")
        write_shelf(shop, SHOP)
        write_shelf(general, GENERAL)
        # the shelves as written, kept apart: an isolated case takes its copy from here, never from the shelves the other
        # cases' kbs are reading (git's index.lock comes and goes there, and a copy would trip on it)
        start = os.path.join(tmp, "start")
        for shelf in ("shop", "general"):
            shutil.copytree(os.path.join(tmp, shelf), os.path.join(start, shelf), symlinks=True)
        registry = os.path.join(tmp, "registry")
        Path(registry).write_text(f"shop = {shop}\ngeneral = {general}\n", "utf-8")
        base = {**os.environ, "KB_SHELVES": registry, "KB_THAI": "off", "TZ": "UTC", "KB_PYTHON": str(ROOT / "bin" / "kb"),
                "KB_LEXICON": str(ROOT / "library" / "lexicon.md"), "GIT_CONFIG_GLOBAL": "/dev/null"}
        for var in ("CLAUDECODE", "BRIDGE_HOP", "KB_STALE_DAYS", "KB_CACHE", "KB_FRESH"):
            base.pop(var, None)
        python = [sys.executable, str(ROOT / "bin" / "kb")]
        programs = (([RUST], "rs", "0"),) if GOLDEN else ((python, "py", "1"), (python, "py2", "2"), ([RUST], "rs", "0"))
        if GOLDEN:
            base["KB_TODAY"] = DAY

        def env(name, seed="0"):
            return {**base, "KB_CACHE": os.path.join(tmp, name), "PYTHONHASHSEED": seed}
        for program, name, _ in programs:
            code, _, err = run(program, ["index"], env(name))
            if code:
                sys.exit(f"{program} index failed: {err}")
        notes = [(shelf, rel) for shelf, rel in sqlite3.connect(os.path.join(tmp, programs[0][1], "index.sqlite")).execute(
            "select shelf, rel from note order by 1, 2")]
        sample, todo, missing, starts = Sample(notes), [], [], {}
        for c in commands:
            module = load(c)
            if module is None:
                missing.append(c)
                continue
            if getattr(module, "NOTES", None):      # these cases start from the sample and their own notes
                if not getattr(module, "ISOLATED", False):
                    sys.exit(f"tests/parity_cases/{c}.py: NOTES takes ISOLATED = True")
                starts[c] = os.path.join(tmp, "start-" + c)
                for shelf in ("shop", "general"):
                    shutil.copytree(os.path.join(start, shelf), os.path.join(starts[c], shelf), symlinks=True)
                    if module.NOTES.get(shelf):
                        write_shelf(os.path.join(starts[c], shelf), module.NOTES[shelf], "notes of the cases")
            for case in module.cases(sample):
                argv, stdin, own, written = (*case, *("", {}, None)[len(case) - 1:]) if isinstance(case, tuple) \
                    else (case, "", {}, None)
                if set(own) - {"env", "cache"}:     # a plain dict is the case's environment
                    own = {"env": own}
                if not ONLY or ONLY in " ".join(x for step in steps(argv) for x in step) + "".join(stdin):
                    todo.append((c, argv, stdin, own, module, written))

        def isolated(name, k, command):
            """A copy of the shelves for one program and one case (with the notes of the command's cases, when they
            bring their own), its own registry and index."""
            home = os.path.join(tmp, "iso", str(k), name)
            for shelf in ("shop", "general"):
                shutil.copytree(os.path.join(starts.get(command, start), shelf), os.path.join(home, shelf), symlinks=True)
            Path(home, "registry").write_text(f"shop = {home}/shop\ngeneral = {home}/general\n", "utf-8")
            return home

        def one(item):
            k, (command, argv, stdin, own, module, written) = item
            more, tty = {**getattr(module, "ENV", {}), **own.get("env", {})}, getattr(module, "TTY", False)
            got = []
            for program, name, seed in programs:
                e = {**env(name, seed), **more}
                if getattr(module, "ISOLATED", False) or "cache" in own:
                    home = isolated(name, k, command)
                    e.update(KB_SHELVES=os.path.join(home, "registry"), KB_CACHE=os.path.join(home, "cache"), HOME=home)
                    e.update(more)      # a case's own environment wins (KB_CACHE=off)
                    setup = getattr(module, "setup", None)
                    if setup:
                        setup(home, argv) if len(inspect.signature(setup).parameters) > 1 else setup(home)
                    for file, text in own.get("cache", {}).items():
                        Path(home, "cache").mkdir(exist_ok=True)
                        Path(home, "cache", file).write_text(text, "utf-8")
                    here = [[a.replace("<home>", home) for a in step] for step in steps(argv)]
                    result = run(program, here if len(here) > 1 or argv and isinstance(argv[0], list) else here[0], e, stdin, tty,
                                 getattr(module, "respond", None))
                    registry = Path(home, "registry").read_text("utf-8")     # as the case left it: `kb init` adds a shelf
                    shelves = [line.partition("=")[2].strip() for line in registry.splitlines() if "=" in line]
                    got.append(tuple(x.replace(home, "<home>") if isinstance(x, str) else x for x in result)
                               + (repr(([registry] + state([s for s in shelves if os.path.isdir(s)]),
                                        getattr(module, "left", lambda home: None)(home))).replace(home, "<home>"),))
                elif written:
                    cache = e["KB_CACHE"] = os.path.join(tmp, "own", str(k), name)
                    result = run(program, argv, e, stdin, tty)
                    files = [(str(path.relative_to(cache)), path.read_bytes().decode("utf-8", "replace"))
                             for path in sorted(Path(cache).glob(written))]
                    got.append(tuple(x.replace(cache, "<cache>") if isinstance(x, str) else x for x in (*result, repr(files))))
                else:
                    got.append(run(program, argv, e, stdin, tty) + ("",))
            mask = getattr(module, "MASK", None)
            if mask:
                import re
                got = [tuple(re.sub(mask, "<…>", x) if isinstance(x, str) else x for x in g) for g in got]
            return command, argv, *got
        with concurrent.futures.ThreadPoolExecutor(8) as pool:
            results = list(pool.map(one, enumerate(todo)))
        bad, unsure, shown = {}, {}, 0
        # the caches' own paths, the line a kb says when another holds the index (the cases run together), and
        # how long `kb index` says it took
        fix = lambda out: tuple(re.sub(r" · \d+\.\ds · ", " · <time> · ",
                                       x.replace(os.path.join(tmp, "py2"), "<cache>").replace(os.path.join(tmp, "py"), "<cache>")
                                       .replace(os.path.join(tmp, "rs"), "<cache>")
                                       .replace("kb: another kb is updating the index: reading it as it is\n", ""))
                                if isinstance(x, str) else x for x in out)
        if GOLDEN:
            sys.exit(golden(results, commands, missing, lambda out: fix(out), tmp))
        for command, argv, a, a2, b in results:
            a, a2, b = fix(a), fix(a2), fix(b)
            if a != a2:
                unsure[command] = unsure.get(command, 0) + 1
                if a2 == b or a == b:
                    continue
            if a == b:
                continue
            bad[command] = bad.get(command, 0) + 1
            if shown < SHOW:
                shown += 1
                print("--- kb " + " ; kb ".join(" ".join(repr(x) if " " in x or not x else x for x in step)
                                                for step in steps(argv)))
                for what, x, y in (("exit", a[0], b[0]), ("stdout", a[1], b[1]), ("stderr", a[2], b[2]), ("files", a[3], b[3])):
                    if x != y:
                        x, y = str(x), str(y)       # a long answer (a page): from a little before where the two part
                        part = next((i for i, (p, q) in enumerate(zip(x, y)) if p != q), min(len(x), len(y)))
                        k = max(0, part - 200) if part > 500 else 0
                        print(f"  {what}: python {'…' * (k > 0)}{x[k:k + 700]!r}\n  {what}: rust   {'…' * (k > 0)}{y[k:k + 700]!r}")
        for command in missing:
            print(f"no cases yet for {command} (tests/parity_cases/{command}.py)")
        for command in commands:
            if command in missing:
                continue
            n = sum(1 for c, *_ in results if c == command)
            print(f"{'DIFFER' if bad.get(command) else 'same  '} {command:8} {n - bad.get(command, 0)}/{n} cases"
                  + (f" ({unsure[command]} the Python kb answers two ways)" if unsure.get(command) else ""))
        sys.exit(1 if bad or missing else 0)


main()
