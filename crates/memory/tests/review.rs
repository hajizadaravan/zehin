// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use serde_json::json;
use std::fs;
use tempfile::tempdir;
use zehin_memory::*;
fn record(m: &mut Memory, text: &str, who: &str) {
    fs::write(m.root.join("A.md"), text).unwrap();
    m.record(
        "A.md",
        text,
        &Observation {
            author: Author {
                session: "s".into(),
                model: "m".into(),
                ..Author::named(who)
            },
            ..Observation::outside()
        },
    )
    .unwrap();
}

#[test]
fn undo_preserves_later_edits_and_refuses_overlap() {
    let (root, state) = (tempdir().unwrap(), tempdir().unwrap());
    let mut m = Memory::open(state.path(), root.path()).unwrap();
    record(&mut m, "\u{feff}a  \r\nköhnə\r\nz", "you");
    record(
        &mut m,
        "\u{feff}a  \r\nə ı ö ğ ş ç 😃 e\u{301}\r\nz",
        "codex",
    );
    let after = "\u{feff}baş\r\na  \r\nə ı ö ğ ş ç 😃 e\u{301}\r\nz\nson";
    record(&mut m, after, "you");
    let list = m
        .changes(&json!({"session":"s","agent":"codex","note":"A.md","model":"m"}))
        .unwrap();
    let id = list["items"][0]["id"].as_str().unwrap();
    let result = m.restore(id).unwrap();
    let read = || fs::read_to_string(root.path().join("A.md")).unwrap();
    assert_eq!(read(), "\u{feff}baş\r\na  \r\nköhnə\r\nz\nson");
    m.restore(result["change"].as_str().unwrap()).unwrap();
    assert_eq!(read(), after);
    assert!(m.restore(id).is_err());
    assert_eq!(read(), after);
}

#[test]
fn a_change_that_was_put_back_says_so_even_when_filtered() {
    let (root, state) = (tempdir().unwrap(), tempdir().unwrap());
    let mut m = Memory::open(state.path(), root.path()).unwrap();
    record(&mut m, "a\n", "you");
    record(&mut m, "a\nb\n", "codex");
    let codex = json!({"agent":"codex"});
    let id = m.changes(&codex).unwrap()["items"][0]["id"].clone();
    let first = m.restore(id.as_str().unwrap()).unwrap()["change"].clone();
    let item = &m.changes(&codex).unwrap()["items"][0];
    assert_eq!(
        (&item["restorable"], &item["reason"]),
        (&json!(false), &json!("put_back"))
    );
    let second = m.restore(first.as_str().unwrap()).unwrap()["change"].clone();
    let list = m.changes(&json!({})).unwrap();
    let reasons: Vec<_> = (0..3).map(|i| list["items"][i]["reason"].clone()).collect();
    assert_eq!(reasons, [json!(null), json!("put_back"), json!("returned")]);
    m.restore(second.as_str().unwrap()).unwrap();
    assert_eq!(fs::read_to_string(root.path().join("A.md")).unwrap(), "a\n");
    assert_eq!(m.changes(&codex).unwrap()["items"][0]["reason"], "put_back");
}

#[test]
fn a_new_note_can_be_about_an_earlier_day() {
    let (root, state) = (tempdir().unwrap(), tempdir().unwrap());
    let mut m = Memory::open(state.path(), root.path()).unwrap();
    record(&mut m, "- 2026-12-28 · Seats:: 84\n", "codex");
    fs::write(root.path().join("B.md"), "## 2026-12-01\nSeats:: 96\r\n").unwrap();
    let pairs = m.conflicts(&json!({})).unwrap();
    let pair = &pairs["items"][0];
    assert_eq!(pair[pair["newer"].as_str().unwrap()]["date"], "2026-12-28");
    let update = m
        .decide(&json!({"id":pair["id"],"action":"update"}))
        .unwrap();
    assert_eq!(
        fs::read_to_string(root.path().join("B.md")).unwrap(),
        "## 2026-12-01\nSeats:: 84\r\n"
    );
    m.restore(update["change"].as_str().unwrap()).unwrap();
    let d = m.decide(&json!({"id":pair["id"],"action":"keep"})).unwrap();
    let count = |m: &Memory| {
        m.conflicts(&json!({})).unwrap()["items"]
            .as_array()
            .unwrap()
            .len()
    };
    assert_eq!(count(&m), 0);
    m.decide(&json!({"action":"reopen","id":d["id"]})).unwrap();
    assert_eq!(count(&m), 1);
    m.decide(&json!({"id":pair["id"],"action":"reject"}))
        .unwrap();
    drop(m);
    let mut m = Memory::open(state.path(), root.path()).unwrap();
    assert_eq!(count(&m), 0);
    record(&mut m, "Seats:: 72", "you");
    assert_eq!(count(&m), 1);
    record(&mut m, "Seats:: 96", "you");
    assert_eq!(count(&m), 0);
}

#[test]
fn claims_arrive_in_either_order_without_trust() {
    for first in [false, true] {
        let (root, a, b) = (tempdir().unwrap(), tempdir().unwrap(), tempdir().unwrap());
        let dir = root.path();
        let mut x = Memory::open(a.path(), dir).unwrap();
        let mut y = Memory::open(b.path(), dir).unwrap();
        let body = "Şəxsi ı ö ğ ş ç 🦀\n";
        fs::write(dir.join("A.md"), body).unwrap();
        x.record(
            "A.md",
            body,
            &Observation {
                author: Author {
                    agent: "codex".into(),
                    model: "Test".into(),
                    origin: "you".into(),
                    ..Default::default()
                },
                ..Observation::outside()
            },
        )
        .unwrap();
        let file = fs::read_dir(dir.join(".zehin"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let good = fs::read(&file).unwrap();
        assert!(!String::from_utf8_lossy(&good).contains("Şəxsi"));
        if first {
            fs::write(dir.join("A.md"), "temporary\n").unwrap();
            assert_ne!(
                y.line_authors("A.md", None, "temporary\n", false).unwrap()["runs"][0]["author"]["kind"],
                "through"
            );
            fs::write(dir.join("A.md"), body).unwrap();
        } else {
            fs::write(&file, "{").unwrap();
        }
        y.scan(&Observation::outside()).unwrap();
        if !first {
            assert_eq!(
                y.line_authors("A.md", None, body, false).unwrap()["runs"][0]["author"]["kind"],
                "outside"
            );
            fs::write(&file, &good).unwrap();
        }
        let shown = |m: &Memory, s: &str| {
            m.line_authors("A.md", None, s, false).unwrap()["runs"][0]["author"].clone()
        };
        assert_eq!(shown(&y, body)["kind"], "through");
        assert!(y.authors("A.md", body)[0].withheld());
        for bad in [r#"{"v":22}"#, "{"] {
            fs::write(&file, bad).unwrap();
            assert_eq!(shown(&y, body)["kind"], "through");
        }
        fs::write(&file, &good).unwrap();
        let later = format!("{body}Second line\n");
        record(&mut y, &later, "you");
        assert_eq!(shown(&y, &later)["kind"], "through");
        assert_eq!(fs::read(&file).unwrap(), good);
        assert_eq!(
            x.line_authors("A.md", None, &later, false).unwrap()["runs"][1]["author"]["kind"],
            "you"
        );
    }
}
#[test]
fn rejection_survives_index_rebuild_and_other_computer() {
    use zehin_core::search::Index;
    let (dir, a, b) = (tempdir().unwrap(), tempdir().unwrap(), tempdir().unwrap());
    let path = dir.path();
    fs::write(path.join("A.md"), "Xəbər. Zal 🦀 e\u{301} 96 yer.\n").unwrap();
    fs::write(path.join("B.md"), "Zal 🦀 e\u{301} 84 yer.\n").unwrap();
    let args = ["A.md:1", "96", "B.md:1", "84"].map(String::from);
    let mut m = Memory::open(a.path(), path).unwrap();
    m.contradict(&args).unwrap();
    let q = json!({});
    let item = m.conflicts(&q).unwrap()["items"][0].clone();
    assert_eq!(item["left"]["parts"], json!([[17, 19]]));
    let mut peer = Memory::open(b.path(), path).unwrap();
    assert_eq!(peer.conflicts(&q).unwrap()["items"][0]["id"], item["id"]);
    peer.decide(&json!({"id":item["id"],"action":"reject"}))
        .unwrap();
    drop(peer);
    drop(m);
    let rebuild = || Index::for_agents(path, a.path()).refresh(|| false).unwrap();
    rebuild();
    for entry in fs::read_dir(a.path()).unwrap().flatten() {
        if entry.file_name().to_string_lossy().starts_with("search-") {
            fs::remove_dir_all(entry.path()).unwrap()
        }
    }
    rebuild();
    let mut m = Memory::open(a.path(), path).unwrap();
    m.contradict(&args).unwrap();
    assert_eq!(m.conflicts(&q).unwrap()["items"], json!([]));
    assert_eq!(m.decisions(&q).unwrap()["items"][0]["remote"], true);
    fs::write(path.join("B.md"), "Zal 72 yer.\n").unwrap();
    m.contradict(&["A.md:1", "96", "B.md:1", "72"].map(String::from))
        .unwrap();
    assert_eq!(
        m.conflicts(&q).unwrap()["items"].as_array().unwrap().len(),
        1
    );
    fs::remove_file(path.join("B.md")).unwrap();
    assert_eq!(m.conflicts(&q).unwrap()["items"], json!([]));
}
#[test]
fn review_only_prompts_for_visible_new_owner_words() {
    let (dir, state) = (tempdir().unwrap(), tempdir().unwrap());
    let mut m = Memory::open(state.path(), dir.path()).unwrap();
    record(&mut m, "# Start\nA sentence.\nkey:: 12\n", "you");
    let ask = |n| m.review_prompt(n, |_, _| true).unwrap();
    assert!(ask(10).is_empty());
    let text = ask(500);
    assert!(text.contains("A.md:2 A sentence.") && !text.contains("key::"));
    assert!(ask(500).is_empty());
    m.review(0).unwrap();
    record(&mut m, "Other words.", "you");
    assert!(m.contradict(&[]).is_err());
    m.review(1).unwrap();
    assert!(m.review_prompt(500, |_, _| true).unwrap().is_empty());
}

#[test]
fn undo_after_typing_below_an_unterminated_line_and_paging() {
    let (root, state) = (tempdir().unwrap(), tempdir().unwrap());
    let mut m = Memory::open(state.path(), root.path()).unwrap();
    record(&mut m, "before", "you");
    record(&mut m, "after", "codex");
    record(&mut m, "after\r\nlater", "you");
    let id = m.changes(&json!({})).unwrap()["items"][0]["id"].clone();
    m.restore(id.as_str().unwrap()).unwrap();
    assert_eq!(
        fs::read_to_string(root.path().join("A.md")).unwrap(),
        "before\r\nlater"
    );
    let first = m.changes(&json!({"limit":1})).unwrap();
    let second = m.changes(&json!({"cursor":first["next"]})).unwrap();
    assert_eq!(second["items"][0]["id"], id);
}
#[test]
fn key_decisions_are_scoped_and_survive_new_copies() {
    let (root, state) = (tempdir().unwrap(), tempdir().unwrap());
    let put = |name: &str, text: &str| {
        let path = root.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap()
    };
    put("Projects/Test/A.md", "---\nPrice:: 10\n---\nPrice:: 20\n");
    put(
        "Projects/Test/Sub/B.md",
        "Price:: 30\n~~~\nPrice:: 50\n~~~\n",
    );
    put("Projects/Other/A.md", "Price:: 60\n");
    put("Projects/Test/Hidden/.zehin-hidden", "");
    put("Projects/Test/Hidden/Secret.md", "Price:: secret\n");
    let mut m = Memory::open(state.path(), root.path()).unwrap();
    let list = m.conflicts(&json!({})).unwrap();
    assert_eq!(list["items"].as_array().unwrap().len(), 1);
    m.decide(&json!({"id":list["items"][0]["id"],"action":"keep"}))
        .unwrap();
    put("Projects/Test/Copy.md", "PRICE:: 20\n");
    assert_eq!(m.conflicts(&json!({})).unwrap()["items"], json!([]));
    put("Projects/Test/Copy.md", "Price:: 70\n");
    assert_eq!(
        m.conflicts(&json!({})).unwrap()["items"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn peer_display_never_changes_local_authority_or_accepted_rules() {
    let (root, x, y) = (tempdir().unwrap(), tempdir().unwrap(), tempdir().unwrap());
    fs::write(root.path().join("Rules.md"), "Approved\n").unwrap();
    let mut a = Memory::open(x.path(), root.path()).unwrap();
    let mut b = Memory::open(y.path(), root.path()).unwrap();
    let save = |m: &mut Memory, n: &str, s: &str| {
        fs::write(root.path().join(n), s).unwrap();
        m.record(
            n,
            s,
            &Observation {
                author: Author {
                    approved: true,
                    ..Author::named("you")
                },
                ..Observation::outside()
            },
        )
        .unwrap();
    };
    save(&mut a, "Rules.md", "Unreviewed\n");
    save(&mut a, "A.md", "Untrusted written words\n");
    fs::create_dir(root.path().join("Secret")).unwrap();
    fs::write(root.path().join("Secret/.zehin-hidden"), "").unwrap();
    save(&mut a, "Secret/Password.md", "Secret line\n");
    let path = fs::read_dir(root.path().join(".zehin"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let exported = fs::read_to_string(&path).unwrap();
    let payload: serde_json::Value = serde_json::from_str(&exported).unwrap();
    assert_eq!(payload["notes"].as_object().unwrap().len(), 1);
    for word in ["Untrusted", "Unreviewed", "Secret", "Password", "approved"] {
        assert!(!exported.contains(word))
    }
    b.scan(&Observation::outside()).unwrap();
    assert_eq!(
        b.line_authors("A.md", None, "Untrusted written words\n", false)
            .unwrap()["runs"][0]["author"]["kind"],
        "you"
    );
    let writer = &b.authors("A.md", "Untrusted written words\n")[0];
    assert!(writer.withheld() && !writer.approved);
    assert_eq!(b.accepted("Rules.md").unwrap().unwrap(), "Approved\n");
}
#[test]
fn multiple_ranges_restore_together_or_none_do() {
    let (root, state) = (tempdir().unwrap(), tempdir().unwrap());
    let mut m = Memory::open(state.path(), root.path()).unwrap();
    record(&mut m, "a\nb\nc\nd\n", "you");
    record(&mut m, "a\nc\ne\n", "codex");
    let id = m.changes(&json!({})).unwrap()["items"][0]["id"].clone();
    let later = "a\nc\nowner\n";
    fs::write(root.path().join("A.md"), later).unwrap();
    assert_eq!(
        m.restore(id.as_str().unwrap()).unwrap_err().to_string(),
        "overlap"
    );
    assert_eq!(fs::read_to_string(root.path().join("A.md")).unwrap(), later);
    record(&mut m, "a\nc\ne\nmore\n", "you");
    m.restore(id.as_str().unwrap()).unwrap();
    assert_eq!(
        fs::read_to_string(root.path().join("A.md")).unwrap(),
        "a\nb\nc\nd\nmore\n"
    );
}

#[test]
fn saved_lines_without_timestamps_stay_saved_while_typing() {
    let (root, state) = (tempdir().unwrap(), tempdir().unwrap());
    let mut m = Memory::open(state.path(), root.path()).unwrap();
    record(&mut m, "əvvəl", "you");
    let file = fs::read_dir(m.dir.join("who"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let mut old: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    old["lines"][0][1].as_object_mut().unwrap().remove("time");
    fs::write(file, old.to_string()).unwrap();
    let result = m
        .line_authors("A.md", Some("əvvəl"), "əvvəl\nindi", true)
        .unwrap();
    assert_eq!(result["runs"][0]["author"]["unsaved"], false);
    assert_eq!(result["runs"][1]["author"]["unsaved"], true);
}
