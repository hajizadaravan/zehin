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
        replace: vec![],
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
        let pending = serde_json::json!({"request":entry("1", "agentdən"),"base":"Bir\n","after":"Bir\nagentdən\n"});
        fs::write(dir.join("pending.json"), pending.to_string()).unwrap();
        fs::write(&p, now).unwrap();
        let mut m = Memory::open(state.path(), root.path()).unwrap();
        assert_eq!(fs::read_to_string(&p).unwrap(), expected);
        assert!(!dir.join("pending.json").exists());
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
    for bad in ["notes.json", "snapshot.json", "pending.json", "stamps.json"] {
        fs::write(dir.join(bad), "{").unwrap();
        let mut m = Memory::open(state.path(), root.path()).unwrap();
        m.scan(&Observation::outside()).unwrap();
        assert_eq!(names(&mut m, "A.md"), ["old"], "{bad}");
    }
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
