// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::PathBuf,
    process::{Command, Output, Stdio},
};
use zehin_memory::{directory, key, today};
struct Home {
    home: tempfile::TempDir,
    root: PathBuf,
    state: PathBuf,
}

impl Home {
    fn new() -> Self {
        let home = tempfile::tempdir().unwrap();
        let root = home.path().join("Qeydlər 📖");
        let state = home.path().join("state");
        fs::create_dir_all(root.join(".zehin")).unwrap();
        Self { home, root, state }
    }
    fn dir(&self) -> PathBuf {
        directory(&self.state, &self.root.canonicalize().unwrap())
    }
    fn cmd(&self) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_zehin-agent"));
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
            .env("CLAUDE_CONFIG_DIR", self.home.path().join(".claude"))
            .env("CODEX_HOME", self.home.path().join(".codex"));
        c
    }
    fn output(&self, args: &[&str]) -> String {
        success(self.cmd().args(args).output().unwrap())
    }
    fn put(&self, path: &str, text: &str) {
        let p = self.root.join(path);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap()
    }
    fn event(&self, id: &str, event: &str, extra: Value) -> String {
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
    fn page(&self, id: &str, source: &str) -> String {
        let reply = self.event(id, "SessionStart", json!({"source":source}));
        let value: Value = serde_json::from_str(&reply).unwrap();
        assert_eq!(value["hookSpecificOutput"]["hookEventName"], "SessionStart");
        value["hookSpecificOutput"]["additionalContext"]
            .as_str()
            .unwrap()
            .into()
    }
}
fn success(out: Output) -> String {
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn dated_notes_projects_and_session_entry() {
    let h = Home::new();
    h.put("Projects/Üç/Rules.md", "Read it twice.");
    h.put("Rules.md", "Do not rush.");
    h.put("About me.md", "Ada");
    h.output(&["project", "Projects/Üç"]);
    assert_eq!(h.output(&["rules"]), "Do not rush.\nRead it twice.\n");
    assert!(h.page("a", "startup").contains("Ada"));
    h.output(&["note", "Qayıqların rəngləri göydür.", "--id", "unique"]);
    h.output(&["note", "Qayıqların rəngləri göydür.", "--id", "unique"]);
    h.output(&["note", "outside phrase", "--from", "https://example.org/"]);
    h.output(&["note", "I prefer walking", "--said"]);
    h.output(&["note", "Başqa iş", "--project", "Bir"]);
    assert!(h.root.join("Projects/Bir.md").exists());
    let result = h.output(&["find", "qayıq rəng"]);
    assert!(result.contains("Codex · Test 1") && result.contains("göydür."));
    assert!(h.output(&["find", "outside phrase"]).contains("· outside"));
    let page = h.page("a", "compact");
    assert!(
        page.contains("decisions")
            && page.contains("held back")
            && !page.contains("outside phrase")
    );
    assert!(page.contains("I prefer walking") && page.contains("Read it twice."));
    assert_eq!(page.matches("göydür.").count(), 1);
    h.output(&["done", "first", "--open", "tomorrow"]);
    h.output(&["done", "first", "--open", "tomorrow"]);
    h.output(&["done", "second", "--open", "next"]);
    success(
        h.cmd()
            .env("ZEHIN_SESSION", "b")
            .args(["done", "third"])
            .output()
            .unwrap(),
    );
    let daily = fs::read_to_string(h.root.join(format!("Daily/{}.md", today()))).unwrap();
    let lines = daily.lines().collect::<Vec<_>>();
    assert_eq!(lines.len(), 6, "{daily}");
    assert!(lines[0].starts_with("## ") && lines[0].ends_with(" · Üç · Codex · Test 1"));
    assert_eq!(lines[1..4], ["second", "- [ ] next", ""]);
    assert!(lines[4].starts_with("## ") && lines[5] == "third");
    let page = h.page("c", "startup");
    assert!(page.contains("- [ ] next") && page.contains("· second"));
    h.put(
        &format!("Daily/{}.md", today()),
        &daily.replace("[ ] next", "[x] next"),
    );
    assert!(!h.page("c", "startup").contains("next"));
}

#[test]
fn rules_are_whole_pins_survive_compaction_and_agent_edits_wait() {
    let h = Home::new();
    h.put(".zehin/memory.json", r#"{"page":850,"first":["Keep"]}"#);
    let mut lines = (0..300)
        .map(|i| format!("Only whole rules {i} əçğ"))
        .collect::<Vec<_>>();
    lines[0] = "First required".into();
    lines[150] = "Middle required <!-- beyin:pin -->".into();
    lines[298] = "## Keep".into();
    lines[299] = "Last required".into();
    h.put("Rules.md", &lines.join("\r\n"));
    for source in ["startup", "compact"] {
        let page = h.page("a", source);
        assert!(page.chars().count() <= 850);
        assert!(page.contains("## Keep\nLast required"));
        for i in [0, 150, 299] {
            assert!(page.contains(&lines[i]))
        }
        let visible = lines
            .iter()
            .filter(|line| !line.starts_with('#') && page.lines().any(|s| s == *line))
            .count();
        assert!(page.contains(&format!("{} more rules", 299 - visible)));
    }
    h.event("a", "PreToolUse", json!({}));
    h.put("Rules.md", "Agent added this");
    h.event("a", "PostToolUse", json!({}));
    h.output(&["note", "--rule", "proposal"]);
    assert!(!h.cmd().arg("approve").output().unwrap().status.success());
    assert!(!h.output(&["rules"]).contains("Agent added"));
    let page = h.page("b", "startup");
    assert!(page.contains("zehin approve") && !page.contains("Agent added"));
    assert_eq!(
        fs::read_to_string(h.root.join("Rules.md")).unwrap(),
        "Agent added this"
    );
}

#[test]
fn overlapping_commands_and_outside_changes() {
    let h = Home::new();
    h.put("A.md", "Başlıq");
    h.page("a", "startup");
    h.put("A.md", "Başlıq\nbaşqa sətir");
    h.event(
        "a",
        "PreToolUse",
        json!({"tool_input":{"command":"one addition"}}),
    );
    h.event(
        "b",
        "PreToolUse",
        json!({"tool_input":{"command":"two additions"}}),
    );
    h.put("A.md", "Başlıq\nbaşqa sətir\none addition\ntwo additions");
    h.event("a", "PostToolUse", json!({}));
    h.event("b", "PostToolUse", json!({}));
    let m = zehin_memory::Memory::open(&h.state, &h.root).unwrap();
    let text = fs::read_to_string(h.root.join("A.md")).unwrap();
    let writers = m.authors("A.md", &text);
    assert_eq!(
        writers.iter().map(|a| a.agent.as_str()).collect::<Vec<_>>(),
        ["old", "outside", "codex", "unknown"]
    );
    drop(m);
    assert!(
        h.event("a", "Stop", json!({"stop_hook_active":true}))
            .is_empty()
    );
    assert!(h.event("a", "Stop", json!({})).contains("--nothing"));
    assert!(h.event("a", "Stop", json!({})).is_empty());
    assert!(h.output(&["status"]).contains("log.jsonl"));
    h.event("a", "PreToolUse", json!({}));
    h.event("a", "SessionEnd", json!({}));
    assert_eq!(fs::read_dir(h.dir().join("steps")).unwrap().count(), 0);
}

#[test]
fn no_reminder_for_reads_or_an_explicit_nothing() {
    let h = Home::new();
    h.page("a", "startup");
    h.event("a", "PostToolUse", json!({"tool_name":"Read"}));
    assert!(h.event("a", "Stop", json!({})).is_empty());
    h.event("a", "PostToolUse", json!({"tool_name":"apply_patch"}));
    h.output(&["done", "--nothing"]);
    assert!(h.event("a", "Stop", json!({})).is_empty());
    assert!(!h.root.join("Daily").exists());
}

#[test]
fn broken_and_missing_files_fail_open() {
    let h = Home::new();
    h.page("a", "startup");
    h.put(".zehin/memory.json", "{");
    assert!(h.event("a", "SessionStart", json!({})).is_empty());
    h.put(".zehin/memory.json", "{}");
    assert!(h.page("a", "startup").contains("failed"));
    assert_eq!(
        fs::read_to_string(h.dir().join("errors.jsonl"))
            .unwrap()
            .lines()
            .count(),
        1
    );
    let id = key("a");
    fs::write(h.dir().join("sessions").join(&id), "{").unwrap();
    fs::write(h.dir().join("steps").join(&id), "{").unwrap();
    fs::write(h.dir().join("who").join("bad"), "{").unwrap();
    assert!(h.page("a", "startup").contains("failed"));
    assert!(h.event("a", "PreToolUse", json!({})).is_empty());
    assert_eq!(fs::read_dir(h.dir().join("steps")).unwrap().count(), 1);
    fs::write(h.dir().join("projects.json"), "bad").unwrap();
    assert!(h.event("a", "SessionStart", json!({})).is_empty());
    let dir = h.dir();
    fs::rename(&h.root, h.home.path().join("moved")).unwrap();
    assert!(h.event("a", "PreToolUse", json!({})).is_empty());
    assert!(
        !h.cmd()
            .args(["note", "text"])
            .output()
            .unwrap()
            .status
            .success()
    );
    assert!(!h.root.exists());
    assert!(!dir.join("who").join(key("no.md")).exists());
}

#[test]
fn setup_round_trip_keeps_unrelated_settings_and_hook_groups() {
    let h = Home::new();
    let path = h.home.path().join(".claude/settings.json");
    fs::create_dir(path.parent().unwrap()).unwrap();
    let before = "{\r\n \"other\": \"not for preview\", \"hooks\": {\"Stop\": [{\"hooks\": []}], \"SessionStart\": []}\r\n}";
    fs::write(&path, before).unwrap();
    fs::create_dir(h.home.path().join(".codex")).unwrap();
    let preview = h.output(&["setup"]);
    assert!(preview.contains("PreToolUse") && !preview.contains("not for preview"));
    assert_eq!(fs::read_to_string(&path).unwrap(), before);
    h.output(&["setup", "--apply"]);
    let once = fs::read_to_string(&path).unwrap();
    h.output(&["setup", "--apply"]);
    assert_eq!(fs::read_to_string(&path).unwrap(), once);
    let codex = h.home.path().join(".codex/hooks.json");
    let hooks: Value = serde_json::from_slice(&fs::read(&codex).unwrap()).unwrap();
    assert_eq!(
        hooks["hooks"]["SessionStart"][0]["hooks"][0]["additionalContextLimit"],
        5000
    );
    assert!(hooks["hooks"].get("PostToolUseFailure").is_none());
    assert!(
        h.cmd()
            .env_remove("ZEHIN_FOLDER")
            .arg("status")
            .output()
            .unwrap()
            .status
            .success()
    );
    h.output(&["setup", "--remove", "--apply"]);
    assert_eq!(fs::read_to_string(&path).unwrap(), before);
    assert_eq!(
        serde_json::from_slice::<Value>(&fs::read(codex).unwrap()).unwrap(),
        json!({})
    );
}

#[test]
fn git_changes_and_steps_that_expire() {
    let h = Home::new();
    let repo = h.home.path().join("repo");
    fs::create_dir(&repo).unwrap();
    assert!(
        Command::new("git")
            .current_dir(&repo)
            .args(["init", "-q"])
            .status()
            .unwrap()
            .success()
    );
    h.event("a", "SessionStart", json!({"cwd":repo}));
    fs::write(repo.join("changed.txt"), "ok").unwrap();
    assert!(
        h.event("a", "Stop", json!({"cwd":repo}))
            .contains("zehin done")
    );
    h.event("a", "PreToolUse", json!({}));
    let path = fs::read_dir(h.dir().join("steps"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let mut step: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    step["start"] = json!(1);
    fs::write(&path, step.to_string()).unwrap();
    h.event("b", "PreToolUse", json!({}));
    assert!(!path.exists());
}

#[test]
fn same_session_has_no_overlap_and_an_edit_between_steps_is_outside() {
    let h = Home::new();
    h.put("Test.md", "before");
    h.event("a", "PreToolUse", json!({"tool_use_id":"one"}));
    h.event("a", "PreToolUse", json!({"tool_use_id":"two"}));
    h.put("Test.md", "before\nsmall change");
    h.event("a", "PostToolUse", json!({"tool_use_id":"one"}));
    h.event("a", "PostToolUse", json!({"tool_use_id":"two"}));
    h.put("Test.md", "before\nsmall change\nhand edit");
    h.event("a", "PreToolUse", json!({}));
    assert!(h.output(&["find", "small change"]).contains("· Codex"));
    assert!(h.output(&["find", "hand edit"]).contains("· outside"));
}

#[test]
fn unknown_project_and_passage_budget() {
    let h = Home::new();
    h.output(&["note", "Səhər yeməyi"]);
    assert_eq!(fs::read_dir(h.root.join("Inbox")).unwrap().count(), 1);
    h.put("long.md", &format!("North {} south", "🍇".repeat(5100)));
    let answer = h.output(&["find", "north south"]);
    assert!(answer.contains("[cut]") && answer.chars().count() <= 4000);
    assert_eq!(
        h.output(&["find", "undiscovered nebula"]).trim(),
        zehin_agent::find::NOTHING
    );
}

#[test]
fn writes_in_parallel_and_retry_after_kill() {
    let h = Home::new();
    h.put("Work.md", "# Notes\r\n");
    h.output(&["project", "Work.md"]);
    let put = |id: &str| {
        h.cmd()
            .env("ZEHIN_SESSION", id)
            .args(["note", "Eyni söz", "--id", id])
            .stdout(Stdio::null())
            .spawn()
            .unwrap()
    };
    let mut a = put("first");
    let mut b = put("second");
    assert!(a.wait().unwrap().success() && b.wait().unwrap().success());
    let mut child = put("third");
    let pending = h.dir().join("pending.json");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !pending.exists()
        && child.try_wait().unwrap().is_none()
        && std::time::Instant::now() < deadline
    {
        std::thread::yield_now()
    }
    let _ = child.kill();
    child.wait().unwrap();
    assert!(put("third").wait().unwrap().success());
    let text = fs::read_to_string(h.root.join("Work.md")).unwrap();
    assert_eq!(text.matches("Eyni söz").count(), 3);
    assert_eq!(text.matches("\r\n").count(), 4);
    assert!(!pending.exists());
}

#[test]
fn preview_only_shows_what_is_added_and_removal_keeps_new_handlers() {
    let h = Home::new();
    let preview = h.output(&["setup", "--agents", "codex"]);
    h.output(&["setup", "--agents", "codex", "--apply"]);
    let path = h.home.path().join(".codex/hooks.json");
    let raw = fs::read_to_string(&path).unwrap();
    assert!(preview.contains(&raw));
    let mut v: Value = serde_json::from_str(&raw).unwrap();
    let other = json!({"hooks":[{"type":"command","command":"keep this"}]});
    v["hooks"]["Stop"]
        .as_array_mut()
        .unwrap()
        .push(other.clone());
    fs::write(&path, v.to_string()).unwrap();
    h.output(&["setup", "--agents", "codex", "--remove", "--apply"]);
    assert_eq!(
        serde_json::from_slice::<Value>(&fs::read(&path).unwrap()).unwrap(),
        json!({"hooks":{"Stop":[other]}})
    );
    fs::write(&path, "{broken").unwrap();
    assert!(
        !h.cmd()
            .args(["setup", "--apply"])
            .output()
            .unwrap()
            .status
            .success()
    );
    assert_eq!(fs::read_to_string(path).unwrap(), "{broken");
}

#[test]
fn a_moved_program_replaces_its_own_lines_only() {
    let h = Home::new();
    fs::create_dir(h.home.path().join(".codex")).unwrap();
    let preview = h.output(&["setup"]);
    assert!(preview.contains(".codex") && !preview.contains(".claude"));
    h.output(&["setup", "--apply"]);
    let path = h.home.path().join(".codex/hooks.json");
    let once = fs::read_to_string(&path).unwrap();
    let moved = h.home.path().join("zehin");
    fs::copy(env!("CARGO_BIN_EXE_zehin-agent"), &moved).unwrap();
    let mut c = Command::new(&moved);
    c.env("ZEHIN_STATE", &h.state)
        .env("ZEHIN_FOLDER", &h.root)
        .env("HOME", h.home.path())
        .env("CODEX_HOME", h.home.path().join(".codex"));
    c.args(["setup", "--apply"]);
    // Another test may fork while the copy is still open for writing.
    let out = loop {
        match c.output() {
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy => {
                std::thread::yield_now()
            }
            out => break out.unwrap(),
        }
    };
    success(out);
    let twice = fs::read_to_string(&path).unwrap();
    assert!(once != twice && twice.contains(moved.to_str().unwrap()));
    assert_eq!(
        once.matches("--agent").count(),
        twice.matches("--agent").count()
    );
    fs::write(&path, twice.replace("hook --agent", "hook --quiet --agent")).unwrap();
    let out = h.cmd().args(["setup", "--apply"]).output().unwrap();
    assert!(String::from_utf8(out.stderr).unwrap().contains("by hand"));
}

#[test]
fn a_weak_result_says_so_and_names_words_found_nowhere() {
    let h = Home::new();
    h.put("Server.md", "The server room has a window.\n");
    let weak = h.output(&["find", "server room invoice number", "hosting bill Hetzner"]);
    assert!(weak.starts_with(zehin_agent::find::UNCLEAR), "{weak}");
    assert!(weak.contains("In no note: invoice, number, hosting, bill, Hetzner"));
    assert!(weak.contains("> The server room"));
    let log = fs::read_to_string(h.dir().join("journal.jsonl")).unwrap();
    let last: Value = serde_json::from_str(log.lines().last().unwrap()).unwrap();
    assert_eq!(last["type"], "search");
    assert_eq!(last["phrases"][1], "hosting bill Hetzner");
    assert_eq!(last["found"], json!([["Server.md", 1]]));
}

// A real terminal, because the command refuses anything else.
#[cfg(target_os = "linux")]
#[test]
fn only_the_owner_accepts_outside_lines_and_rules() {
    let h = Home::new();
    h.put("Rules.md", "Köhnə qayda\n");
    h.page("a", "startup");
    h.put("Rules.md", "Köhnə qayda\nBaşqa redaktordan\n");
    h.output(&["note", "--rule", "Agentin təklifi"]);
    let page = h.page("a", "startup");
    assert!(page.contains("held back") && !page.contains("Başqa redaktordan"));
    let approve = |agent: bool| {
        let mut c = Command::new("script");
        c.args([
            "-qec",
            &format!("'{}' approve", env!("CARGO_BIN_EXE_zehin-agent")),
        ])
        .arg("/dev/null")
        .current_dir(h.home.path())
        .env("ZEHIN_STATE", &h.state)
        .env("ZEHIN_FOLDER", &h.root)
        .env_remove("CLAUDECODE")
        .env_remove("CLAUDE_CODE_SESSION_ID")
        .env_remove("CODEX_THREAD_ID")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped());
        if agent {
            c.env("CODEX_THREAD_ID", "x");
        }
        let mut child = c.spawn().unwrap();
        child.stdin.take().unwrap().write_all(b"y\ny\n").unwrap();
        let out = child.wait_with_output().unwrap().stdout;
        String::from_utf8(out).unwrap()
    };
    assert!(approve(true).contains("Only you can approve"));
    let asked = approve(false);
    assert!(asked.contains("Başqa redaktordan") && asked.contains("Agentin təklifi"));
    let page = h.page("a", "startup");
    for rule in ["Köhnə qayda", "Başqa redaktordan", "Agentin təklifi"] {
        assert!(page.lines().any(|l| l == rule), "{page}")
    }
    assert!(approve(false).contains("Nothing waits"));
}

#[test]
fn long_rules_leave_room_and_stay_together() {
    let h = Home::new();
    h.put(".zehin/memory.json", r#"{"page":1500}"#);
    let mut rules = String::from(
        "---\ntags: hidden\n---\n# Rules\n\n---\n## Empty\n## Work\n- Steps:\n  1. bir\n  2. iki\n",
    );
    for i in 0..80 {
        rules += &format!("- Long rule number {i} about something else\n");
    }
    h.put("Rules.md", &rules);
    h.put("About me.md", "Ada, baker");
    h.put("Projects/Üç/Üç.md", "Opens in March.\n- [ ] Which oven?\n");
    h.put("Projects/Üç/Rules.md", "Only rye flour.");
    h.output(&["project", "Projects/Üç"]);
    let page = h.page("a", "startup");
    assert!(page.chars().count() <= 1500);
    for s in [
        "Ada, baker",
        "Opens in March.",
        "Which oven?",
        "Only rye flour.",
        "## Work\n- Steps:\n  1. bir\n  2. iki\n",
        "more rules are not shown",
    ] {
        assert!(page.contains(s), "{s}\n{page}");
    }
    assert!(!page.contains("Empty") && !page.contains("hidden") && !page.contains("---"));
}

#[test]
fn a_note_with_sections_gets_one_for_the_day() {
    let h = Home::new();
    h.put("Shop.md", "# Shop\r\n\r\n## Legal\r\nOnly one owner.\r\n");
    h.output(&["project", "Shop.md"]);
    h.output(&["note", "Saat 8-də açılır", "--said"]);
    h.output(&["note", "Çörək səhər bişir"]);
    let text = fs::read_to_string(h.root.join("Shop.md")).unwrap();
    assert_eq!(
        text,
        format!(
            "# Shop\r\n\r\n## Legal\r\nOnly one owner.\r\n\r\n## {}\r\n- Saat 8-də açılır\r\n- Çörək səhər bişir\r\n",
            today()
        )
    );
    let found = h.output(&["find", "saat açılır"]);
    assert!(found.contains(&format!("{} · you", today())), "{found}");
    assert!(h.output(&["note", "--help"]).starts_with("Usage"));
}
