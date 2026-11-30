"""kb — the knowledge library's program. The modules are imported here in the order they stand on one
another (a module reads the ones before it while importing, the ones after it only when a function runs),
and every name is also reachable as `kb.<name>`. `bin/kb` runs `kb.cli.run()`."""

from . import base  # noqa: F401
from . import text  # noqa: F401
from . import index  # noqa: F401
from . import lexicon  # noqa: F401
from . import common  # noqa: F401
from . import graph  # noqa: F401
from . import codes  # noqa: F401
from . import context  # noqa: F401
from . import recall  # noqa: F401
from . import evaluate  # noqa: F401
from . import read  # noqa: F401
from . import lint  # noqa: F401
from . import pages  # noqa: F401
from . import write  # noqa: F401
from . import mcp  # noqa: F401
from . import cli  # noqa: F401

from .base import *  # noqa: F401,F403,E402
from .text import *  # noqa: F401,F403,E402
from .index import *  # noqa: F401,F403,E402
from .lexicon import *  # noqa: F401,F403,E402
from .common import *  # noqa: F401,F403,E402
from .graph import *  # noqa: F401,F403,E402
from .codes import *  # noqa: F401,F403,E402
from .context import *  # noqa: F401,F403,E402
from .recall import *  # noqa: F401,F403,E402
from .evaluate import *  # noqa: F401,F403,E402
from .read import *  # noqa: F401,F403,E402
from .lint import *  # noqa: F401,F403,E402
from .pages import *  # noqa: F401,F403,E402
from .write import *  # noqa: F401,F403,E402
from .mcp import *  # noqa: F401,F403,E402
from .cli import *  # noqa: F401,F403,E402
