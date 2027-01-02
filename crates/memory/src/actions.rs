// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Reverse a recorded operation only when its result survived every later edit.
use super::*;
use history::Hunk;
use review::{Decision, page};
use serde_json::{Value, json};
use shared::{credit, hash, random};
use std::collections::HashMap;
use std::io::{BufRead, BufReader};

#[derive(Serialize, Deserialize)]
pub(super) struct Action {
    pub note: String,
    pub before: String,
    pub after: String,
    pub op: String,
    pub time: i64,
    pub answer: Option<Decision>,
}
fn handle(v: &Value) -> String {
    if v["agent"] == "you" && v["id"].as_str().is_some_and(|s| s.starts_with("owner:")) {
        v["id"].as_str().unwrap().into()
    } else {
        hash(&v.to_string())
    }
}
/// The change an owner's entry put back.
fn undone(id: &str) -> Option<&str> {
    id.strip_prefix("owner:")?.split_once(':').map(|(_, h)| h)
}
fn author(v: &Value) -> Author {
    let field = |k: &str| v[k].as_str().unwrap_or_default().to_owned();
    if v["certainty"] == "overlap" {
        return Author::named("unknown");
    }
    Author {
        agent: field("agent"),
        session: field("session"),
        model: field("model"),
        origin: field("origin"),
        time: v["time"].as_i64(),
        ..Default::default()
    }
}
fn eligible(v: &Value) -> bool {
    let a = author(v);
    !matches!(a.agent.as_str(), "" | "unknown" | "old" | "outside" | "you")
        || a.agent == "you" && handle(v).starts_with("owner:")
}
fn length(s: &str) -> usize {
    s.split_inclusive('\n').count()
}
fn hunks(v: &Value) -> io::Result<Vec<Hunk>> {
    let h: Vec<Hunk> = serde_json::from_value(v["hunks"].clone())?;
    let mut end = 0;
    for x in &h {
        if x.at <= end || x.at > isize::MAX as usize || x.before == x.after {
            return Err(invalid("history_gap"));
        }
        end = x.at - 1 + length(&x.after)
    }
    if h.is_empty() {
        return Err(invalid("history_gap"));
    }
    Ok(h)
}
fn inverse(text: &str, changes: &[Hunk]) -> io::Result<String> {
    let mut lines = text.split_inclusive('\n').collect::<Vec<_>>();
    for h in changes.iter().rev() {
        let start = h.at - 1;
        let end = start + length(&h.after);
        if lines.get(start..end).is_none_or(|l| l.concat() != h.after) {
            return Err(invalid("history_gap"));
        }
        // Keep an ending needed by a later row.
        let tail = end < lines.len();
        let old = h.before.as_str();
        if tail && !old.is_empty() && !old.ends_with('\n') {
            if h.after.trim_end_matches(['\r', '\n']) == old {
                continue;
            }
            return Err(invalid("overlap"));
        }
        if start == 0 && h.after.starts_with('\u{feff}') && old == "\u{feff}" && tail {
            return Err(invalid("overlap"));
        }
        lines.splice(start..end, old.split_inclusive('\n'));
    }
    // Adjacent hunks may restore the final line ending separately.
    if lines.iter().rev().skip(1).any(|row| !row.ends_with('\n')) {
        return Err(invalid("overlap"));
    }
    let result = lines.concat();
    if result
        .strip_prefix('\u{feff}')
        .unwrap_or(&result)
        .contains('\u{feff}')
    {
        return Err(invalid("overlap"));
    }
    Ok(result)
}
// Each following hunk's position is already relative to its preceding hunks.
fn shift(targets: &mut [Hunk], h: &Hunk) -> io::Result<()> {
    let start = h.at - 1;
    let removed = length(&h.before);
    let added = length(&h.after);
    for t in targets {
        let a = t.at - 1;
        let n = length(&t.after);
        // A lone signature has no row whose ending could be extended.
        if t.before == "\u{feff}" || t.after == "\u{feff}" {
            return Err(invalid("overlap"));
        }
        // Appending below an unterminated last row changes only its ending.
        if a == start
            && h.before == t.after
            && !h.before.is_empty()
            && !h.before.ends_with('\n')
            && let Some(eol @ ("\n" | "\r\n")) = h.after.strip_prefix(&h.before)
        {
            t.after.push_str(eol);
            if !t.before.is_empty() && !t.before.ends_with('\n') {
                t.before.push_str(eol)
            }
            continue;
        }
        if a == start && (n == 0 || removed != 0) {
            return Err(invalid("overlap"));
        }
        if start + removed <= a {
            t.at =
                t.at.checked_sub(removed)
                    .and_then(|p| p.checked_add(added))
                    .ok_or_else(|| invalid("history_gap"))?;
        } else if start < a + n {
            return Err(invalid("overlap"));
        }
    }
    Ok(())
}
impl Memory {
    fn journal(&self, mut read: impl FnMut(Value) -> io::Result<()>) -> io::Result<()> {
        let Some(f) = optional(fs::File::open(self.dir.join("journal.jsonl")))? else {
            return Ok(());
        };
        let mut input = BufReader::new(f);
        let mut line = Vec::new();
        loop {
            line.clear();
            if input.read_until(b'\n', &mut line)? == 0 || !line.ends_with(b"\n") {
                break;
            }
            read(serde_json::from_slice(&line).map_err(|_| invalid("damaged"))?)?;
        }
        Ok(())
    }
    pub(super) fn versions_since(
        &self,
        note: &str,
        current: &str,
        body: &str,
    ) -> io::Result<Vec<String>> {
        let mut events = std::collections::VecDeque::new();
        self.journal(|v| {
            if v["note"] == note && v["type"] == "change" {
                if events.len() == 32 {
                    events.pop_front();
                }
                events.push_back(v);
            }
            Ok(())
        })?;
        let mut versions = vec![current.to_owned()];
        let mut bytes = current.len();
        for v in events.iter().rev() {
            let text = versions.last().unwrap();
            if v["post"] != hash(text) || bytes > 8 * 1024 * 1024 {
                break;
            }
            let prev = inverse(text, &hunks(v)?)?;
            if v["pre"] != hash(&prev) {
                break;
            }
            bytes += prev.len();
            versions.push(prev);
            if v["pre"] == body {
                versions.reverse();
                return Ok(versions);
            }
        }
        Err(invalid("history_gap"))
    }
    pub(super) fn logged_change(
        &self,
        id: &str,
        note: &str,
        agent: &str,
    ) -> io::Result<Option<Value>> {
        let mut change = None;
        self.journal(|v| {
            if v["id"] == id && v["note"] == note && v["agent"] == agent && v["type"] == "change" {
                change = Some(v);
            }
            Ok(())
        })?;
        Ok(change)
    }
    pub fn changes(&self, q: &Value) -> io::Result<Value> {
        // A folder's history can be much bigger than all its current notes.
        let limit = q["limit"].as_u64().unwrap_or(50).clamp(1, 200) as usize;
        let mut items = std::collections::VecDeque::new();
        let mut cursor = q["cursor"].as_str();
        let mut undoes = HashMap::<String, String>::new();
        let mut put_back = HashMap::<String, bool>::new();
        self.journal(|v| {
            if v["type"] != "change" || !eligible(&v) {
                return Ok(());
            }
            let note = v["note"].as_str().ok_or_else(|| invalid("damaged"))?;
            let id = handle(&v);
            // Putting back an undo brings the change before it into the note again.
            if let Some(target) = undone(&id) {
                undoes.insert(id.clone(), target.to_owned());
                let (mut at, mut state) = (Some(target.to_owned()), true);
                while let Some(change) = at {
                    at = undoes.get(&change).cloned();
                    put_back.insert(change, state);
                    state = !state;
                }
            }
            if cursor.is_none() && q["cursor"].is_string() {
                return Ok(());
            }
            if cursor == Some(&id) {
                cursor = None;
                return Ok(());
            }
            let project = self.scope(note);
            if ["note", "agent", "model", "session"]
                .iter()
                .any(|k| !q[*k].is_null() && q[*k] != v[*k])
                || !q["project"].is_null() && q["project"] != project
            {
                return Ok(());
            }
            let undo = undone(&id);
            let blocks = hunks(&v)?
                .into_iter()
                .map(|h| {
                    json!({
                        "line":h.at-1,"before":h.before,"after":h.after
                    })
                })
                .collect::<Vec<_>>();
            let reason = if self.roles.rule(note) {
                Some("rule")
            } else if v["post"].is_null() {
                Some("history_gap")
            } else {
                None
            };
            items.push_front(json!({
                "id":id,"note":note,"project":project,"author":credit(&author(&v)),
                "time":v["time"],"hunks":blocks,"undoOf":undo,
                "restorable":reason.is_none(),"reason":reason
            }));
            if items.len() > limit + 1 {
                items.pop_back();
            }
            Ok(())
        })?;
        if cursor.is_some() {
            return Err(invalid("stale"));
        }
        for item in &mut items {
            if let Some(&gone) = item["id"].as_str().and_then(|id| put_back.get(id)) {
                item["restorable"] = false.into();
                item["reason"] = if gone { "put_back" } else { "returned" }.into();
            }
        }
        page(items.into_iter(), &json!({"limit":limit}))
    }
    pub fn restore(&mut self, id: &str) -> io::Result<Value> {
        let mut note = String::new();
        let mut history = vec![];
        self.journal(|v| {
            if v["type"] == "change" && handle(&v) == id {
                if !history.is_empty() || !eligible(&v) {
                    return Err(invalid("ambiguous"));
                }
                note = v["note"].as_str().ok_or_else(|| invalid("damaged"))?.into();
            }
            if note.is_empty() {
                return Ok(());
            }
            if v["type"] == "rename" && v["from"] == note {
                note = v["note"].as_str().ok_or_else(|| invalid("damaged"))?.into();
            } else if v["note"] == note {
                match v["type"].as_str() {
                    Some("change") => history.push(v),
                    Some("gone" | "rename" | "gathered") => return Err(invalid("history_gap")),
                    _ => (),
                }
            }
            Ok(())
        })?;
        let first = history.first().ok_or_else(|| invalid("missing"))?;
        let mut targets = hunks(first)?;
        let before = self.live(&note)?;
        let (seen, authors) = self.previous(&note)?;
        for event in history.iter().skip(1) {
            for h in hunks(event)? {
                shift(&mut targets, &h)?
            }
        }
        if seen != before {
            for h in
                history::follow(&seen, &authors, &before, &Author::named("outside"), None).hunks
            {
                shift(&mut targets, &h)?
            }
        }
        let mut replay = seen;
        for event in history.iter().rev() {
            if event["post"] != hash(&replay) {
                return Err(invalid("history_gap"));
            }
            replay = inverse(&replay, &hunks(event)?)?;
            if event["pre"] != hash(&replay) {
                return Err(invalid("history_gap"));
            }
        }
        let after = inverse(&before, &targets)?;
        self.apply(Action {
            note,
            before,
            after,
            op: format!("owner:{}:{id}", random()?),
            time: now(),
            answer: None,
        })
    }
    pub(super) fn live(&self, note: &str) -> io::Result<String> {
        fs::read_to_string(self.path(note)?)
    }
    // A hook can still claim unseen disk edits. Once seen, the checked
    // swap and the owner record under this lock suffice, even mid-command.
    fn step_in_progress(&self) -> io::Result<bool> {
        for entry in fs::read_dir(self.dir.join("steps"))? {
            let path = entry?.path();
            if !hidden(&path) && load::<Step>(&path).is_ok_and(|step| step.fresh()) {
                return Ok(true);
            }
        }
        Ok(false)
    }
    pub(super) fn apply(&mut self, a: Action) -> io::Result<Value> {
        if self.roles.rule(&a.note) {
            return Err(invalid("rule"));
        }
        if a.before == a.after {
            return Err(invalid("stale"));
        }
        let intent = self.dir.join("action.json");
        if intent.try_exists()?
            || self.waiting()?.iter().any(|x| x.0 == a.note)
            || (self.previous(&a.note)?.0 != a.before && self.step_in_progress()?)
        {
            return Err(invalid("busy"));
        }
        let path = self.path(&a.note)?;
        if fs::read(&path)? != a.before.as_bytes() {
            return Err(invalid("changed"));
        }
        self.record(&a.note, &a.before, &Observation::outside())?;
        save(&intent, &a)?;
        checkpoint("intent");
        let swap = disk::replace_entry(&path, Some(a.before.as_bytes()), a.after.as_bytes())?;
        checkpoint("swap");
        if matches!(swap, disk::Swap::Raced) {
            fs::remove_file(intent)?;
            return Err(invalid("changed"));
        }
        self.finish_action(&a)?;
        if matches!(swap, disk::Swap::Displaced) {
            return Err(invalid("displaced"));
        }
        Ok(
            json!({"note":a.note,"change":a.op,"undoOf":a.op.splitn(3,':').nth(2),"sharedPending":self.dir.join("publish.json").exists()}),
        )
    }
    pub(super) fn recover_action(&mut self) -> io::Result<()> {
        let path = self.dir.join("action.json");
        let Some(bytes) = optional(fs::read(&path))? else {
            return Ok(());
        };
        let result = serde_json::from_slice::<Action>(&bytes)
            .map_err(io::Error::from)
            .and_then(|a| self.finish_action(&a));
        if let Err(e) = result {
            report(&self.dir, &e);
            if e.to_string() == "changed" || e.kind() == io::ErrorKind::NotFound {
                self.aside(&path, &e)?
            }
        }
        Ok(())
    }
    fn finish_action(&mut self, a: &Action) -> io::Result<()> {
        let path = self.path(&a.note)?;
        let intent = self.dir.join("action.json");
        disk::settle_entry(&path, |bytes| {
            bytes == a.before.as_bytes() || a.after.as_bytes().starts_with(bytes)
        })?;
        let now = fs::read_to_string(path)?;
        if now == a.before {
            return fs::remove_file(intent);
        }
        if now != a.after {
            return Err(invalid("changed"));
        }
        let writer = Author {
            agent: "you".into(),
            id: a.op.clone(),
            time: Some(a.time),
            ..Default::default()
        };
        self.record(
            &a.note,
            &now,
            &Observation {
                author: writer,
                ..Observation::outside()
            },
        )?;
        checkpoint("record");
        if let Some(answer) = &a.answer {
            self.add_event(answer.clone())?
        }
        checkpoint("answer");
        fs::remove_file(intent)
    }
}
#[cfg(not(test))]
pub(super) fn checkpoint(_: &str) {}
#[cfg(test)]
pub(super) fn checkpoint(point: &str) {
    if env::var("ZEHIN_TEST_CRASH").as_deref() == Ok(point) {
        std::process::exit(77)
    }
}

#[cfg(test)]
#[test]
fn interrupted_owner_action() {
    use std::process::Command;
    if let Ok(dir) = env::var("ZEHIN_TEST_ACTION_DIR") {
        let mut m = Memory::open(Path::new(&dir), &Path::new(&dir).join("notes")).unwrap();
        let pair = m.conflicts(&json!({})).unwrap()["items"][0].clone();
        m.decide(&json!({"action":"update","id":pair["id"]}))
            .unwrap();
        panic!("crash point not reached");
    }
    for point in ["intent", "swap", "append", "record", "answer", "publish"] {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("notes");
        fs::create_dir(&root).unwrap();
        let old = "## 2026-01-01\nPrice:: 12\r\n";
        let new = "## 2026-01-01\nPrice:: 24\r\n";
        let p = root.join("A.md");
        fs::write(&p, old).unwrap();
        fs::write(root.join("B.md"), "## 2026-02-01\nPrice:: 24\n").unwrap();
        drop(Memory::open(dir.path(), &root).unwrap());
        let status = Command::new(env::current_exe().unwrap())
            .args(["--exact", "actions::interrupted_owner_action"])
            .env("ZEHIN_TEST_ACTION_DIR", dir.path())
            .env("ZEHIN_TEST_CRASH", point)
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(77));
        for _ in 0..2 {
            let m = Memory::open(dir.path(), &root).unwrap();
            let done = point != "intent";
            assert_eq!(
                fs::read_to_string(&p).unwrap(),
                if done { new } else { old }
            );
            for list in [m.decisions(&json!({})), m.changes(&json!({}))] {
                assert_eq!(
                    list.unwrap()["items"].as_array().unwrap().len(),
                    usize::from(done),
                    "{point}"
                )
            }
        }
    }
}
