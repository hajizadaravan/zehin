# Research

The measurements and sources behind the choice of Rust and Qt Quick, and what similar apps do. Collected on 31 December 2026.

**Outcome:** Qt Quick for the interface, Rust for the core, our own editor component.

## Interface frameworks, measured

A small editor was built with each framework and opened the same 10,000-line Markdown note. Obsidian 1.15.1 opened that note too, in live preview and without plugins.

| | Memory | Start | Typing one letter | Dropped frames (of 150) | CPU per scrolled frame | CPU when idle |
|---|---|---|---|---|---|---|
| **Qt Quick** | 95 MB | 0.47 s | 20 ms | 0 | 5 ms | 0% |
| Qt Widgets | 36 MB | 0.13 s | 20 ms | 0 | 12 ms | 0% |
| GPUI | 194 MB | 0.26 s | 25 ms | 0 | 3 ms | 0–1% |
| Flutter (re_editor) | 164 MB | 0.32 s | 32 ms | 0 | 37 ms | 190% |
| Tauri 2 | 317 MB | 0.52 s | 25 ms | 2–10 | 12 ms | 16% |
| Electron (CodeMirror 6) | 429 MB | 0.51 s | 33 ms | 2–4 | 12 ms | 0% |
| Obsidian | 759 MB | 0.74 s | 24 ms | 5–7 | 15 ms | 0–1% |

How to read it:

- Obsidian is a complete app and the others are bare editors, so our numbers will grow. The gap is a direction, not a promise.
- Tested on one Linux computer with an RTX 3070 Ti, at 1920×1080 and 60 Hz, in a Wayland session without a monitor. Not yet repeated on a real screen, on macOS or on a laptop.
- Values are medians of three clean runs, except Flutter (two) and Qt Widgets (one).
- Typing time is rounded to whole frames at 60 Hz, so differences of a few milliseconds mean little.
- Flutter's CPU load comes from the ready-made editor package, which recolours the whole note after each letter. With colouring off, a frame costs 3.5 ms.

At 200 Hz:

| | Typing one letter | Scrolling |
|---|---|---|
| Qt Quick | 6.6 ms | about 190 frames per second |
| GPUI | about 8 ms | about 190 frames per second |
| Qt Widgets | 13 ms | about 75 frames per second |

Flutter, Electron and Obsidian did not go above 60 frames per second in this setup, so they have no 200 Hz result.

## Why we write our own editor

With a long note open in Qt's own text field, enlarging the window smeared the text into vertical lines. The field lays out the whole document again on every width change. While that runs there is no new frame, and the desktop stretches the old one. Short notes do not show it.

A prototype that lays out only the visible lines removes the delay:

| 10,000-line note | Prototype | Qt's text field | Obsidian |
|---|---|---|---|
| New frame after a resize step | 2.3 ms | 232 ms | 7.8 ms |
| Memory | 75 MB | 95 MB | 759 MB |
| Start | 0.18 s | 0.47 s | 0.74 s |
| CPU per typed letter | 2 ms | 8 ms | 26 ms |
| CPU per scrolled frame | 1.4 ms | 5 ms | 15 ms |
| Dropped frames (of 150) | 0 | 0 | 5 |

The smear itself was seen on a Hyprland desktop. The fix was measured by frame timing in another Wayland session and still has to be confirmed on Hyprland.

What the prototype taught us:

- Lines that have not been seen yet need an estimated height, corrected once they are laid out. Otherwise the scroll bar needs a layout of the whole note.
- Hidden markup means a column on screen is not the same as a column in the file. Every cursor and selection step goes through a map between the two.
- Qt draws text colours correctly only when the format ranges are sorted and do not overlap.
- Checking input one UTF-16 unit at a time rejects emoji, because each one is a pair of units.
- With Qt's text field, attach the highlighter before setting the text. The other way round, opening the note took 11 seconds.

Not covered yet: screen readers, right-to-left text, saving to disk.

## What other apps use

| App | Desktop | Phone |
|---|---|---|
| Obsidian | Electron, CodeMirror | Capacitor |
| AFFiNE | Electron with Rust parts | Capacitor (iOS) |
| Logseq | Electron | Capacitor |
| Anytype | Electron, Go core | Swift and Kotlin |
| Joplin | Electron | React Native |
| SiYuan | Electron, Go core | its own app |
| Tolaria | Tauri | React Native |
| SoloMD | Tauri | Tauri |
| AppFlowy | Flutter, Rust | Flutter |

Sources: each project's repository, [Obsidian credits](https://obsidian.md/help/credits), [Obsidian forum](https://forum.obsidian.md/t/what-technology-obsidian-mobile-is-developed-with/40125).

## Closest competitors

- **[Quiet](https://github.com/s1dashu/quiet-md):** the closest one. MIT, built with GPUI, for people and agents together, free sync. Started on 1 November 2026 and has 5,200 stars. Linux is experimental, the phone app is in progress, and it carries its own GPUI patches.
- **[Tolaria](https://github.com/refactoringhq/tolaria):** 20,700 stars, syncs through git, built around AI.
- **[SoloMD](https://github.com/zhitongblog/solomd):** 2,000 stars, five platforms. It states that its sync is free and encrypted.
- **[Opensidian](https://github.com/jpzk/opensidian):** 536 stars, an open Obsidian clone.
- **[Obsidian Sync](https://obsidian.md/help/sync/plans):** Standard is $4 a month billed yearly or $5 billed monthly, with 1 GB and one vault. Plus is $8 or $10, with 10 GB and ten vaults.

## Why not the others

- **Tauri 2** uses WebKitGTK on Linux. Reports include [typing lag](https://github.com/refactoringhq/tolaria/issues/1375), [not starting on Omarchy](https://github.com/refactoringhq/tolaria/issues/582) and [freezing on Arch with NVIDIA](https://github.com/zhitongblog/solomd/issues/253). [OpenCode moved from Tauri to Electron](https://dev.to/brendonovich/moving-opencode-desktop-to-electron-4hip).
- **Tauri 3** can bring Chromium along, but it is an alpha and [its own guide](https://v3.tauri.app/start/migrate/from-tauri-2/) says to keep real apps on 2.x. Open reports on Linux: [CPU load when idle](https://github.com/tauri-apps/tauri/issues/16189) and [no keyboard input after focus](https://github.com/tauri-apps/tauri/issues/16351).
- **Flutter:** [super_editor](https://pub.dev/documentation/super_editor/latest/) says it is little tested on Linux and Windows.
- **GPUI** was the strongest alternative. [Discord is moving to it](https://www.ghacks.net/2026/11/06/discord-is-rebuilding-its-desktop-app-in-rust-with-the-new-client-using-290-mb-of-ram/), and [GPUI Kit](https://github.com/longbridge/gpui-kit) has a code editor and a Markdown viewer. Its [phone support](https://docs.rs/crate/gpui-mobile/0.1.0) is at version 0.1.0.
- **Electrobun:** no phone support found.
- **Compose Multiplatform:** Wayland depends on JetBrains Runtime, and no ready-made Markdown editor was found.

## Weak spots of Qt

- **Rust:** [Qt Bridge is in beta and CXX-Qt is still in development](https://www.qt.io/blog/rust-bindings-cxx-qt-vs-qt-bridge). We use a plain C interface.
- **App Store:** the [LGPL obligations](https://www.qt.io/development/open-source-lgpl-obligations) need a legal check.
- **Android:** reports about [text selection](https://forum.qt.io/topic/161088/android-copy-paste-menu-and-anchors-in-wrong-position/6) and the [on-screen keyboard](https://forum.qt.io/topic/157475/android-return-key-hides-keyboard-bug).
- **Block editors** are possible in Qt Quick: [the author of Daino Notes describes one](https://rubymamistvalove.com/block-editor).

## Search

- **Text:** SQLite with FTS5.
- **Meaning:** [sqlite-vec](https://github.com/asg017/sqlite-vec). Its last update was in May 2026, so it has to stay replaceable.
- **Language models that run on the device:** [EmbeddingGemma](https://developers.googleblog.com/en/introducing-embeddinggemma/) covers more than 100 languages in under 200 MB of memory. For Azerbaijani, [LocRet-small](https://huggingface.co/LocalDoc/LocRet-small) scores 0.525 against 0.420 for bge-m3 (MRR, measured by its author). Neither has been tried here.

## Sync

- **Connection:** [iroh 1.0](https://iroh.computer/blog/v1), direct and encrypted. According to its documentation, [about nine out of ten networks connect directly](https://docs.iroh.computer/concepts/relays). The [public relays](https://docs.iroh.computer/iroh-services/relays/public) are not meant for production.
- **Merging:** Loro is the first choice because it keeps the full history. Yrs is the fallback: more widely used, with smaller files.
- **Files changed by other programs:** keep the last known version of every file and merge against it. Without that, a program's write can erase what the user typed, [as happened in memry](https://github.com/memrynote/memry/pull/2545).
- **Mailbox storage:** from 1 January 2027 [Cloudflare R2](https://developers.cloudflare.com/r2/pricing/) costs $0.0185 per GB a month. The first 10 GB and all downloads are free. 1,000 users with 50 MB each come to about $6 a month with the $5 minimum, requests not included.
- **iPhone:** background sync [is not guaranteed](https://developer.apple.com/forums/thread/862563) while the app is closed. It will catch up when opened.

## Memory

[MemStrata](https://arxiv.org/abs/2606.26511) tested how to notice that a stored fact is out of date:

- Similarity of meaning hardly separates a contradiction from a repetition (AUROC 0.59, where 0.5 is a coin toss).
- Comparing "what, which property, which value" reached 0.95–1.00 on facts that change over time.

These are the authors' own results, and no independent confirmation was found. They are the reason a plain rule finds the old fact and the user has the last word.

## Second brains

Seventeen systems were compared on 31 December 2026. What shaped [memory.md](memory.md):

- **A small start.** Claude Code [loads at most 200 lines or 25 KB](https://code.claude.com/docs/en/memory.md) of its own memory and asks the agent to move the rest elsewhere. A hook may add [10,000 characters in Claude Code](https://code.claude.com/docs/en/hooks.md) and [about 2,500 tokens in Codex](https://learn.chatgpt.com/docs/hooks.md). Azerbaijani takes more tokens per character than English, hence 5,000 characters.
- **No background process.** claude-mem recorded every step through a local server and had [13,000 orphaned sessions](https://github.com/thedotmack/claude-mem/issues/514) and [209 leaked processes](https://github.com/thedotmack/claude-mem/issues/701). Several others report [locked databases](https://github.com/basicmachines-co/basic-memory/issues/2210).
- **Failures that nobody saw.** One tool [stopped syncing for months](https://github.com/obra/episodic-memory/issues/192), another [reported success while dropping entries](https://github.com/getzep/graphiti/issues/1707).
- **Adding without comparing is not enough.** Mem0 only adds, and users report [outdated facts coming back](https://github.com/mem0ai/mem0/issues/4956).
- **Upkeep is why people quit.** The [LLM Wiki](https://gist.github.com/karpathy/442a6bf555914893e9891c11519de94f) pattern hands it to the agent, and [few folders with one place for everything](https://stephango.com/vault) lasts longer than deep trees.
- **The model name** is part of what [Claude Code](https://code.claude.com/docs/en/hooks.md), [Codex](https://learn.chatgpt.com/docs/hooks.md) and [Antigravity](https://antigravity.google/docs/hooks) pass to a hook. A session in Claude Code has 1.5 seconds to end, too little for an agent to write anything. Codex runs a new hook only after the user trusts it.
- **Measured since:** how often six ways to search find the right note among 861, all asked the same 470 questions. The notes are conversations, because we found no public set of personal notes with questions. See [Measurements](measurements.md#finding-the-right-note).

## Agents and plugins

- **Memory access:** the `zehin` command, and MCP for programs without a terminal.
- **Running an agent inside the app:** [ACP](https://zed.dev/acp), later.
- **Plugins:** WebAssembly with a list of permissions, later.
