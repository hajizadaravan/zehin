# Using Zehin

## Start

Open a folder. It can be empty, full of Markdown files, or one you already use with Obsidian. Zehin does not convert or move anything in it.

From a terminal, `zehin <folder>` opens that folder, and `zehin` alone the one you used last.

To edit a single Markdown file, run `zehin path/to/note.md`. It opens in its own window with the usual autosave, crash recovery and checks for outside changes. Zehin does not scan its folder, add it to recent folders or enable agent memory. Open the folder explicitly to search other notes, see incoming links or rename the file.

## Writing

Type Markdown and it takes its finished look as you go. The signs come back on the line where the cursor is, so you can edit them. The Markdown button in the status bar shows the whole note as plain text.

There is no save button. A note is saved half a second after you stop typing, and at least every three seconds while you type.

| | |
|---|---|
| `# Title` | heading, up to six levels |
| `**bold**` `*italic*` `~~struck~~` `==marked==` | text styles |
| `- item` `1. item` | lists |
| `- [ ] task` | a task; click the box or press Ctrl+Enter |
| `> text` | quote |
| `> [!note] Title` | a box, see below |
| `` `code` `` or three backticks on their own line | code |
| `[text](address)` `[[Note]]` `[[Note#Heading]]` | links, see below |
| `\| a \| b \|` and `\| - \| - \|` on the next line | a table, see below |

A quote that starts with `[!note]` is a box with a coloured edge and a sign of its own. The other kinds are `important`, `tip`, `info`, `todo`, `summary`, `done`, `question`, `warning`, `failure`, `danger`, `bug`, `example` and `quote`. Lists, tasks and headings work inside it. With a minus or a plus after the bracket, `[!note]-`, it can be folded: click the arrow, or press Ctrl+Enter on its first line. The minus means that it starts out folded.

### Formulas

Write LaTeX between single dollar signs for a formula in a sentence, as in `$x^2 + y^2$`. Put double dollar signs around a formula to give it more room. You can put them on separate lines.

```
$$
\int_0^1 x^2\,dx = \frac{1}{3}
$$
```

Click a formula to edit it. Move the cursor away to see it typeset again. Copying keeps the LaTeX and the dollar signs. Use Shift and the mouse wheel to pan a wide formula. For a literal dollar sign, type `\$`. A formula Zehin cannot draw stays visible as source with a dotted underline.

Formulas use the letters of your note. To see them in the letters of LaTeX, go to **Settings**, **Text**, **Formulas** and choose **Classic**.

A line such as `![[Lesson]]` shows a short preview of that note, including its formulas. Click the preview to open the note. Use `![[Lesson#Example]]` to start at a heading.

### Links

Click a link to open it. On the line with the cursor, where the signs are visible, a click puts the cursor into the link instead; hold Ctrl to open it from there.

`[[Name]]` finds the note by its name in any folder. If there is no such note, Zehin offers to create it. A link can also lead to a heading, to a picture or a PDF in the folder, or to a website, which opens in your browser. Links that would start a program are not opened.

### Tables

Click a cell and type. Tab and Shift+Tab go from cell to cell, Enter goes to the row below, and both add a row at the end of the table. Enter on an empty last row leaves the table. A right click adds and deletes rows and columns. If you would rather type the bars yourself, do: `|` goes to the next cell, and `\|` writes a bar. Colons in the second line of the source set the side a column is aligned to: `:--`, `:-:` or `--:`.

### Properties

Properties at the top of a note, between two `---` lines, are shown as a strip under the title. Click one to change its text.

## Finding a note

**Search.** Type into the field above the folders, or press Ctrl+K. The folders make room for the results: notes whose name fits come first, and under every note stand the lines with your words. Click a line to open the note at that place. A word also finds its longer forms, so `seat` finds `seats`, and `e` finds `ə`, `i` finds `ı`. Put words in quotation marks to find them exactly as they stand. Esc brings the folders back.

**Go to a note.** Ctrl+P lists the notes you opened last. Type a part of a name, or parts of the folder and the name, and press Enter. If there is no such note, the last row creates it.

**Links to this note.** The arrow above the note shows how many other notes link to it. Click it, or press Ctrl+Shift+K, to see the lines with those links beside the note.

## Daily notes

The calendar button, or Ctrl+D, opens the note of today and creates it if there is none. A new folder gets `Daily/2026-12-31.md`. If you chose a folder and a date format for daily notes in Obsidian, Zehin uses the same. You can change both in Settings, under Daily notes. Templates are still to come.

## Reading

The eye above the note, or Ctrl+E, switches to the reading mode. There the signs stay hidden, a click never changes the text, and the arrow keys, Page Up, Page Down and Space turn the page. Links open, tasks can be ticked and text can be copied. The same button brings you back to writing.

## Notes your agents can use

Claude Code, Codex, OpenCode and five other agents can start every session with a page from your notes, look things up in them and write down what was decided. **Set up a second brain** on the first page makes a folder for this, and **Settings → Files → Places and agents** does it for the folder you have. Both show what would change before anything does. See [Memory](memory.md).

### What agents wrote

**In the note.** A hatched mark in the margin means that an agent wrote the line. A paler one means that you said it and an agent wrote it down. A plain line means that the text was changed outside Zehin. Point at a mark to see who it was, with which model and when. The marks can be turned off in Settings, under Editor.

**All changes.** **Agents** in the sidebar lists what agents changed, the newest first. Choose a change to see the words before and after, and **Put back** to undo it. The row above the list shows the changes of one agent or one note. If the same lines were edited later, Zehin leaves them alone and says why.

### When two notes disagree

A sentence that another note contradicts turns yellow, and the differing words stand on black. A yellow square marks the note in the sidebar. **Outdated** above the note puts the other note beside it. There you choose:

- **Update** writes the other value into this note.
- **Keep both** leaves both as they are.
- **Not a contradiction** takes the mark away.

**Memory** in the sidebar has all open questions in one place, with the decisions you made below them. A decision can be undone right after you make it, and opened again later. Zehin changes no text until you choose. If agents should not report contradictions, turn that off in Settings, under Files.

## Keys

| | |
|---|---|
| New note | Ctrl+N |
| Search in all notes | Ctrl+K |
| Go to a note by its name | Ctrl+P |
| Today's note | Ctrl+D |
| Links to this note | Ctrl+Shift+K |
| Open a folder | Ctrl+O |
| Close a tab, bring it back | Ctrl+W, Ctrl+Shift+T |
| Next tab | Ctrl+Tab |
| Back to the last note, forward | Alt+Left, Alt+Right |
| Reading mode | Ctrl+E |
| Sidebar | Ctrl+. |
| Day or night | Ctrl+Shift+L |
| Settings | Ctrl+, |

All of them can be changed in Settings, under Shortcuts. The picture beside them shows the keyboard you use.

## Animations

Tabs, folders, menus and pages slide into place. Nothing waits for it: you can click and type at once. To keep everything still, open Settings, Appearance and turn off **Animations**. Under it, **Speed** makes them twice as fast.

Under **Scrolling**, use **Scroll speed** to change how far the mouse wheel moves notes, lists and pages. At 1× each notch moves five lines. Hold Shift to move sideways in a wide table or formula. Turn off **Smooth scrolling** for an immediate jump. It does not depend on **Animations**. A touchpad that reports movement in pixels keeps its usual speed.

## Updates

Open **Settings → About** to see the name of your version, such as Zehin 0.1 Alpha, with its whole number, and check GitHub for a newer one. **Install update** downloads the release, checks its signature and installs it in the background. **Restart Zehin** then saves your writing and opens the new version. You can also keep writing: the next time you open Zehin, it is the new one. If you see **View release**, follow the instructions on the release page.

**Automatic updates** is off until you turn it on. With it on, the first check runs after Zehin has been open for half a minute. The next check runs at most once a day. Alpha versions can receive alpha, beta and stable releases. Beta versions skip alphas. Stable versions only receive stable releases.

- On Windows, you can also run a newer Setup yourself. It finds the installed version, saves and closes open Zehin windows, and replaces it. Setup can also put an icon on the desktop and **Open in Zehin** in the right-click menu of folders (on Windows 11, under **Show more options**); run it again to change either choice.
- On Linux x86-64, Zehin can update its own executable at `~/.local/bin/zehin`. It checks that the new program can run and saves the previous executable in `~/.local/state/zehin/updates/previous/` or the equivalent folder under `$XDG_STATE_HOME`.
- A Flatpak does not update itself. Zehin tells you about a new version, and you install the newer file with `flatpak install --user`.
- If you installed Zehin elsewhere or have a package manager maintaining it, update it the way you installed it.

## Error reports

Zehin sends nothing about itself or about you. If it crashes, it asks the next time it opens whether you want to send a report. **Show the report** opens the whole text before anything is sent. **No**, closing the window or writing on without an answer all mean no. After a **No** it does not ask again.

A report looks like this.

```text
Zehin 0.1.2701.72-alpha
Error: SIGSEGV
System: Arch Linux, 7.3, x86_64
Screen: wayland, Hyprland, scale 1.5, OpenGL
Qt: 6.12.1
zehin+1a2b3c
libQt6Quick.so.6+4d5e6f
```

The last lines are places in the program and in the libraries it uses. Your notes, their names, your folders, your user name and the name of your computer are not in it. There is no number that connects two reports from the same person.

If you never want to be asked and do want to help, turn on **Send error reports without asking** in Settings, About. It is off until you do. **Show an example** there makes a report from your own system without sending it.

Reports are stored in a database in Frankfurt that only the developer can read, and are deleted after 180 days. Zehin does not store your IP address. The company that runs the server, [Supabase](https://supabase.com/privacy), sees it, as with any connection, and keeps its own logs for a short time. A copy you build yourself has no address to send to, so it never asks.

## When something goes wrong

**Another program changed the note you are writing in.** Both changes go into the note. If they touch the same words, the other version is saved beside it as `Name (outside change 2026-12-31 18.40).md` and Zehin tells you.

**Another program removed text from an open note.** The note follows the file, and a message offers the text back. It asks again until you answer, even if the text went while the note was closed.

**Another program deleted a note you have open.** The text stays on the screen, and the note can be saved again. If you close it instead, the text is offered the next time you open the folder.

**The computer lost power, or Zehin was closed by force.** Open the folder again. Text that had not reached the file is put back into the note. If another file has the name by then, the text is offered separately.

**The disk is full or the folder is gone.** Keep writing. Zehin says why it cannot save, holds on to the text and tries again.

**You deleted a note.** It is in the trash, at the bottom left, until you empty it.

## Where things are kept

| What | Where on Linux |
|---|---|
| Notes | the folder you chose |
| Deleted notes | `.trash` in the same folder |
| That a folder is [hidden from agents](memory.md#what-agents-should-not-see) | `.zehin-hidden`, an empty file in it |
| Settings and shortcuts | `~/.config/zehin/settings.json` |
| Unsaved text, open tabs, earlier versions, the search index and the memory's history | `~/.local/state/zehin`, which only you can read |

Only the first one matters for reading your notes. To move to another computer, copy that folder.
