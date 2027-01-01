// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A folder's local history. Hold the folder lock from observation through
//! publication, including the recovery of an interrupted request.
pub mod history;
mod store;
mod write;
pub use history::{Author, rows};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    env, fs, io,
    path::{Component, Path, PathBuf},
};
pub use store::{Memory, Observation};
pub use write::{Proposal, Request};
use zehin_core::{disk, write_atomic};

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
            serde_json::from_slice(&bytes).map_err(|e| invalid(&format!("{}: {e}", path.display())))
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

#[derive(Clone, Deserialize)]
#[serde(default)]
pub struct Roles {
    pub version: u32,
    pub about: Vec<String>,
    pub rules: Vec<String>,
    pub projects: String,
    pub project_rules: Vec<String>,
    pub daily: String,
    pub inbox: String,
    pub open: Vec<String>,
    pub open_label: String,
    pub page: usize,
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
            open: vec![],
            open_label: "Open".into(),
            page: 5000,
            first: vec![],
        }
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
        if p.as_encoded_bytes().starts_with(b".") || p.to_string_lossy().contains(':') {
            return Err(invalid("Expected a visible path"));
        }
        path.push(p);
        if path.is_symlink() {
            return Err(invalid("A memory role points to a symbolic link"));
        }
    }
    Ok(path)
}

pub fn report(dir: &Path, error: &dyn std::fmt::Display) {
    let _ = private(dir).and_then(|_| {
        store::append(
            &dir.join("errors.jsonl"),
            &serde_json::json!({"time":now(),"error":error.to_string()}),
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
    // Typing must not wait for an agent. A late report only costs the name.
    let mut m = Memory::open_within(&state, &root, std::time::Duration::from_millis(300))
        .map_err(|e| report(&directory(&state, &root), &e))
        .ok()?;
    let old = std::str::from_utf8(current.unwrap_or_default()).ok()?;
    let overlap = fs::read_dir(m.dir.join("steps")).ok()?.next().is_some();
    let mut before = Observation::outside();
    if overlap {
        before.author = Author::named("unknown");
    }
    m.record(&name, old, &before)
        .map_err(|e| report(&m.dir, &e))
        .ok()?;
    Some(Box::new(move |bytes| {
        let Ok(text) = std::str::from_utf8(bytes) else {
            return;
        };
        let by = Observation {
            author: Author::named("you"),
            cwd: &root,
            overlap: None,
        };
        if let Err(e) = m.record(&name, text, &by) {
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
