// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A folder's disposable word and link index. Refresh from disk before a
//! command, or on folder events in a long-running application.
pub mod ask;
mod cache;
mod links;
mod query;
mod results;
pub(crate) use links::Names;
pub use results::{Results, Row};

use crate::{Vault, disk};
use cache::Group;
pub use cache::Stamp;
use std::{
    collections::{HashMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
};

const GROUPS: usize = 128; // fits the u8 in `incoming`

fn title(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap();
    &name[..name.len() - 3]
}

// Decode only lines that will be shown. A CR belongs to the text unless
// it is followed by LF, just as in Document.
fn lines(raw: &[u8]) -> impl Iterator<Item = &[u8]> {
    let raw = raw.strip_prefix(b"\xef\xbb\xbf").unwrap_or(raw);
    let mut start = 0;
    memchr::memchr_iter(b'\n', raw)
        .chain([raw.len()])
        .map(move |end| {
            let line = &raw[start..end];
            start = end + 1;
            if end == raw.len() {
                line
            } else {
                line.strip_suffix(b"\r").unwrap_or(line)
            }
        })
}

fn text(line: &[u8]) -> io::Result<&str> {
    std::str::from_utf8(line).map_err(|_| io::ErrorKind::InvalidData.into())
}

pub struct Index {
    root: PathBuf,
    cache: PathBuf,
    // For agents: where the index goes when something is hidden from them.
    apart: Option<PathBuf>,
    groups: Vec<Option<Group>>,
    // For each destination, the group, note and link within that note.
    incoming: HashMap<String, Vec<(u8, u32, u32)>>,
}

impl Index {
    pub fn new(root: &Path, state: &Path) -> Self {
        let key = disk::key(root.as_os_str().as_encoded_bytes());
        let cache = state.join(format!("search-{key:016x}"));
        Self {
            root: root.to_owned(),
            cache,
            apart: None,
            groups: (0..GROUPS).map(|_| None).collect(),
            incoming: HashMap::new(),
        }
    }

    /// The index that agents search. Notes hidden from them are not in it. Until
    /// there are some it is the same one.
    pub fn for_agents(root: &Path, state: &Path) -> Self {
        let mut index = Self::new(root, state);
        index.apart = Some(index.cache.with_extension("agents"));
        index
    }

    pub fn refresh(&mut self, stop: impl Fn() -> bool) -> io::Result<()> {
        let vault = match Vault::open(&self.root) {
            Ok(v) => v,
            Err(e) => {
                self.groups.fill_with(|| None);
                self.incoming.clear();
                return Err(e);
            }
        };
        if let Some(apart) = &self.apart {
            let hides = vault.entries().iter().any(|e| e.hidden);
            if hides != (self.cache == *apart) {
                self.groups.fill_with(|| None);
                self.cache = match hides {
                    true => apart.clone(),
                    false => apart.with_extension(""),
                }
            }
            if !hides {
                let _ = fs::remove_dir_all(apart);
            }
        }
        let shown = |hidden: bool| self.apart.is_none() || !hidden;
        let mut names = links::Names::default();
        let mut buckets: Vec<Vec<Stamp>> = (0..GROUPS).map(|_| Vec::new()).collect();
        for entry in (vault.entries().iter()).filter(|e| !e.is_dir && shown(e.hidden)) {
            if stop() {
                return Err(io::ErrorKind::Interrupted.into());
            }
            names.add(entry);
            let path = links::path(entry);
            let bucket = disk::key(path.as_bytes()) as usize % GROUPS;
            if let Ok(stamp) = Stamp::read(&self.root, path) {
                buckets[bucket].push(stamp);
            }
        }
        drop(vault);
        let mut dir = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            dir.mode(0o700);
        }
        let _ = dir.recursive(true).create(&self.cache);
        self.incoming.clear();
        for (n, stamps) in buckets.into_iter().enumerate() {
            if stop() {
                return Err(io::ErrorKind::Interrupted.into());
            }
            let slot = &mut self.groups[n];
            if stamps.is_empty() {
                *slot = None;
                continue;
            }
            let path = self.cache.join(format!("{n:02x}"));
            if slot.is_none() {
                *slot = Group::load(&path);
            }
            if !slot.as_ref().is_some_and(|g| g.current(&stamps)) {
                *slot = Some(Group::build(
                    &self.root,
                    &path,
                    stamps,
                    slot.as_mut(),
                    &stop,
                )?);
            }
            let catalog = &slot.as_ref().unwrap().catalog;
            for (i, page) in catalog.pages.iter().enumerate() {
                for (j, link) in page.links.iter().enumerate() {
                    if let Some(dest) =
                        names.resolve(&page.stamp.path, link.target(&catalog.targets), link.wiki)
                        && dest != page.stamp.path
                    {
                        self.incoming
                            .entry(dest.to_owned())
                            .or_default()
                            .push((n as u8, i as u32, j as u32));
                    }
                }
            }
        }
        self.incoming.values_mut().for_each(Vec::shrink_to_fit);
        Ok(())
    }

    fn repair(&mut self, stop: &impl Fn() -> bool) -> io::Result<()> {
        if self.groups.iter().flatten().any(|g| !g.intact()) {
            self.refresh(stop)?;
        }
        Ok(())
    }

    // An index that cannot be read is made again from the notes, once.
    fn retry(
        &mut self,
        stop: &impl Fn() -> bool,
        ask: impl Fn(&mut Self) -> io::Result<Results>,
    ) -> io::Result<Results> {
        match ask(self) {
            Err(e) if e.kind() != io::ErrorKind::Interrupted => {
                let _ = fs::remove_dir_all(&self.cache);
                self.groups.fill_with(|| None);
                self.refresh(stop)?;
                ask(self)
            }
            result => result,
        }
    }

    pub fn search(
        &mut self,
        query: &str,
        expanded: &HashSet<String>,
        stop: impl Fn() -> bool,
    ) -> io::Result<Results> {
        self.retry(&stop, |index| index.find(query, expanded, &stop))
    }

    pub fn links(&mut self, path: &str, stop: impl Fn() -> bool) -> io::Result<Results> {
        self.retry(&stop, |index| index.incoming(path, &stop))
    }

    fn find(
        &mut self,
        query: &str,
        expanded: &HashSet<String>,
        stop: &impl Fn() -> bool,
    ) -> io::Result<Results> {
        let terms = query::parse(query);
        if terms.is_empty() {
            return Ok(Results::default());
        }
        self.repair(stop)?;
        let mut found = vec![];
        let mut buf = Vec::new();
        let mut result = Results::default();
        let mut estimate = self
            .groups
            .iter()
            .flatten()
            .map(|g| g.catalog.pages.len())
            .sum::<usize>();
        for group in self.groups.iter_mut().flatten() {
            if stop() {
                return Err(io::ErrorKind::Interrupted.into());
            }
            let mut any = vec![false; group.catalog.rows];
            let mut hits = any.clone();
            let mut keep = vec![true; group.catalog.pages.len()];
            for term in &terms {
                hits.fill(false);
                term.mark(group, &mut buf, &mut hits)?;
                for (i, p) in group.catalog.pages.iter().enumerate() {
                    let range = p.first..p.first + p.count + 1;
                    keep[i] &= hits[range].contains(&true);
                }
                if !keep.contains(&true) {
                    break;
                }
                for (a, b) in any.iter_mut().zip(&hits) {
                    *a |= *b;
                }
            }
            // A common word can occur in nearly every note. In that case
            // fetch the group's text in one read instead of seeking per note.
            let bulk = keep.iter().filter(|&&b| b).count() > keep.len() / 3 && keep.len() > 4;
            if bulk {
                if estimate > 0 {
                    found.reserve_exact(estimate);
                    result.reserve(estimate);
                    estimate = 0;
                }
                group.read(group.catalog.folded, group.catalog.text, &mut buf)?;
            }
            for (i, matched) in keep.into_iter().enumerate() {
                if !matched {
                    continue;
                }
                if stop() {
                    return Err(io::ErrorKind::Interrupted.into());
                }
                let p = &group.catalog.pages[i];
                let name = any[p.first];
                let hits = &any[p.first + 1..p.first + 1 + p.count];
                let heading = p.headings.iter().any(|&line| hits[line]);
                let rank = if name {
                    0
                } else if heading {
                    1
                } else {
                    2
                };
                let path = &p.stamp.path;
                let mut note = result.note(path, p.stamp.modified, rank);
                result.header(
                    &mut note,
                    if name {
                        query::matches(title(path), &terms)
                    } else {
                        vec![]
                    },
                );
                let total = hits.iter().filter(|&&b| b).count();
                if total > 0 {
                    let limit = if expanded.contains(path) {
                        total
                    } else {
                        total.min(3)
                    };
                    let raw = if bulk {
                        p.original(&buf)
                    } else {
                        group.original(i, &mut buf)?;
                        &buf
                    };
                    for (line, s) in lines(raw)
                        .enumerate()
                        .filter(|(line, _)| hits.get(*line) == Some(&true))
                        .take(limit)
                    {
                        let s = text(s)?;
                        result.excerpt(&mut note, line, s, &query::matches(s, &terms));
                    }
                    result.more(total - limit);
                }
                found.push(note);
            }
        }
        Ok(result.finish(found))
    }

    fn incoming(&mut self, path: &str, stop: &impl Fn() -> bool) -> io::Result<Results> {
        self.repair(stop)?;
        let mut found = Vec::new();
        let mut buf = Vec::new();
        let mut result = Results::default();
        let Some(refs) = self.incoming.get(path) else {
            return Ok(Results::default());
        };
        for source in refs.chunk_by(|a, b| a.0 == b.0 && a.1 == b.1) {
            if stop() {
                return Err(io::ErrorKind::Interrupted.into());
            }
            let i = source[0].1 as usize;
            let group = self.groups[source[0].0 as usize].as_mut().unwrap();
            group.original(i, &mut buf)?;
            let p = &group.catalog.pages[i];
            let mut note = result.note(&p.stamp.path, p.stamp.modified, 0);
            result.header(&mut note, vec![]);
            let mut lines = lines(&buf).enumerate();
            for list in
                source.chunk_by(|a, b| p.links[a.2 as usize].line == p.links[b.2 as usize].line)
            {
                let line = p.links[list[0].2 as usize].line as usize;
                let Some((_, s)) = lines.find(|(i, _)| *i == line) else {
                    continue;
                };
                let marks: Vec<_> = list
                    .iter()
                    .map(|r| {
                        let l = &p.links[r.2 as usize];
                        l.from..l.to
                    })
                    .collect();
                result.excerpt(&mut note, line, text(s)?, &marks);
            }
            found.push(note);
        }
        Ok(result.finish(found))
    }
}
