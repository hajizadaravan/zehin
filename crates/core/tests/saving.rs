// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Saves and checks that run while the person goes on typing.

mod support;
use std::{
    fs,
    path::{Path, PathBuf},
};
use support::{outside, temp};
use zehin_core::*;

fn setup(text: &str) -> (tempfile::TempDir, PathBuf, Note) {
    let dir = temp();
    let folder = dir.path().join("notes");
    fs::create_dir(&folder).unwrap();
    let path = folder.join("a.md");
    fs::write(&path, text).unwrap();
    let n = Note::open(&path, dir.path()).unwrap();
    (dir, path, n)
}
fn put(n: &mut Note, line: usize, text: &str) {
    let at = Pos { line, col: 0 };
    n.replace(at, at, text);
}
fn text(n: &Note) -> String {
    String::from_utf8(n.document().to_bytes()).unwrap()
}
fn finish(n: &mut Note) {
    while n.busy() {
        n.collect(true).unwrap().unwrap();
    }
}
fn files(path: &Path) -> usize {
    fs::read_dir(path.parent().unwrap()).unwrap().count()
}

#[test]
fn letters_typed_during_a_save_wait_for_the_next_one() {
    let (_d, p, mut n) = setup("one\ntwo\n");
    put(&mut n, 0, "a ");
    n.start(true);
    put(&mut n, 1, "b ");
    assert!(n.busy());
    assert!(!n.saved());
    finish(&mut n);
    assert!(n.saved());
    assert!(n.is_dirty());
    assert_eq!(fs::read_to_string(&p).unwrap(), "a one\ntwo\n");
    assert_eq!(text(&n), "a one\nb two\n");
    // A second request during a save is not lost.
    n.start(true);
    put(&mut n, 0, "c ");
    n.start(true);
    finish(&mut n);
    assert!(!n.is_dirty());
    assert_eq!(fs::read_to_string(&p).unwrap(), "c a one\nb two\n");
}

#[test]
fn letters_typed_during_a_save_survive_a_restart() {
    let (d, p, mut n) = setup("one\ntwo\n");
    put(&mut n, 0, "a ");
    n.start(true);
    put(&mut n, 1, "b ");
    drop(n);
    let n = Note::open(&p, d.path()).unwrap();
    assert!(n.recovered());
    assert_eq!(text(&n), "a one\nb two\n");
}

#[test]
fn an_outside_edit_arrives_around_new_letters() {
    let (d, p, mut n) = setup("one\ntwo\nthree\n");
    fs::write(&p, "zero\none\ntwo\nTHREE\n").unwrap();
    n.start(false);
    put(&mut n, 1, "my ");
    finish(&mut n);
    assert_eq!(text(&n), "zero\none\nmy two\nTHREE\n");
    let whole = text(&n);
    n.undo();
    assert_eq!(text(&n), "one\nmy two\nthree\n");
    n.redo();
    assert_eq!(text(&n), whole);
    n.settle_journal().unwrap();
    drop(n);
    let mut n = Note::open(&p, d.path()).unwrap();
    assert_eq!(text(&n), whole);
    n.save().unwrap();
    assert_eq!(fs::read_to_string(&p).unwrap(), whole);
    assert_eq!(files(&p), 1);
}

// The check starts with everything saved, so the journal is empty by then.
#[test]
fn letters_typed_during_a_check_are_in_the_new_journal() {
    let lines: String = (0..30).map(|i| format!("line {i}\n")).collect();
    for before in ["", "early "] {
        let (d, p, mut n) = setup(&lines);
        fs::write(&p, lines.replace("line 20", "theirs")).unwrap();
        if !before.is_empty() {
            put(&mut n, 9, before);
        }
        n.start(false);
        put(&mut n, 5, "late ");
        put(&mut n, 25, "last ");
        assert!(matches!(n.collect(true), Some(Ok(Outside::Merged(_)))));
        assert!(!n.busy());
        put(&mut n, 0, "after ");
        let shown = text(&n);
        for part in [
            before,
            "late line 5",
            "last line 25",
            "theirs",
            "after line 0",
        ] {
            assert!(shown.contains(part), "{part}");
        }
        drop(n);
        let n = Note::open(&p, d.path()).unwrap();
        assert!(n.recovered() && !n.recovery_damaged());
        assert_eq!(text(&n), shown);
    }
}

#[test]
fn an_outside_edit_of_the_line_being_typed_keeps_both() {
    let (_d, p, mut n) = setup("one\ntwo\n");
    fs::write(&p, "one\ntheirs\n").unwrap();
    n.start(false);
    put(&mut n, 1, "my ");
    let mut copy = None;
    while n.busy() {
        if let Outside::Conflict { copy: c } = n.collect(true).unwrap().unwrap() {
            copy = Some(c);
        }
        copy = copy.or_else(|| n.take_conflict());
    }
    assert_eq!(text(&n), "one\nmy two\n");
    assert_eq!(fs::read_to_string(copy.unwrap()).unwrap(), "one\ntheirs\n");
    n.save().unwrap();
    assert_eq!(fs::read_to_string(&p).unwrap(), "one\nmy two\n");
    assert_eq!(files(&p), 2);
}

#[test]
fn a_rewrite_from_an_older_copy_is_no_conflict() {
    let (d, p, mut n) = setup("one\ntwo\n");
    for word in ["a ", "b ", "c "] {
        put(&mut n, 0, word);
        n.save().unwrap();
        if word == "b " {
            fs::copy(&p, d.path().join("held")).unwrap();
        }
    }
    // The program read the file one save ago and adds its line only now.
    put(&mut n, 0, "d ");
    let held = fs::read_to_string(d.path().join("held")).unwrap();
    fs::write(&p, format!("{held}theirs\n")).unwrap();
    n.save().unwrap();
    assert_eq!(text(&n), "d c b a one\ntwo\ntheirs\n");
    assert_eq!(fs::read_to_string(&p).unwrap(), text(&n));
    assert_eq!(files(&p), 1);
    // The same line in two hands is still a conflict.
    put(&mut n, 1, "my ");
    fs::write(&p, text(&n).replace("my two", "your two")).unwrap();
    n.save().unwrap();
    assert_eq!(files(&p), 2);
    assert_eq!(fs::read_to_string(&p).unwrap(), text(&n));
}

#[test]
fn an_older_copy_is_recognised_after_a_restart() {
    let (d, p, mut n) = setup("one\ntwo\n");
    put(&mut n, 0, "a ");
    n.save().unwrap();
    let held = fs::read_to_string(&p).unwrap();
    put(&mut n, 0, "b ");
    n.save().unwrap();
    drop(n);
    let mut n = Note::open(&p, d.path()).unwrap();
    put(&mut n, 0, "c ");
    fs::write(&p, held + "theirs\n").unwrap();
    n.save().unwrap();
    assert_eq!(fs::read_to_string(&p).unwrap(), "c b a one\ntwo\ntheirs\n");
    assert_eq!(files(&p), 1);
}

#[test]
fn removed_text_stays_available_through_many_saves() {
    let (_d, p, mut n) = setup("one\n");
    put(&mut n, 0, "mine ");
    n.save().unwrap();
    fs::write(&p, "theirs\n").unwrap();
    n.check_disk().unwrap();
    let removed = n.take_removed_version().unwrap();
    for i in 0..12 {
        put(&mut n, 0, &i.to_string());
        n.save().unwrap();
    }
    assert_eq!(fs::read_to_string(&removed).unwrap(), "mine one\n");
    let versions = n.saved_versions().unwrap();
    assert_eq!(versions.len(), 9);
    assert_eq!(versions.last(), Some(&removed));
}

#[test]
fn text_removed_while_the_note_was_closed_stays_available() {
    let (d, p, mut n) = setup("one\n");
    put(&mut n, 0, "mine ");
    n.save().unwrap();
    let version = n.saved_versions().unwrap().remove(0);
    drop(n);
    fs::write(&p, "one\ntheirs\n").unwrap();
    let mut n = Note::open(&p, d.path()).unwrap();
    for i in 0..12 {
        put(&mut n, 0, &i.to_string());
        n.save().unwrap();
    }
    assert_eq!(fs::read_to_string(&version).unwrap(), "mine one\n");
    assert_eq!(n.saved_versions().unwrap().len(), 9);
    // A version whose text is all there has nothing to keep.
    drop(n);
    fs::write(&p, fs::read_to_string(&p).unwrap() + "more\n").unwrap();
    let mut n = Note::open(&p, d.path()).unwrap();
    for i in 0..12 {
        put(&mut n, 0, &i.to_string());
        n.save().unwrap();
    }
    assert_eq!(n.saved_versions().unwrap().len(), 9);
}

#[test]
fn the_newer_copy_of_the_journal_counts() {
    let draft = |change: &dyn Fn(&str) -> Option<String>| {
        let (d, p, mut n) = setup("one\n");
        put(&mut n, 0, "disk ");
        drop(n);
        let file = fs::read_dir(d.path().join("recovery")).unwrap().next();
        let file = file.unwrap().unwrap().path();
        let live = d.path().join("live").join(file.file_name().unwrap());
        fs::create_dir_all(live.parent().unwrap()).unwrap();
        fs::write(&live, change(&fs::read_to_string(&file).unwrap()).unwrap()).unwrap();
        let n = Note::open(&p, d.path()).unwrap();
        assert!(!live.exists() || n.recovered());
        text(&n)
    };
    let revision = |journal: &str| journal[12..31].parse::<u64>().unwrap();
    let with = |journal: &str, revision: u64| {
        let journal = journal.replace("disk", "live");
        Some(format!("{}{revision}{}", &journal[..12], &journal[31..]))
    };
    assert_eq!(draft(&|j| with(j, revision(j) + 1)), "live one\n");
    assert_eq!(draft(&|j| with(j, revision(j) - 1)), "disk one\n");
    // More edits of the same journal.
    let twice = |j: &str| {
        let last = j.lines().last().unwrap().replace("disk", "longer");
        Some(format!("{j}{last}\n"))
    };
    assert_eq!(draft(&twice), "longer one\n");
    let cleared = |r: u64| Some(format!("{{\"cleared\":{r}}}\n"));
    assert_eq!(draft(&|j| cleared(revision(j) + 1)), "one\n");
    assert_eq!(draft(&|j| cleared(revision(j) - 1)), "disk one\n");
    for damage in ["", "\0\0\0\0", "{\"revision\":", "\n"] {
        assert_eq!(draft(&|_| Some(damage.into())), "disk one\n");
    }
}

// Typing, undo, outside edits, checks and saves cross at random. Whatever is
// on the screen in the end has to come back from the journal.
#[test]
fn a_restart_shows_what_was_on_the_screen() {
    let mut random = 88_172_645_463_325_252u64;
    let mut pick = move |below: usize| {
        random ^= random << 13;
        random ^= random >> 7;
        random ^= random << 17;
        (random >> 11) as usize % below
    };
    let lines: String = (0..30).map(|i| format!("line {i}\n")).collect();
    let (d, p, mut n) = setup(&lines);
    let (mut recovered, mut merged) = (0, 0);
    for round in 0..40 {
        if pick(2) == 0 {
            n.save().unwrap();
        }
        for step in 0..8 {
            match pick(8) {
                0..4 => {
                    let line = pick(n.document().line_count());
                    let words = ["ə ", "x\n", "\n", "**b** "];
                    put(&mut n, line, words[pick(4)]);
                }
                4 => drop(n.undo()),
                5 => drop(n.redo()),
                other => {
                    let theirs = outside(|| fs::read_to_string(&p));
                    let mut theirs: Vec<_> = theirs.lines().map(str::to_owned).collect();
                    let at = pick(theirs.len() + 1);
                    theirs.insert(at, format!("theirs {round} {step}"));
                    outside(|| fs::write(&p, theirs.join("\n") + "\n"));
                    n.start(other == 6);
                    for _ in 0..pick(3) {
                        let line = pick(n.document().line_count());
                        put(&mut n, line, "late ");
                    }
                    let event = n.collect(true).unwrap().unwrap();
                    merged += usize::from(matches!(event, Outside::Merged(_)));
                }
            }
        }
        n.start(false);
        finish(&mut n);
        let (shown, dirty) = (text(&n), n.is_dirty());
        drop(n);
        n = Note::open(&p, d.path()).unwrap();
        assert_eq!(text(&n), shown, "round {round}");
        assert_eq!(n.is_dirty(), dirty, "round {round}");
        assert!(!n.recovery_damaged());
        recovered += usize::from(dirty);
    }
    assert!(recovered > 10 && merged > 20, "{recovered} {merged}");
}
