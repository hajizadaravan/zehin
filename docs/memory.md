# Memory

You tell an agent something once, in any project, and every other agent can find it. You find the same thing in your notes, in ordinary sentences, and can correct it there.

Claude Code and Codex can read and write the notes today, through a small command. What belongs in the window of the app, such as colours for who wrote what and a sign at an outdated sentence, is [still to come](#still-to-come).

## Four rules

1. **The notes are the memory.** There is no second store with things the agent knows and you cannot see. The search index can be deleted at any time.
2. **Nothing runs in the background.** Agents call `zehin`, which does its work and exits. The app can be closed.
3. **Little at the start, the rest on demand.** A session begins with one page. Everything else is looked up when it is needed.
4. **It never fails quietly.** If an agent worked and wrote nothing down, the next session says so.

## Turning it on

```
zehin setup --folder ~/Notes
```

This shows every line it would add to the settings of Claude Code and Codex, and changes nothing. Add `--apply` to write them. In Codex, accept the new commands once with `/hooks`.

**From then on these agents can read every note in that folder**, and what they read goes to the company behind the agent, like everything else in a session. Choose the folder with that in mind.

`zehin setup --remove --apply` takes out its own lines and leaves the rest as it is, also a command of yours that calls Zehin among other things. On Windows, uninstalling Zehin does this too.

On Windows, call the command by its full path, `%LOCALAPPDATA%\Programs\Zehin\bin\zehin.exe`. Agents cannot call the Flatpak; use the other download for Linux.

## What is in the folder

| Role | Where Zehin looks first | What it holds |
|---|---|---|
| You | `About me.md` | who you are, how to address you, what matters to you |
| Rules | `Rules.md` | what agents always or never do |
| Projects | `Projects/` | one note or folder per project: where it stands, decisions with dates, tasks. A `Rules.md` beside the note holds the rules of that project |
| Days | `Daily/2026-12-31.md` | what was done, a few lines per session |
| Unsorted | `Inbox/` | what has no place yet |

These are roles, not fixed names. If your notes are called something else, say so in `.zehin/memory.json` in the folder. Everything you leave out keeps the name above:

```json
{
  "version": 1,
  "about": ["Haqqımda.md"],
  "rules": ["Qaydalar.md"],
  "projects": "Layihələr",
  "daily": "Günlər",
  "inbox": "Gələnlər",
  "open": ["Suallar.md"],
  "open_label": "Cavab gözləyənlər",
  "page": 5000
}
```

`open` lists notes with questions for you and `open_label` is the heading over them. `page` is the most the opening page may take, in characters, 10,000 at most. Without it the page stays within 5,000 and grows up to 9,500 only when your rules need the room.

A project is recognised by the folder an agent works in. Run `zehin project "Projects/Ticket site.md"` there once. In a folder Zehin does not know, what an agent writes goes to the inbox under the name of that folder.

## A session

| Moment | What `zehin` does |
|---|---|
| **It starts** | Gives the agent one page: you, your rules, the note of this project, the last three sessions, what waits for your answer. |
| **You write a message** | Nothing. Guessing what might be relevant fills the session with things that are not. The agent searches when it needs to. |
| **The agent takes a step** | Notes down which lines changed in the notes, by which agent and model. Uses no AI. |
| **The agent is about to stop** | If it changed something and wrote nothing down, it is reminded, once. |
| **The session is shortened** | Gives the page again, so your rules are not lost with the old messages. |

If your rules do not fit on the page, it says how many are missing and how to read them. Rules under the headings named in `first` in `memory.json`, come before the others.

## The commands

You can use all of them yourself, in any terminal.

| | |
|---|---|
| `zehin find "words" "other words"` | finds the sentence that answers, with its note, line, date and author |
| `zehin note "The server moved to OVH"` | adds a dated line to the note of the project. `--project "Name"` picks another one, by its name or its path, `--said` marks it as your words, `--from <address>` as somebody else's |
| `zehin done "What was done" --open "What waits for you"` | writes the session into the note of the day. A second call in the same session replaces the first |
| `zehin rules` | all rules, yours and those of the project |
| `zehin note --rule "Text"` | proposes a rule |
| `zehin approve` | shows you what waits for your word |
| `zehin project` | which project this folder belongs to |
| `zehin status` | the last sessions, entries that are not saved yet, and what went wrong |

`zehin find` does not need every word to match, knows the endings of Azerbaijani, Turkish and English words and forgives a wrong letter. A long question in your own words works. Two or three short ways to say the same thing work better. When the best lines have only part of what was asked, it says so and names what they lack. When nothing fits, it says that, shows the closest lines and names the words that are in no note.

To open a folder that is called `find`, write `zehin ./find`.

## Who wrote it

Zehin follows every line from one version of a note to the next, so it knows the author even after the line has moved. What was there before you turned memory on counts as yours, and so does what you type in the app.

If two agents worked at the same moment, or something else changed a note, and the author cannot be told for sure, the line counts as changed outside. Zehin does not guess.

**What came from outside does not reach the opening page by itself.** A sentence copied from a website could otherwise give orders in every session. The page says how many lines are held back. Text under a heading from outside is held back with it.

**Rules are stricter.** The page does not show the rules note itself but the rules as you last accepted them. Removing one heading is enough to turn a rule around, so any change that was not made in the app waits for you, and the page says that there is one. Until then the accepted rules stay in force, even if the note is renamed or deleted.

The rules you have when you turn memory on are accepted, and so are those you write in the app. A note that is given the name of the rules note later waits for you like any other change.

`zehin approve` shows all of this, for rules with what was added and removed, and asks you. A rule an agent proposed goes above the first section of the note once you agree. The command only answers in your own terminal and turns away an agent. It is not a wall: a program that runs under your account could still change these files directly.

This also concerns your own edits in another editor: Zehin cannot tell them from anybody else's. Agents still find them with `zehin find`, marked as outside.

## What is remembered beside the notes

On this computer only, in `~/.local/state/zehin/memory/`: the author of each line, the rules you accepted, every change with the text before and after, the page each session was given, and what it searched for and found. It is there so that you can later see why an agent believed something. It contains old text of your notes, so keep it as private as the notes. It does not know which files an agent opened by itself.

## When something breaks

- If two programs write at once, both texts stay.
- If `zehin` is stopped halfway, the note is whole, and the next call finishes the entry.
- If an entry cannot be saved, for instance because another program keeps writing to the note, Zehin keeps the text and tries again with every command. Other notes are not held up.
- If one note cannot be read, the page names it and shows the rest. If nothing can be read, the page says that instead of staying empty.
- If a file of the memory itself is damaged, it is made again from the notes. Only the authors of the lines concerned are lost. If it held accepted rules, you are asked for them again. The damaged file is kept in `damaged`.
- If `memory.json` has a mistake in it, the last version that worked is used.
- If you rename or move the notes folder, its history moves along. A copy gets a history of its own that starts with the same authors and rules.
- An agent is never stopped by a fault in Zehin. The next page says that something failed, and `zehin status` says what.

## Still to come

In the app:

- **A first run** that asks what to call you, what you are working on and what agents should never do, looks for the notes that play the roles above, and sets up the agents you have.
- **Who wrote it, beside the sentence:** **Opus 5.6 · Claude Code, 14:20**, and a list of everything agents wrote, by agent, model or project. If an agent rewrote your sentence, one button brings the old one back.
- **A sign at an outdated sentence.** When an agent writes down something new, Zehin answers with old sentences that may be about the same thing, and the agent says which one is replaced. **The old sentence is not touched.** The app shows both, and you choose: update, keep both, or not a contradiction. Lines such as `server:: OVH` are compared without any AI.

And for more agents:

| | Page at the start | Reminder to write | Agent and model shown |
|---|---|---|---|
| Antigravity, Cursor | planned | planned | planned |
| GitHub Copilot CLI | planned | planned | agent only |
| OpenCode | planned | through a plugin | to be tried |
| Others | read the instruction file | no | no |

Each one counts as supported only after its own test. On Windows the commands are part of Setup but have not been tried with real agents yet.

## Several folders

One folder is the memory. Others can be opened and edited as usual, and agents do not write to them. Splitting the memory would break links between projects and make every agent guess where to write.

## Not decided

- Whether `Daily` notes written on two computers at once merge cleanly in practice.
- Whether agents say reliably which sentence is replaced. If not, the question moves to the app.
- Whether search by meaning is worth a download for large folders.
