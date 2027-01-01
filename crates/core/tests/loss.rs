// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Ways in which text could disappear without a word.

mod support;
use std::{
    fs,
    path::{Path, PathBuf},
};
use support::temp;
use zehin_core::*;

fn setup(text: &str) -> (tempfile::TempDir, PathBuf, PathBuf) {
    let dir = temp();
    let (state, notes) = (dir.path().join("state"), dir.path().join("notes"));
    fs::create_dir(&state).unwrap();
    fs::create_dir(&notes).unwrap();
    let path = notes.join("a.md");
    fs::write(&path, text).unwrap();
    (dir, state, path)
}

fn put(n: &mut Note, line: usize, text: &str) {
    let at = Pos {
        line,
        col: usize::MAX,
    };
    n.replace(at, at, text);
}

fn shown(n: &Note) -> String {
    String::from_utf8(n.document().to_bytes()).unwrap()
}

fn read(path: impl AsRef<Path>) -> String {
    fs::read_to_string(path).unwrap()
}

// The way most programs save.
fn replace(path: &Path, text: &str) {
    let next = path.with_file_name(".next");
    fs::write(&next, text).unwrap();
    fs::rename(next, path).unwrap();
}

// Saves, and gives the text of the copy if there was a conflict.
fn conflict(n: &mut Note) -> String {
    match n.save().unwrap() {
        Outside::Conflict { copy } => read(copy),
        _ => n.take_conflict().map(read).unwrap_or_default(),
    }
}

fn drafts(state: &Path) -> Vec<String> {
    let drafts = Note::recoveries(state).unwrap();
    let offered = drafts
        .into_iter()
        .filter(|d| d.detached || !d.original.exists());
    offered
        .map(|d| String::from_utf8(d.bytes).unwrap())
        .collect()
}

// A check, or a save that failed, has seen the text before the crash. That
// does not make it a text the file once had.
#[test]
fn a_text_that_never_reached_the_file_is_no_common_ground() {
    let (_d, state, path) = setup("one\ntwo\n");
    let mut n = Note::open(&path, &state).unwrap();
    put(&mut n, 1, " my words");
    n.check_disk().unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let folder = path.parent().unwrap();
        let mode = |path: &Path, bits| {
            fs::set_permissions(path, fs::Permissions::from_mode(bits)).unwrap();
        };
        mode(folder, 0o555);
        mode(&path, 0o444);
        assert!(n.save().is_err());
        mode(folder, 0o755);
        mode(&path, 0o644);
    }
    drop(n);
    fs::write(&path, "one\ntheirs\n").unwrap();
    let mut n = Note::open(&path, &state).unwrap();
    let texts = conflict(&mut n) + &shown(&n);
    let both = texts.contains("two my words") && texts.contains("theirs");
    assert!(both, "{texts:?}");
}

#[test]
fn a_draft_finds_its_note_in_a_new_file() {
    for theirs in ["one\ntwo\n", "one\ntwo\nthree\n"] {
        let (_d, state, path) = setup("one\ntwo\n");
        let mut n = Note::open(&path, &state).unwrap();
        put(&mut n, 0, " my words");
        drop(n);
        replace(&path, theirs);
        let mut n = Note::open(&path, &state).unwrap();
        assert!(n.recovered() && !n.draft_left());
        n.save().unwrap();
        assert_eq!(read(&path), theirs.replace("one", "one my words"));
        drop(n);
        assert!(drafts(&state).is_empty());
    }
}

// Letters typed while a save has just put its new file in place.
#[test]
fn a_draft_finds_its_note_after_our_own_swap() {
    let (_d, state, path) = setup("one\n");
    let mut n = Note::open(&path, &state).unwrap();
    put(&mut n, 0, " saved");
    let held = |state: &Path| {
        let dir = fs::read_dir(state.join("recovery")).unwrap();
        dir.map(|e| e.unwrap().path()).next().unwrap()
    };
    n.settle_journal().unwrap();
    let before = read(held(&state));
    n.save().unwrap();
    drop(n);
    let line = |text: &str| {
        format!(
            "{}\n",
            before.lines().last().unwrap().replace("saved", text)
        )
    };
    let journal = format!("{before}{{\"saving\":true}}\n{}", line("saved typed"));
    let name = state.join("locks");
    let mut names = fs::read_dir(name).unwrap().map(|e| e.unwrap().file_name());
    let name = names
        .find(|n| n.to_string_lossy().ends_with(".jsonl"))
        .unwrap();
    fs::write(state.join("recovery").join(name), journal).unwrap();
    let n = Note::open(&path, &state).unwrap();
    assert_eq!(shown(&n), "one saved typed\n");
    assert!(n.recovered());
}

#[test]
fn a_draft_of_another_file_is_shown_to_the_person() {
    let (_d, state, path) = setup("one\ntwo\n");
    let mut n = Note::open(&path, &state).unwrap();
    put(&mut n, 1, " my words");
    drop(n);
    replace(&path, "one\nsomething else\n");
    let mut n = Note::open(&path, &state).unwrap();
    assert!(n.draft_left() && !n.recovered());
    n.save().unwrap();
    assert_eq!(read(&path), "one\nsomething else\n");
    drop(n);
    assert_eq!(drafts(&state), ["one\ntwo my words\n"]);
    assert!(!Note::open(&path, &state).unwrap().draft_left());
}

// The file has another name now, and a new one was made from the same
// beginning.
#[test]
fn a_draft_waits_for_its_renamed_file() {
    let (_d, state, path) = setup("# Day\n\n");
    let mut n = Note::open(&path, &state).unwrap();
    put(&mut n, 1, "my words");
    drop(n);
    let to = path.with_file_name("b.md");
    fs::rename(&path, &to).unwrap();
    fs::write(&path, "# Day\n\n").unwrap();
    assert_eq!(shown(&Note::open(&path, &state).unwrap()), "# Day\n\n");
    let n = Note::open(&to, &state).unwrap();
    assert_eq!(shown(&n), "# Day\nmy words\n");
}

// ": > a.md; cat backup >> a.md" with a check in between.
#[test]
fn an_emptied_file_that_is_filled_again_is_not_overwritten() {
    for saved in [false, true] {
        let body = "# Diary\nten years\nof notes\n";
        let (_d, state, path) = setup(body);
        let mut n = Note::open(&path, &state).unwrap();
        if saved {
            put(&mut n, 0, "x");
            n.save().unwrap();
            n.undo();
            n.save().unwrap();
        }
        put(&mut n, 3, "new line\n");
        fs::write(&path, "").unwrap();
        n.check_disk().unwrap();
        assert_eq!(shown(&n), "new line\n");
        let kept = n.take_removed_version().unwrap();
        assert_eq!(read(kept), format!("{body}new line\n"));
        fs::write(&path, body).unwrap();
        let texts = conflict(&mut n) + &shown(&n);
        assert!(texts.contains(body), "{texts:?}");
    }
}

fn removal(before: &str, typed: &str, after: &str) -> Option<String> {
    let (_d, state, path) = setup(before);
    let mut n = Note::open(&path, &state).unwrap();
    if !typed.is_empty() {
        put(&mut n, 1, typed);
        n.save().unwrap();
    }
    fs::write(&path, after).unwrap();
    n.check_disk().unwrap();
    assert_eq!(shown(&n), after);
    let version = n.take_removed_version()?;
    for i in 0..9 {
        put(&mut n, 0, &format!("\n{i}"));
        n.save().unwrap();
    }
    Some(read(version))
}

#[test]
fn removed_text_is_kept_whoever_wrote_it() {
    let diary = "# Diary\nten years\n";
    assert_eq!(removal(diary, "", "").as_deref(), Some(diary));
    // All its letters are in the new sentence, in the same order.
    let long = "# Today\nShopping list was reviewed, a couple of items were clearly \
                all duplicates, some more must follow.\n";
    let kept = removal("# Today\n", "call mom", long);
    assert_eq!(kept.as_deref(), Some("# Today\ncall mom"));
    // Growing words, moved lines, other spaces.
    let list = "- milk\n- bre\n\n- eggs\n";
    for after in [
        "- milk\n- bread\n\n- eggs\n",
        "- eggs\n- milk\n- bre\n\n",
        "- milk\r\n    - bre\r\n- eggs",
    ] {
        assert_eq!(removal(list, "", after), None, "{after:?}");
    }
    assert!(removal(list, "", "- milk\n- bre\n").is_some());
}

// A program that has read the words may change one of them. One that has not
// just does not know better.
#[test]
fn a_changed_word_is_kept_but_only_offered_if_it_is_news_to_the_program() {
    for typed in [false, true] {
        let body = "Seat map for twelve people\nTickets\n";
        let (_d, state, path) = setup(body);
        let mut n = Note::open(&path, &state).unwrap();
        if typed {
            put(&mut n, 0, " tonight");
            n.save().unwrap();
        }
        let before = shown(&n);
        fs::write(&path, body.replace("twelve", "12")).unwrap();
        n.check_disk().unwrap();
        assert_eq!(n.take_removed_version().is_some(), typed);
        let versions = n.saved_versions().unwrap();
        assert!(versions.iter().any(|v| read(v) == before));
    }
}

// An agent that works on a note takes out one paragraph after the other.
#[test]
fn several_removals_come_back_together() {
    let (_d, state, path) = setup("one\ntwo\nthree\nfour\n");
    let mut n = Note::open(&path, &state).unwrap();
    for text in ["one\nthree\nfour\n", "one\nfour\n", "one\nfour\nfive\n"] {
        fs::write(&path, text).unwrap();
        n.check_disk().unwrap();
    }
    let version = n.take_removed_version().unwrap();
    n.bring_back(&version).unwrap();
    assert_eq!(shown(&n), "one\ntwo\nthree\nfour\nfive\n");
    n.answered(&version);
    assert!(n.take_removed_version().is_none());
    // What was typed in between is an offer of its own.
    n.save().unwrap();
    fs::write(&path, "one\ntwo\nfour\nfive\n").unwrap();
    n.check_disk().unwrap();
    let first = n.take_removed_version().unwrap();
    put(&mut n, 3, "\nmine");
    n.save().unwrap();
    fs::write(&path, "one\ntwo\nfour\nfive\n").unwrap();
    n.check_disk().unwrap();
    let second = n.take_removed_version().unwrap();
    n.bring_back(&second).unwrap();
    n.answered(&second);
    assert_eq!(n.take_removed_version(), Some(first.clone()));
    n.bring_back(&first).unwrap();
    n.answered(&first);
    assert_eq!(shown(&n), "one\ntwo\nthree\nfour\nfive\nmine\n");
    assert!(n.take_removed_version().is_none());
}

#[test]
fn removed_text_is_kept_across_a_restart() {
    let (_d, state, path) = setup("# Today\n");
    let mut n = Note::open(&path, &state).unwrap();
    put(&mut n, 1, "call mom\n");
    n.save().unwrap();
    drop(n);
    fs::write(&path, "# Today\ncall mom\nscript\n").unwrap();
    let mut n = Note::open(&path, &state).unwrap();
    assert!(n.take_removed_version().is_none());
    fs::write(&path, "# Today\nscript\n").unwrap();
    n.check_disk().unwrap();
    let version = n.take_removed_version().unwrap();
    assert_eq!(read(version), "# Today\ncall mom\nscript\n");
}

#[test]
fn text_removed_while_the_note_was_closed_is_offered_until_answered() {
    let (_d, state, path) = setup("# Today\n");
    let mut n = Note::open(&path, &state).unwrap();
    put(&mut n, 1, "call mom");
    n.save().unwrap();
    drop(n);
    fs::write(&path, "# Today\nxyz\n").unwrap();
    // Nobody has looked at it the first time.
    let mut n = Note::open(&path, &state).unwrap();
    assert!(n.take_removed_version().is_some());
    drop(n);
    let mut n = Note::open(&path, &state).unwrap();
    let version = n.take_removed_version().unwrap();
    n.bring_back(&version).unwrap();
    assert_eq!(shown(&n), "# Today\ncall mom\nxyz\n");
    n.undo();
    n.save().unwrap();
    n.answered(&version);
    assert!(n.take_removed_version().is_none());
    drop(n);
    let mut n = Note::open(&path, &state).unwrap();
    assert!(n.take_removed_version().is_none());
}

#[test]
fn what_the_person_deleted_is_not_offered() {
    let (_d, state, path) = setup("one\ntwo\nthree\n");
    let mut n = Note::open(&path, &state).unwrap();
    n.replace(Pos::default(), Pos::default(), "draft ");
    n.save().unwrap();
    n.replace(Pos::default(), Pos { line: 0, col: 6 }, "");
    fs::write(&path, "draft one\ntwo\nthree\nscript\n").unwrap();
    n.check_disk().unwrap();
    assert_eq!(shown(&n), "one\ntwo\nthree\nscript\n");
    assert!(n.take_removed_version().is_none());
    fs::write(&path, "draft one\nthree\nscript\n").unwrap();
    n.check_disk().unwrap();
    let version = n.take_removed_version().unwrap();
    assert_eq!(read(version), "one\ntwo\nthree\nscript\n");
}

#[test]
fn a_deleted_note_leaves_a_draft() {
    let (_d, state, path) = setup("# Diary\nten years\n");
    let mut n = Note::open(&path, &state).unwrap();
    fs::remove_file(&path).unwrap();
    assert_eq!(n.check_disk().unwrap(), Outside::Missing);
    assert!(n.is_dirty());
    drop(n);
    assert_eq!(drafts(&state), ["# Diary\nten years\n"]);
    // It was only on its way.
    let to = path.with_file_name("b.md");
    fs::write(&path, "# Diary\nten years\n").unwrap();
    let mut n = Note::open(&path, &state).unwrap();
    assert!(!n.is_dirty());
    fs::rename(&path, &to).unwrap();
    n.check_disk().unwrap();
    fs::rename(&to, &path).unwrap();
    n.check_disk().unwrap();
    assert!(!n.is_dirty());
    drop(n);
    assert!(drafts(&state).is_empty());
}

#[test]
fn versions_follow_a_renamed_note_and_folder() {
    let (_d, state, path) = setup("base\n");
    let mut n = Note::open(&path, &state).unwrap();
    put(&mut n, 0, " mine");
    n.save().unwrap();
    let to = path.with_file_name("b.md");
    fs::rename(&path, &to).unwrap();
    n.moved(&to);
    assert_eq!(n.saved_versions().unwrap().len(), 1);
    drop(n);
    // The name is free for another note, and later comes back to this one.
    fs::write(&path, "other\n").unwrap();
    let mut other = Note::open(&path, &state).unwrap();
    assert!(other.saved_versions().unwrap().is_empty());
    put(&mut other, 0, " more");
    other.save().unwrap();
    drop(other);
    fs::rename(&to, &path).unwrap();
    move_history(&state, &to, &path).unwrap();
    let n = Note::open(&path, &state).unwrap();
    assert_eq!(n.saved_versions().unwrap().len(), 2);
    drop(n);
    let (old, new) = (path.parent().unwrap(), path.with_file_name("../moved"));
    let new = old.parent().unwrap().join(new.file_name().unwrap());
    fs::rename(old, &new).unwrap();
    // However the two paths are written.
    let dotted = |p: &Path| p.parent().unwrap().join(".").join(p.file_name().unwrap());
    move_history(&state, &dotted(old), &dotted(&new)).unwrap();
    let n = Note::open(&new.join("a.md"), &state).unwrap();
    assert_eq!(n.saved_versions().unwrap().len(), 2);
}

#[test]
fn versions_stay_in_order_when_the_clock_goes_back() {
    let (_d, state, path) = setup("base\n");
    let mut n = Note::open(&path, &state).unwrap();
    for i in 0..8 {
        put(&mut n, 0, &i.to_string());
        n.save().unwrap();
    }
    for version in n.saved_versions().unwrap() {
        let name = version.file_name().unwrap().to_str().unwrap();
        let ahead = u128::from_str_radix(name, 16).unwrap() + 14_400_000_000_000;
        fs::rename(&version, version.with_file_name(format!("{ahead:032x}"))).unwrap();
    }
    for text in ["first", "second"] {
        put(&mut n, 0, text);
        n.save().unwrap();
        assert_eq!(read(&n.saved_versions().unwrap()[0]), shown(&n));
    }
    assert_eq!(n.saved_versions().unwrap().len(), 8);
}

// Its full stops are still in the note, but they are not what it said.
#[test]
fn a_short_line_is_a_line() {
    let (_d, state, path) = setup("4. 10. 16.\nMilk. Bread. \n");
    let mut n = Note::open(&path, &state).unwrap();
    put(&mut n, 0, "Shop");
    n.save().unwrap();
    let ours = shown(&n);
    fs::write(&path, "Shop4. 10. 16.").unwrap();
    n.check_disk().unwrap();
    assert_eq!(read(n.take_removed_version().unwrap()), ours);
}

// Another program changes the note every few seconds, all day.
#[test]
fn kept_versions_do_not_pile_up() {
    let (_d, state, path) = setup("the first text\n");
    let mut n = Note::open(&path, &state).unwrap();
    for i in 0..60 {
        fs::write(&path, format!("{}\n", i + 100)).unwrap();
        n.check_disk().unwrap();
        let version = n.take_removed_version().unwrap();
        assert!(version.exists());
    }
    let versions = n.saved_versions().unwrap();
    assert_eq!(versions.len(), 40);
    assert_eq!(read(versions.last().unwrap()), "the first text\n");
    assert_eq!(read(&versions[0]), "158\n");
}

#[test]
fn a_mark_in_the_middle_of_a_note_survives() {
    let (_d, state, path) = setup("\u{feff}one\ntwo\n");
    let mut n = Note::open(&path, &state).unwrap();
    for text in [
        "added\n\u{feff}one\ntwo\n",
        "\u{feff}one\ntwo\n",
        "one\ntwo\n",
    ] {
        fs::write(&path, text).unwrap();
        n.check_disk().unwrap();
        assert_eq!(shown(&n), text);
        assert!(!n.is_dirty());
    }
}
