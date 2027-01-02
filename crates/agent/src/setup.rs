// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Splice entries into existing JSON. Parsing borrowed raw values gives
//! byte positions without reformatting somebody else's settings.
use crate::agents::{self, AGENTS, Agent, Form};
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
    #[serde(default)]
    version: bool,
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

// The commands of one entry: a group of them, or a single one.
fn commands(entry: &RawValue) -> io::Result<Option<Vec<&RawValue>>> {
    let Ok(object) = serde_json::from_str::<Object>(entry.get()) else {
        return Ok(None);
    };
    match object.get("hooks") {
        Some(hooks) => Ok(Some(serde_json::from_str(hooks.get())?)),
        None if object.contains_key("command") => Ok(Some(vec![entry])),
        None => Ok(None),
    }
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
            let Some(hooks) = commands(group)? else {
                continue;
            };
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
    kind: &Agent,
    form: Form,
    before: &mut Before,
    delete: bool,
) -> io::Result<String> {
    let agent = kind.id;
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
        let settings: Object = serde_json::from_str(&src)?;
        if before.version
            && settings.len() == 1
            && let Some(version) = settings.get("version")
        {
            src = remove(origin, &src, version.get(), Some("version"))
        }
        serde_json::from_str::<Object>(&src)?;
        return Ok(src);
    }
    let exe = program()?;
    let mut wanted = BTreeMap::new();
    for event in kind.events {
        wanted.insert(*event, agents::handler(kind, event, &exe));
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
                for hook in commands(group)?.into_iter().flatten() {
                    let hook: Value = serde_json::from_str(hook.get())?;
                    if ours(&hook, agent) {
                        found.push((event.clone(), hook))
                    }
                }
            }
        }
        Ok(found)
    };
    if installed(&src)?.is_empty() {
        let settings: Object = serde_json::from_str(&src)?;
        before.hooks = settings.contains_key("hooks");
        before.version = false;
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
    let version = settings.contains_key("version");
    if !settings.contains_key("hooks") {
        src = add(origin, &src, src.trim(), "\"hooks\":{}");
    }
    if form == Form::List && !version {
        src = add(origin, &src, src.trim(), "\"version\":1");
        before.version = true
    }
    for event in kind.events.iter().copied() {
        if installed(&src)?.iter().any(|(e, _)| e == event) {
            continue;
        }
        let group = match form {
            Form::List => wanted[event].to_string(),
            _ => json!({"hooks":[&wanted[event]]}).to_string(),
        };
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

// The one entry that has our name.
fn named(
    origin: &mut Vec<Option<usize>>,
    mut src: String,
    agent: &Agent,
    delete: bool,
) -> io::Result<String> {
    const NAME: &str = "zehin";
    let wanted = agents::entry(agent, &program()?);
    let settings: Object = serde_json::from_str(&src)?;
    if let Some(now) = settings.get(NAME) {
        let same = serde_json::from_str::<Value>(now.get())? == wanted;
        if same && !delete {
            return Ok(src);
        }
        src = remove(origin, &src, now.get(), Some(NAME))
    }
    if !delete {
        let entry = format!("\"{NAME}\":{wanted}");
        src = add(origin, &src, src.trim(), &entry)
    }
    serde_json::from_str::<Object>(&src)?;
    Ok(src)
}

// A file of our own is only ours while it says so.
fn whole(old: Option<&str>, agent: &Agent, form: Form) -> io::Result<String> {
    let exe = match form {
        Form::Words => short()?,
        _ => program()?,
    };
    let ours = |old: &str| match form {
        Form::Hooks => old.contains(&format!("hook --agent {}", agent.id)),
        _ => rows(old).next().is_some_and(|l| l.contains(agents::MARK)),
    };
    match old {
        Some(old) if !ours(old) => Err(invalid("This file is not Zehin's. Give it another name")),
        _ => Ok(agents::text(agent, form, &exe)),
    }
}

// The language of the names in a new folder, as the system has it.
fn language() -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .find_map(|k| env::var(k).ok().filter(|v| !v.is_empty()))
        .unwrap_or_default()
}

/// What to put into a folder that Zehin has not seen yet.
fn first_day(
    state: &Path,
    folder: &Path,
    language: &str,
    answers: &starter::Answers,
) -> io::Result<starter::Start> {
    if folder.is_dir() {
        let root = folder.canonicalize()?;
        if directory(state, &root).join("ready").exists() {
            return Ok(starter::Start {
                roles: load(&root.join(".zehin/memory.json"))?,
                ..Default::default()
            });
        }
    } else if folder.exists() {
        return Err(invalid(&format!("{} is not a folder", shown(folder))));
    } else {
        let parent = std::path::absolute(folder)?;
        let parent = parent.parent().unwrap_or(Path::new("/"));
        if !parent.is_dir() {
            return Err(invalid(&format!(
                "There is no folder {}, so {} cannot be made in it. Check the path",
                shown(parent),
                folder.file_name().unwrap_or_default().to_string_lossy()
            )));
        }
    }
    starter::plan(folder, language, answers)
}

/// One settings file as it will be, and the lines that make the difference.
struct Change {
    path: PathBuf,
    old: Option<String>,
    /// Nothing: the file goes away.
    new: Option<String>,
    lines: String,
    record: Option<(PathBuf, Before)>,
}

fn change(
    base: &Path,
    agent: &Agent,
    path: PathBuf,
    form: Form,
    delete: bool,
) -> io::Result<Option<Change>> {
    // Accounts can share one file by a link.
    let path = path.canonicalize().unwrap_or(path);
    let fault = |e: io::Error| invalid(&format!("{}: {e}", path.display()));
    let old = optional(fs::read_to_string(&path)).map_err(fault)?;
    if delete && old.is_none() {
        return Ok(None);
    }
    if matches!(form, Form::Hooks | Form::Script(_) | Form::Words) {
        let text = whole(old.as_deref(), agent, form).map_err(fault)?;
        if !delete && old.as_ref() == Some(&text) {
            return Ok(None);
        }
        let about = |text: &str| match form {
            // What it does, and not how.
            Form::Script(_) => {
                let about = rows(text).take_while(|l| l.starts_with("//"));
                let about = about.map(|l| l[2..].trim()).collect::<Vec<_>>();
                about.join("\n")
            }
            _ => text.to_owned(),
        };
        return Ok(Some(Change {
            lines: about(old.as_deref().filter(|_| delete).unwrap_or(&text)),
            new: (!delete).then_some(text),
            path,
            old,
            record: None,
        }));
    }
    let file = base.join(format!("setup-{}.json", key(&path.to_string_lossy())));
    let mut before: Before = load(&file).unwrap_or_else(|e| {
        report(base, &e);
        Before::default()
    });
    let src = old.as_deref().unwrap_or("{}\n");
    let mut origin = (0..src.len()).map(Some).collect::<Vec<_>>();
    let new = match form {
        Form::Entry => named(&mut origin, src.into(), agent, delete),
        _ => edit(&mut origin, src.into(), agent, form, &mut before, delete),
    }
    .map_err(fault)?;
    if src == new {
        return Ok(None);
    }
    // Show the literal additions only. Other settings can contain secrets.
    let mut lines = String::new();
    if old.is_none() {
        lines.clone_from(&new)
    } else if delete {
        let mut from = 0;
        for i in origin.into_iter().flatten().chain([src.len()]) {
            if i > from {
                lines += &src[from..i];
            }
            from = i + 1;
        }
    } else {
        for (i, c) in new.char_indices() {
            if origin[i].is_none() {
                lines.push(c)
            }
        }
    }
    Ok(Some(Change {
        path,
        old,
        new: Some(new),
        lines,
        record: Some((file, before)),
    }))
}

impl Change {
    fn write(self) -> io::Result<()> {
        if optional(fs::read_to_string(&self.path))? != self.old {
            return Err(invalid("Settings changed during setup"));
        }
        let Some(new) = self.new else {
            return fs::remove_file(&self.path);
        };
        private(self.path.parent().unwrap())?;
        match disk::replace_checked(
            &self.path,
            self.old.as_deref().map(str::as_bytes),
            |f| f.write_all(new.as_bytes()),
            || Ok(()),
        )? {
            disk::Swap::Raced => Err(invalid("Settings changed during setup")),
            disk::Swap::Displaced => Err(invalid(
                "A simultaneous settings edit was kept beside the file",
            )),
            disk::Swap::Done => match &self.record {
                Some((file, before)) => save(file, before),
                None => Ok(()),
            },
        }
    }
}

/// Every file that has to change for an agent, in all its accounts.
fn changes(
    base: &Path,
    agent: &Agent,
    folders: &[PathBuf],
    delete: bool,
) -> io::Result<Vec<Change>> {
    let mut all = vec![];
    for folder in folders {
        for (file, form) in agent.files {
            all.extend(change(base, agent, folder.join(file), *form, delete)?)
        }
    }
    Ok(all)
}

// In one account at least, Zehin is called and can be found.
fn turned_on(base: &Path, agent: &Agent, folders: &[PathBuf]) -> bool {
    let (file, form) = agent.files[0];
    folders.iter().any(|folder| {
        let path = folder.join(file);
        if let Form::Hooks | Form::Script(_) = form {
            let text = fs::read_to_string(&path).unwrap_or_default();
            let exe = program().map(|exe| json!(exe).to_string());
            let exe = exe.as_deref().unwrap_or("\"\"").trim_matches('"');
            whole(Some(&text), agent, form).is_ok() && text.contains(exe)
        } else {
            path.exists() && matches!(change(base, agent, path, form, false), Ok(None))
        }
    })
}

// The agents that are used on this computer.
fn installed() -> Vec<&'static Agent> {
    (AGENTS.iter())
        .filter(|a| !a.homes().folders.is_empty())
        .collect()
}

fn flatpak() -> bool {
    Path::new("/.flatpak-info").exists()
}

// A window started from the desktop may not know where a terminal finds
// programs, so the whole path is the safe answer there.
fn short() -> io::Result<String> {
    let name = if cfg!(windows) { "zehin.exe" } else { "zehin" };
    let known = env::var_os("PATH")
        .is_some_and(|all| env::split_paths(&all).any(|dir| dir.join(name).is_file()));
    match known {
        true => Ok("zehin".to_owned()),
        false => program(),
    }
}

fn instruction() -> io::Result<String> {
    let exe = short()?;
    let exe = match exe.contains(' ') {
        true => format!("\"{exe}\""),
        false => exe,
    };
    Ok(format!(
        "At the start of a session run `{exe} page --agent \"Your name\"` and follow it."
    ))
}

/// What the window asks for. Without `agents` nobody's settings change.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Wish {
    folder: PathBuf,
    language: String,
    name: String,
    projects: Vec<String>,
    rules: Vec<String>,
    agents: Option<Vec<String>>,
    /// The folder is made now, so nothing may be there yet.
    new: bool,
}

#[derive(Serialize)]
struct Spot {
    role: &'static str,
    path: String,
    new: bool,
}

/// The literal difference in one file, or in several alike.
#[derive(Serialize)]
struct Lines {
    file: String,
    lines: String,
}

#[derive(Serialize, Default)]
struct Choice {
    name: &'static str,
    title: &'static str,
    on: bool,
    /// How many accounts it has on this computer.
    accounts: usize,
    untried: bool,
    /// It hears Zehin with its first step, not when the session begins.
    late: bool,
    /// What turning it on adds, and what turning it off takes out.
    adds: Vec<Lines>,
    takes: Vec<Lines>,
    /// Why its settings cannot be changed.
    fault: String,
}

#[derive(Serialize)]
pub struct Offer {
    spots: Vec<Spot>,
    agents: Vec<Choice>,
    /// For the instructions of any other agent.
    other: String,
    /// This folder is the one agents ask for.
    here: bool,
    elsewhere: String,
    flatpak: bool,
}

fn spots(folder: &Path, start: &starter::Start, language: &str) -> Vec<Spot> {
    let r = &start.roles;
    let first = |list: &[String]| list.first().cloned().unwrap_or_default();
    let guide = starter::guide(language);
    let mut all = vec![
        ("guide", guide),
        ("about", first(&r.about)),
        ("rules", first(&r.rules)),
        ("tasks", r.tasks.clone()),
        ("projects", r.projects.clone()),
    ];
    let inside = format!("{}/", r.projects);
    let projects = start.files.iter().filter(|(p, _)| p.starts_with(&inside));
    all.extend(projects.map(|(p, _)| ("project", p.clone())));
    all.extend([
        ("knowledge", r.knowledge.clone()),
        ("people", r.people.clone()),
        ("daily", r.daily.clone()),
        ("inbox", r.inbox.clone()),
        ("templates", r.templates.clone()),
        ("archive", r.archive.clone()),
    ]);
    let made = |path: &String| {
        start.folders.contains(path) || start.files.iter().any(|(name, _)| name == path)
    };
    all.into_iter()
        .filter(|(_, path)| !path.is_empty())
        .map(|(role, path)| Spot {
            role,
            new: made(&path),
            path,
        })
        .filter(|s| s.new || folder.join(&s.path).exists())
        .collect()
}

fn same(a: &Path, b: &Path) -> bool {
    matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

/// What saying yes would do. Nothing is written.
pub fn offer(state: &Path, wish: &Wish) -> io::Result<Offer> {
    if wish.new && wish.folder.exists() {
        return Err(io::Error::from(io::ErrorKind::AlreadyExists));
    }
    let answers = starter::Answers {
        name: wish.name.clone(),
        projects: wish.projects.clone(),
        rules: wish.rules.clone(),
    };
    let start = first_day(state, &wish.folder, &wish.language, &answers)?;
    let now = active(state).ok();
    let here = now.as_ref().is_some_and(|f| same(f, &wish.folder));
    let base = state.join("memory");
    let mut choices = vec![];
    if !flatpak() {
        for agent in installed() {
            let homes = agent.homes();
            let mut choice = Choice {
                name: agent.id,
                title: agent_name(agent.id),
                on: here && turned_on(&base, agent, &homes.folders),
                accounts: homes.accounts,
                untried: agent.untried,
                late: agent.late,
                ..Choice::default()
            };
            let lines = |delete| -> io::Result<Vec<Lines>> {
                let mut all: Vec<Lines> = vec![];
                for c in changes(&base, agent, &homes.folders, delete)? {
                    let file = agents::named(&c.path);
                    let lines = c.lines.trim().trim_matches(',').trim();
                    match all.iter_mut().find(|l| l.lines == lines) {
                        Some(same) => same.file += &format!(", {file}"),
                        None => all.push(Lines {
                            file,
                            lines: lines.into(),
                        }),
                    }
                }
                Ok(all)
            };
            let both = lines(false).and_then(|adds| Ok((adds, lines(true)?)));
            match both {
                Ok((adds, takes)) => (choice.adds, choice.takes) = (adds, takes),
                Err(e) => choice.fault = e.to_string(),
            }
            choices.push(choice)
        }
    }
    Ok(Offer {
        spots: spots(&wish.folder, &start, &wish.language),
        agents: choices,
        other: instruction()?,
        here,
        elsewhere: now.filter(|_| !here).map(|f| shown(&f)).unwrap_or_default(),
        flatpak: flatpak(),
    })
}

/// Do it. Returns the note to read first, if one was written.
pub fn accept(state: &Path, wish: &Wish) -> io::Result<String> {
    let before = offer(state, wish)?;
    let base = state.join("memory");
    let wanted = wish.agents.as_deref().unwrap_or_default();
    let wants = |name: &str| wanted.iter().any(|a| a == name);
    // Settings that cannot be read stop it here, before anything is made.
    let mut ready = vec![];
    for choice in &before.agents {
        let agent = agents::find(choice.name)?;
        let wanted = wants(choice.name);
        if wanted || choice.on && wish.agents.is_some() {
            ready.extend(changes(&base, agent, &agent.homes().folders, !wanted)?)
        }
    }
    let answers = starter::Answers {
        name: wish.name.clone(),
        projects: wish.projects.clone(),
        rules: wish.rules.clone(),
    };
    let start = first_day(state, &wish.folder, &wish.language, &answers)?;
    starter::make(&wish.folder, &start)?;
    let folder = wish.folder.canonicalize()?;
    if !wanted.is_empty() {
        Memory::open(state, &folder)?;
        save(&base.join("active.json"), &folder)?
    } else if before.here && wish.agents.is_some() {
        optional(fs::remove_file(base.join("active.json")))?;
    }
    for change in ready {
        change.write()?
    }
    let made = |role: &str| before.spots.iter().find(|s| s.role == role && s.new);
    let first = made("guide")
        .or_else(|| made("about"))
        .or_else(|| made("rules"));
    Ok(first.map(|s| s.path.clone()).unwrap_or_default())
}

pub fn setup(state: &Path, args: &[String]) -> io::Result<String> {
    let mut folder = None;
    let mut language = language();
    if flatpak() {
        return Err(invalid(
            "Agents cannot call the Flatpak. Install the download for Linux to use this",
        ));
    }
    let installed = installed().iter().map(|a| a.id).collect::<Vec<_>>();
    let installed = installed.join(",");
    let mut names = installed.as_str();
    let (mut apply, mut delete) = (false, false);
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--folder" => {
                folder = Some(PathBuf::from(
                    it.next().ok_or_else(|| invalid("Missing folder"))?,
                ))
            }
            "--language" => {
                let name = it.next().ok_or_else(|| invalid("Missing language"))?;
                if !matches!(name.as_str(), "en" | "az") {
                    return Err(invalid("Expected --language en or --language az"));
                }
                language.clone_from(name)
            }
            "--agents" => names = it.next().ok_or_else(|| invalid("Missing agents"))?,
            "--apply" => apply = true,
            "--remove" => delete = true,
            _ => return Err(invalid("Unknown setup option")),
        }
    }
    // The folder is of use without one, and another agent can be told.
    if names.is_empty() && delete {
        return Err(invalid("No agent found. Name one with --agents"));
    }
    let mut out = String::new();
    let base = state.join("memory");
    let mut ready = vec![];
    let mut faults = vec![];
    for name in names.split(',').filter(|_| !names.is_empty()) {
        let agent = agents::find(name.trim())?;
        let mut folders = agent.homes().folders;
        if folders.is_empty() {
            folders.push(agent.home()?)
        }
        match changes(&base, agent, &folders, delete) {
            Ok(all) => {
                for change in all {
                    out += &format!("{}\n{}\n", shown(&change.path), change.lines);
                    ready.push(change)
                }
            }
            // The other agent's settings can still be cleaned.
            Err(e) if delete => faults.push(e.to_string()),
            Err(e) => return Err(e),
        }
    }
    if !delete {
        let folder = match folder {
            Some(p) => p,
            None => active(state)?,
        };
        let start = first_day(state, &folder, &language, &starter::Answers::default())?;
        let new = !folder.exists();
        if new || !start.files.is_empty() {
            let new = if new { " · new folder" } else { "" };
            out += &format!("{}{new}\n", shown(&folder));
            for name in &start.folders {
                out += &format!("  {name}/\n")
            }
            for (name, _) in &start.files {
                out += &format!("  {name}\n")
            }
        }
        if apply {
            starter::make(&folder, &start)?
        }
        let folder = if apply {
            folder.canonicalize()?
        } else {
            folder
        };
        out += &format!("Agents can read all notes in {}.\n", shown(&folder));
        if apply {
            Memory::open(state, &folder)?;
            save(&base.join("active.json"), &folder)?;
        }
    }
    if apply {
        for change in ready {
            change.write()?
        }
    } else {
        out += "Preview only. Add --apply to write these changes.\n"
    }
    if !faults.is_empty() {
        return Err(invalid(&faults.join("\n")));
    }
    if names.is_empty() {
        out += "No agent that Zehin knows was found on this computer.\n"
    }
    let named = |id| !delete && names.split(',').any(|a| a.trim() == id);
    if named("codex") {
        out += "In Codex, review the commands with /hooks.\n"
    }
    if named("grok") {
        out += "Grok runs the commands in folders you trust. It asks once for each.\n"
    }
    if !delete {
        out += &format!(
            "For another agent, write into its instructions: {}\n",
            instruction()?
        )
    }
    Ok(out)
}
