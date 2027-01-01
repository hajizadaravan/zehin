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

pub fn fold(s: &str) -> String {
    use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};
    if s.is_ascii() {
        return s.to_ascii_lowercase();
    }
    s.nfd()
        .filter(|&c| !is_combining_mark(c))
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'ə' => 'e',
            'ı' => 'i',
            other => other,
        })
        .collect()
}
