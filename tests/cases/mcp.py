"""jotjam mcp: one session a case, its JSON-RPC messages on stdin."""
import json

ISOLATED = True     # jotjam_add writes


def session(*messages):
    return "".join(m if isinstance(m, str) else json.dumps(m, ensure_ascii=False) + "\n" for m in messages)


def call(mid, name, **arguments):
    return {"jsonrpc": "2.0", "id": mid, "method": "tools/call", "params": {"name": name, "arguments": arguments}}


def cases(sample):
    hello = {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18"}}
    yield ["mcp"], session(hello, {"jsonrpc": "2.0", "method": "notifications/initialized"},
                           {"jsonrpc": "2.0", "id": 2, "method": "tools/list"}, {"jsonrpc": "2.0", "id": 3, "method": "ping"})
    for version in ("2024-11-05", "2025-03-26", "1999-01-01", None, 7):
        yield ["mcp"], session({"jsonrpc": "2.0", "id": "a", "method": "initialize", "params": {"protocolVersion": version}})
    yield ["mcp"], session({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}), {"env": {"JOTJAM_MCP_WRITE": "off"}}
    yield ["mcp"], session(call(1, "jotjam_add", note="shop:index", source="run 1", text="x\n")), {"env": {"JOTJAM_MCP_WRITE": "off"}}
    # what is not a request
    yield ["mcp"], session("not json\n", "\n", "   \n", "[]\n", "{}\n", "3\n", '"x"\n', "null\n",
                           {"jsonrpc": "1.0", "id": 1, "method": "ping"}, {"jsonrpc": "2.0", "id": 2, "method": 5},
                           {"jsonrpc": "2.0", "id": 3, "method": "nosuch"}, {"jsonrpc": "2.0", "method": "ping"},
                           {"jsonrpc": "2.0", "id": None, "method": "ping"}, {"id": 9})
    yield ["mcp"], session([{"jsonrpc": "2.0", "id": 1, "method": "ping"}, {"jsonrpc": "2.0", "method": "x"},
                            {"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "jotjam_find", "arguments": {"query": "refund"}}}],
                           [{"jsonrpc": "2.0", "method": "x"}])
    yield ["mcp", "x"]
    # every tool
    for q in sample.finds[:20]:
        yield ["mcp"], session(call(1, "jotjam_find", query=q), call(2, "jotjam_context", question=q, budget=600))
    for scope in sample.scopes:
        yield ["mcp"], session(call(1, "jotjam_find", query="BOM", **{"in": scope}), call(2, "jotjam_terms", **{"in": scope}),
                               call(3, "jotjam_recent", days=400, **{"in": scope}), call(4, "jotjam_context", question="BOM", **{"in": scope}))
    for name in sample.names:
        yield ["mcp"], session(call(1, "jotjam_show", note=name), call(2, "jotjam_related", note=name), call(3, "jotjam_show", note=name, section="1"))
    for word in ("cutoff", "ตัดรอบ", "BOM", "zzz", "--force", ""):
        yield ["mcp"], session(call(1, "jotjam_dict", word=word))
    yield ["mcp"], session(call(1, "jotjam_recent"), call(2, "jotjam_recent", days=1), call(3, "jotjam_terms"), call(4, "jotjam_find", query="--json"),
                           call(5, "jotjam_context", question="zzzunknownword"), call(6, "jotjam_context", question="zzzunknownword", **{"in": "shop:projects/p1"}))
    # odd arguments
    yield ["mcp"], session(call(1, "nosuch"), call(2, "jotjam_find"), call(3, "jotjam_context", question="refund", budget="abc"),
                           call(4, "jotjam_context", question="refund", budget="300"), call(5, "jotjam_context", question="refund", budget=3.7),
                           call(6, "jotjam_find", query=12), call(7, "jotjam_find", query=None), call(8, "jotjam_find", query=True),
                           call(9, "jotjam_show", note="orders api", section=2), call(10, "jotjam_recent", days="x"),
                           {"jsonrpc": "2.0", "id": 11, "method": "tools/call"},
                           {"jsonrpc": "2.0", "id": 12, "method": "tools/call", "params": {"name": "jotjam_find", "arguments": ["x"]}},
                           {"jsonrpc": "2.0", "id": 13, "method": "tools/call", "params": {"name": None}})
    # writing
    yield ["mcp"], session(call(1, "jotjam_add", note="shop:runbooks/refund", source="agent run 7", text="Refunds over 10,000 baht wait a day.\n"),
                           call(2, "jotjam_find", query="wait a day"))
    yield ["mcp"], session(call(1, "jotjam_add", note="shop:notes/new-thing", source="agent run 8",
                                text="---\ntitle: a new thing\naliases: [NT-1]\n---\nA new note, with X410R in it.\n"),
                           call(2, "jotjam_show", note="NT-1"))
    yield ["mcp"], session(call(1, "jotjam_add", note="shop:index", source="agent run 9", text="password: hunter2hunter2\n"),
                           call(2, "jotjam_add", note="shop:index", source="", text="x"), call(3, "jotjam_add", note="nosuch:x", source="r", text="x"),
                           call(4, "jotjam_add", note="shop:index", source="r", text="uses ZZ99Q code\n"), call(5, "jotjam_add"))
