// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A device only publishes credits and fingerprints. Nothing read here
//! enters the local permissions or the accepted copy of the rules.
use super::*;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use unicode_normalization::UnicodeNormalization;
use zehin_core::Vault;

pub(super) fn hash(s: &str) -> String {
    format!(
        "{:032x}",
        u128::from_be_bytes(Sha256::digest(s)[..16].try_into().unwrap())
    )
}
pub(super) fn path_id(s: &str) -> String {
    hash(&s.nfc().collect::<String>())
}
pub(super) fn random() -> io::Result<String> {
    let mut b = [0; 16];
    getrandom::fill(&mut b).map_err(|_| invalid("Cannot create an identifier"))?;
    Ok(format!("{:032x}", u128::from_be_bytes(b)))
}
fn valid_id(s: &str) -> bool {
    s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit())
}
pub(super) type Reference = (String, String, usize, String);
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Event {
    pub id: String,
    pub time: i64,
    pub action: String,
    pub pair: String,
    pub left: Reference,
    pub right: Reference,
    pub values: Option<String>,
    pub target: Option<String>,
    pub revokes: Option<String>,
}
impl Event {
    fn valid(&self) -> bool {
        let valid = |r: &Reference| valid_id(&r.0) && valid_id(&r.1) && valid_id(&r.3);
        valid(&self.left)
            && valid(&self.right)
            && valid_id(&self.id)
            && valid_id(&self.pair)
            && self.values.as_deref().is_none_or(valid_id)
            && self.revokes.as_deref().is_none_or(valid_id)
            && matches!(
                self.action.as_str(),
                "report" | "keep" | "reject" | "update" | "reopen"
            )
            && matches!(self.target.as_deref(), None | Some("left" | "right"))
    }
}
#[derive(Default)]
pub(super) struct Sharing {
    pub dirty: HashSet<String>,
    pub batch: bool,
    pub hidden: Option<HashSet<String>>,
}
// Absolute first row, run length, agent, model, session digest, origin, date.
type Run = (usize, usize, String, String, String, String, Option<i64>);
#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct File {
    v: u8,
    device: String,
    seq: u64,
    notes: BTreeMap<String, (String, Vec<Run>)>,
    pub events: Vec<Event>,
    sum: String,
}
const LIMIT: u64 = 16 * 1024 * 1024;
fn field(s: &str) -> bool {
    s.len() <= 128 && !s.chars().any(char::is_control)
}
impl File {
    fn checksum(&self) -> io::Result<String> {
        Ok(format!("{:x}", Sha256::digest(serde_json::to_vec(self)?)))
    }
    fn read(path: &Path, id: &str) -> io::Result<Self> {
        use std::io::Read;
        let meta = path.symlink_metadata()?;
        if !meta.is_file() || meta.len() > LIMIT {
            return Err(invalid("Invalid memory file"));
        }
        let mut bytes = vec![];
        fs::File::open(path)?
            .take(LIMIT + 1)
            .read_to_end(&mut bytes)?;
        let mut f: Self = serde_json::from_slice(&bytes)?;
        let saved = std::mem::take(&mut f.sum);
        if f.v != 1
            || f.device != id
            || f.seq == 0
            || saved != f.checksum()?
            || !f.events.iter().all(Event::valid)
        {
            return Err(invalid("Incomplete memory file"));
        }
        for (path, (body, runs)) in &f.notes {
            if !valid_id(path) || !valid_id(body) {
                return Err(invalid("Invalid note fingerprint"));
            }
            let mut end = 0;
            for (at, n, a, m, s, o, _) in runs {
                if *at < end
                    || *n == 0
                    || !field(a)
                    || !field(m)
                    || !(s.is_empty() || valid_id(s))
                    || !matches!(o.as_str(), "" | "you" | "outside")
                {
                    return Err(invalid("Invalid credit"));
                }
                end = at.checked_add(*n).ok_or_else(|| invalid("Invalid run"))?;
            }
        }
        f.sum = saved;
        Ok(f)
    }
}
fn name(id: &str) -> String {
    format!("memory-{id}.json")
}
fn folder(root: &Path) -> io::Result<PathBuf> {
    let dir = root.join(".zehin");
    if dir.is_symlink() {
        return Err(invalid("Linked settings folder"));
    }
    Ok(dir)
}

fn hidden_notes(vault: &Vault, previous: &HashSet<String>) -> HashSet<String> {
    // A missing note may have moved with its hidden folder. Keep its old
    // reports private until the path is actually visible again.
    let mut hidden = previous.clone();
    for entry in vault.entries().iter().filter(|e| !e.is_dir) {
        let Some(path) = entry.path.to_str() else {
            continue;
        };
        if entry.hidden {
            hidden.insert(path.replace(std::path::MAIN_SEPARATOR, "/"));
        } else if !previous.is_empty() {
            if cfg!(windows) {
                hidden.remove(&path.replace('\\', "/"));
            } else {
                hidden.remove(path);
            }
        }
    }
    hidden
}

impl Memory {
    pub(super) fn peers(&self) -> io::Result<Vec<File>> {
        self.peers_with_budget(4 * LIMIT)
    }
    fn peers_with_budget(&self, budget: u64) -> io::Result<Vec<File>> {
        let cache = self.dir.join("peers");
        let own = load::<String>(&self.dir.join("device.json"))?;
        let mut all = BTreeMap::<String, (u64, File)>::new();
        let mut total = 0;
        for (i, dir) in [Some(cache.clone()), folder(&self.root).ok()]
            .into_iter()
            .enumerate()
        {
            let Some(dir) = dir else { continue };
            for entry in optional(fs::read_dir(&dir))?.into_iter().flatten() {
                let entry = entry?;
                let name = entry.file_name();
                let Some(id) = name
                    .to_str()
                    .and_then(|n| n.strip_prefix("memory-")?.strip_suffix(".json"))
                    .filter(|id| valid_id(id))
                else {
                    continue;
                };
                if id == own || all.len() >= 32 && !all.contains_key(id) {
                    continue;
                }
                let Ok(meta) = entry.metadata() else { continue };
                let len = meta.len();
                let other = total - all.get(id).map_or(0, |(size, _)| *size);
                if len > LIMIT || other + len > budget {
                    continue;
                }
                let Ok(file) = File::read(&entry.path(), id) else {
                    continue;
                };
                if all.get(id).is_some_and(|(_, old)| old.seq >= file.seq) {
                    continue;
                }
                if i == 1 {
                    private(&cache)?;
                    save(&cache.join(&name), &file)?;
                }
                total = other + len;
                all.insert(id.to_owned(), (len, file));
            }
        }
        Ok(all.into_values().map(|(_, file)| file).collect())
    }

    /// An older installation can already have credited lines. Only a
    /// window worker or the first local change pays for their first export.
    pub fn share_existing(&mut self) {
        if !self.dir.join("shared-baseline").exists() && !self.dir.join("published.json").exists() {
            self.retry_share()
        }
    }
    pub(super) fn retry_share(&mut self) {
        if let Err(e) = self.share() {
            report(&self.dir, &e)
        }
    }
    // Folder markers change independently of text and modification times.
    pub(super) fn visibility(&mut self, vault: &Vault) -> io::Result<()> {
        let previous = load::<HashSet<String>>(&self.dir.join("hidden-notes.json"))?;
        let hidden = hidden_notes(vault, &previous);
        self.sharing
            .dirty
            .extend(hidden.symmetric_difference(&previous).cloned());
        self.sharing.hidden = Some(hidden);
        Ok(())
    }
    pub fn refresh_visibility(&mut self) -> io::Result<()> {
        self.visibility(&Vault::open(&self.root)?)?;
        if self.sharing.dirty.is_empty() {
            self.sharing.hidden = None;
            return Ok(());
        }
        let result = self.share();
        self.sharing.hidden = None;
        result
    }
    pub(super) fn share(&mut self) -> io::Result<()> {
        let pending = self.dir.join("publish.json");
        let mut dirty = load::<HashSet<String>>(&pending)?;
        dirty.extend(self.sharing.dirty.drain());
        cache(&pending, &serde_json::to_vec(&dirty)?)?;
        let device = self.dir.join("device.json");
        let mut id = load::<String>(&device)?;
        if id.is_empty() {
            id = random()?;
            save(&device, &id)?;
        }
        if !valid_id(&id) {
            return Err(invalid("Invalid device id"));
        }
        let dir = folder(&self.root)?;
        private(&dir)?;
        let out = dir.join(name(&id));
        if out.is_symlink() {
            return Err(invalid("Linked memory file"));
        }
        let local = self.dir.join("published.json");
        let mut file = match optional(File::read(&local, &id)) {
            Ok(Some(file)) => file,
            Ok(None) if !out.exists() => File::default(),
            _ => File::read(&out, &id)?,
        };
        if file.seq == 0 {
            if out.exists() {
                return Err(invalid("Device file already exists"));
            }
            file.v = 1;
            file.device = id.clone();
            if !self.dir.join("shared-baseline").exists() {
                dirty.extend(self.known.keys().cloned());
            }
        }
        if let Ok(other) = File::read(&out, &id)
            && (other.seq > file.seq || other.seq == file.seq && other.sum != file.sum)
        {
            return Err(invalid("Device file changed elsewhere"));
        }
        let previous = self.dir.join("hidden-notes.json");
        let hidden = match self.sharing.hidden.take() {
            Some(set) => set,
            None => {
                let old = load(&previous)?;
                let set = hidden_notes(&Vault::open(&self.root)?, &old);
                dirty.extend(set.symmetric_difference(&old).cloned());
                set
            }
        };
        let omitted: HashSet<_> = hidden.iter().map(|n| path_id(n)).collect();
        file.notes.retain(|id, _| !omitted.contains(id));
        let peers = self.peers()?;
        for note in dirty {
            let key = path_id(&note);
            file.notes.remove(&key);
            if !self.known.contains_key(&note) || self.hides(&note) || self.roles.rule(&note) {
                continue;
            }
            let Ok((text, who)) = self.previous(&note) else {
                continue;
            };
            let mut who = self.project(&peers, &note, &text, who);
            // Passive rows never vouch for a writer on another machine.
            for a in &mut who {
                if matches!(a.agent.as_str(), "outside" | "old" | "unknown" | "")
                    || !field(&a.agent)
                    || !field(&a.model)
                {
                    *a = Author::default()
                }
            }
            let mut runs = vec![];
            let mut start = 0;
            for run in who.chunk_by(|a, b| a == b) {
                let a = &run[0];
                if !a.agent.is_empty() {
                    let session = if a.session.is_empty() || a.remote {
                        a.session.clone()
                    } else {
                        hash(&a.session)
                    };
                    runs.push((
                        start,
                        run.len(),
                        a.agent.clone(),
                        a.model.clone(),
                        session,
                        a.origin.clone(),
                        a.time,
                    ));
                }
                start += run.len()
            }
            if !runs.is_empty() {
                file.notes.insert(key, (hash(&text), runs));
            }
        }
        file.events = self
            .local_events()?
            .into_iter()
            .map(|x| x.event)
            .filter(|e| !omitted.contains(&e.left.0) && !omitted.contains(&e.right.0))
            .collect();
        file.seq = file
            .seq
            .checked_add(1)
            .ok_or_else(|| invalid("Invalid sequence"))?;
        file.sum.clear();
        file.sum = file.checksum()?;
        let bytes = serde_json::to_vec(&file)?;
        if bytes.len() as u64 > LIMIT {
            return Err(invalid("Memory file too large"));
        }
        cache(&local, &bytes)?;
        actions::checkpoint("publish");
        cache(&out, &bytes)?;
        if !hidden.is_empty() || previous.exists() {
            cache(&previous, &serde_json::to_vec(&hidden)?)?;
        }
        fs::remove_file(pending)
    }
    pub(super) fn displayed(&self, peers: &[File], note: &str, text: &str) -> Vec<Author> {
        let local = self.authors(note, text);
        if peers.is_empty() || self.hides(note) || self.roles.rule(note) {
            return local;
        }
        self.project(peers, note, text, local)
    }

    fn project(&self, peers: &[File], note: &str, text: &str, local: Vec<Author>) -> Vec<Author> {
        if peers.is_empty() {
            return local;
        }
        let id = path_id(note);
        let mut displayed = overlay(peers, note, text, local);
        if !displayed
            .iter()
            .any(|a| matches!(a.agent.as_str(), "outside" | "old" | "unknown"))
        {
            return displayed;
        }
        for file in peers {
            let Some((body, _)) = file.notes.get(&id) else {
                continue;
            };
            if *body == hash(text) {
                continue;
            }
            // A save may have overtaken the peer file. Only carry unchanged
            // lines across verified versions of this particular note.
            let Ok(versions) = self.versions_since(note, text, body) else {
                continue;
            };
            let base = &versions[0];
            let mut remote = overlay(
                std::slice::from_ref(file),
                note,
                base,
                vec![Author::default(); rows(base).count()],
            );
            for texts in versions.windows(2) {
                remote =
                    history::follow(&texts[0], &remote, &texts[1], &Author::default(), None).authors
            }
            for (a, b) in displayed.iter_mut().zip(remote) {
                if b.remote
                    && !a.remote
                    && matches!(a.agent.as_str(), "outside" | "old" | "unknown")
                {
                    *a = b
                }
            }
        }
        displayed
    }

    pub fn line_authors(
        &self,
        note: &str,
        base: Option<&str>,
        current: &str,
        dirty: bool,
    ) -> io::Result<Value> {
        self.path(note)?;
        let peers = self.peers()?;
        let old = base.filter(|_| dirty).unwrap_or(current);
        let authors = self.displayed(&peers, note, old);
        let mut who = if old != current {
            let writer = Author {
                unsaved: true,
                ..Author::named("you")
            };
            history::follow(old, &authors, current, &writer, None).authors
        } else {
            authors
        };
        if current.ends_with('\n') || who.is_empty() {
            who.push(Author::named("unknown"))
        }
        let mut first = 0;
        let mut runs = vec![];
        for r in who.chunk_by(|a, b| a == b) {
            let a = credit(&r[0]);
            runs.push(json!({"first":first,"count":r.len(),"author":a}));
            first += r.len();
        }
        Ok(json!({"lines":first,"runs":runs}))
    }
}
fn overlay(peers: &[File], note: &str, text: &str, mut who: Vec<Author>) -> Vec<Author> {
    let key = path_id(note);
    let sum = hash(text);
    let mut used = vec![false; who.len()];
    for peer in peers {
        let Some((body, runs)) = peer.notes.get(&key) else {
            continue;
        };
        if *body != sum || runs.last().is_some_and(|r| r.0 + r.1 > who.len()) {
            continue;
        }
        for (at, n, a, m, s, o, t) in runs {
            let writer = Author {
                agent: a.clone(),
                model: m.clone(),
                session: s.clone(),
                origin: o.clone(),
                time: *t,
                remote: true,
                ..Default::default()
            };
            for i in *at..at + n {
                let local = &mut who[i];
                if used[i] {
                    if *local != writer {
                        *local = Author::named("unknown")
                    }
                } else if matches!(local.agent.as_str(), "outside" | "unknown" | "old" | "") {
                    *local = writer.clone();
                    used[i] = true;
                }
            }
        }
    }
    who
}
pub(super) fn credit(a: &Author) -> Value {
    let kind = match a.agent.as_str() {
        "old" | "unknown" | "" => "unknown",
        "outside" => "outside",
        "you" => "you",
        _ if a.origin == "outside" => "outside",
        _ if a.origin == "you" => "through",
        _ => "agent",
    };
    let present = |s: &String| (!s.is_empty()).then(|| s.clone());
    let named = !matches!(a.agent.as_str(), "old" | "unknown" | "" | "outside" | "you");
    json!({
        "kind":kind,"agent":named.then_some(&a.agent),"model":present(&a.model),
        "session":present(&a.session),"time":a.time,"remote":a.remote,
        "unsaved":a.unsaved,"fromBefore":a.agent=="old"
    })
}

#[test]
fn replacing_a_cached_peer_counts_its_size_once() {
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let m = Memory::open(state.path(), root.path()).unwrap();
    let dir = folder(&m.root).unwrap();
    private(&dir).unwrap();
    let device = random().unwrap();
    let path = dir.join(name(&device));
    for seq in 1..=2 {
        let mut file = File {
            v: 1,
            device: device.clone(),
            seq,
            ..Default::default()
        };
        file.sum = file.checksum().unwrap();
        save(&path, &file).unwrap();
        let budget = path.metadata().unwrap().len();
        assert_eq!(m.peers_with_budget(budget).unwrap()[0].seq, seq);
        assert!(m.peers_with_budget(budget - 1).unwrap().is_empty());
    }
}
