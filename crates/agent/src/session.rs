// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    env, fs,
    io::{self, Read, Seek},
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
    pub entry: Option<String>,
    pub daily: String,
    pub summary: String,
    pub open: String,
    transcript: String,
    reminded: bool,
    ended: bool,
    git: Option<String>,
}
impl Session {
    fn path(&self, m: &Memory) -> PathBuf {
        m.dir.join("sessions").join(key(&self.author.session))
    }
    pub fn store(&mut self, m: &Memory) -> io::Result<()> {
        self.updated = now();
        cache(&self.path(m), &serde_json::to_vec(self)?)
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
            format!("worked and wrote nothing · {}", self.transcript)
        } else {
            "started and did nothing".into()
        };
        format!("{} · {} · {state}", self.author.label(), self.cwd.display())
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
fn steps(m: &Memory) -> io::Result<Vec<(PathBuf, Step)>> {
    let mut found = vec![];
    for entry in fs::read_dir(m.dir.join("steps"))? {
        let path = entry?.path();
        let step: Step = load(&path)?;
        if now().saturating_sub(step.start) > 900_000 {
            fs::remove_file(path)?
        } else {
            found.push((path, step))
        }
    }
    Ok(found)
}

pub fn recent(m: &Memory) -> io::Result<Vec<Session>> {
    let mut sessions = vec![];
    for e in fs::read_dir(m.dir.join("sessions"))? {
        match load::<Session>(&e?.path()) {
            Ok(s) if !s.author.session.is_empty() => sessions.push(s),
            Ok(_) => (),
            Err(e) => report(&m.dir, &e),
        }
    }
    sessions.sort_by_key(|s| std::cmp::Reverse(s.updated));
    Ok(sessions)
}

pub fn current(m: &Memory, cwd: &Path, text: &str) -> io::Result<Session> {
    let mut id = ["ZEHIN_SESSION", "CLAUDE_CODE_SESSION_ID", "CODEX_THREAD_ID"]
        .into_iter()
        .find_map(|k| env::var(k).ok());
    if id.is_none() {
        let mut ids = HashSet::new();
        for (_, step) in steps(m)? {
            if step.cwd == cwd && step.command.contains("zehin") && step.command.contains(text) {
                ids.insert(step.author.session);
            }
        }
        if ids.len() == 1 {
            id = ids.into_iter().next()
        }
    }
    let id = id.unwrap_or_else(|| format!("terminal-{}", key(&cwd.to_string_lossy())));
    let mut session: Session = load(&m.dir.join("sessions").join(key(&id)))?;
    if session.author.session.is_empty() {
        session.cwd = cwd.into();
        session.author = Author {
            agent: env::var("ZEHIN_AGENT").unwrap_or_else(|_| "unknown".into()),
            session: id,
            model: env::var("ZEHIN_MODEL").unwrap_or_default(),
            ..Default::default()
        };
    }
    Ok(session)
}

pub fn status(m: &Memory) -> io::Result<String> {
    let mut out = String::new();
    let mut shown = HashSet::new();
    for s in recent(m)? {
        if shown.insert(s.author.agent.clone()) || s.worked && !s.wrote {
            out += &format!("{}\n", s.status());
        }
    }
    for dir in [&m.dir, &m.state.join("memory")] {
        if let Some(errors) = optional(fs::read_to_string(dir.join("errors.jsonl")))? {
            out += &errors
        }
    }
    if out.is_empty() {
        out += "No sessions yet.\n"
    }
    Ok(out)
}

// Redirect to a file so a large untracked tree cannot block on a full pipe.
fn git(cwd: &Path, dir: &Path) -> Option<String> {
    let start = Instant::now();
    let mut output = tempfile::tempfile_in(dir).ok()?;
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
    Some(format!("{:x}", zehin_core::disk::key(&bytes)))
}

#[derive(Deserialize)]
pub struct Event {
    hook_event_name: String,
    session_id: String,
    cwd: PathBuf,
    model: Option<String>,
    transcript_path: Option<String>,
    source: Option<String>,
    tool_name: Option<String>,
    tool_use_id: Option<String>,
    tool_input: Option<Value>,
    stop_hook_active: Option<bool>,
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

pub fn hook(m: &mut Memory, agent: &str, e: Event) -> io::Result<String> {
    if !matches!(agent, "claude" | "codex") || e.session_id.is_empty() {
        return Err(invalid("Unknown agent or session"));
    }
    let mut s: Session = load(&m.dir.join("sessions").join(key(&e.session_id)))?;
    s.author.session = e.session_id;
    s.author.agent = agent.to_owned();
    if let Some(model) = e.model {
        s.author.model = model
    }
    s.cwd = e.cwd.canonicalize().unwrap_or(e.cwd);
    if let Some(path) = e.transcript_path {
        s.transcript = path
    }
    let mut open = steps(m)?;
    let id = key(&format!(
        "{}\0{}",
        s.author.session,
        e.tool_use_id.as_deref().unwrap_or("")
    ));
    let path = m.dir.join("steps").join(id);
    let mut reply = None;
    let others = open
        .iter()
        .any(|(_, step)| step.author.session != s.author.session);
    let mut command = String::new();
    if let Some(v) = e.tool_input {
        input(&v, &mut command)
    }
    match e.hook_event_name.as_str() {
        "SessionStart" => {
            s.ended = false;
            if s.git.is_none() {
                s.git = git(&s.cwd, &m.dir)
            }
            if open.is_empty() {
                m.scan(&Observation::outside())?;
            }
            let page = crate::page::opening(m, &s, e.source.as_deref() == Some("compact"))?;
            reply = Some(
                json!({"hookSpecificOutput":{"hookEventName":"SessionStart","additionalContext":page}}),
            );
        }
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
            let by = Observation {
                author: s.author.clone(),
                cwd: &s.cwd,
                overlap: overlap.then_some(&command),
            };
            let changed = m.scan(&by)?;
            let edit = matches!(
                e.tool_name.as_deref(),
                Some("Edit" | "Write" | "MultiEdit" | "NotebookEdit" | "apply_patch")
            );
            s.worked |= changed || edit && e.hook_event_name == "PostToolUse";
            if step.is_some() {
                fs::remove_file(path)?
            }
        }
        "Stop" | "SessionEnd" => {
            if !s.worked
                && let Some(before) = &s.git
                && let Some(after) = git(&s.cwd, &m.dir)
            {
                s.worked = *before != after
            }
            if e.hook_event_name == "SessionEnd" {
                s.ended = true;
                for (path, step) in open {
                    if step.author.session == s.author.session {
                        fs::remove_file(path)?
                    }
                }
            } else if s.worked && !s.wrote && !s.reminded && !e.stop_hook_active.unwrap_or(false) {
                s.reminded = true;
                reply = Some(
                    json!({"decision":"block","reason":"Record what changed with zehin done, or use zehin done --nothing if there is nothing to keep."}),
                );
            }
        }
        _ => return Err(invalid("Unknown hook event")),
    }
    s.store(m)?;
    Ok(reply.map(|v| v.to_string()).unwrap_or_default())
}
