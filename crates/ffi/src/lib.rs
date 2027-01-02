// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The caller owns each handle and serializes access to it. ZText inputs are
//! valid UTF-8 for the duration of the call. Copy returned data before calling
//! into the same handle again. Watch callbacks run on the watcher thread.
mod math;
use std::{
    cell::RefCell,
    ffi::c_void,
    fs::{self, File},
    io::{self, Write},
    panic,
    path::{Path, PathBuf},
    slice, str,
    time::UNIX_EPOCH,
};
use zehin_core::{
    self as core, Change, NameError, Note, Outside, Pos, Property, Trashed, Vault, Watch,
    markdown::WordBatch,
};

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct ZText {
    ptr: *const u8,
    len: usize,
}
impl ZText {
    fn new(s: &str) -> Self {
        Self {
            ptr: s.as_ptr(),
            len: s.len(),
        }
    }
    fn text(&self) -> &str {
        if self.len == 0 {
            return "";
        }
        // The caller keeps the buffer alive while this argument is borrowed.
        str::from_utf8(unsafe { slice::from_raw_parts(self.ptr, self.len) })
            .expect("UTF-8 argument")
    }
    fn path(&self) -> &Path {
        Path::new(self.text())
    }
}

thread_local! {static ERROR:RefCell<String>=const { RefCell::new(String::new()) };}
fn result<T: Default, E: ToString>(r: Result<T, E>) -> T {
    r.unwrap_or_else(|e| {
        ERROR.with_borrow_mut(|s| *s = e.to_string());
        T::default()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn z_error() -> ZText {
    ERROR.with_borrow(|s| ZText::new(s))
}

/// Tells where the core gave up, before the program ends. The message is left
/// out on purpose: it can quote the note.
#[unsafe(no_mangle)]
pub extern "C" fn z_on_panic(callback: extern "C" fn(file: ZText, line: u32)) {
    let before = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        before(info);
        if let Some(at) = info.location() {
            callback(ZText::new(at.file()), at.line());
        }
    }));
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct ZPos {
    line: usize,
    col: usize,
}
impl From<ZPos> for Pos {
    fn from(p: ZPos) -> Self {
        Self {
            line: p.line,
            col: p.col,
        }
    }
}
#[repr(C)]
#[derive(Default)]
pub struct ZChange {
    first: usize,
    removed: usize,
    added: usize,
    cursor: ZPos,
}
impl From<Change> for ZChange {
    fn from(c: Change) -> Self {
        Self {
            first: c.first,
            removed: c.removed,
            added: c.added,
            cursor: ZPos {
                line: c.cursor.line,
                col: c.cursor.col,
            },
        }
    }
}

#[repr(C)]
#[derive(Default)]
pub struct ZBlock {
    kind: u8,
    level: u8,
    checked: bool,
    quote: bool,
    callout: u8,
    fold: u8,
    prefix: u32,
    first: u32,
    count: u32,
    math_first: u32,
    math_count: u32,
}
#[repr(C)]
pub struct ZSpan {
    from: u32,
    to: u32,
    style: u16,
}
#[repr(C)]
pub struct ZSpans {
    ptr: *const ZSpan,
    len: usize,
}

pub struct ZNote {
    inner: Note,
    buffer: String,
    spans: Vec<ZSpan>,
    properties: Vec<Property>,
}

#[unsafe(no_mangle)]
pub extern "C" fn z_note_open(path: ZText, state: ZText) -> Option<Box<ZNote>> {
    result(Note::open(path.path(), state.path()).map(|mut inner| {
        inner.on_save = Some(zehin_memory::editor_save);
        Some(Box::new(ZNote {
            inner,
            buffer: String::new(),
            spans: vec![],
            properties: vec![],
        }))
    }))
}
#[unsafe(no_mangle)]
pub extern "C" fn z_note_close(_: Option<Box<ZNote>>) {}
#[unsafe(no_mangle)]
pub extern "C" fn z_note_prepare_for_editing(n: &mut ZNote) {
    n.inner.prepare_for_editing();
}
#[unsafe(no_mangle)]
pub extern "C" fn z_note_line_count(n: &ZNote) -> usize {
    n.inner.document().line_count()
}
#[unsafe(no_mangle)]
pub extern "C" fn z_note_line(n: &ZNote, i: usize) -> ZText {
    if i >= z_note_line_count(n) {
        return ZText::default();
    }
    ZText::new(n.inner.document().line(i))
}
#[unsafe(no_mangle)]
pub extern "C" fn z_note_slice(n: &mut ZNote, a: ZPos, b: ZPos) -> ZText {
    n.buffer = n.inner.document().slice(a.into(), b.into());
    ZText::new(&n.buffer)
}
#[unsafe(no_mangle)]
pub extern "C" fn z_note_block(n: &ZNote, i: usize) -> ZBlock {
    if i >= z_note_line_count(n) {
        return ZBlock::default();
    }
    let b = n.inner.document().block(i);
    let group = n.inner.document().display_math(i);
    ZBlock {
        kind: b.kind as u8,
        level: b.level,
        checked: b.checked,
        quote: b.quote,
        callout: b.callout as u8,
        fold: b.fold as u8,
        prefix: b.prefix,
        first: b.first,
        count: b.count,
        math_first: group.start as u32,
        math_count: group.len() as u32,
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn z_note_spans(n: &mut ZNote, i: usize) -> ZSpans {
    n.spans.clear();
    if i < z_note_line_count(n) {
        n.spans
            .extend(n.inner.document().spans(i).into_iter().map(|s| ZSpan {
                from: s.from,
                to: s.to,
                style: s.style,
            }));
    }
    ZSpans {
        ptr: n.spans.as_ptr(),
        len: n.spans.len(),
    }
}
#[repr(C)]
#[derive(Default)]
pub struct ZLinked {
    target: ZText,
    wiki: bool,
}
#[unsafe(no_mangle)]
pub extern "C" fn z_note_link(n: &mut ZNote, p: ZPos) -> ZLinked {
    if p.line >= z_note_line_count(n) {
        return ZLinked::default();
    }
    let Some(link) = n.inner.document().link(p.line, p.col) else {
        return ZLinked::default();
    };
    n.buffer = link.target;
    ZLinked {
        target: ZText::new(&n.buffer),
        wiki: link.wiki,
    }
}
#[repr(C)]
#[derive(Default)]
pub struct ZProperty {
    name: ZText,
    values: ZText,
    line: u32,
    list: bool,
}
#[unsafe(no_mangle)]
pub extern "C" fn z_note_property_count(n: &mut ZNote) -> usize {
    n.properties = n.inner.document().properties().unwrap_or_default();
    n.properties.len()
}
#[unsafe(no_mangle)]
pub extern "C" fn z_note_property(n: &mut ZNote, i: usize) -> ZProperty {
    let Some(p) = n.properties.get(i) else {
        return ZProperty::default();
    };
    n.buffer = p.values.join("\n");
    ZProperty {
        name: ZText::new(&p.name),
        values: ZText::new(&n.buffer),
        line: p.line as u32,
        list: p.list,
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn z_note_words(n: &ZNote) -> usize {
    n.inner.document().words()
}
#[unsafe(no_mangle)]
pub extern "C" fn z_note_word_batch(n: &ZNote) -> Option<Box<WordBatch>> {
    n.inner.document().word_batch().map(Box::new)
}
#[unsafe(no_mangle)]
pub extern "C" fn z_word_batch_count(batch: &mut WordBatch) {
    batch.count();
}
#[unsafe(no_mangle)]
pub extern "C" fn z_note_accept_words(n: &ZNote, batch: &WordBatch) {
    n.inner.document().accept_words(batch);
}
#[unsafe(no_mangle)]
pub extern "C" fn z_word_batch_close(_: Option<Box<WordBatch>>) {}
#[unsafe(no_mangle)]
pub extern "C" fn z_note_dirty(n: &ZNote) -> bool {
    n.inner.is_dirty()
}
#[unsafe(no_mangle)]
pub extern "C" fn z_note_recovered(n: &ZNote) -> bool {
    n.inner.recovered()
}
#[unsafe(no_mangle)]
pub extern "C" fn z_note_recovery_damaged(n: &ZNote) -> bool {
    n.inner.recovery_damaged()
}
#[unsafe(no_mangle)]
pub extern "C" fn z_note_read_only(n: &ZNote) -> bool {
    n.inner.read_only()
}
#[unsafe(no_mangle)]
pub extern "C" fn z_note_can_undo(n: &ZNote) -> bool {
    n.inner.document().can_undo()
}
#[unsafe(no_mangle)]
pub extern "C" fn z_note_can_redo(n: &ZNote) -> bool {
    n.inner.document().can_redo()
}
#[unsafe(no_mangle)]
pub extern "C" fn z_note_break_undo(n: &mut ZNote) {
    n.inner.break_undo()
}
#[unsafe(no_mangle)]
pub extern "C" fn z_note_undo(n: &mut ZNote) -> ZChange {
    n.inner.undo().map(Into::into).unwrap_or_default()
}
#[unsafe(no_mangle)]
pub extern "C" fn z_note_redo(n: &mut ZNote) -> ZChange {
    n.inner.redo().map(Into::into).unwrap_or_default()
}
#[unsafe(no_mangle)]
pub extern "C" fn z_note_replace(n: &mut ZNote, a: ZPos, b: ZPos, s: ZText) -> ZChange {
    n.inner.replace(a.into(), b.into(), s.text()).into()
}
#[unsafe(no_mangle)]
pub extern "C" fn z_note_bring_back(n: &mut ZNote, version: ZText, change: &mut ZChange) -> bool {
    let done = n.inner.bring_back(version.path());
    *change = done
        .as_ref()
        .map_or(None, |c| *c)
        .map(Into::into)
        .unwrap_or_default();
    result(done.map(|_| true))
}
#[unsafe(no_mangle)]
pub extern "C" fn z_note_copy(from: &ZNote, to: &mut ZNote) -> ZChange {
    let text = from.inner.document().to_bytes();
    let change = to.inner.set_to(&text).ok().flatten();
    change.map(Into::into).unwrap_or_default()
}
#[unsafe(no_mangle)]
pub extern "C" fn z_note_toggle_task(n: &mut ZNote, i: usize) -> ZChange {
    if i >= z_note_line_count(n) {
        return ZChange::default();
    }
    n.inner.toggle_task(i).map(Into::into).unwrap_or_default()
}
#[unsafe(no_mangle)]
pub extern "C" fn z_note_moved(n: &mut ZNote, to: ZText) {
    n.inner.moved(to.path())
}
#[unsafe(no_mangle)]
pub extern "C" fn z_note_journal_error(n: &mut ZNote) -> ZText {
    if let Some(e) = n.inner.journal_error() {
        n.buffer = e;
        ZText::new(&n.buffer)
    } else {
        ZText::default()
    }
}
#[repr(C)]
#[derive(Default)]
pub struct ZOutside {
    kind: u8,
    saved: bool,
    change: ZChange,
    copy: ZText,
}
impl ZNote {
    fn outside(&mut self, event: io::Result<Outside>) -> ZOutside {
        result(event.map(|e| {
            let mut out = ZOutside::default();
            out.kind = match e {
                Outside::Same => 1,
                Outside::Merged(c) => {
                    out.change = c.into();
                    2
                }
                Outside::Conflict { copy } => {
                    self.buffer = copy.to_string_lossy().into_owned();
                    out.copy = ZText::new(&self.buffer);
                    3
                }
                Outside::Missing => 4,
            };
            out
        }))
    }
}
/// Never waits for the disk. `ready` tells when to collect.
#[unsafe(no_mangle)]
pub extern "C" fn z_note_start(n: &mut ZNote, save: bool) {
    n.inner.start(save)
}
#[unsafe(no_mangle)]
pub extern "C" fn z_note_busy(n: &ZNote) -> bool {
    n.inner.busy()
}
#[unsafe(no_mangle)]
pub extern "C" fn z_note_collect(n: &mut ZNote, wait: bool) -> ZOutside {
    let Some(event) = n.inner.collect(wait) else {
        return ZOutside {
            kind: 5,
            ..ZOutside::default()
        };
    };
    let mut out = n.outside(event);
    out.saved = n.inner.saved();
    out
}
#[unsafe(no_mangle)]
pub extern "C" fn z_note_on_ready(
    n: &mut ZNote,
    ready: extern "C" fn(*mut c_void),
    context: *mut c_void,
) {
    let address = context as usize;
    n.inner.on_ready(move || ready(address as *mut c_void));
}

#[unsafe(no_mangle)]
pub extern "C" fn z_note_take_conflict(n: &mut ZNote) -> ZText {
    let Some(path) = n.inner.take_conflict() else {
        return ZText::default();
    };
    n.buffer = path.to_string_lossy().into_owned();
    ZText::new(&n.buffer)
}

#[unsafe(no_mangle)]
pub extern "C" fn z_note_take_removed_version(n: &mut ZNote) -> ZText {
    let Some(path) = n.inner.take_removed_version() else {
        return ZText::default();
    };
    n.buffer = path.to_string_lossy().into_owned();
    ZText::new(&n.buffer)
}

#[unsafe(no_mangle)]
pub extern "C" fn z_note_answered(n: &mut ZNote, version: ZText) {
    n.inner.answered(version.path())
}

#[unsafe(no_mangle)]
pub extern "C" fn z_note_draft_left(n: &ZNote) -> bool {
    n.inner.draft_left()
}

#[unsafe(no_mangle)]
pub extern "C" fn z_history_move(state: ZText, from: ZText, to: ZText) -> bool {
    result(core::move_history(state.path(), from.path(), to.path()).map(|()| true))
}

#[unsafe(no_mangle)]
pub extern "C" fn z_note_saved_versions(
    n: &ZNote,
    visit: extern "C" fn(*mut c_void, ZText),
    context: *mut c_void,
) -> bool {
    result(n.inner.saved_versions().map(|versions| {
        for path in versions {
            visit(context, ZText::new(&path.to_string_lossy()));
        }
        true
    }))
}

pub struct ZDraft(core::Draft);

#[unsafe(no_mangle)]
pub extern "C" fn z_note_recoveries(
    state: ZText,
    visit: extern "C" fn(*mut c_void, Box<ZDraft>, ZText, ZText),
    context: *mut c_void,
) -> bool {
    result(Note::recoveries(state.path()).map(|drafts| {
        for draft in drafts {
            let draft = Box::new(ZDraft(draft));
            let path = draft.0.original.to_string_lossy().into_owned();
            let text = ZText {
                ptr: draft.0.bytes.as_ptr(),
                len: draft.0.bytes.len(),
            };
            visit(context, draft, ZText::new(&path), text);
        }
        true
    }))
}

#[unsafe(no_mangle)]
pub extern "C" fn z_draft_detached(draft: &ZDraft) -> bool {
    draft.0.detached
}

#[unsafe(no_mangle)]
pub extern "C" fn z_draft_close(_: Option<Box<ZDraft>>) {}

#[unsafe(no_mangle)]
pub extern "C" fn z_draft_recover(draft: &ZDraft, destination: ZText) -> bool {
    result(recover(&draft.0, destination.path()).map(|()| true))
}

fn recover(draft: &core::Draft, destination: &Path) -> io::Result<()> {
    let journal = &draft.journal;
    let state = journal
        .parent()
        .and_then(Path::parent)
        .ok_or(io::ErrorKind::InvalidInput)?;
    let name = journal.file_name().ok_or(io::ErrorKind::InvalidInput)?;

    // A view may have opened this note since the user saw the list. Check
    // the snapshot again, then take the same per-journal lock as the core.
    let before = fs::read(journal)?;
    let current = Note::recoveries(state)?
        .into_iter()
        .any(|d| d.journal == *journal && d.original == draft.original && d.bytes == draft.bytes);
    if !current {
        return Err(io::ErrorKind::WouldBlock.into());
    }
    let lock = File::options()
        .read(true)
        .write(true)
        .open(state.join("locks").join(name))?;
    lock.try_lock()?;
    if fs::read(journal)? != before {
        return Err(io::ErrorKind::WouldBlock.into());
    }

    let mut note = File::create_new(destination)?;
    note.write_all(&draft.bytes)?;
    note.sync_all()?;
    #[cfg(unix)]
    File::open(destination.parent().ok_or(io::ErrorKind::InvalidInput)?)?.sync_all()?;

    // Keep even a damaged tail. A failed archive is harmless: the copied
    // note is durable and the original draft will still be offered.
    let archive = state.join("recovered");
    if fs::create_dir_all(&archive).is_ok() {
        let mut path = archive.join(name);
        for i in 1u64.. {
            if !path.exists() {
                let _ = fs::rename(journal, path);
                break;
            }
            path = archive.join(name).with_added_extension(i.to_string());
        }
    }
    Ok(())
}

#[unsafe(no_mangle)]
pub extern "C" fn z_note_disk_change_count(n: &ZNote) -> usize {
    n.inner.disk_changes().len()
}
#[unsafe(no_mangle)]
pub extern "C" fn z_note_disk_change(n: &ZNote, index: usize) -> ZChange {
    n.inner
        .disk_changes()
        .get(index)
        .copied()
        .map(Into::into)
        .unwrap_or_default()
}
#[unsafe(no_mangle)]
pub extern "C" fn z_note_map_position(n: &ZNote, p: ZPos) -> ZPos {
    let mapped = n.inner.map_position(p.into());
    ZPos {
        line: mapped.line,
        col: mapped.col,
    }
}

pub struct ZVault {
    root: PathBuf,
    inner: Vault,
    buffer: String,
    trash: Vec<Trashed>,
}
#[repr(C)]
#[derive(Default)]
pub struct ZEntry {
    path: ZText,
    name: ZText,
    depth: u32,
    is_dir: bool,
    hidden: bool,
}
#[repr(C)]
#[derive(Default)]
pub struct ZTrashed {
    id: ZText,
    name: ZText,
    from: ZText,
    deleted_ms: u64,
}
impl ZVault {
    fn path(&mut self, r: io::Result<PathBuf>) -> ZText {
        result(r.map(|p| {
            self.buffer = p.to_string_lossy().into_owned();
            ZText::new(&self.buffer)
        }))
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn z_vault_open(root: ZText) -> Option<Box<ZVault>> {
    result(Vault::open(root.path()).map(|inner| {
        Some(Box::new(ZVault {
            root: root.path().to_owned(),
            inner,
            buffer: String::new(),
            trash: vec![],
        }))
    }))
}
#[unsafe(no_mangle)]
pub extern "C" fn z_vault_close(_: Option<Box<ZVault>>) {}
#[unsafe(no_mangle)]
pub extern "C" fn z_vault_count(v: &ZVault) -> usize {
    v.inner.entries().len()
}
#[unsafe(no_mangle)]
pub extern "C" fn z_vault_entry(v: &mut ZVault, i: usize) -> ZEntry {
    let Some(e) = v.inner.entries().get(i) else {
        return ZEntry::default();
    };
    let path = e.path.to_str().unwrap_or_else(|| {
        v.buffer = e.path.to_string_lossy().into_owned();
        &v.buffer
    });
    ZEntry {
        path: ZText::new(path),
        name: ZText::new(&e.name),
        depth: e.depth,
        is_dir: e.is_dir,
        hidden: e.hidden,
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn z_vault_refresh(v: &mut ZVault) -> i32 {
    result(v.inner.refresh().map(|changed| 1 + i32::from(changed)))
}
#[unsafe(no_mangle)]
pub extern "C" fn z_vault_check_name(v: &ZVault, dir: ZText, name: ZText) -> u8 {
    match v.inner.check_name(dir.path(), name.text()) {
        Ok(()) => 0,
        Err(NameError::Empty) => 1,
        Err(NameError::Reserved) => 2,
        Err(NameError::Taken) => 3,
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn z_vault_fold(v: &mut ZVault, s: ZText) -> ZText {
    v.buffer = core::fold(s.text());
    ZText::new(&v.buffer)
}
#[unsafe(no_mangle)]
pub extern "C" fn z_vault_new_note(v: &mut ZVault, dir: ZText, name: ZText) -> ZText {
    let r = v.inner.new_note(dir.path(), name.text());
    v.path(r)
}
#[unsafe(no_mangle)]
pub extern "C" fn z_vault_new_folder(v: &mut ZVault, dir: ZText, name: ZText) -> ZText {
    let r = v.inner.new_folder(dir.path(), name.text());
    v.path(r)
}
#[unsafe(no_mangle)]
pub extern "C" fn z_vault_hide(v: &mut ZVault, path: ZText, yes: bool) -> bool {
    result(v.inner.hide(path.path(), yes).map(|()| {
        let root = v.root.clone();
        // Republishing a large folder must not block the editor.
        let _ = std::thread::Builder::new().spawn(move || {
            if zehin_memory::asked(&root)
                && let Ok(state) = zehin_memory::state()
                && let Ok(mut m) = zehin_memory::Memory::open(&state, &root)
                && let Err(e) = m.refresh_visibility()
            {
                zehin_memory::report(&m.dir, &e);
            }
        });
        true
    }))
}
#[unsafe(no_mangle)]
pub extern "C" fn z_vault_rename(v: &mut ZVault, path: ZText, name: ZText) -> ZText {
    let r = v.inner.rename(path.path(), name.text());
    v.path(r)
}
#[unsafe(no_mangle)]
pub extern "C" fn z_vault_move_to(v: &mut ZVault, path: ZText, dir: ZText) -> ZText {
    let r = v.inner.move_to(path.path(), dir.path());
    v.path(r)
}
#[unsafe(no_mangle)]
pub extern "C" fn z_vault_trash(v: &mut ZVault, path: ZText) -> ZTrashed {
    result(v.inner.trash(path.path()).map(|e| {
        v.trash = vec![e];
        z_vault_trashed(v, 0)
    }))
}
#[unsafe(no_mangle)]
pub extern "C" fn z_vault_trash_count(v: &mut ZVault) -> usize {
    v.trash = v.inner.trashed();
    v.trash.len()
}
#[unsafe(no_mangle)]
pub extern "C" fn z_vault_trashed(v: &mut ZVault, i: usize) -> ZTrashed {
    let Some(e) = v.trash.get(i) else {
        return ZTrashed::default();
    };
    v.buffer = e.from.to_string_lossy().into_owned();
    ZTrashed {
        id: ZText::new(&e.id),
        name: ZText::new(&e.name),
        from: ZText::new(&v.buffer),
        deleted_ms: e
            .deleted
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64,
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn z_vault_restore(v: &mut ZVault, id: ZText) -> ZText {
    let r = v.inner.restore(id.text());
    v.path(r)
}
#[unsafe(no_mangle)]
pub extern "C" fn z_vault_erase(v: &mut ZVault, id: ZText) -> bool {
    result(v.inner.erase(id.text()).map(|()| true))
}

pub struct ZWatch {
    _watch: Watch,
}
#[unsafe(no_mangle)]
pub extern "C" fn z_watch_open(
    root: ZText,
    callback: extern "C" fn(*mut c_void, *const ZText, usize),
    context: *mut c_void,
) -> Option<Box<ZWatch>> {
    let address = context as usize;
    result(
        core::watch(root.path(), move |paths| {
            let names: Vec<_> = paths.iter().map(|p| p.to_string_lossy()).collect();
            let texts: Vec<_> = names.iter().map(|s| ZText::new(s)).collect();
            callback(address as *mut c_void, texts.as_ptr(), texts.len());
        })
        .map(|w| Some(Box::new(ZWatch { _watch: w }))),
    )
}
#[unsafe(no_mangle)]
pub extern "C" fn z_watch_close(_: Option<Box<ZWatch>>) {}

mod memory;
mod search;

#[repr(C)]
#[derive(Default)]
pub struct ZAnswer {
    text: ZText,
    ok: bool,
}
thread_local! {static ANSWER:RefCell<String>=const { RefCell::new(String::new()) };}

/// The first day of a folder. The question and the answer are JSON, as in
/// `setup::Wish` and `setup::Offer`. Without `accept` nothing is written, and
/// with it the answer is the note to show first.
#[unsafe(no_mangle)]
pub extern "C" fn z_first_day(wish: ZText, accept: bool) -> ZAnswer {
    let ask = || -> std::io::Result<String> {
        let wish = serde_json::from_str(wish.text())?;
        let state = zehin_memory::state()?;
        if accept {
            return zehin_agent::setup::accept(&state, &wish);
        }
        Ok(serde_json::to_string(&zehin_agent::setup::offer(
            &state, &wish,
        )?)?)
    };
    let Some(text) = result(ask().map(Some)) else {
        return ZAnswer::default();
    };
    ANSWER.with_borrow_mut(|s| *s = text);
    ANSWER.with_borrow(|s| ZAnswer {
        text: ZText::new(s),
        ok: true,
    })
}

/// Whether agents ask this folder for notes.
#[unsafe(no_mangle)]
pub extern "C" fn z_agents_ask(root: ZText) -> bool {
    zehin_memory::asked(root.path())
}
/// Whether the owner's rules, or the note about them, are in a folder.
#[unsafe(no_mangle)]
pub extern "C" fn z_agents_need(root: ZText, folder: ZText) -> bool {
    zehin_memory::matters(root.path(), folder.path())
}

/// Rust reads the native command line, including UTF-16 on Windows.
/// A negative result leaves folder opening to the graphical application.
#[unsafe(no_mangle)]
pub extern "C" fn z_command() -> i32 {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|s| zehin_agent::known(&s.to_string_lossy()))
    {
        zehin_agent::main_entry()
    } else {
        -1
    }
}
