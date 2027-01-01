// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Independent, immutable files. A reader keeps its handle across another
// process's atomic replacement. A save rewrites only the affected group.
use super::{
    links::{self, Reference},
    query::words,
};
use crate::{Document, Kind, disk, fold};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs::{self, File},
    io::{self, Read, Seek, SeekFrom, Write},
    path::Path,
    time::SystemTime,
};
use tempfile::NamedTempFile;

const VERSION: &[u8] = b"Zehin search 1\n";

#[derive(Serialize, Deserialize, PartialEq)]
pub(super) struct Stamp {
    pub path: String,
    pub modified: SystemTime,
    size: u64,
    #[cfg(unix)]
    change: (i64, i64, u64, u64),
    #[cfg(windows)]
    created: u64,
}

impl Stamp {
    pub fn read(root: &Path, path: String) -> io::Result<Self> {
        let meta = fs::metadata(root.join(&path))?;
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;
        #[cfg(windows)]
        use std::os::windows::fs::MetadataExt;
        Ok(Self {
            path,
            modified: meta.modified()?,
            size: meta.len(),
            #[cfg(unix)]
            change: (meta.ctime(), meta.ctime_nsec(), meta.dev(), meta.ino()),
            #[cfg(windows)]
            created: meta.creation_time(),
        })
    }
}

#[derive(Serialize, Deserialize)]
pub(super) struct Page {
    pub stamp: Stamp,
    pub first: usize, // title, then the lines of the note
    pub count: usize,
    pub headings: Vec<usize>,
    pub links: Vec<Reference>,
    start: usize,
    end: usize,
}

impl Page {
    pub fn original<'a>(&self, raw: &'a [u8]) -> &'a [u8] {
        &raw[self.start..self.end]
    }
}

#[derive(Default, Serialize, Deserialize)]
pub(super) struct Catalog {
    pub pages: Vec<Page>,
    pub rows: usize,
    // Every 128th word and its byte offset in the posting lists.
    pub keys: Vec<(Box<str>, usize)>,
    pub targets: String,
    pub terms: usize,
    pub folded: usize,
    pub text: usize,
}

impl Catalog {
    // It stays in memory for as long as the folder is open.
    fn compact(&mut self) {
        self.pages.shrink_to_fit();
        self.keys.shrink_to_fit();
        self.targets.shrink_to_fit();
        for page in &mut self.pages {
            page.headings.shrink_to_fit();
            page.links.shrink_to_fit();
        }
    }
}

// Some systems are late to tell the time of a change, so the length counts too.
type Seen = Option<(SystemTime, u64)>;

fn seen(file: &File) -> Seen {
    let meta = file.metadata().ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

enum Data {
    Disk(File, Seen),
    Memory(Vec<u8>),
}

pub(super) struct Group {
    pub catalog: Catalog,
    data: Data,
}

impl Group {
    pub fn load(path: &Path) -> Option<Self> {
        let mut file = File::open(path).ok()?;
        let before = seen(&file);
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).ok()?;
        let (body, sum) = bytes.split_at_checked(bytes.len().checked_sub(8)?)?;
        if disk::key(body).to_le_bytes() != sum {
            return None;
        }
        let tail = body.strip_suffix(VERSION)?;
        let len = u64::from_le_bytes(*tail.last_chunk()?) as usize;
        let mut catalog: Catalog = serde_json::from_slice(
            tail.get(tail.len().checked_sub(8)?.checked_sub(len)?..tail.len() - 8)?,
        )
        .ok()?;
        if catalog.text != tail.len() - 8 - len {
            return None;
        }
        catalog.compact();
        Some(Self {
            catalog,
            data: Data::Disk(file, before),
        })
    }

    pub fn intact(&self) -> bool {
        match &self.data {
            Data::Disk(f, before) => seen(f) == *before,
            Data::Memory(_) => true,
        }
    }

    pub fn current(&self, stamps: &[Stamp]) -> bool {
        self.intact() && self.catalog.pages.iter().map(|p| &p.stamp).eq(stamps)
    }

    pub fn read(&mut self, start: usize, end: usize, out: &mut Vec<u8>) -> io::Result<()> {
        out.clear();
        match &mut self.data {
            Data::Disk(file, _) => {
                file.seek(SeekFrom::Start(start as u64))?;
                out.resize(end - start, 0);
                file.read_exact(out)
            }
            Data::Memory(data) => {
                out.extend_from_slice(&data[start..end]);
                Ok(())
            }
        }
    }

    pub fn original(&mut self, page: usize, out: &mut Vec<u8>) -> io::Result<()> {
        let p = &self.catalog.pages[page];
        self.read(
            self.catalog.folded + p.start,
            self.catalog.folded + p.end,
            out,
        )
    }

    pub fn build(
        root: &Path,
        cache: &Path,
        stamps: Vec<Stamp>,
        old: Option<&mut Group>,
        stop: &impl Fn() -> bool,
    ) -> io::Result<Self> {
        let mut raw = Vec::new();
        let mut folded = String::new();
        let mut catalog = Catalog::default();
        let mut previous = Vec::new();
        let mut cached = Vec::new();
        if let Some(group) = old {
            let (start, end) = (group.catalog.folded, group.catalog.text);
            if group.intact() && group.read(start, end, &mut cached).is_ok() {
                previous = group
                    .catalog
                    .pages
                    .iter()
                    .map(|p| (&p.stamp, p.start, p.end))
                    .collect();
            }
        }
        for stamp in stamps {
            if stop() {
                return Err(io::ErrorKind::Interrupted.into());
            }
            let start = raw.len();
            if let Some(&(_, a, b)) = previous.iter().find(|(s, _, _)| **s == stamp) {
                raw.extend_from_slice(&cached[a..b]);
            } else {
                let Ok(bytes) = fs::read(root.join(&stamp.path)) else {
                    continue;
                };
                if !Stamp::read(root, stamp.path.clone()).is_ok_and(|after| after == stamp) {
                    continue;
                }
                if std::str::from_utf8(&bytes).is_ok() {
                    raw.extend_from_slice(&bytes);
                } else {
                    raw.extend_from_slice(crate::note::decode(&bytes).as_bytes());
                }
            }
            let Ok(doc) = Document::from_bytes(&raw[start..]) else {
                raw.truncate(start);
                continue;
            };
            let mut page = Page {
                stamp,
                first: catalog.rows,
                count: doc.line_count(),
                headings: vec![],
                links: vec![],
                start,
                end: raw.len(),
            };
            folded.push_str(&fold(super::title(&page.stamp.path)).replace('\n', " "));
            folded.push('\n');
            for line in 0..doc.line_count() {
                if doc.block(line).kind == Kind::Heading {
                    page.headings.push(line);
                }
                links::references(&doc, line, &mut page.links, &mut catalog.targets);
                folded.push_str(&fold(doc.line(line)));
                folded.push('\n');
            }
            catalog.rows += 1 + page.count;
            catalog.pages.push(page);
        }

        let mut postings: HashMap<&str, Vec<u32>> = HashMap::new();
        for (row, line) in folded.split_terminator('\n').enumerate() {
            for word in words(line) {
                let list = postings.entry(word).or_default();
                if list.last() != Some(&(row as u32)) {
                    list.push(row as u32);
                }
            }
        }
        let mut sorted = postings.into_iter().collect::<Vec<_>>();
        sorted.sort_unstable_by_key(|p| p.0);
        let mut data = Vec::new();
        for (i, (word, list)) in sorted.into_iter().enumerate() {
            if i % 128 == 0 {
                catalog.keys.push((word.into(), data.len()));
            }
            data.extend_from_slice(&(word.len() as u32).to_le_bytes());
            data.extend_from_slice(word.as_bytes());
            data.extend_from_slice(&(list.len() as u32).to_le_bytes());
            for row in list {
                data.extend_from_slice(&row.to_le_bytes());
            }
        }
        catalog.terms = data.len();
        data.extend_from_slice(folded.as_bytes());
        catalog.folded = data.len();
        data.extend_from_slice(&raw);
        catalog.text = data.len();
        catalog.compact();
        // Put the catalog at the end so offsets do not depend on its length.
        let file = save(cache, &catalog, &mut data);
        let data = match file {
            Ok(file) => {
                let now = seen(&file);
                Data::Disk(file, now)
            }
            Err(_) => Data::Memory(data),
        };
        Ok(Self { catalog, data })
    }
}

fn save(path: &Path, catalog: &Catalog, data: &mut Vec<u8>) -> io::Result<File> {
    let mut file = NamedTempFile::new_in(path.parent().unwrap())?;
    let start = data.len();
    serde_json::to_writer(&mut *data, catalog)?;
    data.extend_from_slice(&((data.len() - start) as u64).to_le_bytes());
    data.extend_from_slice(VERSION);
    data.extend_from_slice(&disk::key(data).to_le_bytes());
    file.write_all(data)?;
    Ok(file.persist(path)?)
}
