# About Zehin

Zehin is a notes app for Linux and Windows. It keeps notes as ordinary Markdown files in a folder you choose. Take the app away and the notes are still there, readable in any editor.

You do not need an account or an internet connection to use it.

## Where it is going

- **A memory.** Claude Code, Codex, OpenCode and other agents can use the same notes you do, from whatever project you are in. When something new contradicts an old note, Zehin will point at the old sentence. You can leave this part off.
- **Free sync** between your own computers, encrypted, without an account.
- **Low weight.** This one is true already: it is written in Rust and Qt Quick and has no browser inside.

## Where it stands

| Part | State |
|---|---|
| Editor, tables, links, folders, tabs, trash, settings | works, being tested |
| Search, links to a note, daily notes | works, being tested |
| Memory for eight agents, and a first page that sets it up | works, being tested |
| Memory in the app: authors, outdated sentences | designed, next |
| Tags, templates, graph, all tasks in one list | planned |
| Sync | planned |
| Windows x64 and Linux x86-64 | alpha downloads and signed updates |

## What to read

| If you want to | Read |
|---|---|
| Install it | [README](../README.md#install-the-alpha) |
| Use it | [Using Zehin](using.md) |
| Know how it works inside | [Architecture](architecture.md) |
| Know what comes next | [Roadmap](roadmap.md) |
| Share the notes with your agents | [Memory](memory.md) |
| Compare it with other apps and memory tools | [Measurements](measurements.md) |
| See the measurements behind Rust and Qt Quick | [Research](research.md) |
| Change the code | [AGENTS.md](../AGENTS.md) |

This folder can be opened in Zehin like any other: `zehin docs`.
