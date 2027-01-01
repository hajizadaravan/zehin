// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use zehin_core::*;
fn doc(s: &str) -> Document {
    Document::from_bytes(s.as_bytes()).unwrap()
}
fn type_text(d: &mut Document, s: &str) {
    for c in s.chars() {
        let p = Pos {
            line: 0,
            col: utf16_len(d.line(0)),
        };
        d.replace(p, p, &c.to_string());
    }
}
#[test]
fn letters_undo_by_word() {
    let mut d = doc("");
    type_text(&mut d, "salam dünya");
    d.undo();
    assert_eq!(d.line(0), "salam ");
    d.undo();
    assert_eq!(d.line(0), "");
}
#[test]
fn a_cursor_jump_starts_a_step() {
    let mut d = doc("");
    type_text(&mut d, "a");
    d.break_undo();
    type_text(&mut d, "b");
    d.undo();
    assert_eq!(d.line(0), "a");
}
#[test]
fn undo_restores_endings() {
    let mut d = doc("a\r\nb\nc");
    d.replace(Pos::default(), Pos { line: 2, col: 0 }, "");
    d.undo();
    assert_eq!(d.to_bytes(), b"a\r\nb\nc");
}
#[test]
fn redo_is_dropped_by_an_edit() {
    let mut d = doc("");
    type_text(&mut d, "a");
    d.undo();
    type_text(&mut d, "b");
    assert_eq!(d.redo(), None);
}
#[test]
fn set_to_touches_only_the_difference() {
    let mut d = doc("a\nb\nc\nd\n");
    let c = d.set_to(b"a\nB\nc\nd\n").unwrap().unwrap();
    assert_eq!((c.first, c.removed, c.added), (1, 1, 1));
    d.undo();
    assert_eq!(d.to_bytes(), b"a\nb\nc\nd\n");
}
#[test]
fn set_to_can_change_only_the_bom() {
    let mut d = doc("a");
    d.set_to(b"\xef\xbb\xbfa").unwrap().unwrap();
    assert_eq!(d.to_bytes(), b"\xef\xbb\xbfa");
    d.undo();
    assert_eq!(d.to_bytes(), b"a");
}
#[test]
fn random_edits_undo_to_the_start() {
    let mut d = doc("ə👍e\u{301}\r\nı ö ğ ş ç İ\n");
    let start = d.to_bytes();
    let mut seed = 57usize;
    let mut rand = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        seed >> 8
    };
    for _ in 0..2000 {
        let n = d.line_count();
        let mut pos = || Pos {
            line: rand() % n,
            col: rand() % 9,
        };
        let a = pos();
        let b = pos();
        match rand() % 9 {
            0 => {
                d.set_to(b"\xef\xbb\xbfX\r\nY").unwrap();
            }
            1 => {
                d.set_to(&start).unwrap();
            }
            _ => {
                d.replace(
                    a,
                    b,
                    ["ə", "👍", "\n", "\r\n", "a\nb", "", "  "][rand() % 7],
                );
            }
        }
    }
    let end = d.to_bytes();
    while d.undo().is_some() {}
    assert_eq!(d.to_bytes(), start);
    while d.redo().is_some() {}
    assert_eq!(d.to_bytes(), end);
}
