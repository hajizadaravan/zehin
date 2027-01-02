// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::fs;
use zehin_core::{Note, Pos};
use zehin_memory::*;

fn entry(id: &str, line: &str) -> Request {
    Request {
        note: "A.md".into(),
        author: Author {
            id: id.into(),
            session: "one".into(),
            ..Author::named("codex")
        },
        cwd: ".".into(),
        text: line.into(),
        ..Request::default()
    }
}
#[test]
fn repeat_replace_and_hand_edit() {
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let p = root.path().join("A.md");
    fs::write(&p, "\u{feff}Qərar  \r\nYarın").unwrap();
    let mut m = Memory::open(state.path(), root.path()).unwrap();
    for _ in 0..2 {
        m.write(entry("1", "📖")).unwrap();
    }
    m.write(entry("2", "📖")).unwrap();
    let mut r = entry("3", "Go");
    r.replace = vec!["2".into()];
    m.write(r).unwrap();
    assert_eq!(
        fs::read_to_string(&p).unwrap(),
        "\u{feff}Qərar  \r\nYarın\r\n📖\r\nGo"
    );
    fs::write(&p, "Go now\r\nQərar  \r\nYarın\r\n📖").unwrap();
    let mut r = entry("4", "Git");
    r.replace = vec!["3".into()];
    m.write(r).unwrap();
    let text = fs::read_to_string(&p).unwrap();
    assert_eq!(text, "Go now\r\nQərar  \r\nYarın\r\n📖\r\nGit");
    assert_eq!(
        m.authors("A.md", &text)
            .iter()
            .map(|a| a.agent.as_str())
            .collect::<Vec<_>>(),
        ["outside", "old", "old", "codex", "codex"]
    );
    assert!(m.path("../bad.md").is_err());
}

#[test]
fn owner_save_and_damaged_history() {
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let p = root.path().join("A.md");
    fs::write(&p, "illər\n").unwrap();
    let dir = Memory::open(state.path(), root.path()).unwrap().dir;
    save(&state.path().join("memory/active.json"), &root.path()).unwrap();
    let mut note = Note::open(&p, state.path()).unwrap();
    note.on_save = Some(editor_save);
    let end = Pos { line: 1, col: 0 };
    note.replace(end, end, "🦀e\u{301}");
    note.save().unwrap();
    let m = Memory::open(state.path(), root.path()).unwrap();
    let text = fs::read_to_string(&p).unwrap();
    assert_eq!(m.authors("A.md", &text)[1].agent, "you");
    fs::write(dir.join("who").join(key("A.md")), "{}").unwrap();
    assert!(m.authors("A.md", &text).iter().all(Author::withheld));
    assert!(dir.join("errors.jsonl").exists());
    assert!(Memory::open(state.path(), &root.path().join("missing")).is_err());
}

fn names(m: &mut Memory, note: &str) -> Vec<String> {
    let text = fs::read_to_string(m.root.join(note)).unwrap();
    m.authors(note, &text)
        .into_iter()
        .map(|a| a.agent)
        .collect()
}

#[test]
fn an_entry_of_several_lines_keeps_what_the_owner_changed_in_it() {
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let p = root.path().join("A.md");
    fs::write(&p, "Əvvəl\r\n").unwrap();
    let mut m = Memory::open(state.path(), root.path()).unwrap();
    m.write(entry("1", "\n## Bir\nbirinci\n- [ ] sual"))
        .unwrap();
    m.write(entry("2", "sonra")).unwrap();
    let text = fs::read_to_string(&p).unwrap();
    assert_eq!(
        text,
        "Əvvəl\r\n\r\n## Bir\r\nbirinci\r\n- [ ] sual\r\nsonra\r\n"
    );
    fs::write(&p, text.replace("[ ] sual", "[x] sual")).unwrap();
    let mut r = entry("3", "\n## Bir\nikinci");
    r.replace = vec!["1".into()];
    m.write(r).unwrap();
    assert_eq!(
        fs::read_to_string(&p).unwrap(),
        "Əvvəl\r\n\r\n## Bir\r\nikinci\r\n- [x] sual\r\nsonra\r\n"
    );
}

#[test]
fn a_renamed_note_keeps_its_authors() {
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    fs::create_dir(root.path().join("Köhnə")).unwrap();
    fs::write(root.path().join("Köhnə/A.md"), "mənim\n").unwrap();
    fs::write(root.path().join("A.md"), "mənim də\n").unwrap();
    let mut m = Memory::open(state.path(), root.path()).unwrap();
    m.write(entry("1", "agentin")).unwrap();
    fs::rename(root.path().join("Köhnə"), root.path().join("Yeni")).unwrap();
    fs::rename(root.path().join("A.md"), root.path().join("B.md")).unwrap();
    m.scan(&Observation::outside()).unwrap();
    assert_eq!(names(&mut m, "Yeni/A.md"), ["old"]);
    assert_eq!(names(&mut m, "B.md"), ["old", "codex"]);
    drop(m);
    let mut m = Memory::open(state.path(), root.path()).unwrap();
    assert_eq!(names(&mut m, "B.md"), ["old", "codex"]);
}

#[test]
fn a_write_in_the_same_place_after_a_crash_loses_nothing() {
    for (now, expected) in [
        ("Bir\nkənardan\n", "Bir\nkənardan\nagentdən\n"),
        ("Bir\nagentdən\nkənardan\n", "Bir\nagentdən\nkənardan\n"),
    ] {
        let root = tempfile::tempdir().unwrap();
        let state = tempfile::tempdir().unwrap();
        let p = root.path().join("A.md");
        fs::write(&p, "Bir\n").unwrap();
        let dir = Memory::open(state.path(), root.path()).unwrap().dir;
        let pending = serde_json::json!({"request":entry("1", "agentdən"),"time":1,"base":"Bir\n","after":"Bir\nagentdən\n","expected":"Bir\n","staged":"Bir\nagentdən\n"});
        let file = dir.join("pending").join(key("1"));
        private(file.parent().unwrap()).unwrap();
        fs::write(&file, pending.to_string()).unwrap();
        fs::write(&p, now).unwrap();
        let mut m = Memory::open(state.path(), root.path()).unwrap();
        assert_eq!(fs::read_to_string(&p).unwrap(), expected);
        assert!(!file.exists());
        let at = expected.lines().position(|l| l == "agentdən").unwrap();
        assert_eq!(names(&mut m, "A.md")[at], "codex");
    }
}

#[test]
fn damaged_files_of_our_own_do_not_stop_the_memory() {
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let p = root.path().join("A.md");
    fs::write(&p, "bir\n").unwrap();
    fs::write(root.path().join("B.md"), "iki\n").unwrap();
    let dir = Memory::open(state.path(), root.path()).unwrap().dir;
    private(&dir.join("pending")).unwrap();
    for bad in [
        "notes.json",
        "snapshot.json",
        "pending/a",
        "stamps.json",
        "gone.json",
    ] {
        fs::write(dir.join(bad), "{").unwrap();
        let mut m = Memory::open(state.path(), root.path()).unwrap();
        m.scan(&Observation::outside()).unwrap();
        assert_eq!(names(&mut m, "A.md"), ["old"], "{bad}");
    }
    // The list is whole again, and the damaged one is kept.
    drop(Memory::open(state.path(), root.path()).unwrap());
    load::<std::collections::HashMap<String, u64>>(&dir.join("notes.json")).unwrap();
    assert!(dir.join("damaged").read_dir().unwrap().count() > 0);
    fs::remove_file(dir.join("notes.json")).unwrap();
    let mut m = Memory::open(state.path(), root.path()).unwrap();
    assert_eq!(names(&mut m, "B.md"), ["old"]);
    fs::write(dir.join("who").join(key("A.md")), "{").unwrap();
    assert_eq!(names(&mut m, "A.md"), ["unknown"]);
    m.scan(&Observation::outside()).unwrap();
    m.write(entry("1", "üç")).unwrap();
    assert_eq!(names(&mut m, "A.md"), ["unknown", "codex"]);
    assert!(troubled(&dir));
}

#[test]
fn what_cannot_be_read_beside_the_notes_is_passed_over() {
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    fs::write(root.path().join("A.md"), "bir\n").unwrap();
    let dir = Memory::open(state.path(), root.path()).unwrap().dir;
    for name in ["typed/folder", "pending/folder"] {
        private(&dir.join(name)).unwrap()
    }
    let mut m = Memory::open(state.path(), root.path()).unwrap();
    m.write(entry("1", "iki")).unwrap();
    assert!(m.waiting().unwrap().is_empty() && troubled(&dir));
    assert_eq!(names(&mut m, "A.md"), ["old", "codex"]);
}

#[test]
fn a_busy_memory_is_given_up_after_a_while() {
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let held = Memory::open(state.path(), root.path()).unwrap();
    let wait = std::time::Duration::from_millis(20);
    let e = Memory::open_within(state.path(), root.path(), wait)
        .err()
        .unwrap();
    assert_eq!(e.kind(), std::io::ErrorKind::WouldBlock);
    drop(held);
    assert!(Memory::open_within(state.path(), root.path(), wait).is_ok());
}

#[test]
fn an_entry_that_cannot_be_saved_waits_without_stopping_the_others() {
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    fs::write(root.path().join("A.md"), "bir\n").unwrap();
    let bad = root.path().join("B.md");
    fs::write(&bad, b"\xff\xfe").unwrap();
    let mut m = Memory::open(state.path(), root.path()).unwrap();
    fs::write(&bad, "iki\n").unwrap();
    m.scan(&Observation::outside()).unwrap();
    let pending = m.dir.join("pending");
    private(&pending).unwrap();
    let text = serde_json::json!({"request":Request{note:"B.md".into(),..entry("1", "üç")},"time":1,"base":"iki\n","after":"iki\nüç\n","expected":"iki\n","staged":"iki\nüç\n"});
    fs::write(pending.join(key("1")), text.to_string()).unwrap();
    fs::write(&bad, b"\xff\xfe").unwrap();
    drop(m);
    let mut m = Memory::open(state.path(), root.path()).unwrap();
    assert!(m.kept("1"));
    assert_eq!(m.waiting().unwrap()[0].0, "B.md");
    m.write(entry("2", "dörd")).unwrap();
    assert_eq!(names(&mut m, "A.md"), ["old", "codex"]);
    drop(m);
    fs::write(&bad, "iki\n").unwrap();
    let m = Memory::open(state.path(), root.path()).unwrap();
    assert_eq!(fs::read_to_string(&bad).unwrap(), "iki\nüç\n");
    assert!(m.waiting().unwrap().is_empty());
}

#[test]
fn a_sentence_that_begins_like_an_entry_is_not_the_entry() {
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let p = root.path().join("A.md");
    fs::write(&p, "Bir\n").unwrap();
    let dir = Memory::open(state.path(), root.path()).unwrap().dir;
    let pending = serde_json::json!({"request":entry("1", "Server OVH"),"time":1,"base":"Bir\n","after":"Bir\nServer OVH\n","expected":"Bir\n","staged":"Bir\nServer OVH\n"});
    private(&dir.join("pending")).unwrap();
    fs::write(dir.join("pending").join(key("1")), pending.to_string()).unwrap();
    fs::write(&p, "Bir\nServer OVH deyil\n").unwrap();
    Memory::open(state.path(), root.path()).unwrap();
    let text = fs::read_to_string(&p).unwrap();
    assert_eq!(text, "Bir\nServer OVH deyil\nServer OVH\n");
}

#[test]
fn a_moved_folder_and_a_note_that_was_away_keep_their_authors() {
    let base = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let (old, new) = (base.path().join("old"), base.path().join("new"));
    fs::create_dir(&old).unwrap();
    fs::write(old.join("A.md"), "mənim\n").unwrap();
    let mut m = Memory::open(state.path(), &old).unwrap();
    m.write(entry("1", "agentin")).unwrap();
    drop(m);
    fs::rename(&old, &new).unwrap();
    let mut m = Memory::open(state.path(), &new).unwrap();
    assert_eq!(names(&mut m, "A.md"), ["old", "codex"]);
    let away = base.path().join("away.md");
    fs::rename(new.join("A.md"), &away).unwrap();
    m.scan(&Observation::outside()).unwrap();
    drop(m);
    let mut m = Memory::open(state.path(), &new).unwrap();
    fs::write(new.join("C.md"), "başqa\n").unwrap();
    m.scan(&Observation::outside()).unwrap();
    fs::rename(&away, new.join("A.md")).unwrap();
    m.scan(&Observation::outside()).unwrap();
    assert_eq!(names(&mut m, "A.md"), ["old", "codex"]);
    assert_eq!(names(&mut m, "C.md"), ["outside"]);
}

#[test]
fn one_unreadable_note_does_not_hide_the_others() {
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    fs::write(root.path().join("A.md"), b"\xff").unwrap();
    fs::write(root.path().join("B.md"), "bir\n").unwrap();
    let mut m = Memory::open(state.path(), root.path()).unwrap();
    fs::write(root.path().join("B.md"), "bir\niki\n").unwrap();
    assert!(m.scan(&Observation::outside()).unwrap());
    m.scan(&Observation::outside()).unwrap();
    assert_eq!(names(&mut m, "B.md"), ["old", "outside"]);
    let errors = fs::read_to_string(m.dir.join("errors.jsonl")).unwrap();
    assert!(errors.contains("A.md") && errors.lines().count() == 1);
}

#[test]
fn typing_during_an_agents_write_is_signed_later() {
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let p = root.path().join("A.md");
    fs::write(&p, "bir\n").unwrap();
    let mut m = Memory::open(state.path(), root.path()).unwrap();
    save(&state.path().join("memory/active.json"), &root.path()).unwrap();
    let typed = |text: &str| {
        let old = fs::read(&p).unwrap();
        let start = std::time::Instant::now();
        let saved = editor_save(state.path(), &p, Some(&old)).unwrap();
        fs::write(&p, text).unwrap();
        saved(text.as_bytes());
        assert!(start.elapsed().as_secs() < 2);
    };
    typed("bir\nmənim\n");
    m.scan(&Observation::outside()).unwrap();
    assert_eq!(names(&mut m, "A.md"), ["old", "outside"]);
    typed("bir\nmənim\nyenə mən\n");
    drop(m);
    let mut m = Memory::open(state.path(), root.path()).unwrap();
    assert_eq!(names(&mut m, "A.md"), ["old", "you", "you"]);
}

#[test]
fn what_a_killed_process_leaves_is_swept_up() {
    let dir = tempfile::tempdir().unwrap();
    let (old, new) = (dir.path().join(".tmpA"), dir.path().join(".tmpB"));
    for p in [&old, &new] {
        fs::write(p, "x").unwrap()
    }
    let past = std::time::SystemTime::now() - std::time::Duration::from_secs(7200);
    let file = fs::File::options().write(true).open(&old).unwrap();
    file.set_modified(past).unwrap();
    sweep(dir.path()).unwrap();
    assert!(!old.exists() && new.exists());
}

// A copy and a link are not moves, but what was held back must stay so.
#[cfg(unix)]
#[test]
fn a_copied_or_linked_folder_keeps_what_was_held_back() {
    for copy in [true, false] {
        let base = tempfile::tempdir().unwrap();
        let state = tempfile::tempdir().unwrap();
        let (old, new) = (base.path().join("old"), base.path().join("new"));
        fs::create_dir(&old).unwrap();
        fs::write(old.join("A.md"), "mənim\n").unwrap();
        fs::write(old.join("Rules.md"), "## Never\n- Silmək\n").unwrap();
        drop(Memory::open(state.path(), &old).unwrap());
        fs::write(old.join("A.md"), "mənim\nsaytdan\n").unwrap();
        fs::write(old.join("Rules.md"), "- Silmək\n").unwrap();
        let mut m = Memory::open(state.path(), &old).unwrap();
        m.scan(&Observation::outside()).unwrap();
        drop(m);
        if copy {
            fs::create_dir(&new).unwrap();
            for name in ["A.md", "Rules.md"] {
                fs::copy(old.join(name), new.join(name)).unwrap();
            }
        } else {
            fs::rename(&old, &new).unwrap();
            std::os::unix::fs::symlink(&new, &old).unwrap();
        }
        for folder in [&new, &old] {
            let mut m = Memory::open(state.path(), folder).unwrap();
            assert_eq!(names(&mut m, "A.md"), ["old", "outside"]);
            let rules = m.accepted("Rules.md").unwrap();
            assert_eq!(rules.as_deref(), Some("## Never\n- Silmək\n"));
        }
    }
}

#[test]
fn the_first_sessions_after_a_move_wait_for_each_other() {
    for _ in 0..5 {
        let base = tempfile::tempdir().unwrap();
        let state = tempfile::tempdir().unwrap();
        let (old, new) = (base.path().join("old"), base.path().join("new"));
        fs::create_dir(&old).unwrap();
        fs::write(old.join("A.md"), "mənim\n").unwrap();
        let mut m = Memory::open(state.path(), &old).unwrap();
        m.write(entry("1", "agentin")).unwrap();
        drop(m);
        fs::rename(&old, &new).unwrap();
        std::thread::scope(|s| {
            for _ in 0..6 {
                s.spawn(|| drop(Memory::open(state.path(), &new).unwrap()));
            }
        });
        let mut m = Memory::open(state.path(), &new).unwrap();
        assert_eq!(names(&mut m, "A.md"), ["old", "codex"]);
    }
}

#[test]
fn a_note_that_takes_a_deleted_notes_name_brings_its_own_authors() {
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let (a, b) = (root.path().join("A.md"), root.path().join("B.md"));
    fs::write(&a, "köhnə\n").unwrap();
    fs::write(&b, "yeni\n").unwrap();
    let mut m = Memory::open(state.path(), root.path()).unwrap();
    fs::remove_file(&a).unwrap();
    m.scan(&Observation::outside()).unwrap();
    fs::rename(&b, &a).unwrap();
    m.scan(&Observation::outside()).unwrap();
    assert_eq!(names(&mut m, "A.md"), ["old"]);
    // An entry for a note that is back before anybody looked.
    let away = root.path().join("away");
    fs::rename(&a, &away).unwrap();
    m.scan(&Observation::outside()).unwrap();
    fs::rename(&away, &a).unwrap();
    m.write(entry("1", "agentin")).unwrap();
    assert_eq!(names(&mut m, "A.md"), ["old", "codex"]);
}

#[test]
fn everything_typed_during_one_wait_is_signed() {
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let p = root.path().join("A.md");
    for look in 0..3 {
        fs::write(&p, "bir\n").unwrap();
        let _ = fs::remove_dir_all(state.path().join("memory"));
        let mut m = Memory::open(state.path(), root.path()).unwrap();
        save(&state.path().join("memory/active.json"), &root.path()).unwrap();
        let agent = Observation {
            author: Author::named("codex"),
            ..Observation::outside()
        };
        for (i, text) in ["bir\niki\n", "bir\niki\nüç\n"].into_iter().enumerate() {
            let old = fs::read(&p).unwrap();
            let saved = editor_save(state.path(), &p, Some(&old)).unwrap();
            fs::write(&p, text).unwrap();
            saved(text.as_bytes());
            if look == i {
                m.scan(&agent).unwrap();
            }
        }
        drop(m);
        let mut m = Memory::open(state.path(), root.path()).unwrap();
        assert_eq!(names(&mut m, "A.md"), ["old", "you", "you"], "{look}");
    }
}

#[test]
fn an_entry_that_waits_follows_its_note_and_is_never_thrown_away() {
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let (a, b) = (root.path().join("A.md"), root.path().join("B.md"));
    fs::write(&a, "bir\n").unwrap();
    let dir = Memory::open(state.path(), root.path()).unwrap().dir;
    let pending = dir.join("pending");
    private(&pending).unwrap();
    let waiting = serde_json::json!({"request":entry("1", "iki"),"time":1,"base":"bir\n","after":"bir\niki\n","expected":"bir\n","staged":"bir\niki\n"});
    fs::write(pending.join(key("1")), waiting.to_string()).unwrap();
    fs::write(pending.join("torn"), "{\"text\":\"qalsın").unwrap();
    fs::rename(&a, &b).unwrap();
    let m = Memory::open(state.path(), root.path()).unwrap();
    assert!(m.waiting().unwrap().is_empty() && !a.exists());
    assert_eq!(fs::read_to_string(&b).unwrap(), "bir\niki\n");
    let kept = fs::read_dir(dir.join("damaged")).unwrap().next().unwrap();
    let kept = fs::read_to_string(kept.unwrap().path()).unwrap();
    assert!(kept.contains("qalsın"));
}

#[cfg(unix)]
#[test]
fn the_same_trouble_is_reported_once() {
    use std::os::unix::fs::PermissionsExt;
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    fs::write(root.path().join("A.md"), "bir\n").unwrap();
    let mut m = Memory::open(state.path(), root.path()).unwrap();
    fs::set_permissions(root.path(), fs::Permissions::from_mode(0o555)).unwrap();
    if fs::write(root.path().join("x"), "").is_ok() {
        return; // The administrator may write anywhere.
    }
    m.write(entry("1", "iki")).unwrap_err();
    let dir = m.dir.clone();
    drop(m);
    for _ in 0..4 {
        drop(Memory::open(state.path(), root.path()).unwrap())
    }
    fs::set_permissions(root.path(), fs::Permissions::from_mode(0o755)).unwrap();
    let errors = fs::read_to_string(dir.join("errors.jsonl")).unwrap();
    assert_eq!(errors.lines().count(), 1, "{errors}");
}

#[test]
fn a_note_that_was_made_again_outlives_the_list_of_deleted_ones() {
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let p = root.path().join("A.md");
    fs::write(&p, "köhnə\n").unwrap();
    let mut m = Memory::open(state.path(), root.path()).unwrap();
    fs::remove_file(&p).unwrap();
    m.scan(&Observation::outside()).unwrap();
    m.write(entry("1", "yeni")).unwrap();
    m.scan(&Observation::outside()).unwrap();
    let list = fs::read_to_string(m.dir.join("gone.json")).unwrap();
    assert_eq!(list, "{}");
    assert_eq!(names(&mut m, "A.md"), ["codex"]);
}
