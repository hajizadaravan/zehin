// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where things belong: the project of a working folder, and the note for a
//! subject, a person or a task.
use std::{
    collections::BTreeMap,
    env, fs, io,
    path::{Path, PathBuf},
};
use zehin_core::{Vault, fold};
use zehin_memory::*;

fn bare(path: &str) -> &str {
    path.strip_suffix(".md").unwrap_or(path)
}

fn there(m: &Memory, path: &str) -> bool {
    resolve(&m.root, path).is_ok_and(|p| p.exists())
}

// A finished project is in the archive, and one that grew has a folder.
fn locate(m: &Memory, p: &str) -> String {
    let (projects, archive) = (&m.roles.projects, &m.roles.archive);
    let inside = |dir: &str| Some(p.strip_prefix(dir)?.strip_prefix('/')?.to_owned());
    let other = match (inside(projects), inside(archive)) {
        (Some(rest), _) if !archive.is_empty() => format!("{archive}/{rest}"),
        (None, Some(rest)) => format!("{projects}/{rest}"),
        _ => p.to_owned(),
    };
    let names = [p, &other].into_iter().flat_map(|name| {
        let flat = format!("{}.md", bare(name));
        [name.to_owned(), bare(name).to_owned(), flat]
    });
    let mut found = names.filter(|name| there(m, name));
    found.next().unwrap_or_else(|| p.to_owned())
}

/// The note or folder of the project somebody works on.
pub fn project(m: &Memory, cwd: &Path) -> io::Result<Option<String>> {
    let map = load::<BTreeMap<PathBuf, String>>(&m.dir.join("projects.json"))?;
    if let Some(p) = cwd.ancestors().find_map(|dir| map.get(dir)) {
        return Ok(Some(locate(m, p)));
    }
    // Inside the notes the folder itself says it.
    let inside = cwd.strip_prefix(m.root.join(&m.roles.projects));
    let name = inside.ok().and_then(|p| p.iter().next()?.to_str());
    Ok(name.map(|name| format!("{}/{name}", m.roles.projects)))
}

/// Say which project a working folder belongs to, by its name or its path.
pub fn link(m: &mut Memory, cwd: &Path, name: &str) -> io::Result<String> {
    let path = name.replace('\\', "/");
    let path = path.trim_end_matches('/');
    let p = match there(m, path) || path.to_ascii_lowercase().ends_with(".md") {
        true => path.to_owned(),
        false => named_project(m, name)?,
    };
    let note = note_of(m, &p)?;
    m.path(&note)?;
    let file = m.dir.join("projects.json");
    // A damaged list cannot be read, but it can be started again.
    let mut map = load::<BTreeMap<PathBuf, String>>(&file).unwrap_or_else(|e| {
        report(&m.dir, &e);
        BTreeMap::new()
    });
    map.insert(cwd.into(), p.clone());
    save(&file, &map)?;
    // What agents wrote here before belongs to the project too.
    let inbox = inbox(m, cwd);
    let moved = match m.roles.rule(&note) || note == inbox {
        true => Ok(0),
        false => m.gather(&inbox, &note),
    };
    Ok(match moved {
        Ok(0) => format!("{p}\n"),
        Ok(1) => format!("{p}\n1 line moved there from {inbox}.\n"),
        Ok(n) => format!("{p}\n{n} lines moved there from {inbox}.\n"),
        Err(e) => {
            report(&m.dir, &format!("{inbox}: {e}"));
            format!("{p}\n{inbox} stays where it is: {e}\n")
        }
    })
}

/// Where the notes of a folder go that belongs to no project.
pub fn inbox(m: &Memory, cwd: &Path) -> String {
    let name = cwd.file_name().unwrap_or("Inbox".as_ref());
    let name = name.to_string_lossy();
    let name = name.trim_start_matches('.').replace([':', '\\'], "_");
    format!("{}/{name}.md", m.roles.inbox)
}

// What is called like this in a folder. Agents do not always repeat the
// capitals of a name, and a path to it is as good as the name.
fn named(m: &Memory, folder: &str, name: &str) -> io::Result<(String, bool)> {
    let given = shown(Path::new(name)).replace('\\', "/");
    let root = shown(&m.root).replace('\\', "/");
    // Programs on Windows write the letter of a drive either way.
    let inside = given.split_at_checked(root.len()).filter(|(a, rest)| {
        let same = *a == root || cfg!(windows) && a.eq_ignore_ascii_case(&root);
        same && (rest.is_empty() || rest.starts_with('/'))
    });
    let name = match inside {
        Some((_, rest)) => rest,
        // On Windows a path such as /etc has a root, but is not absolute.
        None if Path::new(&given).is_absolute() || given.starts_with('/') => {
            return Err(invalid("Expected a name or a path in the notes folder"));
        }
        None => &given,
    };
    let name = name.trim_start_matches("./").trim_matches('/');
    let name = (name.strip_prefix(folder))
        .and_then(|n| n.strip_prefix('/'))
        .unwrap_or(name);
    let name = bare(name);
    if name.trim().is_empty() {
        return Err(invalid("Missing name"));
    }
    let plain = |s: &str| fold(s).replace(['-', '_'], " ");
    let names = optional(fs::read_dir(resolve(&m.root, folder)?))?;
    let names = names
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|s| !s.starts_with('.'))
        .map(|s| bare(&s).to_owned())
        .collect::<Vec<_>>();
    let exact = names.iter().find(|s| *s == name);
    let same = exact.or_else(|| names.iter().find(|s| plain(s) == plain(name)));
    let path = format!("{folder}/{}", same.map_or(name, |s| s));
    resolve(&m.root, &path)?;
    Ok((path.clone(), same.is_some() || there(m, &path)))
}

fn named_project(m: &Memory, name: &str) -> io::Result<String> {
    let (new, found) = named(m, &m.roles.projects, name)?;
    if !found && !m.roles.archive.is_empty() {
        let (old, found) = named(m, &m.roles.archive, name)?;
        if found {
            return Ok(old);
        }
    }
    Ok(new)
}

// The note of something that is a note, a folder with one, or not there yet.
fn note_of(m: &Memory, p: &str) -> io::Result<String> {
    if p.to_ascii_lowercase().ends_with(".md") {
        return Ok(p.into());
    }
    resolve(&m.root, p)?;
    let name = p.rsplit('/').next().unwrap_or(p);
    let own = format!("{p}/{name}.md");
    for note in [format!("{p}/README.md"), own.clone(), format!("{p}.md")] {
        if m.root.join(&note).is_file() {
            return Ok(note);
        }
    }
    Ok(own)
}

/// Where a line goes.
pub enum Place<'a> {
    Here,
    Project(&'a str),
    Knowledge(&'a str),
    Person(&'a str),
}

/// The note for it. None: this folder belongs to no project.
pub fn target(m: &Memory, cwd: &Path, place: &Place) -> io::Result<Option<String>> {
    let (folder, name, what) = match place {
        Place::Here => {
            return match project(m, cwd)? {
                Some(p) => note_of(m, &p).map(Some),
                None => Ok(None),
            };
        }
        Place::Project(name) => return note_of(m, &named_project(m, name)?).map(Some),
        Place::Knowledge(name) => (&m.roles.knowledge, name, "knowledge"),
        Place::Person(name) => (&m.roles.people, name, "people"),
    };
    if folder.is_empty() {
        return Err(invalid(&format!(
            "No folder for {what} is named in .zehin/memory.json"
        )));
    }
    let (p, _) = named(m, folder, name)?;
    let note = match m.root.join(&p).is_dir() {
        true => note_of(m, &p)?,
        false => format!("{p}.md"),
    };
    Ok(Some(note))
}

/// The note with the rules of one project.
pub fn rules_note(m: &Memory, name: &str) -> io::Result<String> {
    let file = m.roles.project_rules.first();
    let file = file.ok_or_else(|| invalid("No name for the rules of a project"))?;
    Ok(format!("{}/{file}", bare(&named_project(m, name)?)))
}

/// A short name for where somebody works.
pub fn place(m: &Memory, cwd: &Path) -> io::Result<String> {
    let name = match project(m, cwd)? {
        Some(p) => PathBuf::from(bare(&p)),
        None => cwd.to_owned(),
    };
    let name = name.file_name().unwrap_or_default();
    Ok(name.to_string_lossy().into_owned())
}

/// Rules hold for everything in their folder and below it. Those of a
/// project without a folder are in the one that has its name.
pub fn project_rules(m: &Memory, cwd: &Path) -> io::Result<Vec<String>> {
    let Some(p) = project(m, cwd)? else {
        return Ok(vec![]);
    };
    let p = bare(&p);
    let mut dirs = vec![p];
    while let Some((dir, _)) = dirs[dirs.len() - 1].rsplit_once('/') {
        dirs.push(dir)
    }
    let names = dirs.iter().rev().flat_map(|dir| {
        let rules = m.roles.project_rules.iter();
        rules.map(move |name| format!("{dir}/{name}"))
    });
    let own = |n: &String| !m.roles.rules.contains(n);
    Ok(names.filter(own).collect())
}

/// Put a finished project away as a whole.
pub fn archive(m: &mut Memory, name: &str) -> io::Result<String> {
    let (projects, archive) = (m.roles.projects.clone(), m.roles.archive.clone());
    if archive.is_empty() {
        return Err(invalid(
            "No folder for the archive is named in .zehin/memory.json",
        ));
    }
    let (from, _) = named(m, &projects, name)?;
    let name = from[projects.len() + 1..].to_owned();
    let to = format!("{archive}/{name}");
    // A note without a folder can have one beside it for its rules.
    let parts = ["", ".md"].map(|end| (format!("{from}{end}"), format!("{to}{end}")));
    let parts = parts.into_iter().filter(|(p, _)| there(m, p));
    let parts = parts.collect::<Vec<_>>();
    if parts.is_empty() {
        return Err(invalid(&format!("No project {name} in {projects}")));
    }
    if there(m, &to) || there(m, &format!("{to}.md")) {
        return Err(invalid(&format!("{to} is already there. Rename one first")));
    }
    for (old, _) in &parts {
        m.settle(old)?
    }
    let dir = to.rsplit_once('/').map_or(archive.as_str(), |(dir, _)| dir);
    fs::create_dir_all(resolve(&m.root, dir)?)?;
    let mut vault = Vault::open(&m.root)?;
    for (old, new) in &parts {
        vault.move_to(Path::new(old), Path::new(dir))?;
        m.moved(old, new)?
    }
    Ok(format!("{from} is now {to}.\n"))
}

/// What an agent is told about where to put things. Only what is there, so
/// nobody starts a second folder beside the one somebody uses.
pub fn guide(m: &Memory, cwd: &Path) -> io::Result<String> {
    let r = &m.roles;
    let folder = |name: &str| !name.is_empty() && there(m, name) && !m.hides(name);
    let mut parts = vec![format!(
        "anything that has an end `--project \"Name\"` (`{}/`)",
        r.projects
    )];
    if folder(&r.knowledge) {
        parts.push(format!(
            "what stays useful beyond one project, also how-tos, books and ideas `--knowledge \"Subject\"` (`{}/`)",
            r.knowledge
        ))
    }
    if folder(&r.people) {
        parts.push(format!("a person `--person \"Name\"` (`{}/`)", r.people))
    }
    if !r.tasks.is_empty() {
        parts.push("a to-do or question for me `--task`".into())
    }
    parts.push("a rule for agents `--rule`".into());
    let mut out = format!("Where `zehin note` puts things: {}.", parts.join("; "));
    if !r.archive.is_empty() {
        out += " A finished project: `zehin archive \"Name\"`."
    }
    out += " If a decision replaces an earlier one, add `--replaces \"words of the old line\"`.\n";
    if let Some(name) = unlinked(m, cwd)? {
        out += &format!(
            "This folder belongs to no project yet, so notes go to `{}`. If I am working on something here, run `zehin project \"{name}\"` once.\n",
            inbox(m, cwd)
        )
    }
    Ok(out)
}

// The name to offer where a project seems to live.
fn unlinked(m: &Memory, cwd: &Path) -> io::Result<Option<String>> {
    let home = env::home_dir().and_then(|h| h.canonicalize().ok());
    if project(m, cwd)?.is_some() || cwd.starts_with(&m.root) || home.as_deref() == Some(cwd) {
        return Ok(None);
    }
    let Some(name) = cwd.file_name().and_then(|n| n.to_str()) else {
        return Ok(None);
    };
    let (path, found) = named(m, &m.roles.projects, name)?;
    let code = cwd.join(".git").exists();
    Ok((found || code).then(|| path[m.roles.projects.len() + 1..].to_owned()))
}
