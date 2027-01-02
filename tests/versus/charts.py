#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""charts.py [<work folder>] : draws the two charts of the README from results/apps.json and results/recall.json,
for day and night, wide and phone. In the launch chart a second is a second: the bars fill as long as the apps took.
With a work folder it first gathers the two files from what box.sh left in <work folder>/results. Needs fonttools."""
import json, pathlib, statistics, sys
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

here = pathlib.Path(__file__).resolve().parent
root = here.parent.parent
out = root / "docs/pictures"
NAMES = {"zehin": "Zehin", "obsidian": "Obsidian", "zettlr": "Zettlr", "qownnotes": "QOwnNotes", "words": "Counting words", "qmd-query": "qmd",
         "basic-memory": "Basic Memory", "mempalace": "MemPalace", "avenox": "Avenox Beyin"}
LOOKS = {"day": dict(card="#ffdf3d", ink="#11161a", soft="#4b4416", mine="#11161a", other="#c2a51f", track="#f2cf2c"),
         "night": dict(card="#14647f", ink="#ffffff", soft="#c4dee7", mine="#ffdf3d", other="#5c9fb5", track="#1c7391")}
cuts, shapes = {}, {}


def cut(weight, width):
    if (weight, width) not in cuts:
        f = instantiateVariableFont(TTFont(root / "ui/fonts/Archivo.ttf"), {"wght": weight, "wdth": width})
        cuts[weight, width] = f, f.getGlyphSet(), f.getBestCmap()
    return cuts[weight, width]


def length(words, size, weight=400, width=100):
    f, glyphs, names = cut(weight, width)
    return sum(glyphs[names[ord(c)]].width for c in words) * size / f["head"].unitsPerEm


def text(words, x, y, size, ink, weight=400, width=100, right=False):
    """Text as outlines, because a picture on GitHub cannot bring a font along."""
    f, glyphs, names = cut(weight, width)
    s, at, line = size / f["head"].unitsPerEm, 0, ""
    if right:
        x -= length(words, size, weight, width)
    for c in words:
        if c != " ":
            line += f'<use href="#{shapes.setdefault((c, weight, width), f"g{len(shapes)}")}" x="{at:g}"/>'
        at += glyphs[names[ord(c)]].width
    return f'<g fill="{ink}" transform="translate({x:.1f} {y:.1f}) scale({s:.5f} -{s:.5f})">{line}</g>\n'


def outlines():
    s = ""
    for (c, weight, width), key in shapes.items():
        f, glyphs, names = cut(weight, width)
        pen = SVGPathPen(glyphs, ntos=lambda v: str(round(v)))
        glyphs[names[ord(c)]].draw(pen)
        s += f'<path id="{key}" d="{pen.getCommands()}"/>'
    return f"<defs>{s}</defs>"


def save(name, w, h, c, say, body, css=""):
    (out / f"{name}.svg").write_text(f"""<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}" role="img" aria-label="{say}">
<!-- This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->
<style>{css}</style>
{outlines()}
<path fill="{c['card']}" d="M0 0h{w}v{h}H0z"/>
{body}</svg>
""")


def bars(x, y, width, title, rows, c, names=92, thick=24, gap=7, timed=None, after=None, most=None):
    """rows: name, value, label, and with `after` one more text at the right edge."""
    edge = after or 0
    most = most or max(r[1] for r in rows)
    long = width - names - edge - max(length(r[2], 15, 650, 105) for r in rows) - 10
    s = "".join(text(t, x, y + 16 + 19 * i, 17 if i == 0 else 13, c["ink"] if i == 0 else c["soft"], 650 if i == 0 else 400, 112 if i == 0 else 100) for i, t in enumerate(title))
    y += 12 + 19 * len(title)
    for i, r in enumerate(rows):
        top, w, mine = y + i * (thick + gap), max(2, long * r[1] / most), r[0] == "Zehin"
        s += text(r[0], x, top + thick / 2 + 4.8, 14, c["ink"], 650 if mine else 400)
        d = f"M{x + names} {top}h{w:.1f}v{thick}h-{w:.1f}z"
        if timed:
            s += f'<path fill="{c["track"]}" d="{d}"/>\n'
        s += f'<path{f" class=t{i} style=transform-origin:{x + names}px" if timed else ""} fill="{c["mine"] if mine else c["other"]}" d="{d}"/>\n'.replace("class=t" + str(i), f'class="t{i}"').replace(f"style=transform-origin:{x + names}px", f'style="transform-origin:{x + names}px 0"')
        s += text(r[2], x + names + w + 8, top + thick / 2 + 5.2, 15, c["ink"], 650 if mine else 450, 105)
        if after:
            s += text(r[3], x + width, top + thick / 2 + 4.8, 14, c["ink"], 650 if mine else 400, right=True)
    return s


def apps():
    runs = json.load(open(here / "results/apps.json"))["launch"]
    middle = lambda key: {a: statistics.median(r[key] for r in runs if r["app"] == a) for a in dict.fromkeys(r["app"] for r in runs)}
    ms, mib = middle("ms"), middle("MiB")
    order = sorted(ms, key=ms.get)
    launch = [(NAMES[a], ms[a] / 1000, f"{ms[a] / 1000:.2f} s") for a in order]
    memory = [(NAMES[a], mib[a], f"{mib[a]:.0f} MiB") for a in sorted(mib, key=mib.get)]
    loop = max(7, max(r[1] for r in launch) + 3)
    css = "".join(f"@keyframes f{i}{{0%{{transform:scaleX(0)}}{r[1] / loop * 100:.2f}%,100%{{transform:scaleX(1)}}}}.t{i}{{animation:f{i} {loop:.1f}s linear infinite}}" for i, r in enumerate(launch)) + "@media(prefers-reduced-motion:reduce){[class]{animation:none}}"
    say = "From the start until the note is on the screen: " + ", ".join(f"{r[0]} {r[2]}" for r in launch) + ". Memory: " + ", ".join(f"{r[0]} {r[2]}" for r in memory) + "."
    for look, c in LOOKS.items():
        for kind, w, places in (("", 846, ((24, 20, 384), (440, 20, 384))), ("-phone", 380, ((18, 18, 344), (18, 210, 344)))):
            shapes.clear()
            body = bars(*places[0], ("Start", "until a note of 10,000 lines is there"), launch, c, timed=True) + bars(*places[1], ("Memory", "all processes, ten seconds later"), memory, c)
            save(f"apps{kind}-{look}", w, places[1][1] + 184, c, say, body, css)


def recall():
    """The dark part of a bar: the right note is named first. The whole bar: it is among the first five."""
    data = json.load(open(here / "results/recall.json"))
    share = lambda s, n: 100 * sum(any(0 < p <= n for p in q) for q in data[s]["found"].values()) / len(data[s]["found"])
    clock = lambda t: "none" if t is None else f"{t:.2f} s" if t < 0.095 else f"{t:.1f} s" if t < 9.95 else f"{t:.0f} s" if t < 99.5 else f"{t / 60:.1f} min"
    search = lambda s: clock(data[s].get("time while it stays loaded", data[s]["time"])["ms"] / 1000)
    ready = lambda s: clock(data[s]["seconds to get ready with 108 notes"])
    order = sorted(data, key=lambda s: share(s, 5), reverse=True)
    say = "How often the right note is named first, and among the first five. " + " ".join(f"{NAMES[s]}: {share(s, 1):.0f}% and {share(s, 5):.0f}%, getting ready {ready(s)}, one search {search(s)}." for s in order)
    for look, c in LOOKS.items():
        for kind, w, x, names, edge in (("", 846, 24, 124, 190), ("-phone", 380, 18, 104, 0)):
            shapes.clear()
            thick, gap, top = 24, 8, 92
            long = w - 2 * x - names - edge - 46
            body = text("Does it find the right note?", x, 36, 17, c["ink"], 650, 112)
            at = x if kind else x + names
            for words, fill in (("named first", "mine"), ("among the first five", "other")):
                body += f'<path fill="{c[fill]}" d="M{at} 58h12v12h-12z"/>' + text(words, at + 18, 69, 13, c["soft"])
                at += 18 + length(words, 13) + 20
            if edge:
                body += text("getting ready", w - x - 86, 69, 13, c["soft"], right=True) + text("one search", w - x, 69, 13, c["soft"], right=True)
            for i, s in enumerate(order):
                y, mine, five, one = top + i * (thick + gap), s == "zehin", share(s, 5), share(s, 1)
                weight = 650 if mine else 400
                body += text(NAMES[s], x, y + 16.8, 14, c["ink"], weight)
                body += f'<path fill="{c["other"]}" d="M{x + names} {y}h{long * five / 100:.1f}v{thick}h-{long * five / 100:.1f}z"/><path fill="{c["mine"]}" d="M{x + names} {y}h{long * one / 100:.1f}v{thick}h-{long * one / 100:.1f}z"/>\n'
                body += text(f"{one:.0f}%", x + names + long * one / 100 - 8, y + 17, 14, c["card"], 600, 105, right=True)
                body += text(f"{five:.0f}%", x + names + long * five / 100 + 8, y + 17.2, 15, c["ink"], 650 if mine else 450, 105)
                if edge:
                    body += text(ready(s), w - x - 86, y + 16.8, 14, c["ink"], weight, right=True) + text(search(s), w - x, y + 16.8, 14, c["ink"], weight, right=True)
            save(f"recall{kind}-{look}", w, top + len(order) * (thick + gap) + 14, c, say, body)


def gather(work):
    """Keeps the places of the right notes, not the notes and questions themselves. 0 is a right note that was not named."""
    lines = lambda what: [json.loads(l) for l in (work / f"results/{what}-final.jsonl").read_text().splitlines()]
    (here / "results").mkdir(exist_ok=True)
    (here / "results/apps.json").write_text("{\n" + ",\n".join(f'"{what}": [\n' + ",\n".join(map(json.dumps, lines(what))) + "\n]" for what in ("launch", "kill", "both")) + "\n}\n")
    right = {c["id"]: [n[5:-3] for n in c["notes"]] for c in json.load(open(work / "data/questions.json"))}
    rows = []
    for s in NAMES:
        found, time = work / f"results/found-{s}.json", work / f"results/time-{s}.json"
        if found.exists() and time.exists():
            named = json.load(open(found))
            places = {i: [named[i].index(n) + 1 if n in named[i] else 0 for n in right[i]] for i in right if i in named}
            loaded, ready = work / f"results/time-{s}-loaded.json", json.loads((work / "results/ready.json").read_text()).get(s)
            more = (f'"time while it stays loaded": {loaded.read_text()},\n' if loaded.exists() else "") + f'"seconds to get ready with 108 notes": {json.dumps(ready)},\n'
            rows.append(f'"{s}": {{"time": {time.read_text()},\n{more}"named": {statistics.mean(map(len, named.values())):.1f},\n"found": {json.dumps(places, separators=(",", ":"))}}}')
    (here / "results/recall.json").write_text("{\n" + ",\n".join(rows) + "\n}\n")


if __name__ == "__main__":
    if sys.argv[1:]:
        gather(pathlib.Path(sys.argv[1]))
    for draw, needs in ((apps, "apps"), (recall, "recall")):
        if (here / f"results/{needs}.json").exists():
            draw()
