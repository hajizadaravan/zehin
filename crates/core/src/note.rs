// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::{
    Change, Document, NotText, Pos, disk,
    document::Patch,
    journal::{Journal, Waker},
    merge,
    save::{self, Known, Outcome, Task},
};
use std::{
    cell::LazyCell,
    fs, io,
    io::Write as _,
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
    thread::JoinHandle,
};

#[derive(Debug, PartialEq, Eq)]
pub enum Outside {
    Same,
    Merged(Change),
    Conflict { copy: PathBuf },
    Missing,
}

// Outside edits can keep a save going round. Give up after this many turns;
// the text stays unsaved and the journal has it.
const TURNS: u32 = 12;

type Results = (mpsc::Sender<Outcome>, mpsc::Receiver<Outcome>);

// Unseen tabs keep the bytes the user opened, even if the file is later
// moved or deleted. Only build the line and Markdown tables on first use.
type Contents = LazyCell<Document, Box<dyn FnOnce() -> Document + Send>>;

pub struct Note {
    pub on_save: Option<save::OnSave>,
    path: PathBuf,
    state: PathBuf,
    doc: Contents,
    known: Known,
    journal: Journal,
    journal_error: Option<io::Error>,
    dirty: bool,
    recovered: bool,
    recovery_damaged: bool,
    read_only: bool,
    changes: Vec<Change>,
    removed_version: Option<PathBuf>,
    /// The version the person has been asked about and not yet answered.
    offered: Option<PathBuf>,
    /// The note right after another program took text out of it.
    after_removal: Option<Vec<u8>>,
    pending: Vec<PathBuf>,
    /// Edits since the running task copied the text.
    typed: Vec<Change>,
    /// The task that waits for the running one: Some(true) also saves.
    wanted: Option<bool>,
    running: bool,
    turns: u32,
    crossed: u32,
    saved: bool,
    worker: Option<(mpsc::Sender<Task>, JoinHandle<()>)>,
    results: Results,
    wake: Waker,
}

fn put(file: &mut fs::File, bytes: &[u8]) -> io::Result<()> {
    file.write_all(bytes)
}

pub(crate) fn decode(bytes: &[u8]) -> std::borrow::Cow<'_, str> {
    let lossy = String::from_utf8_lossy(bytes);
    let invalid = lossy.matches('\u{fffd}').count();
    let valid = lossy
        .chars()
        .filter(|c| !c.is_ascii() && *c != '\u{fffd}')
        .count();
    if valid >= invalid || (bytes.len() >= 80 && invalid * 80 <= bytes.len()) {
        lossy
    } else {
        encoding_rs::WINDOWS_1254
            .decode_without_bom_handling(bytes)
            .0
    }
}

impl Drop for Note {
    fn drop(&mut self) {
        self.wanted = None;
        self.turns = TURNS;
        while self.running {
            self.collect(true);
        }
        if let Some((tasks, thread)) = self.worker.take() {
            drop(tasks);
            let _ = thread.join();
        }
    }
}

impl Note {
    pub fn open(path: &Path, state: &Path) -> io::Result<Self> {
        let path = std::path::absolute(path)?;
        let state = std::path::absolute(state)?;
        let wake = Waker::default();
        let mut journal = Journal::new(&path, &state, wake.clone());
        let recovery = journal.collect(&state, || disk::snapshot(&path).ok().flatten());
        let recovery_damaged = journal.damaged();
        let mut disk = if let Some(r) = &recovery {
            match disk::snapshot(&path) {
                Ok(Some(bytes)) => Some(bytes),
                // Keep the draft intact until the writer closes its handle.
                Ok(None) => Some(r.base.clone()),
                Err(e) if e.kind() == io::ErrorKind::NotFound => None,
                Err(e) => return Err(e),
            }
        } else {
            Some(fs::read(&path)?)
        };
        let from_draft = recovery.is_some();
        let versions = save::versions(&save::history(&state, &path)).unwrap_or_default();
        let mut marks = Vec::new();
        let missing = disk.is_none();
        let (base, doc, read_only, recovered): (_, Contents, _, _) = if let Some(r) = recovery {
            marks = r.marks;
            let recovered = missing || r.doc.to_bytes() != r.base;
            (
                Arc::new(r.base),
                LazyCell::new(Box::new(move || r.doc)),
                false,
                recovered,
            )
        } else {
            let base = Arc::new(disk.take().unwrap());
            let bytes = base.clone();
            let read_only = std::str::from_utf8(&bytes).is_err();
            let doc: Contents = LazyCell::new(Box::new(move || {
                if read_only {
                    Document::from_bytes(decode(&bytes).as_bytes()).unwrap()
                } else {
                    Document::from_bytes(&bytes).expect("validated on open")
                }
            }));
            (base, doc, read_only, false)
        };
        // Not every text that was to be saved has made it into the file. Those
        // that did are in the history too.
        let saved = |text: &Vec<u8>| {
            let size = text.len() as u64;
            versions.iter().any(|v| {
                v.metadata().is_ok_and(|m| m.len() == size) && fs::read(v).is_ok_and(|b| b == *text)
            })
        };
        let mut note = Self {
            known: Known {
                base,
                older: marks
                    .iter()
                    .filter(|m| saved(m))
                    .cloned()
                    .map(Arc::new)
                    .collect(),
                // A draft may be older than versions saved by another window.
                history: versions
                    .first()
                    .filter(|_| !from_draft)
                    .and_then(|p| p.file_name())
                    .map(Into::into),
                copied: None,
                theirs: Arc::default(),
                unkept: None,
                absorbed: Vec::new(),
                scan: true,
                missing,
            },
            path,
            state,
            doc,
            journal,
            journal_error: None,
            recovery_damaged,
            dirty: recovered,
            recovered,
            read_only,
            removed_version: None,
            offered: None,
            after_removal: None,
            changes: Vec::new(),
            pending: Vec::new(),
            typed: Vec::new(),
            wanted: None,
            running: false,
            turns: 0,
            crossed: 0,
            saved: false,
            worker: None,
            on_save: None,
            results: mpsc::channel(),
            wake,
        };
        note.known.theirs = note.known.base.clone();
        if !read_only
            && let Some(bytes) = disk
            && bytes != *note.known.base
        {
            // A conflict needs a visible notification. Leave it pending until
            // the first disk check rather than replacing either file on open.
            let landed = marks.contains(&bytes);
            note.reopen(bytes, landed);
            note.recovered = note.dirty;
        }
        if !note.read_only && (from_draft || recovery_damaged) {
            if note.dirty {
                note.journal.reset(&note.known.base, &note.doc);
            } else {
                note.journal.clear();
            }
            let _ = note.journal.settle(false);
        }
        if !note.read_only && !note.known.missing && !versions.is_empty() {
            note.look_back(versions);
        }
        Ok(note)
    }

    // Somebody took text out while the note was closed, or did so before and
    // the person has not answered yet.
    fn look_back(&mut self, versions: Vec<PathBuf>) {
        let draft = self.dirty.then(|| self.doc.to_bytes());
        let text = draft.as_deref().unwrap_or(&self.known.base);
        let gone = |version: &PathBuf| {
            let mut gone = merge::Lost::default();
            if let Ok(bytes) = fs::read(version)
                && !merge::keeps(&bytes, &self.known.base)
            {
                gone = merge::lost(&bytes, text);
            }
            gone
        };
        if let Some(last) = versions.first()
            && save::on_offer(last).is_none()
        {
            let gone = gone(last);
            if !gone.words.is_empty() {
                let _ = save::keep(last, gone.line);
            }
        }
        let mut waiting = versions
            .into_iter()
            .filter(|v| save::on_offer(v) == Some(true));
        if self.removed_version.is_none()
            && let Some(version) = waiting.next()
            && !gone(&version).words.is_empty()
        {
            self.removed(version);
        }
    }

    // The file is not what the draft started from.
    fn reopen(&mut self, bytes: Vec<u8>, landed: bool) {
        let bytes = Arc::new(bytes);
        let text = self.doc.to_bytes();
        // Unless the program ended between a save and the note in its journal.
        if !landed {
            let older = || self.known.older.clone();
            let Some(merged) = save::relate(&self.known.base, &text, &bytes, older) else {
                return;
            };
            let Ok(patch) = Patch::between(&text, &merged) else {
                return;
            };
            let rescued = (!merge::keeps(&text, &merged)).then(|| {
                let dir = save::history(&self.state, &self.path);
                save::rescue(&dir, &text, true)
            });
            if let Some(Err(_)) = rescued {
                return;
            }
            self.doc.adopt(patch, &[]);
            if let Some(Ok(version)) = rescued {
                self.known.older.clear();
                self.removed(version);
            }
        }
        self.known.theirs = bytes.clone();
        let before = std::mem::replace(&mut self.known.base, bytes);
        if self.removed_version.is_none() {
            self.known.older.insert(0, before);
        }
        self.journal.refresh_identity(&self.path);
        self.dirty = self.doc.to_bytes() != *self.known.base;
    }

    fn removed(&mut self, version: PathBuf) {
        // Of several edits in a row the text before the first one may have it
        // all. Then that offer stands.
        if let Some(first) = &self.offered
            && let (Ok(first), Ok(text)) = (fs::read(first), fs::read(&version))
            && merge::keeps(&text, &first)
        {
            let _ = save::keep(&version, false);
            self.after_removal = None;
            return;
        }
        self.offered = Some(version.clone());
        self.removed_version = Some(version);
        self.after_removal = Some(self.doc.to_bytes());
    }

    /// A draft of this name did not belong to the file. It is one of the
    /// `recoveries` now.
    pub fn draft_left(&self) -> bool {
        self.journal.left()
    }

    /// Inactive drafts, including versions detached from deleted files.
    pub fn recoveries(state: &Path) -> io::Result<Vec<crate::Draft>> {
        Journal::drafts(state)
    }

    /// Prepare the first keystroke when a tab becomes visible. A direct
    /// edit without a view also prepares the header in Journal::append.
    pub fn prepare_for_editing(&mut self) {
        if !self.read_only
            && !self.dirty
            && let Err(error) = self.journal.prepare(&self.known.base)
        {
            self.journal_error = Some(error);
        }
    }

    pub fn document(&self) -> &Document {
        &self.doc
    }
    pub fn read_only(&self) -> bool {
        self.read_only
    }
    pub fn recovered(&self) -> bool {
        self.recovered
    }
    /// At least one recovery record could not be read on open or move.
    pub fn recovery_damaged(&self) -> bool {
        self.recovery_damaged
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }
    /// Why the recovery journal or a version of the note does not reach the
    /// disk. Editing and saving go on, and the journal is written as soon as
    /// it is possible again.
    pub fn journal_error(&self) -> Option<String> {
        let own = self.journal_error.as_ref().map(io::Error::to_string);
        own.or_else(|| self.journal.error())
            .or_else(|| self.known.unkept.clone())
    }
    /// Wait until the recovery journal is on disk.
    pub fn settle_journal(&self) -> io::Result<()> {
        self.journal.settle(true)
    }

    fn edited(&mut self, c: Change) -> Change {
        self.dirty = true;
        if self.running {
            self.typed.push(c);
        }
        self.journal_error = self.journal.append(&self.known.base, &self.doc, c).err();
        c
    }
    pub fn replace(&mut self, from: Pos, to: Pos, text: &str) -> Change {
        if self.read_only {
            return Change {
                first: from.line,
                removed: 0,
                added: 0,
                cursor: from,
            };
        }
        let c = self.doc.replace(from, to, text);
        self.edited(c)
    }
    pub fn undo(&mut self) -> Option<Change> {
        let c = self.doc.undo()?;
        Some(self.edited(c))
    }
    pub fn redo(&mut self) -> Option<Change> {
        let c = self.doc.redo()?;
        Some(self.edited(c))
    }
    pub fn break_undo(&mut self) {
        self.doc.break_undo()
    }
    pub fn toggle_task(&mut self, i: usize) -> Option<Change> {
        if self.read_only {
            return None;
        }
        let c = self.doc.toggle_task(i)?;
        Some(self.edited(c))
    }
    pub fn set_to(&mut self, bytes: &[u8]) -> Result<Option<Change>, NotText> {
        if self.read_only {
            return Ok(None);
        }
        Ok(self.doc.set_to(bytes)?.map(|c| self.edited(c)))
    }
    pub fn moved(&mut self, to: &Path) {
        let result = (|| {
            let path = std::path::absolute(to)?;
            if path == self.path {
                return Ok(());
            }
            // The running task still works with the old name.
            while self.running {
                self.collect(true);
            }
            let _ = save::move_history(&self.state, &self.path, &path);
            self.path = path;
            self.known.scan = true;
            let mut next = Journal::new(&self.path, &self.state, self.wake.clone());
            next.protect_destination();
            self.recovery_damaged |= next.damaged();
            let mut old = std::mem::replace(&mut self.journal, next);
            // On failure the old journal still holds a complete copy, and
            // the new one is written again until it works.
            if self.dirty {
                self.journal.reset(&self.known.base, &self.doc);
            } else {
                self.journal.clear();
            }
            self.journal.settle(true)?;
            old.clear();
            Ok(())
        })();
        self.journal_error = result.err();
    }

    /// Complete list from the last save/check, also on failure. The first
    /// entry duplicates Outside::Merged for single-hunk consumers.
    pub fn disk_changes(&self) -> &[Change] {
        &self.changes
    }

    pub fn map_position(&self, mut p: Pos) -> Pos {
        for change in &self.changes {
            if p.line >= change.first + change.removed {
                p.line = p.line - change.removed + change.added;
            } else if p.line >= change.first {
                p.line = p.line.min(change.first + change.added.saturating_sub(1));
            }
        }
        p.line = p.line.min(self.doc.line_count() - 1);
        p.col = p.col.min(crate::utf16_len(self.doc.line(p.line)));
        p
    }

    /// A conflict can arrive alongside a merge or a failed write.
    pub fn take_conflict(&mut self) -> Option<PathBuf> {
        self.pending.pop()
    }

    pub fn take_removed_version(&mut self) -> Option<PathBuf> {
        self.removed_version.take()
    }

    /// The person has decided about this version. Another one may be waiting:
    /// see `take_removed_version`.
    pub fn answered(&mut self, version: &Path) {
        // At worst the question comes again.
        let _ = save::keep(version, false);
        self.offered = None;
        let (now, text) = (self.doc.to_bytes(), fs::read(version).unwrap_or_default());
        for other in self.saved_versions().unwrap_or_default() {
            if save::on_offer(&other) != Some(true) {
                continue;
            }
            let bytes = fs::read(&other).unwrap_or_default();
            if merge::keeps(&bytes, &text) || merge::keeps(&bytes, &now) {
                let _ = save::keep(&other, false);
            } else {
                self.removed(other);
                self.after_removal = None;
                break;
            }
        }
    }

    /// Put text from a saved version back that another program removed.
    /// What is in the note now stays.
    pub fn bring_back(&mut self, version: &Path) -> io::Result<Option<Change>> {
        let kept = fs::read(version)?;
        let now = self.doc.to_bytes();
        let after = self.after_removal.as_ref().unwrap_or(&now);
        let text = merge::bring_back(&kept, after, &now);
        let damaged = |_| io::ErrorKind::InvalidData.into();
        self.set_to(&text).map_err(damaged)
    }

    /// Newest first. The files contain the original bytes, including BOM.
    pub fn saved_versions(&self) -> io::Result<Vec<PathBuf>> {
        save::versions(&save::history(&self.state, &self.path))
    }

    /// Called on another thread when `collect` has something new. Only the
    /// first function counts.
    pub fn on_ready(&mut self, ready: impl Fn() + Send + Sync + 'static) {
        let _ = self.wake.set(Box::new(ready));
    }

    /// Save, or only look for outside changes, without waiting for the disk.
    /// A request made while another is running follows it.
    pub fn start(&mut self, save: bool) {
        if !self.read_only {
            self.turns = 0;
            self.wanted = Some(self.wanted.unwrap_or(false) | save);
            self.next();
        }
    }

    /// A save or check is running or about to.
    pub fn busy(&self) -> bool {
        self.running
    }

    /// The last collected result means that the text it was asked to save is
    /// in the file. Typing may have gone on since.
    pub fn saved(&self) -> bool {
        self.saved
    }

    fn next(&mut self) {
        if self.running {
            return;
        }
        let Some(save) = self.wanted.take() else {
            return;
        };
        let task = self.begin(save);
        self.running = true;
        if self.worker.is_none() {
            self.worker = self.hire().ok();
        }
        if let Some((tasks, _)) = &self.worker {
            let _ = tasks.send(task);
        } else {
            // No thread to be had. Late is better than never.
            let _ = self.results.0.send(task.run(&mut put));
            if let Some(wake) = self.wake.get() {
                wake()
            }
        }
    }

    fn hire(&self) -> io::Result<(mpsc::Sender<Task>, JoinHandle<()>)> {
        let (tasks, queue) = mpsc::channel::<Task>();
        let done = self.results.0.clone();
        let wake = self.wake.clone();
        let thread = std::thread::Builder::new()
            .name("save".into())
            .spawn(move || {
                disk::stay_behind();
                for task in queue {
                    if done.send(task.run(&mut put)).is_err() {
                        break;
                    }
                    if let Some(wake) = wake.get() {
                        wake()
                    }
                }
            })?;
        Ok((tasks, thread))
    }

    /// Take over the result of `start`. None if there is none yet, unless
    /// told to wait. Another turn may follow: see `busy`.
    pub fn collect(&mut self, wait: bool) -> Option<io::Result<Outside>> {
        if !self.running {
            return None;
        }
        let out = if wait {
            self.results.1.recv().ok()?
        } else {
            self.results.1.try_recv().ok()?
        };
        self.running = false;
        self.changes.clear();
        let told = self.known.missing;
        let mut event = self.finish(out);
        if matches!(event, Ok(Outside::Missing)) && self.wanted.is_some() && !told {
            // The file may be back already. The next look will tell.
            self.known.missing = false;
            event = Ok(Outside::Same);
        }
        if self.crossed > 2 {
            // Typing keeps crossing an outside edit of the same lines. Merge
            // while nobody can type; this happens once and takes milliseconds.
            let out = self.begin(false).run(&mut put);
            event = self.finish(out);
        }
        self.next();
        Some(event)
    }

    pub fn save(&mut self) -> io::Result<Outside> {
        self.update(true, put)
    }
    pub fn check_disk(&mut self) -> io::Result<Outside> {
        self.update(false, put)
    }

    fn update(
        &mut self,
        save: bool,
        mut write: impl FnMut(&mut fs::File, &[u8]) -> io::Result<()>,
    ) -> io::Result<Outside> {
        self.wanted = None;
        while self.running {
            self.turns = TURNS;
            let _ = self.collect(true);
        }
        self.changes.clear();
        self.saved = false;
        if self.read_only {
            return Ok(Outside::Same);
        }
        self.turns = 0;
        self.wanted = Some(save);
        let mut event = Ok(Outside::Same);
        while let Some(save) = self.wanted.take() {
            let out = self.begin(save).run(&mut write);
            event = self.finish(out);
        }
        // Several turns can bring several events. The first change stands
        // for all; the copies wait in take_conflict.
        if matches!(event, Ok(Outside::Same | Outside::Conflict { .. }))
            && let Some(c) = self.changes.first()
        {
            if let Ok(Outside::Conflict { copy }) = event {
                self.pending.push(copy);
            }
            return Ok(Outside::Merged(*c));
        }
        if matches!(event, Ok(Outside::Same))
            && let Some(copy) = self.pending.pop()
        {
            return Ok(Outside::Conflict { copy });
        }
        event
    }

    fn begin(&mut self, save: bool) -> Task {
        self.typed.clear();
        self.journal.mark(save);
        Task {
            on_save: self.on_save,
            path: self.path.clone(),
            state: self.state.clone(),
            save,
            dirty: self.dirty,
            text: if self.dirty {
                Arc::new(self.doc.to_bytes())
            } else {
                self.known.base.clone()
            },
            known: self.known.clone(),
            journal: self.journal.disk(),
            seed: self.journal.seed(),
        }
    }

    fn finish(&mut self, out: Outcome) -> io::Result<Outside> {
        let typed = std::mem::take(&mut self.typed);
        self.saved = false;
        self.pending.extend(out.conflicts);
        let mut again = out.again;
        let mut journal = Ok(());
        let changes = match out.adoption {
            Some(adoption) => match self.doc.adopt(adoption.patch, &typed) {
                Some(changes) => {
                    self.dirty = !adoption.clean || !typed.is_empty();
                    let start = if typed.is_empty() {
                        Some(adoption.start)
                    } else {
                        out.start
                    };
                    if let Some(start) = start {
                        let after: &[Change] = if typed.is_empty() { &[] } else { &changes };
                        journal = start.and_then(|start| {
                            let (doc, dirty) = (&self.doc, self.dirty);
                            self.journal.rebase(start, out.identity, doc, after, dirty)
                        });
                    }
                    self.crossed = 0;
                    changes
                }
                None => {
                    // The person was faster on the same lines. Look again
                    // with the new text and forget about this result, except
                    // for the text that has its own file by now.
                    self.journal.unmark();
                    self.known.copied = out.known.copied;
                    self.crossed += 1;
                    self.want(out.save);
                    return Ok(Outside::Same);
                }
            },
            None => {
                self.crossed = 0;
                if let Some(start) = out.start {
                    self.dirty = !out.clean || !typed.is_empty();
                    journal = start.and_then(|start| {
                        let (doc, dirty) = (&self.doc, self.dirty);
                        self.journal.rebase(start, out.identity, doc, &[], dirty)
                    });
                } else {
                    self.journal.unmark();
                }
                Vec::new()
            }
        };
        self.journal_error = journal.err();
        self.known = out.known;
        self.saved = out.saved;
        if let Some(version) = out.removed {
            self.removed(version);
        }
        if let Some(e) = out.error {
            self.changes.extend(changes);
            return Err(e);
        }
        again &= self.dirty || self.known.scan;
        if again {
            self.want(out.save);
        }
        if out.gone {
            return Ok(Outside::Missing);
        }
        let first = changes.first().copied();
        self.changes.extend(changes);
        Ok(first.map_or(Outside::Same, Outside::Merged))
    }

    fn want(&mut self, save: bool) {
        if self.turns < TURNS {
            self.turns += 1;
            self.wanted = Some(self.wanted.unwrap_or(false) | save);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checking_an_unseen_note_keeps_its_snapshot_until_needed() {
        let dir = crate::test_dir();
        let path = dir.path().join("unseen.md");
        let original = "\u{feff}Şəki 🍎\r\nb\r\nc";
        fs::write(&path, original).unwrap();
        let mut note = Note::open(&path, dir.path()).unwrap();
        assert_eq!(note.check_disk().unwrap(), Outside::Same);
        assert!(LazyCell::get(&note.doc).is_none());
        fs::remove_file(&path).unwrap();
        assert_eq!(note.check_disk().unwrap(), Outside::Missing);
        assert_eq!(note.document().to_bytes(), original.as_bytes());
        note.save().unwrap();
        assert_eq!(fs::read(path).unwrap(), original.as_bytes());
    }

    #[test]
    fn full_disk_keeps_the_note_dirty() {
        let dir = crate::test_dir();
        let p = dir.path().join("a.md");
        fs::write(&p, "old").unwrap();
        let mut n = Note::open(&p, dir.path()).unwrap();
        n.replace(Pos::default(), Pos::default(), "new");
        let result = n.update(true, |f, _| {
            f.write_all(b"partial")?;
            Err(io::ErrorKind::StorageFull.into())
        });
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::StorageFull);
        assert!(n.is_dirty());
        assert_eq!(fs::read(&p).unwrap(), b"old");
        assert!(
            !fs::read_dir(dir.path())
                .unwrap()
                .flatten()
                .any(|e| e.file_name().to_string_lossy().starts_with(".zehin-"))
        );
        n.save().unwrap();
        assert_eq!(fs::read(p).unwrap(), b"newold");
    }

    #[test]
    fn merge_and_save_failure_are_both_reported() {
        let dir = crate::test_dir();
        let path = dir.path().join("a.md");
        fs::write(&path, b"a\nb\nc\n").unwrap();
        let mut n = Note::open(&path, dir.path()).unwrap();
        n.replace(Pos::default(), Pos::default(), "x");
        fs::write(&path, b"a\nb\nc\nd\n").unwrap();
        assert!(
            n.update(true, |_, _| Err(io::ErrorKind::StorageFull.into()))
                .is_err()
        );
        assert_eq!(n.disk_changes()[0].added, 1);
        assert_eq!(n.document().line(3), "d");
        assert!(n.is_dirty());
        fs::write(&path, b"a\nb\nc\nd\ne\n").unwrap();
        let result = n
            .update(true, |f, b| {
                f.write_all(b)?;
                fs::write(&path, b"racing change")
            })
            .unwrap();
        assert!(matches!(result, Outside::Merged(_)));
        assert_eq!(n.disk_changes()[0].added, 1);
        assert_eq!(
            fs::read(n.take_conflict().unwrap()).unwrap(),
            b"racing change"
        );
    }

    #[test]
    fn a_change_in_the_last_moment_is_merged_after_the_save() {
        let dir = crate::test_dir();
        let path = dir.path().join("a.md");
        fs::write(&path, "one\ntwo\n").unwrap();
        let mut n = Note::open(&path, dir.path()).unwrap();
        for (theirs, copies) in [("one\ntwo\ntheirs\n", 0), ("other\n", 1)] {
            n.replace(Pos::default(), Pos::default(), "my ");
            let q = path.clone();
            let write = move || fs::write(q, theirs).unwrap();
            disk::BEFORE_SWAP.set(Some(Box::new(write)));
            let event = n.save().unwrap();
            assert_eq!(matches!(event, Outside::Conflict { .. }), copies == 1);
            assert!(n.take_conflict().is_none());
            assert!(!n.is_dirty());
            assert_eq!(fs::read(&path).unwrap(), n.doc.to_bytes());
            assert!(n.doc.to_bytes().ends_with(b"one\ntwo\ntheirs\n"));
            let names = fs::read_dir(dir.path()).unwrap().flatten();
            let names: Vec<_> = names
                .filter_map(|e| e.file_name().into_string().ok())
                .collect();
            let count = |s: &str| names.iter().filter(|n| n.contains(s)).count();
            assert_eq!(count("outside change"), copies);
            assert_eq!(count(".zehin-"), 0);
        }
    }

    // The folder becomes read-only at the worst moment, and later a program
    // writes back what it had read before.
    #[cfg(unix)]
    #[test]
    fn a_swap_that_cannot_clean_up_is_still_a_save() {
        use std::os::unix::fs::PermissionsExt;
        let dir = crate::test_dir();
        let folder = dir.path().join("notes");
        fs::create_dir(&folder).unwrap();
        let path = folder.join("a.md");
        fs::write(&path, "one\n").unwrap();
        let mut n = Note::open(&path, dir.path()).unwrap();
        for bits in [0o555, 0o000] {
            let mode = |bits| {
                fs::set_permissions(&folder, fs::Permissions::from_mode(bits)).unwrap();
            };
            let old = fs::read(&path).unwrap();
            n.replace(Pos::default(), Pos::default(), "my ");
            let ours = n.doc.to_bytes();
            let q = folder.clone();
            disk::AFTER_SWAP.set(Some(Box::new(move || {
                fs::set_permissions(q, fs::Permissions::from_mode(bits)).unwrap()
            })));
            assert_eq!(n.save().is_ok(), bits == 0o555);
            mode(0o755);
            assert_eq!(fs::read(&path).unwrap(), ours);
            n.check_disk().unwrap();
            fs::write(&path, &old).unwrap();
            n.check_disk().unwrap();
            assert_eq!(n.doc.to_bytes(), old);
            let version = n.take_removed_version().unwrap();
            assert_eq!(fs::read(&version).unwrap(), ours);
            n.answered(&version);
            assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
        }
    }
}
