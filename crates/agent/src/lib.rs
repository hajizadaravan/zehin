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
    io::{self, BufRead, IsTerminal, Write},
    path::Path,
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
        let (note, line, replace) = if cmd == "done" {
            if s.daily.is_empty() {
                s.daily = format!("{}/{day}.md", m.roles.daily)
            }
            let rest = open.map_or(String::new(), |o| format!(" · {}: {o}", m.roles.open_label));
            let previous = s.entry.clone();
            // An identical replacement keeps the same line and its old id.
            if s.summary != text || s.open != open.unwrap_or_default() || previous.is_none() {
                s.entry = Some(author.id.clone());
            }
            s.summary = text.into();
            s.open = open.unwrap_or_default().into();
            (
                s.daily.clone(),
                format!("- {day} · {} · {text}{rest}", author.label()),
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
                " (said by you)".into()
            } else if let Some(url) = from {
                author.origin = "outside".into();
                format!(" ({url})")
            } else {
                String::new()
            };
            (note, format!("- {day} · {text}{source}"), None)
        };
        if m.roles.rules.contains(&note)
            || m.roles
                .project_rules
                .iter()
                .any(|file| Path::new(&note).ends_with(file))
        {
            return Err(invalid("Propose a rule with zehin note --rule"));
        }
        m.write(Request {
            author,
            cwd: cwd.into(),
            note: note.clone(),
            line,
            replace,
        })?;
        out += &format!("Saved in {note}.\n");
    }
    s.wrote = true;
    s.nothing = nothing;
    s.store(m)?;
    Ok(out)
}

fn execute(args: &[String], input: &mut impl BufRead, out: &mut impl Write) -> io::Result<String> {
    let Some((cmd, rest)) = args.split_first() else {
        return Ok(HELP.into());
    };
    if cmd == "--help" || cmd == "-h" {
        return Ok(HELP.into());
    }
    let state = state()?;
    if cmd == "setup" {
        return setup::setup(&state, rest);
    }
    let folder = active(&state)?;
    let mut m = Memory::open(&state, &folder)?;
    let cwd = env::current_dir()?.canonicalize()?;
    match cmd.as_str() {
        "find" if !rest.is_empty() => find::search(&m, rest),
        "project" if rest.len() <= 1 => Ok(format!(
            "{}\n",
            page::project(&m, &cwd, rest.first().map(String::as_str))?
                .as_deref()
                .unwrap_or("No project")
        )),
        "note" | "done" => write(&mut m, &cwd, cmd, rest),
        "rules" if rest.is_empty() => page::rules(&m, &cwd),
        "status" if rest.is_empty() => session::status(&m),
        "approve" if rest.is_empty() => {
            if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
                return Err(invalid("Approval requires a terminal"));
            }
            page::approve(&mut m, &cwd, |line| {
                write!(out, "Approve {}? [y/N] ", line.escape_debug())?;
                out.flush()?;
                let mut answer = String::new();
                if input.read_line(&mut answer)? == 0 {
                    return Err(invalid("Review interrupted"));
                }
                Ok(matches!(answer.trim(), "y" | "yes" | "Y"))
            })?;
            Ok(String::new())
        }
        "hook" if rest.len() == 2 && rest[0] == "--agent" => {
            session::hook(&mut m, &rest[1], serde_json::from_reader(input)?)
        }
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
                let dir = active(&state)
                    .map(|root| directory(&state, &root.canonicalize().unwrap_or(root)))
                    .unwrap_or_else(|_| state.join("memory"));
                report(&dir, &e);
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
