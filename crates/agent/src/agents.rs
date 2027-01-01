// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The agents that can call Zehin by themselves: where each one keeps its
//! settings, what it sends and how it wants to be answered.
use crate::session::{Event, Reply};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    env, fs, io,
    path::{Path, PathBuf},
};
use zehin_memory::{invalid, shown};

/// How Zehin gets into a file.
#[derive(Clone, Copy, PartialEq)]
pub enum Form {
    /// Lines between other settings, in groups that can have a matcher.
    Groups,
    /// Lines between other settings, one after the other.
    List,
    /// One entry of our own name.
    Entry,
    /// A file of our own.
    Hooks,
    Script(&'static str),
    Words,
}

pub struct Agent {
    pub id: &'static str,
    /// Its settings folder: a variable, or a place in the home directory.
    variable: &'static str,
    home: &'static str,
    /// What is in that folder only when the agent is used here.
    sign: &'static str,
    /// What is in every folder that somebody has used the agent with.
    used: &'static [&'static str],
    pub files: &'static [(&'static str, Form)],
    pub events: &'static [&'static str],
    /// Its name in the settings of T3 Code.
    driver: &'static str,
    /// Names the session in every command that the agent runs.
    pub session: &'static str,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    program: &'static str,
    /// It throws away what a command says when a session begins.
    pub late: bool,
    /// Written after its documentation, and never seen at work.
    pub untried: bool,
}

const NONE: Agent = Agent {
    id: "",
    variable: "",
    home: "",
    sign: "",
    used: &[],
    files: &[],
    events: &[
        "SessionStart",
        "PreToolUse",
        "PostToolUse",
        "Stop",
        "SessionEnd",
    ],
    driver: "",
    session: "",
    program: "",
    late: false,
    untried: false,
};

pub const AGENTS: [Agent; 8] = [
    Agent {
        id: "claude",
        variable: "CLAUDE_CONFIG_DIR",
        home: ".claude",
        used: &["projects", ".credentials.json"],
        files: &[("settings.json", Form::Groups)],
        events: &[
            "SessionStart",
            "PreToolUse",
            "PostToolUse",
            "PostToolUseFailure",
            "Stop",
            "SessionEnd",
        ],
        driver: "claudeAgent",
        session: "CLAUDE_CODE_SESSION_ID",
        program: "claude",
        ..NONE
    },
    Agent {
        id: "codex",
        variable: "CODEX_HOME",
        home: ".codex",
        used: &["sessions", "auth.json"],
        files: &[("hooks.json", Form::Groups)],
        driver: "codex",
        session: "CODEX_THREAD_ID",
        program: "codex",
        ..NONE
    },
    Agent {
        id: "opencode",
        variable: "OPENCODE_CONFIG_DIR",
        home: ".config/opencode",
        files: &[(
            "plugins/zehin.js",
            Form::Script(include_str!("scripts/opencode.js")),
        )],
        driver: "opencode",
        session: "OPENCODE_SESSION_ID",
        program: "opencode",
        ..NONE
    },
    Agent {
        id: "antigravity",
        home: ".gemini",
        sign: "config",
        files: &[("config/hooks.json", Form::Entry)],
        events: &["SessionStart", "PreToolUse", "PostToolUse", "Stop"],
        driver: "antigravity",
        session: "ANTIGRAVITY_CONVERSATION_ID",
        program: "agy",
        ..NONE
    },
    Agent {
        id: "copilot",
        variable: "COPILOT_HOME",
        home: ".copilot",
        used: &["session-state"],
        files: &[("hooks/zehin.json", Form::Hooks)],
        driver: "githubCopilot",
        session: "COPILOT_AGENT_SESSION_ID",
        program: "copilot",
        ..NONE
    },
    Agent {
        id: "cursor",
        home: ".cursor",
        files: &[("hooks.json", Form::List)],
        events: &[
            "sessionStart",
            "preToolUse",
            "postToolUse",
            "postToolUseFailure",
            "stop",
            "sessionEnd",
        ],
        driver: "cursor",
        session: "CURSOR_CONVERSATION_ID",
        program: "cursor-agent",
        untried: true,
        ..NONE
    },
    Agent {
        id: "grok",
        variable: "GROK_HOME",
        home: ".grok",
        used: &["sessions", "auth.json"],
        files: &[
            ("hooks/zehin.json", Form::Hooks),
            ("rules/zehin.md", Form::Words),
        ],
        events: &[
            "SessionStart",
            "PreToolUse",
            "PostToolUse",
            "PostToolUseFailure",
            "PostCompact",
            "Stop",
            "SessionEnd",
        ],
        driver: "grok",
        session: "GROK_SESSION_ID",
        program: "grok",
        late: true,
        ..NONE
    },
    Agent {
        id: "pi",
        variable: "PI_CODING_AGENT_DIR",
        home: ".pi/agent",
        files: &[(
            "extensions/zehin.js",
            Form::Script(include_str!("scripts/pi.js")),
        )],
        driver: "pi",
        session: "PI_SESSION_ID",
        program: "pi",
        ..NONE
    },
];

pub fn find(id: &str) -> io::Result<&'static Agent> {
    AGENTS.iter().find(|a| a.id == id).ok_or_else(|| {
        let names = AGENTS.map(|a| a.id).join(", ");
        invalid(&format!("Unknown agent {id}. Expected one of {names}"))
    })
}

/// A program of this name is an agent.
#[cfg(target_os = "linux")]
pub fn program(name: &str) -> bool {
    AGENTS.iter().any(|a| a.program == name)
}

/// The settings folders of an agent, each one once.
pub struct Homes {
    pub folders: Vec<PathBuf>,
    /// How many of them are accounts.
    pub accounts: usize,
}

// T3 Code gives its accounts folders of their own.
fn t3() -> Option<(PathBuf, Value)> {
    let base = env::var_os("T3CODE_HOME").filter(|v| !v.is_empty());
    let base = base.map_or_else(
        || env::home_dir().map(|h| h.join(".t3")),
        |v| Some(v.into()),
    );
    let data = base?.join("userdata");
    let settings = fs::read(data.join("settings.json")).ok()?;
    Some((data, serde_json::from_slice(&settings).ok()?))
}

fn expanded(path: &str) -> Option<PathBuf> {
    let path = path.trim();
    match path.strip_prefix("~/").or(path.strip_prefix("~\\")) {
        Some(rest) => Some(env::home_dir()?.join(rest)),
        None if path == "~" => env::home_dir(),
        None => Some(path.into()).filter(|p: &PathBuf| p.is_absolute()),
    }
}

impl Agent {
    fn usual(&self) -> Option<PathBuf> {
        Some(env::home_dir()?.join(self.home))
    }

    // Where a terminal would find it.
    fn own(&self) -> Option<PathBuf> {
        let set = |name| env::var_os(name).filter(|v| !v.is_empty());
        let named = set(self.variable).map(PathBuf::from);
        let shared = || set("XDG_CONFIG_HOME").map(|v| PathBuf::from(v).join("opencode"));
        named
            .or_else(|| {
                if self.id == "opencode" {
                    shared()
                } else {
                    None
                }
            })
            .or_else(|| self.usual())
    }

    // For a second account people set the variable to a folder beside the
    // usual one, such as `~/.claude-work`. Other tools have names like that
    // too, and so do copies.
    fn beside(&self) -> Vec<PathBuf> {
        let account = |name: &str| {
            let rest = name.strip_prefix(self.home).unwrap_or_default();
            let copy = ["bak", "backup", "old", "copy", "orig"];
            !rest.is_empty()
                && !rest.starts_with(char::is_alphabetic)
                && !(rest.to_lowercase().split(|c: char| !c.is_alphabetic()))
                    .any(|word| copy.contains(&word))
        };
        let all = env::home_dir().and_then(|home| fs::read_dir(home).ok());
        let mut all: Vec<_> = (all.into_iter().flatten().flatten())
            .filter(|e| e.file_name().to_str().is_some_and(account))
            .map(|e| e.path())
            .filter(|path| self.used.iter().any(|name| path.join(name).exists()))
            .collect();
        all.sort();
        all
    }

    /// Its own folder, also when the agent was never used here.
    pub fn home(&self) -> io::Result<PathBuf> {
        self.own().ok_or_else(|| invalid("No home directory"))
    }

    pub fn homes(&self) -> Homes {
        let mut folders: Vec<_> = self.own().into_iter().collect();
        folders.extend(self.usual());
        folders.extend(self.beside());
        let t3 = t3();
        if let Some((_, settings)) = &t3 {
            let all = settings["providerInstances"].as_object();
            let all = all.into_iter().flat_map(|all| all.values());
            for account in all.filter(|a| a["driver"] == self.driver) {
                let set = account["environment"].as_array();
                let set = set.into_iter().flatten();
                let named = set
                    .filter(|e| !self.variable.is_empty() && e["name"] == self.variable)
                    .find_map(|e| expanded(e["value"].as_str()?));
                let chosen = || expanded(account["config"]["homePath"].as_str()?);
                folders.extend(named.or_else(chosen))
            }
        }
        let real = folders.iter().filter_map(|f| f.canonicalize().ok());
        let accounts = real.collect::<BTreeSet<_>>().len();
        // T3 Code runs Antigravity in a folder that it makes itself.
        if let Some((data, _)) = t3.filter(|_| self.id == "antigravity") {
            let made = fs::read_dir(data.join("providers/antigravity"));
            folders.extend(made.into_iter().flatten().flatten().map(|e| e.path()))
        }
        let mut seen = vec![];
        folders.retain(|folder| {
            // Accounts often share the file itself by a link.
            let file = folder.join(self.files[0].0);
            let real = file.canonicalize().or_else(|_| folder.canonicalize());
            let new = folder.join(self.sign).is_dir()
                && real.as_ref().is_ok_and(|real| !seen.contains(real));
            seen.extend(real);
            new
        });
        Homes { folders, accounts }
    }
}

// The same words in any shell. PowerShell takes a quoted path for a text,
// cmd does not.
pub fn line(exe: &str, agent: &str) -> String {
    if !cfg!(windows) {
        format!("'{}' hook --agent {agent}", exe.replace('\'', "'\\''"))
    } else if exe.contains(' ') {
        format!("cmd /c \"{exe}\" hook --agent {agent}")
    } else {
        format!("{exe} hook --agent {agent}")
    }
}

pub const MARK: &str = "Made by Zehin.";

/// The whole text of a file of our own.
pub fn text(agent: &Agent, form: Form, exe: &str) -> String {
    match form {
        Form::Script(script) => script.replace("\"ZEHIN\"", &json!(exe).to_string()),
        Form::Words => format!(
            "<!-- {MARK} Turning {} off in Zehin deletes this file. -->\n\
             The owner's rules, decisions and open work are kept by Zehin. If they are not in this \
             conversation yet, run `{} page` first, before you answer or do anything else, and follow it.\n",
            zehin_memory::agent_name(agent.id),
            match exe.contains(' ') {
                true => format!("\"{exe}\""),
                false => exe.into(),
            }
        ),
        _ => {
            let flat = agent.id == "copilot";
            let lines = agent.events.iter().map(|event| {
                let hook = handler(agent, event, exe);
                let entry = match flat {
                    true => hook,
                    false => json!({"hooks":[hook]}),
                };
                format!("  \"{event}\":[{entry}]")
            });
            let version = if flat { "\n  \"version\":1," } else { "" };
            let lines = lines.collect::<Vec<_>>().join(",\n");
            format!("{{{version}\n  \"hooks\":{{\n{lines}}}}}\n")
        }
    }
}

/// The command an agent runs for an event.
pub fn handler(agent: &Agent, event: &str, exe: &str) -> Value {
    let mut hook = match agent.id {
        "claude" => json!({"type":"command","command":exe,"args":["hook","--agent","claude"]}),
        "cursor" => json!({"command":line(exe, agent.id)}),
        id => json!({"type":"command","command":line(exe, id)}),
    };
    if event == "SessionStart" && agent.id == "codex" {
        hook["additionalContextLimit"] = json!(5000)
    }
    let time = match agent.id {
        "copilot" => "timeoutSec",
        _ => "timeout",
    };
    let ends = event.eq_ignore_ascii_case("SessionEnd");
    hook[time] = json!(if ends { 3 } else { 15 });
    hook
}

/// The entry with our name, for Antigravity.
pub fn entry(agent: &Agent, exe: &str) -> Value {
    let hooks = agent.events.iter().map(|event| {
        let hook = handler(agent, event, exe);
        let value = match event.ends_with("ToolUse") {
            true => json!([{"matcher":"*","hooks":[hook]}]),
            false => json!([hook]),
        };
        (event.to_string(), value)
    });
    Value::Object(hooks.collect())
}

fn first<'a>(raw: &'a Value, names: &[&str]) -> &'a str {
    let mut found = names.iter().filter_map(|n| raw[n].as_str());
    found.find(|s| !s.is_empty()).unwrap_or_default()
}

/// What happened, in the words of every agent alike. Nothing for an event
/// that is not this agent's own.
pub fn event(agent: &Agent, raw: &Value) -> Option<Event> {
    // Grok and Cursor also run the commands in the settings of others.
    let grok = env::var_os("GROK_HOOK_EVENT").is_some();
    let cursor = raw.get("cursor_version").is_some();
    if grok && agent.id != "grok" || cursor && agent.id != "cursor" {
        return None;
    }
    let name = first(raw, &["hook_event_name", "hookEventName"]);
    let mut name = match name.split_at_checked(1) {
        Some((a, b)) => a.to_uppercase() + b,
        None => String::new(),
    };
    let call = &raw["toolCall"];
    let fault = first(raw, &["error"]);
    let root = first(raw, &["rootConversationId"]);
    let child = !root.is_empty() && root != first(raw, &["conversationId"])
        || raw["subagentType"].is_string();
    let asked = first(raw, &["reason", "status"]);
    let broken = match agent.id {
        "grok" | "cursor" => !matches!(asked, "" | "end_turn" | "completed"),
        _ => !fault.is_empty(),
    };
    if name == "PostToolUse" && !fault.is_empty() {
        name = "PostToolUseFailure".into()
    }
    let step = match &raw["stepIdx"] {
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    };
    let id = [
        first(raw, &["tool_use_id", "toolUseId"]),
        first(call, &["id"]),
        &step,
    ];
    let inputs = [&raw["tool_input"], &raw["toolInput"], &call["args"]];
    let input = inputs.into_iter().find(|v| !v.is_null());
    let folder = ["workspace_roots", "workspacePaths"]
        .into_iter()
        .find_map(|n| raw[n][0].as_str());
    let cwd = match first(raw, &["cwd"]) {
        "" => folder.unwrap_or_default(),
        cwd => cwd,
    };
    // Its own plans and lists are not the owner's files.
    let drafts = first(raw, &["artifactDirectoryPath"]);
    let drafts = !drafts.is_empty() && input.is_some_and(|v| v.to_string().contains(drafts));
    let tool = match first(raw, &["tool_name", "toolName"]) {
        _ if drafts => "",
        "" => first(call, &["name"]),
        name => name,
    };
    let sessions = [
        "session_id",
        "sessionId",
        "conversation_id",
        "conversationId",
    ];
    Some(Event {
        name,
        session: match root {
            "" => first(raw, &sessions),
            root => root,
        }
        .into(),
        cwd: cwd.into(),
        model: first(raw, &["model", "modelName"]).into(),
        transcript: first(raw, &["transcript_path", "transcriptPath"]).into(),
        source: first(raw, &["source"]).into(),
        tool: tool.into(),
        step: id.into_iter().find(|s| !s.is_empty()).unwrap_or("").into(),
        input: input.cloned().unwrap_or_default(),
        again: raw["stop_hook_active"] == true
            || raw["continuationActive"] == true
            || raw["loop_count"].as_u64().is_some_and(|n| n > 0),
        child,
        broken,
    })
}

/// The same answer as every agent wants to read it.
pub fn answer(agent: &Agent, event: &str, reply: &Reply) -> Value {
    match (agent.id, reply) {
        ("antigravity", Reply::Page(text)) => {
            json!({"injectSteps":[{"systemMessage":{"systemMessage":text}}]})
        }
        ("antigravity", Reply::Ask(text)) => json!({"decision":"continue","reason":text}),
        ("cursor", Reply::Page(text)) => json!({"additional_context":text}),
        ("cursor", Reply::Ask(text)) => json!({"followup_message":text}),
        ("copilot", Reply::Page(text)) => json!({"additionalContext":text}),
        (_, Reply::Page(text)) => {
            json!({"hookSpecificOutput":{"hookEventName":event,"additionalContext":text}})
        }
        (_, Reply::Ask(text)) => json!({"decision":"block","reason":text}),
    }
}

/// It changes a file, whatever the agent calls it.
pub fn edits(tool: &str) -> bool {
    let name = tool.replace('_', "").to_lowercase();
    [
        "edit",
        "write",
        "create",
        "delete",
        "patch",
        "multiedit",
        "notebookedit",
        "editnotebook",
        "applypatch",
        "editfile",
        "writefile",
        "createfile",
        "deletefile",
        "strreplace",
        "searchreplace",
        "writetofile",
        "replacefilecontent",
        "multireplacefilecontent",
    ]
    .contains(&name.as_str())
}

pub fn named(path: &Path) -> String {
    let path = shown(path);
    let home = env::home_dir().map(|h| shown(&h)).unwrap_or_default();
    match path.strip_prefix(&home) {
        Some(rest) if !home.is_empty() && rest.starts_with(['/', '\\']) => format!("~{rest}"),
        _ => path,
    }
}
