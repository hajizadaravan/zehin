// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Only the snapshot borrows a note. All other work uses owned bytes.
use super::*;
use serde_json::{Value, json};
use zehin_memory::{Memory, active, directory, invalid};

pub struct ZMemoryText {
    text: String,
    dirty: bool,
    uncertain: bool,
}

#[unsafe(no_mangle)]
pub extern "C" fn z_note_memory_text(n: &ZNote) -> Box<ZMemoryText> {
    Box::new(ZMemoryText {
        text: String::from_utf8(n.inner.document().to_bytes()).expect("a UTF-8 document"),
        dirty: n.inner.is_dirty(),
        uncertain: n.inner.read_only() || n.inner.recovered(),
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn z_memory_text_close(_: Option<Box<ZMemoryText>>) {}

fn input_text(s: &ZText) -> io::Result<&str> {
    if s.len == 0 {
        return Ok("");
    }
    if s.ptr.is_null() || s.len > isize::MAX as usize {
        return Err(invalid("invalid"));
    }
    // Inputs are borrowed for the duration of this call.
    str::from_utf8(unsafe { slice::from_raw_parts(s.ptr, s.len) }).map_err(|_| invalid("invalid"))
}
fn call(root: ZText, state: ZText, run: impl FnOnce(&mut Memory) -> io::Result<Value>) -> ZAnswer {
    let ask = || {
        let state = Path::new(input_text(&state)?);
        let root = Path::new(input_text(&root)?).canonicalize()?;
        if active(state).and_then(|p| p.canonicalize()).ok().as_ref() != Some(&root)
            || !directory(state, &root).join("ready").is_file()
        {
            return Err(invalid("disabled"));
        }
        let mut memory =
            Memory::open_recovered(state, &root, std::time::Duration::from_millis(250))?;
        memory.share_existing();
        run(&mut memory)
    };
    let result = ask();
    let ok = result.is_ok();
    let value = result.unwrap_or_else(|error| {
        let message = error.to_string();
        ERROR.with_borrow_mut(|s| s.clone_from(&message));
        let code = match message.as_str() {
            "overlap" | "stale" | "missing" | "ambiguous" | "damaged" | "disabled" | "busy"
            | "changed" | "history_gap" | "invalid" | "rule" | "displaced" => &message,
            _ => match error.kind() {
                io::ErrorKind::NotFound => "missing",
                io::ErrorKind::WouldBlock => "busy",
                io::ErrorKind::InvalidData | io::ErrorKind::InvalidInput => "invalid",
                _ => "io",
            },
        };
        json!({"code":code,"message":message})
    });
    ANSWER.with_borrow_mut(|s| {
        *s = value.to_string();
        ZAnswer {
            text: ZText::new(s),
            ok,
        }
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn z_memory_authors(
    root: ZText,
    state: ZText,
    note: ZText,
    base: Option<&ZMemoryText>,
    current: Option<&ZMemoryText>,
) -> ZAnswer {
    call(root, state, |m| {
        let name = input_text(&note)?;
        if let Some(c) = current {
            let old = base
                .filter(|b| !b.dirty && !b.uncertain && !c.uncertain)
                .map(|b| b.text.as_str());
            m.line_authors(name, old, &c.text, c.dirty)
        } else {
            m.line_authors(name, None, &fs::read_to_string(m.path(name)?)?, false)
        }
    })
}
fn query(input: ZText) -> io::Result<Value> {
    if input.len == 0 {
        return Ok(json!({}));
    }
    let v: Value = serde_json::from_str(input_text(&input)?).map_err(|_| invalid("invalid"))?;
    if !v.is_object() {
        return Err(invalid("invalid"));
    }
    Ok(v)
}
#[unsafe(no_mangle)]
pub extern "C" fn z_memory_changes(root: ZText, state: ZText, q: ZText) -> ZAnswer {
    call(root, state, |m| m.changes(&query(q)?))
}
#[unsafe(no_mangle)]
pub extern "C" fn z_memory_restore(root: ZText, state: ZText, id: ZText) -> ZAnswer {
    call(root, state, |m| m.restore(input_text(&id)?))
}
#[unsafe(no_mangle)]
pub extern "C" fn z_memory_conflicts(root: ZText, state: ZText, q: ZText) -> ZAnswer {
    call(root, state, |m| m.conflicts(&query(q)?))
}
#[unsafe(no_mangle)]
pub extern "C" fn z_memory_decisions(root: ZText, state: ZText, q: ZText) -> ZAnswer {
    call(root, state, |m| m.decisions(&query(q)?))
}
#[unsafe(no_mangle)]
pub extern "C" fn z_memory_decide(root: ZText, state: ZText, choice: ZText) -> ZAnswer {
    call(root, state, |m| m.decide(&query(choice)?))
}
#[unsafe(no_mangle)]
pub extern "C" fn z_memory_review(root: ZText, state: ZText, mode: i32) -> ZAnswer {
    call(root, state, |m| m.review(mode))
}

#[cfg(test)]
#[test]
fn a_dirty_buffer_and_its_clean_base_are_owned_by_the_worker() {
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let path = root.path().join("A.md");
    let initial = "\u{feff}ə ı ö ğ ş ç 😃 e\u{301}\r\nSeats:: 96\r\n";
    fs::write(&path, initial).unwrap();
    fs::write(root.path().join("B.md"), "Seats:: 84\n").unwrap();
    drop(Memory::open(state.path(), root.path()).unwrap());
    zehin_memory::save(&state.path().join("memory/active.json"), &root.path()).unwrap();
    let t = |p: &std::path::Path| ZText::new(p.to_str().unwrap());
    let mut note = z_note_open(t(&path), t(state.path())).unwrap();
    z_note_prepare_for_editing(&mut note);
    let base = z_note_memory_text(&note);
    let p = ZPos { line: 1, col: 9 };
    z_note_replace(&mut note, p, p, ZText::new("x"));
    let current = z_note_memory_text(&note);
    let load = |a: ZAnswer| {
        assert!(a.ok, "{}", a.text.text());
        serde_json::from_str::<Value>(a.text.text()).unwrap()
    };
    let (r, s) = (t(root.path()), t(state.path()));
    let answer = load(z_memory_authors(
        r,
        s,
        ZText::new("A.md"),
        Some(&base),
        Some(&current),
    ));
    assert_eq!(answer["runs"][0]["author"]["fromBefore"], true);
    assert_eq!(answer["runs"][1]["author"]["kind"], "you");
    assert_eq!(answer["runs"][1]["author"]["unsaved"], true);
    assert_eq!(answer["lines"], 3);
    assert_eq!(fs::read_to_string(&path).unwrap(), initial);
    let q = ZText::new("{}");
    let items = load(z_memory_conflicts(r, s, q));
    assert_eq!(items["items"][0]["left"]["parts"], json!([[8, 10]]));
    let choice = json!({"action":"reject","id":items["items"][0]["id"]}).to_string();
    load(z_memory_decide(r, s, ZText::new(&choice)));
    assert_eq!(
        load(z_memory_decisions(r, s, q))["items"][0]["action"],
        "reject"
    );
    assert_eq!(load(z_memory_changes(r, s, q))["items"], json!([]));
    assert!(!z_memory_restore(r, s, ZText::new("bad")).ok);
    assert_eq!(load(z_memory_review(r, s, 0))["enabled"], false);
    z_memory_text_close(Some(current));
    z_memory_text_close(Some(base));
    z_note_close(Some(note));
}

#[cfg(test)]
#[test]
fn owner_actions_finish_a_pending_agent_write_without_the_cli() {
    use zehin_memory::{Author, Request, key, now, save};
    for restore in [true, false] {
        let root = tempfile::tempdir().unwrap();
        let state = tempfile::tempdir().unwrap();
        let path = root.path().join("A.md");
        let base = "Seats:: 96\n";
        fs::write(&path, base).unwrap();
        fs::write(root.path().join("B.md"), "Seats:: 84\n").unwrap();
        let mut m = Memory::open(state.path(), root.path()).unwrap();
        save(&state.path().join("memory/active.json"), &root.path()).unwrap();
        let first = "Seats:: 96\nagent\n";
        let request = |id: &str| Request {
            author: Author {
                id: id.into(),
                ..Author::named("codex")
            },
            note: "A.md".into(),
            text: id.into(),
            ..Default::default()
        };
        m.write(request("agent")).unwrap();
        let change = m.changes(&json!({})).unwrap()["items"][0]["id"].clone();
        let pair = m.conflicts(&json!({})).unwrap()["items"][0]["id"].clone();
        let after = format!("{first}later\n");
        let pending = m.dir.join("pending").join(key("later"));
        save(
            &pending,
            &json!({
                "request":request("later"),"time":now(),"base":first,
                "after":after,"expected":first,"staged":after
            }),
        )
        .unwrap();
        drop(m);
        let r = ZText::new(root.path().to_str().unwrap());
        let s = ZText::new(state.path().to_str().unwrap());
        let (answer, expected) = if restore {
            (
                z_memory_restore(r, s, ZText::new(change.as_str().unwrap())),
                "Seats:: 96\nlater\n",
            )
        } else {
            let choice = json!({"action":"update","id":pair,"target":"left"}).to_string();
            (
                z_memory_decide(r, s, ZText::new(&choice)),
                "Seats:: 84\nagent\nlater\n",
            )
        };
        assert!(answer.ok, "{}", answer.text.text());
        assert!(!pending.exists());
        assert_eq!(fs::read_to_string(path).unwrap(), expected);
    }
}

#[cfg(test)]
#[test]
fn hiding_in_the_window_republishes_without_another_edit() {
    use std::{env, process::Command, time::Duration};
    use zehin_memory::{Author, Request};

    // Give the window its own active folder without changing other tests.
    if env::var_os("ZEHIN_TEST_HIDE").is_none() {
        let state = tempfile::tempdir().unwrap();
        let status = Command::new(env::current_exe().unwrap())
            .args([
                "--exact",
                "memory::hiding_in_the_window_republishes_without_another_edit",
            ])
            .env("ZEHIN_TEST_HIDE", "1")
            .env("ZEHIN_STATE", state.path())
            .env_remove("ZEHIN_FOLDER")
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }
    let state = zehin_memory::state().unwrap();
    let root = tempfile::tempdir().unwrap();
    let mut m = Memory::open(&state, root.path()).unwrap();
    zehin_memory::save(&state.join("memory/active.json"), &root.path()).unwrap();
    m.write(Request {
        author: Author {
            id: "hide".into(),
            ..Author::named("codex")
        },
        note: "Private/A.md".into(),
        text: "A line".into(),
        ..Default::default()
    })
    .unwrap();
    drop(m);
    let file = fs::read_dir(root.path().join(".zehin"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let shared = || fs::read_to_string(&file).unwrap().contains("codex");
    assert!(shared());
    let mut vault = z_vault_open(ZText::new(root.path().to_str().unwrap())).unwrap();
    assert!(z_vault_hide(&mut vault, ZText::new("Private"), true));
    for _ in 0..200 {
        if !shared() {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("The shared file still contains the hidden credit");
}
