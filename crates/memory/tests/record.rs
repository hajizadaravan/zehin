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
        line: line.into(),
        replace: None,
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
    r.replace = Some("2".into());
    m.write(r).unwrap();
    assert_eq!(
        fs::read_to_string(&p).unwrap(),
        "\u{feff}Qərar  \r\nYarın\r\n📖\r\nGo"
    );
    fs::write(&p, "Go now\r\nQərar  \r\nYarın\r\n📖").unwrap();
    let mut r = entry("4", "Git");
    r.replace = Some("3".into());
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
