# AGENTS.md

**Zehin** is an open-source, local-first Markdown notes app: an Obsidian alternative with free built-in sync and a memory that notices when a note is out of date. The name is Azerbaijani for "mind".

**Status:** the second part of the [roadmap](docs/roadmap.md). Work on one part at a time, in the order it gives.

[docs/architecture.md](docs/architecture.md) shows how the parts work together. Read the roadmap before proposing a feature. Read [docs/research.md](docs/research.md) before reopening a technology choice: the alternatives were measured.

## Settled

- UI in Qt Quick, core in Rust. No Electron, no web view, no Qt WebEngine.
- Written from scratch. Do not copy code from other note apps or memory systems, whatever their license.
- Sync is free for users and part of the app, not a plugin.
- The license is [MPL-2.0](LICENSE) for everything, the sync server included.
- The app is complete without AI. Memory and agent features can stay off, and nothing may require an API key or an account.
- Agents are not connected to the app, they work on the folder. The interface never says "connected"; it shows what was written, by which agent and model, and when.

## Architecture

| Part | Language | Owns |
|---|---|---|
| `core` | Rust | files, Markdown, links, search, undo |
| `memory` | Rust | facts, contradictions, sources |
| `sync` | Rust | pairing, encryption, merging |
| `agent` | Rust | `zehin` command, and an MCP server for programs without a terminal |
| `editor` | C++ | text layout, painting, cursor, selection, input |
| `ui` | QML | panels, settings, graph |

- Rust crates know nothing about Qt. The same core has to run on a phone, in a terminal and behind an agent.
- Rust and C++ talk through a plain C interface. Text columns crossing it are UTF-16, because Qt counts that way.
- The editor lays out visible lines only. Do not replace it with `TextEdit`: that lays out the whole document again on every width change and freezes on long notes.

## Never break these

- **No lost text.** A crash, a full disk or an outside edit must not cost the user a single character.
- **Untouched lines stay byte for byte the same.** Opening and saving a note must not reformat it.
- **Notes are plain `.md` files.** An Obsidian folder opens without conversion, and the search index can be deleted and rebuilt from the notes.
- **Nothing leaves the computer unasked.** Error reports and automatic updates are off until someone turns them on. The app may ask once after a crash, with two equal buttons and no answer chosen in advance. Nothing may praise, hint at or hurry towards a yes, and the setup does not ask at all.
- **Memory never edits a note on its own.** It points at the old sentence, the user decides.

## Performance limits

Checked with a 10,000-line note. A change that goes over a limit does not ship.

| | Limit |
|---|---|
| Memory, whole app | 150 MB |
| Start | 0.6 s |
| New frame after a window resize | 5 ms |
| Dropped frames while scrolling at 200 Hz | 0 |

Measure with the window focused and the machine otherwise idle, at least three runs, and report the median.

## Build and test

```sh
cmake -G Ninja -B build -DCMAKE_BUILD_TYPE=Release
cmake --build build
ctest --test-dir build -j4
cargo test --workspace
```

The tests draw to memory, so no window opens. Before a commit, run these too:

```sh
cargo fmt --check && cargo clippy --all-targets -- -D warnings
cmake --build build --target all_qmllint
tools/check-notice.sh
```

| To | Run |
|---|---|
| Check the limits above | `build/tests/zehin-bench <note.md>` in a Release build, on a real screen |
| See every control | `build/tests/gallery` |
| Save pictures of the windows | `ZEHIN_PICTURES=<folder> build/tests/app/tst_settings` |
| Measure `zehin find` on questions with known answers | `cargo run --release -p zehin-agent --example measure -- <questions.json> [earlier result]` |
| Compare Zehin with other note apps and memory tools | follow [tests/versus](tests/versus/README.md); results are in [docs/measurements.md](docs/measurements.md) |
| Test the server for error reports | `node --test tests/server` |
| See which functions an error report names | `tools/read-report.py <unstripped zehin or zehin.map> < report.txt` |
| Refresh the translations after changing interface text | `cmake --build build --target update_translations` |

A new interface text needs its Azerbaijani translation in the same commit; a test checks it.

## Working here

- Everything in this repository is in English: code, names, comments, documents, commits and release notes. Interface text goes through translation files.
- Test with real letters, not only ASCII: `ə ı ö ğ ş ç`, emoji and combining marks. Column math breaks there first.
- Every text-handling fix comes with a test that fails without it.
- Every source file starts with the notice from Exhibit A of [LICENSE](LICENSE).
- Use Qt under the LGPL. Do not use Qt modules that are available only under the GPL or a commercial license.
- Ask before adding a dependency that needs a network service, a beta toolkit or a non-permissive license.
- Ask before anything that costs money, publishes something or deletes user data.
- The version in `CMakeLists.txt` reads `0.1.2701.93-alpha`: main version, big update, year and month, build number, stage. The build number grows by one with every install and starts at 1 each month: `0.1.2702.1-alpha` comes after every January build. People see the short name, `Zehin 0.1 Alpha`, and the whole number always stands beside it: in Settings, in Setup and in the title of a release. The stage is `alpha`, then `beta`; a stable version has none.
- Commit messages follow [Conventional Commits](https://www.conventionalcommits.org): `feat(editor): …`, `fix(core): …`, `docs: …`.
