// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#![cfg(unix)]

mod support;
use std::{
    collections::HashSet,
    fs,
    io::Read,
    os::unix::fs::PermissionsExt,
    path::Path,
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::Duration,
};
use support::temp;
use zehin_core::*;

struct Random(u64);
impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }
}

fn mode(path: &Path, bits: u32) {
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(bits));
}

// Rewrites the note like a script would, now and then from an old copy, and
// makes saving fail for a while.
fn disturb(dir: &Path, stop: &AtomicBool, mut random: Random) {
    let folder = dir.join("notes");
    let note = folder.join("a.md");
    let mut copy = String::new();
    while !stop.load(Ordering::Relaxed) {
        thread::sleep(Duration::from_millis(random.below(60) as u64));
        match random.below(12) {
            0 => {
                mode(&folder, 0o555);
                mode(&note, if random.below(2) == 0 { 0o444 } else { 0o644 });
                thread::sleep(Duration::from_millis(random.below(150) as u64));
                mode(&folder, 0o755);
                mode(&note, 0o644);
            }
            1 => {
                let versions = dir.join("versions");
                mode(&versions, 0o000);
                thread::sleep(Duration::from_millis(random.below(100) as u64));
                mode(&versions, 0o755);
            }
            step => {
                if (copy.is_empty() || random.below(3) > 0)
                    && let Ok(text) = fs::read_to_string(&note)
                {
                    copy = text;
                }
                let mut lines: Vec<_> = copy.lines().map(str::to_owned).collect();
                let i = random.below(lines.len() + 1);
                match step {
                    2..6 => lines.push("script".into()),
                    6..9 => lines.insert(i, "between".into()),
                    9 => lines.retain(|l| l != "script"),
                    _ => {
                        if let Some(line) = lines.get_mut(i) {
                            line.push_str(" (seen)")
                        }
                    }
                }
                let text = lines.join("\n") + "\n";
                if random.below(3) == 0 {
                    let other = folder.join(".script");
                    let _ = fs::write(&other, text).and_then(|()| fs::rename(&other, &note));
                } else {
                    let _ = fs::write(&note, text);
                }
            }
        }
    }
}

fn collect_text(dir: &Path, found: &mut HashSet<u32>) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        if entry.path().is_dir() {
            collect_text(&entry.path(), found);
        } else {
            words(&fs::read(entry.path()).unwrap(), found);
        }
    }
}

fn words(text: &[u8], found: &mut HashSet<u32>) {
    let text = String::from_utf8_lossy(text);
    for part in text.split('ə').skip(1) {
        if let Some((number, _)) = part.split_once('.')
            && let Ok(number) = number.parse()
        {
            found.insert(number);
        }
    }
}

// ZEHIN_ROUNDS and ZEHIN_SEED repeat or prolong it.
#[test]
fn every_word_survives_saves_scripts_failures_and_kills() {
    let set = |name: &str, usual: u64| {
        let value = std::env::var(name).ok();
        value.map_or(usual, |v| v.parse().unwrap())
    };
    let mut random = Random(88_172_645_463_325_252 ^ set("ZEHIN_SEED", 1));
    let dir = temp();
    let folder = dir.path().join("notes");
    let note = folder.join("a.md");
    fs::create_dir(&folder).unwrap();
    let body: String = (0..200).map(|i| format!("line {i}\n")).collect();
    fs::write(&note, body).unwrap();
    let mut typed = 0;
    for round in 0..set("ZEHIN_ROUNDS", 12) {
        let mut child = Command::new(env!("CARGO_BIN_EXE_crash"))
            .arg(dir.path())
            .arg(typed.to_string())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut reports = child.stdout.take().unwrap();
        let stop = AtomicBool::new(false);
        let time = Duration::from_millis(100 + random.below(900) as u64);
        let seed = Random(random.below(1 << 40) as u64 + 1);
        let heard = thread::scope(|scope| {
            let heard = scope.spawn(|| {
                let mut bytes = Vec::new();
                reports.read_to_end(&mut bytes).unwrap();
                bytes
            });
            scope.spawn(|| disturb(dir.path(), &stop, seed));
            thread::sleep(time);
            child.kill().unwrap();
            child.wait().unwrap();
            stop.store(true, Ordering::Relaxed);
            heard.join().unwrap()
        });
        if let Some(last) = heard.as_chunks().0.last() {
            typed = u32::from_le_bytes(*last) + 1;
        }
        let mut found = HashSet::new();
        let mut n = Note::open(&note, dir.path()).unwrap();
        for _ in 0..5 {
            n.save().unwrap();
        }
        assert!(!n.is_dirty(), "round {round}");
        assert_eq!(n.document().to_bytes(), fs::read(&note).unwrap());
        drop(n);
        collect_text(&folder, &mut found);
        collect_text(&dir.path().join("versions"), &mut found);
        // A script that replaces the file can detach the text of a dead
        // process. It counts only if the person gets to see it.
        for draft in Note::recoveries(dir.path()).unwrap() {
            assert!(draft.detached, "round {round}");
            words(&draft.bytes, &mut found);
        }
        let lost: Vec<_> = (0..typed).filter(|w| !found.contains(w)).collect();
        if !lost.is_empty() {
            let dir = dir.keep();
            panic!("round {round}, of {typed}: {lost:?}, see {dir:?}");
        }
    }
    let copies = fs::read_dir(&folder).unwrap().count() - 1;
    let versions = fs::read_dir(dir.path().join("versions")).unwrap().flatten();
    let versions: usize = versions
        .map(|d| fs::read_dir(d.path()).unwrap().count())
        .sum();
    println!("{typed} words, {copies} copies, {versions} files in the history");
}
