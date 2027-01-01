// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use zehin_core::{Merge, merge};
#[test]
fn different_lines_merge() {
    assert_eq!(
        merge(b"a\nb\nc", b"A\nb\nc", b"a\nb\nC"),
        Merge::Clean(b"A\nb\nC".to_vec())
    );
}
#[test]
fn mixed_endings_survive_a_merge() {
    assert_eq!(
        merge(b"a\r\nb\nc", b"A\r\nb\nc", b"a\r\nb\nC"),
        Merge::Clean(b"A\r\nb\nC".to_vec())
    );
}
#[test]
fn overlapping_edits_conflict() {
    assert_eq!(merge(b"1", b"11", b"2"), Merge::Conflict);
}
#[test]
fn adjacent_lines_merge() {
    assert_eq!(
        merge(b"a\nb\n", b"A\nb\n", b"a\nB\n"),
        Merge::Clean(b"A\nB\n".to_vec())
    );
}

#[test]
fn appending_below_a_changed_line_is_independent() {
    assert_eq!(
        merge(b"a\n", b"xa\n", b"a\nnew\n"),
        Merge::Clean(b"xa\nnew\n".to_vec())
    );
    assert_eq!(
        merge(b"a\n", b"xa\n", b"new\na\n"),
        Merge::Clean(b"new\nxa\n".to_vec())
    );
}

#[test]
fn different_insertions_at_the_same_boundary_conflict() {
    assert_eq!(merge(b"a\n", b"a\nx\n", b"a\ny\n"), Merge::Conflict);
}

#[test]
fn the_order_of_two_versions_does_not_decide_which_one_survives() {
    let mut seed = 127usize;
    let mut random = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        seed >> 7
    };
    let mut sample = || {
        let mut s = String::new();
        for _ in 0..random() % 8 {
            s.push_str(["a\n", "b\r\n", "\n", "ə\n", "c\n"][random() % 5]);
        }
        if random() % 2 == 0 {
            s.push('x');
        }
        s.into_bytes()
    };
    for _ in 0..1000 {
        let (base, mine, theirs) = (sample(), sample(), sample());
        assert_eq!(merge(&base, &mine, &theirs), merge(&base, &theirs, &mine));
    }
}

#[test]
fn unrelated_rewrites_are_bounded() {
    for (n, budget) in [(10_000, 50), (40_000, 300)] {
        let base: String = (0..n).map(|i| format!("line {i} with words\n")).collect();
        let mine = format!("x{base}");
        for outside in [base.replace('\n', "\r\n"), "different\n".repeat(n)] {
            let now = std::time::Instant::now();
            assert_eq!(
                merge(base.as_bytes(), mine.as_bytes(), outside.as_bytes()),
                Merge::Conflict
            );
            if !cfg!(debug_assertions) {
                assert!(now.elapsed().as_millis() < budget);
            }
        }
    }
}

#[test]
fn bringing_text_back_removes_nothing() {
    let back = |kept: &str, after: &str, now: &str| {
        let out = zehin_core::bring_back(kept.as_bytes(), after.as_bytes(), now.as_bytes());
        String::from_utf8(out).unwrap()
    };
    // Whole lines, a changed line, a line without an end.
    assert_eq!(back("a\nb\nc\n", "a\nc\n", "a\nc\nd\n"), "a\nb\nc\nd\n");
    assert_eq!(back("one two", "one", "one three"), "one two\none three");
    assert_eq!(back("ə\r\nş\r\n", "", "yeni"), "ə\r\nş\r\nyeni");
    // What the person replaced since then stays replaced.
    assert_eq!(back("a\nb\n", "a\n", "z\n"), "z\nb\n");
}
