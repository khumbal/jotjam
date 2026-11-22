"""kb on throwaway shelves: python3 -m unittest discover -s tests"""

import contextlib
import importlib.machinery
import importlib.util
import io
import os
import subprocess
import tempfile
import unittest
import unittest.mock
from pathlib import Path

BIN = Path(__file__).resolve().parent.parent / "bin" / "kb"


def load():
    loader = importlib.machinery.SourceFileLoader("kb", str(BIN))
    spec = importlib.util.spec_from_loader("kb", loader)
    mod = importlib.util.module_from_spec(spec)
    loader.exec_module(mod)
    return mod


kb = load()


def note(root, rel, text):
    path = root / rel
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, "utf-8")


class KbTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.base = Path(self.tmp.name)
        self.env = {
            "GIT_AUTHOR_NAME": "t",
            "GIT_AUTHOR_EMAIL": "t@t",
            "GIT_COMMITTER_NAME": "t",
            "GIT_COMMITTER_EMAIL": "t@t",
            "GIT_CONFIG_GLOBAL": "/dev/null",
            "GIT_CONFIG_NOSYSTEM": "1",
            "GIT_CEILING_DIRECTORIES": str(self.base),
        }
        kb.REGISTRY = self.base / "shelves"
        self.work, self.general, self.personal = (
            self.base / n for n in ("work", "general", "personal")
        )
        kb.REGISTRY.write_text(
            f"# test shelves\nwork = {self.work}\ngeneral = {self.general}\n"
            f"personal = {self.personal}\nghost = {self.base / 'missing'}\n",
            "utf-8",
        )
        note(
            self.work,
            "systems/orders/services/orders-api.md",
            "---\ntitle: orders api\naliases: [orders_api, order api]\ntags: [billing]\nas_of: 2026-11-01\n"
            "owner: BE\n---\n\n"
            "Order service. Cutoff rules in [[general:order cutoff]]. Done marker: [[DONE]].\n",
        )
        note(self.work, "index.md", "---\ntitle: Work\n---\n\nsee [[orders_api]]\n")
        note(self.work, "README.md", "# work\n\nnot a note\n")
        note(
            self.work,
            "ways-of-working/teams-ask-kinds.md",
            "---\ntitle: ประเภทข้อความ Teams ที่ถึงฉัน\n---\n\nขอความช่วยเหลือ คำถาม คำตอบกลับ\n",
        )
        note(
            self.general,
            "concepts/order-cutoff.md",
            "---\ntitle: order cutoff\naliases: [cutoff]\n---\n\nAfter 15:30 an order takes the next day's price.\n",
        )
        note(self.general, "index.md", "---\ntitle: general\n---\n\nmap\n")
        note(
            self.personal,
            "projects/side-tool.md",
            "# side tool\n\nA POC that reads the cutoff too.\n",
        )

    def tearDown(self):
        self.tmp.cleanup()

    def run_kb(self, *args, stdin="", tty=False, env=None):
        out, err = io.StringIO(), io.StringIO()
        fake_in = io.StringIO(stdin)
        fake_in.isatty = lambda: tty
        out.isatty = lambda: tty
        base = {
            k: v for k, v in os.environ.items() if k not in ("CLAUDECODE", "BRIDGE_HOP")
        }
        with (
            contextlib.redirect_stdout(out),
            contextlib.redirect_stderr(err),
            unittest.mock.patch("sys.stdin", fake_in),
            unittest.mock.patch.dict(
                os.environ, {**base, **self.env, **(env or {})}, clear=True
            ),
        ):
            code = kb.main(list(args))
        return code, out.getvalue()

    def git(self, root, *a):
        return subprocess.run(
            ["git", "-C", str(root), *a],
            capture_output=True,
            text=True,
            env={**os.environ, **self.env},
        )

    # shelves and reading

    def test_the_registry_lists_real_shelves_only(self):
        self.assertEqual(list(kb.shelves()), ["work", "general", "personal"])
        code, out = self.run_kb("shelves")
        self.assertEqual(code, 0)
        self.assertIn("work\t", out)
        self.assertNotIn("ghost", out)

    def test_frontmatter_reads_inline_and_block_lists_quotes_crlf_and_bom(self):
        meta, body = kb.parse(
            (self.work / "systems/orders/services/orders-api.md").read_text("utf-8")
        )
        self.assertEqual(
            (meta["aliases"], meta["owner"]), (["orders_api", "order api"], "BE")
        )
        self.assertTrue(body.startswith("Order service."))
        meta, body = kb.parse(
            '﻿---\r\ntitle: "a: b"\r\naliases:\r\n  - x\r\n  - "y"\r\n---\r\nbody\r\n'
        )
        self.assertEqual(
            (meta["title"], meta["aliases"], body), ("a: b", ["x", "y"], "body\n")
        )
        _, body = kb.parse("---\ntitle: t\n----\nnot the end\n---\nbody")
        self.assertEqual(body, "body")

    def test_find_ranks_an_alias_first_and_in_keeps_to_a_shelf_or_folder(self):
        code, out = self.run_kb("find", "cutoff")
        self.assertEqual(code, 0)
        self.assertTrue(
            out.splitlines()[0].startswith("general:concepts/order-cutoff.md")
        )
        _, scoped = self.run_kb("find", "--in", "personal", "cutoff")
        self.assertEqual(
            [l.split("\t")[0] for l in scoped.splitlines()],
            ["personal:projects/side-tool.md"],
        )
        _, deep = self.run_kb("find", "--in", "work:systems", "billing")
        self.assertEqual(
            [l.split("\t")[0] for l in deep.splitlines()],
            ["work:systems/orders/services/orders-api.md"],
        )
        self.assertNotIn("README", self.run_kb("find", "not a note")[1])
        self.assertEqual(self.run_kb("find", "nothing-like-this")[0], 2)
        self.assertEqual(self.run_kb("find", "  ")[0], 64)
        with self.assertRaises(SystemExit):
            self.run_kb("find", "--in", "ghost", "x")

    def test_thai_words_match_inside_unspaced_text_and_short_names_match_whole_words(
        self,
    ):
        _, out = self.run_kb("find", "ประเภท")
        self.assertEqual(
            out.splitlines()[0].split("\t")[0],
            "work:ways-of-working/teams-ask-kinds.md",
        )
        self.assertIn(
            "work:ways-of-working/teams-ask-kinds.md", self.run_kb("find", "คำถาม")[1]
        )
        self.assertEqual(self.run_kb("find", "reindex")[0], 2)

    def test_context_follows_links_across_shelves_defuses_markers_and_keeps_its_cap(
        self,
    ):
        _, out = self.run_kb("context", "--in", "work", "orders_api")
        self.assertIn("work:systems/orders/services/orders-api.md · as_of 2026-11-01", out)
        self.assertIn("general:concepts/order-cutoff.md", out)
        self.assertNotIn("[[DONE]]", out)
        note(self.general, "big.md", "---\ntitle: big [[ASK]]\n---\n\n" + "x" * 20_000)
        _, out = self.run_kb("context", "big")
        self.assertLessEqual(len(out), kb.CONTEXT_CHARS + 1)
        self.assertNotIn("[[ASK]]", out)

    def test_links_list_out_and_back_and_an_ambiguous_name_asks_for_a_path(self):
        _, out = self.run_kb("links", "orders_api")
        self.assertIn("-> general:concepts/order-cutoff.md", out)
        self.assertIn("-> DONE (not written yet)", out)
        self.assertIn("<- work:index.md", out)
        self.assertEqual(self.run_kb("links", "index")[0], 2)
        self.assertEqual(self.run_kb("links", "work:index")[0], 0)

    # proposing

    def test_propose_stores_each_whole_block_in_its_shelf_with_its_source(self):
        answer = (
            "text\r\n```vault\r\nnote: orders_api\r\n---\r\nCutoff moved to 16:00 \x1b[2Kfaked (BUG-12).\r\n```\r\n"
            "````vault\nnote: work:systems/orders/flows/order\n---\nrun:\n```sh\nkb find x\n```\nafter\n````\n"
            "```vault\nnote: orders_api\nno separator\n```\n"
            "```vault\nnote: index\n---\nambiguous\n```\n"
            "```vault\nnote: work:../escape\n---\nout\n```\n"
        )
        with unittest.mock.patch.object(kb.datetime, "datetime") as clock:
            clock.now.return_value.strftime.return_value = "20261123-010000"
            code, out = self.run_kb(
                "propose", "--source", "run 1\nnote: x", stdin=answer
            )
            self.assertEqual(code, 0)
            self.assertEqual(
                out.split(), ["work:20261123-010000-1", "work:20261123-010000-2"]
            )
            self.assertEqual(
                self.run_kb("propose", "--source", "run 2", stdin=answer)[1].split()[0],
                "work:20261123-010000-1-1",
            )
        meta, body = kb.parse(
            (self.work / "_inbox/20261123-010000-1.md").read_text("utf-8")
        )
        self.assertEqual(
            (meta["note"], meta["source"]),
            ("work:systems/orders/services/orders-api.md", "run 1 note: x"),
        )
        self.assertIn("16:00 [2Kfaked", body)
        self.assertNotIn("\x1b", body)
        self.assertIn(
            "after", (self.work / "_inbox/20261123-010000-2.md").read_text("utf-8")
        )
        self.assertEqual(self.run_kb("propose", stdin=answer)[0], 64)
        _, listed = self.run_kb("inbox")
        self.assertEqual(len(listed.splitlines()), 4)

    def test_inbox_with_no_proposals_is_empty(self):
        self.assertEqual(self.run_kb("inbox"), (0, ""))

    # the owner's word

    def proposal(self, target, pid="20261123-010000-1", shelf=None):
        shelf = shelf or self.work
        (shelf / "_inbox").mkdir(exist_ok=True)
        (shelf / "_inbox" / f"{pid}.md").write_text(
            f"---\nnote: {target}\nsource: run 1\n---\n\nNew fact.\n", "utf-8"
        )
        return f"{shelf.name}:{pid}"

    def test_an_agent_run_cannot_write_even_in_a_terminal(self):
        pid = self.proposal("work:systems/orders/services/orders-api.md")
        for env in ({"CLAUDECODE": "1"}, {"BRIDGE_HOP": "1"}):
            self.assertEqual(self.run_kb("accept", pid, tty=True, env=env)[0], 1)
            self.assertEqual(self.run_kb("reject", pid, tty=True, env=env)[0], 1)
            self.assertEqual(
                self.run_kb("new", "general:concepts", "t", tty=True, env=env)[0], 1
            )
        self.assertEqual(self.run_kb("accept", pid, tty=False)[0], 1)
        with unittest.mock.patch("builtins.input", return_value="wrong"):
            self.assertEqual(self.run_kb("accept", pid, tty=True)[0], 1)
        self.assertTrue((self.work / "_inbox/20261123-010000-1.md").exists())
        self.assertFalse((self.general / "concepts/t.md").exists())

    def test_writes_stay_inside_their_shelf(self):
        for bad in [
            "work:../outside",
            "work:_inbox/x",
            "work:.obsidian/x",
            "work:README",
            "index",
            "nowhere",
        ]:
            pid = self.proposal(bad)
            self.assertEqual(self.run_kb("accept", pid, tty=True)[0], 64, bad)
        for bad_id in [
            "work:../index",
            "work:../../outside",
            "x",
            "ghost:20261123-010000-1",
        ]:
            self.assertEqual(self.run_kb("reject", bad_id, tty=True)[0], 64, bad_id)
        self.assertEqual(self.run_kb("new", "work:../x", "t", tty=True)[0], 64)
        self.assertEqual(self.run_kb("new", "nowhere/x", "t", tty=True)[0], 64)
        self.assertEqual(
            self.run_kb("new", "general:concepts", "t\n---\nforged", tty=True)[0], 64
        )
        self.assertTrue((self.work / "index.md").exists())
        self.assertFalse((self.base / "outside.md").exists())

    def test_the_owner_creates_a_note_and_rejects_with_the_nonce(self):
        code, out = self.run_kb("new", "work:projects/p1", "monthly report", tty=True)
        self.assertEqual((code, out.strip()), (0, "work:projects/p1/monthly-report.md"))
        self.assertEqual(
            self.run_kb("new", "work:projects/p1", "monthly report", tty=True)[0], 1
        )
        pid = self.proposal("work:systems/orders/services/orders-api.md")
        with (
            unittest.mock.patch.object(kb.secrets, "token_hex", return_value="ab12"),
            unittest.mock.patch("builtins.input", return_value="ab12"),
        ):
            self.assertEqual(self.run_kb("reject", pid, tty=True)[0], 0)
        self.assertFalse((self.work / "_inbox/20261123-010000-1.md").exists())

    def test_accept_appends_a_dated_section_and_commits_only_that_note_in_its_shelf(
        self,
    ):
        self.git(self.work, "init", "-q")
        self.git(self.work, "add", "-A")
        self.git(self.work, "commit", "-q", "-m", "init")
        before = (self.work / "systems/orders/services/orders-api.md").read_text("utf-8")
        note(self.work, "staged.md", "staged but not mine\n")
        self.git(self.work, "add", "staged.md")
        pid = self.proposal("work:systems/orders/services/orders-api.md")
        with (
            unittest.mock.patch.object(kb.secrets, "token_hex", return_value="ab12"),
            unittest.mock.patch("builtins.input", return_value="ab12"),
        ):
            code, out = self.run_kb("accept", pid, tty=True)
        self.assertEqual(code, 0)
        after = (self.work / "systems/orders/services/orders-api.md").read_text("utf-8")
        self.assertTrue(after.startswith(before))
        self.assertIn("· from run 1\n\nNew fact.", after)
        self.assertFalse((self.work / "_inbox/20261123-010000-1.md").exists())
        self.assertIn("no upstream", out)
        self.assertIn(
            "docs(systems): orders-api from run 1",
            self.git(self.work, "log", "--oneline", "-1").stdout,
        )
        self.assertEqual(
            self.git(
                self.work, "show", "--name-only", "--format=", "HEAD"
            ).stdout.split(),
            ["systems/orders/services/orders-api.md"],
        )
        self.assertIn("A  staged.md", self.git(self.work, "status", "--short").stdout)

    def test_a_failed_commit_changes_nothing_and_keeps_the_proposal(self):
        before = (self.work / "systems/orders/services/orders-api.md").read_text("utf-8")
        pid = self.proposal("work:systems/orders/services/orders-api.md")
        new = self.proposal("work:systems/orders/flows/order", pid="20261123-010000-2")
        with unittest.mock.patch.object(kb, "by_user", return_value=True):
            self.assertEqual(self.run_kb("accept", pid)[0], 1)
            self.assertEqual(self.run_kb("accept", new)[0], 1)
        self.assertEqual(
            (self.work / "systems/orders/services/orders-api.md").read_text("utf-8"), before
        )
        self.assertFalse((self.work / "systems/orders/flows/order.md").exists())
        self.assertTrue((self.work / "_inbox/20261123-010000-1.md").exists())

    def test_init_makes_an_empty_registered_shelf(self):
        code, _ = self.run_kb("init", "team-x", str(self.base / "team-x"))
        self.assertEqual(code, 0)
        self.assertIn("team-x", kb.shelves())
        self.assertTrue((self.base / "team-x/.git").is_dir())
        self.assertIn("_inbox/", (self.base / "team-x/.gitignore").read_text("utf-8"))
        self.assertEqual(self.run_kb("init", "team-x", str(self.base / "other"))[0], 1)
        self.assertEqual(self.run_kb("init", "Bad Name", str(self.base / "bad"))[0], 64)


if __name__ == "__main__":
    unittest.main()
