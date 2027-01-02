// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::agents::{self, AGENTS, Agent};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    env, fs,
    io::{self, IsTerminal, Read, Seek},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};
use zehin_memory::*;

#[derive(Default, Serialize, Deserialize)]
pub struct Session {
    pub author: Author,
    pub cwd: PathBuf,
    pub updated: i64,
    pub worked: bool,
    pub wrote: bool,
    pub nothing: bool,
    pub entry: Vec<String>,
    pub daily: String,
    /// Its open points in the note for tasks.
    #[serde(default)]
    pub tasks: Vec<String>,
    pub heading: String,
    pub summary: String,
    transcript: String,
    reminded: bool,
    ended: bool,
    /// The page has not reached the agent yet.
    #[serde(default)]
    due: bool,
    git: Option<Git>,
}

#[derive(Clone, Default, Serialize, Deserialize, PartialEq)]
struct Git {
    commit: String,
    status: String,
}
impl Session {
    fn path(&self, m: &Memory) -> PathBuf {
        m.dir.join("sessions").join(key(&self.author.session))
    }
    pub fn store(&mut self, m: &Memory) -> io::Result<()> {
        self.updated = now();
        cache(&self.path(m), &serde_json::to_vec(self)?)
    }
    /// What was searched and shown, for whoever later asks why an agent
    /// believed something.
    pub fn log(&self, m: &Memory, kind: &str, detail: Value) {
        let commit = self.git.as_ref().map_or("", |g| &g.commit);
        let mut event = json!({"type":kind,"time":now(),"session":self.author.session,"agent":self.author.agent,"model":self.author.model,"cwd":self.cwd,"commit":commit});
        if let (Some(event), Value::Object(detail)) = (event.as_object_mut(), detail) {
            event.extend(detail)
        }
        if let Err(e) = m.event(event) {
            report(&m.dir, &e)
        }
    }
    /// Somebody without a session of their own. What they write is never
    /// the next version of what they wrote before.
    pub fn nameless(&self) -> bool {
        ["you-", "terminal-"]
            .iter()
            .any(|p| self.author.session.starts_with(p))
    }
    pub fn idle(&self) -> bool {
        !self.wrote && !self.worked
    }
    pub fn status(&self) -> String {
        let state = if self.wrote {
            if self.nothing {
                "nothing to record".to_owned()
            } else if self.summary.is_empty() {
                "finished with a note".into()
            } else {
                format!("finished with a note · {}", self.summary)
            }
        } else if self.worked {
            let gap = if self.transcript.is_empty() {
                ""
            } else {
                " · "
            };
            format!("worked and wrote nothing{gap}{}", self.transcript)
        } else {
            "started and did nothing".into()
        };
        format!("{} · {} · {state}", self.author.label(), shown(&self.cwd))
    }
}

#[derive(Default, Serialize, Deserialize)]
struct Step {
    author: Author,
    command: String,
    cwd: PathBuf,
    start: i64,
    overlap: bool,
}
// Our own files in a folder. A damaged one is reported once and removed.
fn files<T: Default + serde::de::DeserializeOwned>(
    m: &Memory,
    dir: &str,
) -> io::Result<Vec<(PathBuf, T)>> {
    let mut found = vec![];
    for entry in fs::read_dir(m.dir.join(dir))? {
        let path = entry?.path();
        if hidden(&path) {
            continue;
        }
        match load(&path) {
            Ok(value) => found.push((path, value)),
            Err(e) => {
                report(&m.dir, &e);
                fs::remove_file(path)?
            }
        }
    }
    Ok(found)
}
fn steps(m: &Memory) -> io::Result<Vec<(PathBuf, Step)>> {
    let mut found = files::<Step>(m, "steps")?;
    found.retain(|(path, step)| {
        let fresh = now().saturating_sub(step.start) <= 900_000;
        if !fresh {
            let _ = fs::remove_file(path);
        }
        fresh
    });
    Ok(found)
}

// The journal keeps what happened. These files only serve the next few weeks.
fn prune(m: &Memory) -> io::Result<()> {
    sweep(&m.dir)?;
    for entry in fs::read_dir(&m.dir)? {
        let path = entry?.path();
        if path.is_dir() {
            sweep(&path)?
        }
    }
    for dir in ["sessions", "receipts"] {
        for entry in optional(fs::read_dir(m.dir.join(dir)))?
            .into_iter()
            .flatten()
        {
            let entry = entry?;
            let age = entry.metadata()?.modified()?;
            let age = age.elapsed().unwrap_or_default();
            if age.as_secs() > 60 * 86_400 {
                fs::remove_file(entry.path())?
            }
        }
    }
    Ok(())
}

// Set by the agents for every command they run.
fn inside_agent() -> bool {
    (AGENTS.iter().map(|a| a.session))
        .chain(["ZEHIN_SESSION", "CLAUDECODE"])
        .any(|k| env::var_os(k).is_some())
}

// An agent can clear its variables, but not who started the command.
#[cfg(target_os = "linux")]
fn started_by_agent() -> bool {
    let mut id = std::os::unix::process::parent_id();
    while id > 1 {
        let Ok(stat) = fs::read_to_string(format!("/proc/{id}/stat")) else {
            break;
        };
        let (Some(a), Some(b)) = (stat.find('('), stat.rfind(')')) else {
            break;
        };
        let command = fs::read(format!("/proc/{id}/cmdline")).unwrap_or_default();
        let program = command.split(|b| *b == 0).take(2).any(|arg| {
            let arg = String::from_utf8_lossy(arg);
            let name = arg.rsplit('/').next().unwrap_or_default();
            agents::program(name) || arg.contains("/claude-code/")
        });
        if program || agents::program(&stat[a + 1..b]) {
            return true;
        }
        let parent = stat[b + 1..].split_whitespace().nth(1);
        id = parent.and_then(|p| p.parse().ok()).unwrap_or(0);
    }
    false
}
#[cfg(not(target_os = "linux"))]
fn started_by_agent() -> bool {
    false
}

/// Accepting is for the owner alone. This stops an agent that tries it on
/// its way, not a program that is made to get around it.
pub fn owner_only() -> io::Result<()> {
    if io::stdin().is_terminal()
        && io::stdout().is_terminal()
        && !inside_agent()
        && !started_by_agent()
    {
        Ok(())
    } else {
        Err(invalid("Only you can approve, in your own terminal"))
    }
}

pub fn nobody_approves(m: &Memory) -> io::Result<()> {
    let about = |s: &Step| s.command.contains("zehin") && s.command.contains("approve");
    if steps(m)?.iter().any(|(_, s)| about(s)) {
        return Err(invalid(
            "An agent is running a command about approving right now. Try again when it has finished",
        ));
    }
    Ok(())
}

pub fn busy(m: &Memory) -> io::Result<bool> {
    Ok(!steps(m)?.is_empty())
}

pub fn read(m: &Memory, id: &str) -> Session {
    let path = m.dir.join("sessions").join(key(id));
    load(&path).unwrap_or_else(|e| {
        report(&m.dir, &e);
        let _ = fs::remove_file(path);
        Session::default()
    })
}

pub fn recent(m: &Memory) -> io::Result<Vec<Session>> {
    let mut sessions = files::<Session>(m, "sessions")?
        .into_iter()
        .map(|(_, s)| s)
        .filter(|s| !s.author.session.is_empty())
        .collect::<Vec<_>>();
    sessions.sort_by_key(|s| std::cmp::Reverse(s.updated));
    Ok(sessions)
}

// The same words, whatever a shell needs around them.
fn bare(text: &str) -> String {
    text.replace(['\\', '"', '\'', '`'], "")
}

// One agent can run inside another and then has the variables of both. What
// each of them is running right now tells them apart. False: it does not.
fn identity(m: &Memory, cwd: &Path, text: &str) -> io::Result<Option<(String, bool)>> {
    if let Ok(id) = env::var("ZEHIN_SESSION") {
        return Ok(Some((id, true)));
    }
    let steps = steps(m)?;
    let text = bare(text);
    let mut ids = steps
        .iter()
        .map(|(_, s)| s)
        .filter(|s| s.cwd == cwd && s.command.contains("zehin") && bare(&s.command).contains(&text))
        .map(|s| &s.author.session)
        .collect::<Vec<_>>();
    ids.dedup();
    if let [id] = ids[..] {
        return Ok(Some((id.clone(), true)));
    }
    let ids = (AGENTS.iter())
        .filter_map(|a| env::var(a.session).ok())
        .collect::<Vec<_>>();
    let sure = ids.iter().filter(|id| !read(m, id).ended).count() < 2;
    let id = ids.into_iter().max_by_key(|id| {
        let s = read(m, id);
        let open = steps.iter().any(|(_, s)| &s.author.session == id);
        (!s.ended, open, s.updated)
    });
    Ok(id.map(|id| (id, sure)))
}

pub fn current(m: &Memory, cwd: &Path, text: &str) -> io::Result<Session> {
    let id = match identity(m, cwd, text)? {
        // One of two. It must not replace what either of them wrote.
        Some((id, false)) => {
            let mut author = read(m, &id).author;
            author.session = format!("terminal-{}-{}", today(), key(&id));
            return Ok(Session {
                author,
                cwd: cwd.into(),
                ..Default::default()
            });
        }
        id => id.map(|(id, _)| id),
    };
    // Nobody else types into a terminal while no agent is at work.
    let owner = id.is_none()
        && !inside_agent()
        && io::stdin().is_terminal()
        && io::stdout().is_terminal()
        && !busy(m)?;
    let id = id.unwrap_or_else(|| {
        let who = if owner { "you" } else { "terminal" };
        format!("{who}-{}-{}", today(), key(&cwd.to_string_lossy()))
    });
    let mut session = read(m, &id);
    if session.author.session.is_empty() {
        session.cwd = cwd.into();
        session.author = Author {
            agent: env::var("ZEHIN_AGENT")
                .unwrap_or_else(|_| if owner { "you" } else { "unknown" }.into()),
            session: id,
            model: env::var("ZEHIN_MODEL").unwrap_or_default(),
            ..Default::default()
        };
    }
    if session.nameless() {
        session.daily.clear();
        session.entry.clear();
        session.tasks.clear()
    }
    Ok(session)
}

pub fn status(m: &Memory) -> io::Result<String> {
    let mut out = String::new();
    for (note, text, reason) in m.waiting()? {
        out += &format!("Not saved yet in {note}: {} ({reason})\n", text.trim())
    }
    let mut shown = HashSet::new();
    for s in recent(m)? {
        if shown.insert(s.author.agent.clone()) || s.worked && !s.wrote {
            out += &format!("{}\n", s.status());
        }
    }
    for dir in [&m.dir, &m.state.join("memory")] {
        let errors = optional(fs::read(dir.join("errors.jsonl")))?.unwrap_or_default();
        let errors = String::from_utf8_lossy(&errors);
        let errors = errors.lines().collect::<Vec<_>>();
        for line in &errors[errors.len().saturating_sub(5)..] {
            out += &format!("{line}\n")
        }
    }
    if out.is_empty() {
        out += "No sessions yet.\n"
    }
    Ok(out)
}

// Redirect to a file so a large untracked tree cannot block on a full pipe.
fn git(cwd: &Path) -> Option<Git> {
    let start = Instant::now();
    let mut output = tempfile::tempfile().ok()?;
    let mut cmd = Command::new("git");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut child = cmd
        .current_dir(cwd)
        .args([
            "--no-optional-locks",
            "-c",
            "core.fsmonitor=false",
            "status",
            "--porcelain=v2",
            "--branch",
            "--ignore-submodules=all",
        ])
        .stdin(Stdio::null())
        .stdout(output.try_clone().ok()?)
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    loop {
        match child.try_wait() {
            Ok(Some(s)) if s.success() => break,
            Ok(Some(_)) => return None,
            Ok(None) if start.elapsed() < Duration::from_millis(295) => {
                std::thread::sleep(Duration::from_millis(3))
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    output.rewind().ok()?;
    let mut bytes = vec![];
    output.read_to_end(&mut bytes).ok()?;
    let commit = String::from_utf8_lossy(&bytes)
        .lines()
        .find_map(|l| l.strip_prefix("# branch.oid "))
        .unwrap_or_default()
        .into();
    Some(Git {
        commit,
        status: format!("{:x}", zehin_core::disk::key(&bytes)),
    })
}

/// What an agent reports, as `agents::event` reads it.
pub struct Event {
    pub name: String,
    pub session: String,
    pub cwd: PathBuf,
    pub model: String,
    pub transcript: String,
    pub source: String,
    pub tool: String,
    pub step: String,
    pub input: Value,
    /// It already went on once because we asked.
    pub again: bool,
    /// A helper that the agent started.
    pub child: bool,
    /// Interrupted or failed, so nobody is there to answer.
    pub broken: bool,
}

/// What Zehin says back.
pub enum Reply {
    Page(String),
    Ask(String),
}

/// What does not need the lock, done before others have to wait for it.
pub struct Ready {
    event: Event,
    cwd: PathBuf,
    git: Option<Git>,
}
impl Ready {
    pub fn new(state: &Path, root: &Path, event: Event) -> Self {
        let cwd = event.cwd.canonicalize();
        let cwd = cwd.unwrap_or_else(|_| event.cwd.clone());
        let file = directory(state, root)
            .join("sessions")
            .join(key(&event.session));
        let s = load::<Session>(&file).unwrap_or_default();
        let needed = match event.name.as_str() {
            "SessionStart" => s.git.is_none(),
            "Stop" | "SessionEnd" => !s.worked && s.git.is_some(),
            _ => false,
        };
        let git = if needed { git(&cwd) } else { None };
        Self { event, cwd, git }
    }
}

fn input(value: &Value, out: &mut String) {
    match value {
        Value::String(s) => {
            out.push_str(s);
            out.push('\n')
        }
        Value::Array(a) => a.iter().for_each(|v| input(v, out)),
        Value::Object(m) => m.values().for_each(|v| input(v, out)),
        _ => (),
    }
}

// The page as it is now, for an agent that begins or has lost it.
fn opening(m: &Memory, s: &mut Session, source: &str) -> Reply {
    s.due = false;
    let page = crate::page::opening(m, s, source == "compact");
    s.log(m, "page", json!({"source":source,"text":page}));
    Reply::Page(page)
}

pub fn hook(m: &mut Memory, agent: &Agent, ready: Ready) -> io::Result<Option<Reply>> {
    let Ready { event: e, cwd, git } = ready;
    if e.session.is_empty() {
        return Err(invalid("Unknown session"));
    }
    let mut s = read(m, &e.session);
    s.author.session = e.session;
    s.author.agent = agent.id.into();
    if !e.model.is_empty() {
        s.author.model = e.model
    }
    s.cwd = cwd;
    if !e.transcript.is_empty() {
        s.transcript = e.transcript
    }
    let mut open = steps(m)?;
    let id = key(&format!("{}\0{}", s.author.session, e.step));
    let path = m.dir.join("steps").join(id);
    let mut reply = None;
    let others = open
        .iter()
        .any(|(_, step)| step.author.session != s.author.session);
    let mut command = String::new();
    input(&e.input, &mut command);
    match e.name.as_str() {
        // A helper works for the session that started it.
        "SessionStart" | "Stop" | "SessionEnd" if e.child => (),
        "SessionStart" => {
            s.ended = false;
            if s.git.is_none() {
                s.git = git
            }
            // The page matters more than a complete history.
            if open.is_empty()
                && let Err(e) = m.scan(&Observation::outside())
            {
                report(&m.dir, &e)
            }
            if let Err(e) = prune(m) {
                report(&m.dir, &e)
            }
            s.due = agent.late;
            if !s.due {
                reply = Some(opening(m, &mut s, &e.source))
            }
        }
        "PostCompact" => s.due = agent.late,
        "PreToolUse" => {
            if !others {
                m.scan(&Observation::outside())?;
            }
            for (file, step) in &mut open {
                if step.author.session != s.author.session && !step.overlap {
                    step.overlap = true;
                    cache(file, &serde_json::to_vec(step)?)?;
                }
            }
            let step = Step {
                author: s.author.clone(),
                cwd: s.cwd.clone(),
                start: now(),
                command,
                overlap: others,
            };
            // It may be reading the page with this very step.
            if s.due && !e.child {
                let asks = step.command.contains("zehin") && step.command.contains(" page");
                match asks {
                    true => s.due = false,
                    false => reply = Some(opening(m, &mut s, "step")),
                }
            }
            cache(&path, &serde_json::to_vec(&step)?)?;
        }
        "PostToolUse" | "PostToolUseFailure" => {
            let step = open.iter().find(|(p, _)| p == &path).map(|(_, s)| s);
            let overlap = others || step.is_some_and(|s| s.overlap);
            if command.is_empty()
                && let Some(step) = step
            {
                command.clone_from(&step.command)
            }
            let meanwhile = open
                .iter()
                .filter(|(_, step)| step.author.session != s.author.session)
                .map(|(_, step)| (step.command.clone(), step.author.clone()))
                .collect::<Vec<_>>();
            let by = Observation {
                author: s.author.clone(),
                cwd: &s.cwd,
                overlap: overlap.then_some((&command, &meanwhile)),
            };
            let mut changed = m.scan(&by)?;
            if overlap {
                changed = m.credited.contains(&s.author.session);
                // The other one will find nothing new when its step ends.
                for (_, author) in &meanwhile {
                    let mut other = read(m, &author.session);
                    if m.credited.contains(&author.session) && !other.worked {
                        other.worked = true;
                        other.store(m)?
                    }
                }
            }
            s.worked |= changed || agents::edits(&e.tool) && e.name == "PostToolUse";
            if step.is_some() {
                fs::remove_file(path)?
            }
        }
        "Stop" | "SessionEnd" => {
            if !s.worked
                && let Some(before) = &s.git
                && let Some(after) = git
            {
                s.worked = *before != after
            }
            // A refused or interrupted step never reports its end.
            for (path, step) in open {
                if step.author.session == s.author.session {
                    fs::remove_file(path)?
                }
            }
            if e.name == "SessionEnd" {
                s.ended = true;
                s.log(m, "end", json!({"worked":s.worked,"wrote":s.wrote}));
            } else if s.worked && !s.wrote && !s.reminded && !e.again && !e.broken {
                s.reminded = true;
                reply = Some(Reply::Ask("Record what changed with zehin done, or use zehin done --nothing if there is nothing to keep.".into()));
            }
        }
        _ => return Err(invalid("Unknown hook event")),
    }
    s.store(m)?;
    Ok(reply)
}
