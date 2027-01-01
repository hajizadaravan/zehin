// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::*;
use history::{Change, follow};
use serde_json::json;
use std::{
    collections::{HashMap, HashSet},
    fs::{File, TryLockError},
    io::{Read, Seek, SeekFrom, Write},
    time::{Duration, Instant},
};
use zehin_core::{Vault, search::Stamp};

pub struct Memory {
    pub state: PathBuf,
    pub root: PathBuf,
    pub dir: PathBuf,
    pub roles: Roles,
    _lock: File,
    known: HashMap<String, u64>,
    // Notes that went away, and when. They may come back.
    gone: HashMap<String, (u64, i64)>,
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
// Syncing the last event of an operation covers those before it.
pub(super) fn append(path: &Path, event: &impl Serialize, last: bool) -> io::Result<()> {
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
    if last { f.sync_data() } else { Ok(()) }
}

/// The last complete line of a log.
pub(super) fn last(path: &Path) -> Option<String> {
    let mut f = File::open(path).ok()?;
    let end = f.metadata().ok()?.len();
    f.seek(SeekFrom::Start(end.saturating_sub(4096))).ok()?;
    let mut bytes = vec![];
    f.read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    text.trim_end().lines().last().map(str::to_owned)
}

// The notes folder may have been renamed or moved. Starting over would
// make everything in it the owner's, also what was held back.
fn moved_here(state: &Path, root: &Path, dir: &Path) -> io::Result<()> {
    if dir.join("ready").exists() {
        return Ok(());
    }
    for entry in optional(fs::read_dir(state.join("memory")))?
        .into_iter()
        .flatten()
    {
        let old = entry?.path();
        let Ok(before) = load::<PathBuf>(&old.join("root.json")) else {
            continue;
        };
        if old == dir || before.as_os_str().is_empty() || before.exists() {
            continue;
        }
        let known: HashMap<String, u64> = load(&old.join("notes.json")).unwrap_or_default();
        let same = known
            .iter()
            .filter(|(name, sum)| fs::read(root.join(name)).is_ok_and(|b| disk::key(&b) == **sum))
            .count();
        if same > 0 && same * 2 >= known.len() {
            if dir.exists() {
                fs::rename(dir, dir.with_extension(unique()))?
            }
            fs::rename(&old, dir)?;
            return save(&dir.join("root.json"), &root);
        }
    }
    Ok(())
}

// Wait for other sessions, but never longer than a hook may take.
fn hold(path: &Path, patience: Duration) -> io::Result<File> {
    let lock = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    let start = Instant::now();
    loop {
        match lock.try_lock() {
            Ok(()) => return Ok(lock),
            Err(TryLockError::WouldBlock) if start.elapsed() < patience => {
                std::thread::sleep(Duration::from_millis(2))
            }
            Err(TryLockError::WouldBlock) => {
                return Err(io::Error::new(
                    io::ErrorKind::WouldBlock,
                    "Another session is writing. Try again",
                ));
            }
            Err(TryLockError::Error(e)) => return Err(e),
        }
    }
}

// Every author file names its note and text, so a lost list can be put
// together again.
fn inventory(dir: &Path) -> io::Result<HashMap<String, u64>> {
    let mut known = HashMap::new();
    for entry in fs::read_dir(dir.join("who"))? {
        if let Ok(runs) = load::<Runs>(&entry?.path())
            && !runs.note.is_empty()
        {
            known.insert(runs.note, runs.checksum);
        }
    }
    Ok(known)
}

impl Memory {
    pub fn open(state: &Path, folder: &Path) -> io::Result<Self> {
        let mut m = Self::open_within(state, folder, Duration::from_secs(5))?;
        // One entry that cannot be finished must not take reading away.
        if let Err(e) = m.recover() {
            report(&m.dir, &e)
        }
        Ok(m)
    }

    pub fn open_within(state: &Path, folder: &Path, patience: Duration) -> io::Result<Self> {
        let root = folder.canonicalize()?;
        if !root.is_dir() {
            return Err(invalid("Notes folder is missing"));
        }
        let dir = directory(state, &root);
        moved_here(state, &root, &dir)?;
        private(&dir)?;
        let lock = hold(&dir.join("lock"), patience)?;
        for name in ["seen", "who", "sessions", "steps", "accepted"] {
            private(&dir.join(name))?
        }
        // A slip in the settings must not take the rules away. Go on with
        // the last ones that could be read.
        let copy = dir.join("roles.json");
        let roles = load::<Roles>(&root.join(".zehin/memory.json")).and_then(|r| {
            if r.version == 1 {
                Ok(r)
            } else {
                Err(invalid("memory.json is from another version of Zehin"))
            }
        });
        let roles = match roles {
            Ok(roles) => {
                let bytes = serde_json::to_vec(&roles)?;
                if fs::read(&copy).ok().as_ref() != Some(&bytes) {
                    cache(&copy, &bytes)?
                }
                roles
            }
            Err(e) if copy.exists() => {
                report(&dir, &e);
                load(&copy)?
            }
            Err(e) => return Err(e),
        };
        let manifest = dir.join("notes.json");
        let first = !manifest.try_exists()?
            && !dir.join("journal.jsonl").try_exists()?
            && !dir.join("ready").try_exists()?;
        let known = match load(&manifest) {
            Ok(known) if first || manifest.exists() => known,
            result => {
                let e = result.err().unwrap_or_else(|| invalid("Missing note list"));
                report(&dir, &e);
                inventory(&dir)?
            }
        };
        let mut m = Self {
            state: state.to_owned(),
            root,
            dir,
            roles,
            _lock: lock,
            known,
            gone: HashMap::new(),
        };
        m.gone = load(&m.dir.join("gone.json")).unwrap_or_default();
        if first {
            m.scan(&Observation {
                author: Author::named("old"),
                ..Observation::outside()
            })?;
            m.flush()?;
            let rules = m.known.keys().filter(|n| m.roles.rule(n));
            for name in rules.cloned().collect::<Vec<_>>() {
                let text = fs::read_to_string(m.dir.join("seen").join(key(&name)))?;
                m.accept(&name, &text)?;
            }
            save(&m.dir.join("root.json"), &m.root)?;
            save(&m.dir.join("ready"), &true)?;
        }
        let snapshot = m.dir.join("snapshot.json");
        if let Some(bytes) = optional(fs::read(&snapshot))? {
            match serde_json::from_slice::<(String, String, Vec<Author>)>(&bytes) {
                Ok((note, text, authors)) => m.publish(&note, &text, &authors)?,
                Err(e) => {
                    report(&m.dir, &e);
                    fs::remove_file(snapshot)?
                }
            }
        }
        m.signed()?;
        Ok(m)
    }

    // One of our own files that cannot be read must not stop the rest.
    pub(super) fn ours(&self, path: &Path) -> Option<Vec<u8>> {
        fs::read(path)
            .map_err(|e| report(&self.dir, &format!("{}: {e}", path.display())))
            .ok()
    }

    // What was typed in the app while somebody else had the lock.
    fn signed(&mut self) -> io::Result<()> {
        let mut list = vec![];
        for entry in optional(fs::read_dir(self.dir.join("typed")))?
            .into_iter()
            .flatten()
        {
            let path = entry?.path();
            if hidden(&path) {
                continue;
            }
            let Some(bytes) = self.ours(&path) else {
                continue;
            };
            match serde_json::from_slice::<(i64, String, String, String)>(&bytes) {
                Ok(typed) => list.push((typed, path)),
                Err(_) => fs::remove_file(path)?,
            }
        }
        list.sort();
        for ((_, note, old, new), path) in list {
            let seen = self.known.get(&note).copied();
            let result = if seen == Some(disk::key(new.as_bytes())) {
                self.claim(&note, &old, &new)
            } else if seen.is_none() || seen == Some(disk::key(old.as_bytes())) {
                self.before_typing(&note, &old)
                    .and_then(|()| self.typed(&note, &old, &new))
            } else {
                // Others have written since. Guessing could sign their lines.
                Ok(())
            };
            if let Err(e) = result {
                report(&self.dir, &e)
            }
            fs::remove_file(path)?
        }
        Ok(())
    }

    // The session that had the lock has already seen the new text and could
    // not know who wrote it.
    fn claim(&mut self, note: &str, old: &str, new: &str) -> io::Result<()> {
        let (text, mut authors) = self.previous(note)?;
        let before = vec![Author::default(); rows(old).count()];
        let you = Author::named("you");
        for (known, mine) in authors
            .iter_mut()
            .zip(follow(old, &before, new, &you, None).authors)
        {
            if mine == you && known.withheld() {
                *known = mine
            }
        }
        self.remember(note, &text, &authors)?;
        self.trust(note, old, new)?;
        self.flush()
    }

    pub(super) fn before_typing(&mut self, note: &str, old: &str) -> io::Result<()> {
        let sum = disk::key(old.as_bytes());
        if !self.known.contains_key(note) {
            let new = self.root.join(note).canonicalize().ok();
            let from = self
                .known
                .iter()
                .filter(|(_, k)| **k == sum)
                .map(|(name, _)| name.clone())
                .find(|name| {
                    let path = self.root.join(name);
                    !path.exists() || path.canonicalize().ok() == new
                });
            self.arrive(note, from)?
        }
        let mut by = Observation::outside();
        if fs::read_dir(self.dir.join("steps"))?.next().is_some() {
            by.author = Author::named("unknown");
        }
        self.record(note, old, &by)
    }

    pub(super) fn typed(&mut self, note: &str, old: &str, new: &str) -> io::Result<()> {
        let root = self.root.clone();
        let by = Observation {
            author: Author::named("you"),
            cwd: &root,
            overlap: None,
        };
        self.record(note, new, &by)?;
        self.trust(note, old, new)
    }

    // Rules the owner changes in the app stay accepted, unless somebody
    // else's change was already in them.
    fn trust(&mut self, note: &str, old: &str, new: &str) -> io::Result<()> {
        if self.roles.rule(note) && self.accepted(note, old)?.is_some_and(|a| alike(&a, old)) {
            self.accept(note, new)?
        }
        Ok(())
    }

    /// The rules as the owner last left them. Agents and other programs can
    /// change the note, and removing a heading is enough to turn a rule
    /// around, so the page shows this text and not the note.
    pub fn accepted(&self, note: &str, text: &str) -> io::Result<Option<String>> {
        let file = self.dir.join("accepted").join(key(note));
        match optional(fs::read_to_string(&file)) {
            Ok(Some(text)) => return Ok(Some(text)),
            Ok(None) => (),
            // Damaged. Ask for the rules again.
            Err(e) if e.kind() == io::ErrorKind::InvalidData => {
                report(&self.dir, &format!("Accepted rules of {note}: {e}"));
                fs::remove_file(file)?
            }
            Err(e) => return Err(e),
        }
        let mine = rows(text)
            .zip(self.authors(note, text))
            .all(|(line, who)| line.trim().is_empty() || who.owner() && !who.withheld());
        if mine && !text.trim().is_empty() {
            self.accept(note, text)?;
            return Ok(Some(text.into()));
        }
        Ok(None)
    }

    pub fn accept(&self, note: &str, text: &str) -> io::Result<()> {
        write_atomic(&self.dir.join("accepted").join(key(note)), text.as_bytes())
    }

    pub fn path(&self, note: &str) -> io::Result<PathBuf> {
        let p = resolve(&self.root, note)?;
        if !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("md")) {
            return Err(invalid("Expected a Markdown note"));
        }
        Ok(p)
    }

    fn flush(&self) -> io::Result<()> {
        cache(
            &self.dir.join("notes.json"),
            &serde_json::to_vec(&self.known)?,
        )?;
        cache(
            &self.dir.join("gone.json"),
            &serde_json::to_vec(&self.gone)?,
        )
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
        // Whole after a kill. After a power cut the author of the last
        // lines may be lost, which is not worth a wait on every step.
        cache(&seen, text.as_bytes())?;
        cache(&who, &serde_json::to_vec(&runs)?)?;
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
                // Forget the damaged file. The next scan starts it over.
                report(&self.dir, &e);
                let _ = fs::remove_file(self.dir.join("who").join(key(note)));
                let _ = fs::remove_file(self.dir.join("stamps.json"));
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

    pub(super) fn observe(
        &mut self,
        note: &str,
        text: &str,
        by: &Observation,
        last: bool,
    ) -> io::Result<bool> {
        if self.known.get(note) == Some(&disk::key(text.as_bytes()))
            && self.dir.join("who").join(key(note)).exists()
        {
            return Ok(false);
        }
        let lost = Author::named("unknown");
        let (before, authors, writer) = match self.previous(note) {
            Ok((before, authors)) => (before, authors, &by.author),
            // Nobody can say any more who wrote these lines.
            Err(e) => {
                report(&self.dir, &e);
                (String::new(), vec![], &lost)
            }
        };
        let Change { authors, hunks } = follow(&before, &authors, text, writer, by.overlap);
        if by.author.agent != "old" && !(hunks.is_empty() && authors.is_empty()) {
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
                last,
            )?;
            let next = serde_json::to_vec(&(note, text, &authors))?;
            cache(&self.dir.join("snapshot.json"), &next)?;
            self.publish(note, text, &authors)?;
        } else {
            self.remember(note, text, &authors)?;
        }
        Ok(true)
    }

    pub fn record(&mut self, note: &str, text: &str, by: &Observation) -> io::Result<()> {
        self.observe(note, text, by, true)?;
        Ok(())
    }

    pub fn event(&self, event: serde_json::Value) -> io::Result<()> {
        append(&self.dir.join("journal.jsonl"), &event, false)
    }

    // A note under another name, or one that was away for a while, keeps
    // its authors.
    fn arrive(&mut self, note: &str, from: Option<String>) -> io::Result<()> {
        if let Some((sum, _)) = self.gone.remove(note) {
            self.known.insert(note.into(), sum);
            return self.flush();
        }
        let Some(from) = from else { return Ok(()) };
        if let Some((sum, _)) = self.gone.remove(&from) {
            self.known.insert(from.clone(), sum);
        }
        let (text, authors) = self.previous(&from)?;
        self.event(json!({"type":"rename","id":unique(),"time":now(),"note":note,"from":from}))?;
        self.remember(note, &text, &authors)?;
        self.known.remove(&from);
        self.flush()?;
        for dir in ["seen", "who"] {
            optional(fs::remove_file(self.dir.join(dir).join(key(&from))))?;
        }
        // Under a name that holds no rules they would be gone without a
        // word. There they stay with the old name.
        if self.roles.rule(note) {
            let accepted = self.dir.join("accepted");
            optional(fs::rename(
                accepted.join(key(&from)),
                accepted.join(key(note)),
            ))?;
        }
        Ok(())
    }

    fn leave(&mut self, note: &str) -> io::Result<()> {
        if let Some(sum) = self.known.remove(note) {
            let before = self.previous_text(note);
            self.event(
                json!({"type":"gone","id":unique(),"time":now(),"note":note,"before":before}),
            )?;
            self.gone.insert(note.into(), (sum, now()));
        }
        Ok(())
    }

    fn previous_text(&self, note: &str) -> String {
        fs::read_to_string(self.dir.join("seen").join(key(note))).unwrap_or_default()
    }

    // Two months are enough for a branch or a drive to come back.
    fn forget(&mut self) -> io::Result<()> {
        let limit = now() - 60 * 86_400_000;
        let old = self.gone.iter().filter(|(_, (_, t))| *t < limit);
        for note in old.map(|(n, _)| n.clone()).collect::<Vec<_>>() {
            self.gone.remove(&note);
            for dir in ["seen", "who"] {
                optional(fs::remove_file(self.dir.join(dir).join(key(&note))))?;
            }
        }
        Ok(())
    }

    fn look(
        &mut self,
        name: &str,
        by: &Observation,
        missing: &mut HashSet<String>,
        stamps: &mut HashMap<String, (Stamp, u64)>,
    ) -> io::Result<Option<bool>> {
        // A stamp alone is not enough: the editor or a direct command may
        // have advanced the inventory since the previous folder walk.
        let stamp = Stamp::read(&self.root, name.to_owned())?;
        if stamps
            .get(name)
            .is_some_and(|(s, k)| s == &stamp && self.known.get(name) == Some(k))
        {
            return Ok(None);
        }
        let path = self.root.join(name);
        if !path.canonicalize()?.starts_with(&self.root) {
            return Ok(None);
        }
        let raw = fs::read(path)?;
        let text = std::str::from_utf8(&raw).map_err(|_| invalid("not UTF-8"))?;
        if Stamp::read(&self.root, name.to_owned())? != stamp {
            return Ok(None);
        }
        let sum = disk::key(text.as_bytes());
        if !self.known.contains_key(name) {
            let from = (!text.trim().is_empty())
                .then(|| {
                    let away = self.gone.iter().filter(|(_, (k, _))| *k == sum);
                    missing
                        .iter()
                        .find(|old| self.known.get(*old) == Some(&sum))
                        .or_else(|| away.map(|(n, _)| n).next())
                        .cloned()
                })
                .flatten();
            if let Some(from) = &from {
                missing.remove(from);
                stamps.remove(from);
            }
            if let Err(e) = self.arrive(name, from) {
                report(&self.dir, &e)
            }
        }
        let changed = self.observe(name, text, by, false)?;
        stamps.insert(name.to_owned(), (stamp, sum));
        Ok(Some(changed))
    }

    pub fn scan(&mut self, by: &Observation) -> io::Result<bool> {
        let file = self.dir.join("stamps.json");
        let mut stamps: HashMap<String, (Stamp, u64)> = load(&file).unwrap_or_default();
        let mut refresh = false;
        let mut changed = false;
        let vault = Vault::open(&self.root)?;
        let names = vault
            .entries()
            .iter()
            .filter(|e| !e.is_dir)
            .filter_map(|e| e.path.to_str())
            .map(|name| {
                if cfg!(windows) {
                    name.replace('\\', "/")
                } else {
                    name.to_owned()
                }
            })
            .collect::<Vec<_>>();
        let mut missing = self.known.keys().cloned().collect::<HashSet<_>>();
        for name in &names {
            missing.remove(name);
        }
        let mut faults = vec![];
        for name in names {
            match self.look(&name, by, &mut missing, &mut stamps) {
                Ok(Some(new)) => {
                    refresh = true;
                    changed |= new
                }
                Ok(None) => (),
                Err(e) => faults.push(format!("{name}: {e}")),
            }
        }
        // One unreadable note must not hide the others.
        if let Some(first) = faults.first() {
            let more = match faults.len() {
                1 => String::new(),
                n => format!(" and {} more notes", n - 1),
            };
            report(&self.dir, &format!("Cannot read {first}{more}"))
        }
        for name in missing {
            self.leave(&name)?;
            stamps.remove(&name);
            refresh = true;
            changed = true;
        }
        if changed {
            self.forget()?;
            self.flush()?;
            // Once for the whole folder: a checkout can change hundreds.
            if let Some(journal) = optional(
                File::options()
                    .append(true)
                    .open(self.dir.join("journal.jsonl")),
            )? {
                journal.sync_data()?
            }
        }
        if refresh {
            cache(&file, &serde_json::to_vec(&stamps)?)?;
        }
        Ok(changed)
    }
}

/// The same words. Line endings and trailing spaces are not a change.
pub fn alike(a: &str, b: &str) -> bool {
    rows(a)
        .map(str::trim_end)
        .filter(|l| !l.is_empty())
        .eq(rows(b).map(str::trim_end).filter(|l| !l.is_empty()))
}
