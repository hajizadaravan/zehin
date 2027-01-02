// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use serde_json::json;
use std::{
    env, fs,
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};
use tempfile::tempdir;
use zehin_memory::*;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
    fn range(&mut self, n: u64) -> u64 {
        if n == 0 { 0 } else { self.next() % n }
    }
}

fn record_note(m: &mut Memory, note: &str, text: &str, who: &str, session: &str) {
    fs::write(m.root.join(note), text).unwrap();
    m.record(
        note,
        text,
        &Observation {
            author: Author {
                session: session.into(),
                model: "test".into(),
                ..Author::named(who)
            },
            ..Observation::outside()
        },
    )
    .unwrap();
}

fn has_leftover_entry(dir: &Path) -> Vec<String> {
    fs::read_dir(dir)
        .unwrap()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with(".zehin-entry-") || name.contains("(outside change") {
                Some(name)
            } else {
                None
            }
        })
        .collect()
}

fn request(root: &Path, arg: &str) -> Request {
    Request {
        author: Author {
            agent: "codex".into(),
            model: "m".into(),
            session: "s-write".into(),
            id: arg.into(),
            ..Default::default()
        },
        cwd: root.to_path_buf(),
        note: "A.md".into(),
        text: "- 2027-01-02 · new agent line 🦀".into(),
        ..Default::default()
    }
}
fn run_child(mode: &str, state: &Path, root: &Path, arg: &str) {
    let mut m = Memory::open(state, root).unwrap();
    // Signal parent that Memory::open finished and the target write is starting now.
    let mut stdout = std::io::stdout().lock();
    stdout.write_all(b"\x01").unwrap();
    stdout.flush().unwrap();
    match mode {
        "restore" => {
            m.restore(arg).unwrap();
        }
        "update" => {
            m.decide(&json!({"action": "update", "id": arg})).unwrap();
        }
        "agent_write" => {
            let req = request(root, arg);
            m.write(req).unwrap();
        }
        other => panic!("unknown mode {other}"),
    }
}

#[test]
fn random_sigkill_during_restore_update_and_agent_write() {
    if let Ok(mode) = env::var("ZEHIN_KILL_MODE") {
        let state = env::var("ZEHIN_KILL_STATE").unwrap();
        let root = env::var("ZEHIN_KILL_ROOT").unwrap();
        let arg = env::var("ZEHIN_KILL_ARG").unwrap();
        run_child(&mode, Path::new(&state), Path::new(&root), &arg);
        return;
    }

    let exe = env::current_exe().unwrap();
    let mut rng = Rng(0x2027_0102_cafe_babe);

    let runs = if env::var_os("ZEHIN_STRESS").is_some() {
        100usize
    } else {
        5
    };
    for mode in ["restore", "update", "agent_write"] {
        let mut killed_mid = 0usize;
        let mut finished_done = 0usize;
        let mut stayed_before = 0usize;

        // Calibrate rough duration of one unkilled run.
        let mut max_us = 2500u64;

        for iter in 0..runs * 10 {
            if killed_mid == runs {
                break;
            }
            let root = tempdir().unwrap();
            let state = tempdir().unwrap();
            let (arg, before_text, after_text, extra_b) = match mode {
                "restore" => {
                    let mut m = Memory::open(state.path(), root.path()).unwrap();
                    record_note(
                        &mut m,
                        "A.md",
                        "alpha\nold line ə ı ö ğ ş ç\nomega\n",
                        "you",
                        "s0",
                    );
                    record_note(
                        &mut m,
                        "A.md",
                        "alpha\nagent edit 🦀\nomega\n",
                        "codex",
                        "s1",
                    );
                    let id = m.changes(&json!({"agent": "codex"})).unwrap()["items"][0]["id"]
                        .as_str()
                        .unwrap()
                        .to_owned();
                    let cur = "alpha\nagent edit 🦀\nomega\nowner tail\n";
                    record_note(&mut m, "A.md", cur, "you", "s2");
                    (
                        id,
                        cur.to_owned(),
                        "alpha\nold line ə ı ö ğ ş ç\nomega\nowner tail\n".to_owned(),
                        None,
                    )
                }
                "update" => {
                    let old_a = "## 2026-01-01\nSeats:: 96\r\n";
                    let new_a = "## 2026-01-01\nSeats:: 84\r\n";
                    let b_txt = "## 2026-02-01\nSeats:: 84\n";
                    fs::write(root.path().join("A.md"), old_a).unwrap();
                    fs::write(root.path().join("B.md"), b_txt).unwrap();
                    let m = Memory::open(state.path(), root.path()).unwrap();
                    let id = m.conflicts(&json!({})).unwrap()["items"][0]["id"]
                        .as_str()
                        .unwrap()
                        .to_owned();
                    (
                        id,
                        old_a.to_owned(),
                        new_a.to_owned(),
                        Some(b_txt.to_owned()),
                    )
                }
                "agent_write" => {
                    let old_a = "# Notes\r\n- existing line ə ı ö ğ ş ç\r\n";
                    let new_a = "# Notes\r\n- existing line ə ı ö ğ ş ç\r\n- 2027-01-02 · new agent line 🦀\r\n";
                    fs::write(root.path().join("A.md"), old_a).unwrap();
                    drop(Memory::open(state.path(), root.path()).unwrap());
                    (
                        format!("req-{iter}"),
                        old_a.to_owned(),
                        new_a.to_owned(),
                        None,
                    )
                }
                _ => unreachable!(),
            };

            let mut child = Command::new(&exe)
                .args([
                    "--exact",
                    "--nocapture",
                    "random_sigkill_during_restore_update_and_agent_write",
                ])
                .env("ZEHIN_KILL_MODE", mode)
                .env("ZEHIN_KILL_STATE", state.path())
                .env("ZEHIN_KILL_ROOT", root.path())
                .env("ZEHIN_KILL_ARG", &arg)
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .unwrap();

            let mut ready = Vec::new();
            let mut out = BufReader::new(child.stdout.take().unwrap());
            out.read_until(1, &mut ready).unwrap();
            assert_eq!(ready.last(), Some(&1));
            let t0 = Instant::now();
            let mut killed = false;
            if iter > 0 {
                std::thread::sleep(Duration::from_micros(if iter % 3 == 0 {
                    0
                } else {
                    rng.range(max_us)
                }));
                if child.try_wait().unwrap().is_none() {
                    child.kill().unwrap();
                    killed = true;
                }
            }
            let status = child.wait().unwrap();
            assert!(status.success() || killed);
            killed_mid += usize::from(!status.success());
            let elapsed_us = t0.elapsed().as_micros() as u64;
            if iter == 0 && status.success() {
                max_us = (elapsed_us * 3 / 2).max(400);
            }

            for reopen in 0..2 {
                let mut m = Memory::open(state.path(), root.path()).unwrap();
                let text = fs::read_to_string(root.path().join("A.md")).unwrap();
                let done = text == after_text;
                assert!(done || text == before_text, "{mode} {iter}: {text:?}");
                if reopen == 0 {
                    finished_done += usize::from(done);
                    stayed_before += usize::from(!done);
                }
                assert_eq!(has_leftover_entry(root.path()), Vec::<String>::new());
                if let Some(other) = &extra_b {
                    assert_eq!(
                        &fs::read_to_string(root.path().join("B.md")).unwrap(),
                        other
                    );
                }
                let authors = m.authors("A.md", &text);
                assert_eq!(authors.len(), rows(&text).count());
                let count = |v: serde_json::Value| v["items"].as_array().unwrap().len();
                assert_eq!(
                    count(m.changes(&json!({})).unwrap()),
                    usize::from(done) + usize::from(mode == "restore"),
                    "{mode} {iter}"
                );
                match mode {
                    "restore" => {
                        assert_eq!(authors.last().unwrap().agent, "you");
                        if done {
                            assert_eq!(authors[1].agent, "you");
                        }
                    }
                    "update" => {
                        assert_eq!(count(m.decisions(&json!({})).unwrap()), usize::from(done));
                        assert_eq!(count(m.conflicts(&json!({})).unwrap()), usize::from(!done));
                        if done {
                            assert_eq!(authors[1].agent, "you");
                        }
                    }
                    "agent_write" => {
                        if done {
                            assert_eq!(authors.last().unwrap().agent, "codex");
                        }
                        if reopen == 1 {
                            m.write(request(root.path(), &arg)).unwrap();
                            assert_eq!(
                                fs::read_to_string(root.path().join("A.md")).unwrap(),
                                after_text
                            );
                            assert_eq!(count(m.changes(&json!({})).unwrap()), 1);
                        }
                    }
                    _ => unreachable!(),
                }
            }
        }
        assert_eq!(killed_mid, runs, "{mode}");
        eprintln!(
            "{mode}: {killed_mid} interrupted, {finished_done} complete, {stayed_before} unchanged"
        );
    }
}
