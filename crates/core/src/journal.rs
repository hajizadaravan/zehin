// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The recovery journal: every edit since the last save, in two places.
//!
//! Each edit goes into a live copy first. It is kept in memory-backed storage
//! where there is any, so the caller never waits for a disk, and the text is
//! still there after the process is killed. A thread of its own then writes
//! the same bytes below `recovery` and syncs them, which covers a power cut.
//! Both copies carry a revision. Whoever opens the journal next keeps the
//! newer one.

use crate::{
    Change, Document, Merge, disk,
    document::{self, Line},
    live::{self, Live},
    merge,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    ffi::{OsStr, OsString},
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock, mpsc},
    thread::JoinHandle,
    time::{Duration, Instant},
};

/// Tells the owner of a note that a thread has news for it.
pub(crate) type Waker = Arc<OnceLock<Box<dyn Fn() + Send + Sync>>>;

#[derive(Deserialize)]
pub(crate) struct Header {
    #[serde(default)]
    pub revision: u64,
    #[serde(default)]
    identity: Option<Identity>,
    path: Vec<u8>,
    base: String,
}
#[derive(Serialize)]
struct HeaderRef<'a> {
    // First, and always as wide: a new revision goes over the old one.
    revision: u64,
    identity: Option<Identity>,
    path: &'a [u8],
    base: &'a str,
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Identity {
    device: u64,
    index: u64,
    created: Option<std::time::SystemTime>,
}

pub(crate) fn identity(path: &Path) -> Option<Identity> {
    let meta = path.metadata().ok()?;
    #[cfg(unix)]
    let (device, index) = {
        use std::os::unix::fs::MetadataExt;
        (meta.dev(), meta.ino())
    };
    #[cfg(windows)]
    let (device, index) = {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Storage::FileSystem::{
            BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
        };
        let file = File::open(path).ok()?;
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        // SAFETY: file owns the handle, and info is a writable output buffer.
        if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
            return None;
        }
        (
            info.dwVolumeSerialNumber as u64,
            (info.nFileIndexHigh as u64) << 32 | info.nFileIndexLow as u64,
        )
    };
    Some(Identity {
        device,
        index,
        created: meta.created().ok(),
    })
}

#[derive(Debug)]
pub struct Draft {
    pub original: PathBuf,
    pub journal: PathBuf,
    pub bytes: Vec<u8>,
    /// Another file has the name of the note now.
    pub detached: bool,
}

#[cfg(unix)]
fn original(bytes: Vec<u8>) -> PathBuf {
    use std::os::unix::ffi::OsStringExt;
    std::ffi::OsString::from_vec(bytes).into()
}
#[cfg(windows)]
fn original(bytes: Vec<u8>) -> PathBuf {
    PathBuf::from(String::from_utf8_lossy(&bytes).as_ref())
}

fn header(path: &Path) -> io::Result<Header> {
    use std::io::{BufRead, BufReader};
    let mut line = Vec::new();
    BufReader::new(File::open(path)?).read_until(b'\n', &mut line)?;
    Ok(serde_json::from_slice(&line)?)
}

// Nanoseconds, so a restart goes on counting from a higher number.
fn revision() -> u64 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    (now.as_nanos() as u64).max(REVISION)
}
const REVISION: u64 = 1_000_000_000_000_000_000;

pub(crate) struct Lock(File);

impl Drop for Lock {
    fn drop(&mut self) {
        // A forked child can still hold a duplicate until exec. Release
        // the lock here instead of relying on the last descriptor closing.
        let _ = self.0.unlock();
    }
}

pub(crate) fn lock(state: &Path, name: &std::ffi::OsStr) -> io::Result<Lock> {
    let dir = state.join("locks");
    fs::create_dir_all(&dir)?;
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join(name))?;
    file.try_lock()?;
    Ok(Lock(file))
}

#[derive(Deserialize)]
struct Edit {
    first: usize,
    removed: usize,
    inserted: Vec<Line>,
    bom: bool,
}
#[derive(Serialize)]
struct EditRef<'a> {
    first: usize,
    removed: usize,
    inserted: &'a [Line],
    bom: bool,
}
// The text at this point was handed to a save.
#[derive(Serialize, Deserialize)]
struct Mark {
    saving: bool,
}

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "Damaged recovery journal")
}

fn record(out: &mut Vec<u8>, value: &impl Serialize) -> io::Result<()> {
    serde_json::to_writer(&mut *out, value)?;
    out.push(b'\n');
    Ok(())
}

fn lines(bytes: &[u8]) -> io::Result<(Vec<Line>, bool)> {
    let text = std::str::from_utf8(bytes).map_err(|_| invalid())?;
    let body = text.strip_prefix('\u{feff}');
    Ok((document::lines(body.unwrap_or(text)), body.is_some()))
}

pub(crate) struct Recovery {
    identity: Option<Identity>,
    pub base: Vec<u8>,
    pub doc: Document,
    /// Texts that were handed to a save, newest first.
    pub marks: Vec<Vec<u8>>,
}

impl Recovery {
    fn fits(&self, file: &[u8]) -> bool {
        let clean = || merge(&self.base, &self.doc.to_bytes(), file) != Merge::Conflict;
        self.marks.iter().any(|m| m == file) || clean()
    }

    fn join(&self, other: &Self) -> Option<Document> {
        if self.base != other.base {
            return None;
        }
        let (mine, theirs) = (self.doc.to_bytes(), other.doc.to_bytes());
        match merge(&self.base, &mine, &theirs) {
            Merge::Clean(text) => Document::from_bytes(&text).ok(),
            Merge::Conflict => None,
        }
    }
}

/// What a journal starts with once the file holds a known text. Built away
/// from the caller: a long note takes a while to encode.
pub(crate) struct Start {
    bytes: Vec<u8>,
    header: usize,
}

/// Enough of a journal to prepare the start of the next one elsewhere.
#[derive(Clone)]
pub(crate) struct Seed {
    path: Vec<u8>,
    /// The file as it was last seen. It may be gone by now, or renamed.
    identity: Option<Identity>,
}

impl Seed {
    /// `text` is what the note shows while the file holds `base`.
    pub fn start(&self, identity: Option<Identity>, base: &[u8], text: &[u8]) -> io::Result<Start> {
        let mut bytes = Vec::with_capacity(base.len() + base.len() / 16 + 512);
        record(
            &mut bytes,
            &HeaderRef {
                revision: REVISION,
                identity: identity.or(self.identity),
                path: &self.path,
                base: std::str::from_utf8(base).map_err(|_| invalid())?,
            },
        )?;
        let header = bytes.len();
        if base != text {
            let ((old, _), (new, bom)) = (lines(base)?, lines(text)?);
            let (first, removed, added) = document::span(&old, &new);
            record(
                &mut bytes,
                &EditRef {
                    first,
                    removed,
                    inserted: &new[first..first + added],
                    bom,
                },
            )?;
        }
        Ok(Start { bytes, header })
    }
}

enum Order {
    Append(Vec<u8>),
    Replace(Vec<u8>),
    Clear,
    Settle {
        durable: bool,
        reply: mpsc::Sender<io::Result<()>>,
    },
}

/// Waits for the copy on disk, from any thread.
#[derive(Clone)]
pub(crate) struct Disk(mpsc::Sender<Order>);

impl Disk {
    pub fn settle(&self, durable: bool) -> io::Result<()> {
        let (reply, answer) = mpsc::channel();
        let gone = || io::Error::other("The recovery journal has stopped");
        self.0
            .send(Order::Settle { durable, reply })
            .map_err(|_| gone())?;
        answer.recv().map_err(|_| gone())?
    }
}

// The thread's side. It remembers the whole journal, so any failure is
// repaired by writing it again as soon as the disk allows.
struct Writer {
    path: PathBuf,
    preserve: Option<&'static str>,
    content: Vec<u8>,
    written: usize,
    file: Option<File>,
    unsynced: bool,
    cleared: bool,
    error: Arc<Mutex<Option<String>>>,
    wake: Waker,
}

impl Writer {
    // True if the disk holds everything.
    fn run(mut self, orders: mpsc::Receiver<Order>) -> bool {
        let mut due: Option<Instant> = None;
        loop {
            let first = match due {
                None => orders.recv().map_err(mpsc::RecvTimeoutError::from),
                Some(at) => orders.recv_timeout(at.saturating_duration_since(Instant::now())),
            };
            let done = matches!(first, Err(mpsc::RecvTimeoutError::Disconnected));
            let late = first.is_err();
            let mut replies = Vec::new();
            let mut durable = late;
            for order in first.into_iter().chain(orders.try_iter()) {
                match order {
                    Order::Append(bytes) => self.content.extend(bytes),
                    Order::Replace(bytes) => {
                        self.content = bytes;
                        self.file = None;
                        self.cleared = false;
                    }
                    Order::Clear => {
                        self.content = Vec::new();
                        self.file = None;
                        self.cleared = false;
                    }
                    Order::Settle { durable: d, reply } => {
                        durable |= d;
                        replies.push(reply)
                    }
                }
            }
            let result = self
                .write()
                .and_then(|()| if durable { self.sync() } else { Ok(()) });
            let failure = result.as_ref().err().map(io::Error::to_string);
            let ok = failure.is_none();
            let changed = {
                let mut error = self.error.lock().unwrap();
                let changed = *error != failure;
                *error = failure;
                changed
            };
            for reply in replies {
                let _ = reply.send(match &result {
                    Ok(()) => Ok(()),
                    Err(e) => Err(io::Error::new(e.kind(), e.to_string())),
                });
            }
            if done {
                return ok;
            }
            if changed && let Some(wake) = self.wake.get() {
                wake()
            }
            // A single edit followed by silence must reach the disk too.
            due = if ok && !self.unsynced {
                None
            } else if late {
                Some(Instant::now() + Duration::from_secs(1))
            } else {
                due.or_else(|| Some(Instant::now() + Duration::from_secs(1)))
            };
        }
    }

    // Copy before replacing. A full disk must leave the old bytes in place.
    fn archive(&mut self) -> io::Result<()> {
        if self.path.is_symlink() {
            return Err(invalid());
        }
        if let Some(label) = self.preserve {
            match fs::read(&self.path) {
                Ok(bytes) => disk::archive(&self.path, label, &bytes)?,
                Err(e) if e.kind() == io::ErrorKind::NotFound => (),
                Err(e) => return Err(e),
            }
            self.preserve = None;
        }
        Ok(())
    }

    fn write(&mut self) -> io::Result<()> {
        if self.content.is_empty() {
            if !self.cleared {
                self.archive()?;
                self.unsynced = false;
                match fs::remove_file(&self.path) {
                    Ok(()) => disk::sync_parent(&self.path)?,
                    Err(e) if e.kind() == io::ErrorKind::NotFound => (),
                    Err(e) => return Err(e),
                }
                self.cleared = true;
            }
            return Ok(());
        }
        if self.written == self.content.len() && self.file.is_some() && !self.unsynced {
            return Ok(());
        }
        let exists = self.path.try_exists()?;
        // Taken out only while writing: a failure starts over from the top.
        if let Some(mut file) = self.file.take()
            && exists
        {
            file.write_all(&self.content[self.written..])?;
            self.unsynced |= self.written < self.content.len();
            self.file = Some(file);
        } else {
            self.archive()?;
            let dir = self.path.parent().unwrap();
            fs::create_dir_all(dir)?;
            if exists {
                // The previous complete history stays readable until the rename.
                disk::write_atomic(&self.path, &self.content)?;
                self.unsynced = false;
            } else {
                let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
                tmp.write_all(&self.content)?;
                disk::install_new(tmp, &self.path)?;
                self.unsynced = true;
            }
            self.file = Some(OpenOptions::new().append(true).open(&self.path)?);
        }
        self.written = self.content.len();
        Ok(())
    }

    fn sync(&mut self) -> io::Result<()> {
        if self.unsynced
            && let Some(file) = &self.file
        {
            // After a failed sync the kernel may have dropped the pages.
            let result = file
                .sync_data()
                .and_then(|()| disk::sync_parent(&self.path));
            if result.is_err() {
                self.file = None;
            }
            result?;
            self.unsynced = false;
        }
        Ok(())
    }
}

pub(crate) struct Journal {
    identity: Option<Identity>,
    path: PathBuf,
    note: Vec<u8>,
    revision: u64,
    /// The start of the next journal, ready for the first edit.
    header: Vec<u8>,
    /// Records since the last mark, while a save is running.
    tail: Option<Vec<u8>>,
    active: bool,
    damaged: bool,
    left: bool,
    preserve: Option<&'static str>,
    /// A newer copy that could not be put in place.
    unsettled: Option<Vec<u8>>,
    live: Live,
    writer: Option<(Disk, JoinHandle<bool>)>,
    error: Arc<Mutex<Option<String>>>,
    wake: Waker,
    _lock: Option<Lock>,
}

impl Drop for Journal {
    fn drop(&mut self) {
        if let Some((disk, thread)) = self.writer.take() {
            drop(disk);
            // The live copy goes only once it is not the last one.
            if thread.join().unwrap_or(false) {
                self.live.remove();
            }
        }
    }
}

impl Journal {
    pub fn new(path: &Path, state: &Path, wake: Waker) -> Self {
        let note = path.as_os_str().as_encoded_bytes().to_vec();
        let hash = disk::key(&note);
        let mut slot = 0;
        let (name, guard) = loop {
            let name = if slot == 0 {
                format!("{hash:016x}.jsonl")
            } else {
                format!("{hash:016x}-{slot}.jsonl")
            };
            match lock(state, name.as_ref()) {
                Ok(guard) => break (name, Some(guard)),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => slot += 1,
                // Never write an unclaimed shared stream.
                Err(_) => {
                    let id = std::process::id();
                    break (format!("{hash:016x}-{id}-{}.jsonl", revision()), None);
                }
            }
        };
        Self::at(state, name.as_ref(), note, identity(path), guard, wake)
    }

    fn at(
        state: &Path,
        name: &OsStr,
        note: Vec<u8>,
        identity: Option<Identity>,
        lock: Option<Lock>,
        wake: Waker,
    ) -> Self {
        let path = state.join("recovery").join(name);
        let mut live = Live::new(state, name);
        let unsettled = live.settle(&path);
        Self {
            identity,
            path,
            note,
            revision: 0,
            header: Vec::new(),
            tail: None,
            active: false,
            damaged: false,
            left: false,
            preserve: None,
            unsettled,
            live,
            writer: None,
            error: Arc::default(),
            wake,
            _lock: lock,
        }
    }

    pub fn refresh_identity(&mut self, path: &Path) {
        self.identity = identity(path);
    }

    fn existing(state: &Path) -> io::Result<impl Iterator<Item = Self>> {
        let mut names: BTreeSet<OsString> = Live::names(state).collect();
        match fs::read_dir(state.join("recovery")) {
            Ok(files) => names.extend(
                files
                    .flatten()
                    .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
                    .map(|e| e.file_name()),
            ),
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(e),
        }
        let state = state.to_owned();
        Ok(names.into_iter().filter_map(move |name| {
            if !name.to_string_lossy().contains(".jsonl") {
                return None;
            }
            let guard = lock(&state, &name).ok()?;
            let mut found = Self::at(
                &state,
                &name,
                Vec::new(),
                None,
                Some(guard),
                Waker::default(),
            );
            let h = match &found.unsettled {
                Some(bytes) => {
                    let end = bytes.iter().position(|b| *b == b'\n')?;
                    serde_json::from_slice(&bytes[..end]).ok()?
                }
                None => header(&found.path).ok()?,
            };
            found.note = h.path;
            found.identity = h.identity;
            Some(found)
        }))
    }

    pub fn drafts(state: &Path) -> io::Result<Vec<Draft>> {
        Ok(Self::existing(state)?
            .filter_map(|mut j| {
                let recovered = j.recover()?;
                Some(Draft {
                    original: original(std::mem::take(&mut j.note)),
                    journal: j.path.clone(),
                    detached: j.path.to_string_lossy().contains(".jsonl.leftover"),
                    bytes: recovered.doc.to_bytes(),
                })
            })
            .collect())
    }

    /// `read` gives the text of the file unless it is being written to.
    pub fn collect(
        &mut self,
        state: &Path,
        read: impl FnOnce() -> Option<Vec<u8>>,
    ) -> Option<Recovery> {
        // After a crash the file can be another one than the journal says: a
        // program or our own last save has put a new one in its place, or the
        // disk got a new number when the computer started. Its text tells
        // whether it is still the same note.
        let file = std::cell::LazyCell::new(read);
        let fits = |r: &Recovery| file.as_ref().is_none_or(|text| r.fits(text));
        let mut result = self.recover();
        if let Some(r) = &result
            && let (Some(now), Some(then)) = (self.identity, r.identity)
            && now != then
            && (self.renamed(then) || !fits(r))
        {
            self.set_aside();
            result = None;
        }
        let Some(identity) = self.identity else {
            return result;
        };
        let Ok(others) = Self::existing(state) else {
            return result;
        };
        for mut other in others {
            let name = other.path.file_name().and_then(|n| n.to_str());
            let name = name.unwrap_or_default();
            let fresh = name.ends_with(".jsonl");
            let same_file = other.identity == Some(identity);
            let known = fresh && (same_file || other.note == self.note)
                || same_file && name.contains(".jsonl.leftover");
            if other.path == self.path || !known {
                continue;
            }
            let Some(mut recovered) = other.recover() else {
                continue;
            };
            let joined = match &result {
                _ if !same_file && !fits(&recovered) => None,
                None => Some(()),
                Some(r) => r.join(&recovered).map(|doc| {
                    recovered.doc = doc;
                    // Neither side's saves hold the text of the other.
                    recovered.marks.clear();
                }),
            };
            if joined.is_none() {
                if fresh {
                    other.set_aside();
                    self.left = true;
                }
                continue;
            }
            self.reset(&recovered.base, &recovered.doc);
            if self.settle(true).is_ok() {
                other.clear();
            }
            result = Some(recovered);
        }
        result
    }

    // Whether the file of this journal is a note of another name now. Saving
    // may leave it behind too, as a hidden file or a backup, ours and that of
    // other programs.
    fn renamed(&self, file: Identity) -> bool {
        let path = original(self.note.clone());
        let siblings = path.parent().and_then(|dir| fs::read_dir(dir).ok());
        siblings.is_some_and(|dir| {
            dir.flatten().map(|entry| entry.path()).any(|other| {
                let hidden = other
                    .file_name()
                    .is_some_and(|n| n.as_encoded_bytes().starts_with(b"."));
                !hidden && other.extension() == path.extension() && identity(&other) == Some(file)
            })
        })
    }

    // The draft does not belong to the file that has its name now. It waits
    // under a name of its own, until its file turns up or a person sees it.
    fn set_aside(&mut self) {
        let bytes = match &self.unsettled {
            Some(bytes) => Ok(bytes.clone()),
            None => fs::read(&self.path),
        };
        let label = "leftover";
        let copied = bytes.and_then(|bytes| disk::archive(&self.path, label, &bytes));
        self.preserve = copied.is_err().then_some(label);
        self.clear();
        let _ = self.settle(true);
        self.left = true;
    }

    /// A draft of this name has been set aside.
    pub fn left(&self) -> bool {
        self.left
    }

    // Once a record is invalid, later line numbers no longer have a safe
    // interpretation. Rebuild the live journal from the last good revision.
    pub fn recover(&mut self) -> Option<Recovery> {
        let (recovery, damaged) = match self.read() {
            Ok(Some((r, damaged))) => (Some(r), damaged),
            Ok(None) => return None,
            Err(_) => (None, true),
        };
        if damaged {
            self.damaged = true;
            self.preserve = Some("damaged");
        }
        recovery
    }

    pub fn damaged(&self) -> bool {
        self.damaged
    }

    pub fn protect_destination(&mut self) {
        if self.recover().is_some() && !self.damaged() {
            self.preserve = Some("leftover")
        }
    }

    fn read(&mut self) -> io::Result<Option<(Recovery, bool)>> {
        if self.path.is_symlink() {
            return Err(invalid());
        }
        let bytes = match (&self.unsettled, fs::read(&self.path)) {
            (Some(bytes), _) => bytes.clone(),
            (None, Ok(data)) => data,
            (None, Err(e)) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            (None, Err(e)) => return Err(e),
        };
        let mut records = bytes.split_inclusive(|b| *b == b'\n');
        let header: Header = serde_json::from_slice(
            records
                .next()
                .filter(|r| r.ends_with(b"\n"))
                .ok_or_else(invalid)?,
        )?;
        self.revision = self.revision.max(header.revision);
        if header.path != self.note {
            return Err(invalid());
        }
        let base = header.base.into_bytes();
        let mut doc = Document::from_bytes(&base).map_err(|_| invalid())?;
        let mut marks = Vec::new();
        let damaged = !records.all(|record| {
            if !record.ends_with(b"\n") {
                return false;
            }
            let Ok(edit) = serde_json::from_slice::<Edit>(record) else {
                let mark = serde_json::from_slice::<Mark>(record).is_ok();
                if mark {
                    marks.insert(0, doc.to_bytes());
                    marks.truncate(8);
                }
                return mark;
            };
            let Some(end) = edit.first.checked_add(edit.removed) else {
                return false;
            };
            if end > doc.line_count() {
                return false;
            }
            let len = doc.line_count() - edit.removed + edit.inserted.len();
            if len == 0
                || edit.first >= len
                || edit.first >= doc.line_count()
                || edit
                    .inserted
                    .iter()
                    .enumerate()
                    .any(|(i, line)| !line.valid_at(edit.first + i + 1 == len))
            {
                return false;
            }
            doc.lines.splice(edit.first..end, edit.inserted);
            doc.bom = edit.bom;
            true
        });
        let doc = Document::from_bytes(&doc.to_bytes()).map_err(|_| invalid())?;
        let recovery = Recovery {
            identity: header.identity,
            base,
            doc,
            marks,
        };
        Ok(Some((recovery, damaged)))
    }

    /// The last failure to write the copy on disk. It is tried again until
    /// it works.
    pub fn error(&self) -> Option<String> {
        self.error.lock().unwrap().clone()
    }

    /// Wait until the disk has everything. Never needed while typing.
    pub fn settle(&self, durable: bool) -> io::Result<()> {
        match &self.writer {
            Some((disk, _)) => disk.settle(durable),
            None => Ok(()),
        }
    }

    pub fn disk(&self) -> Option<Disk> {
        self.writer.as_ref().map(|w| w.0.clone())
    }

    /// For the journal that follows this one.
    pub fn seed(&self) -> Seed {
        Seed {
            path: self.note.clone(),
            identity: self.identity,
        }
    }

    fn next_revision(&mut self) -> u64 {
        self.revision = revision().max(self.revision + 1);
        self.revision
    }

    fn send(&mut self, order: Order) {
        if self.writer.is_none() {
            let (sender, orders) = mpsc::channel();
            let writer = Writer {
                path: self.path.clone(),
                preserve: self.preserve.take(),
                content: Vec::new(),
                written: 0,
                file: None,
                unsynced: false,
                cleared: false,
                error: self.error.clone(),
                wake: self.wake.clone(),
            };
            match std::thread::Builder::new()
                .name("journal".into())
                .spawn(move || {
                    disk::stay_behind();
                    writer.run(orders)
                }) {
                Ok(thread) => self.writer = Some((Disk(sender), thread)),
                Err(e) => {
                    *self.error.lock().unwrap() = Some(e.to_string());
                    return;
                }
            }
        }
        let _ = self.writer.as_ref().unwrap().0.0.send(order);
    }

    // Without a live copy the text has to reach the file before the caller
    // goes on, or a crash in between would take it along.
    fn replace(&mut self, mut bytes: Vec<u8>) {
        let digits = self.next_revision().to_string();
        let at = br#"{"revision":"#.len();
        bytes[at..at + digits.len()].copy_from_slice(digits.as_bytes());
        let live = self.live.replace(&bytes);
        self.unsettled = None;
        self.active = true;
        self.header = Vec::new();
        self.send(Order::Replace(bytes));
        if live.is_err() {
            let _ = self.settle(false);
        }
    }

    pub fn prepare(&mut self, base: &[u8]) -> io::Result<()> {
        if !self.active && self.header.is_empty() {
            self.header = self.seed().start(self.identity, base, base)?.bytes;
        }
        Ok(())
    }

    pub fn append(&mut self, base: &[u8], doc: &Document, c: Change) -> io::Result<()> {
        self.prepare(base)?;
        let mut bytes = std::mem::take(&mut self.header);
        let start = bytes.len();
        edit(&mut bytes, doc, c)?;
        if let Some(tail) = &mut self.tail {
            tail.extend_from_slice(&bytes[start..]);
        }
        if !self.active {
            self.replace(bytes);
            return Ok(());
        }
        let live = self.live.append(&bytes);
        self.send(Order::Append(bytes));
        if live.is_err() {
            let _ = self.settle(false);
        }
        Ok(())
    }

    /// A task has a copy of the current text. Remember where it stood, and
    /// in the journal if the text may get into the file.
    pub fn mark(&mut self, saving: bool) {
        self.tail = Some(Vec::new());
        let mut bytes = Vec::new();
        if saving && self.active && record(&mut bytes, &Mark { saving: true }).is_ok() {
            // A shortcut for the next merge. The edits are safe without it.
            let _ = self.live.append(&bytes);
            self.send(Order::Append(bytes));
        }
    }

    pub fn unmark(&mut self) {
        self.tail = None;
    }

    /// The file holds a new text. Start over from it, with the edits made
    /// since the mark, followed by `changes` that came from outside.
    pub fn rebase(
        &mut self,
        start: Start,
        identity: Option<Identity>,
        doc: &Document,
        changes: &[Change],
        dirty: bool,
    ) -> io::Result<()> {
        self.identity = identity.or(self.identity);
        let tail = self.tail.take().unwrap_or_default();
        let mut bytes = start.bytes;
        if !dirty {
            bytes.truncate(start.header);
            self.clear();
            self.header = bytes;
            return Ok(());
        }
        bytes.extend(tail);
        for (i, c) in changes.iter().enumerate() {
            // Lower changes follow in the list but are already in the document.
            let shift: isize = changes[i + 1..]
                .iter()
                .map(|c| c.added as isize - c.removed as isize)
                .sum();
            let from = c.first.saturating_add_signed(shift);
            record(
                &mut bytes,
                &EditRef {
                    first: c.first,
                    removed: c.removed,
                    inserted: &doc.lines[from..from + c.added],
                    bom: doc.bom,
                },
            )?;
        }
        self.replace(bytes);
        Ok(())
    }

    /// Start over from the whole document.
    pub fn reset(&mut self, base: &[u8], doc: &Document) {
        let seed = self.seed();
        if let Ok(start) = seed.start(self.identity, base, &doc.to_bytes()) {
            self.replace(start.bytes);
        }
    }

    pub fn clear(&mut self) {
        self.active = false;
        self.header = Vec::new();
        self.unsettled = None;
        // The file on disk goes later. Until then the live copy has to say
        // that nothing in it is unsaved any more.
        let revision = self.next_revision();
        let _ = self.live.replace(&live::cleared(revision));
        self.send(Order::Clear);
    }
}

fn edit(out: &mut Vec<u8>, doc: &Document, c: Change) -> io::Result<()> {
    record(
        out,
        &EditRef {
            first: c.first,
            removed: c.removed,
            inserted: &doc.lines[c.first..c.first + c.added],
            bom: doc.bom,
        },
    )
}

#[cfg(all(test, unix))]
#[test]
fn a_descriptor_inherited_by_a_child_does_not_keep_the_draft_locked() {
    let dir = crate::test_dir();
    let name = std::ffi::OsStr::new("draft");
    let owner = lock(dir.path(), name).unwrap();
    let _inherited = owner.0.try_clone().unwrap();
    drop(owner);
    assert!(lock(dir.path(), name).is_ok());
}
