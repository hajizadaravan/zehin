// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Terminal interface shared by the desktop executable and the Windows
//! console program. No Qt application or background service is needed.
pub mod find;
mod page;
mod session;
mod setup;
use std::{
    env,
    io::{self, BufRead, Write},
    path::{Path, PathBuf},
};
use zehin_memory::*;

pub const HELP: &str = "Usage: zehin [folder]
       zehin find PHRASE [PHRASE ...]
       zehin note TEXT [--said | --from URL] [--project NAME]
       zehin note --rule TEXT
       zehin done TEXT [--open TEXT] | done --nothing
       zehin project [NOTE OR FOLDER]
       zehin rules | approve | status
       zehin setup [--folder F] [--agents claude,codex] [--remove] [--apply]
       zehin hook --agent claude|codex

Use ./find to open a folder named find. Use --version to show the version.
";

pub fn known(cmd: &str) -> bool {
    matches!(
        cmd,
        "find"
            | "note"
            | "done"
            | "project"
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
fn entry(old: &str, day: &str, text: &str) -> String {
    let last = rows(old).filter(|l| l.starts_with("## ")).last();
    match last {
        None => format!("- {day} · {text}"),
        Some(heading) if heading[3..].trim() == day => format!("- {text}"),
        Some(_) => {
            let gap = if rows(old).last().is_some_and(|l| l.trim().is_empty()) {
                ""
            } else {
                "\n"
            };
            format!("{gap}## {day}\n- {text}")
        }
    }
}

fn write(m: &mut Memory, cwd: &Path, cmd: &str, args: &[String]) -> io::Result<String> {
    let mut text = None;
    let mut project = None;
    let mut from = None;
    let mut open = None;
    let (mut said, mut rule, mut nothing) = (false, false, false);
    let mut it = args.iter();
    let mut id = env::var("ZEHIN_REQUEST_ID").ok();
    while let Some(arg) = it.next() {
        let mut value = || {
            it.next()
                .map(String::as_str)
                .ok_or_else(|| invalid("Missing value"))
        };
        match arg.as_str() {
            "--project" if cmd == "note" => project = Some(value()?),
            "--rule" if cmd == "note" => rule = true,
            "--said" if cmd == "note" => said = true,
            "--from" if cmd == "note" => from = Some(value()?),
            "--open" if cmd == "done" => open = Some(value()?),
            "--nothing" if cmd == "done" => nothing = true,
            "--id" => id = Some(value()?.into()),
            s if !s.starts_with("--") && text.is_none() => text = Some(s),
            _ => return Err(invalid("Unexpected argument")),
        }
    }
    if said && from.is_some()
        || rule && (said || from.is_some() || project.is_some())
        || nothing && (text.is_some() || open.is_some())
    {
        return Err(invalid("Incompatible options"));
    }
    let text = text.unwrap_or_default();
    if !nothing && text.trim().is_empty()
        || [Some(text), from, open]
            .into_iter()
            .flatten()
            .any(|s| s.contains(['\n', '\r']))
    {
        return Err(invalid("Expected one non-empty line"));
    }
    let mut s = session::current(m, cwd, text)?;
    let mut author = s.author.clone();
    author.id = id.unwrap_or_else(unique);
    let mut out = String::new();
    if rule {
        let file = m.dir.join("proposed.json");
        let mut list: Vec<Proposal> = load(&file)?;
        if !list.iter().any(|p| p.author.id == author.id) {
            list.push(Proposal {
                text: text.into(),
                author,
            });
            save(&file, &list)?;
        }
        out += "Rule proposed for review.\n";
    } else if !nothing {
        let day = today();
        let (note, entry, replace) = if cmd == "done" {
            if s.daily.is_empty() {
                s.daily = format!("{}/{day}.md", m.roles.daily);
                let fresh = optional(std::fs::read_to_string(m.path(&s.daily)?))?
                    .is_none_or(|t| t.trim().is_empty());
                let gap = if fresh { "" } else { "\n" };
                let place = page::place(m, cwd)?;
                s.heading = format!("{gap}## {} · {place} · {}", clock(), author.label());
            }
            let task = open.map_or(String::new(), |o| format!("\n- [ ] {o}"));
            let previous = s.entry.clone();
            s.entry.push(author.id.clone());
            s.summary = text.into();
            // Known before the write, so an interrupted session still
            // replaces this entry and does not add a second one.
            s.store(m)?;
            (
                s.daily.clone(),
                format!("{}\n{text}{task}", s.heading),
                previous,
            )
        } else {
            let note = page::target(m, cwd, project)?.unwrap_or_else(|| {
                format!(
                    "{}/{}.md",
                    m.roles.inbox,
                    cwd.file_name()
                        .unwrap_or("Inbox".as_ref())
                        .to_string_lossy()
                        .trim_start_matches('.')
                        .replace([':', '\\'], "_")
                )
            });
            let source = if said {
                author.origin = "you".into();
                String::new()
            } else if let Some(url) = from {
                author.origin = "outside".into();
                format!(" ({url})")
            } else {
                String::new()
            };
            let old = optional(std::fs::read_to_string(m.path(&note)?))?;
            let old = old.unwrap_or_default();
            (note, entry(&old, &day, &format!("{text}{source}")), vec![])
        };
        if m.roles.rule(&note) {
            return Err(invalid("Propose a rule with zehin note --rule"));
        }
        let new = !m.path(&note)?.exists();
        let id = author.id.clone();
        let saved = m.write(Request {
            author,
            cwd: cwd.into(),
            note: note.clone(),
            text: entry,
            replace,
            top: false,
        });
        if saved.is_err() && m.kept(&id) {
            // It will be saved. Do not ask the agent for it again.
            s.wrote = true;
            s.store(m)?
        }
        saved?;
        let new = if new { " (new note)" } else { "" };
        out += &format!("Saved in {note}{new}.\n");
    }
    s.wrote = true;
    s.nothing = nothing;
    s.store(m)?;
    Ok(out)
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
    let event: session::Event = serde_json::from_reader(input)?;
    let starts = event.starts();
    let folder = active(state)?;
    let result = (|| {
        let ready = session::Ready::new(state, &folder.canonicalize()?, event);
        session::hook(&mut Memory::open(state, &folder)?, agent, ready)
    })();
    match result {
        // Silence would look as if there were no rules.
        Err(e) if starts => {
            report(&place(state), &e);
            let page = format!(
                "Zehin could not read my notes in `{}`: {e}. You have none of my rules or decisions now. Tell me so, and see `zehin status`.\n",
                shown(&folder)
            );
            Ok(session::start(&page).to_string())
        }
        result => result,
    }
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
        Some(find::ask(&folder.canonicalize()?, &state, rest)?)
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
        "project" if rest.len() <= 1 => Ok(format!(
            "{}\n",
            page::project(&m, &cwd, rest.first().map(String::as_str))?
                .as_deref()
                .unwrap_or("No project")
        )),
        "note" | "done" => write(&mut m, &cwd, cmd, rest),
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
