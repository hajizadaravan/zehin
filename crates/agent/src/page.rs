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
    let mut map: BTreeMap<PathBuf, String> = load(&file)?;
    if let Some(p) = set {
        let p = p.replace('\\', "/");
        let path = resolve(&m.root, &p)?;
        if !path.is_dir() {
            m.path(&p)?;
        }
        map.insert(cwd.into(), p.clone());
        save(&file, &map)?;
        return Ok(Some(p));
    }
    Ok(cwd.ancestors().find_map(|dir| map.get(dir).cloned()))
}

pub fn target(m: &Memory, cwd: &Path, explicit: Option<&str>) -> io::Result<Option<String>> {
    let p = if let Some(name) = explicit {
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
    review: BTreeMap<(String, String), Vec<(usize, String)>>,
}

/// Something only the owner can settle.
pub enum Ask {
    Lines {
        note: String,
        who: String,
        lines: Vec<(usize, String)>,
    },
    Rule(Proposal),
}
impl Ask {
    pub fn title(&self) -> String {
        match self {
            Ask::Lines { note, who, lines } => {
                format!("\n{note} · {} lines · {who}", lines.len())
            }
            Ask::Rule(p) => format!("\nNew rule proposed by {}", p.author.label()),
        }
    }
    pub fn lines(&self) -> Vec<&str> {
        match self {
            Ask::Lines { lines, .. } => lines.iter().map(|(_, s)| s.as_str()).collect(),
            Ask::Rule(p) => vec![&p.text],
        }
    }
    pub fn answer(self, m: &mut Memory, cwd: &Path, yes: bool) -> io::Result<()> {
        match self {
            Ask::Lines { note, lines, .. } if yes => {
                for (i, text) in lines {
                    m.approve(&note, i, &text)?
                }
            }
            Ask::Lines { .. } => (),
            Ask::Rule(p) => {
                if yes {
                    let note = m
                        .roles
                        .rules
                        .first()
                        .ok_or_else(|| invalid("No rules note configured"))?
                        .clone();
                    let mut author = p.author.clone();
                    author.approved = true;
                    m.write(Request {
                        author,
                        cwd: cwd.into(),
                        note,
                        text: p.text.clone(),
                        replace: vec![],
                    })?;
                }
                let file = m.dir.join("proposed.json");
                let mut list: Vec<Proposal> = load(&file)?;
                list.retain(|q| q.author.id != p.author.id);
                save(&file, &list)?;
            }
        }
        Ok(())
    }
}
// A line with the indented ones under it, which mean nothing alone.
struct Rule {
    local: bool,
    first: bool,
    heading: String,
    text: String,
}

// The block of properties before a note's own text.
fn properties(text: &str) -> usize {
    let mut lines = rows(text).map(str::trim_end);
    if lines.next() != Some("---") {
        return 0;
    }
    lines.position(|l| l == "---").map_or(0, |i| i + 2)
}

impl Page {
    fn read(&mut self, m: &Memory, name: &str, rule: Option<bool>) -> io::Result<Vec<String>> {
        let mut result = vec![];
        let Some(text) = optional(fs::read_to_string(m.path(name)?))? else {
            return Ok(result);
        };
        let mut first = 0;
        let mut pin = false;
        let mut title = String::new();
        // Lines that are left out also end the rule before them.
        let mut last = None;
        let skip = properties(&text);
        for (i, (line, who)) in rows(&text).zip(m.authors(name, &text)).enumerate() {
            if i < skip || line.trim().is_empty() {
                continue;
            }
            if who.withheld() && !who.approved {
                let held = self.held.entry(name.into()).or_default();
                held.push((i, line.into()));
                continue;
            }
            if let Some(local) = rule {
                if !who.owner() && !who.approved {
                    let key = (name.to_owned(), who.label());
                    self.review.entry(key).or_default().push((i, line.into()));
                    continue;
                }
                let heading = line.trim_start_matches('#');
                let depth = line.len() - heading.len();
                if depth > 0 && heading.starts_with(' ') {
                    if depth <= first {
                        first = 0
                    }
                    if m.roles.first.iter().any(|h| h == heading.trim())
                        || line.contains("beyin:pin")
                    {
                        first = depth
                    }
                    title = line.into();
                    continue;
                }
                let marked = line.contains("beyin:pin");
                if marked && line.trim().starts_with("<!--") && line.trim().ends_with("-->") {
                    pin = true;
                    continue;
                }
                if line.trim_matches(['-', '*', '_', ' ']).is_empty() {
                    continue;
                }
                if line.starts_with([' ', '\t'])
                    && last == Some(self.rules.len())
                    && let Some(rule) = self.rules.last_mut()
                {
                    rule.first |= marked;
                    rule.text += &format!("\n{line}");
                    continue;
                }
                self.rules.push(Rule {
                    local,
                    first: first > 0 || pin || marked,
                    heading: title.clone(),
                    text: line.into(),
                });
                last = Some(self.rules.len());
                pin = false;
            } else {
                result.push(line.into())
            }
        }
        Ok(result)
    }
    fn collect(m: &Memory, cwd: &Path) -> io::Result<Self> {
        let mut p = Page::default();
        for name in &m.roles.rules {
            p.read(m, name, Some(false))?;
        }
        for name in project_rules(m, cwd)? {
            p.read(m, &name, Some(true))?;
        }
        Ok(p)
    }
    fn warnings(&self, m: &Memory) -> String {
        let mut out = String::new();
        for (name, lines) in &self.held {
            out += &format!(
                "{} lines of {name} are held back: changed outside Zehin. The owner can accept them with zehin approve.\n",
                lines.len()
            )
        }
        for ((name, who), lines) in &self.review {
            out += &format!(
                "{} rule lines by {who} in {name} wait for the owner's zehin approve.\n",
                lines.len()
            )
        }
        if troubled(&m.dir) || troubled(&m.state.join("memory")) {
            out += "Something failed. Run zehin status.\n"
        }
        out
    }
}

pub fn rules(m: &Memory, cwd: &Path) -> io::Result<String> {
    let p = Page::collect(m, cwd)?;
    let mut s = String::new();
    let mut heading = "";
    for r in &p.rules {
        if r.heading != heading {
            heading = &r.heading;
            s += &format!("{heading}\n")
        }
        s += &format!("{}\n", r.text)
    }
    s += &p.warnings(m);
    Ok(s)
}

pub fn asks(m: &Memory, cwd: &Path) -> io::Result<Vec<Ask>> {
    let mut p = Page::collect(m, cwd)?;
    for name in m.roles.about.iter().chain(&m.roles.open) {
        p.read(m, name, None)?;
    }
    if let Some(name) = target(m, cwd, None)?
        && !p.held.contains_key(&name)
        && !m.roles.rules.contains(&name)
    {
        p.read(m, &name, None)?;
    }
    waiting(&mut p, m)?;
    let held = p
        .held
        .into_iter()
        .map(|(note, lines)| ((note, "changed outside Zehin".to_owned()), lines));
    let mut asks = held
        .chain(p.review)
        .map(|((note, who), lines)| Ask::Lines { note, who, lines })
        .collect::<Vec<_>>();
    let proposals: Vec<Proposal> = load(&m.dir.join("proposed.json"))?;
    asks.extend(proposals.into_iter().map(Ask::Rule));
    Ok(asks)
}

// Open questions live in the days, where the owner can tick them.
fn waiting(p: &mut Page, m: &Memory) -> io::Result<()> {
    for day in days(14) {
        let name = format!("{}/{day}.md", m.roles.daily);
        let lines = p.read(m, &name, None)?;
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
    Ok(())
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

pub fn opening(m: &Memory, s: &Session, compact: bool) -> io::Result<String> {
    let mut p = Page::collect(m, &s.cwd)?;
    let mut about = vec![];
    for name in &m.roles.about {
        about.extend(p.read(m, name, None)?)
    }
    let mut project = vec![];
    let mut rest = String::new();
    if let Some(name) = target(m, &s.cwd, None)?
        && !m.roles.rules.contains(&name)
        && !project_rules(m, &s.cwd)?.contains(&name)
    {
        project = p.read(m, &name, None)?;
        rest = format!(", the rest is in {name}");
    }
    let mut sessions = vec![];
    for session in recent(m)?
        .into_iter()
        .filter(|other| other.author.session != s.author.session && !other.idle())
        .take(3)
    {
        sessions.push(session.status())
    }
    waiting(&mut p, m)?;
    for name in &m.roles.open {
        let items = p.read(m, name, None)?;
        p.waiting.extend(items);
    }
    p.waiting
        .extend(project.iter().filter(|l| unticked(l)).cloned());
    let proposals: Vec<Proposal> = load(&m.dir.join("proposed.json"))?;
    if !proposals.is_empty() {
        p.waiting.push(format!(
            "{} proposed rules. Run zehin approve.",
            proposals.len()
        ))
    }
    // Claude limits a hook's additional context to 10,000 characters.
    let limit = m.roles.page.min(10_000);
    let path = env::var_os("PATH").unwrap_or_default();
    let program = format!("zehin{}", env::consts::EXE_SUFFIX);
    let found = env::split_paths(&path).any(|dir| dir.join(&program).is_file());
    let mut how = format!(
        "My notes are in `{}`: my decisions, rules, projects. This page is only part of them. If the answer or a choice in the work could be there, search first: `zehin find \"words\" \"other words\"`.\nWrite down a decision with `zehin note \"…\"`, adding `--said` if it is mine. When you finish, `zehin done \"…\"`.\n",
        m.root.display()
    );
    if !found && let Ok(exe) = env::current_exe() {
        how += &format!("Run zehin as `{}`.\n", exe.display())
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
    // Long rules must not push everything else off the page.
    let others = [&about, &project, &sessions, &p.waiting]
        .into_iter()
        .flatten()
        .map(|l| size(l) + 1)
        .sum::<usize>()
        + 60;
    let mut budget = free - (free * 2 / 5).min(others);
    let cost = |r: &Rule, heading: &str| {
        let title = if r.heading == heading {
            0
        } else {
            size(&r.heading) + 1
        };
        size(&r.text) + 1 + title
    };
    if p.rules.iter().map(|r| cost(r, "")).sum::<usize>() > budget {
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
        return Ok(take(&format!("{more}{trouble}{how}"), limit));
    }
    free -= fixed;
    // The shortest first: what it does not need goes to the longer ones.
    let mut parts = [
        ("About", about, String::new()),
        ("Project", project, rest),
        ("Last sessions", sessions, String::new()),
        (&m.roles.open_label, p.waiting, String::new()),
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
    Ok(format!(
        "{about}{global}{more}{how}{project}{local}{sessions}{waiting}{trouble}"
    ))
}
