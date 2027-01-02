# Architecture

## Parts

```
ui/        QML    windows, panels, settings
app/       C++    open folder, tabs, folder tree, settings file
editor/    C++    text layout, painting, cursor, input, screen readers
crates/ffi    Rust plain C interface, zehin.h
crates/agent  Rust the zehin command, agents' events, the opening page
crates/memory Rust roles, line authors, journal, dated entries
crates/core   Rust files, Markdown, undo, merging, recovery, trash
```

Each part knows only the ones below it. The core has never heard of Qt, so a command-line tool or a phone app can use it as it is. The editor reports a successful save on the disk worker, while it still holds the memory folder lock.

## The editor

A long note stays fast because only the lines on the screen are laid out. For the rest the editor keeps an estimated height and corrects it when the line comes into view. A resize or a keystroke therefore costs the same in a note of ten lines and one of ten thousand.

The core splits a note into lines and tells the editor what each one is: heading, task, table row, code. The editor hides the Markdown signs on every line except the one with the cursor, and in a table in every cell except that one. Positions are a line and a column, and columns are counted in UTF-16 units because Qt counts that way.

## What moves

Everything is at its new place, readable and clickable, in the first frame. Only the picture arrives later: a position in the layout never waits for an animation. Smooth wheel scrolling is the exception. It moves the scroll position itself and stops on input so a click lands on what was visible.

`Style` holds the one curve and the durations, and `Style.moves` says whether anything may move. A moving picture is worked out from a progress between 0 and 1, and that progress counts as 1 while `moves` is false. So turning animations off also stops what is under way. `Arrival` brings something in from a side, `Glide` is the sheet that slides from one row or tab to another. `tests/app/tst_motion.cpp` goes through every change with animations on and off; a new one belongs in its list.

## From a keystroke to the file

1. The text changes in memory and on the screen.
2. The change goes into a recovery journal. On Linux the first copy is in memory-backed storage, so typing never waits for a disk. A second copy follows on the disk, for a power cut.
3. Half a second after the last keystroke, three seconds at the latest, a background thread compares the file with the version Zehin last saw.
4. If nothing else touched it, the new text is written to a temporary file which then takes the note's place. A crash leaves the old file or the new one, never half of each.
5. The journal is cleared.

If the file did change in the meantime, the two texts are merged against the last version both had in common. Changes in different places are combined, and a short message says that it happened. Where both touch the same words, the note keeps what you typed and the outside version is saved beside it. Lines nobody touched keep their exact bytes, line endings and trailing spaces included.

## On disk

In the folder with the notes:

| | |
|---|---|
| `*.md` | the notes |
| `.zehin/memory.json` | optional names and folders for [memory](memory.md) |
| `.trash/` | deleted notes and folders |
| `.zehin/trash.json` | where each of them came from |

Outside it, on Linux:

| | |
|---|---|
| `~/.config/zehin/settings.json` | settings and shortcuts |
| `~/.local/state/zehin/` | recovery journals, open tabs, recent folders |
| the same folder | the last 8 saved versions of each note; one that holds text another program removed stays for a month, up to 40 of them |
| `search-…/` in the same folder | the search index, made again from the notes when it is missing or damaged |
| `search-….agents/` in the same folder | the same without the folders that are hidden from agents, if there are any |
| `memory/` in the same folder | active folder, project locations, session records, line history and the rules you accepted |

Nothing outside the notes folder is needed to read the notes. The local history contains copies of earlier text, including text you removed from a note. Keep it as private as the notes.

## Line history

The first time memory opens a folder it records the existing lines as yours. On each change it follows unchanged runs of lines, then looks for moves among the removed lines. A new copy belongs to the writer. This can be ambiguous when the same sentence occurs several times. Each change records the old and new text. Very long notes with thousands of scattered changes are compared by pairing equal lines in order, which is less exact and much faster.

A write is put aside under its request id before the note is touched, and crossed off after. Whoever opens the memory next finishes what is left, each entry on its own, so one that fails does not hold up the others. The file an agent's write leaves beside a note when it is killed has its own name, `.zehin-entry-…`, and the editor does not take it for somebody's change.

An agent's step has a beginning and an end, and Zehin compares the folder at both. If steps of two sessions overlap, a changed line belongs to a session only if its own command contains that line, or the words in which it differs from the line it replaced.

All of this happens under one lock per folder. Nobody waits longer than a few seconds for it, and the editor only for a moment: a save always goes through. What you typed while an agent had the lock is put aside and signed by whoever has the lock next. Git and the search run before the lock is taken. Notes and their journal are forced to the drive. Everything else can be made again and is only renamed into place.

## Search

The index knows, for every word, the lines it stands in, and for every note, the links it holds. It lives on disk in 128 files; memory keeps only a small table of contents. After a note changes, the one file that holds it is written again. Reading, searching and writing happen on a worker thread, and a newer question cancels the older one. Another process may use the same index at the same time.

`zehin find` uses the same index. It ranks single lines and does not ask for every word. It weighs a word by how few notes contain it. A title, heading or table header can supply the context for a match. Each passage is checked against the file before display, so a stale index cannot quote a line the owner just removed.

A link leads to the same note whether you click it or see it in the list of links to a note: both ask the same code in `crates/core/src/search/links.rs`.

## Folders open twice

A folder is open in one window at a time. Opening it again brings that window to the front.

## Tests

The core is tested in Rust, including being killed in the middle of a save. The editor and the windows are tested by typing and clicking in them, drawn to memory. `zehin-bench` measures the limits listed in [AGENTS.md](../AGENTS.md).
