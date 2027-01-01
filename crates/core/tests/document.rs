// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use zehin_core::*;
fn same(b: &[u8]) {
    assert_eq!(Document::from_bytes(b).unwrap().to_bytes(), b);
}
#[test]
fn bytes_survive() {
    for b in [
        &b""[..],
        b"a",
        b"a\n",
        b"a\r\nb\nc\r\n",
        b"\xEF\xBB\xBFa\r\n",
        b"a  \n\tb\n\n\n",
        "Şəki\u{301} 👩‍🚀\n".as_bytes(),
    ] {
        same(b)
    }
}
#[test]
fn an_edit_leaves_other_lines_alone() {
    let mut d = Document::from_bytes(b"one\r\ntwo  \nthree\r\n").unwrap();
    d.replace(Pos { line: 2, col: 0 }, Pos { line: 2, col: 5 }, "3");
    assert_eq!(d.to_bytes(), b"one\r\ntwo  \n3\r\n");
}
#[test]
fn new_lines_take_the_ending_of_the_line_they_split() {
    let mut d = Document::from_bytes(b"ab\r\nc\n").unwrap();
    let c = d.replace(Pos { line: 0, col: 1 }, Pos { line: 0, col: 1 }, "\n");
    assert_eq!(
        (d.to_bytes(), c),
        (
            b"a\r\nb\r\nc\n".to_vec(),
            Change {
                first: 0,
                removed: 1,
                added: 2,
                cursor: Pos { line: 1, col: 0 }
            }
        )
    );
}
#[test]
fn columns_are_utf16() {
    assert_eq!(
        (utf16_len("a👍ə"), byte_at("a👍ə", 3), byte_at("a👍ə", 2)),
        (4, 5, 1)
    );
}
#[test]
fn invalid_utf8_is_refused() {
    assert!(Document::from_bytes(b"\xFEa").is_err());
}

#[test]
fn lone_cr_is_text_and_bom_is_hidden() {
    let mut doc = Document::from_bytes(b"\xef\xbb\xbf\rfoo\r\nbar\r").unwrap();
    assert_eq!(doc.line(0), "\rfoo");
    assert_eq!(
        doc.slice(Pos::default(), Pos { line: 1, col: 4 }),
        "\rfoo\nbar\r"
    );
    doc.replace(Pos { line: 1, col: 3 }, Pos { line: 1, col: 3 }, "\r\n");
    assert_eq!(doc.to_bytes(), b"\xef\xbb\xbf\rfoo\r\nbar\r\n\r");
}

// Whatever is put at the start, the note is the one its bytes describe.
#[test]
fn a_mark_at_the_start_is_no_letter() {
    let mut d = Document::from_bytes(b"ab\n\xef\xbb\xbfcd").unwrap();
    let (start, second) = (Pos::default(), Pos { line: 1, col: 0 });
    let c = d.replace(start, Pos { line: 0, col: 1 }, "\u{feff}x");
    assert_eq!((c.cursor.col, d.line(0)), (1, "xb"));
    assert_eq!(d.to_bytes(), b"\xef\xbb\xbfxb\n\xef\xbb\xbfcd");
    d.undo();
    assert_eq!(d.to_bytes(), b"ab\n\xef\xbb\xbfcd");
    d.replace(start, second, "");
    assert_eq!((d.line(0), d.line_count()), ("cd", 1));
    assert_eq!(d.to_bytes(), b"\xef\xbb\xbfcd");
    d.undo();
    assert_eq!(d.to_bytes(), b"ab\n\xef\xbb\xbfcd");
}

#[test]
fn splitting_after_a_literal_carriage_return_keeps_it_in_the_text() {
    let mut d = Document::from_bytes(b"a\rb\nc").unwrap();
    let p = Pos { line: 0, col: 2 };
    d.replace(p, p, "\n");
    assert_eq!(Document::from_bytes(&d.to_bytes()).unwrap().line(0), "a\r");
    d.undo();
    assert_eq!(d.to_bytes(), b"a\rb\nc");
}

#[test]
fn a_document_remembers_its_line_endings() {
    let mut d = Document::from_bytes(b"one\r\ntwo\r\n").unwrap();
    let all = Pos { line: 9, col: 0 };
    let text = d.slice(Pos::default(), all);
    d.replace(Pos::default(), all, "");
    d.replace(Pos::default(), Pos::default(), &text);
    assert_eq!(d.to_bytes(), b"one\r\ntwo\r\n");
}
