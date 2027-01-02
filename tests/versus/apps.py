#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""apps.py prepare <app>   a folder of 861 notes and one of 10,000 lines, and settings that skip the first questions
apps.py launch <app>    time until the long note is on the screen, memory ten seconds after the start
apps.py kill <app>      types into the short note, kills the app right after the last key, opens it again and reads the note
apps.py both <app>      changes a line of the note from outside while the app types into it
apps.py look <app>      starts the app and leaves a picture, to check the settings

Every call starts one app on an invisible screen of its own, 1920 x 1080 at 60 Hz, and adds one line to
/results/<what>$ROUND.jsonl. Needs sway, grim, wtype and Pillow. Runs inside box.sh, with the programs in /programs."""
import io, json, os, pathlib, random, re, shutil, signal, subprocess, sys, time

HOME = pathlib.Path("/home/me")
NOTES = HOME / "Notes"
LONG, SHORT = "Long note.md", "Saturday.md"
N = int(os.environ.get("N") or 1)  # 1 to 5: each run kills or changes at another moment
ELECTRON = ["--ozone-platform=wayland", "--password-store=basic", *os.environ.get("FLAGS", "").split()]
WORDS = "the quick boat came in late and nobody had lit the lamp on the pier so we waited there with cold tea until one of them saw us".split()
START = """# Saturday

| Film | Starts | Seats left |
| --- | ---: | ---: |
| Playtime | 19:00 | 12 |
| The Cloth Peddler | 21:30 | 31 |

- [x] Print the programme
- [ ] Warm up the projector

Notes from the evening:
"""


def put(at, text):
    at = HOME / at
    at.parent.mkdir(parents=True, exist_ok=True)
    at.write_text(text if isinstance(text, str) else json.dumps(text))


def zehin(note):
    put(".config/zehin/settings.json", {"language": "en", "theme": "day"})
    return ["/programs/zehin", str(NOTES)]


def obsidian(note):
    put(".config/obsidian/obsidian.json", {"vaults": {"a" * 16: {"path": str(NOTES), "ts": 1767170000000, "open": True}}, "updateDisabled": True})
    leaf = lambda key, kind, state: {"id": key, "type": "leaf", "state": {"type": kind, "state": state}}
    put("Notes/.obsidian/workspace.json", {
        "main": {"id": "1", "type": "split", "children": [{"id": "2", "type": "tabs", "children": [leaf("3", "markdown", {"file": note, "mode": "source", "source": False})]}], "direction": "vertical"},
        "left": {"id": "4", "type": "split", "children": [{"id": "5", "type": "tabs", "children": [leaf("6", "file-explorer", {"sortOrder": "alphabetical"})]}], "direction": "horizontal", "width": 300}, "active": "3"})
    return ["/programs/obsidian/electron", "/programs/obsidian/app.asar", *ELECTRON]


def zettlr(note):
    # It saves by itself only if that is turned on. Here it is, in the quickest of its two ways.
    put(".config/Zettlr/config.json", {"version": "4.11.1", "openPaths": [str(NOTES)], "app": {"openFiles": [], "openWorkspaces": [str(NOTES)]}, "appLang": "en-US", "editor": {"autoSave": "immediately"}, "darkMode": False, "autoDarkMode": "off", "checkForUpdates": False, "system": {"checkForUpdates": False}})
    return ["/programs/zettlr/Zettlr", *ELECTRON, str(NOTES / note)]


def qownnotes(note):
    # It opens the note that was changed last.
    os.utime(NOTES / note)
    if not (HOME / ".config/PBE/QOwnNotes.conf").exists():
        put(".config/PBE/QOwnNotes.conf", f"""[General]
notesPath={NOTES}
initialSetupFinished=true
guiFirstRunInit=true
currentNoteFolderId=1
disableAutomaticUpdateDialog=true
[appMetrics]
notificationShown=true
disableTracking=true
disableAppHeartbeat=true
[noteFolders]
1\\id=1
1\\name=Notes
1\\localPath={NOTES}
size=1
""")
    return ["/programs/qownnotes/AppRun", "--allow-multiple-instances"]


APPS = {f.__name__: f for f in (zehin, obsidian, zettlr, qownnotes)}


def tree(root):
    kids = {}
    for p in filter(str.isdigit, os.listdir("/proc")):
        try:
            kids.setdefault(int(open(f"/proc/{p}/stat").read().rsplit(")", 1)[1].split()[1]), []).append(int(p))
        except OSError:
            pass
    all_ = [root]
    for p in all_:
        all_ += kids.get(p, [])
    return all_


def memory(pids):
    total = 0
    for p in pids:
        try:
            total += sum(int(l.split()[1]) for l in open(f"/proc/{p}/smaps_rollup") if l.startswith(("Pss:", "SwapPss:")))
        except OSError:
            pass
    return round(total / 1024)


def picture(where=None):
    from PIL import Image
    return Image.open(io.BytesIO(subprocess.run(["grim", "-t", "ppm", *(["-g", where] if where else []), "-"], capture_output=True).stdout))


def start(app, note):
    return subprocess.Popen(APPS[app](note), stdout=open(HOME / "app.log", "a"), stderr=subprocess.STDOUT, start_new_session=True)


def stop(process, how=signal.SIGTERM):
    for p in tree(process.pid)[::-1] if how == signal.SIGTERM else tree(process.pid):
        try:
            os.kill(p, how)
        except OSError:
            pass
    try:
        process.wait(5)
    except subprocess.TimeoutExpired:
        stop(process, signal.SIGKILL)


def keys(*a):
    subprocess.run(["wtype", *a], check=True)


def text_to_type(seconds):
    """Numbered words, so that a missing one can be told from a repeated one."""
    dice, out = random.Random(4), ""
    n = 0
    while len(out) < seconds * 1000 / 60:
        n += 1
        out += f"{dice.choice(WORDS)}{n} "
    return out.strip()


def typing(words):
    """Like a person: a short pause after each word and a longer one after every eighth. Some apps save only in a pause."""
    parts = re.findall(r"\S+\s*", words)
    return ["wtype", "-d", "60"] + [x for n, w in enumerate(parts, 1) for x in (w, *([] if n == len(parts) else ["-s", "1200" if n % 8 == 0 else "100"]))]


def settled(limit=90):
    """Waits until a window fills the screen and nothing in it has moved for two seconds."""
    from PIL import ImageChops, ImageStat
    begin = since = time.time()
    last = None
    while time.time() - begin < limit:
        now = picture().convert("L")
        filled = min(now.getpixel(p) for p in ((960, 4), (1900, 1072), (960, 1072))) > 30
        small = now.resize((480, 270))
        if not filled or last is None or ImageStat.Stat(ImageChops.difference(small, last)).mean[0] > 0.3:
            since, last = time.time(), small
        elif time.time() - since > 2:
            return
        time.sleep(0.1)
    picture().save("/results/stuck.png")
    sys.exit("the screen did not come to rest, see stuck.png")


def into(app):
    """The cursor at the end of the short note."""
    settled()
    time.sleep(3)
    end = lambda: (keys("-M", "ctrl", "-k", "End", "-m", "ctrl"), time.sleep(0.5))
    if app != "qownnotes":
        return end()
    # It starts in the search field or in the list. The line number at the bottom right tells when it is in the note.
    place = lambda: picture("1700,1050 220x30").tobytes()
    first = place()
    for way in (["-k", "Return"], ["-k", "Tab", "-s", "200", "-k", "Return"], ["-k", "Down", "-s", "200", "-k", "Return"]):
        keys(*way)
        time.sleep(0.5)
        end()
        if place() != first:
            return
    sys.exit("could not get into the note")


def note_now(app):
    return (NOTES / SHORT).read_text()


def launch(app):
    """Photographs the middle of the screen until twelve seconds have passed. The note is there in the first
    picture that looks like the last one. A start screen is not a note."""
    from PIL import ImageChops, ImageStat
    begin = time.time()
    p = start(app, LONG)
    looks, row = [], {"app": app}
    while time.time() - begin < 12:
        now = time.time()
        looks.append((now - begin, picture("700,350 600x500").convert("L")))
        if "MiB" not in row and now - begin > 10:
            pids = tree(p.pid)
            row |= {"MiB": memory(pids), "processes": len(pids)}
    end = looks[-1][1]
    if ImageStat.Stat(end).stddev[0] < 18:
        sys.exit("there is no text on the screen")
    row["ms"] = next(round(t * 1000) for t, look in looks if ImageStat.Stat(ImageChops.difference(look, end)).mean[0] < 4)
    row["ms between two looks"] = round(12000 / len(looks))
    picture().save(f"/results/launch-{app}.png")
    stop(p)
    return row


def kill(app):
    (NOTES / SHORT).write_text(START)
    p = start(app, SHORT)
    into(app)
    words = text_to_type(17 + N)
    subprocess.run(typing(words), check=True)
    time.sleep(0.1)
    picture().save(f"/results/typed-{app}.png")
    stop(p, signal.SIGKILL)
    put("killed.json", {"words": words, "on disk": note_now(app)})


def reopen(app):
    """The second half of `kill`, on a new screen: Electron apps close at once on a screen that wtype has typed on before."""
    p = start(app, SHORT)
    settled()
    time.sleep(12)  # Obsidian puts text back some seconds after it has opened
    picture().save(f"/results/kill-{app}.png")
    stop(p)
    words, on_disk = json.loads((HOME / "killed.json").read_text()).values()
    after = note_now(app)
    kept = lambda text: len(os.path.commonprefix([words, text.partition("evening:")[2].lstrip()]))
    return {"app": app, "typed": len(words), "lost in the file": len(words) - kept(on_disk), "lost after opening again": len(words) - kept(after), "start of the note kept": after.startswith(START.rstrip())}


def both(app):
    (NOTES / SHORT).write_text(START)
    before = set(NOTES.iterdir())
    p = start(app, SHORT)
    into(app)
    words = text_to_type(12)
    hand = subprocess.Popen(typing(words))
    wait = (0, 2.5, 3.5, 4.5, 6, 7.5)[N]
    time.sleep(wait)
    subprocess.run(["sed", "-i", "s/21:30/22:00/", str(NOTES / SHORT)], check=True)
    hand.wait()
    time.sleep(1)
    picture().save(f"/results/both-{app}.png")
    time.sleep(14)  # QOwnNotes saves every ten seconds
    stop(p)
    time.sleep(0.5)
    after = note_now(app)
    left = [w for w in words.split() if w not in after]
    return {"app": app, "changed after s": wait, "typed": len(words), "words": len(words.split()), "words missing": len(left), "outside change kept": "22:00" in after and "21:30" not in after,
            "new files": sorted(f.name for f in set(NOTES.iterdir()) - before if f.suffix == ".md")}


def choose(app):
    """Opens a note by its name and closes the app. Zehin shows the last note again."""
    note = os.environ.get("NOTE", LONG)
    p = start(app, note)
    time.sleep(3)
    keys("-M", "ctrl", "p", "-m", "ctrl")
    time.sleep(0.5)
    keys(note.removesuffix(".md"))
    time.sleep(1)
    keys("-k", "Return")
    time.sleep(2)
    picture().save(f"/results/choose-{app}.png")
    stop(p)
    return {"app": app, "chosen": note}


def look(app):
    p = start(app, os.environ.get("NOTE", LONG))
    time.sleep(float(os.environ.get("WAIT", "7")))
    picture().save(f"/results/look-{app}.png")
    pids = tree(p.pid)
    row = {"app": app, "MiB": memory(pids), "processes": len(pids)}
    stop(p)
    return row


def prepare(app):
    shutil.rmtree(NOTES, ignore_errors=True)
    shutil.copytree("/data/notes", NOTES)
    if app == "qownnotes":  # lists one folder at a time
        for f in list(NOTES.rglob("*.md")):
            f.rename(NOTES / f.name)
        for d in list(NOTES.iterdir()):
            d.is_dir() and d.rmdir()
    lines = []
    for f in sorted(NOTES.rglob("*.md")):
        lines += f.read_text().split("\n")
        if len(lines) >= 10000:
            break
    (NOTES / LONG).write_text("\n".join(lines[:10000]) + "\n")
    (NOTES / SHORT).write_text(START)
    print(app, sum(1 for _ in NOTES.rglob("*.md")), "notes, the long one has", (NOTES / LONG).stat().st_size, "bytes")


def main(what, app):
    if what == "prepare":
        return prepare(app)
    if os.environ.get("ON_SCREEN"):
        try:
            row = globals()[what](app)
            row and print(json.dumps(row), flush=True)
            if row and what not in ("look", "choose"):
                with open(f"/results/{'kill' if what == 'reopen' else what}{os.environ.get('ROUND', '')}.jsonl", "a") as f:
                    f.write(json.dumps(row) + "\n")
        finally:
            subprocess.run(["swaymsg", "exit"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        return
    run = pathlib.Path("/tmp/run")
    run.mkdir(mode=0o700, exist_ok=True)
    # wtype keeps a keyboard there, otherwise the apps believe that nobody has one.
    (run / "sway.conf").write_text(f"""xwayland disable
default_border none
output HEADLESS-1 mode --custom 1920x1080@60Hz
exec wtype -s 900000 -k Shift_L
exec sh -c "sleep 0.5; exec python3 {__file__} {what} {app} > /tmp/run/out 2>&1"
""")
    env = dict(os.environ, ON_SCREEN="1", XDG_RUNTIME_DIR=str(run), WLR_BACKENDS="headless", WLR_LIBINPUT_NO_DEVICES="1", WLR_RENDERER="gles2",
               WLR_RENDER_DRM_DEVICE=os.environ.get("GPU", "/dev/dri/renderD128"), QT_QPA_PLATFORM="wayland")
    subprocess.run(["timeout", "300", "dbus-run-session", "--", "sway", "--unsupported-gpu", "-c", str(run / "sway.conf")], env=env, stdout=open(run / "sway.log", "w"), stderr=subprocess.STDOUT)
    said = (run / "out").read_text().strip() if (run / "out").exists() else (run / "sway.log").read_text()[-1500:]
    print(said, end="\n" if said else "")
    if what == "kill" and not said:
        shutil.rmtree(run)
        main("reopen", app)


if __name__ == "__main__":
    main(*sys.argv[1:])
