# Comparing Zehin with others

These scripts made the comparisons in the [README](../../README.md). What was measured and how it came out is in [Measurements](../../docs/measurements.md). The results are in `results/`: for each question the place at which the right notes were named, and every single run of the apps.

Each program runs in a closed box with a home of its own, so nothing touches your notes, your settings or your screen. You need Linux with bubblewrap, sway, grim, wtype, ripgrep, Python with Pillow, Node and a graphics card. Take about 10 GB of room and two hours.

## The notes

Download [`longmemeval_oracle.json`](https://huggingface.co/datasets/xiaowu0162/longmemeval-cleaned) (SHA-256 `821a2034d219ab45846873dd14c14f12cfe7776e73527a483f9dac095d38620c`), then:

```sh
export WORK=~/versus                # an empty folder outside your notes
mkdir -p $WORK/data
python3 notes.py longmemeval_oracle.json $WORK/data/notes $WORK/data/questions.json
```

This makes 861 notes and 470 questions.

## Finding the right note

Put `zehin` into `$WORK/bin`. Install the others into their own boxes. `-n` opens the network, which is closed otherwise.

```sh
for b in zehin words qmd basic palace avenox; do ./box.sh $b cp -r /data/notes /home/me/notes; done

./box.sh -n qmd sh -c 'npm config set prefix ~/.local && npm i -g @tobilu/qmd@2.9.0 && qmd collection add ~/notes --name notes && qmd embed'
./box.sh -n basic sh -c 'uv tool install basic-memory==1.1.0 && basic-memory project add notes ~/notes --default && basic-memory reindex'
./box.sh -n palace sh -c 'uv tool install mempalace==3.12.1 && mempalace init ~/notes --yes < /dev/null; mempalace mine ~/notes'
```

Basic Memory left out 27 notes the first time. A second `basic-memory reindex` took them in, so look at `basic-memory project info notes` before you go on. Zehin only has to be told which folder it is: `./box.sh zehin zehin setup --folder /home/me/notes --agents claude --apply`.

[Avenox Beyin](https://github.com/avenoxai/avenoxbeyin) 3.46.0 goes into `$WORK/bin/avenox-346`:

```sh
./box.sh avenox sh -c 'python3 /programs/avenox-346/scripts/install_v3.py --vault ~/notes && cd ~/notes && python3 beyin.py sync'
```

Then ask:

```sh
./box.sh zehin python3 /versus/recall.py find zehin
./box.sh words python3 /versus/recall.py find words
./box.sh qmd node /versus/qmd.mjs
./box.sh basic /home/me/.local/share/uv/tools/basic-memory/bin/python /versus/loaded.py basic-memory
./box.sh palace /home/me/.local/share/uv/tools/mempalace/bin/python /versus/loaded.py mempalace
./box.sh avenox python3 /versus/recall.py find avenox
```

`recall.py time <system>` measures how long one answer takes on a quiet computer. `qmd.mjs time` and `loaded.py <system> time` do the same for a program that stays loaded. `ready.sh` measures how long each one takes to read 108 of the notes before it can answer.

## The note apps

Unpack Obsidian, Zettlr and QOwnNotes into `$WORK/bin/obsidian`, `zettlr` and `qownnotes`. Then, for each app, here for Zehin:

```sh
export ROUND=-final
./box.sh app-zehin python3 /versus/apps.py prepare zehin

NOTE="Long note.md" ./box.sh app-zehin python3 /versus/apps.py choose zehin    # only Zehin needs this
./box.sh app-zehin python3 /versus/apps.py launch zehin                        # five times, the apps in mixed order

NOTE=Saturday.md ./box.sh app-zehin python3 /versus/apps.py choose zehin       # only Zehin needs this
for N in 1 2 3 4 5; do export N
  ./box.sh app-zehin python3 /versus/apps.py kill zehin
  ./box.sh app-zehin python3 /versus/apps.py both zehin
done
```

Zehin opens the note you had open last, so `choose` opens the right one before. The others are told by their settings. `N` moves the moment of the kill and of the change from outside. Obsidian and Zettlr need `FLAGS=--no-sandbox`, because their own sandbox does not start inside the box.

Look at the pictures in `$WORK/results` before you believe a number. They show what was on the screen.

## The charts

```sh
python3 charts.py $WORK
```

This gathers the results into `results/` and draws the charts of the README. It needs fonttools.
