# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""loaded.py basic-memory|mempalace [time] : does what `recall.py find` does, but asks all questions in one process, through
the same search that the command line calls. Loading the program and its model again for each one would take hours.
With `time` it measures how long one search takes in a program that stays loaded, the way its MCP server does.
Run it with the Python of the program: ~/.local/share/uv/tools/<name>/bin/python"""
import asyncio, json, pathlib, sys, time

sys.path.insert(0, "/versus")
from recall import notes, some, write_time

system = sys.argv[1]
cases = json.load(open("/data/questions.json"))
timing = sys.argv[2:] == ["time"]
cases = some(cases) if timing else [cases[i] for i in sorted(range(len(cases)), key=lambda i: i * 197 % len(cases))]
rows = []
at = pathlib.Path(f"/results/found-{system}.json")
found = json.loads(at.read_text()) if at.exists() and not timing else {}


def keep(case, text, start):
    if timing:
        return rows.append([round((time.perf_counter() - start) * 1000), len(text)])
    found[case["id"]] = notes(text)[:10]
    at.write_text(json.dumps(found, indent=0))


async def basic_memory():
    import basic_memory.mcp.tools  # noqa: F401, adds the tools to the server
    from basic_memory.mcp.server import mcp
    from fastmcp import Client
    async with Client(mcp) as client:
        names = [t.name for t in await client.list_tools()]
        tool = next(n for n in ("bm_search", "search_notes", "search") if n in names)
        for c in cases:
            if c["id"] not in found:
                start = time.perf_counter()
                r = await client.call_tool(tool, {"query": c["question"], "project": "notes"})
                keep(c, "\n".join(getattr(p, "text", "") for p in r.content), start)


def mempalace():
    from mempalace.config import MempalaceConfig
    from mempalace.searcher import search_memories
    for c in cases:
        if c["id"] not in found:
            start = time.perf_counter()
            r = search_memories(c["question"], MempalaceConfig().palace_path, n_results=10)
            keep(c, json.dumps(r, default=str), start)


asyncio.run(basic_memory()) if system == "basic-memory" else mempalace()
if timing:
    write_time(system + "-loaded", rows[1:])
