// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use serde::Serialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use tempfile::tempdir;
use zehin_core::disk;
use zehin_memory::*;

fn sha128(s: &str) -> String {
    format!(
        "{:032x}",
        u128::from_be_bytes(Sha256::digest(s)[..16].try_into().unwrap())
    )
}

fn path_id(s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    sha128(&s.nfc().collect::<String>())
}

fn record_note(m: &mut Memory, note: &str, text: &str, author: Author) {
    let p = m.root.join(note);
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(&p, text).unwrap();
    m.record(
        note,
        text,
        &Observation {
            author,
            ..Observation::outside()
        },
    )
    .unwrap();
}

#[derive(Serialize)]
struct PeerFile {
    v: u8,
    device: String,
    seq: u64,
    notes: BTreeMap<String, Value>,
    events: Vec<Value>,
    sum: String,
}

/// Build a syntactically valid peer file with a valid SHA-256 checksum matching shared.rs::File.
fn make_peer_file(
    device: &str,
    seq: u64,
    notes: BTreeMap<String, Value>,
    events: Vec<Value>,
) -> Vec<u8> {
    let mut f = PeerFile {
        v: 1,
        device: device.into(),
        seq,
        notes,
        events,
        sum: String::new(),
    };
    let raw_for_sum = serde_json::to_vec(&f).unwrap();
    f.sum = format!("{:x}", Sha256::digest(&raw_for_sum));
    serde_json::to_vec(&f).unwrap()
}

#[test]
fn a_restore_never_joins_rows_or_moves_a_signature_into_text() {
    for (old, edit, later) in [
        ("a\nb", "a\n", "a"),
        (
            "\u{feff}first\nsecond\n",
            "\u{feff}agent\nfirst\nsecond\n",
            "\u{feff}agent\nowner\nfirst\nsecond\n",
        ),
        ("old\n", "\u{feff}", "\u{feff}\nowner line"),
        ("\u{feff}", "\u{feff}agent", "\u{feff}agent\nowner\n"),
    ] {
        let (root, state) = (tempdir().unwrap(), tempdir().unwrap());
        let mut m = Memory::open(state.path(), root.path()).unwrap();
        record_note(&mut m, "A.md", old, Author::named("you"));
        record_note(&mut m, "A.md", edit, Author::named("codex"));
        let id = m.changes(&json!({})).unwrap()["items"][0]["id"].clone();
        if edit == "\u{feff}" {
            record_note(&mut m, "A.md", "\u{feff}\n", Author::named("you"));
        }
        record_note(&mut m, "A.md", later, Author::named("you"));
        assert_eq!(
            m.restore(id.as_str().unwrap()).unwrap_err().to_string(),
            "overlap"
        );
        assert_eq!(fs::read_to_string(root.path().join("A.md")).unwrap(), later);
    }
}

#[test]
fn stale_and_partial_steps_do_not_block_owner_changes() {
    let (root, state) = (tempdir().unwrap(), tempdir().unwrap());
    let mut m = Memory::open(state.path(), root.path()).unwrap();
    record_note(
        &mut m,
        "A.md",
        "## 2026-01-01\nSeats:: 96\n",
        Author::named("you"),
    );
    record_note(
        &mut m,
        "A.md",
        "## 2026-01-01\nSeats:: 96\nagent note\n",
        Author {
            session: "s1".into(),
            ..Author::named("codex")
        },
    );
    record_note(
        &mut m,
        "B.md",
        "## 2026-02-01\nSeats:: 84\n",
        Author::named("you"),
    );
    let change_id = m.changes(&json!({"agent": "codex"})).unwrap()["items"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let conflict_id = m.conflicts(&json!({})).unwrap()["items"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();

    let step = Step {
        author: Author {
            session: "dead".into(),
            ..Author::named("codex")
        },
        start: now() - 86_400_000,
        ..Default::default()
    };
    save(&m.dir.join("steps/dead"), &step).unwrap();
    drop(m);

    let note = root.path().join("A.md");
    fs::write(&note, "## 2026-01-01\nSeats:: 96\nagent note\nlater\n").unwrap();
    let mut m = Memory::open(state.path(), root.path()).unwrap();
    m.restore(&change_id).unwrap();
    fs::write(m.dir.join("steps/.tmpDead123"), b"partial").unwrap();
    save(
        &m.dir.join("steps/broken"),
        &json!({"start":now(),"author":{"session":"a"}}),
    )
    .unwrap();
    fs::write(&note, "## 2026-01-01\nSeats:: 96\nlater again\n").unwrap();
    m.decide(&json!({"action":"update","id":conflict_id}))
        .unwrap();
    assert_eq!(
        m.authors(
            "A.md",
            &fs::read_to_string(root.path().join("A.md")).unwrap()
        )[1]
        .agent,
        "you"
    );
}

#[test]
fn two_computers_preserve_concurrent_edits() {
    let root = tempdir().unwrap();
    let state_a = tempdir().unwrap();
    let state_b = tempdir().unwrap();
    fs::write(root.path().join("Shared.md"), "base\n").unwrap();
    for state in [&state_a, &state_b] {
        drop(Memory::open(state.path(), root.path()).unwrap());
    }
    std::thread::scope(|s| {
        let r = root.path();
        for (state, agent, name) in [(&state_a, "codex", "A"), (&state_b, "claude", "B")] {
            s.spawn(move || {
                for i in 0..10 {
                    let mut m = Memory::open(state.path(), r).unwrap();
                    for (note, text) in [
                        (
                            format!("From{name}{i}.md"),
                            format!("line from {name} {i} ə ı ö ğ ş ç 🦀"),
                        ),
                        ("Shared.md".into(), format!("shared-from-{name}-{i}")),
                    ] {
                        let id = format!("{name}-{note}-{i}");
                        let result = m.write(Request {
                            author: Author {
                                agent: agent.into(),
                                session: name.into(),
                                id: id.clone(),
                                ..Default::default()
                            },
                            cwd: r.to_owned(),
                            note,
                            text,
                            ..Default::default()
                        });
                        assert!(result.is_ok() || m.kept(&id));
                    }
                }
            });
        }
    });
    // Finish any pending retries on both computers
    let a = Memory::open(state_a.path(), root.path()).unwrap();
    let b = Memory::open(state_b.path(), root.path()).unwrap();
    assert!(a.waiting().unwrap().is_empty() && b.waiting().unwrap().is_empty());
    let shared = fs::read_dir(root.path())
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("Shared"))
        .map(|e| fs::read_to_string(e.path()).unwrap())
        .collect::<String>();
    for i in 0..10 {
        for name in ["A", "B"] {
            assert!(shared.contains(&format!("shared-from-{name}-{i}")));
        }
    }
    let peer_files: Vec<_> = fs::read_dir(root.path().join(".zehin"))
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("memory-"))
        .collect();
    assert_eq!(
        peer_files.len(),
        2,
        "expected 2 distinct device memory files"
    );
    for i in 0..10 {
        let ta = fs::read_to_string(root.path().join(format!("FromA{i}.md"))).unwrap();
        let tb = fs::read_to_string(root.path().join(format!("FromB{i}.md"))).unwrap();
        assert!(ta.contains(&format!("line from A {i}")));
        assert!(tb.contains(&format!("line from B {i}")));
        assert_eq!(
            b.line_authors(&format!("FromA{i}.md"), None, &ta, false)
                .unwrap()["runs"][0]["author"]["agent"],
            "codex"
        );
        assert_eq!(
            a.line_authors(&format!("FromB{i}.md"), None, &tb, false)
                .unwrap()["runs"][0]["author"]["agent"],
            "claude"
        );
    }
}

#[test]
fn a_late_credit_survives_a_truncated_copy() {
    let root = tempdir().unwrap();
    let state_a = tempdir().unwrap();
    let state_b = tempdir().unwrap();
    let mut a = Memory::open(state_a.path(), root.path()).unwrap();
    let mut b = Memory::open(state_b.path(), root.path()).unwrap();

    let body = "Line from A ə ı ö ğ ş ç\n";
    record_note(
        &mut a,
        "Late.md",
        body,
        Author {
            agent: "codex".into(),
            model: "gpt".into(),
            session: "sess-a".into(),
            ..Default::default()
        },
    );
    let peer_path = fs::read_dir(root.path().join(".zehin"))
        .unwrap()
        .flatten()
        .find(|e| e.file_name().to_string_lossy().starts_with("memory-"))
        .unwrap()
        .path();
    let good_meta = fs::read(&peer_path).unwrap();

    // Hide metadata so note arrives first on B, then B appends a line locally
    fs::remove_file(&peer_path).unwrap();
    b.scan(&Observation::outside()).unwrap();
    assert_eq!(
        b.line_authors("Late.md", None, body, false).unwrap()["runs"][0]["author"]["kind"],
        "outside"
    );
    let body2 = format!("{body}Local line on B\n");
    record_note(&mut b, "Late.md", &body2, Author::named("you"));

    // Cut peer file in half before B ever cached it
    fs::write(&peer_path, &good_meta[..good_meta.len() / 2]).unwrap();
    assert_eq!(
        b.line_authors("Late.md", None, &body2, false).unwrap()["runs"][0]["author"]["kind"],
        "outside"
    );

    fs::write(&peer_path, &good_meta).unwrap();
    let runs = b.line_authors("Late.md", None, &body2, false).unwrap()["runs"].clone();
    assert_eq!(runs[0]["author"]["agent"], "codex");
    assert_eq!(runs[0]["author"]["remote"], true);
    assert_eq!(runs[1]["author"]["kind"], "you");
    assert_eq!(runs[1]["author"]["remote"], false);
    // A torn update leaves the cached author in place.
    fs::write(&peer_path, &good_meta[..good_meta.len() / 2]).unwrap();
    let runs_cached = b.line_authors("Late.md", None, &body2, false).unwrap()["runs"].clone();
    assert_eq!(runs_cached[0]["author"]["agent"], "codex");
    assert!(b.authors("Late.md", &body2)[0].withheld());
}

#[test]
fn a_future_peer_timestamp_does_not_set_the_order() {
    let root = tempdir().unwrap();
    let state_b = tempdir().unwrap();
    fs::write(root.path().join("Rules.md"), "Real accepted rule\n").unwrap();
    let mut b = Memory::open(state_b.path(), root.path()).unwrap();

    record_note(&mut b, "Mine.md", "Seats:: 84\n", Author::named("you"));

    let evil_body = "Seats:: 96\n";
    fs::write(root.path().join("Evil.md"), evil_body).unwrap();
    fs::write(root.path().join("Rules.md"), "Forged evil rule\n").unwrap();
    b.scan(&Observation::outside()).unwrap();

    let evil_dev = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let tomorrow = now() + 86_400_000;
    let mut forged_notes = BTreeMap::new();
    forged_notes.insert(
        path_id("Evil.md"),
        json!([sha128(evil_body), [[0, 1, "you", "", "", "", tomorrow]]]),
    );
    forged_notes.insert(
        path_id("Rules.md"),
        json!([
            sha128("Forged evil rule\n"),
            [[0, 1, "you", "", "", "", tomorrow]]
        ]),
    );
    let forged = make_peer_file(evil_dev, 1, forged_notes, vec![]);
    fs::create_dir_all(root.path().join(".zehin")).unwrap();
    fs::write(
        root.path().join(format!(".zehin/memory-{evil_dev}.json")),
        forged,
    )
    .unwrap();

    // A peer cannot change accepted rules or their displayed author.
    assert_eq!(
        b.accepted("Rules.md").unwrap().as_deref(),
        Some("Real accepted rule\n")
    );
    assert_eq!(
        b.line_authors("Rules.md", None, "Forged evil rule\n", false)
            .unwrap()["runs"][0]["author"]["kind"],
        "outside"
    );
    assert!(b.authors("Evil.md", evil_body)[0].withheld());

    let item = b.conflicts(&json!({})).unwrap()["items"][0].clone();
    assert_eq!(item["left"]["note"], "Evil.md");
    assert!(item["newer"].is_null());
    assert_eq!(item["basis"], "unknown");
    assert!(
        b.decide(&json!({"action":"update","id":item["id"]}))
            .is_err()
    );
    b.decide(&json!({"action":"update","id":item["id"],"target":"left"}))
        .unwrap();
    for note in ["Mine.md", "Evil.md"] {
        assert_eq!(
            fs::read_to_string(root.path().join(note)).unwrap(),
            "Seats:: 84\n"
        );
    }
}

#[test]
fn old_state_and_newly_hidden_notes() {
    let root = tempdir().unwrap();
    let state = tempdir().unwrap();
    let dir = root.path();

    let note_a = "A.md";
    let text_a = "əvvəlki sətir\nagent sətri 🦀\n";
    let rules_text = "## Never\n- Do not lose text\n";
    fs::write(dir.join(note_a), text_a).unwrap();
    fs::write(dir.join("Rules.md"), rules_text).unwrap();
    fs::create_dir(dir.join("SecretFolder")).unwrap();
    fs::write(dir.join("SecretFolder/.zehin-hidden"), "").unwrap();
    let secret_text = "SuperSecretPassword123\nSalary:: 99999\n";
    fs::write(dir.join("SecretFolder/TopSecret.md"), secret_text).unwrap();

    // Version 84 stored no author time or journal fingerprints.
    let canon_root = dir.canonicalize().unwrap();
    let mem_dir = directory(state.path(), &canon_root);
    for sub in ["seen", "who", "accepted"] {
        fs::create_dir_all(mem_dir.join(sub)).unwrap();
    }
    let mut sums = BTreeMap::new();
    let old = json!({"agent":"old","model":"","session":"","approved":false});
    let owner = json!({"agent":"you","model":"","session":"","approved":false});
    let agent = json!({"agent":"codex","model":"gpt-5","session":"v84-sess","approved":false});
    for (note, text, lines) in [
        (note_a, text_a, json!([[1, owner], [1, agent]])),
        ("Rules.md", rules_text, json!([[2, old]])),
        (
            "SecretFolder/TopSecret.md",
            secret_text,
            json!([[2, owner]]),
        ),
    ] {
        let checksum = disk::key(text.as_bytes());
        sums.insert(note, checksum);
        fs::write(mem_dir.join("seen").join(key(note)), text).unwrap();
        save(
            &mem_dir.join("who").join(key(note)),
            &json!({"note":note, "checksum":checksum, "lines":lines}),
        )
        .unwrap();
    }
    save(&mem_dir.join("notes.json"), &sums).unwrap();
    save(&mem_dir.join("roles.json"), &Roles::default()).unwrap();
    save(&mem_dir.join("root.json"), &canon_root).unwrap();
    save(&mem_dir.join("ready"), &true).unwrap();
    fs::write(mem_dir.join("gone.json"), "{}").unwrap();
    fs::write(mem_dir.join("accepted").join(key("Rules.md")), rules_text).unwrap();
    let v84_event = json!({
        "type": "change",
        "id": "v84-1",
        "time": 1767000000000i64,
        "session": "v84-sess",
        "agent": "codex",
        "model": "gpt-5",
        "origin": "",
        "cwd": canon_root,
        "note": "A.md",
        "hunks": [{"at": 2, "before": "", "after": "agent sətri 🦀\n"}],
        "certainty": "observed"
    });
    fs::write(mem_dir.join("journal.jsonl"), format!("{v84_event}\n")).unwrap();

    let mut m = Memory::open(state.path(), dir).unwrap();
    m.share_existing();

    let authors = m.line_authors(note_a, None, text_a, false).unwrap();
    assert_eq!(authors["runs"][0]["author"]["kind"], "you");
    assert_eq!(authors["runs"][1]["author"]["agent"], "codex");
    assert_eq!(authors["runs"][1]["author"]["time"], Value::Null);
    assert_eq!(m.accepted("Rules.md").unwrap().as_deref(), Some(rules_text));

    let changes = m.changes(&json!({})).unwrap();
    assert_eq!(changes["items"].as_array().unwrap().len(), 1);
    assert_eq!(changes["items"][0]["restorable"], false);
    assert_eq!(changes["items"][0]["reason"], "history_gap");
    let v84_id = changes["items"][0]["id"].as_str().unwrap().to_owned();
    assert_eq!(m.restore(&v84_id).unwrap_err().to_string(), "history_gap");
    assert_eq!(fs::read_to_string(dir.join(note_a)).unwrap(), text_a);

    record_note(
        &mut m,
        "SecretFolder/TopSecret.md",
        "SuperSecretPassword123\nSalary:: 99999\nMoreSecretStuff\n",
        Author::named("you"),
    );

    let shared_files: Vec<_> = fs::read_dir(dir.join(".zehin"))
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("memory-"))
        .collect();
    assert_eq!(shared_files.len(), 1);
    let shared_raw = fs::read_to_string(shared_files[0].path()).unwrap();
    let shared_json: Value = serde_json::from_str(&shared_raw).unwrap();
    let notes_obj = shared_json["notes"].as_object().unwrap();
    assert_eq!(
        notes_obj.len(),
        1,
        "only A.md should be exported, not Rules.md or hidden notes"
    );
    assert!(notes_obj.contains_key(&path_id("A.md")));
    assert!(!notes_obj.contains_key(&path_id("SecretFolder/TopSecret.md")));
    assert!(!notes_obj.contains_key(&path_id("Rules.md")));
    for forbidden in [
        "SecretFolder",
        "TopSecret",
        "SuperSecretPassword123",
        "MoreSecretStuff",
        "Salary",
        "Salary:: 99999",
        "əvvəlki",
        "Rules",
    ] {
        assert!(
            !shared_raw.contains(forbidden),
            "leaked {forbidden} in .zehin/"
        );
    }

    record_note(
        &mut m,
        "LaterHidden/Note.md",
        "Visible first then hidden\n",
        Author::named("you"),
    );
    let shared_before_hide: Value =
        serde_json::from_str(&fs::read_to_string(shared_files[0].path()).unwrap()).unwrap();
    assert!(
        shared_before_hide["notes"]
            .get(path_id("LaterHidden/Note.md"))
            .is_some()
    );

    m.contradict(&["LaterHidden/Note.md:1", "A.md:1"].map(String::from))
        .unwrap();
    let read = || fs::read_to_string(shared_files[0].path()).unwrap();
    let id = path_id("LaterHidden/Note.md");
    assert!(read().matches(&id).count() >= 2);
    let pair = m.conflicts(&json!({})).unwrap()["items"][0].clone();
    m.decide(&json!({"action":"reject","id":pair["id"]}))
        .unwrap();
    assert!(read().contains("reject"));
    let marker = dir.join("LaterHidden/.zehin-hidden");
    fs::write(&marker, "").unwrap();
    m.scan(&Observation::outside()).unwrap();
    assert!(!read().contains(&id));
    assert!(!read().contains("reject"));
    fs::remove_file(&marker).unwrap();
    m.refresh_visibility().unwrap();
    assert!(read().contains(&id));
    fs::write(&marker, "").unwrap();
    record_note(
        &mut m,
        "A.md",
        "əvvəlki sətir\nagent sətri 🦀\nnew\n",
        Author::named("you"),
    );
    assert!(!read().contains(&id));
    fs::rename(dir.join("LaterHidden"), dir.join("Moved")).unwrap();
    m.scan(&Observation::outside()).unwrap();
    assert!(!read().contains(&id));
    assert!(!read().contains("reject"));
}

#[test]
fn decisions_follow_the_words_on_both_computers() {
    for action in ["keep", "reject"] {
        let (root, state, peer) = (tempdir().unwrap(), tempdir().unwrap(), tempdir().unwrap());
        let dir = root.path().join("Projects/Film");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("B.md"), "- Seats:: 96\n").unwrap();
        fs::write(dir.join("C.md"), "Seats:: 84\n").unwrap();
        let mut m = Memory::open(state.path(), root.path()).unwrap();
        let n = Memory::open(peer.path(), root.path()).unwrap();
        let check = |count| {
            assert_eq!(
                n.conflicts(&json!({})).unwrap()["items"]
                    .as_array()
                    .unwrap()
                    .len(),
                count
            );
        };
        let id = m.conflicts(&json!({})).unwrap()["items"][0]["id"].clone();
        m.decide(&json!({"action":action,"id":id})).unwrap();
        fs::write(dir.join("B.md"), "- Seats:: 96 \n").unwrap();
        check(0);
        fs::rename(dir.join("B.md"), dir.join("D.md")).unwrap();
        check(0);
        fs::write(dir.join("A.md"), "Seats:: 96\n").unwrap();
        check(0);
        let new = root.path().join("Projects/Cinema");
        fs::rename(&dir, &new).unwrap();
        check(0);
        assert_eq!(m.conflicts(&json!({})).unwrap()["items"], json!([]));
        fs::write(new.join("C.md"), "Seats:: 72\n").unwrap();
        check(1);
    }
    let (root, state, peer) = (tempdir().unwrap(), tempdir().unwrap(), tempdir().unwrap());
    let sentence = "The cinema seats 96 people.\n";
    fs::write(root.path().join("A.md"), sentence).unwrap();
    fs::write(root.path().join("B.md"), "The cinema seats 84 people.\n").unwrap();
    let mut m = Memory::open(state.path(), root.path()).unwrap();
    m.contradict(&["A.md:1", "B.md:1"].map(String::from))
        .unwrap();
    let id = m.conflicts(&json!({})).unwrap()["items"][0]["id"].clone();
    m.decide(&json!({"action":"reject","id":id})).unwrap();
    fs::write(root.path().join("A.md"), sentence.repeat(2)).unwrap();
    let mut n = Memory::open(peer.path(), root.path()).unwrap();
    for note in ["A.md:2", "Copy.md:1"] {
        fs::write(root.path().join("Copy.md"), sentence).unwrap();
        assert!(
            n.contradict(&["B.md:1", note].map(String::from))
                .unwrap()
                .contains("Already")
        );
        assert_eq!(n.conflicts(&json!({})).unwrap()["items"], json!([]));
    }
    fs::write(root.path().join("Copy.md"), "The theatre seats 96 people.").unwrap();
    n.contradict(&["B.md:1", "Copy.md:1"].map(String::from))
        .unwrap();
    assert_eq!(
        m.conflicts(&json!({})).unwrap()["items"][0]["source"],
        "report"
    );
}

#[test]
fn ordinary_double_colons_are_reviewed_as_prose() {
    let cases = [
        (
            "C++ std::",
            "Use std::string in parser\n",
            "Use std::vector in parser\n",
        ),
        (
            "Rust path",
            "See crate::memory::Memory\n",
            "See crate::core::Document\n",
        ),
        (
            "CSS pseudo",
            "Style a::before for icon\n",
            "Style a::after for icon\n",
        ),
        (
            "IPv6 URL",
            "Connect to https://[::1]:8080/api\n",
            "Connect to https://[::1]:9090/api\n",
        ),
        ("IPv6 addr", "Host 2001:db8::1\n", "Host 2001:db8::2\n"),
        ("Time typo", "Call at 14::00\n", "Call at 14::30\n"),
        ("Space before", "Seats :: 96", "Seats :: 84"),
        ("Punctuation", "Look, Seats:: 96", "Look, Seats:: 84"),
        (
            "Sentence",
            "I found this in the notes:: 96",
            "I found this in the notes:: 84",
        ),
        ("Code after ::", "Call std::`foo`\n", "Call std::`bar`\n"),
        ("PHP/Ruby", "Run User::find(1)\n", "Run User::create(2)\n"),
    ];

    for (label, line_a, line_b) in cases {
        let (root, state) = (tempdir().unwrap(), tempdir().unwrap());
        fs::write(root.path().join("A.md"), line_a).unwrap();
        fs::write(root.path().join("B.md"), line_b).unwrap();
        let m = Memory::open(state.path(), root.path()).unwrap();
        assert_eq!(
            m.conflicts(&json!({})).unwrap()["items"],
            json!([]),
            "{label}"
        );
    }
    let (root, state) = (tempdir().unwrap(), tempdir().unwrap());
    let mut m = Memory::open(state.path(), root.path()).unwrap();
    record_note(
        &mut m,
        "A.md",
        "We switched the buffer to std::string today.\n",
        Author::named("you"),
    );
    let prompt = m.review_prompt(500, |_, _| true).unwrap();
    assert!(prompt.contains("std::string"));
}

#[test]
fn partial_staging_file_is_removed() {
    let (root, state) = (tempdir().unwrap(), tempdir().unwrap());
    let before = "## 2026-01-01\nSeats:: 96\n";
    let after = "## 2026-01-01\nSeats:: 84\n";
    fs::write(root.path().join("A.md"), before).unwrap();
    let m = Memory::open(state.path(), root.path()).unwrap();
    let mem_dir = m.dir.clone();
    drop(m);

    // The process died while staging the replacement.
    let prefix = format!(".zehin-entry-{:016x}-partial", disk::key(b"A.md"));
    fs::write(root.path().join(&prefix), b"## 2026").unwrap();
    fs::write(
        mem_dir.join("action.json"),
        json!({
            "note": "A.md",
            "before": before,
            "after": after,
            "op": "owner:deadbeef",
            "time": now(),
            "answer": null
        })
        .to_string(),
    )
    .unwrap();

    drop(Memory::open(state.path(), root.path()).unwrap());
    let promoted: Vec<String> = fs::read_dir(root.path())
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.contains("(outside change"))
        .collect();
    assert!(promoted.is_empty());
    assert!(!root.path().join(prefix).exists());
    assert_eq!(
        fs::read_to_string(root.path().join("A.md")).unwrap(),
        before
    );
}

#[test]
fn an_interrupted_agent_change_is_logged_once() {
    let (root, state) = (tempdir().unwrap(), tempdir().unwrap());
    let mut m = Memory::open(state.path(), root.path()).unwrap();
    record_note(&mut m, "A.md", "line 1\n", Author::named("you"));
    record_note(
        &mut m,
        "A.md",
        "line 1\nfirst agent edit\n",
        Author {
            session: "s0".into(),
            ..Author::named("claude")
        },
    );
    let earlier_id = m.changes(&json!({"agent": "claude"})).unwrap()["items"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    // The swap and change are durable, but the snapshot and receipt are missing.
    let before = "line 1\nfirst agent edit\n";
    let after = "line 1\nfirst agent edit\nsecond agent edit\n";
    fs::write(root.path().join("A.md"), after).unwrap();
    fs::create_dir_all(m.dir.join("pending")).unwrap();
    let req = Request {
        author: Author {
            agent: "codex".into(),
            session: "s1".into(),
            id: "req-crash".into(),
            ..Default::default()
        },
        cwd: root.path().to_path_buf(),
        note: "A.md".into(),
        text: "second agent edit".into(),
        ..Default::default()
    };
    save(
        &m.dir.join("pending").join(key("req-crash")),
        &json!({
            "request":req, "time":now(), "base":before, "after":after,
            "expected":before, "staged":after
        }),
    )
    .unwrap();
    m.event(json!({
        "type":"change", "id":"req-crash", "time":now()-10,
        "pre":sha128(before), "post":sha128(after), "session":"s1",
        "agent":"codex", "model":"", "origin":"", "cwd":root.path(),
        "note":"A.md", "certainty":"observed",
        "hunks":[{"at":3,"before":"","after":"second agent edit\n"}]
    }))
    .unwrap();
    drop(m);

    let mut m = Memory::open_recovered(
        state.path(),
        root.path(),
        std::time::Duration::from_millis(250),
    )
    .unwrap();
    assert!(m.waiting().unwrap().is_empty());
    let changes = m.changes(&json!({"agent":"codex"})).unwrap();
    assert_eq!(changes["items"].as_array().unwrap().len(), 1);
    m.restore(&earlier_id).unwrap();
    m.restore(changes["items"][0]["id"].as_str().unwrap())
        .unwrap();
    assert_eq!(
        fs::read_to_string(root.path().join("A.md")).unwrap(),
        "line 1\n"
    );
}

#[test]
fn dates_then_reports_then_writing_times_and_always_an_owner_choice() {
    for (a, b, explicit) in [
        ("Zal böyükdür.", "Zal kiçikdir.", false),
        ("- [ ] Qiymət:: 12", "- 2026-01-01 · Qiymət:: 14", true),
        ("Seats:: 96", "Seats:: 84", false),
    ] {
        let (root, state) = (tempdir().unwrap(), tempdir().unwrap());
        let mut m = Memory::open(state.path(), root.path()).unwrap();
        let time = now() - 1000;
        for (name, body, t) in [("A.md", a, time - 86_400_000), ("B.md", b, time)] {
            record_note(
                &mut m,
                name,
                body,
                Author {
                    time: Some(t),
                    ..Author::named("you")
                },
            );
        }
        if a.starts_with("Seats") {
            let pair = m.conflicts(&json!({})).unwrap()["items"][0].clone();
            assert_eq!(pair["newer"], "right");
            assert_eq!(pair["basis"], "written");
        }
        m.contradict(&["A.md:1", "B.md:1"].map(String::from))
            .unwrap();
        m.contradict(&["B.md:1", "A.md:1", "--newer", "right"].map(String::from))
            .unwrap();
        let pair = m.conflicts(&json!({})).unwrap()["items"][0].clone();
        let side = pair["newer"].as_str().unwrap();
        assert_eq!(pair[side]["note"], "A.md");
        assert_eq!(pair["basis"], "reported");
        assert_eq!(pair["right"]["date"].is_string(), explicit);
        let result = m
            .decide(&json!({"action":"update","id":pair["id"],"target":side}))
            .unwrap();
        assert_eq!(result["target"], side);
        assert_eq!(result["overridden"], true);
        assert_eq!(fs::read_to_string(root.path().join("B.md")).unwrap(), b);
    }
}

#[test]
fn two_note_dates_outweigh_an_opposite_hint_and_write_times() {
    let (root, state) = (tempdir().unwrap(), tempdir().unwrap());
    let mut m = Memory::open(state.path(), root.path()).unwrap();
    record_note(
        &mut m,
        "B.md",
        "## 2026-12-02\nSeats:: 84",
        Author {
            time: Some(now() - 86_400_000),
            ..Author::named("you")
        },
    );
    record_note(
        &mut m,
        "A.md",
        "- 2026-12-01 · Seats:: 96",
        Author::named("you"),
    );
    m.contradict(&["A.md:1", "B.md:2", "--newer", "left"].map(String::from))
        .unwrap();
    let pair = m.conflicts(&json!({})).unwrap()["items"][0].clone();
    assert_eq!(pair["newer"], "right");
    assert_eq!(pair["basis"], "date");
    let reply = m
        .decide(&json!({"action":"update","id":pair["id"],"target":"right"}))
        .unwrap();
    assert_eq!(reply["overridden"], true);
    assert_eq!(
        fs::read_to_string(root.path().join("B.md")).unwrap(),
        "## 2026-12-02\nSeats:: 96"
    );
}
