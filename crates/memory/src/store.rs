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
    pub(super) sharing: shared::Sharing,
    _lock: File,
    pub(super) known: HashMap<String, u64>,
    // Notes that went away, and when. They may come back.
    gone: HashMap<String, (u64, i64)>,
    // Old names whose files go once the lists are saved.
    stale: Vec<String>,
    /// The sessions whose work the last scan found.
    pub credited: Vec<String>,
}

pub struct Observation<'a> {
    pub author: Author,
    pub cwd: &'a Path,
    pub overlap: Option<history::Overlap<'a>>,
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

// The notes folder may have been renamed, moved or copied. Starting over
// would make everything in it the owner's, also what was held back.
fn moved_here(state: &Path, root: &Path, dir: &Path, patience: Duration) -> io::Result<()> {
    if dir.join("ready").exists() {
        return Ok(());
    }
    let mut twin: Option<(usize, PathBuf)> = None;
    for entry in fs::read_dir(state.join("memory"))? {
        let old = entry?.path();
        let Ok(before) = load::<PathBuf>(&old.join("root.json")) else {
            continue;
        };
        if old == dir || before.as_os_str().is_empty() {
            continue;
        }
        let known: HashMap<String, u64> = load(&old.join("notes.json")).unwrap_or_default();
        let same = known
            .iter()
            .filter(|(name, sum)| fs::read(root.join(name)).is_ok_and(|b| disk::key(&b) == **sum))
            .count();
        // The old path may still lead here through a link.
        let there = before.canonicalize().ok();
        let linked = there.as_deref() == Some(root);
        if !linked && (same == 0 || same * 2 < known.len()) {
            continue;
        }
        if linked || there.is_none() {
            if dir.exists() {
                fs::rename(dir, dir.with_extension(unique()))?
            }
            fs::rename(&old, dir)?;
            return save(&dir.join("root.json"), &root);
        }
        if twin.as_ref().is_none_or(|(n, _)| same > *n) {
            twin = Some((same, old))
        }
    }
    let Some((_, old)) = twin else { return Ok(()) };
    let _lock = hold(&old.join("lock"), patience)?;
    for name in ["seen", "who", "accepted"] {
        private(&dir.join(name))?;
        for entry in optional(fs::read_dir(old.join(name)))?
            .into_iter()
            .flatten()
        {
            let file = entry?;
            if !hidden(&file.path()) {
                fs::copy(file.path(), dir.join(name).join(file.file_name()))?;
            }
        }
    }
    save(&dir.join("root.json"), &root)?;
    for name in ["gone.json", "roles.json", "projects.json", "notes.json"] {
        optional(fs::copy(old.join(name), dir.join(name)))?;
    }
    save(&dir.join("ready"), &true)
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
        Self::open_recovered(state, folder, Duration::from_secs(5))
    }
    pub fn open_recovered(state: &Path, folder: &Path, patience: Duration) -> io::Result<Self> {
        let mut m = Self::open_within(state, folder, patience)?;
        // One entry that cannot be finished must not take reading away.
        if let Err(e) = m.recover() {
            report(&m.dir, &e)
        }
        Ok(m)
    }

    pub fn open_within(state: &Path, folder: &Path, patience: Duration) -> io::Result<Self> {
        let root = whereis(folder)?;
        if !root.is_dir() {
            return Err(invalid("Notes folder is missing"));
        }
        let dir = directory(state, &root);
        // Until the history is in place, others could take the folder for a
        // new one.
        let base = state.join("memory");
        private(&base)?;
        let _start = if dir.join("ready").exists() {
            None
        } else {
            Some(hold(&base.join("lock"), patience)?)
        };
        moved_here(state, &root, &dir, patience)?;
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
        let mut damage = None;
        let known = match load(&manifest) {
            Ok(known) if first || manifest.exists() => known,
            result => {
                damage = Some(result.err().unwrap_or_else(|| invalid("Missing note list")));
                inventory(&dir)?
            }
        };
        let mut m = Self {
            state: state.to_owned(),
            root,
            dir,
            roles,
            sharing: shared::Sharing::default(),
            _lock: lock,
            known,
            gone: HashMap::new(),
            stale: vec![],
            credited: vec![],
        };
        m.gone = load(&m.dir.join("gone.json")).unwrap_or_default();
        if let Some(e) = damage {
            match manifest.exists() {
                true => m.aside(&manifest, &e)?,
                false => report(&m.dir, &e),
            }
            m.flush()?
        }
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
            cache(&m.dir.join("shared-baseline"), b"")?;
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
        m.recover_action()?;
        m.signed()?;
        if m.dir.join("publish.json").exists() {
            m.retry_share();
        }
        Ok(m)
    }

    /// Whether agents get nothing of this note.
    pub fn hides(&self, note: &str) -> bool {
        zehin_core::hidden(&self.root, Path::new(note))
    }

    /// Put a damaged file of our own away. It may hold somebody's words.
    pub fn aside(&self, file: &Path, error: &dyn std::fmt::Display) -> io::Result<()> {
        let dir = self.dir.join("damaged");
        private(&dir)?;
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        let to = dir.join(format!("{name}-{}", unique()));
        report(
            &self.dir,
            &format!("Damaged, now {}: {error}", to.display()),
        );
        fs::rename(file, to)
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
        // One after the other they are the steps of one text. The session
        // that had the lock may have seen any of them.
        let mut chains: Vec<(String, Vec<String>, i64)> = vec![];
        for (time, note, old, new) in list.iter().map(|(typed, _)| typed.clone()) {
            match chains.iter_mut().rev().find(|(n, _, _)| *n == note) {
                Some((_, texts, t)) if texts.last() == Some(&old) => {
                    texts.push(new);
                    *t = time
                }
                _ => chains.push((note, vec![old, new], time)),
            }
        }
        for (note, texts, time) in chains {
            if let Err(e) = self.sign(&note, &texts, time) {
                report(&self.dir, &e)
            }
        }
        for (_, path) in list {
            fs::remove_file(path)?
        }
        Ok(())
    }

    fn sign(&mut self, note: &str, texts: &[String], time: i64) -> io::Result<()> {
        let (Some(first), Some(last)) = (texts.first(), texts.last()) else {
            return Ok(());
        };
        let seen = self.known.get(note).copied();
        let at = texts
            .iter()
            .rposition(|t| seen == Some(disk::key(t.as_bytes())));
        let from = match at {
            Some(0) => first,
            Some(i) => {
                self.claim(note, first, &texts[i], time)?;
                &texts[i]
            }
            None if seen.is_none() => first,
            // Others have written since. Guessing could sign their lines.
            None => return Ok(()),
        };
        if from == last {
            return Ok(());
        }
        self.before_typing(note, from)?;
        self.typed_at(note, from, last, time)
    }

    // The session that had the lock has already seen the new text and could
    // not know who wrote it.
    fn claim(&mut self, note: &str, old: &str, new: &str, time: i64) -> io::Result<()> {
        let (text, mut authors) = self.previous(note)?;
        let before = vec![Author::default(); rows(old).count()];
        let you = Author {
            time: Some(time),
            ..Author::named("you")
        };
        for (known, mine) in authors
            .iter_mut()
            .zip(follow(old, &before, new, &you, None).authors)
        {
            if mine == you {
                *known = mine
            }
        }
        self.remember(note, &text, &authors)?;
        self.queue_typed(note, new, &authors, you.time);
        self.trust(note, old, new)?;
        self.flush()
    }

    pub(super) fn before_typing(&mut self, note: &str, old: &str) -> io::Result<()> {
        self.welcome(note, old)?;
        let mut by = Observation::outside();
        if fs::read_dir(self.dir.join("steps"))?.next().is_some() {
            by.author = Author::named("unknown");
        }
        self.record(note, old, &by)
    }

    /// A name that nobody has seen yet may belong to a note that had another
    /// one, or that was away.
    pub(super) fn welcome(&mut self, note: &str, text: &str) -> io::Result<()> {
        if self.known.contains_key(note) {
            return Ok(());
        }
        let sum = disk::key(text.as_bytes());
        let new = self.root.join(note).canonicalize().ok();
        let from = self
            .known
            .iter()
            .filter(|(_, k)| **k == sum && !text.trim().is_empty())
            .map(|(name, _)| name.clone())
            .find(|name| {
                let path = self.root.join(name);
                !path.exists() || path.canonicalize().ok() == new
            });
        self.arrive(note, from)?;
        self.flush()
    }

    pub(super) fn typed(&mut self, note: &str, old: &str, new: &str) -> io::Result<()> {
        self.typed_at(note, old, new, now())
    }

    fn typed_at(&mut self, note: &str, old: &str, new: &str, time: i64) -> io::Result<()> {
        let root = self.root.clone();
        let by = Observation {
            author: Author {
                time: Some(time),
                ..Author::named("you")
            },
            cwd: &root,
            overlap: None,
        };
        self.record(note, new, &by)?;
        self.trust(note, old, new)
    }

    // Rules the owner writes or changes in the app are accepted, unless
    // somebody else's change was already in them.
    fn trust(&mut self, note: &str, old: &str, new: &str) -> io::Result<()> {
        if self.roles.rule(note) && alike(&self.accepted(note)?.unwrap_or_default(), old) {
            self.accept(note, new)?
        }
        Ok(())
    }

    /// The rules as the owner last left them. Agents and other programs can
    /// change the note, and removing a heading is enough to turn a rule
    /// around, so the page shows this text and not the note. None: nobody has
    /// accepted any. That a note has the right name does not make it rules.
    pub fn accepted(&self, note: &str) -> io::Result<Option<String>> {
        let file = self.dir.join("accepted").join(key(note));
        match optional(fs::read_to_string(&file)) {
            // Damaged. Ask for the rules again.
            Err(e) if e.kind() == io::ErrorKind::InvalidData => {
                self.aside(&file, &e)?;
                Ok(None)
            }
            result => result,
        }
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

    fn flush(&mut self) -> io::Result<()> {
        cache(
            &self.dir.join("notes.json"),
            &serde_json::to_vec(&self.known)?,
        )?;
        cache(
            &self.dir.join("gone.json"),
            &serde_json::to_vec(&self.gone)?,
        )?;
        for note in std::mem::take(&mut self.stale) {
            self.sharing.dirty.insert(note.clone());
            if !self.known.contains_key(&note) && !self.gone.contains_key(&note) {
                for dir in ["seen", "who"] {
                    optional(fs::remove_file(self.dir.join(dir).join(key(&note))))?;
                }
            }
        }
        if !self.sharing.batch && !self.sharing.dirty.is_empty() {
            self.retry_share();
        }
        Ok(())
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
        if self.dir.join("ready").exists() {
            self.sharing.dirty.insert(note.into());
        }
        self.known.insert(note.into(), checksum);
        self.gone.remove(note);
        Ok(())
    }

    pub(super) fn previous(&self, note: &str) -> io::Result<(String, Vec<Author>)> {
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

    pub(super) fn snapshot(
        &mut self,
        note: &str,
        text: &str,
        authors: &[Author],
    ) -> io::Result<()> {
        let next = serde_json::to_vec(&(note, text, authors))?;
        cache(&self.dir.join("snapshot.json"), &next)?;
        self.publish(note, text, authors)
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
        let time = writer.time.unwrap_or_else(now);
        let stamp = |a: &Author| Author {
            time: (a.agent != "old").then_some(time),
            ..a.clone()
        };
        let others = by.overlap.map(|(_, o)| {
            o.iter()
                .map(|(s, a)| (s.clone(), stamp(a)))
                .collect::<Vec<_>>()
        });
        let overlap = by
            .overlap
            .zip(others.as_ref())
            .map(|((s, _), o)| (s, o.as_slice()));
        let Change { authors, hunks } = follow(&before, &authors, text, &stamp(writer), overlap);
        let own = by.author.session.as_str();
        for hunk in &hunks {
            let lines = rows(&hunk.after).zip(authors.iter().skip(hunk.at - 1));
            for (_, who) in lines.filter(|(line, _)| !line.trim().is_empty()) {
                if !who.session.is_empty() && !self.credited.contains(&who.session) {
                    self.credited.push(who.session.clone())
                }
            }
            // Nobody else was there to remove it.
            if by.overlap.is_none() && !self.credited.iter().any(|s| s == own) {
                self.credited.push(own.into())
            }
        }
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
            // Only a complete, single-writer operation can be attributed
            // during overlap. A deletion alone carries no evidence.
            let mut credited = writer;
            let mut certainty = certainty;
            if by.overlap.is_some() && hunks.iter().all(|h| !h.after.is_empty()) {
                let mut lines = hunks.iter().flat_map(|h| {
                    rows(&h.after)
                        .zip(authors.iter().skip(h.at - 1))
                        .filter(|(line, _)| !line.trim().is_empty())
                        .map(|(_, a)| a)
                });
                if let Some(a) = lines.next()
                    && !a.session.is_empty()
                    && a.time == Some(time)
                    && lines.all(|other| other == a)
                {
                    credited = a;
                    certainty = "observed";
                }
            }
            let action = writer.agent == "you" && id.starts_with("owner:");
            if !action || self.logged_change(&id, note, &writer.agent)?.is_none() {
                append(
                    &self.dir.join("journal.jsonl"),
                    &json!({
                        "type":"change","id":id,"time":time,"pre":shared::hash(&before),
                        "post":shared::hash(text),"session":credited.session,"agent":credited.agent,
                        "model":credited.model,"origin":credited.origin,"cwd":by.cwd,
                        "note":note,"hunks":hunks,"certainty":certainty
                    }),
                    last,
                )?;
                if action {
                    actions::checkpoint("append");
                }
            }
            self.snapshot(note, text, &authors)?;
            if writer.agent == "you" && writer.id.is_empty() {
                self.queue_typed(note, text, &authors, Some(time));
            }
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
    // its authors. The caller saves the lists.
    fn arrive(&mut self, note: &str, from: Option<String>) -> io::Result<()> {
        let sum = |m: &Self, name: &str| {
            let away = || m.gone.get(name).map(|(sum, _)| *sum);
            m.known.get(name).copied().or_else(away)
        };
        // Another note may have taken the name of a deleted one.
        let other = from.as_ref().and_then(|from| sum(self, from));
        if let Some((sum, _)) = self.gone.remove(note)
            && other.is_none_or(|other| other == sum)
        {
            self.known.insert(note.into(), sum);
            return Ok(());
        }
        let Some(from) = from else { return Ok(()) };
        if let Some((sum, _)) = self.gone.remove(&from) {
            self.known.insert(from.clone(), sum);
        }
        let (text, authors) = self.previous(&from)?;
        self.event(json!({"type":"rename","id":unique(),"time":now(),"note":note,"from":from}))?;
        self.remember(note, &text, &authors)?;
        self.known.remove(&from);
        // Under a name that holds no rules, or those of something else, they
        // would be gone or apply elsewhere. There they stay with the old name.
        let general = |name: &str| self.roles.rules.iter().any(|r| r == name);
        let accepted = self.dir.join("accepted");
        let (old, new) = (accepted.join(key(&from)), accepted.join(key(note)));
        if self.roles.rule(note) && general(note) == general(&from) && !new.exists() {
            optional(fs::rename(old, new))?;
        }
        self.follow_entries(&from, note)?;
        self.stale.push(from);
        Ok(())
    }

    /// The notes of a folder that is about to move, as they are now.
    pub fn settle(&mut self, folder: &str) -> io::Result<()> {
        let vault = Vault::open(&self.root)?;
        for entry in vault.entries().iter().filter(|e| !e.is_dir) {
            let name = entry.path.to_str().unwrap_or_default();
            let name = name.replace(std::path::MAIN_SEPARATOR, "/");
            if under(&name, folder).is_some()
                && let Ok(text) = fs::read_to_string(self.root.join(&name))
            {
                self.welcome(&name, &text)?;
                self.record(&name, &text, &Observation::outside())?
            }
        }
        Ok(())
    }

    /// Notes that moved with their folder keep their authors and rules.
    pub fn moved(&mut self, from: &str, to: &str) -> io::Result<()> {
        let mut names = vec![];
        for (name, sum) in &self.known {
            let Some(rest) = under(name, from) else {
                continue;
            };
            let new = format!("{to}{rest}");
            if fs::read(self.root.join(&new)).is_ok_and(|b| disk::key(&b) == *sum) {
                names.push((name.clone(), new))
            }
        }
        for (old, new) in names {
            self.arrive(&new, Some(old))?
        }
        self.flush()
    }

    /// Put what agents wrote in one note behind another one, each line with
    /// its author. A note the owner wrote in stays. Returns how many lines
    /// went along.
    pub fn gather(&mut self, from: &str, to: &str) -> io::Result<usize> {
        let (source, target) = (self.path(from)?, self.path(to)?);
        let Some(text) = optional(fs::read_to_string(&source))? else {
            return Ok(0);
        };
        self.welcome(from, &text)?;
        self.record(from, &text, &Observation::outside())?;
        let written = |l: &&str| !l.trim().is_empty();
        let count = rows(&text).filter(written).count();
        let authors = self.authors(from, &text);
        let mine = |a: &Author| a.owner() || a.withheld() && a.origin.is_empty();
        let mut lines = rows(&text).zip(&authors);
        if count == 0 || lines.any(|(l, a)| written(&l) && mine(a)) {
            return Ok(0);
        }
        let Some(old) = optional(fs::read_to_string(&target))? else {
            if let Some(dir) = target.parent() {
                fs::create_dir_all(dir)?
            }
            fs::rename(&source, &target)?;
            self.arrive(to, Some(from.into()))?;
            self.flush()?;
            return Ok(count);
        };
        self.welcome(to, &old)?;
        self.record(to, &old, &Observation::outside())?;
        let block = rows(&text).collect::<Vec<_>>().join("\n");
        let block = block.trim_end();
        // Stopped halfway last time.
        if !rows(&old).collect::<Vec<_>>().join("\n").contains(block) {
            let name = Path::new(from).file_stem().unwrap_or_default();
            let lead = match rows(&old).any(|l| depth(l) == 2) {
                true => format!("\n## {}\n", name.to_string_lossy()),
                false => String::new(),
            };
            let merged = insert(&old, &format!("{lead}{block}"), false);
            let mut all = self.authors(to, &old);
            all.extend(vec![authors[0].clone(); lead.lines().count()]);
            all.extend(authors.into_iter().take(block.lines().count()));
            if rows(&merged).count() != all.len() {
                return Err(invalid("The lines do not fit together"));
            }
            let expected = Some(old.as_bytes());
            match disk::replace_entry(&target, expected, merged.as_bytes())? {
                disk::Swap::Raced => {
                    return Err(io::Error::new(
                        io::ErrorKind::WouldBlock,
                        format!("Another program is writing to {to}. Try again"),
                    ));
                }
                disk::Swap::Displaced => {
                    disk::settle_entry(&target, |left| left == old.as_bytes())?
                }
                disk::Swap::Done => (),
            }
            self.event(json!({"type":"gathered","id":unique(),"time":now(),"note":to,"from":from,"text":block}))?;
            let next = serde_json::to_vec(&(to, &merged, &all))?;
            cache(&self.dir.join("snapshot.json"), &next)?;
            self.publish(to, &merged, &all)?;
        }
        Vault::open(&self.root)?.trash(Path::new(from))?;
        self.leave(from)?;
        self.flush()?;
        Ok(count)
    }

    /// A daily folder moved before its setting changed. A matching date alone
    /// is not enough: look for this session's entry, even between scans.
    pub fn moved_day(&self, note: &str, entries: &[String]) -> io::Result<Option<String>> {
        let file = Path::new(note).file_name();
        let mut found = None;
        for e in Vault::open(&self.root)?.entries() {
            if e.is_dir || e.hidden || e.path.file_name() != file {
                continue;
            }
            let Some(name) = e.path.to_str() else {
                continue;
            };
            let name = name.replace(std::path::MAIN_SEPARATOR, "/");
            let text = fs::read_to_string(self.path(&name)?)?;
            let tracked = if self.known.contains_key(&name) {
                &name
            } else if self.known.get(note) == Some(&disk::key(text.as_bytes())) {
                note
            } else {
                continue;
            };
            if self
                .authors(tracked, &text)
                .iter()
                .any(|a| entries.contains(&a.id))
                && found.replace(name).is_some()
            {
                return Err(invalid("More than one copy of the daily note"));
            }
        }
        Ok(found)
    }

    /// The name a note has now, if it was renamed and nobody has looked yet.
    pub(super) fn renamed(&self, note: &str) -> Option<String> {
        let sum = self.known.get(note)?;
        let vault = Vault::open(&self.root).ok()?;
        vault
            .entries()
            .iter()
            .filter(|e| !e.is_dir)
            .filter_map(|e| Some(e.path.to_str()?.replace(std::path::MAIN_SEPARATOR, "/")))
            .filter(|name| !self.known.contains_key(name))
            .find(|name| fs::read(self.root.join(name)).is_ok_and(|b| disk::key(&b) == *sum))
    }

    fn leave(&mut self, note: &str) -> io::Result<()> {
        if let Some(sum) = self.known.remove(note) {
            self.sharing.dirty.insert(note.into());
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
        sums: &HashMap<u64, Vec<String>>,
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
        let mut new = false;
        if !self.known.contains_key(name) {
            let from = sums
                .get(&sum)
                .filter(|_| !text.trim().is_empty())
                .into_iter()
                .flatten()
                .find(|old| missing.contains(*old) || self.gone.contains_key(*old))
                .cloned();
            if let Some(from) = &from {
                missing.remove(from);
                stamps.remove(from);
            }
            new = self.gone.contains_key(name) || from.is_some();
            if let Err(e) = self.arrive(name, from) {
                report(&self.dir, &e)
            }
        }
        let changed = self.observe(name, text, by, false)? || new;
        stamps.insert(name.to_owned(), (stamp, sum));
        Ok(Some(changed))
    }

    pub fn scan(&mut self, by: &Observation) -> io::Result<bool> {
        let file = self.dir.join("stamps.json");
        let mut stamps: HashMap<String, (Stamp, u64)> = load(&file).unwrap_or_default();
        let mut refresh = false;
        let mut changed = false;
        self.credited.clear();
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
        // Where a note with this text may have come from.
        let mut sums: HashMap<u64, Vec<String>> = HashMap::new();
        for name in &missing {
            sums.entry(self.known[name]).or_default().push(name.clone())
        }
        for (name, (sum, _)) in &self.gone {
            sums.entry(*sum).or_default().push(name.clone())
        }
        let mut faults = vec![];
        self.sharing.batch = true;
        for name in names {
            match self.look(&name, by, &mut missing, &sums, &mut stamps) {
                Ok(Some(new)) => {
                    refresh = true;
                    changed |= new
                }
                Ok(None) => (),
                Err(e) => faults.push(format!("{name}: {e}")),
            }
        }
        // One unreadable note must not hide the others.
        self.sharing.batch = false;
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
        if self.dir.join("ready").exists() {
            self.visibility(&vault)?;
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
        if !changed && !self.sharing.dirty.is_empty() {
            self.retry_share();
        }
        self.sharing.hidden = None;
        if refresh {
            cache(&file, &serde_json::to_vec(&stamps)?)?;
        }
        Ok(changed)
    }
}

// What follows a folder, or a note, in the path of something in it.
fn under<'a>(name: &'a str, folder: &str) -> Option<&'a str> {
    let rest = name.strip_prefix(folder)?;
    (rest.is_empty() || rest.starts_with('/')).then_some(rest)
}

/// The same words. Line endings and trailing spaces are not a change.
pub fn alike(a: &str, b: &str) -> bool {
    rows(a)
        .map(str::trim_end)
        .filter(|l| !l.is_empty())
        .eq(rows(b).map(str::trim_end).filter(|l| !l.is_empty()))
}
