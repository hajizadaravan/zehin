# Measurements

Every number on the [front page](../README.md) comes from here. The people who make Zehin ran these tests, so the scripts, the results of every single run and the steps to repeat them are in [tests/versus](../tests/versus/README.md).

Everything except [Zehin alone](#zehin-alone) ran on 2 January 2027, on one computer: Intel Core i5-11400, 16 GB of RAM, NVIDIA GeForce RTX 3070 Ti, Arch Linux. Zehin was version 0.1.2701.84-alpha.

## Finding the right note

**What was asked.** [LongMemEval](https://github.com/xiaowu0162/LongMemEval) is a public test with questions about earlier conversations, and it says which conversations hold the answer. We made one note out of each conversation: 861 notes, 12 MB. Every program got the same folder and the same 470 questions, word for word. The 30 questions of the test that have no answer were left out.

**What counts.** Whether a note with the answer is the first one named, among the first three, or among the first five. Some answers need several notes: *all in five* counts only if every one of them is there.

|  | First | First three | First five | All in five |
|---|---:|---:|---:|---:|
| Avenox Beyin | 55.3% | 74.3% | **80.9%** | **57.0%** |
| qmd | 42.8% | 73.8% | 79.6% | 51.1% |
| **Zehin** | **61.3%** | **77.2%** | 78.7% | 50.2% |
| MemPalace | 54.5% | 73.2% | 78.3% | 50.9% |
| Basic Memory | 54.3% | 72.3% | 77.9% | 54.9% |
| Counting words | 40.6% | 57.4% | 63.4% | 41.1% |

How much of this is chance? With 470 questions, a difference of two or three points says nothing. Counted question by question:

- **First:** Zehin is ahead of every other program by more than chance (p = 0.007 or less in a sign test).
- **First five:** no difference between Zehin and the other four memory tools is larger than chance. Only counting words is clearly behind.
- **All in five:** Avenox Beyin and Basic Memory are better than Zehin by more than chance (p = 0.001 and 0.03). MemPalace and qmd are level with it.

**These are conversations, not anybody's own notes.** They are long, in English, and written by people and a chatbot. Short notes in your own words, or in another language, can come out differently. The scores are also not the LongMemEval scores that some of these projects publish: there, each question is asked against its own small set of conversations, and here against all of them.

### By kind of question

Among the first five, in percent:

|  | Questions | Avenox Beyin | qmd | **Zehin** | MemPalace | Basic Memory | Counting words |
|---|---:|---:|---:|---:|---:|---:|---:|
| Something the person said | 64 | 80 | 75 | 80 | 73 | 73 | 59 |
| Something the chatbot said | 56 | 100 | 100 | 100 | 100 | 100 | 82 |
| What the person likes | 30 | 43 | 53 | 17 | 40 | 33 | 7 |
| A fact that changed later | 72 | 94 | 99 | 97 | 93 | 97 | 83 |
| Spread over several conversations | 121 | 76 | 75 | 79 | 78 | 75 | 56 |
| When something happened | 127 | 79 | 72 | 73 | 72 | 72 | 66 |

Some questions ask for advice, and the right answer depends on what the person likes. They share few words with the note that says so. Zehin compares words and not meaning, and is the weakest of the memory tools there. There are only 30 such questions, so take the numbers in that row as rough.

### What it takes

|  | First reading, 108 notes | One search, started anew | One search, staying loaded | To read | On the disk |
|---|---:|---:|---:|---:|---:|
| Avenox Beyin | 1.7 s | 0.48 s |  | 7.0 thousand characters | 31 MB |
| qmd | 21.4 s | 2.9 s | 2.9 s | 2.7 thousand characters | 0.9 GB, and 2.3 GB of models |
| **Zehin** | 1.3 s | 0.11 s |  | 3.8 thousand characters | 14 MB |
| MemPalace | 3.1 min | 2.2 s | 0.12 s | 4.7 thousand characters | 0.4 GB, and 0.2 GB for its model |
| Basic Memory | 2.3 min | 8.3 s | 0.13 s | 2.9 thousand characters | 0.4 GB, and 0.1 GB for its model |
| Counting words | nothing to do | 0.03 s |  | 0.4 thousand characters | none |

*One search* is the middle one of twenty different questions, asked one after another. Zehin, Avenox Beyin and counting words are started anew for each. qmd, Basic Memory and MemPalace can also stay loaded as a server for agents, and the front page shows that time, because it is the better one for them. *First reading* is how long it took to get ready for the first answer with 108 of the 861 notes (1.5 MB). For Zehin that is its setup and the first search, which makes the index on the way. *To read* is the length of one answer, which the agent pays for in tokens. *On the disk* leaves out the notes, the index, and Python, Node or Qt.

With all 861 notes, qmd needed four minutes, and Basic Memory and MemPalace more than half an hour each. Other programs were running at the time, so these three are only a rough guide.

### How each one was asked

| Program | Version | How |
|---|---|---|
| Zehin | 0.1.2701.84-alpha | `zehin find "<question>"` |
| Counting words | ripgrep 16.0.0 | no memory tool: each word of the question is looked up with `rg`, and the note with most of them comes first |
| qmd | 2.9.0 | `query`, the way with all three models, which its README calls the best one. Asked through its library, so that the models are loaded once |
| Basic Memory | 1.1.0 | its `search` tool with default settings, through its own MCP server |
| MemPalace | 3.12.1 | its search with ten results. It returns passages, so ten results are 5.3 different notes on average |
| Avenox Beyin | 3.46.0 | `beyin.py context "<question>" --compact-json`, which names five notes |

Zehin stops when the rest does not fit the question, and names three notes on average. The others fill their list. This costs Zehin points in *all in five* and saves the agent reading.

qmd also has a `search` command for keywords. It wants every word of the question to be in the note, so whole questions are not what it is for: it put the right note among the first five for 15% of them.

## Note apps

Zehin, [Obsidian](https://obsidian.md) 1.15.1, [QOwnNotes](https://www.qownnotes.org) 27.1.0 and [Zettlr](https://www.zettlr.com) 4.11.1 opened the same folder: the 861 notes from above, one note of 10,000 lines and one short note. All four keep notes as files. QOwnNotes colours the Markdown, the other three show it formatted while you write. Each had fresh settings, no plugins and no network, and a screen of its own, 1920 × 1080 at 60 Hz. Two things were adjusted: QOwnNotes got the notes without their folders, because it lists one folder at a time, and autosave was turned on in Zettlr, where it is off until you choose it.

### Start and memory

The clock starts with the command and stops at the first picture of the window in which the long note looks as it does twelve seconds later. The pictures are 16 to 17 ms apart. Memory is counted ten seconds after the start, over all processes of the app. A page that several processes share is divided among them (PSS), and swapped memory counts.

| Median of five | Start | fastest to slowest | Memory | lowest to highest |
|---|---:|---:|---:|---:|
| **Zehin** | 0.66 s | 0.64 to 0.66 | 127 MiB | 126 to 127 |
| Obsidian | 0.98 s | 0.94 to 1.01 | 481 MiB | 479 to 484 |
| QOwnNotes | 3.89 s | 3.23 to 5.95 | 172 MiB | 170 to 178 |
| Zettlr | 7.49 s | 7.44 to 8.26 | 778 MiB | 705 to 787 |

Zehin slides the page into place when it opens, and the time includes that movement. Zettlr indexes the whole folder before it shows its window, so it would be quicker with fewer notes.

Obsidian is the closest in what it does, and it does more: a graph, a canvas, plugins. Some of the memory goes into that, and some into the browser it is built on.

### Killed in the middle of a word

A script types 302 to 366 characters into the short note, one every 60 ms, with a short pause after each word and 1.2 seconds after every eighth, because some apps save only in a pause. A tenth of a second after the last character it kills the app with `kill -9`. Then it opens the app again, waits twelve seconds and counts what is missing at the end. Five runs each.

| Characters missing at the end | 302 typed | 321 typed | 337 typed | 355 typed | 366 typed |
|---|---:|---:|---:|---:|---:|
| **Zehin** | 0 | 0 | 0 | 0 | 0 |
| Obsidian | 5 | 0 | 15 | 6 | 17 |
| Zettlr | 5 | 24 | 40 | 6 | 17 |
| QOwnNotes | 83 | 22 | 14 | 42 | 69 |

In Zehin, too, the note on the disk was behind: 1 to 24 characters were not in it yet when the app was killed. But every change also goes into a draft of its own, and comes back from there when the folder is opened. Obsidian saves often and comes close. QOwnNotes saves at fixed intervals of some seconds, so it depends on luck. In Zettlr it depends on how long ago you last paused, and with its autosave off, as it comes, everything since the last Ctrl+S is gone.

### Another program changes the note while you type

While the script types 33 words at the end of the short note in the same way, `sed` changes a time in its table from 21:30 to 22:00, after 2.5, 3.5, 4.5, 6 or 7.5 seconds.

| | Typed words and the new time both in the note | What happened otherwise |
|---|---:|---|
| **Zehin** | 5 of 5 | |
| Obsidian | 5 of 5 | |
| Zettlr | 1 of 5 | four times it asked whether to keep the text in the editor or to load the file |
| QOwnNotes | 0 of 5 | four times it saved over the new time without a word, once it asked |

A question is not a loss by itself: the person decides, and gives up one of the two changes. The script typed on while the question was open, and those words went nowhere.

## Zehin alone

These numbers are older and come from version 0.1.2701.69-alpha, on the same computer.

When you reopen a folder, Zehin keeps the text of each tab and reads the Markdown when you visit the tab. Medians of five runs on a 200 Hz screen, memory 1.85 seconds after the start:

| Folder | Open tabs | First text | RAM |
| --- | --- | ---: | ---: |
| 908 notes | 1 × 100 lines | 283 ms | 110.5 MiB |
| 908 notes | 1 × 10,000 lines | 309 ms | 120.2 MiB |
| 908 notes | 8 × 10,000 lines | 327 ms | 139.5 MiB |
| 10,000 notes | 1 × 10,000 lines | 320 ms | 125.0 MiB |

On a 200 Hz monitor, Zehin dropped no frames in three [scrolling tests](../tests/bench/bench.cpp) with a note of 10,000 lines. The median time to the next frame was 1.7 ms after typing a letter and 4.4 ms after resizing the window.

## Not measured

- **Windows and Mac.** Everything ran on Linux.
- **Joplin, Notion, Anytype, SiYuan** and others that keep notes in a database, in a format of their own or on a server. They cannot work in the same folder of files. **Logseq** can open Markdown files, but treats them as outlines; we did not try it.
- **Claude's and Codex's own memory**, mem0, Letta, Zep and other memories that need a model or a server to write things down. Here only the search was compared.
- **Whether an agent gives better answers.** Finding the note is the first half. What the model makes of it was not measured.
- **Obsidian with plugins.** They add features, and some add a better search.
