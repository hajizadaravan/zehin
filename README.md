<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/pictures/zehin-night.svg">
    <img alt="Zehin" src="docs/pictures/zehin-day.svg" height="52">
  </picture>
</h1>

A notes app for Linux. You type Markdown and look at a finished page, and what ends up on the disk is an ordinary `.md` file in a folder you chose.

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
Doors open at **18:30**. Nigar has the keys.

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
> This is an alpha, and for now you build it yourself. It has the editor, folders, tabs, a trash and settings. Search, backlinks, memory and sync are [still to come](docs/roadmap.md). Keep a backup of your notes while you try it.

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
  <img alt="Memory, all processes, six seconds after launch: Zehin 112 MB, Obsidian 530 MB. Launch, until a note of 10,000 lines is on the screen: Zehin 0.5 seconds, Obsidian 1.05 seconds." src="docs/pictures/light-day.svg" width="100%">
</picture>
</p>

The same folder of 900 notes, opened in both on one computer. The launch bars fill in real time. Obsidian is a complete app and Zehin is only an editor so far, so part of this gap will close as Zehin grows.

<details>
<summary>How it was measured, and a few more numbers</summary>

Zehin 0.1.2701.66-alpha and Obsidian 1.15.1 on 1 January 2027, on Linux with a GeForce RTX 3070 Ti, at 1920×1080 and 60 Hz. Both showed the same note in live preview, and the same script outside the apps timed them in mixed order. Obsidian had its default core plugins and no community plugins.

| Five runs each | Zehin | Obsidian |
| --- | ---: | ---: |
| Memory, middle run | 112 MB | 530 MB |
| Memory, lowest and highest | 110–112 MB | 528–534 MB |
| Launch, middle run | 0.5 s | 1.05 s |
| Launch, fastest and slowest | 0.45–0.82 s | 0.80–1.40 s |

Zehin shares Qt with other programs. When no other Qt program is open, it takes about 145 MB.

At 200 Hz there are numbers for Zehin only. Scrolling through the same note it dropped none of 571 frames, a typed letter was on the screen in under 3 ms, and a new frame came 2.9 ms after the window changed its size.

This is one computer. Yours will give other numbers.

</details>

## What works, and what does not yet

| Works today | Comes next, in this order |
|---|---|
| Headings, lists, tasks, quotes, code, images, and boxes that fold | Search, backlinks, tags, daily notes, a graph |
| Tables you edit in their cells, links to notes and websites, a reading mode | One list of the tasks from all notes |
| Folders, tabs, a trash, properties at the top of a note | A memory that points at an old note when a new one contradicts it |
| Right-to-left text, English and Azerbaijani interface | Free encrypted sync between your own computers |
| Input methods and screen readers are supported, but nobody has tried a real one yet | Packages for Linux and Windows |

Zehin should build on Windows too, but nobody has tried it there yet.

## Build it

You need CMake 3.24, Ninja, a C++20 compiler, Rust, and Qt 6.12 with Qt Quick, Qt SVG and Qt Linguist. On Arch Linux:

```sh
sudo pacman -S --needed base-devel cmake ninja rust qt6-declarative qt6-svg qt6-tools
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
