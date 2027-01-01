// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! One look at the file of a note, and one write if it is wanted.
//!
//! A task owns copies of everything it needs, so it can run on any thread
//! while the person goes on typing. It never writes a text the note has not
//! shown: an outside edit is handed back first, and a second task saves the
//! result. That way every version of the file is one the note grew from.

use crate::{
    Merge, disk,
    document::Patch,
    journal::{self, Disk, Identity, Seed, Start},
    merge::{keeps, lost, merge},
};
use std::{
    collections::{HashMap, HashSet},
    ffi::OsString,
    fs::{self, File},
    io,
    path::{Path, PathBuf, absolute},
    sync::Arc,
    time::{Duration, Instant},
};

pub(crate) type Text = Arc<Vec<u8>>;
pub(crate) type Write<'a> = &'a mut dyn FnMut(&mut File, &[u8]) -> io::Result<()>;

const VERSIONS: usize = 8;
const KEPT: usize = 40;
const MONTH: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// What the note knows about its file.
#[derive(Clone)]
pub(crate) struct Known {
    /// The text of the file when the note last agreed with it.
    pub base: Text,
    /// Earlier such texts, newest first.
    pub older: Vec<Text>,
    /// Saved versions up to this one belong to the past of the note as well.
    pub history: Option<OsString>,
    /// An outside text that already has a copy beside the note.
    pub copied: Option<Text>,
    /// The last text of the file that somebody else has written.
    pub theirs: Text,
    /// Why the last text did not go into the history.
    pub unkept: Option<String>,
    /// Displaced files whose text is in the note but not yet in its file.
    pub absorbed: Vec<PathBuf>,
    /// A save may have left a displaced file behind.
    pub scan: bool,
    /// The person has been told that the file is gone.
    pub missing: bool,
}

/// Called on the disk worker just before replacement. The returned
/// callback holds any guard needed until the new text is in place.
pub type OnSave = fn(&Path, &Path, Option<&[u8]>) -> Option<Box<dyn FnOnce(&[u8])>>;
pub(crate) struct Task {
    pub on_save: Option<OnSave>,
    pub path: PathBuf,
    pub state: PathBuf,
    pub save: bool,
    pub dirty: bool,
    pub text: Text,
    pub known: Known,
    pub journal: Option<Disk>,
    pub seed: Seed,
}

pub(crate) struct Adoption {
    pub patch: Patch,
    /// The journal if nothing was typed meanwhile, and whether the file
    /// then holds the same text as the note.
    pub start: io::Result<Start>,
    pub clean: bool,
}

pub(crate) struct Outcome {
    pub save: bool,
    pub known: Known,
    /// Outside edits for the note. If it cannot take them, what the task
    /// learned about the file does not count either.
    pub adoption: Option<Adoption>,
    /// Set when the note has to start a new journal.
    pub start: Option<io::Result<Start>>,
    pub identity: Option<Identity>,
    pub clean: bool,
    pub saved: bool,
    pub gone: bool,
    pub again: bool,
    pub conflicts: Vec<PathBuf>,
    pub removed: Option<PathBuf>,
    pub error: Option<io::Error>,
}

pub(crate) fn history(state: &Path, path: &Path) -> PathBuf {
    state.join("versions").join(format!(
        "{:016x}",
        disk::key(path.as_os_str().as_encoded_bytes())
    ))
}

/// Newest first.
pub(crate) fn versions(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut versions = Vec::new();
    for e in entries {
        let e = e?;
        if e.file_type()?.is_file()
            && e.file_name()
                .to_str()
                .is_some_and(|s| s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            versions.push(e.path());
        }
    }
    versions.sort_unstable_by(|a, b| b.cmp(a));
    Ok(versions)
}

fn now() -> Duration {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
}

fn time(version: &Path) -> u128 {
    let name = version.file_name().and_then(|n| n.to_str());
    name.and_then(|n| u128::from_str_radix(n, 16).ok())
        .unwrap_or(0)
}

/// A version that holds text an outside edit has taken out of the note stays
/// for a month, however many saves follow. A small file beside it says so,
/// and whether the person is still to be asked if the text should come back.
pub(crate) fn keep(version: &Path, offer: bool) -> io::Result<()> {
    let text: &[u8] = if offer { b"offer\n" } else { b"" };
    fs::write(version.with_extension("kept"), text)
}

/// None for a version nobody has taken text from.
pub(crate) fn on_offer(version: &Path) -> Option<bool> {
    let mark = version.with_extension("kept").metadata().ok()?;
    Some(mark.len() > 0)
}

fn prune(dir: &Path) {
    let remove = |version: &Path| {
        let _ =
            fs::remove_file(version).and_then(|()| fs::remove_file(version.with_extension("kept")));
    };
    let mut kept = Vec::new();
    let mut count = 0;
    for version in versions(dir).unwrap_or_default() {
        match fs::metadata(version.with_extension("kept")).and_then(|m| m.modified()) {
            Ok(since) if since.elapsed().is_ok_and(|age| age > MONTH) => remove(&version),
            Ok(_) => kept.push(version),
            Err(_) => {
                count += 1;
                if count > VERSIONS {
                    remove(&version)
                }
            }
        }
    }
    // Another program may rewrite the note all day long. Where versions lie
    // close together the earliest has the most to tell. The last one may be
    // on offer right now.
    while kept.len() > KEPT {
        let gap = |i: &usize| time(&kept[*i]).saturating_sub(time(&kept[i + 1]));
        let Some(i) = (1..kept.len() - 1).min_by_key(gap) else {
            break;
        };
        remove(&kept.remove(i));
    }
}

fn stage_version(dir: &Path, bytes: &[u8]) -> io::Result<tempfile::TempPath> {
    fs::create_dir_all(dir)?;
    // The names tell which version is newer, even after the clock was set
    // back.
    let last = versions(dir)?.first().map_or(0, |v| time(v));
    for name in now().as_nanos().max(last.saturating_add(1)).. {
        let path = dir.join(format!("{name:032x}"));
        match disk::create_atomic(&path, bytes) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
            Ok(()) => return tempfile::TempPath::try_from_path(path),
        }
    }
    unreachable!()
}

/// The version with this text. Makes one if there is none.
pub(crate) fn store(dir: &Path, bytes: &[u8]) -> io::Result<PathBuf> {
    let size = bytes.len() as u64;
    let found = versions(dir)?.into_iter().find(|v| {
        v.metadata().is_ok_and(|m| m.len() == size) && fs::read(v).is_ok_and(|b| b == bytes)
    });
    match found {
        Some(version) => Ok(version),
        None => Ok(stage_version(dir, bytes)?.keep()?),
    }
}

/// Keeps a text that an outside edit takes out of the note.
pub(crate) fn rescue(dir: &Path, text: &[u8], offer: bool) -> io::Result<PathBuf> {
    let version = store(dir, text)?;
    keep(&version, offer)?;
    prune(dir);
    Ok(version)
}

/// Versions are found by the path of their note, so they have to follow it.
/// Works for a folder as well, after it has been moved.
pub fn move_history(state: &Path, from: &Path, to: &Path) -> io::Result<()> {
    // The same spelling as in Note::open. Qt writes Windows paths with slashes.
    let (state, from, to) = (&absolute(state)?, &absolute(from)?, &absolute(to)?);
    let known = match fs::read_dir(state.join("versions")) {
        Ok(entries) => entries.flatten().map(|e| e.file_name()).collect(),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    follow(&known, state, from, to)
}

fn follow(known: &HashSet<OsString>, state: &Path, from: &Path, to: &Path) -> io::Result<()> {
    if to.symlink_metadata()?.is_dir() {
        for entry in fs::read_dir(to)?.flatten() {
            let name = entry.file_name();
            follow(known, state, &from.join(&name), &to.join(&name))?;
        }
        return Ok(());
    }
    let (old, new) = (history(state, from), history(state, to));
    if old == new || !known.contains(old.file_name().unwrap()) || fs::rename(&old, &new).is_ok() {
        return Ok(());
    }
    // Another note had this name before.
    for entry in fs::read_dir(&old)?.flatten() {
        fs::rename(entry.path(), new.join(entry.file_name()))?;
    }
    fs::remove_dir(old)
}

// How many lines differ, wherever they are.
fn distance(a: &[u8], b: &[u8]) -> usize {
    let mut counts = HashMap::new();
    for l in a.split_inclusive(|b| *b == b'\n') {
        *counts.entry(l).or_insert(0isize) += 1;
    }
    for l in b.split_inclusive(|b| *b == b'\n') {
        *counts.entry(l).or_insert(0) -= 1;
    }
    counts.values().map(|n| n.unsigned_abs()).sum()
}

/// Bring an outside text into ours. `base` is the version it most likely
/// started from. If both sides changed the same lines since then, the program
/// may have read the file a few saves ago: compare with that version before
/// calling it a conflict.
pub(crate) fn relate(
    base: &[u8],
    text: &[u8],
    theirs: &[u8],
    older: impl FnOnce() -> Vec<Text>,
) -> Option<Vec<u8>> {
    std::str::from_utf8(theirs).ok()?;
    if let Merge::Clean(merged) = merge(base, text, theirs) {
        return Some(merged);
    }
    let mut older = older();
    older.sort_by_cached_key(|v| distance(v, theirs));
    older.iter().find_map(|v| match merge(v, text, theirs) {
        Merge::Clean(merged) => Some(merged),
        Merge::Conflict => None,
    })
}

// A writer that is about to finish is worth a short wait: afterwards there is
// a whole text to work with. None if it keeps the file open.
fn settled(path: &Path, patience: Duration) -> io::Result<Option<Vec<u8>>> {
    let until = Instant::now() + patience;
    loop {
        let seen = disk::snapshot(path)?;
        if seen.is_some() || Instant::now() >= until {
            return Ok(seen);
        }
        std::thread::sleep(Duration::from_millis(4));
    }
}

impl Task {
    pub fn run(mut self, write: Write) -> Outcome {
        let before = self.known.base.clone();
        let mut out = Outcome {
            save: self.save,
            known: self.known.clone(),
            adoption: None,
            start: None,
            identity: None,
            clean: false,
            saved: false,
            gone: false,
            again: false,
            conflicts: Vec::new(),
            removed: None,
            error: None,
        };
        let mut merged = None;
        if let Err(e) = self.work(&mut out, &mut merged, write) {
            out.error = Some(e);
        }
        let moved = !Arc::ptr_eq(&before, &self.known.base);
        let missing = self.known.missing;
        out.clean = !missing && self.text == self.known.base;
        if let Some(merged) = &merged {
            out.identity = journal::identity(&self.path);
            match Patch::between(&self.text, merged) {
                Ok(patch) => {
                    let start = self.seed.start(out.identity, &self.known.base, merged);
                    out.adoption = Some(Adoption {
                        patch,
                        start,
                        clean: !missing && *merged == *self.known.base,
                    });
                }
                Err(_) => {
                    let text = "Invalid merged text";
                    out.error = Some(io::Error::new(io::ErrorKind::InvalidData, text));
                }
            }
        }
        // Without its file even an untouched note is unsaved.
        let turned = if self.dirty { out.clean } else { out.gone };
        if moved || merged.is_some() || turned {
            out.identity = journal::identity(&self.path);
            out.start = Some(self.seed.start(out.identity, &self.known.base, &self.text));
        }
        out.known = self.known;
        out
    }

    // The file has another text now. The old one may still be on its way
    // back, in the hands of a program that has read it.
    fn agree(&mut self, text: Text) {
        let before = std::mem::replace(&mut self.known.base, text);
        let older = &mut self.known.older;
        older.retain(|v| *v != before);
        older.insert(0, before);
        older.truncate(VERSIONS);
    }

    // Somebody has taken text out, so the note does not grow from the earlier
    // texts any more. If one of them comes back, it is news.
    fn forget(&mut self) {
        self.known.older.clear();
        self.known.history = None;
    }

    fn work(
        &mut self,
        out: &mut Outcome,
        merged: &mut Option<Vec<u8>>,
        write: Write,
    ) -> io::Result<()> {
        // A second window must not mistake a live staging file for the
        // displaced file of an interrupted save.
        let _guard = if self.save || self.known.scan {
            let key = disk::key(self.path.as_os_str().as_encoded_bytes());
            match journal::lock(&self.state, format!("{key:016x}.save").as_ref()) {
                Ok(file) => Some(file),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(()),
                Err(e) => return Err(e),
            }
        } else {
            None
        };
        if self.known.scan {
            *merged = self.displaced(out)?;
            if merged.is_some() {
                return Ok(());
            }
        }
        let patience = Duration::from_millis(if self.save { 50 } else { 0 });
        let mut version = None;
        for _ in 0..5 {
            let current = match settled(&self.path, patience) {
                Ok(None) => return Ok(()),
                Ok(Some(bytes)) => Some(Arc::new(bytes)),
                Err(e) if e.kind() == io::ErrorKind::NotFound => None,
                Err(e) => return Err(e),
            };
            if let Some(bytes) = &current {
                self.known.missing = false;
                if *bytes != self.known.base {
                    // The version of a failed attempt disappears with it. The
                    // outside edit may be the reason to keep that very text.
                    version = None;
                }
                *merged = self.outside(bytes, out)?;
                if merged.is_some() {
                    return Ok(());
                }
            } else {
                let told = std::mem::replace(&mut self.known.missing, true);
                if !self.save || !told || !self.path.parent().is_some_and(Path::is_dir) {
                    out.gone = true;
                    return Ok(());
                }
            }
            if !self.save {
                return Ok(());
            }
            if let Some(bytes) = &current {
                let dir = history(&self.state, &self.path);
                if *bytes == self.text {
                    if self.known.unkept.is_some() {
                        self.known.unkept = store(&dir, bytes).err().map(|e| e.to_string());
                    }
                    self.agree(bytes.clone());
                    out.saved = true;
                    return Ok(());
                }
                // The file may have come from anywhere. Nothing in it goes
                // for good just because this text takes its place.
                if !keeps(bytes, &self.text) {
                    let _ = store(&dir, bytes);
                }
            }
            if self.write(current.as_deref().map(Vec::as_slice), &mut version, write)? {
                out.saved = true;
                out.again = self.known.scan;
                return Ok(());
            }
        }
        // Somebody rewrites the file faster than we can prepare ours.
        out.again = true;
        Ok(())
    }

    fn older(&self) -> Vec<Text> {
        let mut found = self.known.older.clone();
        if let Some(last) = &self.known.history {
            let dir = history(&self.state, &self.path);
            for path in versions(&dir).unwrap_or_default() {
                if path.file_name().is_some_and(|name| name <= last)
                    && let Ok(bytes) = fs::read(path)
                    && found.iter().all(|v| **v != bytes)
                {
                    found.push(Arc::new(bytes));
                }
            }
        }
        // Comparing with the present file again would not tell anything new.
        found.retain(|v| *v != self.known.base);
        found
    }

    // Keeps what the merged text leaves out of the note. The person is asked
    // about whole lines, and about every word the other program cannot have
    // seen when it wrote `theirs`. None if there was no room for it.
    fn rescued(&mut self, merged: &[u8], theirs: &Text, out: &mut Outcome) -> Option<bool> {
        if *theirs == self.text {
            // Most likely a save of ours that could not see how it ended.
            return Some(false);
        }
        let before = std::mem::replace(&mut self.known.theirs, theirs.clone());
        let gone = lost(&self.text, merged);
        if gone.words.is_empty() {
            return Some(false);
        }
        let offer = gone.line || gone.exceeds(&lost(&before, merged));
        match rescue(&history(&self.state, &self.path), &self.text, offer) {
            Ok(version) => out.removed = offer.then_some(version),
            Err(e) => {
                self.known.unkept = Some(e.to_string());
                return None;
            }
        }
        Some(true)
    }

    // Files that a save has pushed aside: somebody wrote to the note between
    // our last look and the swap. The text may be all right, so try to merge
    // it. Otherwise make the file itself visible, as its writer may go on.
    fn displaced(&mut self, out: &mut Outcome) -> io::Result<Option<Vec<u8>>> {
        let files = match disk::displaced(&self.path) {
            Ok(files) => files,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e),
        };
        let mut left = false;
        for file in files {
            if self.known.absorbed.contains(&file) {
                continue;
            }
            let bytes = match settled(&file, Duration::from_millis(250)) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                other => other?,
            };
            if let Some(bytes) = bytes.map(Arc::new) {
                let mut older = self.older();
                if bytes == self.known.base || older.contains(&bytes) {
                    // Nobody wrote to it. It only could not be removed.
                    left |= fs::remove_file(&file).is_err();
                    continue;
                }
                // The version we meant to replace, unless this is a restart.
                let first = match self.known.older.first() {
                    Some(v) if *v != self.known.base => Some(v.clone()),
                    _ => (!older.is_empty()).then(|| older.remove(0)),
                };
                if let Some(first) = first
                    && let Some(merged) = relate(&first, &self.text, &bytes, || older)
                    && let Some(lost) = self.rescued(&merged, &bytes, out)
                {
                    if lost {
                        self.forget();
                    }
                    // Its writer may already work on the next text.
                    if !self.known.older.contains(&bytes) {
                        let place = self.known.older.len().min(1);
                        self.known.older.insert(place, bytes);
                        self.known.older.truncate(VERSIONS);
                    }
                    if merged == *self.text {
                        left |= fs::remove_file(file).is_err();
                        continue;
                    }
                    self.known.absorbed.push(file);
                    out.again = true;
                    return Ok(Some(merged));
                }
            }
            out.conflicts.push(disk::promote(&self.path, &file)?);
        }
        self.known.scan = left;
        Ok(None)
    }

    // Some: the note has to take over a merged text before going on.
    fn outside(&mut self, bytes: &Text, out: &mut Outcome) -> io::Result<Option<Vec<u8>>> {
        if *bytes == self.known.base || self.known.copied.as_ref() == Some(bytes) {
            return Ok(None);
        }
        let related = relate(&self.known.base, &self.text, bytes, || self.older());
        if let Some(merged) = related
            // Without room for it a clean note follows its file all the same:
            // nobody has just typed what goes.
            && let Some(lost) = self.rescued(&merged, bytes, out).or((!self.dirty).then_some(true))
        {
            self.agree(bytes.clone());
            if merged == *self.text {
                return Ok(None);
            }
            if lost {
                self.forget();
            }
            out.again = self.save && merged != **bytes;
            return Ok(Some(merged));
        }
        let utf8 = std::str::from_utf8(bytes).is_ok();
        if !utf8 && !self.dirty {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Changed file is not UTF-8",
            ));
        }
        // From here on the outside text is safe in its own file, and ours is
        // meant to replace it. Both stay as they are until that has worked.
        out.conflicts.push(disk::outside_copy(&self.path, bytes)?);
        self.known.copied = Some(bytes.clone());
        if utf8 {
            self.agree(bytes.clone());
        }
        Ok(None)
    }

    // False if the file changed while we were getting ready.
    fn write(
        &mut self,
        current: Option<&[u8]>,
        version: &mut Option<tempfile::TempPath>,
        write: Write,
    ) -> io::Result<bool> {
        let dir = history(&self.state, &self.path);
        let text = self.text.clone();
        let mut journal = true;
        let mut unkept = None;
        let left = std::mem::replace(&mut self.known.scan, true);
        let report = self
            .on_save
            .and_then(|f| f(&self.state, &self.path, current));
        // The sooner all is on disk, the smaller the chance that another
        // program writes in between.
        let swap = std::thread::scope(|s| {
            let disk = self.journal.as_ref();
            let settled = s.spawn(move || disk.is_none_or(|j| j.settle(true).is_ok()));
            let fresh = version
                .is_none()
                .then(|| s.spawn(|| stage_version(&dir, &text)));
            // Make the history durable before publishing the note. A failed
            // replacement drops just this candidate and no earlier version.
            // Without room for the history the note itself still counts.
            // Once the file has this text, the journal on disk must know that
            // it was ours, or a power cut would make it look like an outside
            // edit.
            let ready = || {
                journal = settled.join().unwrap_or(false);
                match fresh.map(|f| f.join().unwrap_or(Err(io::ErrorKind::Other.into()))) {
                    Some(Ok(fresh)) => *version = Some(fresh),
                    Some(Err(e)) => unkept = Some(e.to_string()),
                    None => (),
                }
                Ok(())
            };
            disk::replace_checked(&self.path, current, |f| write(f, &text), ready)
        });
        let swap = match swap {
            Err(e)
                if e.kind() == io::ErrorKind::PermissionDenied
                    && current.is_some()
                    && version.is_some()
                    && journal =>
            {
                disk::write_in_place(&self.path, &self.state, current.unwrap(), &text)
                    .map(|()| disk::Swap::Done)
            }
            other => other,
        };
        self.known.scan = match swap {
            Ok(disk::Swap::Raced) => {
                self.known.scan = left;
                return Ok(false);
            }
            Ok(disk::Swap::Displaced) => true,
            Ok(disk::Swap::Done) => left,
            Err(e) => {
                // The file may have the new text all the same. Its version is
                // then the only trace if another program takes it out again.
                let other = match disk::snapshot(&self.path) {
                    Ok(bytes) => bytes.is_some_and(|b| b != *text),
                    Err(e) => e.kind() == io::ErrorKind::NotFound,
                };
                if !other && let Some(version) = version.take() {
                    version.keep()?;
                }
                return Err(e);
            }
        };
        if let Some(report) = report {
            report(&text);
        }
        if let Some(version) = version.take() {
            version.keep()?;
        }
        self.known.unkept = unkept;
        self.agree(text);
        self.known.missing = false;
        self.known.copied = None;
        for file in self.known.absorbed.drain(..) {
            let _ = fs::remove_file(file);
        }
        // The note is saved. Leftover history is no reason to say otherwise.
        prune(&dir);
        Ok(true)
    }
}
