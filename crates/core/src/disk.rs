// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use tempfile::NamedTempFile;

pub(crate) fn fit(stem: &str, tail: &str) -> String {
    let limit = 255usize.saturating_sub(tail.len());
    format!(
        "{}{tail}",
        &stem[..stem.floor_char_boundary(limit.min(stem.len()))]
    )
}

pub fn key(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325u64, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
    })
}

// A Linux read lease fails with EAGAIN while *any* writable handle
// exists, including one inherited from a shell redirection. Hold it
// only while reading. Closing the descriptor releases it.
#[cfg(target_os = "linux")]
fn busy(file: &File) -> bool {
    use linux_raw_sys::general::{F_SETLEASE, F_SETSIG, SIGURG};
    use std::os::fd::AsRawFd;
    let fd = file.as_raw_fd();
    // SAFETY: fd stays open, and both commands take integer arguments.
    // SIGURG is ignored by default, unlike the default lease signal SIGIO.
    unsafe {
        if libc::fcntl(fd, F_SETSIG as i32, SIGURG as i32) < 0 {
            return false;
        }
        libc::fcntl(fd, F_SETLEASE as i32, libc::F_RDLCK) < 0
            && io::Error::last_os_error().kind() == io::ErrorKind::WouldBlock
    }
}

pub(crate) fn snapshot(path: &Path) -> io::Result<Option<Vec<u8>>> {
    let mut options = File::options();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(1 | 4);
    }
    let mut f = match options.open(path) {
        #[cfg(windows)]
        Err(e) if e.raw_os_error() == Some(32) => return Ok(None),
        other => other?,
    };
    #[cfg(target_os = "linux")]
    if busy(&f) {
        return Ok(None);
    }
    let mut bytes = Vec::new();
    f.read_to_end(&mut bytes)?;
    Ok(Some(bytes))
}

// A writer that is about to finish is worth a short wait: afterwards there is
// a whole text to work with. None if it keeps the file open.
pub(crate) fn settled(path: &Path, patience: Duration) -> io::Result<Option<Vec<u8>>> {
    let until = Instant::now() + patience;
    loop {
        let seen = snapshot(path)?;
        if seen.is_some() || Instant::now() >= until {
            return Ok(seen);
        }
        std::thread::sleep(Duration::from_millis(4));
    }
}

/// For threads that work for the disk. Waking one of them must not push the
/// thread that is typing off its processor.
pub(crate) fn stay_behind() {
    // SAFETY: only the calling thread changes. Failure costs some latency.
    #[cfg(target_os = "linux")]
    unsafe {
        let mut param: libc::sched_param = std::mem::zeroed();
        param.sched_priority = 0;
        libc::sched_setscheduler(0, libc::SCHED_BATCH, &param);
    }
}

pub(crate) fn sync_parent(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    if let Err(e) = File::open(parent(path))?.sync_all()
        && !unsupported(&e)
    {
        return Err(e);
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

fn parent(path: &Path) -> &Path {
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

fn destination(path: &Path) -> io::Result<PathBuf> {
    if path.is_symlink() {
        let mut p = path.to_owned();
        for _ in 0..40 {
            if !p.is_symlink() {
                return Ok(p);
            }
            p = parent(&p).join(fs::read_link(&p)?);
        }
        Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Too many symbolic links",
        ))
    } else {
        Ok(path.to_owned())
    }
}

fn stage(
    path: &Path,
    prefix: &str,
    write: impl FnOnce(&mut File) -> io::Result<()>,
) -> io::Result<NamedTempFile> {
    let mut builder = tempfile::Builder::new();
    builder.prefix(prefix);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if prefix != ".zehin-" && !path.exists() {
            builder.permissions(fs::Permissions::from_mode(0o666));
        }
    }
    let mut tmp = builder.tempfile_in(parent(path))?;
    write(tmp.as_file_mut())?;
    match fs::metadata(path) {
        Ok(meta) => {
            #[cfg(unix)]
            {
                use std::os::unix::fs::{MetadataExt, fchown};
                let temp_meta = tmp.as_file().metadata()?;
                if meta.uid() != temp_meta.uid() {
                    // Replacing someone else's shared file would take ownership.
                    return Err(io::ErrorKind::PermissionDenied.into());
                }
                if meta.gid() != temp_meta.gid() {
                    fchown(tmp.as_file(), None, Some(meta.gid()))?;
                }
            }
            #[cfg(windows)]
            if meta.permissions().readonly() {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            tmp.as_file().set_permissions(meta.permissions())?;
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => (),
        Err(e) => return Err(e),
    }
    tmp.as_file().sync_all()?;
    Ok(tmp)
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let dest = destination(path)?;
    stage(
        &dest,
        if is_note(path) { ".copy-" } else { ".zehin-" },
        |f| f.write_all(bytes),
    )?
    .persist(&dest)?;
    sync_parent(&dest)
}

pub(crate) fn create_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    install_new(
        stage(
            path,
            if is_note(path) { ".copy-" } else { ".zehin-" },
            |f| f.write_all(bytes),
        )?,
        path,
    )?;
    sync_parent(path)
}

pub(crate) fn archive(path: &Path, label: &str, bytes: &[u8]) -> io::Result<()> {
    for n in 1u64.. {
        let mut name = path.as_os_str().to_owned();
        name.push(format!(".{label}"));
        if n > 1 {
            name.push(format!(".{n}"))
        }
        match create_atomic(Path::new(&name), bytes) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            result => return result,
        }
    }
    unreachable!()
}

fn is_note(p: &Path) -> bool {
    p.extension().is_some_and(|s| s.eq_ignore_ascii_case("md"))
}

pub(crate) fn outside_copy(path: &Path, bytes: &[u8]) -> io::Result<PathBuf> {
    outside_path(path, |dest| create_atomic(dest, bytes))
}

fn outside_path(path: &Path, mut put: impl FnMut(&Path) -> io::Result<()>) -> io::Result<PathBuf> {
    let date = jiff::Zoned::now().strftime("%Y-%m-%d %H.%M").to_string();
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    for n in 1u64.. {
        let suffix = if n == 1 {
            String::new()
        } else {
            format!(" {n}")
        };
        let dest = path.with_file_name(fit(&stem, &format!(" (outside change {date}){suffix}.md")));
        match put(&dest) {
            Ok(()) => return Ok(dest),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    unreachable!()
}

pub enum Swap {
    Done,
    /// The file was no longer the expected one. Nothing was touched.
    Raced,
    /// The new text is in place, but somebody had written to the file in the
    /// last moment, or the old one could not be removed. The displaced file
    /// waits under its swap name.
    Displaced,
}

pub fn replace_checked(
    path: &Path,
    expected: Option<&[u8]>,
    write: impl FnOnce(&mut File) -> io::Result<()>,
    // Runs when the new text is on disk but not yet in place.
    ready: impl FnOnce() -> io::Result<()>,
) -> io::Result<Swap> {
    replace(path, expected, swap_prefix, write, ready)
}

/// For a writer that can be killed while the note is open in the app. What
/// it leaves behind has a name of its own: the app would take it for a newer
/// edit by another program. Clean up with `settle_entry`.
pub fn replace_entry(path: &Path, expected: Option<&[u8]>, bytes: &[u8]) -> io::Result<Swap> {
    let write = |f: &mut File| f.write_all(bytes);
    replace(path, expected, entry_prefix, write, || Ok(()))
}

/// Remove what an earlier `replace_entry` left. A file that is not `ours`, or
/// that another program still has open for writing, holds somebody's edit from
/// the last moment and becomes visible.
pub fn settle_entry(path: &Path, ours: impl Fn(&[u8]) -> bool) -> io::Result<()> {
    let dest = destination(path)?;
    for file in beside(&dest, &entry_prefix(&dest))? {
        if settled(&file, Duration::from_millis(250))?.is_some_and(|left| ours(&left)) {
            fs::remove_file(file)?
        } else {
            promote(&dest, &file)?;
        }
    }
    Ok(())
}

fn replace(
    path: &Path,
    expected: Option<&[u8]>,
    prefix: fn(&Path) -> String,
    write: impl FnOnce(&mut File) -> io::Result<()>,
    ready: impl FnOnce() -> io::Result<()>,
) -> io::Result<Swap> {
    let dest = destination(path)?;
    let prefix = prefix(&dest);
    let tmp = stage(&dest, &prefix, write);
    ready()?;
    let tmp = tmp?;
    let Some(expected) = expected else {
        return match install_new(tmp, &dest) {
            Ok(()) => sync_parent(&dest).map(|()| Swap::Done),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Ok(Swap::Raced),
            Err(e) => Err(e),
        };
    };
    // Syncing the new text takes long enough for another program to save.
    match snapshot(&dest) {
        Ok(Some(bytes)) if bytes == expected => (),
        Ok(_) => return Ok(Swap::Raced),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Swap::Raced),
        Err(e) => return Err(e),
    }
    #[cfg(test)]
    if let Some(hook) = BEFORE_SWAP.take() {
        hook()
    }
    let mut staged = tmp.into_temp_path();
    let old = match exchange(&staged, &dest) {
        Ok(old) => old,
        Err(e) if unsupported(&e) => {
            // Plain rename cannot check the destination atomically. A writer
            // can still win the gap between the last read and this rename.
            staged.persist(&dest)?;
            sync_parent(&dest)?;
            return Ok(Swap::Done);
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Swap::Raced),
        Err(e) => return Err(e),
    };
    staged.disable_cleanup(true);
    #[cfg(test)]
    if let Some(hook) = AFTER_SWAP.take() {
        hook()
    }
    sync_parent(&dest)?;
    if snapshot(&old).is_ok_and(|b| b.as_deref() == Some(expected)) && fs::remove_file(old).is_ok()
    {
        return Ok(Swap::Done);
    }
    Ok(Swap::Displaced)
}

// Only for writable files whose directory forbids creating a sibling.
// Keep the preimage in state until the write has reached disk. The new
// text is still in the recovery journal throughout.
pub(crate) fn write_in_place(
    path: &Path,
    state: &Path,
    expected: &[u8],
    bytes: &[u8],
) -> io::Result<()> {
    use std::io::{Seek, SeekFrom};
    let mut file = File::options().read(true).write(true).open(path)?;
    let mut current = Vec::new();
    file.read_to_end(&mut current)?;
    if current != expected {
        return Err(io::ErrorKind::WouldBlock.into());
    }
    let mut backup = tempfile::Builder::new()
        .prefix("before-write-")
        .tempfile_in(state)?;
    backup.write_all(&current)?;
    backup.as_file().sync_all()?;
    let (_, backup) = backup.keep()?;
    sync_parent(&backup)?;
    file.rewind()?;
    let mut check = Vec::new();
    file.read_to_end(&mut check)?;
    if check != current {
        return Err(io::ErrorKind::WouldBlock.into());
    }
    let write = |file: &mut File, data: &[u8]| -> io::Result<()> {
        file.seek(SeekFrom::Start(0))?;
        file.write_all(data)?;
        file.set_len(data.len() as u64)?;
        file.sync_all()
    };
    if let Err(e) = write(&mut file, bytes) {
        let _ = write(&mut file, &current);
        return Err(e);
    }
    fs::remove_file(backup)
}

fn swap_prefix(dest: &Path) -> String {
    format!(
        ".zehin-swap-{:016x}-",
        key(dest.file_name().unwrap_or_default().as_encoded_bytes())
    )
}

fn entry_prefix(dest: &Path) -> String {
    swap_prefix(dest).replace("-swap-", "-entry-")
}

// Keep the inode itself, not a snapshot of a writer's first chunk.
pub(crate) fn promote(path: &Path, old: &Path) -> io::Result<PathBuf> {
    let target = outside_path(path, |dest| rename_new(old, dest))?;
    sync_parent(&target)?;
    Ok(target)
}

pub(crate) fn displaced(path: &Path) -> io::Result<Vec<PathBuf>> {
    let dest = destination(path)?;
    beside(&dest, &swap_prefix(&dest))
}

fn beside(dest: &Path, prefix: &str) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for e in fs::read_dir(parent(dest))? {
        let e = e?;
        if e.file_name()
            .as_encoded_bytes()
            .starts_with(prefix.as_bytes())
            && e.file_type()?.is_file()
        {
            files.push(e.path());
        }
    }
    files.sort_unstable();
    Ok(files)
}

/// What an interrupted save has left beside a note belongs to it under its new
/// name as well.
pub(crate) fn follow(from: &Path, to: &Path) {
    let prefix = swap_prefix(from).len();
    for file in displaced(from).unwrap_or_default() {
        let name = file.file_name().and_then(|n| n.to_str());
        if let Some(rest) = name.and_then(|n| n.get(prefix..)) {
            let _ = fs::rename(&file, to.with_file_name(swap_prefix(to) + rest));
        }
    }
}

#[cfg(test)]
type Hook = Box<dyn FnOnce()>;
#[cfg(test)]
thread_local! {
    pub(crate) static BEFORE_SWAP: std::cell::Cell<Option<Hook>> = const { std::cell::Cell::new(None) };
    pub(crate) static AFTER_SWAP: std::cell::Cell<Option<Hook>> = const { std::cell::Cell::new(None) };
}
#[cfg(all(test, target_os = "linux"))]
thread_local! {static REFUSE_RENAME:std::cell::Cell<Option<i32>>=const{std::cell::Cell::new(None)};}

fn unsupported(err: &io::Error) -> bool {
    if matches!(
        err.kind(),
        io::ErrorKind::Unsupported | io::ErrorKind::InvalidInput
    ) {
        return true;
    }
    #[cfg(any(target_os = "linux", target_vendor = "apple"))]
    if let Some(code) = err.raw_os_error() {
        use rustix::io::Errno;
        return [Errno::NOSYS, Errno::OPNOTSUPP, Errno::INVAL]
            .iter()
            .any(|e| e.raw_os_error() == code);
    }
    #[cfg(windows)]
    if matches!(err.raw_os_error(), Some(1 | 50 | 120)) {
        return true;
    }
    false
}

#[cfg(any(target_os = "linux", target_vendor = "apple"))]
fn rename_flag(from: &Path, to: &Path, flags: rustix::fs::RenameFlags) -> io::Result<()> {
    use rustix::fs::{CWD, renameat_with};
    #[cfg(all(test, target_os = "linux"))]
    if let Some(code) = REFUSE_RENAME.get() {
        return Err(io::Error::from_raw_os_error(code));
    }
    Ok(renameat_with(CWD, from, CWD, to, flags)?)
}

pub(crate) fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    #[cfg(any(target_os = "linux", target_vendor = "apple"))]
    let result = rename_flag(from, to, rustix::fs::RenameFlags::NOREPLACE);
    #[cfg(windows)]
    let result = {
        use windows_sys::Win32::Storage::FileSystem::MoveFileExW;
        let (a, b) = (wide(from), wide(to));
        // SAFETY: the terminated paths live through the call.
        if unsafe { MoveFileExW(a.as_ptr(), b.as_ptr(), 0) } == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    };
    #[cfg(not(any(target_os = "linux", target_vendor = "apple", windows)))]
    let result = Err(io::Error::from(io::ErrorKind::Unsupported));
    if let Err(e) = &result
        && unsupported(e)
    {
        // Do not follow dangling links. On older filesystems a new entry
        // can still appear between this check and the rename.
        match to.symlink_metadata() {
            Err(e) if e.kind() == io::ErrorKind::NotFound => fs::rename(from, to),
            Err(e) => Err(e),
            Ok(_) => Err(io::ErrorKind::AlreadyExists.into()),
        }
    } else {
        result
    }
}

pub(crate) fn install_new(tmp: NamedTempFile, to: &Path) -> io::Result<()> {
    let mut staged = tmp.into_temp_path();
    #[cfg(windows)]
    clear_temporary(&staged)?;
    rename_new(&staged, to)?;
    staged.disable_cleanup(true);
    Ok(())
}

#[cfg(any(target_os = "linux", target_vendor = "apple"))]
fn exchange(tmp: &Path, dest: &Path) -> io::Result<PathBuf> {
    rename_flag(tmp, dest, rustix::fs::RenameFlags::EXCHANGE)?;
    Ok(tmp.to_owned())
}

#[cfg(windows)]
fn clear_temporary(path: &Path) -> io::Result<()> {
    use windows_sys::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_NORMAL, SetFileAttributesW};
    // SAFETY: wide returns a terminated path valid throughout the call.
    if unsafe { SetFileAttributesW(wide(path).as_ptr(), FILE_ATTRIBUTE_NORMAL) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(windows)]
fn wide(p: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    p.as_os_str().encode_wide().chain([0]).collect()
}

#[cfg(windows)]
fn exchange(tmp: &Path, dest: &Path) -> io::Result<PathBuf> {
    use windows_sys::Win32::Storage::FileSystem::ReplaceFileW;
    let old = tmp.with_extension("previous");
    clear_temporary(tmp)?;
    let (target, new, backup) = (wide(dest), wide(tmp), wide(&old));
    // SAFETY: all path buffers are NUL-terminated and live until the call returns.
    let ok = unsafe {
        ReplaceFileW(
            target.as_ptr(),
            new.as_ptr(),
            backup.as_ptr(),
            0,
            std::ptr::null(),
            std::ptr::null(),
        )
    };
    if ok == 0 {
        let e = io::Error::last_os_error();
        if e.raw_os_error() == Some(1177) {
            rename_new(&old, dest)?
        }
        return Err(e);
    }
    Ok(old)
}

#[cfg(not(any(target_os = "linux", target_vendor = "apple", windows)))]
fn exchange(_tmp: &Path, _dest: &Path) -> io::Result<PathBuf> {
    Err(io::ErrorKind::Unsupported.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn replace(
        path: &Path,
        expected: Option<&[u8]>,
        write: impl FnOnce(&mut File) -> io::Result<()>,
    ) -> io::Result<Swap> {
        replace_checked(path, expected, write, || Ok(()))
    }

    #[test]
    fn an_edit_during_fsync_is_preserved() {
        let dir = crate::test_dir();
        let p = dir.path().join("a.md");
        fs::write(&p, "old").unwrap();
        let swap = replace(&p, Some(b"old"), |f| {
            f.write_all(b"mine")?;
            write_atomic(&p, b"theirs")
        });
        assert!(matches!(swap, Ok(Swap::Raced)));
        assert_eq!(fs::read(&p).unwrap(), b"theirs");
        assert!(displaced(&p).unwrap().is_empty());
    }

    #[test]
    fn an_edit_in_the_last_moment_is_preserved() {
        let dir = crate::test_dir();
        let p = dir.path().join("a.md");
        fs::write(&p, "old").unwrap();
        let q = p.clone();
        BEFORE_SWAP.set(Some(Box::new(move || fs::write(q, "theirs").unwrap())));
        let swap = replace(&p, Some(b"old"), |f| f.write_all(b"mine"));
        assert!(matches!(swap, Ok(Swap::Displaced)));
        assert_eq!(fs::read(&p).unwrap(), b"mine");
        let copy = promote(&p, &displaced(&p).unwrap()[0]).unwrap();
        assert_eq!(fs::read(copy).unwrap(), b"theirs");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn filesystems_without_rename_flags_or_hard_links() {
        use crate::{Note, Outside, Pos, Vault};
        use rustix::io::Errno;
        for code in [Errno::INVAL, Errno::NOSYS, Errno::OPNOTSUPP] {
            REFUSE_RENAME.set(Some(code.raw_os_error()));
            let dir = crate::test_dir();
            let root = dir.path();
            let mut vault = Vault::open(root).unwrap();
            let original = vault.new_note(Path::new(""), "A").unwrap();
            let p = root.join(&original);
            let mut note = Note::open(&p, root).unwrap();
            note.replace(Pos::default(), Pos::default(), "ş");
            assert!(note.journal_error().is_none());
            assert_eq!(note.save().unwrap(), Outside::Same);
            let taken = root.join("taken.md");
            fs::write(&taken, "other").unwrap();
            assert!(vault.rename(&original, "taken").is_err());
            assert_eq!(fs::read(&taken).unwrap(), b"other");
            let renamed = vault.rename(&original, "B").unwrap();
            let deleted = vault.trash(&renamed).unwrap();
            let restored = root.join(vault.restore(&deleted.id).unwrap());
            assert_eq!(fs::read_to_string(&restored).unwrap(), "ş");
            let raced = replace(&restored, Some("ş".as_bytes()), |f| {
                fs::write(&restored, b"outside")?;
                f.write_all(b"mine")
            });
            assert!(matches!(raced, Ok(Swap::Raced)));
            assert_eq!(fs::read(&restored).unwrap(), b"outside");
            let taken = replace(&restored, None, |f| f.write_all(b"unexpected"));
            assert!(matches!(taken, Ok(Swap::Raced)));
            assert_eq!(fs::read(&restored).unwrap(), b"outside");
            let swap = replace(&restored, Some(b"outside"), |f| f.write_all(b"mine"));
            assert!(matches!(swap, Ok(Swap::Done)));
            assert_eq!(fs::read(&restored).unwrap(), b"mine");
            REFUSE_RENAME.set(None);
        }
    }

    #[test]
    fn displaced_inode_survives_a_restart_before_the_conflict_notification() {
        let dir = crate::test_dir();
        let p = dir.path().join("a.md");
        fs::write(&p, b"mine").unwrap();
        let displaced = p.with_file_name(swap_prefix(&p) + "interrupted");
        fs::write(&displaced, b"outside").unwrap();
        let mut vault = crate::Vault::open(dir.path()).unwrap();
        let p = p.with_file_name(vault.rename("a.md".as_ref(), "b").unwrap());
        let mut n = crate::Note::open(&p, dir.path()).unwrap();
        let crate::Outside::Conflict { copy } = n.check_disk().unwrap() else {
            panic!()
        };
        assert_eq!(fs::read(copy).unwrap(), b"outside");
        assert_eq!(fs::read(p).unwrap(), b"mine");
    }

    // The program ends in the middle of a save, before the old file is gone.
    // Another program may keep it as a backup.
    #[test]
    fn words_typed_during_an_interrupted_save_return_to_the_note() {
        let dir = crate::test_dir();
        let p = dir.path().join("a.md");
        for left in [swap_prefix(&p) + "interrupted", "a.md~".into()] {
            fs::write(&p, "one\n\ntwo\n").unwrap();
            let mut n = crate::Note::open(&p, dir.path()).unwrap();
            for (line, text) in [(0, "saved "), (2, "typed meanwhile ")] {
                let at = crate::Pos { line, col: 0 };
                n.replace(at, at, text);
            }
            drop(n);
            fs::rename(&p, p.with_file_name(left)).unwrap();
            fs::write(&p, "saved one\n\ntwo\n").unwrap();
            let mut n = crate::Note::open(&p, dir.path()).unwrap();
            assert_eq!(n.save().unwrap(), crate::Outside::Same);
            assert_eq!(fs::read(&p).unwrap(), b"saved one\n\ntyped meanwhile two\n");
            assert!(crate::Note::recoveries(dir.path()).unwrap().is_empty());
        }
    }

    // Another program has the note open during the swap and writes after it.
    #[cfg(target_os = "linux")]
    #[test]
    fn settling_waits_for_a_program_that_is_still_writing() {
        use std::{thread::sleep, time::Duration};
        for wait in [20, 400] {
            let dir = crate::test_dir();
            let p = dir.path().join("a.md");
            fs::write(&p, b"mine").unwrap();
            let left = p.with_file_name(entry_prefix(&p) + "left");
            fs::write(&left, b"old").unwrap();
            let mut writer = File::options().append(true).open(&left).unwrap();
            let other = std::thread::spawn(move || {
                sleep(Duration::from_millis(wait));
                writer.write_all(b" and theirs").unwrap()
            });
            settle_entry(&p, |left| b"old".starts_with(left)).unwrap();
            other.join().unwrap();
            let texts = fs::read_dir(dir.path())
                .unwrap()
                .map(|e| fs::read(e.unwrap().path()).unwrap())
                .collect::<Vec<_>>();
            assert!(texts.contains(&b"old and theirs".to_vec()), "{wait}");
            assert_eq!(fs::read(&p).unwrap(), b"mine");
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_writer_opened_during_staging_keeps_its_inode() {
        let dir = crate::test_dir();
        let p = dir.path().join("a.md");
        fs::write(&p, b"old").unwrap();
        use std::sync::mpsc;
        let mut writer = None;
        let swap = replace(&p, Some(b"old"), |tmp| {
            tmp.write_all(b"mine")?;
            writer = Some(File::options().append(true).open(&p)?);
            Ok(())
        });
        assert!(matches!(swap, Ok(Swap::Raced)));
        drop(writer);
        // The same between the last look and the swap.
        let (tx, rx) = mpsc::channel();
        let q = p.clone();
        BEFORE_SWAP.set(Some(Box::new(move || {
            tx.send(File::options().append(true).open(q).unwrap())
                .unwrap()
        })));
        let swap = replace(&p, Some(b"old"), |tmp| tmp.write_all(b"mine"));
        assert!(matches!(swap, Ok(Swap::Displaced)));
        let copy = promote(&p, &displaced(&p).unwrap()[0]).unwrap();
        rx.recv().unwrap().write_all(b" plus tail").unwrap();
        assert_eq!(fs::read(copy).unwrap(), b"old plus tail");
        assert_eq!(fs::read(p).unwrap(), b"mine");
    }
}
