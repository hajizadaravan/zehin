<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/pictures/zehin-night.svg">
    <img alt="Zehin" src="docs/pictures/zehin-day.svg" height="52">
  </picture>
</h1>

A notes app for Linux and Windows. What you write is saved as plain Markdown files in a folder you chose. If you want, Claude Code, Codex, OpenCode and your other agents keep their memory in the same notes, where you can read it and correct it.

**[Download the alpha](https://github.com/hajizadaravan/zehin/releases)** · [Install](#install-the-alpha) · [How the memory works](docs/memory.md) · [All measurements](docs/measurements.md)

<p>
<picture>
  <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme:dark)" srcset="docs/pictures/shared-still-night.webp">
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/pictures/shared-still-day.webp">
  <source media="(max-width: 600px) and (prefers-color-scheme:dark)" srcset="docs/pictures/shared-phone-night.webp">
  <source media="(max-width: 600px)" srcset="docs/pictures/shared-phone-day.webp">
  <source media="(prefers-color-scheme: dark)" srcset="docs/pictures/shared-night.webp">
  <img alt="Two windows. In a terminal, a person tells an agent that there are no refunds after 18:00. In Zehin the old rule is crossed out and the new one appears under it. The person changes 18:00 to 17:00 in the note. Another agent, in the folder of another project, is asked for the refund line of a poster and answers: no refunds after 17:00 on the day." src="docs/pictures/shared-day.webp" width="100%">
</picture>
</p>

An agent is told a new rule, and the old one is crossed out. You correct the hour by hand. Another agent, in another project, answers with your correction.

<sub>Zehin, both agents (Pi and OpenCode), the commands and the files are real. What the language model says is scripted, so that the film comes out the same every time.</sub>

You can use one half and never touch the other:

| The notes app | The memory |
|---|---|
| Opens an Obsidian folder as it is | Eight agents, from any project, with one command: `zehin` |
| Written in Rust and Qt Quick, with no browser inside | No model to download, no server, nothing running in the background |
| Works offline and has no account | Off until you turn it on |

The name is Azerbaijani for “mind”.

> [!IMPORTANT]
> This is a test release. Keep a backup of your notes while you try it. There is no sync and no phone app yet.

## You write on the finished page

<p>
<picture>
  <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme:dark)" srcset="docs/pictures/writing-still-night.webp">
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/pictures/writing-still-day.webp">
  <source media="(max-width: 600px) and (prefers-color-scheme:dark)" srcset="docs/pictures/writing-phone-night.webp">
  <source media="(max-width: 600px)" srcset="docs/pictures/writing-phone-day.webp">
  <source media="(prefers-color-scheme: dark)" srcset="docs/pictures/writing-night.webp">
  <img alt="A note in Zehin. The cursor goes up through it and each line shows its Markdown signs while the cursor is there. Then the whole note is undone and typed again: a table, a heading, tasks and a box take shape as their lines are finished." src="docs/pictures/writing-day.webp" width="100%">
</picture>
</p>

<details>
<summary>The same note, as it is in the file</summary>

```markdown
Doors open at **18:30**. Bring the keys.

| Film | Starts | Seats left |
| --- | ---: | ---: |
| Playtime | 19:00 | 12 |
| The Cloth Peddler | 21:30 | 31 |

## Before the doors open
- [x] Print the programme
- [x] Warm up the projector

> [!warning] Reel two
> The splice is weak. Rewind it by hand.
```

</details>

The Markdown signs are there only while the cursor is beside them. There are five palettes and three fonts, every shortcut can be moved to other keys, and day or night can follow your system. The pictures on this page do that too: switch GitHub between light and dark and look again.

## Try to lose a sentence

A terminal changes the note while somebody is writing in it. Then it kills Zehin in the middle of a word.

<p>
<picture>
  <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme:dark)" srcset="docs/pictures/losing-still-night.webp">
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/pictures/losing-still-day.webp">
  <source media="(max-width: 600px) and (prefers-color-scheme:dark)" srcset="docs/pictures/losing-phone-night.webp">
  <source media="(max-width: 600px)" srcset="docs/pictures/losing-phone-day.webp">
  <source media="(prefers-color-scheme: dark)" srcset="docs/pictures/losing-night.webp">
  <img alt="A terminal above, Zehin below. A sed command moves a film from 21:30 to 22:00 while a task is being typed, and Zehin says that both changes are in the note. Then kill -9 closes Zehin in the middle of a word. Opened again, it has the half-written word and says that unsaved text was restored." src="docs/pictures/losing-day.webp" width="100%">
</picture>
</p>

The new time and the new task are both in the note, and the half-written word is back. We did the same to three other apps that keep notes as files, five times each:

| | Killed while you type: characters lost at the end | The note changes on the disk while you type |
|---|---|---|
| **Zehin** | **none** | both changes stay |
| Obsidian | 0 to 17 | both changes stay |
| Zettlr | 5 to 40 | once both stayed, four times it asked which one to keep |
| QOwnNotes | 14 to 83 | four times it overwrote the other change, once it asked |

Here is [exactly what was done](docs/measurements.md#note-apps).

Other ways to lose text, and what Zehin does:

<details>
<summary><b>Two programs change the same words</b></summary>

Yours stay in the note. The other version is saved beside it, with the time in its name, and Zehin tells you.
</details>

<details>
<summary><b>Another program removes a paragraph you still need</b></summary>

The note follows the file, and a message offers the paragraph back. It asks again until you answer, even if the note was closed when it happened.
</details>

<details>
<summary><b>Another program deletes the whole note</b></summary>

The text stays on the screen and can be saved again. If you close it instead, it is offered the next time you open the folder.
</details>

<details>
<summary><b>The disk is full</b></summary>

Keep writing. Zehin says why it cannot save, holds on to the text and tries again.
</details>

<details>
<summary><b>The power goes out</b></summary>

What you type is copied to the disk before the note itself is saved, and goes back into the note when you open the folder again. Killing the app has been tried many times, pulling the plug never.
</details>

<details>
<summary><b>You delete it yourself</b></summary>

It is in the trash, at the bottom left, until you empty it.
</details>

Lines you did not touch stay exactly as they were, down to the spaces at the end.

## Quick to open, light to keep open

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme:dark)" srcset="docs/pictures/apps-phone-night.svg">
  <source media="(max-width: 600px)" srcset="docs/pictures/apps-phone-day.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/pictures/apps-night.svg">
  <img alt="From the start until the note is on the screen: Zehin 0.66 s, Obsidian 0.98 s, QOwnNotes 3.89 s, Zettlr 7.49 s. Memory: Zehin 127 MiB, QOwnNotes 172 MiB, Obsidian 481 MiB, Zettlr 778 MiB." src="docs/pictures/apps-day.svg" width="100%">
</picture>
</p>

All four apps opened the same folder, with 861 notes and one of 10,000 lines. The start bars fill in real time: you see them for as long as you would wait. Obsidian can do much more than Zehin today, and some of that memory goes into it. [How we measured](docs/measurements.md#start-and-memory).

## One memory for all your agents

You tell an agent something once, and it is an ordinary sentence in your notes. The next one finds it there, from any project. So do you, and if it is wrong, you change it like any other sentence.

- **The notes are the memory.** There is no second store with things an agent knows and you cannot see.
- **A session starts with one page:** your rules, this project, what is still open. Everything else is looked up when it is needed.
- **Old decisions are crossed out, not deleted.** Whoever searches for the old words gets the new line. Only your word replaces your word.
- **Who said it stays visible.** What came from outside does not reach that page by itself, and a rule an agent proposes waits for your yes.
- **Folders can be hidden from agents.** Zehin then does not tell them about anything in there. It is not a lock: an agent that opens the file itself can still read it.

To try it, choose **Set up a second brain** in the app:

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme:dark)" srcset="docs/pictures/setup-phone-night.webp">
  <source media="(max-width: 600px)" srcset="docs/pictures/setup-phone-day.webp">
  <source media="(prefers-color-scheme: dark)" srcset="docs/pictures/setup-night.webp">
  <img alt="A page of Zehin that asks which agents may use these notes. It lists Claude Code, Codex, OpenCode, Antigravity, Copilot, Cursor, Grok and Pi, each with a switch. Beside the chosen one stands what it gets when a session begins, what happens while it works and before it stops, and to which files lines are added." src="docs/pictures/setup-day.webp" width="100%">
</picture>
</p>

It shows every line it would add to the settings of your agents, and changes nothing before you press the last button. `zehin setup --folder ~/Notes` does the same in a terminal. After that, the agents you chose can read the notes in that folder, and what they read goes to the company behind them, as in any other session.

Claude Code, Codex, GitHub Copilot CLI and Antigravity have been tried in real sessions. OpenCode, Pi and Grok have been tried with scripted answers in place of a model, and Cursor not yet. [Which agents, and how it works](docs/memory.md).

## Does it find the right note?

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme:dark)" srcset="docs/pictures/recall-phone-night.svg">
  <source media="(max-width: 600px)" srcset="docs/pictures/recall-phone-day.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/pictures/recall-night.svg">
  <img alt="How often the right note is named first, and among the first five. Avenox Beyin: 55% and 81%, getting ready 1.7 s, one search 0.5 s. qmd: 43% and 80%, getting ready 21 s, one search 2.9 s. Zehin: 61% and 79%, getting ready 1.3 s, one search 0.1 s. MemPalace: 54% and 78%, getting ready 3.1 min, one search 0.1 s. Basic Memory: 54% and 78%, getting ready 2.3 min, one search 0.1 s. Counting words: 41% and 63%, getting ready none, one search 0.03 s." src="docs/pictures/recall-day.svg" width="100%">
</picture>
</p>

We made 861 notes out of the conversations in [LongMemEval](https://github.com/xiaowu0162/LongMemEval), a public test, and asked everyone the same 470 questions, word for word.

- **Zehin names the right note first more often than the others.**
- **Among the first five, the memory tools are equal.** The few points between them are no more than chance.
- **Avenox Beyin and Basic Memory are better when one answer is spread over several notes.** They bring all of them together for 57 and 55 questions in a hundred, Zehin for 50.
- **What it takes differs most.** Zehin and Avenox Beyin read 108 of the notes in less than two seconds, qmd in 21, Basic Memory and MemPalace in two to three minutes. Zehin needs no model, starts anew for every search and answers in a tenth of a second. Basic Memory and MemPalace are as quick while they stay loaded.

These notes are conversations in English, so with your own it may come out differently. Here are [the method, the versions and all results](docs/measurements.md#finding-the-right-note), and [the scripts to repeat it](tests/versus/README.md).

## When something else fits you better

- **[Obsidian](https://obsidian.md)**, if you need your notes on a phone or a Mac, sync, plugins, a graph or a canvas. Zehin has none of these today. Your folder stays the same, so you can try one and go back to the other.
- **[Avenox Beyin](https://github.com/avenoxai/avenoxbeyin)**, if you want a memory like this on a Mac, with a shortcut that captures links and videos and your tasks in the browser. Its guides and messages are in Turkish.
- **[qmd](https://github.com/tobi/qmd)**, if you search by meaning more than by words. For the 30 questions of our test that share few words with their note, qmd had the right one among the first five 16 times and Zehin 5 times. It downloads 2.3 GB of models and wants a graphics card.
- **[Basic Memory](https://github.com/basicmachines-co/basic-memory)**, if your agent has no terminal, such as Claude Desktop, or if a team shares the notes.
- **[MemPalace](https://github.com/MemPalace/mempalace)**, if you want whole conversations kept word for word, not notes you would read yourself.

## What works, and what does not yet

| Works today | Comes next, in this order |
|---|---|
| Headings, lists, tasks, quotes, code, images, [LaTeX formulas](docs/using.md#formulas) and boxes that fold | Who wrote what, shown in the app |
| Tables you edit in their cells, links to notes and websites, a reading mode | A sign at an old note when a new one contradicts it |
| Search in all notes, links to a note, daily notes | Tags, templates, a graph, one list of the tasks from all notes |
| Folders, tabs, a trash, properties at the top of a note | Free encrypted sync between your own computers |
| Right-to-left text, English and Azerbaijani interface | Testing with real input methods and screen readers |
| A memory your agents share, in your own notes | |
| Signed updates for Windows x64 and Linux x86-64 | |

## Install the alpha

**Windows x64** · Run `zehin-windows-x86_64.exe` and open Zehin from the Start menu. Setup installs for your account and includes Qt. Windows may show an unknown publisher warning because the installer has no Authenticode certificate.

**Any Linux with Flatpak** · Download `zehin-linux-x86_64.flatpak`, for example for Ubuntu or Fedora, and run this in the download folder. Flatpak fetches Qt from Flathub. To update, install the newer file the same way.

```sh
flatpak install --user zehin-linux-x86_64.flatpak
```

**Arch Linux x86-64** · `zehin-linux-x86_64` uses your system libraries: Qt 6.12, OpenSSL 4 and glibc 2.39 or newer. Run these commands in the download folder.

```sh
sudo pacman -S --needed qt6-declarative qt6-svg openssl
install -Dm755 zehin-linux-x86_64 ~/.local/bin/zehin
~/.local/bin/zehin
```

You can also [build it from source](#build-it).

### Updates

Open **Settings → About → Check for updates** to look for a new release. **Automatic updates** is off by default. When you turn it on, Zehin checks once a day and installs signed updates by itself. You keep writing and restart when it suits you. [How updates work](docs/using.md#updates).

## Build it

You need CMake 3.24, Ninja, a C++20 compiler, Rust, OpenSSL 1.1.1 or later, and Qt 6.12 with Qt Quick, Qt SVG and Qt Linguist. On Arch Linux:

```sh
sudo pacman -S --needed base-devel cmake ninja rust openssl qt6-declarative qt6-svg qt6-tools
```

Then:

```sh
git clone https://github.com/hajizadaravan/zehin.git
cd zehin
cmake -G Ninja -B build -DCMAKE_BUILD_TYPE=Release -DBUILD_TESTING=OFF
cmake --build build
cmake --install build --prefix ~/.local
```

Zehin is now in your app menu. The manual is a folder of notes too, so you can read it in Zehin. Start with the note called “using”:

```sh
~/.local/bin/zehin docs
```

Without Qt Linguist it still builds, in English only.

## More

- [Using Zehin](docs/using.md): what you can type, the keys, where everything is kept
- [The memory](docs/memory.md): what agents get, what they may change, what is kept where
- [Measurements](docs/measurements.md): every number on this page, and how to get it again
- [How it works inside](docs/architecture.md)
- [What comes next](docs/roadmap.md)
- [Why Rust and Qt Quick](docs/research.md): six ways to build it, measured with the same note
- [Contributing](CONTRIBUTING.md): reporting a problem, suggesting something, changing the code
- [Security](SECURITY.md): how to report a hole without telling everybody

## License

[Mozilla Public License 2.0](LICENSE). The Archivo and Martian Mono fonts are under the SIL Open Font License. The logos of the agents belong to their owners.
