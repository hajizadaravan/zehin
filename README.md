<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/pictures/zehin-night.svg">
    <img alt="Zehin" src="docs/pictures/zehin-day.svg" height="52">
  </picture>
</h1>

A notes app for Linux and Windows. You type Markdown and look at a finished page, and what ends up on the disk is an ordinary `.md` file in a folder you chose.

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

It opens an Obsidian folder as it is, works offline and has no account. It is written in Rust and Qt Quick, with no browser inside. The name is Azerbaijani for “mind”.

> [!IMPORTANT]
> **[Download Zehin Alpha for Windows or Linux](https://github.com/hajizadaravan/zehin/releases).** This is a test release. Keep a backup of your notes while you try it. The memory for agents works from the terminal so far, and sync is [still to come](docs/roadmap.md).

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

Open **Settings → About → Check for updates** to look for a new release. **Automatic updates** is off by default. When you turn it on, Zehin checks once a day and installs signed updates by itself. You keep writing and restart when it suits you. [How updates work](docs/using.md#updates).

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

The new time and the new task are both in the note, and the half-written word is back. Other ways to lose text, and what happens:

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

## Settings that show what they change

<p>
<picture>
  <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme:dark)" srcset="docs/pictures/settings-still-night.webp">
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/pictures/settings-still-day.webp">
  <source media="(max-width: 600px) and (prefers-color-scheme:dark)" srcset="docs/pictures/settings-phone-night.webp">
  <source media="(max-width: 600px)" srcset="docs/pictures/settings-phone-day.webp">
  <source media="(prefers-color-scheme: dark)" srcset="docs/pictures/settings-night.webp">
  <img alt="The settings of Zehin. A grey strip leads from the setting under the pointer to the part of a sample note that it changes. The font, the text size, the width of headings and the colours change one after another." src="docs/pictures/settings-day.webp" width="100%">
</picture>
</p>

A strip leads from the setting under the pointer to the thing it changes. There are five palettes, three fonts, and every shortcut can be moved to other keys. Day or night can follow your system. The pictures on this page do that too: switch GitHub between light and dark and look again.

## Light

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme:dark)" srcset="docs/pictures/light-phone-night.svg">
  <source media="(max-width: 600px)" srcset="docs/pictures/light-phone-day.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/pictures/light-night.svg">
  <img alt="Zehin used 139 MiB of RAM and showed the note in 321 ms. Obsidian used 490 MiB and showed it in 528 ms." src="docs/pictures/light-day.svg" width="100%">
</picture>
</p>

Both apps opened the same 10,000-line note in a folder with 900 other notes. The launch bars fill in real time. Obsidian has more features today, so the gap may narrow as Zehin grows.

<details>
<summary>How we measured launch time and memory</summary>

On 1 January 2027 we tested Zehin 0.1.2701.69-alpha and Obsidian 1.15.1 on one Linux computer with a GeForce RTX 3070 Ti and a 1920×1080 virtual display at 60 Hz. Both apps used live preview. Obsidian had its default core plugins and no community plugins.

After one warm-up each, we opened the apps five times in mixed order. A script timed each launch until the first words appeared on screen. Six seconds after launch, it added up the proportional set size (PSS) of all the app’s processes. If two processes share a page of memory, PSS counts half for each.

| Five runs each | Zehin | Obsidian |
| --- | ---: | ---: |
| Launch, median | 321 ms | 528 ms |
| Launch, fastest to slowest | 316–332 ms | 479–575 ms |
| RAM, median | 139 MiB | 490 MiB |
| RAM, lowest to highest | 138–139 MiB | 484–513 MiB |

</details>

### Reopening tabs

When you reopen a folder, Zehin keeps a copy of the text in each tab and parses the Markdown as you visit the tabs. With eight 10,000-line notes open, the selected note appeared in **327 ms**, down from 686 ms in 0.1.2701.68-alpha. Memory use fell from 175.4 to **139.5 MiB**.

| Folder | Open tabs | First text | RAM |
| --- | --- | ---: | ---: |
| 908 notes | 1 × 100 lines | 283 ms | 110.5 MiB |
| 908 notes | 1 × 10,000 lines | 309 ms | 120.2 MiB |
| 908 notes | 8 × 10,000 lines | 327 ms | 139.5 MiB |
| 10,000 notes | 1 × 10,000 lines | 320 ms | 125.0 MiB |

These are medians from a separate test of Zehin on a 200 Hz virtual display. We ran each case five times and measured RAM 1.85 seconds after launch.

On a 200 Hz monitor, Zehin dropped no frames in three [scrolling tests](tests/bench/bench.cpp) with a 10,000-line note. The median time to the next frame was 1.7 ms after typing a letter and 4.4 ms after resizing the window.

The Linux executable alone took **10.5 MB** on disk with debug symbols stripped. Qt and your notes take additional space.

## A memory you share with your agents

You tell Claude Code, Codex, OpenCode or another agent something once, and it goes into your notes as an ordinary sentence. The next agent can read it there, from any project. So can you, and you can correct it. This works today: choose **Set up a second brain** in the app, or run `zehin setup --folder <your notes>`. Both show what would be added to your agents' settings before anything is.

When something new contradicts an old note, Zehin will point at the old sentence and leave the decision to you. It will also show which agent and model wrote what. Both are still to come.

If you do not use AI, leave all of this off. It is off until you turn it on. [How the memory works](docs/memory.md).

## What works, and what does not yet

| Works today | Comes next, in this order |
|---|---|
| Headings, lists, tasks, quotes, code, images, and boxes that fold | Who wrote what, shown in the app |
| Tables you edit in their cells, links to notes and websites, a reading mode | A sign at an old note when a new one contradicts it |
| Search in all notes, links to a note, daily notes | Tags, templates, a graph, one list of the tasks from all notes |
| Folders, tabs, a trash, properties at the top of a note | Free encrypted sync between your own computers |
| Right-to-left text, English and Azerbaijani interface | Testing with real input methods and screen readers |
| A memory your agents share, in your own notes | |
| Signed updates for Windows x64 and Linux x86-64 | |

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
- [How it works inside](docs/architecture.md)
- [What comes next](docs/roadmap.md)
- [Why Rust and Qt Quick](docs/research.md): six ways to build it, measured with the same note
- [Contributing](CONTRIBUTING.md): reporting a problem, suggesting something, changing the code
- [Security](SECURITY.md): how to report a hole without telling everybody

## License

[Mozilla Public License 2.0](LICENSE). The Archivo and Martian Mono fonts are under the SIL Open Font License.
