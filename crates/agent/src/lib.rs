// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Terminal interface shared by the desktop executable and the Windows
//! console program. No Qt application or background service is needed.
mod agents;
pub mod find;
mod page;
mod places;
mod session;
pub mod setup;
use places::Place;
use std::{
    env,
    io::{self, BufRead, Write},
    path::{Path, PathBuf},
};
use zehin_memory::*;

pub const HELP: &str = "Usage: zehin [folder | note.md]
       zehin find PHRASE [PHRASE ...]
       zehin note TEXT [--said | --from URL] [--replaces OLD WORDS]
                  [--project NAME | --knowledge SUBJECT | --person NAME]
       zehin note --task TEXT [--project NAME]
       zehin note --rule TEXT [--project NAME]
       zehin contradict NOTE:LINE NOTE:LINE [--newer left|right]
       zehin contradict NOTE:LINE QUOTE NOTE:LINE QUOTE [--newer left|right]
       zehin done TEXT [--open TEXT]... | done --nothing
       zehin project [NAME] | archive NAME
       zehin page [--agent NAME] | rules | approve | status
       zehin setup [--folder F] [--agents NAMES] [--language en|az]
                   [--remove] [--apply]
       zehin hook --agent NAME

Agents by name: claude, codex, opencode, antigravity, copilot, cursor, grok, pi.

Use ./find to open a folder named find. Use --version to show the version.
";

pub fn known(cmd: &str) -> bool {
    matches!(
        cmd,
        "find"
            | "note"
            | "contradict"
            | "done"
            | "project"
            | "archive"
            | "page"
            | "rules"
            | "approve"
            | "status"
            | "setup"
            | "hook"
            | "--help"
            | "-h"
    )
}

// The end of a note may belong to a section about something else. A note
// that has sections gets one for the day.
fn entry(old: &str, day: &str, text: &str, task: bool) -> String {
    let mark = if task { "- [ ] " } else { "- " };
    let last = rows(old).filter(|l| l.starts_with("## ")).last();
    match last {
        None if task => format!("{mark}{text}"),
        None => format!("{mark}{day} · {text}"),
        Some(heading) if heading[3..].trim() == day => format!("{mark}{text}"),
        Some(_) => {
            let gap = if rows(old).last().is_some_and(|l| l.trim().is_empty()) {
                ""
            } else {
                "\n"
            };
            format!("{gap}## {day}\n{mark}{text}")
        }
    }
}

#[derive(Default)]
struct Options<'a> {
    text: &'a str,
    place: Option<Place<'a>>,
    from: Option<&'a str>,
    replaces: Option<&'a str>,
    open: Vec<&'a str>,
    id: Option<String>,
    said: bool,
    rule: bool,
    task: bool,
    nothing: bool,
}

fn options<'a>(cmd: &str, args: &'a [String]) -> io::Result<Options<'a>> {
    let mut o = Options {
        id: env::var("ZEHIN_REQUEST_ID").ok(),
        ..Options::default()
    };
    let mut text = None;
    let mut it = args.iter();
    let note = cmd == "note";
    while let Some(arg) = it.next() {
        let mut value = || {
            it.next()
                .map(String::as_str)
                .ok_or_else(|| invalid(&format!("Missing value for {arg}")))
        };
        let place = match arg.as_str() {
            "--project" if note => Place::Project(value()?),
            "--knowledge" if note => Place::Knowledge(value()?),
            "--person" if note => Place::Person(value()?),
            other => {
                match other {
                    "--rule" if note => o.rule = true,
                    "--task" if note => o.task = true,
                    "--said" if note => o.said = true,
                    "--from" if note => o.from = Some(value()?),
                    "--replaces" if note => o.replaces = Some(value()?),
                    "--open" if cmd == "done" => o.open.push(value()?),
                    "--nothing" if cmd == "done" => o.nothing = true,
                    "--id" => o.id = Some(value()?.into()),
                    s if !s.starts_with("--") && text.is_none() => text = Some(s),
                    s if !s.starts_with("--") => {
                        return Err(invalid("Expected one text. Put it in quotation marks"));
                    }
                    s => return Err(invalid(&format!("Unexpected {s}"))),
                }
                continue;
            }
        };
        if o.place.replace(place).is_some() {
            return Err(invalid("A line goes to one place. Name only one"));
        }
    }
    o.text = text.unwrap_or_default();
    let project = matches!(o.place, None | Some(Place::Project(_)));
    if o.said && o.from.is_some()
        || o.replaces.is_some() && (o.from.is_some() || o.task)
        || o.rule && (o.said || o.from.is_some() || o.replaces.is_some() || o.task)
        || (o.rule || o.task) && !project
        || o.nothing && (!o.text.is_empty() || !o.open.is_empty())
    {
        return Err(invalid("These options do not go together"));
    }
    let values = [Some(o.text), o.from, o.replaces].into_iter().flatten();
    if !o.nothing && o.text.trim().is_empty()
        || o.open.iter().any(|s| s.trim().is_empty())
        || (values.chain(o.open.iter().copied())).any(|s| s.contains(['\n', '\r']))
    {
        return Err(invalid("Expected one line that is not empty"));
    }
    Ok(o)
}

fn read(m: &Memory, note: &str) -> io::Result<String> {
    Ok(optional(std::fs::read_to_string(m.path(note)?))?.unwrap_or_default())
}

// The line that no longer holds. Only the owner's word can take back the
// owner's word.
fn replaced_line(
    m: &Memory,
    note: &str,
    old: &str,
    words: &str,
    owner: bool,
) -> io::Result<String> {
    let lines = replaced::lines_with(old, words);
    let show = |l: &str| l.chars().take(200).collect::<String>();
    let (at, line) = match lines[..] {
        [one] => one,
        [] => {
            if let Some(line) = replaced::after(old, words) {
                return Err(invalid(&format!(
                    "“{words}” was replaced before. This holds now: “{}”. Nothing is saved. To replace that too, use its words",
                    show(line.trim())
                )));
            }
            return Err(invalid(&format!(
                "No line in {note} has “{words}”. Nothing is saved. Name the place with --project, --knowledge or --person, or leave --replaces out"
            )));
        }
        _ => {
            let list = lines.iter().take(5).map(|(_, l)| show(l));
            return Err(invalid(&format!(
                "{} lines in {note} have “{words}”. Nothing is saved. Use more words of the one you mean:\n{}",
                lines.len(),
                list.collect::<Vec<_>>().join("\n")
            )));
        }
    };
    let who = &m.authors(note, old)[at];
    if !owner && (who.owner() || who.origin == "you" || who.withheld() && who.origin.is_empty()) {
        return Err(invalid(&format!(
            "Replacing “{}” needs the owner's agreement. Nothing is saved. If they agree, or already said so, add --said",
            show(line.trim())
        )));
    }
    Ok(line.into())
}

fn write(
    m: &mut Memory,
    cwd: &Path,
    cmd: &str,
    args: &[String],
    candidates: Option<zehin_core::search::ask::Answer>,
) -> io::Result<String> {
    let o = options(cmd, args)?;
    let mut s = session::current(m, cwd, o.text)?;
    let mut author = s.author.clone();
    author.id = o.id.clone().unwrap_or_else(unique);
    let mut out = String::new();
    if o.rule {
        let note = match o.place {
            Some(Place::Project(name)) => places::rules_note(m, name)?,
            _ => String::new(),
        };
        let mut list = page::proposals(m)?;
        if !list.iter().any(|p| p.author.id == author.id) {
            list.push(Proposal {
                text: o.text.into(),
                author,
                note,
            });
            page::propose(m, &list)?;
        }
        out += "Rule proposed. It counts once the owner accepts it with zehin approve.\n";
    } else if cmd == "done" && !o.nothing {
        out += &done(m, cwd, &mut s, author, &o)?
    } else if !o.nothing {
        out += &note(m, cwd, &mut s, author, &o, candidates)?
    }
    s.wrote = true;
    s.nothing = o.nothing;
    s.store(m)?;
    Ok(out)
}

fn save(m: &mut Memory, s: &mut session::Session, request: Request) -> io::Result<String> {
    let note = request.note.clone();
    if m.roles.rule(&note) {
        return Err(invalid("Propose a rule with zehin note --rule"));
    }
    let new = !m.path(&note)?.exists();
    let id = request.author.id.clone();
    let saved = m.write(request);
    if saved.is_err() && m.kept(&id) {
        // It will be saved. Do not ask the agent for it again.
        s.wrote = true;
        s.store(m)?
    }
    saved?;
    let new = if new { " (new note)" } else { "" };
    Ok(format!("Saved in {note}{new}.\n"))
}

fn note(
    m: &mut Memory,
    cwd: &Path,
    s: &mut session::Session,
    mut author: Author,
    o: &Options,
    candidates: Option<zehin_core::search::ask::Answer>,
) -> io::Result<String> {
    let day = today();
    let to_list = o.task && o.place.is_none();
    let note = if to_list && m.roles.tasks.is_empty() {
        format!("{}/{day}.md", m.roles.daily)
    } else if to_list {
        m.roles.tasks.clone()
    } else {
        let place = o.place.as_ref().unwrap_or(&Place::Here);
        places::target(m, cwd, place)?.unwrap_or_else(|| places::inbox(m, cwd))
    };
    let old = read(m, &note)?;
    let mut text = o.text.to_owned();
    if o.said {
        author.origin = "you".into();
    } else if let Some(url) = o.from {
        author.origin = "outside".into();
        text += &format!(" ({url})")
    }
    let mut crossed = vec![];
    if let Some(words) = o.replaces {
        // The answer would show lines of it.
        if m.hides(&note) && !author.owner() {
            return Err(invalid(&format!(
                "{note} is hidden from agents, so they cannot replace a line there. Nothing is saved. Leave --replaces out to add yours"
            )));
        }
        let owner = o.said || author.owner();
        let line = replaced_line(m, &note, &old, words, owner)?;
        text += &replaced::instead_of(&line);
        crossed.push((line.clone(), replaced::cross_out(&line, &day)))
    }
    let text = match to_list {
        true => format!("- [ ] {text} ({day})"),
        false => entry(&old, &day, &text, o.task),
    };
    let saved = (note.clone(), author.id.clone());
    let gone = crossed.first().map(|(line, _)| line.trim().to_owned());
    let request = Request {
        author,
        cwd: cwd.into(),
        note,
        text,
        crossed,
        ..Request::default()
    };
    let mut out = save(m, s, request)?;
    if let Some(line) = gone {
        out += &format!("Crossed out there: {line}\n")
    }
    if let Some(answer) = candidates
        && m.reviewable(&saved.0)
    {
        let hits = answer
            .passages
            .into_iter()
            .map(|p| (p.path, p.line, p.sentence));
        match m.suggestions(&saved.0, &saved.1, hits) {
            Ok(text) => out += &text,
            Err(e) => report(&m.dir, &e),
        }
    }
    Ok(out)
}

fn done(
    m: &mut Memory,
    cwd: &Path,
    s: &mut session::Session,
    author: Author,
    o: &Options,
) -> io::Result<String> {
    let day = today();
    let place = places::place(m, cwd)?;
    if s.daily.is_empty() {
        s.daily = format!("{}/{day}.md", m.roles.daily);
        let gap = match read(m, &s.daily)?.trim().is_empty() {
            true => "",
            false => "\n",
        };
        s.heading = format!("{gap}## {} · {place} · {}", clock(), author.label());
    }
    // A session can span midnight. Keep its date, but use today's folder.
    let file = s.daily.rsplit('/').next().unwrap();
    let mut note = format!("{}/{file}", m.roles.daily);
    if note != s.daily {
        s.daily.clone_from(&note);
    } else if !s.entry.is_empty()
        && !m.path(&note)?.parent().is_some_and(Path::is_dir)
        && let Some(moved) = m.moved_day(&note, &s.entry)?
    {
        note = moved;
    }
    let list = m.roles.tasks.clone();
    let mut text = format!("{}\n{}", s.heading, o.text);
    if list.is_empty() {
        for open in &o.open {
            text += &format!("\n- [ ] {open}")
        }
    }
    let replace = s.entry.clone();
    s.entry.push(author.id.clone());
    s.summary = o.text.into();
    // Known before the write, so an interrupted session still replaces this
    // entry and does not add a second one.
    s.store(m)?;
    let request = Request {
        author: author.clone(),
        cwd: cwd.into(),
        note,
        text,
        replace,
        ..Request::default()
    };
    let mut out = save(m, s, request)?;
    if list.is_empty() || o.open.is_empty() {
        return Ok(out);
    }
    // Points the owner has ticked or changed are the owner's now.
    let old = read(m, &list)?;
    let ours = |a: &Author| a.session == author.session && s.tasks.contains(&a.id);
    let others = (rows(&old).zip(m.authors(&list, &old))).filter(|(_, a)| !ours(a));
    let others = others.map(|(l, _)| l).collect::<Vec<_>>();
    let new = o.open.iter().filter(|open| {
        let known = |l: &&str| l.contains(&format!("] {open} ("));
        !others.iter().any(known)
    });
    let lines = new.map(|open| format!("- [ ] {open} ({place} · {day})"));
    let text = lines.collect::<Vec<_>>().join("\n");
    if text.is_empty() {
        return Ok(out);
    }
    let id = format!("{}-open", author.id);
    let replace = s.tasks.clone();
    s.tasks.push(id.clone());
    s.store(m)?;
    let request = Request {
        author: Author { id, ..author },
        cwd: cwd.into(),
        note: list,
        text,
        replace,
        ..Request::default()
    };
    out += &save(m, s, request)?;
    Ok(out)
}

// For an agent without hooks. What it writes from this folder today gets the
// name it gives here.
fn page(m: &mut Memory, cwd: &Path, args: &[String]) -> io::Result<String> {
    let mut s = session::current(m, cwd, "page")?;
    match args {
        [] => (),
        [flag, name] if flag == "--agent" => {
            let name = name.trim();
            let taken = ["", "you", "old", "outside", "unknown"];
            if taken.contains(&name.to_lowercase().as_str()) || name.contains(['\n', '\r']) {
                return Err(invalid("Expected the name of an agent"));
            }
            s.author.agent = name.into();
            s.store(m)?
        }
        _ => return Err(invalid("Expected --agent NAME")),
    }
    if !session::busy(m)? {
        m.scan(&Observation::outside())?;
    }
    let page = page::opening(m, &s, false);
    s.log(m, "page", serde_json::json!({"source":"page","text":page}));
    Ok(page)
}

// Agents keep working while the owner reads, so hold no lock between the
// question and the answer.
fn approve(
    state: &Path,
    folder: &Path,
    cwd: &Path,
    input: &mut impl BufRead,
    out: &mut impl Write,
) -> io::Result<String> {
    let asks = {
        let mut m = Memory::open(state, folder)?;
        session::nobody_approves(&m)?;
        if !session::busy(&m)? {
            m.scan(&Observation::outside())?;
        }
        page::asks(&m, cwd)?
    };
    if asks.is_empty() {
        return Ok("Nothing waits for approval.\n".into());
    }
    for ask in asks {
        writeln!(out, "{}", ask.title())?;
        for line in ask.lines() {
            // A control character could rewrite what was shown before it.
            let line = line.replace(|c: char| c.is_control() && c != '\t', "\u{fffd}");
            writeln!(out, "  {line}")?
        }
        write!(out, "Use this? [y/N] ")?;
        out.flush()?;
        let mut answer = String::new();
        if input.read_line(&mut answer)? == 0 {
            return Err(invalid("Review interrupted"));
        }
        let yes = matches!(answer.trim().to_lowercase().as_str(), "y" | "yes");
        let mut m = Memory::open(state, folder)?;
        session::nobody_approves(&m)?;
        ask.answer(&mut m, cwd, yes)?;
    }
    Ok(String::new())
}

fn hook(state: &Path, agent: &str, input: &mut impl BufRead) -> io::Result<String> {
    let agent = agents::find(agent)?;
    let Some(event) = agents::event(agent, &serde_json::from_reader(input)?) else {
        return Ok(String::new());
    };
    let name = event.name.clone();
    let folder = active(state)?;
    let result = (|| {
        let ready = session::Ready::new(state, &whereis(&folder)?, event);
        session::hook(&mut Memory::open(state, &folder)?, agent, ready)
    })();
    let reply = match result {
        // Silence would look as if there were no rules.
        Err(e) if name == "SessionStart" => {
            report(&place(state), &e);
            Some(session::Reply::Page(format!(
                "Zehin could not read my notes in `{}`: {e}. You have none of my rules or decisions now. Tell me so, and see `zehin status`.\n",
                shown(&folder)
            )))
        }
        result => result?,
    };
    let text = reply.map(|r| agents::answer(agent, &name, &r).to_string());
    Ok(text.unwrap_or_default())
}

// Where to report a fault even when the memory does not open.
fn place(state: &Path) -> PathBuf {
    active(state)
        .map(|root| directory(state, &root.canonicalize().unwrap_or(root)))
        .unwrap_or_else(|_| state.join("memory"))
}

fn execute(args: &[String], input: &mut impl BufRead, out: &mut impl Write) -> io::Result<String> {
    let Some((cmd, rest)) = args.split_first() else {
        return Ok(HELP.into());
    };
    if [cmd, rest.first().unwrap_or(cmd)]
        .into_iter()
        .any(|a| a == "--help" || a == "-h")
    {
        return Ok(HELP.into());
    }
    let state = state()?;
    if cmd == "setup" {
        return setup::setup(&state, rest);
    }
    if cmd == "hook" && rest.len() == 2 && rest[0] == "--agent" {
        return hook(&state, &rest[1], input);
    }
    let folder = active(&state)?;
    let cwd = env::current_dir()?.canonicalize()?;
    if cmd == "approve" && rest.is_empty() {
        session::owner_only()?;
        return approve(&state, &folder, &cwd, input, out);
    }
    let answer = if cmd == "find" && !rest.is_empty() {
        Some(find::ask(&whereis(&folder)?, &state, rest)?)
    } else {
        None
    };
    let mut m = Memory::open(&state, &folder)?;
    if let Some(answer) = answer {
        let shown = find::display(&m, &answer)?;
        let s = session::current(&m, &cwd, &rest[0])?;
        s.log(
            &m,
            "search",
            serde_json::json!({"phrases":rest,"found":shown.found}),
        );
        return Ok(shown.text);
    }
    match cmd.as_str() {
        "project" if rest.len() == 1 => places::link(&mut m, &cwd, &rest[0]),
        "project" if rest.is_empty() => {
            let name = places::project(&m, &cwd)?;
            Ok(format!("{}\n", name.as_deref().unwrap_or("No project")))
        }
        "archive" if rest.len() == 1 => places::archive(&mut m, &rest[0]),
        "page" => page(&mut m, &cwd, rest),
        "contradict" => m.contradict(rest),
        "note" | "done" => {
            let mut candidates = None;
            if cmd == "note" && m.review_enabled().unwrap_or(false) {
                let o = options(cmd, rest)?;
                if !o.task && !o.rule && o.replaces.is_none() && o.from.is_none() {
                    let root = m.root.clone();
                    drop(m);
                    candidates =
                        find::ask(&root, &state, &[o.text.chars().take(300).collect()]).ok();
                    m = Memory::open(&state, &folder)?;
                }
            }
            write(&mut m, &cwd, cmd, rest, candidates)
        }
        "rules" if rest.is_empty() => Ok(page::rules(&m, &cwd)),
        "status" if rest.is_empty() => session::status(&m),
        _ => Err(invalid(HELP)),
    }
}

pub fn run(
    args: &[String],
    mut stdin: impl BufRead,
    mut stdout: impl Write,
    mut stderr: impl Write,
) -> i32 {
    let result = execute(args, &mut stdin, &mut stdout).and_then(|s| {
        // The Qt executable does not run Rust's main or its exit handlers.
        stdout.write_all(s.as_bytes())?;
        stdout.flush()
    });
    match result {
        Ok(()) => 0,
        Err(e) if args.first().is_some_and(|arg| arg == "hook") => {
            if let Ok(state) = state() {
                report(&place(&state), &e);
            }
            0
        }
        Err(e) => {
            let _ = writeln!(stderr, "zehin: {e}");
            2
        }
    }
}

pub fn main_entry() -> i32 {
    let args = env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    run(
        &args,
        io::stdin().lock(),
        io::stdout().lock(),
        io::stderr().lock(),
    )
}
