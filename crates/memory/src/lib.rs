// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A folder's local history. Hold the folder lock from observation through
//! publication, including the recovery of an interrupted request.
mod actions;
pub mod history;
pub mod replaced;
mod review;
mod shared;
pub mod starter;
mod store;
mod write;
pub use history::{Author, agent_name, rows};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    env, fs, io,
    path::{Component, Path, PathBuf},
};
pub use store::{Memory, Observation, alike};
pub use write::{Proposal, Request, depth, insert, properties};
use zehin_core::{disk, write_atomic};

/// A pending tool call. Hooks and owner actions use the same expiry.
#[derive(Default, Serialize, Deserialize)]
pub struct Step {
    pub author: Author,
    pub command: String,
    pub cwd: PathBuf,
    pub start: i64,
    pub overlap: bool,
}
impl Step {
    pub fn fresh(&self) -> bool {
        !self.author.session.is_empty() && (0..=900_000).contains(&now().saturating_sub(self.start))
    }
}

pub fn key(s: &str) -> String {
    format!("{:016x}", disk::key(s.as_bytes()))
}
pub fn now() -> i64 {
    jiff::Timestamp::now().as_millisecond()
}
pub fn today() -> String {
    jiff::Zoned::now().date().to_string()
}
pub fn clock() -> String {
    jiff::Zoned::now().strftime("%H:%M").to_string()
}
/// The last `n` days, newest first.
pub fn days(n: i32) -> Vec<String> {
    let today = jiff::Zoned::now().date();
    (0..n)
        .filter_map(|i| today.checked_sub(jiff::Span::new().days(i)).ok())
        .map(|d| d.to_string())
        .collect()
}
pub fn unique() -> String {
    format!(
        "{}-{}",
        std::process::id(),
        jiff::Timestamp::now().as_nanosecond()
    )
}
pub fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.to_owned())
}
pub fn optional<T>(r: io::Result<T>) -> io::Result<Option<T>> {
    match r {
        Ok(x) => Ok(Some(x)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}
pub fn load<T: DeserializeOwned + Default>(path: &Path) -> io::Result<T> {
    match optional(fs::read(path))? {
        None => Ok(T::default()),
        Some(bytes) => {
            // Some editors on Windows put a mark in front of the text.
            let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
            serde_json::from_slice(bytes).map_err(|e| invalid(&format!("{}: {e}", path.display())))
        }
    }
}
pub fn save(path: &Path, value: &impl Serialize) -> io::Result<()> {
    write_atomic(path, &serde_json::to_vec(value)?)
}
pub fn private(dir: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.recursive(true).create(dir)
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Roles {
    pub version: u32,
    pub about: Vec<String>,
    pub rules: Vec<String>,
    pub projects: String,
    pub project_rules: Vec<String>,
    pub daily: String,
    pub inbox: String,
    /// What has no project, and questions for the owner. Empty: these go
    /// into the note of the day.
    pub tasks: String,
    /// What stays useful in more than one project.
    pub knowledge: String,
    pub people: String,
    pub templates: String,
    pub archive: String,
    pub open: Vec<String>,
    pub open_label: String,
    /// The most the opening page may take. Unset, it grows for rules.
    pub page: Option<usize>,
    pub first: Vec<String>,
}
impl Default for Roles {
    fn default() -> Self {
        Self {
            version: 1,
            about: vec!["About me.md".into()],
            rules: vec!["Rules.md".into()],
            projects: "Projects".into(),
            project_rules: vec!["Rules.md".into()],
            daily: "Daily".into(),
            inbox: "Inbox".into(),
            tasks: "Tasks.md".into(),
            knowledge: "Knowledge".into(),
            people: "People".into(),
            templates: "Templates".into(),
            archive: "Archive".into(),
            open: vec![],
            open_label: "Open".into(),
            page: None,
            first: vec![],
        }
    }
}

impl Roles {
    pub fn of(root: &Path) -> Self {
        load(&root.join(".zehin/memory.json")).unwrap_or_default()
    }
    /// Whether agents may only propose changes to this note.
    pub fn rule(&self, note: &str) -> bool {
        self.rules.iter().any(|r| r == note)
            || self
                .project_rules
                .iter()
                .any(|r| Path::new(note).ends_with(r))
    }
}

/// Whether notes that every agent should get are under this folder.
pub fn matters(root: &Path, folder: &Path) -> bool {
    let roles = Roles::of(root);
    let notes = zehin_core::Vault::open(root);
    notes.is_ok_and(|v| {
        let inside = v.entries().iter().filter(|e| e.path.starts_with(folder));
        inside.filter(|e| !e.is_dir).any(|e| {
            let note = e.path.to_string_lossy().replace('\\', "/");
            roles.rule(&note) || roles.about.contains(&note)
        })
    })
}

/// Whether agents ask this folder.
pub fn asked(root: &Path) -> bool {
    let now = state().and_then(|s| active(&s)?.canonicalize());
    matches!((now, root.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

/// A file somebody was still writing when it was killed.
pub fn hidden(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|n| n.as_encoded_bytes().starts_with(b"."))
}

/// Remove what killed processes have left in a folder of our own.
pub fn sweep(dir: &Path) -> io::Result<()> {
    for entry in optional(fs::read_dir(dir))?.into_iter().flatten() {
        let path = entry?.path();
        let age = || fs::metadata(&path).ok()?.modified().ok()?.elapsed().ok();
        if hidden(&path) && path.is_file() && age().is_some_and(|a| a.as_secs() > 3600) {
            optional(fs::remove_file(path))?;
        }
    }
    Ok(())
}

/// A path as people and shells write it.
pub fn shown(path: &Path) -> String {
    let path = path.display().to_string();
    match path.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC") => rest.into(),
        _ => path,
    }
}

pub fn state() -> io::Result<PathBuf> {
    if let Some(p) = env::var_os("ZEHIN_STATE") {
        return Ok(p.into());
    }
    #[cfg(windows)]
    let base = env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("State"));
    #[cfg(not(windows))]
    let base = env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| env::home_dir().map(|p| p.join(".local/state")));
    Ok(base
        .ok_or_else(|| invalid("No state directory"))?
        .join("zehin"))
}

pub fn active(state: &Path) -> io::Result<PathBuf> {
    if let Some(p) = env::var_os("ZEHIN_FOLDER") {
        return Ok(p.into());
    }
    let path: PathBuf = load(&state.join("memory/active.json"))?;
    if path.as_os_str().is_empty() {
        return Err(invalid(
            "Choose a notes folder with zehin setup --folder PATH --apply",
        ));
    }
    Ok(path)
}
/// The real path of the notes folder.
pub fn whereis(folder: &Path) -> io::Result<PathBuf> {
    folder.canonicalize().map_err(|e| match e.kind() {
        io::ErrorKind::NotFound => invalid(&format!(
            "The notes folder {} is not there. If it has moved, say where it is with zehin setup --folder PATH --apply",
            shown(folder)
        )),
        _ => e,
    })
}
pub fn directory(state: &Path, root: &Path) -> PathBuf {
    state.join("memory").join(format!(
        "{:016x}",
        disk::key(root.as_os_str().as_encoded_bytes())
    ))
}

// A portable role may only name a path inside this folder. In particular,
// never let a synced file direct a write through a link into another folder.
pub fn resolve(root: &Path, name: &str) -> io::Result<PathBuf> {
    let mut path = root.to_owned();
    if name.is_empty() || name.contains('\\') {
        return Err(invalid("Expected a relative path"));
    }
    for part in Path::new(name).components() {
        let Component::Normal(p) = part else {
            return Err(invalid("Expected a relative path"));
        };
        if p.as_encoded_bytes().starts_with(b".")
            || cfg!(windows) && p.to_string_lossy().contains(':')
        {
            return Err(invalid("Expected a visible path"));
        }
        path.push(p);
        if path.is_symlink() {
            return Err(invalid(&format!("{name} is a symbolic link")));
        }
    }
    Ok(path)
}

pub fn report(dir: &Path, error: &dyn std::fmt::Display) {
    // The same fault at every step is one line a day, not a full disk.
    let file = dir.join("errors.jsonl");
    let error = error.to_string();
    if troubled(dir)
        && store::last(&file).is_some_and(|l| {
            serde_json::from_str::<serde_json::Value>(&l).is_ok_and(|v| v["error"] == error)
        })
    {
        return;
    }
    let _ = private(dir).and_then(|_| {
        store::append(
            &file,
            &serde_json::json!({"time":now(),"error":error}),
            false,
        )
    });
}

/// Old trouble is over. Warn only while it may still matter.
pub fn troubled(dir: &Path) -> bool {
    fs::metadata(dir.join("errors.jsonl"))
        .and_then(|m| m.modified())
        .is_ok_and(|t| t.elapsed().is_ok_and(|d| d.as_secs() < 86_400))
}

type Saved = Box<dyn FnOnce(&[u8])>;
/// The editor still saves when memory is disabled or damaged. Never
/// attribute text already on disk to the person typing in the window.
pub fn editor_save(app_state: &Path, path: &Path, current: Option<&[u8]>) -> Option<Saved> {
    let state = env::var_os("ZEHIN_STATE")
        .map(PathBuf::from)
        .unwrap_or_else(|| app_state.to_owned());
    let root = active(&state).ok()?.canonicalize().ok()?;
    let name = path
        .canonicalize()
        .ok()?
        .strip_prefix(&root)
        .ok()?
        .to_str()?
        .replace('\\', "/");
    let old = std::str::from_utf8(current.unwrap_or_default())
        .ok()?
        .to_owned();
    // Typing must not wait for an agent. What was typed meanwhile is put
    // aside, and whoever has the lock next signs it.
    let patience = std::time::Duration::from_millis(300);
    let mut m = match Memory::open_within(&state, &root, patience) {
        Ok(m) => m,
        Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
            let dir = directory(&state, &root).join("typed");
            return Some(Box::new(move |bytes| {
                if let Ok(new) = std::str::from_utf8(bytes) {
                    let file = dir.join(unique());
                    let save = private(&dir)
                        .and_then(|()| Ok(serde_json::to_vec(&(now(), &name, &old, new))?))
                        .and_then(|bytes| cache(&file, &bytes));
                    if let Err(e) = save {
                        report(&dir, &e)
                    }
                }
            }));
        }
        Err(e) => {
            report(&directory(&state, &root), &e);
            return None;
        }
    };
    m.before_typing(&name, &old)
        .map_err(|e| report(&m.dir, &e))
        .ok()?;
    Some(Box::new(move |bytes| {
        let Ok(text) = std::str::from_utf8(bytes) else {
            return;
        };
        if let Err(e) = m.typed(&name, &old, text) {
            report(&m.dir, &e)
        }
    }))
}

/// Publish our own state in one rename, whole even if the process is killed.
/// No agent should wait for a platter to spin for it. Only the notes and
/// their changes in the journal are forced to the drive.
pub fn cache(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write;
    let mut tmp = tempfile::NamedTempFile::new_in(
        path.parent()
            .ok_or_else(|| invalid("Missing state folder"))?,
    )?;
    tmp.write_all(bytes)?;
    tmp.persist(path)?;
    Ok(())
}
