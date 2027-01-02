// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Pair actual passages. The search index can suggest passages but never
//! stores or decides what a pair means.
use super::*;
use actions::Action;
use serde_json::{Value, json};
use shared::{Event, File, Reference, credit, hash, path_id, random};
use std::collections::{BTreeMap, HashMap, HashSet};
use unicode_normalization::UnicodeNormalization;
use unicode_segmentation::UnicodeSegmentation;
use zehin_core::{Document, Kind, Vault, byte_at, utf16_len};

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Decision {
    pub event: Event,
    left: Value,
    right: Value,
    change: Option<String>,
}

pub(super) fn page(items: impl Iterator<Item = Value>, q: &Value) -> io::Result<Value> {
    let limit = q["limit"].as_u64().unwrap_or(50).clamp(1, 200) as usize;
    let mut cursor = q["cursor"].as_str();
    let mut out = vec![];
    let mut next = None;
    for item in items {
        if let Some(id) = cursor {
            if item["id"] == id {
                cursor = None
            }
            continue;
        }
        let matches = |k: &str| {
            q[k].is_null()
                || item[k] == q[k]
                || ["left", "right"].iter().any(|s| item[*s][k] == q[k])
        };
        let author = |k: &str| {
            q[k].is_null()
                || [&item, &item["left"], &item["right"]]
                    .iter()
                    .any(|s| s["author"][k] == q[k])
        };
        if !matches("note")
            || !matches("project")
            || !["agent", "model", "session"].iter().all(|k| author(k))
        {
            continue;
        }
        if out.len() == limit {
            next = out.last().map(|v: &Value| v["id"].clone());
            break;
        }
        out.push(item)
    }
    if cursor.is_some() {
        return Err(invalid("stale"));
    }
    Ok(json!({"items":out,"next":next}))
}
fn digest(v: Value) -> String {
    hash(&v.to_string())
}
fn pair(a: &Reference, b: &Reference) -> String {
    digest(json!(["pair", a.min(b), a.max(b)]))
}
fn day(s: &str) -> Option<&str> {
    s.split(|c: char| !c.is_ascii_digit() && c != '-')
        .find(|x| x.len() == 10 && x.parse::<jiff::civil::Date>().is_ok())
}
fn normalized(s: &str) -> String {
    s.trim().nfc().collect()
}
struct Fact {
    key: Option<String>,
    value: String,
    reference: Reference,
    side: Value,
}
impl Fact {
    fn time(&self) -> Option<i64> {
        if matches!(
            self.side["author"]["kind"].as_str(),
            Some("outside" | "unknown")
        ) {
            return None;
        }
        let time = self.side["author"]["time"].as_i64()?;
        (time > 0 && time <= now()).then_some(time)
    }
}
fn order(a: &Fact, b: &Fact, hint: Option<&str>) -> (Option<String>, &'static str) {
    use std::cmp::Ordering::*;
    let side = |ord| match ord {
        Greater => Some("left".into()),
        Less => Some("right".into()),
        Equal => None,
    };
    if let (Some(x), Some(y)) = (a.side["date"].as_str(), b.side["date"].as_str())
        && x != y
    {
        return (side(x.cmp(y)), "date");
    }
    if let Some(h) = hint {
        return (Some(h.into()), "reported");
    }
    if a.side["date"] == b.side["date"]
        && let (Some(x), Some(y)) = (a.time(), b.time())
        && x != y
    {
        return (side(x.cmp(&y)), "written");
    }
    (None, "unknown")
}
// LCS over word boundaries. Spaces between changed tokens are included.
fn parts(a: &str, b: &str, from: usize) -> Vec<[usize; 2]> {
    let tokens = |s: &str| {
        s.split_word_bounds()
            .take(257)
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let (x, y) = (tokens(a), tokens(b));
    if x.len() > 256 || y.len() > 256 {
        return vec![[from, from + utf16_len(a)]];
    }
    let mut table = vec![vec![0usize; y.len() + 1]; x.len() + 1];
    for i in (0..x.len()).rev() {
        for j in (0..y.len()).rev() {
            table[i][j] = if x[i] == y[j] {
                table[i + 1][j + 1] + 1
            } else {
                table[i + 1][j].max(table[i][j + 1])
            };
        }
    }
    let (mut j, mut pos) = (0, from);
    let mut result: Vec<[usize; 2]> = vec![];
    let mut gap = false;
    for (i, t) in x.iter().enumerate() {
        while j < y.len() && t != &y[j] && table[i][j + 1] > table[i + 1][j] {
            j += 1
        }
        let end = pos + utf16_len(t);
        if y.get(j) == Some(t) {
            j += 1;
            if !t.trim().is_empty() {
                gap = false
            }
        } else if !t.trim().is_empty() {
            if gap {
                result.last_mut().unwrap()[1] = end
            } else {
                result.push([pos, end])
            }
            gap = true
        }
        pos = end;
    }
    result
}
fn endpoint(a: &Fact, b: &Fact) -> Value {
    let mut v = a.side.clone();
    v["parts"] = json!(parts(
        &a.value,
        &b.value,
        v["from"].as_u64().unwrap() as usize
    ));
    v
}
fn statement(line: &str) -> &str {
    replaced::dated(replaced::now(line)).1.trim()
}
fn key_value(s: &str) -> Option<(String, &str)> {
    let (k, v) = s.split_once(":: ")?;
    let key = normalized(k)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let name = key.starts_with(char::is_alphabetic)
        && !k.ends_with(char::is_whitespace)
        && key.chars().count() <= 48
        && key.split_whitespace().count() <= 5
        && key.chars().all(|c| {
            c.is_alphanumeric()
                || matches!(c, ' ' | '-' | '_')
                || unicode_normalization::char::is_combining_mark(c)
        });
    (name && !v.trim().is_empty()).then_some((key, v.trim()))
}
fn ordinary(doc: &Document, i: usize) -> bool {
    let s = doc.line(i);
    matches!(
        doc.block(i).kind,
        Kind::Text | Kind::Bullet | Kind::Number | Kind::Task
    ) && !s.trim().is_empty()
        && !starter::explains(s)
        && replaced::crossed_out(s).is_none()
}
impl Memory {
    pub(super) fn scope(&self, note: &str) -> String {
        let projects = &self.roles.projects;
        if !projects.is_empty()
            && let Some(p) = Path::new(note)
                .strip_prefix(projects)
                .ok()
                .and_then(|p| p.iter().next())
                .and_then(|p| p.to_str())
        {
            return format!("{projects}/{}", p.strip_suffix(".md").unwrap_or(p))
                .nfc()
                .collect();
        }
        note.split_once('/').map_or("", |x| x.0).nfc().collect()
    }
    pub fn reviewable(&self, note: &str) -> bool {
        self.path(note).is_ok()
            && !self.hides(note)
            && !self.roles.rule(note)
            && ![&self.roles.archive, &self.roles.templates]
                .iter()
                .any(|dir| !dir.is_empty() && Path::new(note).starts_with(dir))
    }
    fn facts(&self, note: &str, text: &str, peers: &[File], prose: bool) -> Vec<Fact> {
        if !prose && !text.contains("::") {
            return vec![];
        }
        let Ok(doc) = Document::from_bytes(text.as_bytes()) else {
            return vec![];
        };
        let writers = self.displayed(peers, note, text);
        let mut seen = HashMap::new();
        let mut heading = "";
        let mut result = vec![];
        for (i, writer) in writers.iter().enumerate() {
            let line = doc.line(i);
            if doc.block(i).kind == Kind::Heading {
                heading = line.trim_start_matches('#').trim();
                continue;
            }
            if !ordinary(&doc, i) {
                continue;
            }
            let s = statement(line);
            let mut add = |key: Option<String>, value: &str| {
                if value.is_empty() {
                    return;
                }
                let identity = if key.is_some() { line } else { value };
                let occurrence = seen.entry(hash(identity)).or_insert(0);
                let reference = (path_id(note), hash(identity), *occurrence, hash(value));
                *occurrence += 1;
                let start = value.as_ptr() as usize - line.as_ptr() as usize;
                let from = utf16_len(&line[..start]);
                let date = day(value)
                    .or_else(|| replaced::dated(line).0.and_then(day))
                    .or_else(|| day(heading))
                    .or_else(|| day(note.rsplit('/').next()?));
                let context = |n: usize| doc.line(n).chars().take(160).collect::<String>();
                let side = json!({
                    "note":note,"line":i,"text":line,"from":from,"to":from+utf16_len(value),
                    "author":credit(writer),"date":date,"heading":heading,
                    "previous":i.checked_sub(1).map(context),
                    "next":(i+1<doc.line_count()).then(||context(i+1))
                });
                result.push(Fact {
                    key,
                    value: value.to_owned(),
                    reference,
                    side,
                })
            };
            if let Some((key, value)) = key_value(s) {
                add(Some(key), value)
            } else if prose {
                for sentence in s.unicode_sentences() {
                    add(None, sentence.trim())
                }
            }
        }
        result
    }
    pub(super) fn local_events(&self) -> io::Result<Vec<Decision>> {
        load(&self.dir.join("decisions.json"))
    }
    pub(super) fn add_event(&mut self, d: Decision) -> io::Result<()> {
        let mut list = self.local_events()?;
        if !list.iter().any(|x| x.event.id == d.event.id) {
            list.push(d);
            save(&self.dir.join("decisions.json"), &list)?;
        }
        self.retry_share();
        Ok(())
    }
    fn events(&self, peers: &[File]) -> io::Result<Vec<Decision>> {
        let mut list = self.local_events()?;
        let mut ids: HashSet<_> = list.iter().map(|d| d.event.id.clone()).collect();
        for e in peers.iter().flat_map(|f| &f.events) {
            if ids.insert(e.id.clone()) && e.pair == pair(&e.left, &e.right) {
                list.push(Decision {
                    event: e.clone(),
                    left: Value::Null,
                    right: Value::Null,
                    change: None,
                })
            }
        }
        list.sort_by_key(|d| std::cmp::Reverse(d.event.time));
        Ok(list)
    }
    fn resolve_ref(&self, path: &str, quote: Option<&str>) -> io::Result<Fact> {
        let (note, n) = path
            .rsplit_once(':')
            .ok_or_else(|| invalid("Expected note.md:line"))?;
        let at = n
            .parse::<usize>()
            .ok()
            .and_then(|n| n.checked_sub(1))
            .ok_or_else(|| invalid("Invalid line"))?;
        if !self.reviewable(note) {
            return Err(invalid("Unavailable note"));
        }
        let text = self.live(note)?;
        let mut facts = self.facts(note, &text, &[], true).into_iter().filter(|f| {
            f.side["line"] == at && quote.is_none_or(|q| !q.is_empty() && f.value.contains(q))
        });
        let f = facts
            .next()
            .ok_or_else(|| invalid("No matching sentence"))?;
        if facts.next().is_some() {
            return Err(invalid("Quote one sentence on the line"));
        }
        Ok(f)
    }
    pub fn contradict(&mut self, args: &[String]) -> io::Result<String> {
        if !self.review_enabled()? {
            return Err(invalid("Agent checks are off"));
        }
        let (args, target) = match args {
            [rest @ .., flag, s] if flag == "--newer" && matches!(s.as_str(), "left" | "right") => {
                (rest, Some(s.clone()))
            }
            other => (other, None),
        };
        let (a, b) = match args {
            [x, y] => (self.resolve_ref(x, None)?, self.resolve_ref(y, None)?),
            [x, u, y, v] => (self.resolve_ref(x, Some(u))?, self.resolve_ref(y, Some(v))?),
            _ => {
                return Err(invalid(
                    "Expected two note.md:line references and optional quotes",
                ));
            }
        };
        if normalized(&a.value) == normalized(&b.value) {
            return Err(invalid("The two sentences are the same"));
        }
        let id = pair(&a.reference, &b.reference);
        let list = self.events(&self.peers()?)?;
        if list.iter().any(|d| {
            d.event.pair == id
                && d.event.action == "report"
                && (target.is_none() || d.event.target.is_some())
        }) || settled(&list, &id, &content(&a, &b))
        {
            return Ok("Already recorded.\n".into());
        }
        let event = Event {
            id: random()?,
            time: now(),
            action: "report".into(),
            left: a.reference,
            right: b.reference,
            pair: id,
            values: None,
            target,
            revokes: None,
        };
        self.add_event(Decision {
            event,
            left: Value::Null,
            right: Value::Null,
            change: None,
        })?;
        Ok("Reported for the owner to review.\n".into())
    }
}
// Locations identify the exact edit. Answers follow the words instead.
fn content(a: &Fact, b: &Fact) -> String {
    let words = |f: &Fact| digest(json!([f.key, normalized(&f.value)]));
    let (x, y) = (words(a), words(b));
    digest(json!(["content", (&x).min(&y), (&x).max(&y)]))
}
fn revoked(list: &[Decision], e: &Event) -> bool {
    list.iter().any(|d| {
        d.event.action == "reopen"
            && d.event.revokes.as_ref() == Some(&e.id)
            && d.event.pair == e.pair
    })
}
fn settled(list: &[Decision], id: &str, values: &str) -> bool {
    list.iter().any(|d| {
        let e = &d.event;
        matches!(e.action.as_str(), "keep" | "reject")
            && (e.pair == id || e.values.as_deref() == Some(values))
            && !revoked(list, e)
    })
}

struct Inventory {
    list: Vec<Decision>,
    groups: BTreeMap<(String, String), Vec<Reference>>,
    facts: HashMap<Reference, Fact>,
}
impl Inventory {
    fn open(&self) -> impl Iterator<Item = Decision> + '_ {
        let auto = self.groups.values().flat_map(|refs| {
            refs.iter()
                .enumerate()
                .flat_map(|(i, a)| refs[i + 1..].iter().map(move |b| (a, b)))
        });
        // Keep the original left and right even for reports in reverse order.
        let reports = self
            .list
            .iter()
            .map(|d| &d.event)
            .filter(|e| e.action == "report");
        let mut reported = HashMap::new();
        for e in reports.clone() {
            let hint = reported.entry(e.pair.as_str()).or_insert(None);
            if hint.is_none() {
                *hint = e
                    .target
                    .as_deref()
                    .map(|s| if s == "left" { &e.left } else { &e.right });
            }
        }
        let reports = reports.map(|e| (&e.left, &e.right));
        let mut seen = HashSet::new();
        auto.chain(reports).filter_map(move |(x, y)| {
            let (a, b) = (self.facts.get(x)?, self.facts.get(y)?);
            let (u, v) = (normalized(&a.value), normalized(&b.value));
            if u == v {
                return None;
            }
            let id = pair(x, y);
            let hint = if let Some(newer) = reported.get(id.as_str()) {
                if !seen.insert(id.clone()) {
                    return None;
                }
                newer.map(|r| if r == x { "left" } else { "right" })
            } else {
                None
            };
            let values = content(a, b);
            if settled(&self.list, &id, &values) {
                return None;
            }
            let (newer, basis) = order(a, b, hint);
            let event = Event {
                id: id.clone(),
                time: 0,
                action: basis.into(),
                left: x.clone(),
                right: y.clone(),
                pair: id,
                values: Some(values),
                target: newer,
                revokes: None,
            };
            Some(Decision {
                event,
                left: endpoint(a, b),
                right: endpoint(b, a),
                change: None,
            })
        })
    }
}
impl Memory {
    fn inventory_for_review(&self) -> io::Result<Inventory> {
        let peers = self.peers()?;
        let list = self.events(&peers)?;
        let wanted = list
            .iter()
            .flat_map(|d| [&d.event.left.0, &d.event.right.0])
            .collect::<HashSet<_>>();
        let mut groups: BTreeMap<_, Vec<_>> = BTreeMap::new();
        let mut unique = HashSet::new();
        let mut facts = HashMap::new();
        let vault = Vault::open(&self.root)?;
        for e in vault.entries().iter().filter(|e| !e.is_dir && !e.hidden) {
            let Some(note) = e.path.to_str() else {
                continue;
            };
            let note = note.replace(std::path::MAIN_SEPARATOR, "/");
            if !self.reviewable(&note) {
                continue;
            }
            let Ok(text) = self.live(&note) else { continue };
            let project = self.scope(&note);
            for mut f in self.facts(&note, &text, &peers, wanted.contains(&path_id(&note))) {
                f.side["project"] = json!(project);
                if let Some(k) = &f.key
                    && unique.insert((project.clone(), k.clone(), normalized(&f.value)))
                {
                    groups
                        .entry((project.clone(), k.clone()))
                        .or_default()
                        .push(f.reference.clone());
                }
                facts.insert(f.reference.clone(), f);
            }
        }
        Ok(Inventory {
            list,
            groups,
            facts,
        })
    }
    pub fn conflicts(&self, q: &Value) -> io::Result<Value> {
        let data = self.inventory_for_review()?;
        let pairs = data.open().map(|d| {
            let e = d.event;
            let key = data.facts[&e.left].key.as_ref().filter(|k| {
                Some(*k) == data.facts[&e.right].key.as_ref()
                    && d.left["project"] == d.right["project"]
            });
            json!({
                "id":e.id,"source":if key.is_some(){"key"}else{"report"},
                "project":d.left["project"],"key":key,"left":d.left,
                "right":d.right,"newer":e.target,"basis":e.action
            })
        });
        page(pairs, q)
    }
    pub fn decisions(&self, q: &Value) -> io::Result<Value> {
        let data = self.inventory_for_review()?;
        let answers = data
            .list
            .iter()
            .filter(|d| d.event.action != "report")
            .map(|d| {
                let e = &d.event;
                let get = |v: &Value, r: &Reference| {
                    if v.is_null() {
                        data.facts
                            .get(r)
                            .map(|f| f.side.clone())
                            .unwrap_or_default()
                    } else {
                        v.clone()
                    }
                };
                let left = get(&d.left, &e.left);
                let right = get(&d.right, &e.right);
                json!({
                    "id":e.id,"time":e.time,"action":e.action,"pair":e.pair,
                    "target":e.target,"left":left,"right":right,"change":d.change,
                    "remote":d.left.is_null(),"revoked":revoked(&data.list,e),
                    "available":!left.is_null()&&!right.is_null()
                })
            });
        page(answers, q)
    }
    pub fn decide(&mut self, choice: &Value) -> io::Result<Value> {
        let data = self.inventory_for_review()?;
        let action = choice["action"]
            .as_str()
            .ok_or_else(|| invalid("invalid"))?;
        let id = choice["id"].as_str().ok_or_else(|| invalid("invalid"))?;
        let mut d = if action == "reopen" {
            let mut old = data
                .list
                .iter()
                .find(|d| {
                    d.event.id == id
                        && matches!(d.event.action.as_str(), "keep" | "reject")
                        && !revoked(&data.list, &d.event)
                })
                .ok_or_else(|| invalid("stale"))?
                .clone();
            old.event.revokes = Some(id.into());
            old
        } else {
            data.open()
                .find(|d| d.event.id == id)
                .ok_or_else(|| invalid("stale"))?
        };
        let new_id = random()?;
        d.event.id = new_id.clone();
        d.event.time = now();
        d.event.action = action.into();
        let mut result = json!({"id":new_id,"action":action,"note":null,"change":null});
        match action {
            "update" => {
                let suggested = d
                    .event
                    .target
                    .as_deref()
                    .map(|s| if s == "left" { "right" } else { "left" });
                let side = match choice.get("target") {
                    Some(t) if t == "left" => "left",
                    Some(t) if t == "right" => "right",
                    Some(_) => return Err(invalid("invalid")),
                    None => suggested.ok_or_else(|| invalid("ambiguous"))?,
                };
                result["target"] = json!(side);
                result["overridden"] = json!(suggested.is_some_and(|s| s != side));
                let (old, new) = if side == "left" {
                    (&d.event.left, &d.event.right)
                } else {
                    (&d.event.right, &d.event.left)
                };
                let (a, b) = (&data.facts[old], &data.facts[new]);
                if a.key.is_some() != b.key.is_some() {
                    return Err(invalid("ambiguous"));
                }
                let note = a.side["note"].as_str().unwrap().to_owned();
                let before = self.live(&note)?;
                let source = b.side["note"].as_str().unwrap();
                let other = self.live(source)?;
                let pos = |f: &Fact, text: &str| -> io::Result<usize> {
                    let line = f.side["text"].as_str().unwrap();
                    let i = f.side["line"].as_u64().unwrap() as usize;
                    if rows(text).nth(i) != Some(line)
                        || rows(text).filter(|l| *l == line).count() != 1
                    {
                        return Err(invalid("changed"));
                    }
                    let start =
                        rows(text).nth(i).unwrap().as_ptr() as usize - text.as_ptr() as usize;
                    Ok(start + byte_at(line, f.side["from"].as_u64().unwrap() as usize))
                };
                let start = pos(a, &before)?;
                pos(b, &other)?;
                let mut after = before.clone();
                after.replace_range(start..start + a.value.len(), &b.value);
                let op = format!("owner:{}", random()?);
                d.change = Some(op.clone());
                d.event.target = Some(side.into());
                let applied = self.apply(Action {
                    op,
                    note,
                    before,
                    after,
                    time: d.event.time,
                    answer: Some(d),
                })?;
                result["note"] = applied["note"].clone();
                result["change"] = applied["change"].clone();
            }
            "keep" | "reject" | "reopen" => {
                d.event.target = None;
                self.add_event(d)?;
            }
            _ => return Err(invalid("invalid")),
        }
        result["sharedPending"] = json!(self.dir.join("publish.json").exists());
        Ok(result)
    }
}

#[derive(Serialize, Deserialize, Default)]
struct Review {
    disabled: bool,
    pending: Vec<(String, String, i64)>,
}
impl Memory {
    fn review_path(&self) -> PathBuf {
        self.dir.join("review.json")
    }
    pub fn review_enabled(&self) -> io::Result<bool> {
        Ok(!load::<Review>(&self.review_path())?.disabled)
    }
    pub fn review(&self, mode: i32) -> io::Result<Value> {
        match mode {
            -1 => (),
            1 if self.review_enabled()? => (),
            0 | 1 => save(
                &self.review_path(),
                &Review {
                    disabled: mode == 0,
                    pending: vec![],
                },
            )?,
            _ => return Err(invalid("invalid")),
        }
        Ok(json!({"enabled":self.review_enabled()?}))
    }
    pub(super) fn queue_typed(
        &self,
        note: &str,
        text: &str,
        authors: &[Author],
        when: Option<i64>,
    ) {
        let queue = || -> io::Result<()> {
            let mut q: Review = load(&self.review_path())?;
            if q.disabled || !self.reviewable(note) {
                return Ok(());
            }
            let doc = Document::from_bytes(text.as_bytes()).map_err(|_| invalid("invalid"))?;
            let mut queued: HashSet<_> = q.pending.iter().cloned().collect();
            for (i, a) in authors.iter().enumerate() {
                if a.agent == "you"
                    && a.time == when
                    && ordinary(&doc, i)
                    && key_value(statement(doc.line(i))).is_none()
                {
                    let row = (note.to_owned(), hash(doc.line(i)), when.unwrap_or_default());
                    if queued.insert(row.clone()) {
                        q.pending.push(row)
                    }
                }
            }
            cache(&self.review_path(), &serde_json::to_vec(&q)?)
        };
        if let Err(e) = queue() {
            report(&self.dir, &e)
        }
    }
    pub fn review_prompt(
        &self,
        room: usize,
        mut allowed: impl FnMut(&str, &str) -> bool,
    ) -> io::Result<String> {
        let mut q: Review = load(&self.review_path())?;
        if q.disabled || q.pending.is_empty() {
            return Ok(String::new());
        }
        let mut out="Check my new lines with zehin find. Report only actual contradictions with zehin contradict NOTE:LINE NOTE:LINE. Quote each sentence after its reference if needed.\n".to_owned();
        let mut count = 0;
        q.pending.retain(|(note, h, time)| {
            if count >= 3 {
                return true;
            }
            if !self.reviewable(note) {
                return false;
            }
            let Ok(text) = self.live(note) else {
                return false;
            };
            let Some((i, line)) = rows(&text).enumerate().find(|(_, l)| hash(l) == *h) else {
                return false;
            };
            let writers = self.authors(note, &text);
            if writers[i].agent != "you"
                || writers[i].time != Some(*time)
                || rows(&text).filter(|l| *l == line).count() != 1
                || !allowed(note, line)
            {
                return false;
            }
            let item = format!(
                "{}:{} {}\n",
                note,
                i + 1,
                line.chars().take(160).collect::<String>()
            );
            if out.chars().count() + item.chars().count() > room.min(750) {
                return true;
            }
            out += &item;
            count += 1;
            false
        });
        save(&self.review_path(), &q)?;
        Ok(if count == 0 { String::new() } else { out })
    }
}

impl Memory {
    pub fn suggestions(
        &self,
        note: &str,
        id: &str,
        hits: impl Iterator<Item = (String, usize, String)>,
    ) -> io::Result<String> {
        if !self.review_enabled()? || !self.reviewable(note) {
            return Ok(String::new());
        }
        let text = self.live(note)?;
        let authors = self.authors(note, &text);
        let fresh = self.facts(note, &text, &[], true);
        let Some(line) = fresh
            .iter()
            .rev()
            .find(|f| authors[f.side["line"].as_u64().unwrap() as usize].id == id)
        else {
            return Ok(String::new());
        };
        let events = self.events(&self.peers()?)?;
        let mut shown = HashSet::new();
        let mut out = String::new();
        let words = |s: &str| {
            s.unicode_words()
                .filter(|w| w.chars().count() > 2)
                .map(zehin_core::fold)
                .collect::<HashSet<_>>()
        };
        let terms = words(&line.value);
        let fresh_line = line.side["line"].as_u64().unwrap() as usize + 1;
        for (name, n, body) in hits.take(20) {
            if !self.reviewable(&name) || n == 0 || (name == note && n == fresh_line) {
                continue;
            }
            let Ok(raw) = self.live(&name) else { continue };
            if rows(&raw).nth(n - 1) != Some(&body) {
                continue;
            }
            let Some(f) = self.facts(&name, &raw, &[], true).into_iter().find(|f| {
                f.side["line"] == n - 1
                    && f.value != line.value
                    && !terms.is_disjoint(&words(&f.value))
            }) else {
                continue;
            };
            let id = pair(&f.reference, &line.reference);
            if settled(&events, &id, &content(&f, line))
                || events.iter().any(|e| e.event.pair == id)
                || !shown.insert(f.value.clone())
            {
                continue;
            }
            if out.is_empty() {
                out = format!(
                    "Related to {}:{} (information only). Report a real contradiction with zehin contradict NOTE:LINE NOTE:LINE. Add a quote after each reference for a longer line.\n",
                    note, fresh_line
                )
            }
            let mark = if self.authors(&name, &raw)[n - 1].withheld() {
                " [outside]"
            } else {
                ""
            };
            let date = f.side["date"].as_str().unwrap_or_default();
            out += &format!(
                "{name}:{n} {date} {}{mark}\n",
                f.value.chars().take(160).collect::<String>()
            );
            if shown.len() == 3 {
                break;
            }
        }
        Ok(out)
    }
}
