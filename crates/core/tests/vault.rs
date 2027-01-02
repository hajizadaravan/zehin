// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

mod support;
use std::{
    fs,
    path::Path,
    sync::mpsc,
    time::{Duration, Instant},
};
use support::temp;
use zehin_core::*;
fn root() -> &'static Path {
    Path::new("")
}

#[test]
fn order_is_natural() {
    let dir = temp();
    let p = dir.path();
    for name in ["Zal", "Çay", "Ədəd", "10", "2"] {
        fs::write(p.join(format!("{name}.md")), []).unwrap()
    }
    fs::create_dir(p.join("Zoo")).unwrap();
    fs::write(p.join("Zoo/a.md"), []).unwrap();
    let v = Vault::open(p).unwrap();
    assert_eq!(
        v.entries()
            .iter()
            .map(|e| (e.name.as_str(), e.depth))
            .collect::<Vec<_>>(),
        [
            ("Zoo", 0),
            ("a", 1),
            ("2", 0),
            ("10", 0),
            ("Çay", 0),
            ("Ədəd", 0),
            ("Zal", 0)
        ]
    );
}
#[test]
fn nothing_is_overwritten() {
    let dir = temp();
    let p = dir.path();
    let mut v = Vault::open(p).unwrap();
    let a = v.new_note(root(), "Adsız").unwrap();
    fs::write(p.join(&a), "one").unwrap();
    assert_eq!(
        v.new_note(root(), "Adsız").unwrap(),
        Path::new("Adsız 2.md")
    );
    let b = v.new_note(root(), "b").unwrap();
    fs::write(p.join(&b), "two").unwrap();
    assert!(v.rename(&b, "Adsız").is_err());
    let sub = v.new_folder(root(), "D").unwrap();
    let sub_note = v.new_note(&sub, "Adsız").unwrap();
    fs::write(p.join(&sub_note), "three").unwrap();
    assert!(v.move_to(&a, &sub).is_err());
    let item = v.trash(&a).unwrap();
    fs::write(p.join(&a), "four").unwrap();
    let restored = v.restore(&item.id).unwrap();
    for (path, expected) in [
        (a, "four"),
        (b, "two"),
        (sub_note, "three"),
        (restored, "one"),
    ] {
        assert_eq!(fs::read_to_string(p.join(path)).unwrap(), expected);
    }
}
#[test]
fn case_only_rename_works() {
    let dir = temp();
    let mut v = Vault::open(dir.path()).unwrap();
    let a = v.new_note(root(), "Zal").unwrap();
    assert_eq!(v.rename(&a, "zal").unwrap(), Path::new("zal.md"));
    assert_eq!(v.entries()[0].name, "zal");
}
#[test]
fn restore_brings_back_a_missing_folder() {
    let dir = temp();
    let mut v = Vault::open(dir.path()).unwrap();
    let sub = v.new_folder(root(), "A").unwrap();
    let note = v.new_note(&sub, "B").unwrap();
    let deleted = v.trash(&note).unwrap();
    fs::remove_dir(dir.path().join("A")).unwrap();
    let mut v = Vault::open(dir.path()).unwrap();
    assert_eq!(v.trashed(), std::slice::from_ref(&deleted));
    assert_eq!(v.restore(&deleted.id).unwrap(), note);
    assert!(dir.path().join(note).exists());
    assert!(v.trashed().is_empty());
}
#[test]
fn hidden_and_other_files_are_not_listed() {
    let dir = temp();
    let p = dir.path();
    fs::create_dir(p.join(".git")).unwrap();
    for name in [".git/a.md", "other.png", ".a.md", "a.MD"] {
        fs::write(p.join(name), []).unwrap();
    }
    let mut v = Vault::open(p).unwrap();
    assert_eq!(v.entries().len(), 1);
    assert_eq!(v.entries()[0].name, "a");
    assert!(!v.refresh().unwrap());
    fs::write(p.join("b.md"), []).unwrap();
    assert!(v.refresh().unwrap());
}
#[test]
fn invalid_names_are_rejected() {
    let dir = temp();
    let v = Vault::open(dir.path()).unwrap();
    assert_eq!(v.check_name(root(), ""), Err(NameError::Empty));
    for name in [
        "..", ".hidden", "/", "a\\b", "a\rb", "name.", "name ", "*", "<a>", "a:", "a|b", "?",
        "CON", "con.txt", "lpt9", "COM¹", "NUL", "PRN", "aux",
    ] {
        assert_eq!(
            v.check_name(root(), name),
            Err(NameError::Reserved),
            "{name}"
        );
    }
}
#[cfg(unix)]
#[test]
fn a_symlink_loop_ends() {
    use std::os::unix::fs::symlink;
    let dir = temp();
    let p = dir.path();
    symlink(p, p.join("loop")).unwrap();
    let mut v = Vault::open(p).unwrap();
    assert!(v.entries().is_empty());
    assert!(v.new_note(Path::new("loop"), "x").is_err());
}
#[test]
fn ten_thousand_notes_list_quickly() {
    let dir = temp();
    for i in 0..10000 {
        fs::File::create(dir.path().join(format!("Səhifə {i}.md"))).unwrap();
    }
    let now = Instant::now();
    let v = Vault::open(dir.path()).unwrap();
    let elapsed = now.elapsed();
    eprintln!("listing {elapsed:?}");
    assert_eq!(v.entries().len(), 10000);
    if !cfg!(debug_assertions) {
        assert!(elapsed < Duration::from_millis(300))
    }
}
#[test]
fn fold_examples() {
    assert_eq!(fold("Ödəniş İSTANBUL ışıq"), "odenis istanbul isiq");
}
#[test]
fn watch_reports_a_rename_from_outside() {
    let dir = temp();
    let a = dir.path().join("a.md");
    let b = dir.path().join("b.md");
    fs::write(&a, "x").unwrap();
    let (send, recv) = mpsc::channel();
    let _watch = watch(dir.path(), move |paths| send.send(paths).unwrap()).unwrap();
    fs::rename(&a, &b).unwrap();
    let seen = recv.recv_timeout(Duration::from_secs(2)).unwrap();
    assert!(seen.contains(&b), "{seen:?}");
}
#[test]
fn trashed_directories_are_restored_intact_or_erased_explicitly() {
    let dir = temp();
    let mut v = Vault::open(dir.path()).unwrap();
    let folder = v.new_folder(root(), "A").unwrap();
    let note = v.new_note(&folder, "x").unwrap();
    let item = v.trash(&folder).unwrap();
    assert!(!dir.path().join(&note).exists());
    v.restore(&item.id).unwrap();
    assert!(dir.path().join(&note).exists());
    let item = v.trash(&folder).unwrap();
    v.erase(&item.id).unwrap();
    assert!(v.trashed().is_empty());
}
#[test]
fn paths_cannot_escape_or_erase_an_untracked_file() {
    let dir = temp();
    let mut v = Vault::open(dir.path()).unwrap();
    let a = v.new_note(root(), "a").unwrap();
    assert!(v.new_folder(Path::new(".."), "escape").is_err());
    assert!(v.new_note(dir.path(), "x").is_err());
    assert!(v.erase("../a.md").is_err());
    assert!(v.trash(Path::new(".")).is_err());
    assert!(dir.path().join(a).is_file());
}
#[test]
fn a_broken_index_does_not_hide_a_second_note() {
    let dir = temp();
    let mut v = Vault::open(dir.path()).unwrap();
    let a = v.new_note(root(), "a").unwrap();
    let b = v.new_note(root(), "b").unwrap();
    v.trash(&a).unwrap();
    let index = dir.path().join(".zehin/trash.json");
    fs::write(&index, b"{").unwrap();
    assert_eq!(v.trashed()[0].name, "a");
    assert_eq!(
        fs::read(index.with_file_name("trash.json.damaged")).unwrap(),
        b"{"
    );
    v.trash(&b).unwrap();
    assert_eq!(v.trashed().len(), 2);
    for entry in v.trashed() {
        v.restore(&entry.id).unwrap();
    }
    assert!(dir.path().join(&a).exists());
    assert!(dir.path().join(&b).exists());
}

#[test]
fn a_file_created_after_refresh_wins_the_name() {
    let dir = temp();
    let mut v = Vault::open(dir.path()).unwrap();
    let p = v.new_note(root(), "a").unwrap();
    fs::write(dir.path().join(&p), "mine").unwrap();
    let other = dir.path().join("b.md");
    fs::write(&other, "theirs").unwrap();
    assert_eq!(v.check_name(root(), "b"), Err(NameError::Taken));
    assert!(v.rename(&p, "b").is_err());
    assert_eq!(fs::read_to_string(other).unwrap(), "theirs");
    assert_eq!(fs::read_to_string(dir.path().join(&p)).unwrap(), "mine");
}

#[test]
fn dot_denotes_the_root_for_new_notes() {
    let dir = temp();
    let mut v = Vault::open(dir.path()).unwrap();
    let p = v.new_note(Path::new("."), "a").unwrap();
    assert_eq!(p, Path::new("a.md"));
}

#[cfg(unix)]
#[test]
fn restore_does_not_follow_a_substituted_folder() {
    use std::os::unix::fs::symlink;
    let dir = temp();
    let outside = temp();
    let mut v = Vault::open(dir.path()).unwrap();
    let sub = v.new_folder(root(), "A").unwrap();
    let p = v.new_note(&sub, "a").unwrap();
    let item = v.trash(&p).unwrap();
    fs::remove_dir(dir.path().join("A")).unwrap();
    symlink(outside.path(), dir.path().join("A")).unwrap();
    assert!(v.restore(&item.id).is_err());
    assert!(!outside.path().join("a.md").exists());
    assert_eq!(v.trashed(), [item]);
}

#[cfg(unix)]
#[test]
fn a_linked_trash_index_cannot_replace_a_note() {
    use std::os::unix::fs::symlink;
    let dir = temp();
    let p = dir.path();
    let mut v = Vault::open(p).unwrap();
    let a = v.new_note(root(), "a").unwrap();
    fs::write(p.join(&a), "[]").unwrap();
    fs::create_dir(p.join(".zehin")).unwrap();
    symlink(p.join(&a), p.join(".zehin/trash.json")).unwrap();
    assert!(v.trash(&a).is_err());
    assert_eq!(fs::read_to_string(p.join(&a)).unwrap(), "[]");
}

#[cfg(unix)]
#[test]
fn unreadable_subfolders_stay_visible_and_do_not_hide_their_neighbors() {
    use std::os::unix::fs::PermissionsExt;
    let dir = temp();
    let root = dir.path();
    let private = root.join("private");
    fs::create_dir(&private).unwrap();
    fs::write(private.join("secret.md"), "x").unwrap();
    fs::write(root.join("visible.md"), "x").unwrap();
    fs::set_permissions(&private, fs::Permissions::from_mode(0o000)).unwrap();
    let result = Vault::open(root);
    let locked = fs::read_dir(&private).is_err();
    fs::set_permissions(&private, fs::Permissions::from_mode(0o700)).unwrap();
    let mut vault = result.unwrap();
    if locked {
        assert_eq!(
            vault
                .entries()
                .iter()
                .map(|e| e.name.as_str())
                .collect::<Vec<_>>(),
            ["private", "visible"]
        );
        assert!(vault.entries()[0].is_dir);
        assert!(vault.refresh().unwrap());
    }
    assert_eq!(vault.entries().len(), 3);
    fs::set_permissions(&private, fs::Permissions::from_mode(0o000)).unwrap();
    let second = vault.refresh();
    fs::set_permissions(&private, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(second.unwrap(), locked);
}

#[test]
fn losing_the_root_preserves_the_previous_listing() {
    let dir = temp();
    let root = dir.path().join("root");
    fs::create_dir(&root).unwrap();
    fs::write(root.join("a.md"), "x").unwrap();
    let mut v = Vault::open(&root).unwrap();
    fs::rename(&root, dir.path().join("offline")).unwrap();
    assert!(v.refresh().is_err());
    assert_eq!(v.entries()[0].name, "a");
    assert!(Vault::open(&root).is_err());
}

#[test]
fn names_are_readable_even_without_an_index() {
    let dir = temp();
    let p = dir.path();
    let mut v = Vault::open(p).unwrap();
    for text in ["one", "two"] {
        let note = v.new_note(root(), "Şəki").unwrap();
        fs::write(p.join(&note), text).unwrap();
        v.trash(&note).unwrap();
    }
    assert_eq!(fs::read_to_string(p.join(".trash/Şəki.md")).unwrap(), "one");
    assert_eq!(
        fs::read_to_string(p.join(".trash/Şəki 2.md")).unwrap(),
        "two"
    );
    fs::remove_file(p.join(".zehin/trash.json")).unwrap();
    for item in v.trashed() {
        v.restore(&item.id).unwrap();
    }
    assert_eq!(fs::read_to_string(p.join("Şəki.md")).unwrap(), "one");
    assert_eq!(fs::read_to_string(p.join("Şəki 2.md")).unwrap(), "two");
}

#[test]
fn files_trashed_elsewhere_are_restored_to_the_root() {
    let dir = temp();
    let p = dir.path();
    fs::create_dir(p.join(".trash")).unwrap();
    fs::write(p.join(".trash/Unudulmuş.md"), "other").unwrap();
    fs::write(p.join("Unudulmuş.md"), "keep").unwrap();
    let mut v = Vault::open(p).unwrap();
    let items = v.trashed();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].name, "Unudulmuş");
    assert_eq!(items[0].from, Path::new("Unudulmuş.md"));
    let path = v.restore(&items[0].id).unwrap();
    assert_eq!(path, Path::new("Unudulmuş 2.md"));
    assert_eq!(fs::read(p.join(path)).unwrap(), b"other");
    assert_eq!(fs::read(p.join("Unudulmuş.md")).unwrap(), b"keep");
}

#[test]
fn the_old_hexadecimal_layout_still_restores_to_its_folder() {
    let dir = temp();
    let p = dir.path();
    fs::create_dir(p.join(".trash")).unwrap();
    fs::create_dir(p.join(".zehin")).unwrap();
    fs::write(p.join(".trash/123abc"), "old").unwrap();
    let item = Trashed {
        id: "123abc".into(),
        from: "sub/file.md".into(),
        name: "file".into(),
        deleted: std::time::UNIX_EPOCH,
    };
    fs::write(
        p.join(".zehin/trash.json"),
        serde_json::to_vec(&[item]).unwrap(),
    )
    .unwrap();
    let mut v = Vault::open(p).unwrap();
    let restored = v.restore("123abc").unwrap();
    assert_eq!(restored, Path::new("sub/file.md"));
    assert_eq!(fs::read(p.join(restored)).unwrap(), b"old");
}

#[test]
fn forged_trash_metadata_cannot_choose_a_file_to_erase() {
    let dir = temp();
    let p = dir.path();
    fs::create_dir(p.join(".trash")).unwrap();
    fs::create_dir(p.join(".zehin")).unwrap();
    fs::write(p.join("keep.md"), "keep").unwrap();
    let mut v = Vault::open(p).unwrap();
    for path in ["../keep.md", "..", ".", "/"] {
        let row = serde_json::json!({"id":"aa","stored":path,"name":"a","from":"a.md","deleted":std::time::UNIX_EPOCH});
        fs::write(
            p.join(".zehin/trash.json"),
            serde_json::to_vec(&[row]).unwrap(),
        )
        .unwrap();
        assert!(v.erase("aa").is_err());
        assert_eq!(fs::read(p.join("keep.md")).unwrap(), b"keep");
    }
}

#[cfg(unix)]
#[test]
fn erase_cannot_follow_a_link_out_of_trash() {
    use std::os::unix::fs::symlink;
    let dir = temp();
    let elsewhere = temp();
    let p = dir.path();
    let trash = p.join(".trash");
    fs::create_dir_all(trash.join("folder")).unwrap();
    fs::write(elsewhere.path().join("a.md"), "keep").unwrap();
    symlink(elsewhere.path(), trash.join("folder/link")).unwrap();
    let mut v = Vault::open(p).unwrap();
    v.erase(&v.trashed()[0].id).unwrap();
    assert_eq!(fs::read(elsewhere.path().join("a.md")).unwrap(), b"keep");
    fs::write(trash.join("a.md"), "remove").unwrap();
    let item = v.trashed().pop().unwrap();
    fs::rename(&trash, p.join("previous")).unwrap();
    symlink(elsewhere.path(), &trash).unwrap();
    assert!(v.erase(&item.id).is_err());
    assert_eq!(fs::read(elsewhere.path().join("a.md")).unwrap(), b"keep");
}

#[test]
fn deleting_with_a_broken_index_never_replaces_an_older_backup() {
    let dir = temp();
    let p = dir.path();
    let mut v = Vault::open(p).unwrap();
    let a = v.new_note(root(), "a").unwrap();
    let b = v.new_note(root(), "b").unwrap();
    v.trash(&a).unwrap();
    let state = p.join(".zehin");
    fs::write(state.join("trash.json.damaged"), "first").unwrap();
    fs::write(state.join("trash.json"), "second").unwrap();
    v.trash(&b).unwrap();
    assert_eq!(v.trashed().len(), 2);
    assert_eq!(
        fs::read(state.join("trash.json.damaged")).unwrap(),
        b"first"
    );
    assert_eq!(
        fs::read(state.join("trash.json.damaged.2")).unwrap(),
        b"second"
    );
}

#[test]
fn folder_and_note_can_share_a_title() {
    let d = temp();
    let mut v = Vault::open(d.path()).unwrap();
    let sub = v.new_folder(root(), "Archive").unwrap();
    v.new_folder(&sub, "Project").unwrap();
    v.new_folder(root(), "Project").unwrap();
    let note = v.new_note(root(), "Project").unwrap();
    assert_eq!(note, Path::new("Project.md"));
    let to = v.move_to(&note, &sub).unwrap();
    assert_eq!(to, Path::new("Archive/Project.md"));
    let item = v.trash(&to).unwrap();
    assert_eq!(v.restore(&item.id).unwrap(), to);
    // Windows and macOS take "project" and "Project" for one name.
    let distinct = !d.path().join("ARCHIVE").exists();
    assert_eq!(v.check_name(&sub, "project").is_ok(), distinct);
}

#[cfg(unix)]
#[test]
fn non_unicode_paths_round_trip_through_trash() {
    use std::os::unix::ffi::OsStrExt;
    let d = temp();
    let path = Path::new(std::ffi::OsStr::from_bytes(b"\xde\xff.md"));
    fs::write(d.path().join(path), "x").unwrap();
    let mut v = Vault::open(d.path()).unwrap();
    let item = v.trash(path).unwrap();
    let mut v = Vault::open(d.path()).unwrap();
    assert_eq!(v.restore(&item.id).unwrap(), path);
}

#[test]
fn restore_limits_the_byte_length_after_numbering() {
    let d = temp();
    let mut v = Vault::open(d.path()).unwrap();
    let title = "ə".repeat(126);
    let path = v.new_note(root(), &title).unwrap();
    let item = v.trash(&path).unwrap();
    v.new_note(root(), &title).unwrap();
    let restored = v.restore(&item.id).unwrap();
    assert_ne!(restored, path);
    assert!(restored.as_os_str().len() <= 255);
}

#[cfg(unix)]
#[test]
fn relative_links_keep_their_target_across_moves() {
    use std::os::unix::fs::symlink;
    let d = temp();
    let other = temp();
    let dir = d.path();
    fs::write(dir.join("target.md"), "x").unwrap();
    fs::write(other.path().join("shared.md"), "outside").unwrap();
    symlink(other.path(), dir.join("S")).unwrap();
    symlink("target.md", dir.join("link.md")).unwrap();
    let mut v = Vault::open(dir).unwrap();
    assert!(
        v.entries()
            .iter()
            .any(|e| e.path == Path::new("S/shared.md"))
    );
    let sub = v.new_folder(root(), "sub").unwrap();
    let to = v.move_to(Path::new("link.md"), &sub).unwrap();
    assert_eq!(fs::read(dir.join(&to)).unwrap(), b"x");
    let item = v.trash(&to).unwrap();
    let restored = v.restore(&item.id).unwrap();
    assert_eq!(fs::read(dir.join(restored)).unwrap(), b"x");
}

#[test]
fn windows_trash_paths_restore_in_their_folder() {
    let dir = temp();
    let root = dir.path();
    fs::create_dir(root.join(".trash")).unwrap();
    fs::create_dir(root.join(".zehin")).unwrap();
    fs::write(root.join(".trash/ab"), "x").unwrap();
    fs::write(root.join(".zehin/trash.json"),r#"[{"id":"ab","name":"a","from":"Work\\a.md","deleted":{"secs_since_epoch":1,"nanos_since_epoch":0}}]"#).unwrap();
    let mut v = Vault::open(root).unwrap();
    assert_eq!(v.restore("ab").unwrap(), Path::new("Work/a.md"));
}

#[test]
fn a_hidden_folder_hides_what_is_in_it() {
    let root = temp();
    fs::create_dir_all(root.path().join("Gizli/İç")).unwrap();
    fs::create_dir(root.path().join("Gizlin")).unwrap();
    for path in ["Gizli/a.md", "Gizli/İç/b.md", "Gizlin/c.md", "d.md"] {
        fs::write(root.path().join(path), "x").unwrap();
    }
    let mut vault = Vault::open(root.path()).unwrap();
    let hidden = |vault: &Vault| {
        for e in vault.entries() {
            assert_eq!(e.hidden, zehin_core::hidden(root.path(), &e.path));
        }
        let names = vault.entries().iter().filter(|e| e.hidden);
        names.map(|e| e.name.clone()).collect::<Vec<_>>().join(" ")
    };
    assert_eq!(hidden(&vault), "");
    assert!(vault.hide(Path::new("d.md"), true).is_err());
    assert!(vault.hide(Path::new(""), true).is_err());
    for _ in 0..2 {
        vault.hide(Path::new("Gizli"), true).unwrap();
        assert_eq!(hidden(&vault), "Gizli İç b a");
    }
    // It keeps its mark on the way, also through the trash.
    vault.rename(Path::new("Gizli"), "Şəxsi").unwrap();
    assert_eq!(hidden(&vault), "Şəxsi İç b a");
    let item = vault.trash(Path::new("Şəxsi")).unwrap();
    assert_eq!(hidden(&vault), "");
    vault.restore(&item.id).unwrap();
    assert_eq!(hidden(&vault), "Şəxsi İç b a");
    for _ in 0..2 {
        vault.hide(Path::new("Şəxsi"), false).unwrap();
        assert_eq!(hidden(&vault), "");
    }
}
