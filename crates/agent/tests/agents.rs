// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

mod home;
use home::{Home, success};
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

fn say(mut c: Command, agent: &str, event: &Value) -> Value {
    let mut child = (c.args(["hook", "--agent", agent]))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    input.write_all(event.to_string().as_bytes()).unwrap();
    drop(input);
    let text = success(child.wait_with_output().unwrap());
    match text.is_empty() {
        true => Value::Null,
        false => serde_json::from_str(&text).unwrap(),
    }
}

fn bare(h: &Home) -> Command {
    let mut c = h.cmd();
    c.env_remove("ZEHIN_SESSION").env_remove("ZEHIN_AGENT");
    c
}

// One session of each agent, as it reports itself. `{cwd}` is its folder.
struct Talk {
    agent: &'static str,
    label: &'static str,
    variable: &'static str,
    session: &'static str,
    start: Value,
    // The step that gets the page, where that is not the start.
    page: fn(&Value) -> &Value,
    write: Value,
    wrote: Value,
    stop: Value,
    ask: fn(&Value) -> &Value,
    again: (&'static str, Value),
}

fn talks() -> Vec<Talk> {
    let claude = |name: &str, more: Value| {
        let mut v =
            json!({"hook_event_name":name,"session_id":"one","cwd":"{cwd}","model":"stand-in"});
        v.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        v
    };
    let tool =
        |name| json!({"tool_name":name,"tool_use_id":"call_1","tool_input":{"path":"made.txt"}});
    let bridge = |agent, label, variable| Talk {
        agent,
        label,
        variable,
        session: "one",
        start: claude("SessionStart", json!({"source":"startup"})),
        page: |v| &v["hookSpecificOutput"]["additionalContext"],
        write: claude("PreToolUse", tool("write")),
        wrote: claude("PostToolUse", tool("write")),
        stop: claude("Stop", json!({})),
        ask: |v| &v["reason"],
        again: ("stop_hook_active", json!(true)),
    };
    let agy = |name: &str, more: Value| {
        let mut v = json!({"hookEventName":name,"conversationId":"one","rootConversationId":"one",
            "cwd":"{cwd}","workspacePaths":["{cwd}"],"modelName":"stand-in","transcriptPath":"log",
            "artifactDirectoryPath":"{cwd}/drafts"});
        v.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        v
    };
    let call = json!({"name":"write_file","args":{"Path":"{cwd}/made.txt","Content":"x"}});
    let cursor = |name: &str, more: Value| {
        let mut v = json!({"hook_event_name":name,"conversation_id":"one","model":"stand-in",
            "cursor_version":"3.1","workspace_roots":["{cwd}"],"transcript_path":null});
        v.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        v
    };
    vec![
        bridge("opencode", "OpenCode · stand-in", "OPENCODE_SESSION_ID"),
        bridge("pi", "Pi · stand-in", "PI_SESSION_ID"),
        Talk {
            page: |v| &v["additionalContext"],
            ..bridge("copilot", "Copilot · stand-in", "COPILOT_AGENT_SESSION_ID")
        },
        Talk {
            stop: claude("Stop", json!({"reason":"end_turn","stopHookActive":false})),
            ..bridge("grok", "Grok · stand-in", "GROK_SESSION_ID")
        },
        Talk {
            agent: "antigravity",
            label: "Antigravity · stand-in",
            variable: "ANTIGRAVITY_CONVERSATION_ID",
            session: "one",
            start: agy("SessionStart", json!({})),
            page: |v| &v["injectSteps"][0]["systemMessage"]["systemMessage"],
            write: agy("PreToolUse", json!({"stepIdx":4,"toolCall":call.clone()})),
            wrote: agy(
                "PostToolUse",
                json!({"stepIdx":4,"toolCall":call,"error":""}),
            ),
            stop: agy(
                "Stop",
                json!({"continuationActive":false,"error":"","fullyIdle":true}),
            ),
            ask: |v| match v["decision"] == "continue" {
                true => &v["reason"],
                false => &Value::Null,
            },
            again: ("continuationActive", json!(true)),
        },
        Talk {
            agent: "cursor",
            label: "Cursor · stand-in",
            variable: "CURSOR_CONVERSATION_ID",
            session: "one",
            start: cursor("sessionStart", json!({"session_id":"one"})),
            page: |v| &v["additional_context"],
            write: cursor(
                "preToolUse",
                json!({"tool_name":"Write","tool_use_id":"t","cwd":"{cwd}","tool_input":{}}),
            ),
            wrote: cursor(
                "postToolUse",
                json!({"tool_name":"Write","tool_use_id":"t","cwd":"{cwd}","tool_input":{}}),
            ),
            stop: cursor("stop", json!({"status":"completed","loop_count":0})),
            ask: |v| &v["followup_message"],
            again: ("loop_count", json!(1)),
        },
    ]
}

fn placed(event: &Value, cwd: &Path) -> Value {
    let cwd = json!(cwd).to_string();
    let text = event.to_string().replace("{cwd}", cwd.trim_matches('"'));
    serde_json::from_str(&text).unwrap()
}

#[test]
fn every_agent_is_understood_and_answered_in_its_own_words() {
    for talk in talks() {
        let h = Home::new();
        h.put("Rules.md", "- Never send an e-mail without asking me\n");
        let tell = |event: &Value| say(bare(&h), talk.agent, &placed(event, h.home.path()));
        let started = tell(&talk.start);
        let first = tell(&talk.write);
        let page = match talk.agent {
            "grok" => {
                assert!(started.is_null());
                (talk.page)(&first)
            }
            _ => {
                assert!(first.is_null(), "{}", talk.agent);
                (talk.page)(&started)
            }
        };
        let page = page.as_str().unwrap_or_else(|| panic!("{}", talk.agent));
        assert!(page.contains("Never send an e-mail"));
        assert!(tell(&talk.wrote).is_null());

        // Interrupted, or already asked: nobody is stopped.
        let mut again = talk.stop.clone();
        again[talk.again.0] = talk.again.1.clone();
        assert!(tell(&again).is_null(), "{}", talk.agent);
        let asked = tell(&talk.stop);
        let asked = (talk.ask)(&asked).as_str().unwrap();
        assert!(asked.contains("zehin done"));
        assert!(tell(&talk.stop).is_null());

        // What it writes now has its name.
        let mut done = bare(&h);
        done.env(talk.variable, talk.session)
            .args(["done", "Made a file"]);
        success(done.output().unwrap());
        assert!(h.output(&["status"]).contains(talk.label), "{}", talk.agent);
        let daily = fs::read_dir(h.root.join("Daily")).unwrap().next();
        let daily = fs::read_to_string(daily.unwrap().unwrap().path()).unwrap();
        assert!(daily.contains(talk.label), "{daily}");
    }
}

#[test]
fn a_page_that_comes_late_comes_once() {
    let h = Home::new();
    h.put("Rules.md", "- Be brief\n");
    let event = |name: &str, command: &str, step: &str| {
        json!({"hook_event_name":name,"session_id":"g",
        "cwd":h.home.path(),"tool_name":"run_terminal_command","toolUseId":step,"tool_input":{"command":command}})
    };
    let tell = |v: Value| say(bare(&h), "grok", &v);
    let text = |v: &Value| v["hookSpecificOutput"]["additionalContext"].is_string();
    tell(event("SessionStart", "", ""));
    assert!(text(&tell(event("PreToolUse", "ls", "1"))));
    assert!(!text(&tell(event("PreToolUse", "ls", "2"))));
    // Shortened, it needs the page again. It is reading it already.
    tell(event("PostCompact", "", ""));
    assert!(!text(&tell(event("PreToolUse", "zehin page", "3"))));
    assert!(!text(&tell(event("PreToolUse", "ls", "4"))));
    tell(event("PostCompact", "", ""));
    let mut helper = event("PreToolUse", "ls", "5");
    helper["subagentType"] = json!("explore");
    assert!(!text(&tell(helper)));
    assert!(text(&tell(event("PreToolUse", "ls", "6"))));
}

#[test]
fn an_agent_that_runs_the_commands_of_another_is_not_taken_for_it() {
    let h = Home::new();
    h.put("Rules.md", "- Be brief\n");
    let start = json!({"hook_event_name":"SessionStart","session_id":"x","cwd":h.home.path()});
    let mut c = bare(&h);
    c.env("GROK_HOOK_EVENT", "session_start");
    assert!(say(c, "claude", &start).is_null());
    let mut cursor = start.clone();
    cursor["cursor_version"] = json!("3.1");
    assert!(say(bare(&h), "claude", &cursor).is_null());
    assert!(
        !h.dir()
            .join("sessions")
            .join(zehin_memory::key("x"))
            .exists()
    );
    assert!(say(bare(&h), "claude", &start).is_object());
}

#[test]
fn a_helper_belongs_to_the_session_that_started_it() {
    let h = Home::new();
    h.put("Rules.md", "- Be brief\n");
    let event = |name: &str, id: &str| {
        json!({"hookEventName":name,"conversationId":id,"rootConversationId":"root",
        "cwd":h.home.path(),"stepIdx":1,"artifactDirectoryPath":"/drafts",
        "toolCall":{"name":"write_file","args":{"Path":"/drafts/plan.md"}}})
    };
    let tell = |v: Value| say(bare(&h), "antigravity", &v);
    assert!(tell(event("SessionStart", "root")).is_object());
    assert!(tell(event("SessionStart", "helper")).is_null());
    // Its own plans are no work for the owner.
    tell(event("PreToolUse", "root"));
    tell(event("PostToolUse", "root"));
    assert!(tell(event("Stop", "root")).is_null());
    let mut real = event("PostToolUse", "helper");
    real["toolCall"]["args"]["Path"] = json!("/work/made.txt");
    tell(real);
    assert!(tell(event("Stop", "helper")).is_null());
    assert!(tell(event("Stop", "root")).is_object());
}

#[test]
fn every_agent_on_this_computer_is_set_up_and_cleaned() {
    let h = Home::new();
    let at = |path: &str| h.home.path().join(path);
    for dir in [
        ".config/opencode",
        ".gemini/config",
        ".copilot",
        ".cursor",
        ".grok",
        ".pi/agent",
    ] {
        fs::create_dir_all(at(dir)).unwrap()
    }
    let cursor = "{\n  \"version\": 1,\n  \"hooks\": {\"stop\": [{\"command\": \"mine\"}]}\n}\n";
    fs::write(at(".cursor/hooks.json"), cursor).unwrap();
    let gemini = "{\"other\": {\"Stop\": []}}\n";
    fs::write(at(".gemini/config/hooks.json"), gemini).unwrap();
    let own = [
        ".config/opencode/plugins/zehin.js",
        ".copilot/hooks/zehin.json",
        ".grok/hooks/zehin.json",
        ".grok/rules/zehin.md",
        ".pi/agent/extensions/zehin.js",
    ];
    let preview = h.output(&["setup"]);
    assert!(
        preview.contains("zehin.js") && !preview.contains("mine") && !preview.contains(".claude")
    );
    assert!(own.iter().all(|p| !at(p).exists()));

    h.output(&["setup", "--apply"]);
    let read = |path: &str| fs::read_to_string(at(path)).unwrap();
    let exe = json!(env!("CARGO_BIN_EXE_zehin-agent")).to_string();
    for path in own {
        // A sentence for the agent may use the short name.
        let text = read(path);
        let calls = [
            exe.trim_matches('"'),
            env!("CARGO_BIN_EXE_zehin-agent"),
            "zehin page",
        ];
        let calls = calls.iter().any(|c| text.contains(c));
        assert!(calls, "{path}")
    }
    assert!(!read(own[0]).contains("ZEHIN\""));
    let hooks: Value = serde_json::from_str(&read(".cursor/hooks.json")).unwrap();
    assert_eq!(hooks["hooks"]["stop"].as_array().unwrap().len(), 2);
    assert!(hooks["hooks"]["sessionStart"][0]["command"].is_string());
    let hooks: Value = serde_json::from_str(&read(".gemini/config/hooks.json")).unwrap();
    assert!(hooks["zehin"]["PreToolUse"][0]["hooks"][0]["command"].is_string());
    assert!(!h.output(&["setup"]).contains("zehin.js"));

    h.output(&["setup", "--remove", "--apply"]);
    assert!(own.iter().all(|p| !at(p).exists()));
    assert_eq!(read(".cursor/hooks.json"), cursor);
    assert_eq!(read(".gemini/config/hooks.json"), gemini);

    // Somebody else's file is left alone.
    fs::write(at(own[0]), "export default {}\n").unwrap();
    let out = h.cmd().args(["setup", "--apply"]).output().unwrap();
    assert!(!out.status.success());
    assert_eq!(read(own[0]), "export default {}\n");
}

#[test]
fn accounts_of_t3_code_are_found_and_a_shared_file_is_written_once() {
    let h = Home::new();
    let at = |path: &str| h.home.path().join(path);
    for dir in [
        ".claude",
        "second",
        "third",
        ".t3/userdata/providers/antigravity/one/config",
    ] {
        fs::create_dir_all(at(dir)).unwrap()
    }
    let shared = at(".claude/settings.json");
    fs::write(&shared, "{}\n").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&shared, at("second/settings.json")).unwrap();
    let accounts = json!({"providerInstances":{
        "a":{"driver":"claudeAgent","config":{}},
        "b":{"driver":"claudeAgent","config":{"homePath":at("second")}},
        "c":{"driver":"claudeAgent","environment":[{"name":"CLAUDE_CONFIG_DIR","value":"~/third"}]},
        "d":{"driver":"antigravity","config":{}}}});
    fs::write(at(".t3/userdata/settings.json"), accounts.to_string()).unwrap();
    h.output(&["setup", "--apply"]);
    for path in [".claude/settings.json", "third/settings.json"] {
        let text = fs::read_to_string(at(path)).unwrap();
        assert_eq!(text.matches("SessionStart").count(), 1, "{path}")
    }
    #[cfg(unix)]
    assert!(at("second/settings.json").is_symlink());
    let agy = at(".t3/userdata/providers/antigravity/one/config/hooks.json");
    assert!(
        fs::read_to_string(&agy)
            .unwrap()
            .contains("--agent antigravity")
    );
    h.output(&["setup", "--remove", "--apply"]);
    assert_eq!(fs::read_to_string(&shared).unwrap(), "{}\n");
}

#[test]
fn a_second_account_beside_the_usual_folder_is_found_without_any_other_program() {
    let h = Home::new();
    let at = |path: &str| h.home.path().join(path);
    let yes = [
        ".claude/projects",
        ".claude-work/projects",
        ".claude2/projects",
        ".codex_team/sessions",
    ];
    // Other tools, and copies.
    let no = [
        ".claude-mem/logs",
        ".claude-router/projects.d",
        ".claude-backup/projects",
        ".claude.old/projects",
        ".claudette/projects",
    ];
    for dir in yes.iter().chain(&no) {
        fs::create_dir_all(at(dir)).unwrap()
    }
    h.output(&["setup", "--apply"]);
    let file = |dir: &str| match dir.split_once('/').unwrap().0 {
        codex if codex.starts_with(".codex") => format!("{codex}/hooks.json"),
        claude => format!("{claude}/settings.json"),
    };
    for dir in yes {
        let text = fs::read_to_string(at(&file(dir))).expect(dir);
        assert!(text.contains("SessionStart"), "{dir}")
    }
    for dir in no {
        assert!(!at(&file(dir)).exists(), "{dir}")
    }
    h.output(&["setup", "--remove", "--apply"]);
    for dir in yes {
        let left = fs::read_to_string(at(&file(dir))).unwrap_or_default();
        assert!(!left.contains("zehin"), "{dir}")
    }
}
