#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""recall.py find <system> [every nth question] [at the same time]
recall.py time <system> [how many questions]
recall.py table

`find` asks every question of questions.json the way the README of the system
tells an agent to, and writes down the first notes of each answer. `time` asks
some of them again one after another, with nothing else running, and measures
the time and the length of what an agent would have to read.
Runs inside box.sh."""
import collections, concurrent.futures, json, os, pathlib, re, statistics, string, subprocess, sys, time

NOTES = "/home/me/notes"
NAME = re.compile(r"\d{4}-\d\d-\d\d [0-9a-f]{6}(?=\.md)")
COMMON = set("""a about after again all also am an and any are as at be because been before being but by can could did do does
doing during each few for from further had has have having he her here him his how i if in into is it its just last many me more
most much my name new no not now of on once one only or other our out own same she should so some such than that the their them
then there these they this those through to told took too under until up use used using very was we were what when where which
while who whom why will with would you your recently currently total since remind mentioned previous conversation""".split())


def grep(question):
    """Without any memory system: look for each word, the note with most of them comes first."""
    words = {w.strip(string.punctuation).lower() for w in question.replace("'s", " ").split()}
    score = collections.Counter()
    for w in sorted(words - COMMON - {""}):
        out = subprocess.run(["rg", "-ilwF", "--", w, NOTES], capture_output=True, text=True).stdout
        score.update(out.split("\n")[:-1])
    return "\n".join(f"{n} {f}" for f, n in sorted(score.items(), key=lambda x: (-x[1], x[0]))[:10])


def run(*command, cwd=NOTES):
    r = subprocess.run(command, cwd=cwd, capture_output=True, text=True)
    if r.returncode:
        sys.exit(f"{command}: {r.stderr[-600:]}")
    return r.stdout


SYSTEMS = {
    "zehin": ["zehin", "find", "{}"],
    "words": grep,
    "qmd-search": ["qmd", "search", "{}"],
    "qmd-query": ["qmd", "query", "{}"],
    "basic-memory": ["basic-memory", "tool", "search", "{}"],
    "mempalace": ["mempalace", "search", "{}"],
    "avenox": ["python3", "beyin.py", "context", "{}", "--compact-json"],
}


def ask(system, question):
    how = SYSTEMS[system]
    return how(question) if callable(how) else run(*[a.replace("{}", question) for a in how])


def notes(text):
    """The notes in the order in which the answer names them."""
    return list(dict.fromkeys(NAME.findall(text)))


def find(system, every=1, workers=4):
    """Goes on where it stopped, because some systems need an hour. The order is spread over the whole list."""
    at = pathlib.Path(f"/results/found-{system}.json")
    found = json.loads(at.read_text()) if at.exists() else {}
    cases = json.load(open("/data/questions.json"))
    cases = [cases[i] for i in sorted(range(len(cases)), key=lambda i: i * 197 % len(cases))[::every]]
    cases = [c for c in cases if c["id"] not in found]
    with concurrent.futures.ThreadPoolExecutor(workers) as pool:
        for c, text in zip(cases, pool.map(lambda c: ask(system, c["question"]), cases)):
            found[c["id"]] = notes(text)[:10]
            at.write_text(json.dumps(found, indent=0))
    table([system])


def some(cases, count=21):
    """The questions that are timed. The first one warms up and does not count."""
    return cases[:: len(cases) // count][:count]


def timed(system, count=21):
    rows = []
    for c in some(json.load(open("/data/questions.json")), count):
        start = time.perf_counter()
        text = ask(system, c["question"])
        rows.append([round((time.perf_counter() - start) * 1000), len(text)])
    write_time(system, rows[1:])


def write_time(system, rows):
    r = {"ms": statistics.median(a for a, _ in rows), "slowest ms": max(a for a, _ in rows), "characters": statistics.median(b for _, b in rows), "asked": len(rows)}
    json.dump(r, open(f"/results/time-{system}.json", "w"))
    print(system, r)


def table(systems=None):
    cases = json.load(open("/data/questions.json"))
    for system in systems or SYSTEMS:
        at = pathlib.Path(f"/results/found-{system}.json")
        if not at.exists():
            continue
        found = json.load(open(at))
        rows = [(c, [n[5:-3] for n in c["notes"]], found[c["id"]]) for c in cases if c["id"] in found]
        share = lambda test, some=rows: f"{100 * sum(bool(test(r)) for r in some) / len(some):5.1f}"
        print(f"{system:13} {len(rows)} questions  first {share(lambda r: any(n in r[1] for n in r[2][:1]))}"
              f"  in 3 {share(lambda r: any(n in r[1] for n in r[2][:3]))}  in 5 {share(lambda r: any(n in r[1] for n in r[2][:5]))}"
              f"  all in 5 {share(lambda r: all(n in r[2][:5] for n in r[1]))}  notes named {statistics.mean(len(r[2]) for r in rows):.1f}")
        for kind in sorted({c["kind"] for c, *_ in rows}):
            some = [r for r in rows if r[0]["kind"] == kind]
            print(f"   {kind:26}{len(some):4}  in 5 {share(lambda r: any(n in r[1] for n in r[2][:5]), some)}")


if __name__ == "__main__":
    what, rest = sys.argv[1], sys.argv[2:]
    {"find": find, "time": timed, "table": table}[what](*rest[:1], *map(int, rest[1:])) if rest else table()
