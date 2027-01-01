# Memory

*This is a design. None of it is written yet; it is the third part of the [roadmap](roadmap.md).*

You tell an agent something once, in any project, and every other agent knows it. You find the same thing in your notes, in ordinary sentences, and can correct it there.

## Four rules

1. **The notes are the memory.** There is no second store with things the agent knows and you cannot see. The search index can be deleted at any time.
2. **Nothing runs in the background.** Agents call a small command, `zehin`, which does its work and exits. The app can be closed.
3. **Little at the start, the rest on demand.** A session begins with one page. Everything else is looked up when it is needed.
4. **It never fails quietly.** If an agent worked and nothing arrived, the app says so.

## What is in the folder

| Role | A new folder gets | What it holds |
|---|---|---|
| You | `About me.md` | who you are, how to address you, what matters to you |
| Rules | `Rules.md` | what agents always or never do |
| Projects | `Projects/<name>.md` | one note per project: where it stands, decisions with dates, tasks |
| Days | `Daily/2026-12-31.md` | what was done, a few lines per session |
| Unsorted | `Inbox/` | what has no place yet |

These are roles, not fixed names. In a folder that already exists Zehin looks for the notes that play them, shows what it found and lets you correct it. It moves and renames nothing. The names follow the language of the app, and everything outside these five is yours to arrange as you like.

There is no list of open work and no file of past sessions to keep short. Both are put together from the project notes and the days each time, so they cannot grow out of hand or go stale.

## The first run

Three ways in: **set up a second brain**, **open a folder I have**, **just take notes**.

The first asks four questions, and each can be skipped:

1. What should agents call you, and in which language should they answer?
2. What are you working on now?
3. What should they always do, or never do? A few common answers can be picked.
4. Which of these agents do you use? The ones found on the computer are ticked.

Rules already written for Claude Code or Codex are offered for import instead of being asked for again. Then Zehin shows every line it is about to add to each agent's settings, adds them, and tries it out: *Claude Code read the summary. Model seen: Opus 5.6.* Codex asks you to trust a new command once, and the last screen shows how.

## A session

| Moment | What `zehin` does |
|---|---|
| **It starts** | Prints one page: you, your rules, the note of this project, the last three sessions, what waits for your answer. At most 5,000 characters. |
| **You write a message** | Nothing. Guessing what might be relevant fills the session with things that are not. The agent searches when it needs to. |
| **The agent finishes a step** | Notes down which notes changed, by which agent and model. Uses no AI and takes a few milliseconds. |
| **The agent is about to stop, or the session is about to be shortened** | If something was decided or changed and not yet written down, asks the agent once to write it. |
| **It ends** | Closes the entry. If the session was cut off, the next one in the same project starts with "the last session ended without a note" and where to find it. |

The project is recognised by its folder. When an agent works in a folder Zehin has not seen, what it writes goes to the inbox under the name of that folder, and one click turns it into a project.

## Writing something down

```
zehin note "The server moved to OVH" --project "Ticket site"
```

The command adds the sentence with its date to the project note and answers with old sentences that may be about the same thing:

```
Saved in Projects/Ticket site.md, line 24.
Could this replace one of these?
  a  Projects/Ticket site.md:12   The server is at Hetzner.
  b  Daily/2026-11-03.md:8        Paid Hetzner for a year.
Answer: zehin replaces a | zehin replaces none
```

The agent has just heard you say it, so it is the one who knows. It costs a few words instead of a second model reading everything again. **The old sentence is not touched.** The app draws the band from the new sentence to the old one, and you choose: update, keep both, or not a contradiction.

Sentences you type yourself have no agent beside them. If you allow it, Zehin asks the agent on your computer to go through the new ones once a day, within a limit you set. Lines such as `server:: OVH` are compared without any AI.

Every entry carries its date. When an agent looks something up, newer comes first and replaced sentences are marked as such.

## Who wrote it

Beside a sentence, in the note's history and in the list of everything agents wrote: **Opus 5.6 · Claude Code · T3 Code, 14:20.** The list can be narrowed to one agent, one model or one project.

If an agent rewrote a sentence that was there before, the note opens with the new text, marked, and one button brings the old one back. If two agents worked at the same moment or an agent cannot report its steps, it says "changed outside". Zehin does not guess.

## Which agents

Any agent that can read files can use the notes. How much happens by itself depends on what the agent allows:

| | Summary at the start | Reminder to write | Agent and model shown |
|---|---|---|---|
| Claude Code, Codex, Antigravity | yes | yes | yes |
| Cursor | yes | yes | yes |
| GitHub Copilot CLI | yes | yes | agent only |
| OpenCode | yes | through a plugin | to be tried |
| Others | reads the instruction file | no | no |

This follows their documentation. Each one counts as supported only after its own test passes on Linux and on Windows. The first release supports Claude Code, Codex and Antigravity; the rest follow one at a time.

## Several folders

One folder is the memory. Others can be opened and edited as usual, and agents do not write to them. Splitting the memory would break links between projects and make every agent guess where to write.

## Search

Words first: fast, no download, works offline. Endings are taken into account, because in Azerbaijani, Turkish or Finnish the same word appears in dozens of forms. Agents search with two wordings at once. Search by meaning can be added as a download for large folders, once it has been measured on real notes.

## When it breaks

- An agent was used and reported nothing: the app names it and offers to repair the setup.
- An agent's update changed its settings file: Zehin compares it with what it wrote and shows the difference.
- The index is damaged: it is rebuilt from the notes, and the app says so.

## Not decided

- Whether `Daily` notes written on two computers at once merge cleanly in practice.
- Whether agents answer `zehin replaces` reliably. If not, the question moves to the app.
- Whether each agent's terms allow Zehin to start it for the daily check.
