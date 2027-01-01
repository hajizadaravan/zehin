// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

mod support;
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    thread,
    time::Duration,
};
use support::{outside, temp};
use zehin_core::*;

fn setup(bytes: &[u8]) -> (tempfile::TempDir, PathBuf, Note) {
    let dir = temp();
    let path = dir.path().join("a.md");
    fs::write(&path, bytes).unwrap();
    let n = Note::open(&path, dir.path()).unwrap();
    (dir, path, n)
}
fn journal(state: &Path) -> PathBuf {
    fs::read_dir(state.join("recovery"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path()
}
fn type_first(n: &mut Note, s: &str) {
    n.replace(Pos::default(), Pos::default(), s);
}
#[test]
fn the_same_line_conflicts() {
    let (_dir, p, mut n) = setup(b"base");
    type_first(&mut n, "mine");
    for outside in [b"first".as_slice(), b"second"] {
        let expected = n.document().to_bytes();
        fs::write(&p, outside).unwrap();
        let Outside::Conflict { copy } = n.save().unwrap() else {
            panic!()
        };
        assert_eq!(fs::read(copy).unwrap(), outside);
        assert_eq!(fs::read(&p).unwrap(), expected);
        assert_eq!(n.check_disk().unwrap(), Outside::Same);
        type_first(&mut n, "x");
    }
}
#[test]
fn windows_1254_is_shown_but_never_written() {
    let (_dir, p, mut n) = setup(b"\xDEehir");
    assert!(n.read_only());
    assert_eq!(n.document().line(0), "Şehir");
    type_first(&mut n, "a");
    n.set_to(b"X").unwrap();
    n.save().unwrap();
    assert!(!n.is_dirty());
    assert_eq!(fs::read(p).unwrap(), b"\xDEehir");
}
#[test]
fn an_unfinished_journal_record_is_ignored() {
    let (dir, p, mut n) = setup(b"x");
    type_first(&mut n, "a");
    drop(n);
    OpenOptions::new()
        .append(true)
        .open(journal(dir.path()))
        .unwrap()
        .write_all(b"{\"start\":")
        .unwrap();
    let mut n = Note::open(&p, dir.path()).unwrap();
    assert_eq!(n.document().line(0), "ax");
    type_first(&mut n, "b");
    drop(n);
    assert_eq!(
        Note::open(&p, dir.path()).unwrap().document().line(0),
        "bax"
    );
}
#[test]
fn a_journal_older_than_the_file_is_merged() {
    let (dir, p, mut n) = setup(b"a\nb\nc");
    type_first(&mut n, "x");
    drop(n);
    fs::write(&p, b"a\nb\nC").unwrap();
    let n = Note::open(&p, dir.path()).unwrap();
    assert!(n.recovered());
    assert_eq!(n.document().to_bytes(), b"xa\nb\nC");
}
#[test]
fn a_vanished_folder_keeps_the_text() {
    let dir = temp();
    let root = dir.path().join("usb");
    fs::create_dir(&root).unwrap();
    let p = root.join("a.md");
    fs::write(&p, b"a").unwrap();
    let mut n = Note::open(&p, dir.path()).unwrap();
    type_first(&mut n, "x");
    fs::remove_dir_all(&root).unwrap();
    assert!(matches!(n.save(), Err(_) | Ok(Outside::Missing)));
    assert!(n.is_dirty());
    n.settle_journal().unwrap();
    assert!(journal(dir.path()).exists());
    fs::create_dir(root).unwrap();
    n.save().unwrap();
    assert_eq!(fs::read(p).unwrap(), b"xa");
}
#[test]
fn killed_while_typing() {
    let (dir, p, n) = setup(b"");
    drop(n);
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_crash"))
        .arg(dir.path())
        .status()
        .unwrap();
    assert!(!status.success());
    let n = Note::open(&p, dir.path()).unwrap();
    assert!(n.recovered());
    assert_eq!(n.document().line(0), "ə".repeat(1000));
}
#[test]
fn typing_survives_a_busy_writer() {
    let (_dir, p, mut n) = setup(b"\n");
    let file = p.clone();
    let writer = thread::spawn(move || {
        for i in 0..50 {
            let mut f = outside(|| OpenOptions::new().append(true).open(&file));
            f.write_all(format!("line {i}\n").as_bytes()).unwrap();
            thread::sleep(Duration::from_millis(5));
        }
    });
    for i in 0..300 {
        let pt = Pos { line: 0, col: i };
        n.replace(pt, pt, "ş");
        n.check_disk().unwrap();
        thread::sleep(Duration::from_millis(1));
    }
    writer.join().unwrap();
    n.save().unwrap();
    let mut expected = "ş".repeat(300) + "\n";
    for i in 0..50 {
        expected += &format!("line {i}\n");
    }
    assert_eq!(fs::read_to_string(p).unwrap(), expected);
}
#[cfg(unix)]
#[test]
fn a_symlinked_note_stays_a_symlink() {
    let (dir, p, _) = setup(b"x");
    let link = dir.path().join("link.md");
    std::os::unix::fs::symlink("a.md", &link).unwrap();
    let mut n = Note::open(&link, dir.path()).unwrap();
    type_first(&mut n, "a");
    n.save().unwrap();
    assert!(link.is_symlink());
    assert_eq!(fs::read(p).unwrap(), b"ax");
}
#[cfg(unix)]
#[test]
fn file_mode_is_kept() {
    use std::os::unix::fs::PermissionsExt;
    let (_dir, p, mut n) = setup(b"old");
    fs::set_permissions(&p, fs::Permissions::from_mode(0o640)).unwrap();
    type_first(&mut n, "new");
    n.save().unwrap();
    assert_eq!(fs::metadata(p).unwrap().permissions().mode() & 0o777, 0o640);
}
#[test]
fn a_second_crash_keeps_the_merged_version() {
    let (dir, p, mut n) = setup(b"a\r\nb\nc");
    type_first(&mut n, "x");
    fs::write(&p, b"a\r\nb\nC").unwrap();
    n.check_disk().unwrap();
    drop(n);
    let mut n = Note::open(&p, dir.path()).unwrap();
    n.save().unwrap();
    assert_eq!(fs::read(&p).unwrap(), b"xa\r\nb\nC");
    assert!(!n.is_dirty());
}
#[test]
fn moving_unsaved_text_moves_recovery() {
    let (dir, p, mut n) = setup(b"a");
    type_first(&mut n, "x");
    let to = p.with_file_name("b.md");
    fs::rename(p, &to).unwrap();
    n.moved(&to);
    drop(n);
    let n = Note::open(&to, dir.path()).unwrap();
    assert_eq!(n.document().line(0), "xa");
}
#[test]
fn undo_redo_and_endings_are_journaled() {
    let (dir, p, mut n) = setup(b"- [ ] a\r\nb\nc");
    n.toggle_task(0);
    n.replace(Pos { line: 0, col: 4 }, Pos { line: 2, col: 0 }, "\n");
    n.undo();
    n.redo();
    n.undo();
    let expected = n.document().to_bytes();
    drop(n);
    assert_eq!(
        Note::open(&p, dir.path()).unwrap().document().to_bytes(),
        expected
    );
}
#[test]
fn recover_even_when_the_note_itself_is_missing() {
    let (dir, p, mut n) = setup(b"a");
    type_first(&mut n, "x");
    drop(n);
    fs::remove_file(&p).unwrap();
    let n = Note::open(&p, dir.path()).unwrap();
    assert_eq!(n.document().line(0), "xa");
    assert!(n.is_dirty());
}

#[test]
fn consecutive_outside_rewrites_do_not_replace_unsaved_typing() {
    let (dir, p, mut n) = setup(b"base\n");
    type_first(&mut n, "A");
    for s in ["partial", "rewritten", "new text"] {
        fs::write(&p, s).unwrap();
        let Outside::Conflict { copy } = n.check_disk().unwrap() else {
            panic!()
        };
        assert_eq!(fs::read_to_string(copy).unwrap(), s);
        assert_eq!(n.check_disk().unwrap(), Outside::Same);
        assert_eq!(n.document().line(0), "Abase");
    }
    drop(n);
    let mut n = Note::open(&p, dir.path()).unwrap();
    n.save().unwrap();
    assert_eq!(fs::read(p).unwrap(), b"Abase\n");
}
#[test]
fn a_failed_journal_is_rebuilt_from_the_whole_document() {
    let (dir, p, mut n) = setup(b"a");
    let broken = dir.path().join("recovery");
    fs::write(&broken, "blocked").unwrap();
    type_first(&mut n, "x");
    assert!(n.settle_journal().is_err());
    assert!(n.journal_error().is_some());
    assert!(n.is_dirty());
    fs::remove_file(broken).unwrap();
    type_first(&mut n, "y");
    n.settle_journal().unwrap();
    assert!(n.journal_error().is_none());
    drop(n);
    assert_eq!(
        Note::open(&p, dir.path()).unwrap().document().line(0),
        "yxa"
    );
}
#[test]
fn a_missing_note_requires_a_second_save() {
    let (_dir, p, mut n) = setup(b"x");
    fs::remove_file(&p).unwrap();
    assert_eq!(n.save().unwrap(), Outside::Missing);
    assert!(!p.exists());
    n.save().unwrap();
    assert_eq!(fs::read(p).unwrap(), b"x");
}
#[test]
fn a_later_non_utf8_version_is_kept_as_a_conflict() {
    let (_dir, p, mut n) = setup(b"old");
    type_first(&mut n, "x");
    fs::write(&p, b"\xde").unwrap();
    let Outside::Conflict { copy } = n.save().unwrap() else {
        panic!()
    };
    assert_eq!(fs::read(copy).unwrap(), b"\xde");
    assert_eq!(fs::read(p).unwrap(), b"xold");
}
#[test]
fn an_outside_edit_can_be_undone() {
    let (_dir, p, mut n) = setup(b"old");
    fs::write(&p, b"new").unwrap();
    assert!(matches!(n.check_disk(), Ok(Outside::Merged(_))));
    assert!(!n.is_dirty());
    n.undo();
    n.save().unwrap();
    assert_eq!(fs::read(p).unwrap(), b"old");
}
#[test]
fn the_first_edit_logs_only_its_changed_range() {
    let (dir, _, mut n) = setup("a\nb\nc\n".as_bytes());
    type_first(&mut n, "x");
    n.settle_journal().unwrap();
    let log = fs::read_to_string(journal(dir.path())).unwrap();
    let change: serde_json::Value = serde_json::from_str(log.lines().nth(1).unwrap()).unwrap();
    assert_eq!(change["removed"], 1);
}
#[test]
fn journal_latency() {
    let (_dir, _, mut n) = setup(
        "A line with **bold** and ə ı ö ğ ş ç İ 👍\n"
            .repeat(9999)
            .as_bytes(),
    );
    let p = Pos { line: 5000, col: 5 };
    let now = std::time::Instant::now();
    n.replace(p, p, "ə");
    let first = now.elapsed();
    let now = std::time::Instant::now();
    n.replace(p, p, "ə");
    let next = now.elapsed();
    eprintln!("first edit with journal {first:?}, following edit {next:?}");
    assert!(n.journal_error().is_none());
}

#[test]
fn undoing_a_merge_survives_a_crash() {
    let (dir, p, mut n) = setup(b"a\nb\nc");
    type_first(&mut n, "x");
    fs::write(&p, b"a\nb\nC").unwrap();
    n.check_disk().unwrap();
    n.undo();
    drop(n);
    let mut n = Note::open(&p, dir.path()).unwrap();
    assert_eq!(n.document().to_bytes(), b"xa\nb\nc");
    n.save().unwrap();
    assert_eq!(fs::read(&p).unwrap(), b"xa\nb\nc");
}

#[test]
fn a_crash_after_the_rename_does_not_repeat_a_saved_edit() {
    let (dir, p, mut n) = setup(b"x");
    type_first(&mut n, "a");
    drop(n);
    fs::write(&p, b"ax").unwrap();
    let n = Note::open(&p, dir.path()).unwrap();
    assert_eq!(n.document().line(0), "ax");
    assert!(!n.is_dirty());
    assert!(!n.recovered());
}

// Windows does not rename a folder with an open file in it.
#[cfg(not(windows))]
#[test]
fn a_journal_survives_the_directory_being_recreated_between_edits() {
    let (dir, p, mut n) = setup(b"x");
    type_first(&mut n, "a");
    n.settle_journal().unwrap();
    fs::rename(dir.path().join("recovery"), dir.path().join("offline")).unwrap();
    type_first(&mut n, "b");
    drop(n);
    assert_eq!(
        Note::open(&p, dir.path()).unwrap().document().line(0),
        "bax"
    );
}

fn archived(state: &Path, marker: &str) -> Vec<Vec<u8>> {
    fs::read_dir(state.join("recovery"))
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().contains(marker))
        .map(|e| fs::read(e.path()).unwrap())
        .collect()
}

#[test]
fn a_bad_header_never_locks_the_note() {
    let (dir, p, mut n) = setup(b"base");
    type_first(&mut n, "a");
    drop(n);
    let log = journal(dir.path());
    for bytes in [b"".as_slice(), b"bad\n", b"{"] {
        fs::write(&log, bytes).unwrap();
        let n = Note::open(&p, dir.path()).unwrap();
        assert_eq!(n.document().line(0), "base");
        assert!(n.recovery_damaged());
        assert!(archived(dir.path(), "damaged").contains(&bytes.to_vec()));
    }
    assert_eq!(archived(dir.path(), "damaged").len(), 3);
}

#[test]
fn damaged_records_keep_every_earlier_edit_through_another_restart() {
    for bad in [
        "{bad}\n",
        "{\"first\":0,\"removed\":999,\"inserted\":[],\"bom\":false}\n",
        "{\"first\":0,\"removed\":1,\"inserted\":[],\"bom\":false}\n",
        "{\"first\":0",
    ] {
        let (dir, p, mut n) = setup(b"base");
        type_first(&mut n, "a");
        type_first(&mut n, "b");
        drop(n);
        let log = journal(dir.path());
        let mut raw = fs::read_to_string(&log).unwrap();
        let later = raw.lines().nth(1).unwrap().to_string();
        raw.push_str(bad);
        if bad.ends_with('\n') {
            raw += &later;
            raw.push('\n')
        }
        fs::write(&log, &raw).unwrap();
        let n = Note::open(&p, dir.path()).unwrap();
        assert!(n.recovered());
        assert!(n.recovery_damaged());
        assert_eq!(n.document().line(0), "babase");
        drop(n);
        assert_eq!(archived(dir.path(), "damaged"), [raw.into_bytes()]);
        let mut n = Note::open(&p, dir.path()).unwrap();
        assert!(!n.recovery_damaged());
        assert_eq!(n.document().line(0), "babase");
        type_first(&mut n, "c");
        drop(n);
        assert_eq!(
            Note::open(&p, dir.path()).unwrap().document().line(0),
            "cbabase"
        );
    }
}

#[test]
fn moving_over_a_leftover_journal_keeps_both_histories() {
    for damaged in [false, true] {
        let (dir, p, mut n) = setup(b"base");
        let to = p.with_file_name("new.md");
        fs::write(&to, "other").unwrap();
        let mut previous = Note::open(&to, dir.path()).unwrap();
        type_first(&mut previous, "before");
        drop(previous);
        let old = journal(dir.path());
        if damaged {
            fs::write(&old, "broken").unwrap()
        }
        let original = fs::read(&old).unwrap();
        fs::remove_file(&to).unwrap();
        type_first(&mut n, "mine");
        fs::rename(&p, &to).unwrap();
        n.moved(&to);
        assert_eq!(n.recovery_damaged(), damaged);
        assert!(n.journal_error().is_none());
        drop(n);
        assert_eq!(
            archived(dir.path(), if damaged { "damaged" } else { "leftover" }),
            [original]
        );
        let mut n = Note::open(&to, dir.path()).unwrap();
        assert_eq!(n.document().line(0), "minebase");
        type_first(&mut n, "X");
        drop(n);
        assert_eq!(
            Note::open(&to, dir.path()).unwrap().document().line(0),
            "Xminebase"
        );
    }
}

#[cfg(target_os = "linux")]
#[test]
fn an_outside_writer_can_finish_after_autosave() {
    for prefix in ["", "one\n"] {
        let (_dir, path, mut note) = setup(b"one\ntwo\n");
        type_first(&mut note, "mine ");
        let mut writer = fs::File::create(&path).unwrap();
        writer.write_all(prefix.as_bytes()).unwrap();
        note.save().unwrap();
        assert!(note.is_dirty());
        assert_eq!(note.document().line(1), "two");
        writer.write_all(b"two\nlast\n").unwrap();
        drop(writer);
        note.save().unwrap();
        assert!(
            fs::read_dir(path.parent().unwrap())
                .unwrap()
                .flatten()
                .any(|e| fs::read_to_string(e.path()).is_ok_and(|s| s.contains("last")))
        );
    }
}

#[test]
fn one_truncated_scalar_does_not_change_the_encoding() {
    let mut bytes = "Şəhər və ölkə 😀\n".as_bytes().to_vec();
    bytes.extend([0xf0, 0x9f]);
    let (_d, _, n) = setup(&bytes);
    assert!(n.read_only());
    assert_eq!(n.document().line(0), "Şəhər və ölkə 😀");
    assert_eq!(n.document().line(1), "�");
}

#[cfg(unix)]
#[test]
fn save_recreates_the_target_of_a_dangling_link() {
    let (dir, target, _) = setup(b"text");
    let path = dir.path().join("link.md");
    std::os::unix::fs::symlink("a.md", &path).unwrap();
    let mut n = Note::open(&path, dir.path()).unwrap();
    type_first(&mut n, "new ");
    fs::remove_file(&target).unwrap();
    assert_eq!(n.save().unwrap(), Outside::Missing);
    n.save().unwrap();
    assert!(path.is_symlink());
    assert_eq!(fs::read(target).unwrap(), b"new text");
}

#[cfg(unix)]
#[test]
fn saving_in_a_locked_folder_preserves_access() {
    use std::os::unix::fs::PermissionsExt;
    let dir = temp();
    let root = dir.path().join("notes");
    fs::create_dir(&root).unwrap();
    let p = root.join("a.md");
    fs::write(&p, "base").unwrap();
    let mut n = Note::open(&p, dir.path()).unwrap();
    type_first(&mut n, "new ");
    fs::set_permissions(&root, fs::Permissions::from_mode(0o555)).unwrap();
    let saved = n.save();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o755)).unwrap();
    saved.unwrap();
    assert_eq!(fs::read(p).unwrap(), b"new base");
}

#[test]
fn conflict_copy_stays_under_the_filename_limit() {
    let (d, p, _) = setup(b"base");
    let path = p.with_file_name("ə".repeat(126) + ".md");
    fs::rename(p, &path).unwrap();
    let mut n = Note::open(&path, d.path()).unwrap();
    type_first(&mut n, "x");
    fs::write(&path, "outside").unwrap();
    let Outside::Conflict { copy } = n.save().unwrap() else {
        panic!()
    };
    assert_eq!(fs::read(copy).unwrap(), b"outside");
}

#[test]
fn unsaved_edits_follow_the_file_even_when_the_name_is_reused() {
    let (d, p, mut note) = setup(b"base");
    type_first(&mut note, "draft ");
    drop(note);
    let to = p.with_file_name("b.md");
    fs::rename(&p, &to).unwrap();
    fs::write(&p, "other").unwrap();
    let mut other = Note::open(&p, d.path()).unwrap();
    assert_eq!(other.document().line(0), "other");
    type_first(&mut other, "new ");
    other.save().unwrap();
    drop(other);
    let moved = Note::open(&to, d.path()).unwrap();
    assert!(moved.recovered());
    assert_eq!(moved.document().line(0), "draft base");
}

#[test]
fn deleted_drafts_are_discoverable_without_the_original_name() {
    let (d, p, mut note) = setup(b"base");
    type_first(&mut note, "old ");
    drop(note);
    fs::remove_file(&p).unwrap();
    fs::write(&p, "").unwrap();
    let other = Note::open(&p, d.path()).unwrap();
    assert_eq!(other.document().line(0), "");
    drop(other);
    assert!(
        Note::recoveries(d.path())
            .unwrap()
            .iter()
            .any(|draft| draft.bytes == b"old base")
    );
}

#[test]
fn two_views_keep_independent_recovery_streams() {
    let (d, p, mut a) = setup(b"a\nb\nc\n");
    let mut b = Note::open(&p, d.path()).unwrap();
    type_first(&mut a, "A");
    let pt = Pos { line: 2, col: 0 };
    b.replace(pt, pt, "B");
    type_first(&mut a, "C");
    drop(a);
    drop(b);
    let n = Note::open(&p, d.path()).unwrap();
    assert_eq!(n.document().to_bytes(), b"CAa\nb\nBc\n");
}

#[test]
fn a_crash_in_a_second_process_does_not_steal_the_first_journal() {
    let (d, _, mut a) = setup(b"x");
    type_first(&mut a, "parent ");
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_crash"))
        .arg(d.path())
        .current_dir(d.path())
        .status()
        .unwrap();
    assert!(!status.success());
    type_first(&mut a, "A");
    drop(a);
    let drafts = Note::recoveries(d.path()).unwrap();
    assert_eq!(drafts.len(), 2);
    assert!(drafts.iter().any(|draft| draft.bytes == b"Aparent x"));
    assert!(
        drafts
            .iter()
            .any(|draft| draft.bytes.starts_with("ə".repeat(1000).as_bytes()))
    );
}

#[test]
fn saved_versions_stay_in_state_when_an_older_writer_wins() {
    let d = temp();
    let folder = d.path().join("folder");
    fs::create_dir(&folder).unwrap();
    let p = folder.join("a.md");
    fs::write(&p, "base").unwrap();
    let mut n = Note::open(&p, d.path()).unwrap();
    for i in 0..10 {
        type_first(&mut n, &i.to_string());
        n.save().unwrap();
    }
    assert_eq!(n.saved_versions().unwrap().len(), 8);
    fs::write(&p, "base plus outside").unwrap();
    n.check_disk().unwrap();
    let saved = n.take_removed_version().unwrap();
    assert!(saved.starts_with(d.path().join("versions")));
    assert_eq!(fs::read(saved).unwrap(), b"9876543210base");
    assert_eq!(n.document().line(0), "base plus outside");
    assert_eq!(fs::read(p).unwrap(), b"base plus outside");
}

#[test]
fn redo_and_selection_follow_two_separate_outside_edits() {
    let (_dir, p, mut n) = setup(b"a\nb\nc\n");
    let point = Pos { line: 1, col: 1 };
    n.replace(point, point, "x");
    n.undo();
    fs::write(&p, b"new\na\nb\nC\n").unwrap();
    n.check_disk().unwrap();
    assert_eq!(n.disk_changes().len(), 2);
    assert_eq!(n.map_position(point), Pos { line: 2, col: 1 });
    n.redo().unwrap();
    assert_eq!(n.document().to_bytes(), b"new\na\nbx\nC\n");
    n.undo();
    n.undo();
    n.redo();
    n.redo();
    assert_eq!(n.document().to_bytes(), b"new\na\nbx\nC\n");
}

#[test]
fn concurrent_saves_do_not_publish_another_views_staging_file() {
    use std::sync::{Arc, Barrier};
    for _ in 0..8 {
        let (d, path, a) = setup(b"one\ntwo\nthree\n");
        let b = Note::open(&path, d.path()).unwrap();
        let start = Arc::new(Barrier::new(2));
        let handles = [(a, 0, "A"), (b, 2, "B")].map(|(mut note, line, text)| {
            let start = Arc::clone(&start);
            thread::spawn(move || {
                let pos = Pos { line, col: 0 };
                note.replace(pos, pos, text);
                start.wait();
                assert!(!matches!(note.save().unwrap(), Outside::Conflict { .. }));
                note
            })
        });
        // Retry once both writers have released their locks, regardless
        // of how long the first fsync took.
        for mut note in handles.map(|h| h.join().unwrap()) {
            if note.is_dirty() {
                assert!(!matches!(note.save().unwrap(), Outside::Conflict { .. }));
            }
            assert!(!note.is_dirty());
        }
        assert_eq!(fs::read(path).unwrap(), b"Aone\ntwo\nBthree\n");
    }
}

#[cfg(unix)]
#[test]
fn failed_retries_share_one_copy() {
    use std::os::unix::fs::PermissionsExt;
    let d = temp();
    let sub = d.path().join("locked");
    fs::create_dir(&sub).unwrap();
    let file = sub.join("real.md");
    let link = d.path().join("note.md");
    fs::write(&file, "base").unwrap();
    std::os::unix::fs::symlink(&file, &link).unwrap();
    let mut n = Note::open(&link, d.path()).unwrap();
    type_first(&mut n, "mine ");
    fs::write(&file, "theirs").unwrap();
    fs::set_permissions(&sub, fs::Permissions::from_mode(0o555)).unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o444)).unwrap();
    for _ in 0..5 {
        let _ = n.save();
    }
    fs::set_permissions(&sub, fs::Permissions::from_mode(0o755)).unwrap();
    let copies = fs::read_dir(d.path())
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().contains("outside change"))
        .count();
    assert_eq!(copies, 1);
}

#[cfg(target_os = "linux")]
#[test]
fn reopening_a_draft_ignores_a_half_written_file() {
    let (dir, p, mut n) = setup(b"one\ntwo\nthree\n");
    type_first(&mut n, "my ");
    drop(n);
    let mut writer = fs::File::create(&p).unwrap();
    writer.write_all(b"one\n").unwrap();
    let mut n = Note::open(&p, dir.path()).unwrap();
    assert_eq!(n.document().to_bytes(), b"my one\ntwo\nthree\n");
    writer.write_all(b"two\nthree\nfour\n").unwrap();
    drop(writer);
    n.save().unwrap();
    assert_eq!(fs::read(p).unwrap(), b"my one\ntwo\nthree\nfour\n");
}

#[test]
fn a_history_error_does_not_hide_a_conflict_or_skip_the_snapshot() {
    let (dir, p, mut n) = setup(b"base");
    type_first(&mut n, "my ");
    fs::write(&p, "outside").unwrap();
    let blocked = dir.path().join("versions");
    fs::write(&blocked, "occupied").unwrap();
    let Outside::Conflict { copy } = n.save().unwrap() else {
        panic!()
    };
    assert_eq!(fs::read(copy).unwrap(), b"outside");
    assert!(n.journal_error().is_some());
    fs::remove_file(blocked).unwrap();
    n.save().unwrap();
    assert!(n.journal_error().is_none());
    assert_eq!(fs::read(&p).unwrap(), b"my base");
    assert_eq!(
        fs::read(&n.saved_versions().unwrap()[0]).unwrap(),
        b"my base"
    );
}

#[test]
fn drafts_follow_repeated_renames_from_the_same_filename() {
    let (d, p, mut note) = setup(b"first");
    for name in ["first", "second"] {
        type_first(&mut note, "draft ");
        drop(note);
        fs::rename(&p, p.with_file_name(format!("{name}.md"))).unwrap();
        fs::write(&p, if name == "first" { "second" } else { "third" }).unwrap();
        note = Note::open(&p, d.path()).unwrap();
        assert!(!note.recovered());
    }
    for name in ["second", "first"] {
        let other = Note::open(&p.with_file_name(format!("{name}.md")), d.path()).unwrap();
        assert_eq!(other.document().line(0), format!("draft {name}"));
    }
}

#[cfg(unix)]
#[test]
fn a_note_is_saved_even_without_room_for_its_version() {
    use std::os::unix::fs::PermissionsExt;
    let (dir, p, mut n) = setup(b"one\ntwo\n");
    type_first(&mut n, "a ");
    n.save().unwrap();
    let versions = dir.path().join("versions");
    let mode = |bits| fs::set_permissions(&versions, fs::Permissions::from_mode(bits)).unwrap();
    mode(0o000);
    type_first(&mut n, "b ");
    n.save().unwrap();
    assert!(!n.is_dirty() && n.journal_error().is_some());
    assert_eq!(fs::read(&p).unwrap(), b"b a one\ntwo\n");
    // Another program must not take text out that would be gone for good.
    type_first(&mut n, "c ");
    fs::write(&p, "b a one\n").unwrap();
    let Outside::Conflict { copy } = n.save().unwrap() else {
        panic!()
    };
    assert_eq!(n.document().to_bytes(), b"c b a one\ntwo\n");
    assert_eq!(fs::read(copy).unwrap(), b"b a one\n");
    mode(0o755);
    n.save().unwrap();
    assert!(n.journal_error().is_none());
    assert_eq!(
        fs::read(&n.saved_versions().unwrap()[0]).unwrap(),
        b"c b a one\ntwo\n"
    );
}

// Typing goes on while the offer to bring the text back is on the screen.
#[test]
fn removed_text_comes_back_beside_newer_text() {
    let at = |line, col| Pos { line, col };
    for (typed, wanted) in [
        ((1, 6, " EXTRA"), "mine base\nsecond EXTRA\noutside\n"),
        ((0, 4, " EXTRA"), "mine base\nbase EXTRA\nsecond\noutside\n"),
        ((2, 0, "x\n"), "mine base\nsecond\nx\noutside\n"),
        ((0, 0, ""), "mine base\nsecond\noutside\n"),
    ] {
        let (_d, p, mut n) = setup(b"base\nsecond\n");
        n.replace(at(0, 0), at(0, 0), "mine ");
        n.save().unwrap();
        fs::write(&p, "base\nsecond\noutside\n").unwrap();
        n.check_disk().unwrap();
        let version = n.take_removed_version().unwrap();
        let (line, col, text) = typed;
        n.replace(at(line, col), at(line, col), text);
        let before = n.document().to_bytes();
        n.bring_back(&version).unwrap().unwrap();
        assert_eq!(String::from_utf8(n.document().to_bytes()).unwrap(), wanted);
        n.undo().unwrap();
        assert_eq!(n.document().to_bytes(), before);
        n.redo().unwrap();
        n.save().unwrap();
        assert_eq!(fs::read_to_string(&p).unwrap(), wanted);
    }
}
