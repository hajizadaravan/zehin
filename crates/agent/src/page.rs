// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::session::{Session, recent};
use std::{
    collections::BTreeMap,
    env, fs, io,
    path::{Path, PathBuf},
};
use zehin_memory::*;

pub fn project(m: &Memory, cwd: &Path, set: Option<&str>) -> io::Result<Option<String>> {
    let file = m.dir.join("projects.json");
    let map = load::<BTreeMap<PathBuf, String>>(&file);
    if let Some(p) = set {
        // A damaged list cannot be read, but it can be started again.
        let mut map = map.unwrap_or_else(|e| {
            report(&m.dir, &e);
            BTreeMap::new()
        });
        let p = p.replace('\\', "/");
        let path = resolve(&m.root, &p)?;
        if !path.is_dir() {
            m.path(&p)?;
        }
        map.insert(cwd.into(), p.clone());
        save(&file, &map)?;
        return Ok(Some(p));
    }
    let map = map?;
    Ok(cwd.ancestors().find_map(|dir| map.get(dir).cloned()))
}

pub fn target(m: &Memory, cwd: &Path, explicit: Option<&str>) -> io::Result<Option<String>> {
    let p = if let Some(name) = explicit {
        // A path to the project is as good as its name.
        let name = name.replace('\\', "/");
        let root = shown(&m.root).replace('\\', "/");
        let name = name.strip_prefix(&root).unwrap_or(&name);
        let name = name.trim_start_matches("./").trim_matches('/');
        let name = (name.strip_prefix(&m.roles.projects))
            .and_then(|n| n.strip_prefix('/'))
            .unwrap_or(name);
        let name = name.strip_suffix(".md").unwrap_or(name);
        // Agents do not always repeat the capitals of a name.
        let same = optional(fs::read_dir(resolve(&m.root, &m.roles.projects)?))?
            .into_iter()
            .flatten()
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .map(|s| s.strip_suffix(".md").unwrap_or(&s).to_owned())
            .find(|s| zehin_core::fold(s) == zehin_core::fold(name));
        format!("{}/{}", m.roles.projects, same.as_deref().unwrap_or(name))
    } else if let Some(p) = project(m, cwd, None)? {
        p
    } else {
        return Ok(None);
    };
    let dir = resolve(&m.root, &p)?;
    if dir.is_dir() {
        let name = dir.file_name().unwrap_or_default().to_string_lossy();
        if dir.join("README.md").is_file() {
            return Ok(Some(format!("{p}/README.md")));
        }
        return Ok(Some(format!("{p}/{name}.md")));
    }
    if p.to_ascii_lowercase().ends_with(".md") {
        Ok(Some(p))
    } else {
        Ok(Some(format!("{p}.md")))
    }
}

/// A short name for where somebody works.
pub fn place(m: &Memory, cwd: &Path) -> io::Result<String> {
    let name = match project(m, cwd, None)? {
        Some(p) => PathBuf::from(p.strip_suffix(".md").unwrap_or(&p)),
        None => cwd.to_owned(),
    };
    Ok(name
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned())
}

fn project_rules(m: &Memory, cwd: &Path) -> io::Result<Vec<String>> {
    let Some(p) = project(m, cwd, None)? else {
        return Ok(vec![]);
    };
    let dir = if resolve(&m.root, &p)?.is_dir() {
        p
    } else {
        p.rsplit_once('/')
            .map_or(String::new(), |(d, _)| d.to_owned())
    };
    if dir.is_empty() {
        return Ok(vec![]);
    }
    Ok(m.roles
        .project_rules
        .iter()
        .map(|name| format!("{dir}/{name}"))
        .collect())
}

#[derive(Default)]
struct Page {
    held: BTreeMap<String, Vec<(usize, String)>>,
    waiting: Vec<String>,
    rules: Vec<Rule>,
    changed: Vec<Changed>,
    trouble: Vec<String>,
}

/// Rules that are not the accepted ones, or were never accepted.
pub struct Changed {
    note: String,
    accepted: Option<String>,
    text: String,
}

/// Something only the owner can settle.
pub enum Ask {
    Lines {
        note: String,
        lines: Vec<(usize, String)>,
    },
    Change {
        change: Changed,
        who: String,
    },
    Rule(Proposal),
}
impl Ask {
    pub fn title(&self) -> String {
        match self {
            Ask::Lines { note, lines } => {
                format!("\n{note} · {} lines changed outside Zehin", lines.len())
            }
            Ask::Change { change, who } if change.accepted.is_some() => {
                format!("\n{} · rules changed by {who}", change.note)
            }
            Ask::Change { change, who } => {
                format!("\n{} · new rules by {who}", change.note)
            }
            Ask::Rule(p) => format!("\nNew rule proposed by {}", p.author.label()),
        }
    }
    pub fn lines(&self) -> Vec<String> {
        match self {
            Ask::Lines { lines, .. } => lines.iter().map(|(_, s)| s.clone()).collect(),
            Ask::Change { change, .. } => change.lines(),
            Ask::Rule(p) => vec![p.text.clone()],
        }
    }
    pub fn answer(self, m: &mut Memory, cwd: &Path, yes: bool) -> io::Result<()> {
        match self {
            Ask::Lines { note, lines } if yes => {
                for (i, text) in lines {
                    m.approve(&note, i, &text)?
                }
            }
            Ask::Change { change, .. } if yes => {
                let now = optional(fs::read_to_string(m.path(&change.note)?))?;
                if now.unwrap_or_default() != change.text {
                    return Err(invalid("The rules changed during review"));
                }
                m.accept(&change.note, &change.text)?
            }
            Ask::Lines { .. } | Ask::Change { .. } => (),
            Ask::Rule(p) => {
                let id = p.author.id.clone();
                let result = if yes { adopt(m, cwd, p) } else { Ok(()) };
                if result.is_ok() || m.kept(&id) {
                    let mut list = proposals(m)?;
                    list.retain(|q| q.author.id != id);
                    propose(m, &list)?;
                }
                return result;
            }
        }
        Ok(())
    }
}

/// Rules that agents proposed and nobody has answered yet.
pub fn proposals(m: &Memory) -> io::Result<Vec<Proposal>> {
    let file = m.dir.join("proposed.json");
    match load(&file) {
        Err(e) if e.kind() == io::ErrorKind::InvalidData => {
            m.aside(&file, &e)?;
            Ok(vec![])
        }
        result => result,
    }
}

pub fn propose(m: &Memory, list: &[Proposal]) -> io::Result<()> {
    save(&m.dir.join("proposed.json"), &list)
}

// Write the rule into the note and into the accepted rules, each as it is.
// Other changes in the note keep waiting.
fn adopt(m: &mut Memory, cwd: &Path, p: Proposal) -> io::Result<()> {
    let note = m.roles.rules.first().cloned();
    let note = note.ok_or_else(|| invalid("No rules note configured"))?;
    let old = optional(fs::read_to_string(m.path(&note)?))?.unwrap_or_default();
    let accepted = m.accepted(&note)?.unwrap_or_default();
    let text = if !p.text.starts_with("- ") && rows(&old).any(|l| l.starts_with("- ")) {
        format!("- {}", p.text)
    } else {
        p.text
    };
    let id = p.author.id.clone();
    let result = m.write(Request {
        author: Author {
            approved: true,
            ..p.author
        },
        cwd: cwd.into(),
        note: note.clone(),
        text: text.clone(),
        replace: vec![],
        top: true,
    });
    if (result.is_ok() || m.kept(&id)) && !rows(&accepted).any(|l| l == text) {
        m.accept(&note, &insert(&accepted, &text, true))?
    }
    result
}

impl Changed {
    // What is added and removed, under the heading it belongs to.
    fn lines(&self) -> Vec<String> {
        let old = self.accepted.as_deref().unwrap_or_default();
        let nobody = Author::default();
        let before = vec![nobody.clone(); rows(old).count()];
        let after = rows(&self.text).collect::<Vec<_>>();
        let mut out = vec![];
        let mut title = None;
        for h in history::follow(old, &before, &self.text, &nobody, None).hunks {
            if h.before.trim_end() == h.after.trim_end() {
                continue;
            }
            let above = &after[..(h.at - 1).min(after.len())];
            let heading = above.iter().rposition(|l| depth(l) > 0);
            if heading != title
                && let Some(i) = heading
            {
                out.push(format!("  {}", after[i]))
            }
            title = heading;
            for (sign, text) in [("-", h.before), ("+", h.after)] {
                let lines = rows(&text).filter(|l| !l.trim().is_empty());
                out.extend(lines.map(|l| format!("{sign} {l}")))
            }
        }
        out
    }
}

// A line with the indented ones under it, which mean nothing alone.
struct Rule {
    local: bool,
    first: bool,
    heading: String,
    text: String,
}

fn parse(text: &str, local: bool, m: &Memory) -> Vec<Rule> {
    let mut rules: Vec<Rule> = vec![];
    let mut first = 0;
    let mut pin = false;
    let mut title = String::new();
    // Headings also end the rule before them.
    let mut open = false;
    for line in rows(text).skip(properties(text)) {
        if line.trim().is_empty() {
            continue;
        }
        let marked = line.contains("beyin:pin");
        let depth = depth(line);
        if depth > 0 {
            if depth <= first {
                first = 0
            }
            let heading = line[depth..].trim();
            if marked || m.roles.first.iter().any(|h| h == heading) {
                first = depth
            }
            title = line.into();
            open = false;
            continue;
        }
        if marked && line.trim().starts_with("<!--") && line.trim().ends_with("-->") {
            pin = true;
            continue;
        }
        if line.trim_matches(['-', '*', '_', ' ']).is_empty() {
            continue;
        }
        if line.starts_with([' ', '\t'])
            && open
            && let Some(rule) = rules.last_mut()
        {
            rule.first |= marked;
            rule.text += &format!("\n{line}");
            continue;
        }
        rules.push(Rule {
            local,
            first: first > 0 || pin || marked,
            heading: title.clone(),
            text: line.into(),
        });
        open = true;
        pin = false;
    }
    rules
}

impl Page {
    // One part that cannot be read must not take the others away.
    fn part<T: Default>(&mut self, m: &Memory, name: &str, result: io::Result<T>) -> T {
        result.unwrap_or_else(|e| {
            report(&m.dir, &format!("{name}: {e}"));
            if !self.trouble.iter().any(|t| t == name) {
                self.trouble.push(name.into())
            }
            T::default()
        })
    }

    fn rules_of(&mut self, m: &Memory, name: &str, local: bool) {
        let read = || {
            let text = optional(fs::read_to_string(m.path(name)?))?.unwrap_or_default();
            Ok((m.accepted(name)?, text))
        };
        let (accepted, text) = self.part(m, name, read());
        if self.trouble.iter().any(|t| t == name) {
            // What was accepted does not depend on the note.
            let old = m.accepted(name).ok().flatten().unwrap_or_default();
            self.rules.extend(parse(&old, local, m));
            return;
        }
        let old = accepted.as_deref().unwrap_or_default();
        self.rules.extend(parse(old, local, m));
        if !alike(old, &text) {
            self.changed.push(Changed {
                note: name.into(),
                accepted,
                text,
            })
        }
    }

    // The lines of a note that may be shown. In the days only single tasks
    // are, so there nothing depends on what stands above a line.
    fn read(&mut self, m: &Memory, name: &str, day: bool) -> Vec<String> {
        let text = m
            .path(name)
            .and_then(|path| optional(fs::read_to_string(path)));
        let Some(text) = self.part(m, name, text) else {
            return vec![];
        };
        let mut result = vec![];
        let skip = properties(&text);
        // A strange heading or item can turn around what is under it.
        let mut under = 0;
        let mut item = None;
        for (i, (line, who)) in rows(&text).zip(m.authors(name, &text)).enumerate() {
            if i < skip || line.trim().is_empty() {
                continue;
            }
            let depth = depth(line);
            let indent = line.len() - line.trim_start().len();
            if depth > 0 && depth <= under {
                under = 0
            }
            // A list belongs to the sentence it follows.
            let listed = listed(line);
            if depth > 0 || item.is_some_and(|(n, leads)| indent <= n && !(leads && listed)) {
                item = None
            }
            let strange = who.withheld() && !who.approved;
            if strange && depth > 0 && under == 0 {
                under = depth
            } else if strange && item.is_none() {
                item = Some((indent, !listed))
            }
            if strange || !day && (under > 0 || item.is_some()) {
                let held = self.held.entry(name.into()).or_default();
                held.push((i, line.into()));
            } else {
                result.push(line.into())
            }
        }
        result
    }
    fn collect(m: &Memory, cwd: &Path) -> Self {
        let mut p = Page::default();
        for name in &m.roles.rules {
            p.rules_of(m, name, false)
        }
        let local = project_rules(m, cwd);
        for name in p.part(m, "projects.json", local) {
            p.rules_of(m, &name, true)
        }
        p
    }
    fn warnings(&self, m: &Memory) -> String {
        let mut out = String::new();
        for (name, lines) in &self.held {
            out += &format!(
                "{} lines of {name} are held back: changed outside Zehin. The owner can accept them with zehin approve.\n",
                lines.len()
            )
        }
        for c in &self.changed {
            out += &if c.accepted.is_some() {
                format!(
                    "{} changed since the owner accepted it. Shown are the accepted rules. The owner can see the change with zehin approve.\n",
                    c.note
                )
            } else {
                format!(
                    "The rules in {} are not shown until the owner accepts them with zehin approve.\n",
                    c.note
                )
            }
        }
        if !self.trouble.is_empty() {
            let names = self.trouble.join(", ");
            out += &format!("Could not read {}. ", clip(&names, 300, ""))
        }
        let late = m.waiting().map_or(0, |w| w.len());
        if late > 0 {
            out += &format!("Entries not saved yet: {late}. ")
        }
        if late > 0
            || !self.trouble.is_empty()
            || troubled(&m.dir)
            || troubled(&m.state.join("memory"))
        {
            out += "Something failed. Run zehin status.\n"
        }
        out
    }
}

pub fn rules(m: &Memory, cwd: &Path) -> String {
    let p = Page::collect(m, cwd);
    let mut s = String::new();
    let mut heading = "";
    for r in &p.rules {
        if r.heading != heading {
            heading = &r.heading;
            s += &format!("{heading}\n")
        }
        s += &format!("{}\n", r.text)
    }
    s + &p.warnings(m)
}

pub fn asks(m: &Memory, cwd: &Path) -> io::Result<Vec<Ask>> {
    let mut p = Page::collect(m, cwd);
    for name in m.roles.about.iter().chain(&m.roles.open) {
        p.read(m, name, false);
    }
    let project = target(m, cwd, None);
    if let Some(name) = p.part(m, "projects.json", project)
        && !p.held.contains_key(&name)
        && !m.roles.rule(&name)
    {
        p.read(m, &name, false);
    }
    waiting(&mut p, m);
    let held = p.held.into_iter();
    let mut asks = held
        .map(|(note, lines)| Ask::Lines { note, lines })
        .collect::<Vec<_>>();
    for change in p.changed {
        let mut who = vec![];
        for author in m.authors(&change.note, &change.text) {
            let name = match author.label().as_str() {
                "" | "outside" | "unknown" => "something outside Zehin".into(),
                name => name.to_owned(),
            };
            if !author.owner() && !author.approved && !who.contains(&name) {
                who.push(name)
            }
        }
        if who.is_empty() {
            who.push("somebody".into())
        }
        let who = who.join(", ");
        asks.push(Ask::Change { change, who })
    }
    asks.extend(proposals(m)?.into_iter().map(Ask::Rule));
    Ok(asks)
}

// Open questions live in the days, where the owner can tick them.
fn waiting(p: &mut Page, m: &Memory) {
    for day in days(14) {
        let name = format!("{}/{day}.md", m.roles.daily);
        let lines = p.read(m, &name, true);
        // The rest of a day is never on the page, so nothing of it is held.
        if let Some(held) = p.held.get_mut(&name) {
            held.retain(|(_, l)| unticked(l));
            if held.is_empty() {
                p.held.remove(&name);
            }
        }
        let open = lines.into_iter().filter(|l| unticked(l));
        p.waiting.extend(open.map(|l| format!("{l} ({day})")))
    }
}
fn listed(line: &str) -> bool {
    let line = line.trim_start();
    let rest = line.trim_start_matches(|c: char| c.is_ascii_digit());
    line.starts_with(['-', '*', '+']) && line[1..].starts_with([' ', '\t'])
        || rest.len() < line.len() && rest.starts_with(['.', ')'])
}
fn unticked(line: &str) -> bool {
    line.trim_start().starts_with("- [ ]")
}

// Show that something was left out, and where the rest is.
fn clip(s: &str, n: usize, rest: &str) -> String {
    if size(s) <= n {
        return s.into();
    }
    let mark = format!(" … [cut{rest}]\n");
    if n < size(&mark) {
        return String::new();
    }
    take(s, n - size(&mark)) + &mark
}

fn take(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}
fn size(s: &str) -> usize {
    s.chars().count()
}

pub fn opening(m: &Memory, s: &Session, compact: bool) -> String {
    let mut p = Page::collect(m, &s.cwd);
    let mut about = vec![];
    for name in &m.roles.about {
        about.extend(p.read(m, name, false))
    }
    let mut project = vec![];
    let mut rest = String::new();
    let note = target(m, &s.cwd, None);
    if let Some(name) = p.part(m, "projects.json", note)
        && !m.roles.rule(&name)
    {
        project = p.read(m, &name, false);
        rest = format!(", the rest is in {name}");
    }
    let sessions = recent(m);
    let sessions = p
        .part(m, "sessions", sessions)
        .iter()
        .filter(|other| other.author.session != s.author.session && !other.idle())
        .take(3)
        .map(Session::status)
        .collect();
    waiting(&mut p, m);
    for name in &m.roles.open {
        let items = p.read(m, name, false);
        p.waiting.extend(items);
    }
    p.waiting
        .extend(project.iter().filter(|l| unticked(l)).cloned());
    let more_open = match &m.roles.open[..] {
        [] => String::new(),
        notes => format!(", the rest is in {}", notes.join(", ")),
    };
    let proposals = p.part(m, "proposed.json", proposals(m));
    if !proposals.is_empty() {
        p.waiting.push(format!(
            "{} proposed rules. Run zehin approve.",
            proposals.len()
        ))
    }
    // Claude limits a hook's additional context to 10,000 characters.
    let mut limit = m.roles.page.unwrap_or(5000).min(10_000);
    let path = env::var_os("PATH").unwrap_or_default();
    let program = format!("zehin{}", env::consts::EXE_SUFFIX);
    let found = env::split_paths(&path).any(|dir| dir.join(&program).is_file());
    let mut how = format!(
        "My notes are in `{}`: my decisions, rules, projects. This page is only part of them. If the answer or a choice in the work could be there, search first: `zehin find \"words\" \"other words\"`.\nWrite down a decision with `zehin note \"…\"`, adding `--said` if it is mine. When you finish, `zehin done \"…\"`.\n",
        shown(&m.root)
    );
    if !found && let Ok(exe) = env::current_exe() {
        how += &format!("Run zehin as `{}`.\n", shown(&exe))
    }
    if compact {
        how += "After compaction, record decisions you have not written down yet.\n"
    }
    let trouble = p.warnings(m);
    let mut global = String::new();
    let mut local = String::new();
    let mut more = String::new();
    let warn = |n: usize| {
        format!("{n} more rules are not shown. Run \"zehin rules\" before you change anything.\n")
    };
    let mut free = limit.saturating_sub(size(&how) + size(&trouble));
    // Long rules must not push everything else off the page, and a longer
    // page is there for the rules first.
    let others = [&about, &project, &sessions, &p.waiting]
        .into_iter()
        .flatten()
        .map(|l| size(l) + 1)
        .sum::<usize>()
        + 60;
    let mut budget = free - (free.min(5000) * 2 / 5).min(others);
    let cost = |r: &Rule, heading: &str| {
        let title = if r.heading == heading {
            0
        } else {
            size(&r.heading) + 1
        };
        size(&r.text) + 1 + title
    };
    // A rule that is left out gets broken, so the page grows by what the
    // rules need. Some signs count twice in Claude, hence the margin.
    let all = p.rules.iter().map(|r| cost(r, "")).sum::<usize>();
    if m.roles.page.is_none() {
        let extra = all.saturating_sub(budget).min(9500 - limit);
        limit += extra;
        free += extra;
        budget += extra;
    }
    if all > budget {
        budget = budget.saturating_sub(size(&warn(p.rules.len())))
    }
    // Take turns, so that neither the project nor the general rules are
    // left out when one of them is long.
    let mut turn = [0, 0];
    p.rules.sort_by_cached_key(|r| {
        let n = &mut turn[usize::from(r.local)];
        *n += 1;
        (!r.first, *n, !r.local)
    });
    let mut skipped = 0;
    let mut titles = [String::new(), String::new()];
    for r in p.rules {
        let title = &mut titles[usize::from(r.local)];
        let cost = cost(&r, title);
        if cost > budget {
            skipped += 1;
            continue;
        }
        let out = if r.local { &mut local } else { &mut global };
        if r.heading != *title {
            *out += &format!("{}\n", r.heading);
            *title = r.heading;
        }
        *out += &format!("{}\n", r.text);
        budget -= cost;
    }
    if skipped > 0 {
        more = warn(skipped)
    }
    let fixed = size(&global) + size(&local) + size(&more);
    if fixed + size(&how) + size(&trouble) > limit {
        return take(&format!("{more}{trouble}{how}"), limit);
    }
    free -= fixed;
    // The shortest first: what it does not need goes to the longer ones.
    let mut parts = [
        ("About", about, String::new()),
        ("Project", project, rest),
        ("Last sessions", sessions, String::new()),
        (&m.roles.open_label, p.waiting, more_open),
    ]
    .map(|(title, lines, rest)| match lines.is_empty() {
        true => (String::new(), rest),
        false => (format!("\n{title}\n{}\n\n", lines.join("\n")), rest),
    });
    let mut order = [0, 1, 2, 3];
    order.sort_by_key(|&i| size(&parts[i].0));
    for (n, i) in order.into_iter().enumerate() {
        let (text, rest) = &mut parts[i];
        *text = clip(text, free / (4 - n), rest);
        free -= size(text);
    }
    let [(about, _), (project, _), (sessions, _), (waiting, _)] = parts;
    format!("{about}{global}{more}{how}{project}{local}{sessions}{waiting}{trouble}")
}
