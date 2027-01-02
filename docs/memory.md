# Memory

You tell an agent something once, in any project, and every other agent can find it. You find the same thing in your notes, in ordinary sentences, and can correct it there.

Eight agents can do this by themselves today, and any other one that can run a command can be told to. In the app you see who wrote a line, put an agent's change back and settle what two notes disagree about. [Using Zehin](using.md#what-agents-wrote) shows where.

## Four rules

1. **The notes are the memory.** There is no second store with things the agent knows and you cannot see. The search index can be deleted at any time.
2. **Nothing runs in the background.** Agents call `zehin`, which does its work and exits. The app can be closed.
3. **Little at the start, the rest on demand.** A session begins with one page. Everything else is looked up when it is needed.
4. **It never fails quietly.** If an agent worked and wrote nothing down, the next session says so.

## Turning it on

In the app, choose **Set up a second brain** on the first page, or **Settings → Files → Places and agents** for a folder you already have. It asks what agents should call you, what you are working on and which rules they must keep. Beside every question it shows the folder that your answers make. You can leave all of it empty. Then it lists the agents on this computer, and beside each one what it would do with your notes. Nothing is written before you press the last button.

The same from a terminal:

```
zehin setup --folder ~/Notes
```

This shows every folder, note and line it would add, and changes nothing. Add `--apply` to write them, and `--agents claude,opencode` to turn on only some.

**From then on these agents can read every note in that folder**, and what they read goes to the company behind the agent, like everything else in a session. Choose the folder with that in mind. Single folders in it can be [kept out of what Zehin tells them](#what-agents-should-not-see).

Turning an agent off in the app, or `zehin setup --remove --apply` for all of them, takes out the lines of Zehin and leaves the rest as it is, also a command of yours that calls Zehin among other things. On Windows, uninstalling Zehin does this too.

On Windows, call the command by its full path, `%LOCALAPPDATA%\Programs\Zehin\bin\zehin.exe`. Agents cannot call the Flatpak; use the other download for Linux.

### Which agents

| Agent | Where Zehin adds its lines | Tried with | What is left to you |
|---|---|---|---|
| Claude Code | `~/.claude/settings.json` | real sessions | |
| Codex | `~/.codex/hooks.json` | real sessions | accept the commands once with `/hooks` |
| GitHub Copilot CLI | `~/.copilot/hooks/zehin.json` | real sessions | |
| Antigravity | `~/.gemini/config/hooks.json` | real sessions | |
| OpenCode 1 and 2 | `~/.config/opencode/plugins/zehin.js` | the program, with scripted answers in place of a model | start it again. OpenCode 1 downloads packages of its own the first time it sees a plugin |
| Pi | `~/.pi/agent/extensions/zehin.js` | the program, with scripted answers | |
| Grok | `~/.grok/hooks/zehin.json`, `~/.grok/rules/zehin.md` | the program, with scripted answers | say once in each folder that you trust it. Grok hears Zehin with its first step, not when the session begins |
| Cursor | `~/.cursor/hooks.json` | **nothing yet**, written after its documentation | |
| Any other | its own instructions | | give it the sentence that the app shows, and hope that it follows it |

**It does not matter where you start an agent.** The lines are in the agent's own settings, so they hold in a terminal and in every program that runs the agent with those settings. Of such programs only T3 Code has been tried.

**Several accounts.** One switch covers all accounts of an agent, and the app shows how many there are and which files it would change. Zehin finds them in these places:

- the usual folder, and the one that the agent's own variable names, such as `CLAUDE_CONFIG_DIR` or `CODEX_HOME`
- folders beside the usual one that have been used, such as `~/.claude-work` or `~/.codex-2`, for Claude Code, Codex, GitHub Copilot CLI and Grok
- the accounts of T3 Code

For an account anywhere else, run the setup once with its variable: `CLAUDE_CONFIG_DIR=~/elsewhere zehin setup --folder ~/Notes --agents claude --apply`. Take it out the same way, with `--remove`.

All of this was tried on Linux. On Windows the commands are part of Setup but have not been tried with real agents yet.

## What is in the folder

| Role | In a new folder | What it holds |
|---|---|---|
| `about` | `About me.md` | who you are, what to call you, what matters to you |
| `rules` | `Rules.md` | what agents always or never do |
| `tasks` | `Tasks.md` | what you have to do, and what agents left open for you |
| `projects` | `Projects/` | one folder per project, with a note of the same name: where it stands, decisions with dates |
| `knowledge` | `Knowledge/` | what stays useful after a project has ended, one note per subject |
| `people` | `People/` | a note for each person |
| `daily` | `Daily/2026-12-31.md` | what was done, a few lines per session |
| `inbox` | `Inbox/` | what has no place yet |
| `templates` | `Templates/` | forms to copy |
| `archive` | `Archive/` | finished projects, with everything in their folder |

A new folder also gets a note, `Start here`, that says this in a few lines. Every place begins with one sentence on what belongs there. Agents never get to see those sentences.

These are roles, not fixed names. In a folder that has notes already, Zehin recognises common names in English and Azerbaijani, moves nothing, and adds only the note about you and the rules if they are missing. If your notes are called something else, say so in `.zehin/memory.json` in the folder. Everything you leave out keeps the name above, and an empty name turns a place off:

```json
{
  "version": 1,
  "about": ["Haqqımda.md"],
  "rules": ["Qaydalar.md"],
  "tasks": "Tapşırıqlar.md",
  "projects": "Layihələr",
  "knowledge": "Biliklər",
  "people": "",
  "open": ["Suallar.md"],
  "open_label": "Cavab gözləyənlər",
  "page": 5000
}
```

`open` lists more notes with questions for you and `open_label` is the heading over them. `page` is the most the opening page may take, in characters, 10,000 at most. Without it the page stays within 5,000 and grows up to 9,500 only when your rules need the room.

**Rules hold for the folder they are in, and everything below it.** `Rules.md` at the top is for all work, `Projects/Rules.md` for all projects, and `Projects/Website/Rules.md` for one.

### What agents should not see

Right-click a folder in the app and choose **Hide from agents**, or use **Settings → Files → Hidden from agents**. From then on nothing in it is on the opening page, `zehin find` passes over it, and not even the words in it are mentioned. Your own search in the app still finds everything. An agent can add a line there if you ask it to, but cannot replace one, because the answer would show it.

**This is not a lock.** Agents run programs under your account, and one that opens the file itself can read it. What was written about it elsewhere, such as in the note of a day, stays there. Keep what no agent may ever read outside this folder.

Hiding puts an empty file called `.zehin-hidden` into the folder. It stays hidden when it is renamed, moved or put into the trash and back, by any program, and on another computer that gets the folder. You can also make or delete that file yourself. If your rules or the note about you are in a hidden folder, agents do not get them either. The app and the opening page both say so.

A project is recognised by the folder an agent works in. Run `zehin project "Website"` there once. In a folder Zehin does not know, what an agent writes goes to the inbox under the name of that folder. When you link the folder later, those lines move into the project.

## A session

| Moment | What `zehin` does |
|---|---|
| **It starts** | Gives the agent one page: you, your rules, which places there are, the note of this project, the last three sessions, what is still open. |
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
| `zehin note "The server moved to OVH"` | adds a dated line to the note of the project. `--project "Name"` picks another one, `--knowledge "Subject"` and `--person "Name"` a note there. `--said` marks it as your words, `--from <address>` as somebody else's |
| `zehin note "We use OVH" --replaces "Hetzner"` | does the same and crosses out the old line, see [below](#when-something-changes) |
| `zehin contradict A.md:12 B.md:4` | reports a possible contradiction between two lines for you to decide |
| `zehin note --task "Text"` | adds a task |
| `zehin done "What was done" --open "What waits for you"` | writes the session into the note of the day, and every `--open` into your tasks. A second call in the same session replaces the first |
| `zehin rules` | all rules, yours and those of the project |
| `zehin note --rule "Text"` | proposes a rule, with `--project` for one project |
| `zehin approve` | shows you what waits for your word |
| `zehin project` | which project this folder belongs to |
| `zehin archive "Website"` | moves a finished project to the archive. Links to it and its history stay |
| `zehin page` | the page an agent gets |
| `zehin status` | the last sessions, entries that are not saved yet, and what went wrong |

`zehin find` does not need every word to match, knows the endings of Azerbaijani, Turkish and English words and forgives a wrong letter. A long question in your own words works. Two or three short ways to say the same thing work better. Notes in the archive folder come after the ones in use, unless they are the ones with the answer. Of two dated lines about the same thing the newer one comes first. To ask about the past, name the month, the year or the day. When the best lines have only part of what was asked, it says so and names what they lack. When nothing fits, it says that, shows the closest lines and names the words that are in no note.

To open a folder that is called `find`, write `zehin ./find`.

## When something changes

A decision that no longer holds is not deleted. It stays where it was, crossed out, with the day of the new one:

```
- ~~2026-11-02 · The server is at Hetzner~~ → 2026-12-31
- 2026-12-31 · The server moved to OVH (← The server is at Hetzner)
```

The opening page leaves crossed out lines and the old words away, and whoever searches for the old words gets the new line. **Only your word replaces your word:** an agent that wants to cross out a line of yours has to say that you told it so, and otherwise gets a refusal. Both lines are plain Markdown, so you can undo this by hand.

## Who wrote it

Zehin follows every line from one version of a note to the next, so it knows the author even after the line has moved. What you type in the app is yours. Text already there when you turned memory on has no known writer. It keeps its original protections, so an agent still needs your word to replace it.

If two agents worked at the same moment, or something else changed a note, and the author cannot be told for sure, the author can be unknown. Zehin holds back uncertain lines just like outside edits.

**What came from outside does not reach the opening page by itself.** A sentence copied from a website could otherwise give orders in every session. The page says how many lines are held back. Text under a heading from outside is held back with it.

**Who said it stays visible.** When an agent writes down your words with `--said`, Zehin has only its word for it, so the line counts as yours and is shown as `you, through Codex`. What an agent writes into the note about you has its name behind it on the opening page. In the search, lines from outside that stand beside an answer are marked `[outside]`. The page also tells every agent that only your rules and what you say yourself are orders.

**Rules are stricter.** The page does not show the rules note itself but the rules as you last accepted them. Removing one heading is enough to turn a rule around, so any change that was not made in the app waits for you, and the page says that there is one. Until then the accepted rules stay in force, even if the note is renamed or deleted.

The rules you have when you turn memory on are accepted, and so are those you write in the app. A note that is given the name of the rules note later waits for you like any other change.

`zehin approve` shows all of this, for rules with what was added and removed, and asks you. A rule an agent proposed goes above the first section of the note once you agree. The command only answers in your own terminal and turns away an agent. It is not a wall: a program that runs under your account could still change these files directly.

This also concerns your own edits in another editor: Zehin cannot tell them from anybody else's. Agents still find them with `zehin find`, marked as outside.

You can put back an agent change or answer a question while another command is running. If the note has edits that a running command may still claim, wait for the command to finish. When Zehin cannot put back a change without joining lines, moving the file signature into the text or disturbing a later edit, it leaves the note alone. Your restore or update appears in the history as yours.

## When notes disagree

Write `Seats:: 96` in a project note and `Seats:: 84` in another note in the same project. Zehin can compare them without an agent. It ignores Markdown examples in code blocks, properties at the top of the file and crossed-out lines. Put the name at the start of a line, optionally after a list marker, checkbox or Zehin date. It starts with a letter and can contain letters, numbers, spaces, hyphens and underscores, up to five words and 48 characters. Put a space after `::` and none before it. Zehin treats `std::string` and `Seats :: 96` as ordinary text.

For ordinary sentences, an agent can report a discrepancy. With checks on, a successful `zehin note` can show up to three related passages. After you write new lines in the editor, the next opening page can ask an agent to check them. Turning checks off stops these prompts, suggestions and new agent reports on this computer. Key comparisons and your decisions remain. Zehin starts no model.

Use one-based line numbers relative to the notes folder. If either line contains more than one sentence, give a few exact words from each. An optional `--newer left` or `--newer right` states which one the agent thinks is more recent.

```
zehin contradict "Projects/Cinema/Plan.md:12" "96 seats" "Daily/2027-01-02.md:4" "84 seats"
```

Two different dates in the notes take priority, even when the note about the earlier day was written last. Otherwise Zehin uses the agent's hint if there is one. When the dates are equal or both absent, it can then compare when the lines were written. Missing, nonpositive or future timestamps leave the order unknown. A date on just one side cannot establish the order by itself.

Reporting leaves both notes untouched. The owner has three choices.

* **Update** replaces the older value or selected sentence in place. You can choose either side, even when Zehin suggests the other. If the order is unknown, choose the side to replace. Check the highlighted text first. Zehin declines an ambiguous edit.
* **Keep both** accepts that combination of values for this key. Another value can still raise a question.
* **Not a contradiction** dismisses this pair. A changed sentence can raise a new question.

An answer follows the words on both computers. Moving or copying a sentence, renaming a note or project, and adding spaces at the ends leave it answered. A different word or number can bring the question back.

A report disappears from the open list when either sentence disappears. Starting over with a fresh search index leaves decisions in place. An owner can reopen a dismissal or undo an update.

## Two computers

If you already synchronize the folder, include its hidden `.zehin` directory. Each computer writes a separate `memory-<id>.json` there. It contains fingerprints, writer and model labels, times, reports and answers. It contains no note text, previous versions or accepted rules. Treat these files as private. Fingerprints can show when two passages match.

Hiding a folder in the app starts a background update of this computer's file. Each computer removes the hidden notes' fingerprints, credits, reports and answers from its file on the next write. A folder scan also picks up a marker added by hand or by your synchroniser.

A matching record can supply a writer for display even when it arrives later than the note. Each computer still decides locally what counts as an accepted rule or as safe to put on the opening page. Review outside edits on each computer. A decision can be visible on both while the original wording and the ability to undo remain on the computer with that history.

## What is remembered beside the notes

On this computer only, in `~/.local/state/zehin/memory/`: the author of each line, your review queue and decisions, the rules you accepted, every change with the text before and after, the page each session was given, and what it searched for and found. It is there so that you can later see why an agent believed something. It contains old text of your notes, also of hidden ones, so keep it as private as the notes. It does not know which files an agent opened by itself.

## When something breaks

- If two programs write at once, both texts stay.
- If `zehin` is stopped halfway, the note is whole, and the next call finishes the entry.
- If an entry cannot be saved, for instance because another program keeps writing to the note, Zehin keeps the text and tries again with every command. Other notes are not held up.
- If one note cannot be read, the page names it and shows the rest. If nothing can be read, the page says that instead of staying empty.
- If a file of the memory itself is damaged, it is made again from the notes. Only the authors of the lines concerned are lost. If it held accepted rules, you are asked for them again. The damaged file is kept in `damaged`.
- If `memory.json` has a mistake in it, the last version that worked is used.
- If you rename or move the notes folder, every command says that it is gone until you name the new place once with `zehin setup --folder`. Its history moves along. A copy gets a history of its own that starts with the same authors and rules.
- An agent is never stopped by a fault in Zehin. The next page says that something failed, and `zehin status` says what.

## Window integration

The following operations are available to the window through [zehin.h](../crates/ffi/zehin.h). An agent has no command to choose a side, dismiss a report or restore a change.

Capture a clean base with `z_note_memory_text` when showing a prepared note. Refresh the base after a clean save or reload. Take a second snapshot after typing. Retain both until the worker finishes, discard stale replies and call `z_memory_text_close` once per snapshot. Only the snapshot call needs the editor thread. Never pass the live note to the worker. For an unresolved outside merge, wait for a clean base.

The calls below run on a worker. Pass absolute root and state directories for the active memory. Names of notes are relative UTF-8 paths with forward slashes. Line indices start at zero. A range includes its first UTF-16 column and excludes the last. Times are Unix milliseconds or null. Copy each ZAnswer before the next call returning one on that thread.

| Function | Input and result |
|---|---|
| `z_memory_authors` | Note, base and current snapshots. Null current reads disk. Returns `lines` and `runs` with `first`, `count`, `author`. |
| `z_memory_changes` | List of local agent edits and owner actions, newest first. Items include `id, note, project, author, time, hunks, restorable, reason, undoOf`. Each hunk has `line, before, after`. Reason is `rule`, `history_gap`, `put_back` or `returned` (put back and brought in again). |
| `z_memory_restore` | Raw change id. Returns `note, change, undoOf, sharedPending`. Restore that new change to undo the operation. |
| `z_memory_conflicts` | List of open pairs. Items include `id, source, project, key, left, right, newer, basis`. Source is `key` or `report`. Newer is `left`, `right` or null. Basis is `date`, `written`, `reported` or `unknown`. |
| `z_memory_decide` | JSON with pair `id` and `action` of `update`, `keep` or `reject`. For update pass `left` or `right` in `target` to select the side to change. This is required when order is unknown. The update reply includes `target` and `overridden` (true when the owner changed the suggested newer side). To reopen a keep or rejection pass the answer id and `reopen`. Returns `id, action, note, change, sharedPending`. |
| `z_memory_decisions` | Answers with `id, time, pair, action, target, left, right, change, remote, available, revoked`. Either side can be null on another device. |
| `z_memory_review` | Pass -1 to read, 0 to turn off or 1 to turn on agent checks. Returns `enabled`. |

List input is a JSON object. Omit fields for defaults. Filter by `note`, `project`, `agent`, `model` or `session`. Pass `limit` from 1 to 200, default 50. Results contain `items` and `next`. Pass a non-null next as `cursor` with the same filters.

An author has `kind` (you, through, agent, outside or unknown), `agent, model, session, time, remote, unsaved, fromBefore`. Keep a pre-existing unknown line unmarked. A remote session is a fingerprint. A side has `note, line, text, from, to, parts, author, date, heading, previous, next`. Text is the complete line. Parts are differing ranges within that line. A decision on another computer can lack highlights when the old text is unavailable.

Finish saving both involved tabs and collect disk changes before a write. Serialize with the editor's save worker, then check disk again and refresh. A false `ok` returns `code` and `message`. Refresh on `stale` or `changed`, retry `busy` later, and show an explanation for `overlap`, `ambiguous`, `rule`, `history_gap`, `missing`, `disabled`, `damaged`, `invalid` or `io`. For `displaced`, another edit was preserved beside the note. Recheck before taking further action. A true `sharedPending` means the local operation succeeded and publication needs another attempt.

## Several folders

One folder is the memory. Others can be opened and edited as usual, and agents do not write to them. Splitting the memory would break links between projects and make every agent guess where to write.

## Not decided

- Whether `Daily` notes written on two computers at once merge cleanly in practice.
- Whether agents say reliably which sentence is replaced. If not, the question moves to the app.
- Whether search by meaning is worth a download for large folders.
