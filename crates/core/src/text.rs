// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

pub fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// Round a split surrogate down to the start of the scalar.
pub fn byte_at(s: &str, mut col: usize) -> usize {
    for (offset, c) in s.char_indices() {
        if col < c.len_utf16() {
            return offset;
        }
        col -= c.len_utf16();
    }
    s.len()
}

// Canonical ordering only moves combining marks, which we discard.
// Decomposing one scalar at a time also lets search keep its original column.
pub(crate) fn fold_char(c: char, mut put: impl FnMut(char)) {
    use unicode_normalization::char::{decompose_canonical, is_combining_mark};
    if c.is_ascii() {
        put(c.to_ascii_lowercase());
        return;
    }
    decompose_canonical(c, |c| {
        if !is_combining_mark(c) {
            for lower in c.to_lowercase() {
                put(match lower {
                    'ə' => 'e',
                    'ı' => 'i',
                    other => other,
                });
            }
        }
    });
}

pub fn fold(s: &str) -> String {
    if s.is_ascii() {
        return s.to_ascii_lowercase();
    }
    let mut result = String::with_capacity(s.len());
    for c in s.chars() {
        fold_char(c, |c| result.push(c));
    }
    result
}
