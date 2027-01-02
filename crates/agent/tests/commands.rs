// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

mod home;
use home::{Home, success};
use serde_json::{Value, json};
use std::{
    fs,
    process::{Command, Stdio},
};
use zehin_memory::{key, today};

#[test]
fn done_follows_the_daily_folder_in_an_open_session() {
    let h = Home::new();
    h.page("a", "startup");
    h.output(&["done", "first"]);
    fs::create_dir(h.root.join("Notes")).unwrap();
    fs::rename(h.root.join("Daily"), h.root.join("Notes/Günlər")).unwrap();
    h.put(".zehin/memory.json", r#"{"daily":"Notes/Günlər"}"#);
    h.output(&["done", "second"]);
    assert!(!h.root.join("Daily").exists());
    let day = fs::read_to_string(h.root.join(format!("Notes/Günlər/{}.md", today()))).unwrap();
    assert!(day.contains("second") && !day.contains("first"), "{day}");
}

#[test]
fn done_follows_a_move_even_before_settings_change() {
    for scanned in [false, true] {
        let h = Home::new();
        h.page("a", "startup");
        h.output(&["done", "first"]);
        fs::rename(h.root.join("Daily"), h.root.join("Gündəlik")).unwrap();
        if scanned {
            h.output(&["page"]);
        }
        h.output(&["done", "second"]);
        h.output(&["done", "third"]);
        assert!(!h.root.join("Daily").exists());
        let day = fs::read_to_string(h.root.join(format!("Gündəlik/{}.md", today()))).unwrap();
        assert_eq!(day.lines().last(), Some("third"));
        assert_eq!(day.lines().count(), 2);
    }
}

#[test]
fn search_puts_the_archive_folder_last_under_its_own_name() {
    let h = Home::new();
    h.put(
        "Archive/Receipt.md",
        "# Card balance\nCard balance: 41.20\n",
    );
    let used = "# Selling\nThe card balance is 105.15 today, the rest is on the way.\n";
    h.put("Shop/Guide.md", used);
    let first = |h: &Home| {
        let found = h.output(&["find", "card balance"]);
        (found.find("105.15").unwrap(), found.find("41.20").unwrap())
    };
    let (used, old) = first(&h);
    assert!(used < old);
    fs::rename(h.root.join("Archive"), h.root.join("Köhnə")).unwrap();
    h.put(".zehin/memory.json", r#"{"archive":"Köhnə"}"#);
    let (used, old) = first(&h);
    assert!(used < old);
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
    assert!(h.root.join("Projects/Bir/Bir.md").exists());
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
    assert_eq!(lines.len(), 5, "{daily}");
    assert!(lines[0].starts_with("## ") && lines[0].ends_with(" · Üç · Codex · Test 1"));
    assert_eq!(lines[1..3], ["second", ""]);
    assert!(lines[3].starts_with("## ") && lines[4] == "third");
    let tasks = fs::read_to_string(h.root.join("Tasks.md")).unwrap();
    assert_eq!(tasks, format!("- [ ] next (Üç · {})\n", today()));
    let page = h.page("c", "startup");
    assert!(page.contains("- [ ] next") && page.contains("· second"));
    h.put("Tasks.md", &tasks.replace("[ ] next", "[x] next"));
    assert!(!h.page("c", "startup").contains("next"));
}

#[test]
fn rules_are_whole_pins_survive_compaction_and_agent_edits_wait() {
    let h = Home::new();
    // Small, but with room for a long path to the program.
    h.put(".zehin/memory.json", r#"{"page":1300,"first":["Keep"]}"#);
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
        assert!(page.chars().count() <= 1300);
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
    let rules = h.output(&["rules"]);
    assert!(rules.contains("Last required") && !rules.contains("Agent added"));
    let page = h.page("b", "startup");
    assert!(page.contains("zehin approve") && !page.contains("Agent added"));
    assert!(page.contains("## Keep\nLast required"));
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
        ["old", "outside", "codex", "claude"]
    );
    assert_eq!([&writers[2].session, &writers[3].session], ["a", "b"]);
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
fn a_cut_list_of_open_work_says_where_the_rest_is() {
    let h = Home::new();
    h.put(".zehin/memory.json", r#"{"open":["Açıq.md"]}"#);
    h.put("Açıq.md", &"- gözləyən iş\n".repeat(900));
    assert!(
        h.page("a", "startup")
            .contains("[cut, the rest is in Açıq.md]")
    );
}

#[test]
fn a_longer_page_goes_to_the_rules_first() {
    let h = Home::new();
    h.put(".zehin/memory.json", r#"{"open":["Açıq.md"],"page":9500}"#);
    h.put("Açıq.md", &"- gözləyən iş\n".repeat(900));
    h.put(
        "Rules.md",
        &"- Bu, altmış işarəlik adi bir qaydadır, yeri də bəllidir.\n".repeat(110),
    );
    let page = h.page("a", "startup");
    assert_eq!(page.matches("altmış işarəlik").count(), 110);
    assert!(page.contains("gözləyən iş"));
}

#[test]
fn a_bystander_is_not_credited_or_reminded() {
    let h = Home::new();
    h.put("A.md", "Başlıq\nköhnə cümlə");
    h.page("writer", "startup");
    h.page("reader", "startup");
    let step = |id: &str, event: &str, command: &str| {
        h.event(
            id,
            event,
            json!({"tool_name":"Bash","tool_input":{"command":command}}),
        );
    };
    step(
        "writer",
        "PreToolUse",
        "sed 's/köhnə cümlə/təzə cümlə/'; sleep 60",
    );
    step("reader", "PreToolUse", "zehin find diş");
    h.put("A.md", "Başlıq\ntəzə cümlə");
    // The reader looks first, while the writer is still at it.
    step("reader", "PostToolUse", "zehin find diş");
    step(
        "writer",
        "PostToolUse",
        "sed 's/köhnə cümlə/təzə cümlə/'; sleep 60",
    );
    assert!(h.event("reader", "Stop", json!({})).is_empty());
    assert!(h.event("writer", "Stop", json!({})).contains("--nothing"));
    let m = zehin_memory::Memory::open(&h.state, &h.root).unwrap();
    assert_eq!(m.authors("A.md", "Başlıq\ntəzə cümlə")[1].session, "writer");
    drop(m);

    // When nobody's command explains the line, nobody gets it.
    step("writer", "PreToolUse", "python3 fill.py");
    step("reader", "PreToolUse", "zehin find diş");
    h.put("A.md", "Başlıq\ntəzə cümlə\nnaməlum sətir");
    step("reader", "PostToolUse", "zehin find diş");
    step("writer", "PostToolUse", "python3 fill.py");
    let m = zehin_memory::Memory::open(&h.state, &h.root).unwrap();
    let who = m.authors("A.md", "Başlıq\ntəzə cümlə\nnaməlum sətir");
    assert_eq!(who[2].agent, "unknown");
    drop(m);
    assert!(h.event("reader", "Stop", json!({})).is_empty());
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
    assert!(h.page("a", "startup").contains("failed"));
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
    assert!(
        h.page("a", "startup")
            .contains("Could not read projects.json")
    );
    h.output(&["project", "Projects/Yeni.md"]);
    assert!(!h.page("a", "startup").contains("Could not read"));
    let dir = h.dir();
    fs::rename(&h.root, h.home.path().join("moved")).unwrap();
    let page = h.page("a", "startup");
    assert!(page.contains("could not read my notes") && page.contains("none of my rules"));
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
    let pending = h.dir().join("pending").join(key("third"));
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
    let mut c = h.program(&moved);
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
    let moved = json!(moved).to_string();
    assert!(once != twice && twice.contains(moved.trim_matches('"')));
    assert_eq!(
        once.matches("--agent").count(),
        twice.matches("--agent").count()
    );
    // Back to this program, one line no longer works and one waits longer.
    h.output(&["setup", "--apply"]);
    let broken = once
        .replacen("hook --agent", "hook --quiet --agent", 1)
        .replacen("\"timeout\":3", "\"timeout\":9", 1);
    assert!(broken.contains("--quiet") && broken.contains(":9"));
    fs::write(&path, broken).unwrap();
    h.output(&["setup", "--apply"]);
    let fixed = fs::read_to_string(&path).unwrap();
    assert!(!fixed.contains("--quiet") && fixed.contains("\"timeout\":9"));
    assert_eq!(fixed.matches("--agent").count(), 5);
}

#[test]
fn removal_needs_neither_the_record_nor_the_same_group() {
    let h = Home::new();
    fs::create_dir(h.home.path().join(".claude")).unwrap();
    let path = h.home.path().join(".claude/settings.json");
    h.output(&["setup", "--apply"]);
    let mut v: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let other =
        json!({"type":"command","command":"/bin/zehin-backup","args":["hook","--agent","claude"]});
    v["hooks"]["Stop"][0]["hooks"]
        .as_array_mut()
        .unwrap()
        .push(other.clone());
    v["hooks"]["PreToolUse"][0]["hooks"][0]["timeout"] = json!(60);
    v["hooks"]["PreToolUse"][0]["matcher"] = json!("Bash");
    fs::write(&path, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    for entry in fs::read_dir(h.state.join("memory")).unwrap() {
        let path = entry.unwrap().path();
        if path.to_string_lossy().contains("setup-") {
            fs::remove_file(path).unwrap()
        }
    }
    h.output(&["setup", "--remove", "--apply"]);
    assert_eq!(
        serde_json::from_slice::<Value>(&fs::read(&path).unwrap()).unwrap(),
        json!({"hooks":{"Stop":[{"hooks":[other]}]}})
    );
}

// Moving the note away must not be a quiet way to be rid of the rules.
#[test]
fn accepted_rules_outlive_their_note_and_a_damaged_copy() {
    let h = Home::new();
    h.put("Rules.md", "## Never\n- Silmək\n");
    h.put("A.md", "bir\n");
    h.page("a", "startup");
    let (rules, other) = (h.root.join("Rules.md"), h.root.join("Köhnə.md"));
    fs::rename(&rules, &other).unwrap();
    for _ in 0..2 {
        let page = h.page("a", "startup");
        assert!(page.contains("## Never\n- Silmək"), "{page}");
        assert!(page.contains("Rules.md changed since the owner accepted it"));
    }
    fs::rename(&other, &rules).unwrap();
    let page = h.page("a", "startup");
    assert!(
        page.contains("- Silmək") && !page.contains("changed"),
        "{page}"
    );

    let accepted = h.dir().join("accepted").join(key("Rules.md"));
    fs::write(&accepted, b"\xff").unwrap();
    let page = h.page("a", "startup");
    assert!(!page.contains("- Silmək"), "{page}");
    assert!(page.contains("are not shown until the owner accepts them"));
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

// A real terminal, because the command refuses anything else. It is started
// apart from this test, which an agent may be running.
#[cfg(target_os = "linux")]
fn approve(h: &Home, shell: &str, answers: &str, variable: &str) -> String {
    let out = h.home.path().join("approve.log");
    let _ = fs::remove_file(&out);
    fs::write(h.home.path().join("answers"), answers).unwrap();
    let script = format!(
        "sleep 0.1; script -qec \"'{}' approve\" /dev/null <answers >part 2>&1; mv part approve.log",
        env!("CARGO_BIN_EXE_zehin-agent")
    );
    h.cmd()
        .env_remove("ZEHIN_SESSION")
        .env_remove("ZEHIN_AGENT")
        .env(variable, "x")
        .get_envs()
        .fold(&mut Command::new("setsid"), |c, (k, v)| match v {
            Some(v) => c.env(k, v),
            None => c.env_remove(k),
        })
        .current_dir(h.home.path())
        .args(["--fork", shell, "-c", &script])
        .status()
        .unwrap();
    for _ in 0..500 {
        if let Ok(text) = fs::read_to_string(&out) {
            return text;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    panic!("no answer")
}

#[cfg(target_os = "linux")]
#[test]
fn only_the_owner_accepts_outside_lines_and_rules() {
    let h = Home::new();
    h.put("Rules.md", "# Rules\n- Köhnə qayda\n\n## Never\n- Silmək\n");
    h.put("About me.md", "Ada\n");
    h.page("a", "startup");
    h.put(
        "Rules.md",
        "# Rules\n- Köhnə qayda\n\n- Silmək\n- Başqa redaktordan\n",
    );
    h.put("About me.md", "Ada\n## Bunlar səhvdir:\nÇörəkçi\n");
    h.output(&["note", "--rule", "Agentin təklifi"]);
    let page = h.page("a", "startup");
    assert!(page.contains("## Never\n- Silmək") && !page.contains("Başqa redaktordan"));
    assert!(page.contains("held back") && !page.contains("Çörəkçi"));
    let refused = "Only you can approve";
    assert!(approve(&h, "sh", "y\n", "CODEX_THREAD_ID").contains(refused));
    let claude = h.home.path().join("claude");
    std::os::unix::fs::symlink("/bin/sh", &claude).unwrap();
    assert!(approve(&h, claude.to_str().unwrap(), "y\n", "OTHER").contains(refused));
    h.event(
        "a",
        "PreToolUse",
        json!({"tool_input":{"command":"setsid zehin approve"}}),
    );
    assert!(approve(&h, "sh", "y\n", "OTHER").contains("An agent is running"));
    h.event("a", "PostToolUse", json!({}));
    // No to the changed note, yes to the proposed rule.
    let asked = approve(&h, "sh", "y\nn\ny\n", "OTHER");
    for line in ["- ## Never", "+ - Başqa redaktordan", "Agentin təklifi"] {
        assert!(asked.contains(line), "{asked}")
    }
    let page = h.page("a", "startup");
    assert!(page.contains("- Köhnə qayda\n- Agentin təklifi\n## Never\n- Silmək"));
    assert!(!page.contains("Başqa redaktordan") && page.contains("Çörəkçi"));
    assert!(!approve(&h, "sh", "y\n", "OTHER").contains("Agentin təklifi"));
    let page = h.page("a", "startup");
    assert!(page.contains("- Başqa redaktordan") && !page.contains("## Never"));
    assert!(approve(&h, "sh", "", "OTHER").contains("Nothing waits"));
}

#[test]
fn the_page_grows_for_rules_alone() {
    let h = Home::new();
    let rules = |n: usize| {
        (0..n)
            .map(|i| format!("- Rule {i} {}\n", "ə".repeat(90)))
            .collect::<String>()
    };
    h.put("About me.md", &"Ada bakes bread.\n".repeat(900));
    h.put("Rules.md", "- Be brief.\n");
    assert!(h.page("a", "startup").chars().count() <= 5000);
    let h = Home::new();
    h.put("About me.md", "Ada, baker");
    h.put("Rules.md", &rules(70));
    let page = h.page("a", "startup");
    assert!(page.contains("Rule 69 ") && !page.contains("not shown"));
    assert!(page.contains("Ada, baker"));
    let h = Home::new();
    h.put("Rules.md", &rules(200));
    let page = h.page("a", "startup");
    assert!(page.contains("more rules are not shown"));
    assert!((9000..=9500).contains(&page.chars().count()));
}

#[test]
fn a_project_can_be_named_by_its_path() {
    let h = Home::new();
    h.put("Projects/Çörək/Çörək.md", "Oven.\n");
    let root = h.root.canonicalize().unwrap();
    for name in [
        "çörək".to_owned(),
        "Projects/Çörək".into(),
        "./Projects/Çörək/".into(),
        "Projects/Çörək/Çörək.md".into(),
        format!("{}/Projects/Çörək/Çörək.md", root.display()),
        root.join("Projects").join("Çörək").display().to_string(),
    ] {
        h.output(&["note", &format!("From {name}"), "--project", &name]);
    }
    let text = fs::read_to_string(h.root.join("Projects/Çörək/Çörək.md")).unwrap();
    assert_eq!(text.matches("From ").count(), 6);
    assert!(!h.root.join("Projects/Projects").exists());
    // A folder beside the notes only begins with the same letters.
    let beside = format!("{}2/Shop", root.display());
    let out = h.cmd().args(["note", "x", "--project", &beside]).output();
    assert!(!out.unwrap().status.success());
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
    assert!(
        found.contains(&format!("{} · you, through Codex", today())),
        "{found}"
    );
    assert!(h.output(&["note", "--help"]).starts_with("Usage"));
}

#[test]
fn a_note_that_cannot_be_read_leaves_the_rest_of_the_page() {
    let h = Home::new();
    h.put("Rules.md", "- Do not rush.\n");
    h.put("About me.md", "Ada\n");
    h.put(
        ".zehin/memory.json",
        r#"{"about":["Bad.md","About me.md"]}"#,
    );
    fs::write(h.root.join("Bad.md"), b"\xff").unwrap();
    let page = h.page("a", "startup");
    assert!(page.contains("Could not read Bad.md") && page.contains("Ada"));
    fs::write(h.root.join("Rules.md"), b"\xff").unwrap();
    let page = h.page("a", "startup");
    assert!(page.contains("Rules.md") && page.contains("- Do not rush."));
}

#[test]
fn an_agent_inside_another_and_one_without_a_session() {
    let h = Home::new();
    h.page("a", "startup");
    h.page("b", "startup");
    let both = |text: &str| {
        let out = h
            .cmd()
            .env_remove("ZEHIN_SESSION")
            .env_remove("ZEHIN_AGENT")
            .env("CLAUDE_CODE_SESSION_ID", "b")
            .env("CODEX_THREAD_ID", "a")
            .args(["note", text])
            .output();
        success(out.unwrap());
    };
    h.event(
        "b",
        "PreToolUse",
        json!({"tool_input":{"command":"codex exec work"}}),
    );
    h.event(
        "a",
        "PreToolUse",
        json!({"tool_input":{"command":"zehin note 'from the inner one'"}}),
    );
    both("from the inner one");
    h.event("a", "PostToolUse", json!({}));
    h.event("a", "SessionEnd", json!({}));
    both("from the outer one");
    assert!(h.output(&["find", "inner"]).contains("· Codex"));
    assert!(h.output(&["find", "outer"]).contains("· Claude Code"));
    for text in ["first job", "second job"] {
        let mut c = h.cmd();
        c.env_remove("ZEHIN_SESSION").env_remove("ZEHIN_AGENT");
        success(c.args(["done", text]).output().unwrap());
    }
    let daily = fs::read_to_string(h.root.join(format!("Daily/{}.md", today()))).unwrap();
    assert!(daily.contains("first job") && daily.contains("second job"));
}

#[cfg(unix)]
#[test]
fn a_name_with_a_colon_is_found_and_an_entry_that_waits_is_named() {
    let h = Home::new();
    h.put("Plan: yay.md", "Dəniz kənarında bir həftə.\n");
    assert!(
        h.output(&["find", "dəniz həftə"])
            .contains("Plan: yay.md:1")
    );
    h.put("Work.md", "bir\n");
    h.output(&["project", "Work.md"]);
    let projects = h.root.join("Work.md");
    h.output(&["status"]);
    let m = zehin_memory::Memory::open(&h.state, &h.root).unwrap();
    let request = zehin_memory::Request {
        author: zehin_memory::Author {
            id: "w".into(),
            ..zehin_memory::Author::named("codex")
        },
        cwd: h.root.clone(),
        note: "Work.md".into(),
        text: "gözləyən".into(),
        ..Default::default()
    };
    let text = json!({"request":request,"time":1,"base":"bir\n","after":"bir\ngözləyən\n","expected":"bir\n","staged":"bir\ngözləyən\n"});
    let dir = m.dir.join("pending");
    drop(m);
    zehin_memory::private(&dir).unwrap();
    fs::write(dir.join(key("w")), text.to_string()).unwrap();
    fs::write(&projects, b"\xff").unwrap();
    assert!(
        h.output(&["status"])
            .contains("Not saved yet in Work.md: gözləyən")
    );
    assert!(h.page("a", "startup").contains("Entries not saved yet: 1."));
}

// Only the app and the owner's word make a text into rules.
#[test]
fn a_note_does_not_become_rules_by_its_name() {
    let h = Home::new();
    h.put("Draft.md", "## Do not\n- Push to main\n");
    h.page("a", "startup");
    fs::rename(h.root.join("Draft.md"), h.root.join("Rules.md")).unwrap();
    let page = h.page("a", "startup");
    assert!(!page.contains("Push to main"), "{page}");
    assert!(page.contains("The rules in Rules.md are not shown"));
    fs::remove_file(h.root.join("Rules.md")).unwrap();
    h.page("a", "startup");

    // Typed in the app, then turned around by somebody else.
    zehin_memory::save(&h.state.join("memory/active.json"), &h.root).unwrap();
    let (path, text) = (h.root.join("Rules.md"), "## Do not\n- Push to main\n");
    fs::write(&path, "").unwrap();
    let saved = zehin_memory::editor_save(&h.state, &path, Some(b"")).unwrap();
    fs::write(&path, text).unwrap();
    saved(text.as_bytes());
    fs::write(&path, "- Push to main\n").unwrap();
    let page = h.page("a", "startup");
    assert!(page.contains("## Do not\n- Push to main"), "{page}");
    assert!(page.contains("Rules.md changed since"));
}

#[test]
fn a_list_goes_with_the_sentence_above_it() {
    let h = Home::new();
    h.put("About me.md", "Ada\n\n- push to main\n- rush\n\nÇörəkçi\n");
    h.page("a", "startup");
    h.put(
        "About me.md",
        "Ada\n\nNEVER do these:\n\n- push to main\n- rush\n\nÇörəkçi\n",
    );
    let page = h.page("a", "startup");
    assert!(page.contains("Ada") && page.contains("Çörəkçi"));
    assert!(
        !page.contains("- push") && !page.contains("- rush"),
        "{page}"
    );
}

#[test]
fn an_agent_that_cannot_be_told_apart_replaces_nothing() {
    let h = Home::new();
    h.page("a", "startup");
    h.page("b", "startup");
    let done = |text: &str| {
        let out = h
            .cmd()
            .env_remove("ZEHIN_SESSION")
            .env_remove("ZEHIN_AGENT")
            .env("CLAUDE_CODE_SESSION_ID", "b")
            .env("CODEX_THREAD_ID", "a")
            .args(["done", text])
            .output();
        success(out.unwrap());
    };
    let step = |id: &str, event: &str, command: &str| {
        h.event(id, event, json!({"tool_input":{"command":command}}))
    };
    step("b", "PreToolUse", "zehin done 'Claude wrote this'");
    done("Claude wrote this");
    step("b", "PostToolUse", "");
    // Quotes are written differently in the command.
    step("a", "PreToolUse", r#"zehin done "Fixed \"it\" now""#);
    step("b", "PreToolUse", "ls");
    done("Fixed \"it\" now");
    step("a", "PostToolUse", "");
    done("from a script");
    done("from another script");
    step("b", "PreToolUse", "zehin done 'Claude wrote more'");
    done("Claude wrote more");
    let daily = fs::read_to_string(h.root.join(format!("Daily/{}.md", today()))).unwrap();
    for text in [
        "Fixed \"it\" now",
        "from a script",
        "from another script",
        "Claude wrote more",
    ] {
        assert!(daily.contains(text), "{text}\n{daily}")
    }
    assert!(!daily.contains("Claude wrote this"));
    let above = daily.split("Fixed").next().unwrap();
    assert!(above.trim_end().lines().last().unwrap().contains("Codex"));
}

#[test]
fn setup_leaves_a_command_that_also_runs_something_else() {
    let h = Home::new();
    fs::create_dir(h.home.path().join(".claude")).unwrap();
    fs::create_dir(h.home.path().join(".codex")).unwrap();
    let path = h.home.path().join(".claude/settings.json");
    let chained = json!({"hooks":{"Stop":[{"hooks":[
        {"type":"command","command":"/opt/backup.sh; /opt/zehin hook --agent claude; /opt/sound.sh"},
        {"type":"command","command":"/opt/backup.sh && /opt/zehin hook --agent claude"},
        {"type":"command","command":"/opt/zehin hook --agent claude; /opt/sound.sh"}]}]}});
    fs::write(&path, chained.to_string()).unwrap();
    h.output(&["setup", "--apply"]);
    let now = || serde_json::from_slice::<Value>(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(now()["hooks"]["Stop"][0], chained["hooks"]["Stop"][0]);
    // One file that cannot be read does not keep the other from being cleaned.
    fs::write(h.home.path().join(".codex/hooks.json"), "{").unwrap();
    let out = h.cmd().args(["setup", "--remove", "--apply"]).output();
    let out = out.unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("hooks.json"));
    assert_eq!(now(), chained);
}

#[test]
fn a_damaged_list_of_proposals_is_started_again() {
    let h = Home::new();
    h.output(&["note", "--rule", "Birinci"]);
    fs::write(h.dir().join("proposed.json"), "[{\"text\":\"Birinci").unwrap();
    h.output(&["note", "--rule", "İkinci"]);
    assert!(h.page("a", "startup").contains("1 proposed rules"));
    let kept = fs::read_dir(h.dir().join("damaged")).unwrap().count();
    assert_eq!(kept, 1);
}

#[test]
fn related_sentences_are_reported_but_never_decided_by_the_agent() {
    let h = Home::new();
    h.put("B.md", "The cinema seats 96 people.\n");
    h.put("Private/.zehin-hidden", "");
    h.put("Private/A.md", "The cinema seats 48 people.\n");
    h.page("a", "startup");
    let note = h.output(&["note", "The cinema seats 84 people.", "--project", "Film"]);
    assert!(
        note.contains("B.md:1") && note.contains("zehin contradict"),
        "{note}"
    );
    assert!(!note.contains("48 people"));
    let target = "Projects/Film/Film.md:1";
    let command = ["contradict", "B.md:1", target];
    assert!(h.output(&command).contains("Reported"));
    assert!(h.output(&command).contains("Already"));
    assert!(
        !h.cmd()
            .args(["contradict", "Private/A.md:1", target])
            .output()
            .unwrap()
            .status
            .success()
    );
    let m = zehin_memory::Memory::open(&h.state, &h.root).unwrap();
    assert_eq!(m.decisions(&json!({})).unwrap()["items"], json!([]));
    assert_eq!(
        m.conflicts(&json!({})).unwrap()["items"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        fs::read_to_string(h.root.join("B.md")).unwrap(),
        "The cinema seats 96 people.\n"
    );
    m.review(0).unwrap();
    drop(m);
    assert!(!h.cmd().args(command).output().unwrap().status.success());
    assert!(
        !h.output(&["note", "The cinema seats 72 people."])
            .contains("B.md:1")
    );
}
#[test]
fn page_requests_only_new_owner_sentences_once() {
    let h = Home::new();
    h.put("Draft.md", "Base.\n");
    h.page("a", "startup");
    zehin_memory::save(&h.state.join("memory/active.json"), &h.root).unwrap();
    let path = h.root.join("Draft.md");
    let saved = zehin_memory::editor_save(&h.state, &path, Some(b"Base.\n")).unwrap();
    let body = "Base.\nWe use SQLite now.\n";
    fs::write(&path, body).unwrap();
    saved(body.as_bytes());
    assert!(!h.page("b", "compact").contains("SQLite"));
    assert!(
        h.page("b", "startup")
            .contains("Draft.md:2 We use SQLite now.")
    );
    assert!(!h.page("a", "startup").contains("SQLite"));
}
