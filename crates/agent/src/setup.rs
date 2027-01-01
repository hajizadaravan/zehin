// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Splice entries into existing JSON. Parsing borrowed raw values gives
//! byte positions without reformatting somebody else's settings.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json, value::RawValue};
use std::io::Write;
use std::{
    collections::BTreeMap,
    env, fs, io,
    path::{Path, PathBuf},
};
use zehin_core::disk;
use zehin_memory::*;
type Object<'a> = BTreeMap<String, &'a RawValue>;

#[derive(Serialize, Deserialize, Default)]
struct Owned {
    wrapper: bool,
    groups: BTreeMap<String, (bool, Value)>,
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

fn handler(agent: &str, event: &str) -> io::Result<Value> {
    let exe = env::current_exe()?;
    let mut hook = if agent == "claude" {
        json!({"type":"command","command":exe,"args":["hook","--agent",agent]})
    } else {
        let command = if cfg!(windows) {
            // PowerShell takes a quoted path for a text, cmd does not.
            let exe = exe.display().to_string();
            let mark = if exe.contains(' ') { "\"" } else { "" };
            format!("{mark}{exe}{mark} hook --agent codex")
        } else {
            format!(
                "'{}' hook --agent codex",
                exe.display().to_string().replace('\'', "'\\''")
            )
        };
        json!({"type":"command","command":command})
    };
    if event == "SessionStart" && agent == "codex" {
        hook["additionalContextLimit"] = json!(5000)
    }
    hook["timeout"] = json!(if event == "SessionEnd" { 3 } else { 15 });
    Ok(json!({"hooks":[hook]}))
}

fn edit(
    origin: &mut Vec<Option<usize>>,
    mut src: String,
    agent: &str,
    owned: &mut Owned,
    delete: bool,
) -> io::Result<String> {
    let obj: Object = serde_json::from_str(&src)?;
    if !obj.contains_key("hooks") {
        if delete {
            return Ok(src);
        }
        owned.wrapper = true;
        src = add(origin, &src, src.trim(), "\"hooks\":{}");
    }
    for event in [
        "SessionStart",
        "PreToolUse",
        "PostToolUse",
        "PostToolUseFailure",
        "Stop",
        "SessionEnd",
    ] {
        if event == "PostToolUseFailure" && agent != "claude" {
            continue;
        }
        let obj: Object = serde_json::from_str(&src)?;
        let raw = obj["hooks"].get();
        let groups: Object = serde_json::from_str(raw)?;
        let array = groups.get(event).map(|r| r.get());
        let list: Vec<&RawValue> = serde_json::from_str(array.unwrap_or("[]"))?;
        let has = |value: &Value| {
            list.iter()
                .find(|r| serde_json::from_str::<Value>(r.get()).is_ok_and(|v| &v == value))
        };
        if delete {
            if let Some((created, value)) = owned.groups.remove(event)
                && let Some(part) = has(&value)
            {
                src = if created && list.len() == 1 {
                    remove(origin, &src, array.unwrap(), Some(event))
                } else {
                    remove(origin, &src, part.get(), None)
                };
            }
        } else {
            let value = handler(agent, event)?;
            if has(&value).is_some() {
                continue;
            }
            // Zehin moved: take the old line out first. A line somebody has
            // edited is theirs, and a second one would run beside it.
            if let Some((_, old)) = owned.groups.get(event) {
                let edited = list
                    .iter()
                    .any(|r| r.get().contains("--agent") && r.get().contains("zehin"));
                if has(old).is_some() {
                    src = edit(origin, src, agent, owned, true)?;
                    return edit(origin, src, agent, owned, false);
                } else if edited {
                    return Err(invalid(
                        "A Zehin hook was edited by hand. Remove it, then run setup again",
                    ));
                }
            }
            owned
                .groups
                .insert(event.into(), (array.is_none(), value.clone()));
            src = if let Some(array) = array {
                add(origin, &src, array, &value.to_string())
            } else {
                add(origin, &src, raw, &format!("\"{event}\":[{value}]"))
            };
        }
    }
    let obj: Object = serde_json::from_str(&src)?;
    if delete && owned.wrapper && serde_json::from_str::<Object>(obj["hooks"].get())?.is_empty() {
        src = remove(origin, &src, obj["hooks"].get(), Some("hooks"));
        owned.wrapper = false;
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
    for agent in agents.split(',') {
        let path = settings(agent)?;
        let file = base.join(format!("setup-{}.json", key(&path.to_string_lossy())));
        let mut owned: Owned = load(&file)?;
        let old = optional(fs::read_to_string(&path))?;
        if delete && old.is_none() {
            continue;
        }
        let src = old.as_deref().unwrap_or("{}\n");
        let mut origin = (0..src.len()).map(Some).collect::<Vec<_>>();
        let new = edit(&mut origin, src.into(), agent, &mut owned, delete)?;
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
        changes.push((path, old, new, file, owned));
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
        out += &format!("Agents can read all notes in {}.\n", folder.display());
        if apply {
            Memory::open(state, &folder)?;
            save(&base.join("active.json"), &folder)?;
        }
    }
    if apply {
        for (path, old, new, file, owned) in changes {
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
                disk::Swap::Done => save(&file, &owned)?,
            }
        }
    } else {
        out += "Preview only. Add --apply to write these changes.\n"
    }
    if !delete && agents.split(',').any(|a| a == "codex") {
        out += "In Codex, review the commands with /hooks.\n"
    }
    Ok(out)
}
