"""jotjam shelves."""
import atexit
import shutil
import subprocess
import tempfile
from pathlib import Path


def registry(text):
    """A registry of its own, for a case that lists other shelves than the sample's."""
    folder = tempfile.mkdtemp(prefix="jotjam-parity-shelves-")
    atexit.register(shutil.rmtree, folder, ignore_errors=True)
    Path(folder, "shelves").write_text(text, "utf-8")
    return str(Path(folder, "shelves"))


def cases(sample):
    # it takes no words, and says nothing of the ones it is given
    yield from (["shelves"], ["shelves", "x"], ["shelves", "--help"], ["shelves", "--json"], ["shelves", "--", "x"])
    # no registry at all, and one that lists nothing: an index of its own (in memory), never the other cases'
    alone = {"JOTJAM_CACHE": "off"}
    yield ["shelves"], "", {"env": {**alone, "JOTJAM_SHELVES": "/nonexistent/jotjam//shelves/"}}
    yield ["shelves"], "", {"env": {**alone, "JOTJAM_SHELVES": registry("# none yet\nBad Name = /tmp\ngone = /nonexistent\nno path\n")}}
    # a shelf inside a repository that has a remote, its path written the long way; a name said twice
    repo = Path(registry("")).parent
    Path(repo, "library").mkdir()
    for name in ("catalog", "librarian"):
        Path(repo, "library", name + ".md").write_text(f"# {name}\n", "utf-8")
    for args in (["init", "-q"], ["remote", "add", "origin", "https://example.com/acme/library.git"]):
        subprocess.run(["git", "-C", str(repo), *args], check=True, capture_output=True)
    yield ["shelves"], "", {"env": {**alone, "JOTJAM_SHELVES": registry(
        f"# a folder of a repository\n  lib =  {repo}//library/./ \nlib2={repo}/library/\nlib = {repo}/library\n")}}
