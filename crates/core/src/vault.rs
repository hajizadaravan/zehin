// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::{disk, fold};
use serde::{Deserialize, Serialize};
use std::{
    cmp::Ordering,
    collections::{HashMap, HashSet},
    fs, io,
    path::{Component, Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub depth: u32,
    pub is_dir: bool,
    /// Agents do not hear of this folder, or of what is in it.
    pub hidden: bool,
}

/// An empty file in a folder that is hidden from agents. It goes wherever the
/// folder goes, whatever program renames or moves it. A list of names would
/// quietly stop hiding.
pub const HIDDEN: &str = ".zehin-hidden";

/// Whether a path in this folder is hidden from agents.
pub fn hidden(root: &Path, path: &Path) -> bool {
    path.ancestors()
        .filter(|dir| !dir.as_os_str().is_empty())
        .any(|dir| match root.join(dir).join(HIDDEN).symlink_metadata() {
            Ok(_) => true,
            // When in doubt it is.
            Err(e) => !matches!(
                e.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ),
        })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trashed {
    pub id: String,
    pub name: String,
    #[serde(with = "origin")]
    pub from: PathBuf,
    pub deleted: SystemTime,
}

#[derive(Clone, Serialize, Deserialize)]
struct Record {
    #[serde(flatten)]
    item: Trashed,
    // Older versions used the id itself as the file name.
    stored: Option<String>,
}

impl Record {
    fn filename(&self) -> &str {
        self.stored.as_deref().unwrap_or(&self.item.id)
    }
}

fn leaf(name: &str) -> bool {
    !name.starts_with('.') && Path::new(name).file_name() == Some(name.as_ref())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameError {
    Empty,
    Reserved,
    Taken,
}

pub struct Vault {
    root: PathBuf,
    entries: Vec<Entry>,
    names: std::sync::OnceLock<crate::search::Names>,
}

mod origin {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::path::{Path, PathBuf};
    pub fn serialize<S: Serializer>(path: &Path, s: S) -> Result<S::Ok, S::Error> {
        #[cfg(unix)]
        if path.to_str().is_none() || path.as_os_str().as_encoded_bytes().contains(&b'\\') {
            return s.serialize_bytes(path.as_os_str().as_encoded_bytes());
        }
        path.serialize(s)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<PathBuf, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Encoded {
            Text(String),
            #[cfg(unix)]
            Bytes(Vec<u8>),
        }
        match Encoded::deserialize(d)? {
            Encoded::Text(s) => Ok(PathBuf::from(s.replace('\\', "/"))),
            #[cfg(unix)]
            Encoded::Bytes(b) => {
                use std::os::unix::ffi::OsStringExt;
                Ok(std::ffi::OsString::from_vec(b).into())
            }
        }
    }
}

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, "Invalid note or folder name")
}

fn validate(name: &str) -> Result<(), NameError> {
    if name.trim().is_empty() {
        return Err(NameError::Empty);
    }
    let device = name
        .split('.')
        .next()
        .unwrap()
        .trim_end()
        .to_ascii_uppercase();
    let numbered = device
        .strip_prefix("COM")
        .or_else(|| device.strip_prefix("LPT"));
    if name.starts_with('.')
        || name.ends_with(['.', ' '])
        || name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
        || name.chars().any(char::is_control)
        || matches!(
            device.as_str(),
            "CON" | "AUX" | "NUL" | "PRN" | "CONIN$" | "CONOUT$"
        )
        || numbered.is_some_and(|s| {
            s.chars().count() == 1
                && s.starts_with(['1', '2', '3', '4', '5', '6', '7', '8', '9', '¹', '²', '³'])
        })
    {
        return Err(NameError::Reserved);
    }
    Ok(())
}

fn natural(mut a: &[u8], mut b: &[u8]) -> Ordering {
    while !a.is_empty() && !b.is_empty() {
        if a[0].is_ascii_digit() && b[0].is_ascii_digit() {
            let n = a.iter().take_while(|c| c.is_ascii_digit()).count();
            let m = b.iter().take_while(|c| c.is_ascii_digit()).count();
            let x = digits(&a[..n]);
            let y = digits(&b[..m]);
            let order = x.len().cmp(&y.len()).then_with(|| x.cmp(y));
            if !order.is_eq() {
                return order;
            }
            a = &a[n..];
            b = &b[m..];
        } else {
            if a[0] != b[0] {
                return a[0].cmp(&b[0]);
            }
            a = &a[1..];
            b = &b[1..];
        }
    }
    a.len().cmp(&b.len())
}
fn digits(mut s: &[u8]) -> &[u8] {
    while s.first() == Some(&b'0') {
        s = &s[1..]
    }
    s
}

fn is_note(path: &Path) -> bool {
    path.extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("md"))
}

fn scan(root: &Path, dir: &Path, depth: u32, out: &mut Vec<Entry>) -> io::Result<()> {
    let mut children = Vec::new();
    // The folder itself was listed last.
    let mut hidden = depth > 0 && out.last().is_some_and(|e| e.hidden);
    let path = root.join(dir);
    let listing = match fs::read_dir(&path) {
        Ok(files) => files,
        // The parent already listed this directory. A missing or locked
        // branch should not prevent discovery of its siblings.
        Err(_) if depth != 0 => return Ok(()),
        Err(e) => return Err(e),
    };
    for file in listing.flatten() {
        let filename = file.file_name();
        if filename.as_encoded_bytes().starts_with(b".") {
            if depth > 0
                && filename == HIDDEN
                && let Some(folder) = out.last_mut()
            {
                folder.hidden = true;
                hidden = true
            }
            continue;
        }
        let path = dir.join(&filename);
        let Ok(kind) = file.file_type() else { continue };
        let is_dir = kind.is_dir() || kind.is_symlink() && file.path().is_dir();
        if is_dir && kind.is_symlink() {
            let Ok(target) = file.path().canonicalize() else {
                continue;
            };
            if root
                .join(dir)
                .ancestors()
                .any(|p| p.canonicalize().is_ok_and(|a| a == target))
            {
                continue;
            }
        }
        if !(is_dir
            || is_note(&path) && (kind.is_file() || kind.is_symlink() && file.path().is_file()))
        {
            continue;
        }
        let name = if is_dir {
            filename.to_string_lossy()
        } else {
            path.file_stem().unwrap().to_string_lossy()
        }
        .into_owned();
        children.push((
            fold(&name),
            Entry {
                path,
                name,
                depth,
                is_dir,
                hidden: false,
            },
        ));
    }
    children.sort_unstable_by(|(ka, a), (kb, b)| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| natural(ka.as_bytes(), kb.as_bytes()))
            .then_with(|| a.path.cmp(&b.path))
    });
    for (_, mut child) in children {
        child.hidden = hidden;
        if child.is_dir {
            let path = child.path.clone();
            out.push(child);
            scan(root, &path, depth + 1, out)?;
        } else {
            out.push(child)
        }
    }
    Ok(())
}

fn relative_dir(dir: &Path) -> &Path {
    if dir == Path::new(".") {
        Path::new("")
    } else {
        dir
    }
}

fn safe_path(path: &Path) -> bool {
    path.components()
        .all(|c| matches!(c,Component::Normal(n) if !n.as_encoded_bytes().starts_with(b".")))
}

fn ensure_dir(path: &Path, create: bool) -> io::Result<()> {
    if create {
        match fs::create_dir(path) {
            Ok(()) => return Ok(()),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => (),
            Err(e) => return Err(e),
        }
    }
    if !path.symlink_metadata()?.is_dir() {
        return Err(invalid());
    }
    Ok(())
}

fn numbered(name: &str, n: u64, extension: usize) -> String {
    let suffix = if n == 1 {
        String::new()
    } else {
        format!(" {n}")
    };
    let budget = 255usize.saturating_sub(extension + suffix.len());
    format!(
        "{}{suffix}",
        &name[..name.floor_char_boundary(budget.min(name.len()))]
    )
}

fn link_file(target: &Path, to: &Path) -> io::Result<()> {
    #[cfg(unix)]
    return std::os::unix::fs::symlink(target, to);
    #[cfg(windows)]
    return if target.is_dir() {
        std::os::windows::fs::symlink_dir(target, to)
    } else {
        std::os::windows::fs::symlink_file(target, to)
    };
}

fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    let meta = from.symlink_metadata()?;
    if meta.is_symlink() {
        return link_file(&fs::read_link(from)?, to);
    }
    if meta.is_dir() {
        fs::create_dir(to)?;
        for item in fs::read_dir(from)? {
            let item = item?;
            copy_tree(&item.path(), &to.join(item.file_name()))?;
        }
        fs::set_permissions(to, meta.permissions())?;
        disk::sync_parent(&to.join("entry"))
    } else if meta.is_file() {
        fs::copy(from, to)?;
        fs::File::open(to)?.sync_all()
    } else {
        Err(invalid())
    }
}

// Never recursively delete a source tree after copying. New or edited
// entries that arrived while copying must stay on the source drive.
fn remove_copied(from: &Path, to: &Path) -> io::Result<()> {
    let meta = from.symlink_metadata()?;
    if meta.file_type() != to.symlink_metadata()?.file_type() {
        return Err(invalid());
    }
    if meta.is_dir() {
        for item in fs::read_dir(from)? {
            let item = item?;
            remove_copied(&item.path(), &to.join(item.file_name()))?;
        }
        return fs::remove_dir(from);
    }
    let same = if meta.is_symlink() {
        fs::read_link(from)? == fs::read_link(to)?
    } else {
        disk::snapshot(from)?.is_some_and(|a| fs::read(to).is_ok_and(|b| a == b))
    };
    if !same {
        return Err(io::ErrorKind::WouldBlock.into());
    }
    fs::remove_file(from)
}

fn move_new(from: &Path, to: &Path) -> io::Result<()> {
    if from.is_symlink() && from.parent() != to.parent() {
        let link = fs::read_link(from)?;
        if link.is_relative() {
            let target = from.parent().ok_or_else(invalid)?.join(&link);
            link_file(&target, to)?;
            if fs::read_link(from)? != link {
                return Err(io::ErrorKind::WouldBlock.into());
            }
            fs::remove_file(from)?;
            return disk::sync_parent(to);
        }
    }
    match disk::rename_new(from, to) {
        Err(e) if e.kind() == io::ErrorKind::CrossesDevices => {
            let staging = tempfile::tempdir_in(to.parent().ok_or_else(invalid)?)?;
            let copy = staging.path().join("entry");
            copy_tree(from, &copy)?;
            disk::rename_new(&copy, to)?;
            disk::sync_parent(to)?;
            remove_copied(from, to)?;
        }
        r => r?,
    }
    disk::sync_parent(to)?;
    if from.parent() != to.parent() {
        disk::sync_parent(from)?
    }
    Ok(())
}

impl Vault {
    pub fn open(root: &Path) -> io::Result<Self> {
        let mut v = Self {
            root: root.canonicalize()?,
            entries: Vec::new(),
            names: Default::default(),
        };
        v.refresh()?;
        Ok(v)
    }
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }
    pub fn find(&self, name: &str, from: &str, wiki: bool) -> Option<&str> {
        self.names
            .get_or_init(|| {
                let mut names = crate::search::Names::default();
                for entry in self.entries.iter().filter(|e| !e.is_dir) {
                    names.add(entry);
                }
                names
            })
            .find(name, from, wiki)
    }
    pub fn refresh(&mut self) -> io::Result<bool> {
        let mut entries = Vec::new();
        scan(&self.root, Path::new(""), 0, &mut entries)?;
        ensure_dir(&self.root, false)?;
        let changed = self.entries != entries;
        if changed {
            self.names.take();
            self.entries = entries
        }
        Ok(changed)
    }

    fn directory(&self, dir: &Path, create: bool) -> io::Result<()> {
        if !safe_path(dir) {
            return Err(invalid());
        }
        let mut path = self.root.clone();
        ensure_dir(&path, false)?;
        for part in dir.components() {
            path.push(part);
            ensure_dir(&path, create)?
        }
        Ok(())
    }

    fn source(&self, path: &Path) -> io::Result<&Entry> {
        if !safe_path(path) {
            return Err(invalid());
        }
        self.directory(path.parent().ok_or_else(invalid)?, false)?;
        self.entries
            .iter()
            .find(|e| e.path == path)
            .ok_or_else(|| io::ErrorKind::NotFound.into())
    }

    fn taken(&self, dir: &Path, name: &str, folder: bool, except: Option<&Path>) -> bool {
        use unicode_normalization::UnicodeNormalization;
        self.entries.iter().any(|e| {
            e.path.parent() == Some(dir)
                && Some(e.path.as_path()) != except
                && e.is_dir == folder
                && e.name.nfc().eq(name.nfc())
        })
    }

    pub fn check_name(&self, dir: &Path, name: &str) -> Result<(), NameError> {
        validate(name)?;
        let dir = relative_dir(dir);
        if self.directory(dir, false).is_err() {
            return Err(NameError::Reserved);
        }
        let parent = self.root.join(dir);
        if self.taken(dir, name, false, None)
            || parent.join(format!("{name}.md")).symlink_metadata().is_ok()
        {
            return Err(NameError::Taken);
        }
        Ok(())
    }

    fn create(&mut self, dir: &Path, name: &str, folder: bool) -> io::Result<PathBuf> {
        validate(name).map_err(|_| invalid())?;
        let dir = relative_dir(dir);
        self.directory(dir, false)?;
        for n in 1.. {
            let candidate = numbered(name, n, if folder { 0 } else { 3 });
            if self.taken(dir, &candidate, folder, None) {
                continue;
            }
            let path = dir.join(if folder {
                candidate
            } else {
                format!("{candidate}.md")
            });
            let dest = self.root.join(&path);
            let result = if folder {
                fs::create_dir(&dest)
            } else {
                fs::File::create_new(&dest).map(drop)
            };
            match result {
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                _ => result?,
            }
            disk::sync_parent(&dest)?;
            let _ = self.refresh();
            return Ok(path);
        }
        unreachable!()
    }
    pub fn new_note(&mut self, dir: &Path, name: &str) -> io::Result<PathBuf> {
        self.create(dir, name, false)
    }
    pub fn new_folder(&mut self, dir: &Path, name: &str) -> io::Result<PathBuf> {
        self.create(dir, name, true)
    }

    /// Hide a folder from agents, or show it again. What is hidden because of
    /// a folder above it stays so.
    pub fn hide(&mut self, path: &Path, yes: bool) -> io::Result<()> {
        if !self.source(path)?.is_dir {
            return Err(invalid());
        }
        let mark = self.root.join(path).join(HIDDEN);
        let result = match yes {
            true => fs::File::create_new(&mark).map(drop),
            false => fs::remove_file(&mark),
        };
        match result {
            Err(e) if yes && e.kind() == io::ErrorKind::AlreadyExists => (),
            Err(e) if !yes && e.kind() == io::ErrorKind::NotFound => (),
            result => result?,
        }
        disk::sync_parent(&mark)?;
        let _ = self.refresh();
        Ok(())
    }

    pub fn rename(&mut self, path: &Path, name: &str) -> io::Result<PathBuf> {
        validate(name).map_err(|_| invalid())?;
        let entry = self.source(path)?;
        let dir = path.parent().unwrap();
        if self.taken(dir, name, entry.is_dir, Some(path)) {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        let mut to = dir.join(name);
        if !entry.is_dir {
            to.add_extension(path.extension().unwrap());
        }
        self.relocate(path, to)
    }

    pub fn move_to(&mut self, path: &Path, dir: &Path) -> io::Result<PathBuf> {
        let entry = self.source(path)?;
        let dir = relative_dir(dir);
        self.directory(dir, false)?;
        if self.taken(dir, &entry.name, entry.is_dir, Some(path)) {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        self.relocate(path, dir.join(path.file_name().unwrap()))
    }

    fn relocate(&mut self, path: &Path, to: PathBuf) -> io::Result<PathBuf> {
        if path != to {
            let (old, new) = (self.root.join(path), self.root.join(&to));
            move_new(&old, &new)?;
            disk::follow(&old, &new);
            let _ = self.refresh();
        }
        Ok(to)
    }

    fn index_path(&self, create: bool) -> io::Result<PathBuf> {
        ensure_dir(&self.root, false)?;
        for sub in [".trash", ".zehin"] {
            ensure_dir(&self.root.join(sub), create)?
        }
        let path = self.root.join(".zehin/trash.json");
        if path.is_symlink() {
            return Err(invalid());
        }
        Ok(path)
    }

    fn read_index(&self) -> io::Result<Vec<Record>> {
        let path = match self.index_path(false) {
            Ok(p) => p,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e),
        };
        let raw = match fs::read(&path) {
            Ok(data) => data,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e),
        };
        if let Ok(items) = serde_json::from_slice::<Vec<Record>>(&raw) {
            let mut names = HashSet::new();
            let mut ids = HashSet::new();
            if items.iter().all(|row| {
                let t = &row.item;
                !t.id.is_empty()
                    && t.id.bytes().all(|c| c.is_ascii_hexdigit())
                    && leaf(row.filename())
                    && safe_path(&t.from)
                    && t.from.file_name().is_some()
                    && ids.insert(&t.id)
                    && names.insert(row.filename())
            }) {
                return Ok(items);
            }
        }
        disk::archive(&path, "damaged", &raw)?;
        fs::remove_file(path)?;
        Ok(Vec::new())
    }

    fn write_index(&self, items: &[Record]) -> io::Result<()> {
        disk::write_atomic(&self.index_path(true)?, &serde_json::to_vec_pretty(items)?)
    }

    pub fn trash(&mut self, path: &Path) -> io::Result<Trashed> {
        let entry = self.source(path)?;
        let name = entry.name.clone();
        let trash = self.root.join(".trash");
        self.index_path(true)?;
        let mut items = self.read_index()?;
        let deleted = SystemTime::now();
        let serial = deleted
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let id = format!("{serial:x}");
        if items.iter().any(|t| t.item.id == id) {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        let mut n = 1;
        let stored = loop {
            let mut filename = numbered(&name, n, if entry.is_dir { 0 } else { 3 });
            if !entry.is_dir {
                filename.push('.');
                filename.push_str(
                    path.extension()
                        .and_then(|s| s.to_str())
                        .ok_or_else(invalid)?,
                );
            }
            match trash.join(&filename).symlink_metadata() {
                Ok(_) => n += 1,
                Err(e) if e.kind() == io::ErrorKind::NotFound => break filename,
                Err(e) => return Err(e),
            }
        };
        let item = Trashed {
            id,
            name,
            from: path.to_owned(),
            deleted,
        };
        items.retain(|row| row.filename() != stored);
        items.push(Record {
            item: item.clone(),
            stored: Some(stored.clone()),
        });
        // Record the origin first. Even if the index later disappears, the
        // file can be identified and restored by its ordinary name.
        self.write_index(&items)?;
        move_new(&self.root.join(path), &trash.join(stored))?;
        let _ = self.refresh();
        Ok(item)
    }

    // The directory is authoritative. The index supplies original paths
    // only for entries Zehin moved here.
    fn contents(&self, index: &[Record]) -> io::Result<Vec<Record>> {
        ensure_dir(&self.root, false)?;
        let trash = self.root.join(".trash");
        ensure_dir(&trash, false)?;
        let known: HashMap<_, _> = index.iter().map(|r| (r.filename(), r)).collect();
        let mut records = Vec::new();
        for file in fs::read_dir(trash)?.flatten() {
            let Ok(stored) = file.file_name().into_string() else {
                continue;
            };
            if !leaf(&stored) {
                continue;
            }
            if let Some(row) = known.get(stored.as_str()) {
                records.push((*row).clone());
                continue;
            }
            let Ok(meta) = file.path().symlink_metadata() else {
                continue;
            };
            let from = PathBuf::from(&stored);
            let name = if !meta.is_dir() && is_note(&from) {
                from.file_stem().unwrap().to_string_lossy().into_owned()
            } else {
                stored.clone()
            };
            let item = Trashed {
                id: format!("external:{stored}"),
                name,
                from,
                deleted: meta.modified().unwrap_or(UNIX_EPOCH),
            };
            records.push(Record {
                item,
                stored: Some(stored),
            });
        }
        Ok(records)
    }

    pub fn trashed(&self) -> Vec<Trashed> {
        let index = self.read_index().unwrap_or_default();
        let mut items: Vec<_> = self
            .contents(&index)
            .unwrap_or_default()
            .into_iter()
            .map(|r| r.item)
            .collect();
        items.sort_by_key(|t| std::cmp::Reverse(t.deleted));
        items
    }

    fn lookup(&self, id: &str) -> io::Result<(Vec<Record>, Trashed, PathBuf)> {
        let mut index = self.read_index()?;
        let row = self
            .contents(&index)?
            .into_iter()
            .find(|r| r.item.id == id)
            .ok_or(io::ErrorKind::NotFound)?;
        index.retain(|r| r.item.id != id);
        let src = self.root.join(".trash").join(row.filename());
        Ok((index, row.item, src))
    }

    pub fn restore(&mut self, id: &str) -> io::Result<PathBuf> {
        let (items, item, src) = self.lookup(id)?;
        let dir = item.from.parent().ok_or_else(invalid)?;
        self.directory(dir, true)?;
        let folder = src.symlink_metadata()?.is_dir();
        let stem = if folder {
            item.from.file_name()
        } else {
            item.from.file_stem()
        }
        .ok_or_else(invalid)?
        .to_string_lossy();
        let ext = if folder {
            0
        } else {
            item.from.extension().map_or(0, |s| s.len() + 1)
        };
        for n in 1.. {
            let name = numbered(&stem, n, ext);
            if self.taken(dir, &name, folder, None) {
                continue;
            }
            let mut to = if n == 1 {
                item.from.clone()
            } else {
                dir.join(name)
            };
            if n != 1
                && !folder
                && let Some(ext) = item.from.extension()
            {
                to.add_extension(ext);
            }
            match move_new(&src, &self.root.join(&to)) {
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                result => result?,
            }
            self.write_index(&items)?;
            let _ = self.refresh();
            return Ok(to);
        }
        unreachable!()
    }
    pub fn erase(&mut self, id: &str) -> io::Result<()> {
        let (items, _, src) = self.lookup(id)?;
        // Anchor removal to the open directory, even if another process
        // substitutes a symlink at .trash after the lookup.
        #[cfg(target_os = "linux")]
        let (_handle, src) = {
            use rustix::fs::{Mode, OFlags, open, openat};
            use std::os::fd::AsRawFd;
            let flags = OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
            let root = open(&self.root, flags, Mode::empty())?;
            let trash = openat(&root, ".trash", flags, Mode::empty())?;
            let entry = PathBuf::from(format!("/proc/self/fd/{}", trash.as_raw_fd()))
                .join(src.file_name().ok_or_else(invalid)?);
            (trash, entry)
        };
        if src.symlink_metadata()?.is_dir() {
            fs::remove_dir_all(&src)?
        } else {
            fs::remove_file(&src)?
        }
        disk::sync_parent(&src)?;
        self.write_index(&items)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_directory_can_disappear_between_listing_and_descent() {
        let root = crate::test_dir();
        let mut entries = Vec::new();
        scan(root.path(), Path::new("gone"), 1, &mut entries).unwrap();
        assert!(entries.is_empty());
    }
}
