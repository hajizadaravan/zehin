// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A copy of the recovery journal that never waits for a disk.
//!
//! A write to an ordinary file can stall for as long as another file on the
//! same volume is being synced. The per-user runtime folder is kept in memory
//! on Linux, so a write there takes microseconds and still outlives the
//! process. Elsewhere the copy lies beside the journal and is never synced.

use crate::{disk, journal::Header};
use serde::Deserialize;
use std::{
    ffi::{OsStr, OsString},
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

/// Which of two copies is newer: first by revision, then by finished records.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Age(u64, usize);

#[derive(Deserialize)]
struct Cleared {
    cleared: u64,
}

/// Says that the journal of an older revision is no longer needed.
pub(crate) fn cleared(revision: u64) -> Vec<u8> {
    format!("{{\"cleared\":{revision}}}\n").into_bytes()
}

// None for anything without a readable first line, which is all a power cut
// may leave of a file that was never synced.
fn age(bytes: &[u8]) -> Option<(Age, bool)> {
    let records = bytes.iter().filter(|b| **b == b'\n').count();
    let first = &bytes[..bytes.iter().position(|b| *b == b'\n')?];
    if let Ok(Cleared { cleared }) = serde_json::from_slice(first) {
        return Some((Age(cleared, records), true));
    }
    let header: Header = serde_json::from_slice(first).ok()?;
    Some((Age(header.revision, records), false))
}

// The best place first. All of them are searched when a journal is opened:
// the program may have been started without a runtime folder last time.
fn folders(state: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    #[cfg(target_os = "linux")]
    if let Some(runtime) = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from)
        && runtime.is_absolute()
        && rustix::fs::statfs(&runtime)
            .is_ok_and(|s| i128::from(s.f_type) == i128::from(linux_raw_sys::general::TMPFS_MAGIC))
    {
        let state = fs::canonicalize(state).unwrap_or_else(|_| state.to_owned());
        let key = disk::key(state.as_os_str().as_encoded_bytes());
        found.push(runtime.join("zehin").join(format!("{key:016x}")));
    }
    found.push(state.join("live"));
    found
}

fn create(path: &Path) -> io::Result<File> {
    let dir = path.parent().unwrap();
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
        builder.mode(0o700);
        options.mode(0o600);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // Keep it in the cache instead of writing it out.
        options.attributes(windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_TEMPORARY);
    }
    options.open(path).or_else(|_| {
        builder.create(dir)?;
        options.open(path)
    })
}

pub(crate) struct Live {
    folders: Vec<PathBuf>,
    name: OsString,
    file: Option<(File, u64)>,
}

impl Live {
    pub fn new(state: &Path, name: &OsStr) -> Self {
        Self {
            folders: folders(state),
            name: name.to_owned(),
            file: None,
        }
    }

    /// Journals with a live copy, whether or not they also have a file.
    pub fn names(state: &Path) -> impl Iterator<Item = OsString> {
        folders(state)
            .into_iter()
            .filter_map(|dir| fs::read_dir(dir).ok())
            .flat_map(|entries| entries.flatten().map(|e| e.file_name()))
            .filter(|name| name.as_encoded_bytes().ends_with(b".jsonl"))
    }

    pub fn replace(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.file = None;
        let mut result = Err(io::ErrorKind::NotFound.into());
        for dir in &self.folders {
            let path = dir.join(&self.name);
            let next = path.with_added_extension("new");
            result = create(&next).and_then(|mut file| {
                file.write_all(bytes)?;
                fs::rename(&next, &path)?;
                Ok(file)
            });
            match result {
                Ok(file) => {
                    self.file = Some((file, bytes.len() as u64));
                    return Ok(());
                }
                Err(_) => drop(fs::remove_file(&next)),
            }
        }
        result.map(drop)
    }

    pub fn append(&mut self, bytes: &[u8]) -> io::Result<()> {
        let Some((file, len)) = &mut self.file else {
            return Err(io::ErrorKind::NotFound.into());
        };
        if let Err(e) = file.write_all(bytes) {
            // Half a record would pass for a damaged journal.
            let _ = file.set_len(*len);
            self.file = None;
            return Err(e);
        }
        *len += bytes.len() as u64;
        Ok(())
    }

    pub fn remove(&mut self) {
        self.file = None;
        for dir in &self.folders {
            if fs::remove_file(dir.join(&self.name)).is_ok() {
                // Fails while other notes are using it.
                let _ = fs::remove_dir(dir);
            }
        }
    }

    /// Bring the file up to date after a crash. Returns the newer text if
    /// the file cannot take it; the live copy stays in that case.
    pub fn settle(&mut self, file: &Path) -> Option<Vec<u8>> {
        let copies = self.folders.iter().filter_map(|dir| {
            let bytes = fs::read(dir.join(&self.name)).ok()?;
            Some((age(&bytes)?, bytes))
        });
        let ((live, cleared), bytes) = copies.max_by_key(|copy| copy.0.0)?;
        let known = fs::read(file).ok();
        let current = known.as_deref().and_then(age);
        if current.is_none_or(|(disk, _)| disk < live) {
            let done = if file.is_symlink() {
                Err(io::ErrorKind::InvalidInput.into())
            } else if !cleared {
                fs::create_dir_all(file.parent().unwrap())
                    .and_then(|()| disk::write_atomic(file, &bytes))
            } else if current.is_some() {
                fs::remove_file(file).and_then(|()| disk::sync_parent(file))
            } else {
                Ok(())
            };
            if done.is_err() {
                return (!cleared).then_some(bytes);
            }
        }
        self.remove();
        None
    }
}
