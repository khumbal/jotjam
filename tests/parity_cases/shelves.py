"""kb shelves."""
import atexit
import shutil
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent


def registry(text):
    """A registry of its own, for a case that lists other shelves than the sample's."""
    folder = tempfile.mkdtemp(prefix="kb-parity-shelves-")
    atexit.register(shutil.rmtree, folder, ignore_errors=True)
    Path(folder, "shelves").write_text(text, "utf-8")
    return str(Path(folder, "shelves"))


def cases(sample):
    # it takes no words, and says nothing of the ones it is given
    yield from (["shelves"], ["shelves", "x"], ["shelves", "--help"], ["shelves", "--json"], ["shelves", "--", "x"])
    # no registry at all, and one that lists nothing: an index of its own (in memory), never the other cases'
    alone = {"KB_CACHE": "off"}
    yield ["shelves"], "", {"env": {**alone, "KB_SHELVES": "/nonexistent/kb//shelves/"}}
    yield ["shelves"], "", {"env": {**alone, "KB_SHELVES": registry("# none yet\nBad Name = /tmp\ngone = /nonexistent\nno path\n")}}
    # a shelf inside a repository that may have a remote (this one), its path written the long way; a name said twice
    yield ["shelves"], "", {"env": {**alone, "KB_SHELVES": registry(
        f"# the program's own folder\n  lib =  {ROOT}//library/./ \nlib2={ROOT}/library/\nlib = {ROOT}/library\n")}}
