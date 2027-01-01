// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Splice entries into existing JSON. Parsing borrowed raw values gives
//! byte positions without reformatting somebody else's settings.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json, value::RawValue};
use std::io::Write;
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs, io,
    path::{Path, PathBuf},
};
use zehin_core::disk;
use zehin_memory::*;
type Object<'a> = BTreeMap<String, &'a RawValue>;

/// What was in the settings before us, even if it was empty.
#[derive(Serialize, Deserialize, Default)]
struct Before {
    hooks: bool,
    events: BTreeSet<String>,
}

fn offset(all: &str, part: &str) -> usize {
    part.as_ptr() as usize - all.as_ptr() as usize
}

fn add(origin: &mut Vec<Option<usize>>, all: &str, object: &str, value: &str) -> String {
    let mut out = all.to_owned();
    let end = object[..object.len() - 1].trim_end();
    let n = offset(all, object) + end.len();
    let comma = if end.len() > 1 { "," } else { "" };
    let eol = if all.contains("\r\n") { "\r\n" } else { "\n" };
    let inserted = format!("{comma}{eol}  {value}");
    origin.splice(n..n, std::iter::repeat_n(None, inserted.len()));
    out.insert_str(n, &inserted);
    out
}

fn remove(origin: &mut Vec<Option<usize>>, all: &str, part: &str, name: Option<&str>) -> String {
    let mut start = offset(all, part);
    let mut end = start + part.len();
    if let Some(name) = name {
        let Some(pos) = all[..start].rfind(&format!("\"{name}\"")) else {
            return all.to_owned();
        };
        start = pos;
    }
    start = all[..start].trim_end().len();
    if all[..start].ends_with(',') {
        start -= 1
    } else if all[end..].trim_start().starts_with(',') {
        end = all.len() - all[end..].trim_start().len() + 1
    }
    origin.drain(start..end);
    format!("{}{}", &all[..start], &all[end..])
}

// Our own program among the files that Setup on Windows puts side by side:
// the one for a console.
fn program() -> io::Result<String> {
    let exe = env::current_exe()?;
    let console = exe
        .ancestors()
        .skip(1)
        .take(2)
        .map(|dir| dir.join("bin/zehin.exe"))
        .find(|p| cfg!(windows) && p.is_file());
    Ok(shown(&console.unwrap_or(exe)))
}

fn handler(agent: &str, event: &str) -> io::Result<Value> {
    let exe = program()?;
    let mut hook = if agent == "claude" {
        json!({"type":"command","command":exe,"args":["hook","--agent",agent]})
    } else {
        let command = if !cfg!(windows) {
            format!("'{}' hook --agent codex", exe.replace('\'', "'\\''"))
        } else if exe.contains(' ') {
            // PowerShell takes a quoted path for a text, cmd does not.
            format!("cmd /c \"{exe}\" hook --agent codex")
        } else {
            format!("{exe} hook --agent codex")
        };
        json!({"type":"command","command":command})
    };
    if event == "SessionStart" && agent == "codex" {
        hook["additionalContextLimit"] = json!(5000)
    }
    hook["timeout"] = json!(if event == "SessionEnd" { 3 } else { 15 });
    Ok(hook)
}

// Ours by what it runs. Somebody may have changed its time limit, moved it
// to another group or lost our record of it. A command that also runs
// something else is theirs.
fn ours(hook: &Value, agent: &str) -> bool {
    let command = hook["command"].as_str().unwrap_or_default();
    let chained = |s: &str| s.contains([';', '&', '|', '<', '>', '$', '`', '\n']);
    let wanted = |rest: &str| format!("{rest} ").contains(&format!("--agent {agent} "));
    let program = if let Some(args) = hook["args"].as_array() {
        let args = args.iter().filter_map(Value::as_str).collect::<Vec<_>>();
        if args.first() != Some(&"hook") || !wanted(&args.join(" ")) {
            return false;
        }
        command.to_owned()
    } else {
        let Some((program, rest)) = command.trim().split_once(" hook ") else {
            return false;
        };
        if chained(rest) || !wanted(rest) {
            return false;
        }
        let program = program.trim_end();
        let program = program.strip_prefix("cmd /c ").unwrap_or(program);
        let quoted = |q: char| program.strip_prefix(q)?.strip_suffix(q);
        match quoted('\'')
            .map(|p| p.replace("'\\''", "’"))
            .or(quoted('"').map(str::to_owned))
        {
            Some(p) if !p.contains(['\'', '"']) => p,
            None if !chained(program) && !program.contains([' ', '\t', '\'', '"']) => {
                program.into()
            }
            _ => return false,
        }
    };
    let name = program.rsplit(['/', '\\']).next().unwrap_or_default();
    let name = name.to_lowercase();
    let this = || {
        let exe = env::current_exe().unwrap_or_default();
        exe.file_name()
            .is_some_and(|n| n.to_string_lossy().to_lowercase() == name)
    };
    ["zehin", "zehin-agent"].contains(&name.trim_end_matches(".exe")) || this()
}

// The groups of every event, as they are written in the text.
fn groups(src: &str) -> io::Result<Vec<(String, &RawValue, Vec<&RawValue>)>> {
    let settings: Object = serde_json::from_str(src)?;
    let Some(hooks) = settings.get("hooks") else {
        return Ok(vec![]);
    };
    serde_json::from_str::<Object>(hooks.get())?
        .into_iter()
        .map(|(event, array)| Ok((event, array, serde_json::from_str(array.get())?)))
        .collect()
}

// Take out the first line of ours that `old` picks.
fn take_out(
    origin: &mut Vec<Option<usize>>,
    src: &str,
    agent: &str,
    before: &Before,
    mut old: impl FnMut(&str, &Value) -> bool,
) -> io::Result<Option<String>> {
    for (event, array, list) in groups(src)? {
        for group in &list {
            let Ok(object) = serde_json::from_str::<Object>(group.get()) else {
                continue;
            };
            let Some(hooks) = object.get("hooks") else {
                continue;
            };
            let hooks: Vec<&RawValue> = serde_json::from_str(hooks.get())?;
            for hook in &hooks {
                let value: Value = serde_json::from_str(hook.get())?;
                if !ours(&value, agent) || !old(&event, &value) {
                    continue;
                }
                return Ok(Some(if hooks.len() > 1 {
                    remove(origin, src, hook.get(), None)
                } else if list.len() > 1 || before.events.contains(&event) {
                    remove(origin, src, group.get(), None)
                } else {
                    remove(origin, src, array.get(), Some(&event))
                }));
            }
        }
    }
    Ok(None)
}

fn edit(
    origin: &mut Vec<Option<usize>>,
    mut src: String,
    agent: &str,
    before: &mut Before,
    delete: bool,
) -> io::Result<String> {
    if delete {
        let mut found = false;
        while let Some(next) = take_out(origin, &src, agent, before, |_, _| true)? {
            src = next;
            found = true
        }
        let settings: Object = serde_json::from_str(&src)?;
        if found
            && !before.hooks
            && let Some(hooks) = settings.get("hooks")
            && serde_json::from_str::<Object>(hooks.get())?.is_empty()
        {
            src = remove(origin, &src, hooks.get(), Some("hooks"))
        }
        serde_json::from_str::<Object>(&src)?;
        return Ok(src);
    }
    let mut events = vec!["SessionStart", "PreToolUse", "PostToolUse"];
    if agent == "claude" {
        events.push("PostToolUseFailure")
    }
    events.extend(["Stop", "SessionEnd"]);
    let mut wanted = BTreeMap::new();
    for event in &events {
        wanted.insert(*event, handler(agent, event)?);
    }
    let current = |event: &str, hook: &Value| {
        wanted
            .get(event)
            .is_some_and(|w| w["command"] == hook["command"] && w["args"] == hook["args"])
    };
    let installed = |src: &str| -> io::Result<Vec<(String, Value)>> {
        let mut found = vec![];
        for (event, _, list) in groups(src)? {
            for group in list {
                let group: Value = serde_json::from_str(group.get())?;
                for hook in group["hooks"].as_array().into_iter().flatten() {
                    if ours(hook, agent) {
                        found.push((event.clone(), hook.clone()))
                    }
                }
            }
        }
        Ok(found)
    };
    if installed(&src)?.is_empty() {
        let settings: Object = serde_json::from_str(&src)?;
        before.hooks = settings.contains_key("hooks");
        before.events.clear();
    }
    // The program has moved, or the line does not work as it is now.
    loop {
        let mut seen = BTreeSet::new();
        let next = take_out(origin, &src, agent, before, |event, hook| {
            !current(event, hook) || !seen.insert(event.to_owned())
        })?;
        match next {
            Some(next) => src = next,
            None => break,
        }
    }
    let settings: Object = serde_json::from_str(&src)?;
    if !settings.contains_key("hooks") {
        src = add(origin, &src, src.trim(), "\"hooks\":{}");
    }
    for event in events {
        if installed(&src)?.iter().any(|(e, _)| e == event) {
            continue;
        }
        let group = json!({"hooks":[&wanted[event]]}).to_string();
        let settings: Object = serde_json::from_str(&src)?;
        let hooks = settings["hooks"].get();
        src = if let Some(array) = serde_json::from_str::<Object>(hooks)?.get(event) {
            before.events.insert(event.into());
            add(origin, &src, array.get(), &group)
        } else {
            add(origin, &src, hooks, &format!("\"{event}\":[{group}]"))
        };
    }
    serde_json::from_str::<Object>(&src)?;
    Ok(src)
}

fn settings(agent: &str) -> io::Result<PathBuf> {
    let (var, default, name) = match agent {
        "claude" => ("CLAUDE_CONFIG_DIR", ".claude", "settings.json"),
        "codex" => ("CODEX_HOME", ".codex", "hooks.json"),
        _ => return Err(invalid("Expected claude or codex")),
    };
    let home = env::var_os(var)
        .map(PathBuf::from)
        .or_else(|| env::home_dir().map(|h| h.join(default)))
        .ok_or_else(|| invalid("No home directory"))?;
    Ok(home.join(name))
}

pub fn setup(state: &Path, args: &[String]) -> io::Result<String> {
    let mut folder = None;
    if Path::new("/.flatpak-info").exists() {
        return Err(invalid(
            "Agents cannot call the Flatpak. Install the download for Linux to use this",
        ));
    }
    let installed = ["claude", "codex"]
        .into_iter()
        .filter(|a| settings(a).is_ok_and(|p| p.parent().is_some_and(Path::is_dir)))
        .collect::<Vec<_>>()
        .join(",");
    let mut agents = installed.as_str();
    let (mut apply, mut delete) = (false, false);
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--folder" => {
                folder = Some(PathBuf::from(
                    it.next().ok_or_else(|| invalid("Missing folder"))?,
                ))
            }
            "--agents" => agents = it.next().ok_or_else(|| invalid("Missing agents"))?,
            "--apply" => apply = true,
            "--remove" => delete = true,
            _ => return Err(invalid("Unknown setup option")),
        }
    }
    if agents.is_empty() {
        return Err(invalid(
            "No agent found. Name one with --agents claude or --agents codex",
        ));
    }
    let mut out = String::new();
    let base = state.join("memory");
    let mut changes = vec![];
    let mut faults = vec![];
    for agent in agents.split(',') {
        let path = settings(agent)?;
        let file = base.join(format!("setup-{}.json", key(&path.to_string_lossy())));
        let mut before: Before = load(&file).unwrap_or_else(|e| {
            report(&base, &e);
            Before::default()
        });
        let edited = optional(fs::read_to_string(&path)).and_then(|old| {
            let src = old.as_deref().unwrap_or("{}\n");
            let mut origin = (0..src.len()).map(Some).collect::<Vec<_>>();
            let new = edit(&mut origin, src.into(), agent, &mut before, delete)?;
            Ok((old, new, origin))
        });
        let (old, new, origin) = match edited {
            Ok(edited) => edited,
            // The other agent's settings can still be cleaned.
            Err(e) if delete => {
                faults.push(format!("{}: {e}", path.display()));
                continue;
            }
            Err(e) => return Err(invalid(&format!("{}: {e}", path.display()))),
        };
        if delete && old.is_none() {
            continue;
        }
        let src = old.as_deref().unwrap_or("{}\n");
        if src == new {
            continue;
        }
        out += &format!("{}\n", path.display());
        // Print the literal additions only. Other settings can contain secrets.
        if old.is_none() {
            out += &new
        } else if delete {
            let mut from = 0;
            for i in origin.into_iter().flatten().chain([src.len()]) {
                if i > from {
                    out += &src[from..i];
                }
                from = i + 1;
            }
        } else {
            for (i, c) in new.char_indices() {
                if origin[i].is_none() {
                    out.push(c)
                }
            }
        }
        out.push('\n');
        changes.push((path, old, new, file, before));
    }
    if !delete {
        let folder = match folder {
            Some(p) => p,
            None => active(state)?,
        }
        .canonicalize()?;
        if !folder.is_dir() {
            return Err(invalid("Missing notes folder"));
        }
        out += &format!("Agents can read all notes in {}.\n", shown(&folder));
        if apply {
            Memory::open(state, &folder)?;
            save(&base.join("active.json"), &folder)?;
        }
    }
    if apply {
        for (path, old, new, file, before) in changes {
            if optional(fs::read_to_string(&path))? != old {
                return Err(invalid("Settings changed during setup"));
            }
            private(path.parent().unwrap())?;
            match disk::replace_checked(
                &path,
                old.as_deref().map(str::as_bytes),
                |f| f.write_all(new.as_bytes()),
                || Ok(()),
            )? {
                disk::Swap::Raced => return Err(invalid("Settings changed during setup")),
                disk::Swap::Displaced => {
                    return Err(invalid(
                        "A simultaneous settings edit was kept beside the file",
                    ));
                }
                disk::Swap::Done => save(&file, &before)?,
            }
        }
    } else {
        out += "Preview only. Add --apply to write these changes.\n"
    }
    if !faults.is_empty() {
        return Err(invalid(&faults.join("\n")));
    }
    if !delete && agents.split(',').any(|a| a == "codex") {
        out += "In Codex, review the commands with /hooks.\n"
    }
    Ok(out)
}
