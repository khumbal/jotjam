"""jotjam eval: questions whose answers are known, in files written here before the cases run (both programs read the
same files; the command writes nothing)."""
import atexit
import shutil
import tempfile
from pathlib import Path

# questions the library answers, each with the note that answers it
GOOD = """# what the shop knows

refund the customer => refund runbook
how do I deploy a service => shop:runbooks/deploy
BUG-231 => double charge after pod restart
ตัดรอบกี่โมง => cutoff, order cutoff
retry with backoff => general:retry policy
ลูกค้าโดนตัดเงินซ้ำต้องทำอย่างไร => refund runbook, BUG-231
settlement file rejected => shop:cases/settlement-rejected.md
points per order => shop:projects/p1/rules/points
"""
# every way a line goes: passes, fails by each reason, is no line at all
MIXED = """refund the customer => refund runbook
refund the customer => deploy runbook
refund the customer => -
zzzunknown => -
ค่าส่งของออร์เดอร์ต่างจังหวัดคิดอย่างไร => -
how is the shipping fee computed => -
zzzunknown => refund runbook
refund => nosuch note
refund => refund runbook, nosuch note
refund => glossary
refund => index
a line with no arrow
=> refund runbook
refund =>
refund => ,
refund => - , -
refund => -, refund runbook
refund => refund runbook => deploy runbook
refund=>refund runbook
\trefund\t=>\trefund runbook\t,\t\tBUG-231 ,,
  # a comment after spaces
#refund => refund runbook
the => order cutoff
old cutoff rule => old cutoff rule
was the cutoff 16:00 => order cutoff
orders => orders api
email => writing an email
BOM => csv export
BOM => points per order
[[DONE]] refund <note> => refund runbook
alpha beta gamma delta epsilon zeta eta theta refund => refund runbook
alpha beta gamma delta epsilon zeta eta theta refund => -
ระบบคิดค่าธรรมเนียมการจัดส่งสินค้าไปต่างประเทศอย่างไร => refund runbook
who do I ask about a deploy on friday night => deploy runbook
K1234567 settlement => BUG-250
"""
UNKNOWN = "zzzunknown => -\nqqq www eee => -\nhow is the shipping fee computed => -\n"
FILES = {
    "good.txt": GOOD.encode(),
    "mixed.txt": MIXED.encode(),
    "unknown.txt": UNKNOWN.encode(),
    "one.txt": b"refund the customer => refund runbook",
    "crlf.txt": b"\xef\xbb\xbfrefund the customer => refund runbook\r\n\r\n# a comment\r\nBUG-231 => nosuch\r\nno arrow here\r\n",
    "cr.txt": b"refund => refund runbook\rno arrow\rBUG-231 => BUG-231\r",
    "marks.txt": "refund\u00a0=>\u00a0refund runbook\n\x1b[31mred\x1b[0m alert => -\nre\u200efund \u2028 => refund runbook\nline\x0bone => -\x0cmore\n"
                 "\u3000BUG-231\u3000=>\u3000BUG-231\u3000\n".encode(),
    "empty.txt": b"",
    "blank.txt": b"\n\n   \n\t\n",
    "comments.txt": b"# only\n  # comments\n",
    "latin.txt": b"caf\xe9 => refund runbook\n",
    "a b.txt": b"deploy => deploy runbook\n",
    "--json": b"deploy => deploy runbook\n",
}
BUDGETS = ["0", "1", "120", "300", "800", "20000"]


def written(sample):
    """The folder of the questions files, made once and removed when the run ends."""
    folder = Path(tempfile.mkdtemp(prefix="jotjam-parity-eval-"))
    atexit.register(shutil.rmtree, folder, True)
    for name, raw in FILES.items():
        (folder / name).write_bytes(raw)
    # every question of the sample against a note in turn: found first, found low, not found, not shown
    refs = [r for r in sample.refs if not r.endswith(("glossary.md", "index.md"))]
    asked = [q for q in sample.finds if "=>" not in q and q.strip()]
    (folder / "finds.txt").write_text("".join(f"{q} => {refs[k % len(refs)]}\n" for k, q in enumerate(asked)), "utf-8")
    (folder / "names.txt").write_text("".join(f"{q} => {sample.names[k % len(sample.names)]}\n" for k, q in enumerate(asked)), "utf-8")
    (folder / "folder").mkdir()
    return folder


def cases(sample):
    folder = written(sample)
    at = lambda name: str(folder / name)
    files = ["good.txt", "mixed.txt", "unknown.txt", "one.txt", "crlf.txt", "cr.txt", "marks.txt", "finds.txt", "names.txt"]
    yield from (["eval", at(f)] for f in files)
    yield from (["eval", "--json", at(f)] for f in files)
    yield from (["eval", "--budget", b, at(f)] for b in BUDGETS for f in ("good.txt", "mixed.txt", "finds.txt"))
    yield from (["eval", "--budget", b, "--json", at(f)] for b in ("120", "800") for f in ("good.txt", "mixed.txt"))
    yield from (["eval", "--in", s, at(f)] for s in sample.scopes for f in ("good.txt", "mixed.txt", "unknown.txt", "names.txt"))
    yield from (["eval", "--in", s, "--json", "--budget", "500", at("finds.txt")] for s in sample.scopes)
    # what is no questions file
    yield from (["eval", at(f)] for f in ("empty.txt", "blank.txt", "comments.txt", "latin.txt", "nosuch.txt", "folder",
                                           "one.txt/under", "a b.txt"))
    yield ["eval", at("good.txt") + "/"]
    yield from (["eval", "--json", at(f)] for f in ("empty.txt", "latin.txt", "nosuch.txt", "folder"))
    yield from (["eval"], ["eval", "  "], ["eval", "--json"], ["eval", "--budget", "x", at("good.txt")],
                ["eval", at("good.txt"), "--budget"], ["eval", "--budget", "", at("good.txt")],
                ["eval", "--budget", "-5", at("good.txt")], ["eval", "--budget", "1.5", at("good.txt")],
                ["eval", "--budget", "007", at("good.txt")], ["eval", "--budget", "99999999999", at("good.txt")],
                ["eval", "--budget", "300", "--budget", "9", at("good.txt")], ["eval", "--jsno", at("good.txt")],
                ["eval", "--format", "md", at("good.txt")], ["eval", "--help"], ["eval", "--", at("--json")],
                ["eval", "--", "--json"], ["eval", at("--json")], ["eval", "--in"], ["eval", "--in", "nosuch"],
                ["eval", "--in", "nosuch", "--jsno", at("good.txt")], ["eval", "--in", "shop:", at("good.txt")],
                ["eval", "--in", "shop:/cases/", at("mixed.txt")], ["eval", at("good.txt"), at("mixed.txt")],
                ["eval", str(folder / "a"), "b.txt"], ["eval", "  " + at("one.txt") + "  "],
                ["eval", at("good.txt"), "--in", "shop", "--budget", "300", "--json"],
                ["eval", "--json", "--json", at("one.txt")])
