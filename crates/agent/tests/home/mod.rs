// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#![allow(dead_code)]
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};
use zehin_memory::directory;

// What the agents set, and what would lead to their real settings.
const OTHERS: [&str; 12] = [
    "OPENCODE_CONFIG_DIR",
    "COPILOT_HOME",
    "GROK_HOME",
    "PI_CODING_AGENT_DIR",
    "OPENCODE_SESSION_ID",
    "ANTIGRAVITY_CONVERSATION_ID",
    "COPILOT_AGENT_SESSION_ID",
    "CURSOR_CONVERSATION_ID",
    "GROK_SESSION_ID",
    "GROK_HOOK_EVENT",
    "PI_SESSION_ID",
    "ZEHIN_MODEL",
];

/// A notes folder, settings and history of their own for one test.
pub struct Home {
    pub home: tempfile::TempDir,
    pub root: PathBuf,
    pub state: PathBuf,
}

impl Home {
    pub fn new() -> Self {
        let home = tempfile::tempdir().unwrap();
        let root = home.path().join("Qeydlər 📖");
        let state = home.path().join("state");
        fs::create_dir_all(root.join(".zehin")).unwrap();
        Self { home, root, state }
    }
    pub fn dir(&self) -> PathBuf {
        directory(&self.state, &self.root.canonicalize().unwrap())
    }
    pub fn cmd(&self) -> Command {
        self.program(env!("CARGO_BIN_EXE_zehin-agent").as_ref())
    }
    /// Every start goes through here, so no test reaches the real settings.
    pub fn program(&self, path: &Path) -> Command {
        let mut c = Command::new(path);
        c.current_dir(self.home.path())
            .env("ZEHIN_STATE", &self.state)
            .env("ZEHIN_FOLDER", &self.root)
            .env("ZEHIN_AGENT", "codex")
            .env("ZEHIN_SESSION", "a")
            .env_remove("ZEHIN_REQUEST_ID")
            .env_remove("CLAUDECODE")
            .env_remove("CLAUDE_CODE_SESSION_ID")
            .env_remove("CODEX_THREAD_ID")
            .env("HOME", self.home.path())
            .env("USERPROFILE", self.home.path())
            .env("CLAUDE_CONFIG_DIR", self.home.path().join(".claude"))
            .env("CODEX_HOME", self.home.path().join(".codex"))
            .env_remove("XDG_CONFIG_HOME")
            .env_remove("T3CODE_HOME");
        for name in OTHERS {
            c.env_remove(name);
        }
        c
    }
    pub fn output(&self, args: &[&str]) -> String {
        success(self.cmd().args(args).output().unwrap())
    }
    pub fn put(&self, path: &str, text: &str) {
        let p = self.root.join(path);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap()
    }
    pub fn event(&self, id: &str, event: &str, extra: Value) -> String {
        let agent = if id == "b" { "claude" } else { "codex" };
        let mut child = self
            .cmd()
            .args(["hook", "--agent", agent])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut data = json!({"session_id":id,"hook_event_name":event,"cwd":self.home.path(),"model":"Test 1","tool_use_id":"tool","transcript_path":"log.jsonl"});
        data.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        child
            .stdin
            .take()
            .unwrap()
            .write_all(data.to_string().as_bytes())
            .unwrap();
        success(child.wait_with_output().unwrap())
    }
    pub fn page(&self, id: &str, source: &str) -> String {
        let reply = self.event(id, "SessionStart", json!({"source":source}));
        let value: Value = serde_json::from_str(&reply).unwrap();
        assert_eq!(value["hookSpecificOutput"]["hookEventName"], "SessionStart");
        value["hookSpecificOutput"]["additionalContext"]
            .as_str()
            .unwrap()
            .into()
    }
}
pub fn success(out: Output) -> String {
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    String::from_utf8(out.stdout).unwrap()
}
