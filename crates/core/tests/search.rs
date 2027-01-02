// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

mod support;
use std::{
    cell::Cell,
    fs,
    path::Path,
    process::Command,
    time::{Duration, UNIX_EPOCH},
};
use support::temp;
use zehin_core::search::{Index, Results};

fn write(root: &Path, path: &str, text: &str) {
    let file = root.join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, text).unwrap();
}

fn read(root: &Path, state: &Path) -> Index {
    let mut index = Index::new(root, state);
    index.refresh(|| false).unwrap();
    index
}

fn search(index: &mut Index, q: &str) -> Results {
    index.search(q, &Default::default(), || false).unwrap()
}

#[test]
fn prefixes_phrases_and_original_columns() {
    let (root, state) = (temp(), temp());
    let text = "\u{feff}🎈 ƏıÖĞŞÇ o\u{308}lçü\r\nserverin ünvanı\nwebserver\nSERVERIN  ünvanı";
    write(root.path(), "MƏN.md", text);
    let mut index = read(root.path(), state.path());
    let result = search(&mut index, "men eIogsc o server");
    assert_eq!(result.notes, 1);
    assert_eq!(result.lines, 3);
    assert_eq!(result.row(0).unwrap().marks, [0, 3]);
    assert_eq!(result.row(1).unwrap().marks, [3, 9, 10, 12]);
    assert_eq!(result.row(2).unwrap().marks, [0, 6]);
    assert_eq!(result.row(3).unwrap().line, Some(3));
    assert_eq!(search(&mut index, "🎈").row(1).unwrap().marks, [0, 2]);
    assert_eq!(search(&mut index, "men \"serverin unvani\"").lines, 1);
    assert_eq!(
        search(&mut index, "\"verin  u\"").row(1).unwrap().marks,
        [3, 11]
    );
    assert_eq!(search(&mut index, "server missing").notes, 0);
    assert_eq!(search(&mut index, "verin").notes, 0);
}

#[test]
fn ranking_and_more() {
    let (root, state) = (temp(), temp());
    for (i, (name, text)) in [
        ("Tea.md", ""),
        ("heading.md", "# tea"),
        ("a.md", "tea"),
        ("b.md", "tea\ntea\ntea\ntea\ntea"),
    ]
    .into_iter()
    .enumerate()
    {
        write(root.path(), name, text);
        fs::File::options()
            .write(true)
            .open(root.path().join(name))
            .unwrap()
            .set_modified(UNIX_EPOCH + Duration::from_secs(1700000000 + i as u64))
            .unwrap();
    }
    let mut index = read(root.path(), state.path());
    let results = search(&mut index, "tea");
    assert_eq!(
        results
            .rows()
            .filter(|r| r.line.is_none())
            .map(|r| r.path)
            .collect::<Vec<_>>(),
        ["Tea.md", "heading.md", "b.md", "a.md"]
    );
    assert_eq!(results.lines, 7);
    assert_eq!(results.row(6).unwrap().more, 2);
    let expanded = index
        .search("tea", &["b.md".to_owned()].into(), || false)
        .unwrap();
    assert_eq!(expanded.rows().len(), 11);
    assert!(expanded.rows().all(|r| r.more == 0));
}

#[test]
fn only_clickable_links_and_no_self_links() {
    let (root, state) = (temp(), temp());
    let p = root.path();
    write(p, "Folder/İşıq.md", "[[İşıq]]");
    write(p, "C# notes.md", "");
    write(
        p,
        "Other/From.md",
        "🎈 [[İşıq]] [[Folder/İşıq|text]]\n[[İşıq#heading]]\n![[İşıq]]\n[text](../Folder/İşıq.md)\n[encoded](../Folder/%C4%B0%C5%9F%C4%B1q.md#heading)\n`[[İşıq]]`\n```\n[[İşıq]]\n```\n[[C# notes]]\n[else](https://site/İşıq.md)",
    );
    let mut index = read(p, state.path());
    let links = index.links("Folder/İşıq.md", || false).unwrap();
    assert_eq!(links.notes, 1);
    assert_eq!(links.lines, 5);
    assert_eq!(links.row(1).unwrap().marks, [5, 9, 26, 30]);
    assert_eq!(links.row(5).unwrap().marks, [1, 8]);
    assert_eq!(index.links("C# notes.md", || false).unwrap().lines, 1);
}

#[test]
fn names_are_resolved_again_after_moves_and_deletions() {
    let (root, state) = (temp(), temp());
    let p = root.path();
    write(p, "Site/from.md", "[[Plan]]\n[here](Plan.md)");
    write(p, "Site/Plan.md", "");
    write(p, ".trash/a.md", "hidden [[Plan]]");
    write(p, ".dot.md", "hidden [[Plan]]");
    let mut index = read(p, state.path());
    let count = |idx: &mut Index, path: &str| idx.links(path, || false).unwrap().lines;
    assert_eq!(search(&mut index, "hidden").notes, 0);
    assert_eq!(count(&mut index, "Site/Plan.md"), 2);
    write(p, "Plan.md", "");
    index.refresh(|| false).unwrap();
    assert_eq!(count(&mut index, "Plan.md"), 1);
    assert_eq!(count(&mut index, "Site/Plan.md"), 1);
    fs::rename(p.join("Plan.md"), p.join("Next.md")).unwrap();
    index.refresh(|| false).unwrap();
    assert_eq!(count(&mut index, "Site/Plan.md"), 2);
    fs::rename(p.join("Site/Plan.md"), p.join("Plan.md")).unwrap();
    index.refresh(|| false).unwrap();
    assert_eq!(count(&mut index, "Plan.md"), 2);
    fs::remove_file(p.join("Plan.md")).unwrap();
    index.refresh(|| false).unwrap();
    assert_eq!(count(&mut index, "Plan.md"), 0);
}

#[test]
fn damaged_cache_and_a_same_length_outside_write() {
    let (root, state) = (temp(), temp());
    let p = root.path();
    write(p, "a.md", "before");
    drop(read(p, state.path()));
    let folder = fs::read_dir(state.path())
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let file = fs::read_dir(&folder)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let mut bytes = fs::read(&file).unwrap();
    bytes[0] ^= 1;
    fs::write(&file, bytes).unwrap();
    let mut index = read(p, state.path());
    assert_eq!(search(&mut index, "before").notes, 1);
    drop(index);
    fs::write(&file, b"bad").unwrap();
    let mut index = read(p, state.path());
    assert_eq!(search(&mut index, "before").notes, 1);
    fs::write(&file, b"broken while open").unwrap();
    assert_eq!(search(&mut index, "before").notes, 1);
    // Nothing outside shows this damage, only reading does.
    let before = fs::metadata(&file).unwrap();
    fs::write(&file, vec![0xff; before.len() as usize]).unwrap();
    fs::File::options()
        .write(true)
        .open(&file)
        .unwrap()
        .set_modified(before.modified().unwrap())
        .unwrap();
    assert_eq!(search(&mut index, "before").notes, 1);
    // Windows gives two writes within a few milliseconds the same time.
    std::thread::sleep(std::time::Duration::from_millis(50));
    write(p, "a.md", "second");
    index.refresh(|| false).unwrap();
    assert_eq!(search(&mut index, "before").notes, 0);
    assert_eq!(search(&mut index, "second").notes, 1);
    assert_eq!(fs::read_dir(p).unwrap().count(), 1);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for path in [folder, file] {
            assert_eq!(fs::metadata(path).unwrap().permissions().mode() & 0o077, 0);
        }
    }
}

#[test]
fn two_processes_share_the_cache() {
    if let Some(root) = std::env::var_os("ZEHIN_SEARCH_TEST_ROOT") {
        let p = Path::new(&root);
        let mut index = read(&p.join("notes"), &p.join("state"));
        assert_eq!(search(&mut index, "same").notes, 200);
        return;
    }
    let root = temp();
    let notes = root.path().join("notes");
    for i in 0..200 {
        write(&notes, &format!("{i}.md"), "the same word");
    }
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "two_processes_share_the_cache"])
        .env("ZEHIN_SEARCH_TEST_ROOT", root.path())
        .spawn()
        .unwrap();
    let state = root.path().join("state");
    let mut index = read(&notes, &state);
    assert!(child.wait().unwrap().success());
    assert_eq!(search(&mut index, "same").notes, 200);
    let calls = Cell::new(0);
    let result = index.search("same", &Default::default(), || {
        calls.set(calls.get() + 1);
        calls.get() > 5
    });
    assert_eq!(result.unwrap_err().kind(), std::io::ErrorKind::Interrupted);
    assert_eq!(search(&mut read(&notes, &state), "word").notes, 200);
}

#[test]
fn readonly_text_and_a_final_carriage_return() {
    let (root, state) = (temp(), temp());
    fs::write(root.path().join("legacy.md"), b"\xDEehir").unwrap();
    write(root.path(), "literal.md", "plain\r");
    let mut index = read(root.path(), state.path());
    assert_eq!(search(&mut index, "sehir").row(1).unwrap().text, "Şehir");
    assert_eq!(search(&mut index, "plain").row(1).unwrap().text, "plain\r");
}

#[cfg(unix)]
#[test]
fn the_same_symlinks_as_the_tree() {
    use std::os::unix::fs::symlink;
    let (root, state) = (temp(), temp());
    let p = root.path();
    write(p, "area/note.md", "needle");
    symlink(p, p.join("area/loop")).unwrap();
    symlink("area/note.md", p.join("alias.md")).unwrap();
    symlink("area", p.join("mirror")).unwrap();
    symlink("missing", p.join("broken.md")).unwrap();
    let mut index = read(p, state.path());
    let mut paths = search(&mut index, "needle")
        .rows()
        .filter(|r| r.line.is_none())
        .map(|r| r.path.to_owned())
        .collect::<Vec<_>>();
    paths.sort();
    assert_eq!(paths, ["alias.md", "area/note.md", "mirror/note.md"]);
}

#[test]
fn a_far_match_is_still_in_sight() {
    let (root, state) = (temp(), temp());
    let long = "Köçürmə: bir neçə söz əvvəl gəlir 🎈 və yalnız ondan sonra hədəf görünür, hədəf";
    write(
        root.path(),
        "a.md",
        &format!("{long}\n## Hədəf\n  - [ ] hədəf\n> - hədəf\n# #\n"),
    );
    let mut index = read(root.path(), state.path());
    let all = ["a.md".to_owned()].into();
    let result = index.search("hədəf", &all, || false).unwrap();
    let row = result.row(1).unwrap();
    assert_eq!(row.text, "…və yalnız ondan sonra hədəf görünür, hədəf");
    let utf16: Vec<u16> = row.text.encode_utf16().collect();
    for m in row.marks.chunks(2) {
        let hit = String::from_utf16(&utf16[m[0] as usize..m[1] as usize]).unwrap();
        assert_eq!(hit, "hədəf");
    }
    // The note opens at the word in the whole line.
    let line: Vec<u16> = long.encode_utf16().collect();
    let hit = String::from_utf16(&line[row.from as usize..row.to as usize]).unwrap();
    assert_eq!(hit, "hədəf");
    for (i, text) in [(2, "Hədəf"), (3, "hədəf"), (4, "hədəf")] {
        let row = result.row(i).unwrap();
        assert_eq!((row.text, row.marks), (text, &[0, 5][..]));
    }
    // Somebody who looks for the sign sees it.
    assert_eq!(
        search(&mut index, "\"> - \"").row(1).unwrap().text,
        "> - hədəf"
    );
}
