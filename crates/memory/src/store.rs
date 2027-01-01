// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::*;
use history::{Change, follow};
use serde_json::json;
use std::{
    collections::HashMap,
    fs::File,
    io::{Read, Seek, SeekFrom, Write},
};
use zehin_core::Vault;

pub struct Memory {
    pub state: PathBuf,
    pub root: PathBuf,
    pub dir: PathBuf,
    pub roles: Roles,
    _lock: File,
    known: HashMap<String, u64>,
}

pub struct Observation<'a> {
    pub author: Author,
    pub cwd: &'a Path,
    pub overlap: Option<&'a str>,
}
impl Observation<'_> {
    pub fn outside() -> Self {
        Self {
            author: Author::named("outside"),
            cwd: Path::new(""),
            overlap: None,
        }
    }
}

#[derive(Serialize, Deserialize, Default)]
struct Runs {
    note: String,
    checksum: u64,
    lines: Vec<(usize, Author)>,
}

// A torn tail has no newline. Do not discard any complete record.
pub(super) fn append(path: &Path, event: &impl Serialize) -> io::Result<()> {
    let mut f = File::options()
        .read(true)
        .append(true)
        .create(true)
        .open(path)?;
    let mut end = f.metadata()?.len();
    let mut block = [0; 4096];
    while end > 0 {
        let n = end.min(block.len() as u64) as usize;
        end -= n as u64;
        f.seek(SeekFrom::Start(end))?;
        f.read_exact(&mut block[..n])?;
        if let Some(i) = block[..n].iter().rposition(|&b| b == b'\n') {
            end += i as u64 + 1;
            break;
        }
    }
    if end != f.metadata()?.len() {
        f.set_len(end)?;
    }
    let mut line = serde_json::to_vec(event)?;
    line.push(b'\n');
    f.write_all(&line)?;
    f.sync_data()
}

impl Memory {
    pub fn open(state: &Path, folder: &Path) -> io::Result<Self> {
        let root = folder.canonicalize()?;
        if !root.is_dir() {
            return Err(invalid("Notes folder is missing"));
        }
        let dir = directory(state, &root);
        private(&dir)?;
        let lock = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join("lock"))?;
        lock.lock()?;
        let roles: Roles = load(&root.join(".zehin/memory.json"))?;
        if roles.version != 1 {
            return Err(invalid("Unsupported memory version"));
        }
        let manifest = dir.join("notes.json");
        let first = !manifest.try_exists()?
            && !dir.join("journal.jsonl").try_exists()?
            && !dir.join("ready").try_exists()?;
        let known = load(&manifest)?;
        let mut m = Self {
            state: state.to_owned(),
            root,
            dir,
            roles,
            _lock: lock,
            known,
        };
        for name in ["seen", "who", "sessions", "steps"] {
            private(&m.dir.join(name))?
        }
        if first {
            m.scan(&Observation {
                author: Author::named("old"),
                ..Observation::outside()
            })?;
            m.flush()?;
            save(&m.dir.join("ready"), &true)?;
        } else if !manifest.exists() {
            return Err(invalid("Missing memory inventory"));
        }
        if let Some(bytes) = optional(fs::read(m.dir.join("snapshot.json")))? {
            let (note, text, authors): (String, String, Vec<Author>) =
                serde_json::from_slice(&bytes)?;
            m.publish(&note, &text, &authors)?;
        }
        m.recover()?;
        Ok(m)
    }

    pub fn path(&self, note: &str) -> io::Result<PathBuf> {
        let p = resolve(&self.root, note)?;
        if !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("md")) {
            return Err(invalid("Expected a Markdown note"));
        }
        Ok(p)
    }

    fn flush(&self) -> io::Result<()> {
        save(&self.dir.join("notes.json"), &self.known)
    }

    fn remember(&mut self, note: &str, text: &str, authors: &[Author]) -> io::Result<()> {
        let id = key(note);
        let checksum = disk::key(text.as_bytes());
        let lines = authors
            .chunk_by(|a, b| a == b)
            .map(|run| (run.len(), run[0].clone()))
            .collect();
        let runs = Runs {
            note: note.into(),
            checksum,
            lines,
        };
        let seen = self.dir.join("seen").join(&id);
        let who = self.dir.join("who").join(id);
        if !self.dir.join("ready").exists() {
            // Before the inventory is published the baseline can simply
            // be rebuilt. Do not wait on the drive twice per note.
            cache(&seen, text.as_bytes())?;
            cache(&who, &serde_json::to_vec(&runs)?)?;
        } else {
            write_atomic(&seen, text.as_bytes())?;
            save(&who, &runs)?;
        }
        self.known.insert(note.into(), checksum);
        Ok(())
    }

    fn previous(&self, note: &str) -> io::Result<(String, Vec<Author>)> {
        let id = key(note);
        let Some(checksum) = self.known.get(note) else {
            return Ok(Default::default());
        };
        let text = fs::read_to_string(self.dir.join("seen").join(&id))?;
        let runs: Runs = load(&self.dir.join("who").join(id))?;
        let n = rows(&text).count();
        if runs.note != note
            || runs.checksum != *checksum
            || disk::key(text.as_bytes()) != *checksum
            || runs
                .lines
                .iter()
                .try_fold(0usize, |s, (k, _)| s.checked_add(*k))
                != Some(n)
        {
            return Err(invalid("Damaged line history"));
        }
        Ok((
            text,
            runs.lines
                .into_iter()
                .flat_map(|(n, w)| std::iter::repeat_n(w, n))
                .collect(),
        ))
    }

    pub fn authors(&self, note: &str, text: &str) -> Vec<Author> {
        match self.previous(note) {
            Ok((previous, authors)) if text == previous => authors,
            Ok((previous, authors)) => {
                follow(&previous, &authors, text, &Author::named("outside"), None).authors
            }
            Err(e) => {
                report(&self.dir, &e);
                vec![Author::named("unknown"); rows(text).count()]
            }
        }
    }

    pub fn approve(&mut self, note: &str, line: usize, text: &str) -> io::Result<()> {
        let (old, mut authors) = self.previous(note)?;
        if rows(&old).nth(line) != Some(text) || fs::read_to_string(self.path(note)?)? != old {
            return Err(invalid("Rule changed during review"));
        }
        authors[line].approved = true;
        self.remember(note, &old, &authors)
    }

    // seen, who and the inventory must advance together across a kill.
    fn publish(&mut self, note: &str, text: &str, authors: &[Author]) -> io::Result<()> {
        self.remember(note, text, authors)?;
        self.flush()?;
        fs::remove_file(self.dir.join("snapshot.json"))
    }

    pub(super) fn observe(&mut self, note: &str, text: &str, by: &Observation) -> io::Result<bool> {
        if self.known.get(note) == Some(&disk::key(text.as_bytes())) {
            return Ok(false);
        }
        let (before, authors) = self.previous(note)?;
        let Change { authors, hunks } = follow(&before, &authors, text, &by.author, by.overlap);
        if by.author.agent != "old" {
            let id = if by.author.id.is_empty() {
                unique()
            } else {
                by.author.id.clone()
            };
            let certainty = if by.overlap.is_some() {
                "overlap"
            } else if by.author.withheld() {
                "unknown"
            } else {
                "observed"
            };
            append(
                &self.dir.join("journal.jsonl"),
                &json!({"type":"change","id":id,"time":now(),"session":by.author.session,"agent":by.author.agent,"model":by.author.model,"origin":by.author.origin,"cwd":by.cwd,"note":note,"hunks":hunks,"certainty":certainty}),
            )?;
            save(&self.dir.join("snapshot.json"), &(note, text, &authors))?;
            self.publish(note, text, &authors)?;
        } else {
            self.remember(note, text, &authors)?;
        }
        Ok(true)
    }

    pub fn record(&mut self, note: &str, text: &str, by: &Observation) -> io::Result<()> {
        self.observe(note, text, by)?;
        Ok(())
    }

    pub fn scan(&mut self, by: &Observation) -> io::Result<bool> {
        // A stamp alone is not enough: the editor or a direct command may
        // have advanced the inventory since the previous folder walk.
        use zehin_core::search::Stamp;
        let file = self.dir.join("stamps.json");
        let mut stamps: HashMap<String, (Stamp, u64)> = load(&file).unwrap_or_default();
        let mut refresh = false;
        let mut missing = self
            .known
            .keys()
            .cloned()
            .collect::<std::collections::HashSet<_>>();
        let mut changed = false;
        for entry in Vault::open(&self.root)?
            .entries()
            .iter()
            .filter(|e| !e.is_dir)
        {
            let Some(name) = entry.path.to_str() else {
                continue;
            };
            let name = if cfg!(windows) {
                name.replace('\\', "/")
            } else {
                name.to_owned()
            };
            missing.remove(&name);
            let stamp = Stamp::read(&self.root, name.clone())?;
            if stamps
                .get(&name)
                .is_some_and(|(s, k)| s == &stamp && self.known.get(&name) == Some(k))
            {
                continue;
            }
            let path = self.root.join(&entry.path);
            if !path.canonicalize()?.starts_with(&self.root) {
                continue;
            }
            let raw = fs::read(path)?;
            if let Ok(text) = std::str::from_utf8(&raw) {
                if Stamp::read(&self.root, name.clone())? != stamp {
                    continue;
                }
                changed |= self.observe(&name, text, by)?;
                refresh = true;
                let checksum = self.known[&name];
                stamps.insert(name, (stamp, checksum));
            }
        }
        for name in missing {
            if !self.root.join(&name).try_exists()? {
                self.observe(&name, "", by)?;
                self.known.remove(&name);
                stamps.remove(&name);
                refresh = true;
                changed = true;
            }
        }
        if changed {
            self.flush()?
        }
        if refresh {
            cache(&file, &serde_json::to_vec(&stamps)?)?;
        }
        Ok(changed)
    }
}
