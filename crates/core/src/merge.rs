// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::collections::HashMap;

#[derive(Debug, PartialEq, Eq)]
pub enum Merge {
    Clean(Vec<u8>),
    Conflict,
}

pub fn merge(base: &[u8], mine: &[u8], theirs: &[u8]) -> Merge {
    if mine == theirs || theirs == base {
        return Merge::Clean(mine.to_vec());
    }
    if mine == base {
        return Merge::Clean(theirs.to_vec());
    }
    // Myers diff is quadratic on unrelated inputs. If an entire long
    // version has no anchors, keep both versions instead of guessing.
    if unanchored(base, mine) || unanchored(base, theirs) {
        return Merge::Conflict;
    }
    match diffy::merge_bytes(base, mine, theirs) {
        Ok(bytes) => Merge::Clean(bytes),
        Err(_) => adjacent(base, mine, theirs),
    }
}

/// Puts back what an outside edit took out of `kept`. `after` is the note
/// right after that edit and `now` the note with everything typed since.
/// Nothing leaves the note: where both have text, both stay.
pub fn bring_back(kept: &[u8], after: &[u8], now: &[u8]) -> Vec<u8> {
    match merge(after, now, &with_removed(kept, after)) {
        Merge::Clean(text) if keeps(now, &text) => text,
        _ => with_removed(kept, now),
    }
}

fn with_removed(kept: &[u8], now: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(kept.len() + now.len());
    let both = |out: &mut Vec<u8>, old: &[u8], new: &[u8]| {
        if keeps(old, new) {
            return out.extend_from_slice(new);
        }
        out.extend_from_slice(old);
        if !keeps(new, old) {
            if !old.ends_with(b"\n") {
                out.push(b'\n');
            }
            out.extend_from_slice(new);
        }
    };
    if unanchored(kept, now) {
        both(&mut out, kept, now);
        return out;
    }
    let mut diff = diffy::DiffOptions::new();
    diff.set_context_len(0);
    let (old, new) = (offsets(kept), offsets(now));
    let mut pos = 0;
    for h in diff.create_patch_bytes(kept, now).hunks() {
        let (a, b) = byte_range(&old, h.old_range());
        let (start, end) = byte_range(&new, h.new_range());
        out.extend_from_slice(&now[pos..start]);
        both(&mut out, &kept[a..b], &now[start..end]);
        pos = end;
    }
    out.extend_from_slice(&now[pos..]);
    out
}

pub(crate) fn keeps(text: &[u8], merged: &[u8]) -> bool {
    lost(text, merged).words.is_empty()
}

/// What a note no longer says when `merged` takes the place of `text`.
#[derive(Default)]
pub(crate) struct Lost {
    pub words: Vec<String>,
    /// Most of a line is gone and not only a word of it.
    pub line: bool,
}

impl Lost {
    /// There are words in here that the other one does not have.
    pub fn exceeds(&self, other: &Self) -> bool {
        let mut left = HashMap::new();
        for word in &other.words {
            *left.entry(word).or_insert(0usize) += 1;
        }
        self.words.iter().any(|w| match left.get_mut(w) {
            Some(n) if *n > 0 => {
                *n -= 1;
                false
            }
            _ => true,
        })
    }

    fn compare(&mut self, old: &[&[u8]], new: &[&[u8]]) {
        let old: Vec<_> = old.iter().map(|l| String::from_utf8_lossy(l)).collect();
        let new = new.join(&b'\n');
        let new = String::from_utf8_lossy(&new);
        let (mut said, mut ends) = (Vec::new(), Vec::new());
        for line in &old {
            said.extend(words(line));
            ends.push(said.len());
        }
        let missing = missing(&said, &words(&new));
        let mut out = vec![false; said.len()];
        for i in &missing {
            out[*i] = true;
        }
        let mut start = 0;
        for end in ends {
            // Full stops do not make a line, unless there is nothing else.
            let mut counted: Vec<_> = (start..end)
                .filter(|i| said[*i].starts_with(char::is_alphanumeric))
                .collect();
            if counted.is_empty() {
                counted.extend(start..end);
            }
            let gone = counted.iter().filter(|i| out[**i]).count();
            self.line |= gone * 2 > counted.len();
            start = end;
        }
        self.words
            .extend(missing.iter().map(|i| said[*i].to_owned()));
    }
}

/// Only lines that a diff takes out are looked at, and of those only words
/// that are not in what stands there instead. A line that has moved is not
/// lost.
pub(crate) fn lost(text: &[u8], merged: &[u8]) -> Lost {
    let mut lost = Lost::default();
    if text == merged {
        return lost;
    }
    if unanchored(text, merged) {
        let lines: Vec<_> = text.split(|b| *b == b'\n').collect();
        lost.compare(&lines, &[merged]);
        return lost;
    }
    let mut diff = diffy::DiffOptions::new();
    diff.set_context_len(0);
    let (old, new) = (offsets(text), offsets(merged));
    let (before, after) = (count(text), count(merged));
    for h in diff.create_patch_bytes(text, merged).hunks() {
        let (a, b) = byte_range(&old, h.old_range());
        let (start, end) = byte_range(&new, h.new_range());
        let gone: Vec<_> = text[a..b]
            .split(|b| *b == b'\n')
            .filter(|l| before.get(l.trim_ascii()) > after.get(l.trim_ascii()))
            .collect();
        // Words of a line that was there before do not stand in for others.
        let come: Vec<_> = merged[start..end]
            .split(|b| *b == b'\n')
            .filter(|l| after.get(l.trim_ascii()) > before.get(l.trim_ascii()))
            .collect();
        lost.compare(&gone, &come);
    }
    lost
}

// The old words that are not in the new ones, by position.
fn missing(old: &[&str], new: &[&str]) -> Vec<usize> {
    if old.len() + new.len() > 4000 {
        // Too much for a diff. Their order will not matter.
        let mut left = HashMap::new();
        for word in new {
            *left.entry(word).or_insert(0usize) += 1;
        }
        let gone = |i: &usize| match left.get_mut(&old[*i]) {
            Some(n) if *n > 0 => {
                *n -= 1;
                false
            }
            _ => true,
        };
        return (0..old.len()).filter(gone).collect();
    }
    let lines = |words: &[&str]| words.iter().flat_map(|w| [*w, "\n"]).collect::<String>();
    let mut diff = diffy::DiffOptions::new();
    diff.set_context_len(0);
    let mut missing = Vec::new();
    for h in diff.create_patch(&lines(old), &lines(new)).hunks() {
        let range = |r: diffy::HunkRange| {
            let start = r.start() - usize::from(!r.is_empty());
            start..start + r.len()
        };
        let mut rest = &new[range(h.new_range())];
        for i in range(h.old_range()) {
            match rest.iter().position(|n| grew(old[i], n)) {
                Some(n) => rest = &rest[n + 1..],
                None => missing.push(i),
            }
        }
    }
    missing
}

fn count(text: &[u8]) -> HashMap<&[u8], usize> {
    let mut counts = HashMap::new();
    for line in text.split(|b| *b == b'\n') {
        *counts.entry(line.trim_ascii()).or_insert(0) += 1;
    }
    counts
}

// A word in the middle of being typed, or one with a letter put right. A
// number is another number then.
fn grew(old: &str, new: &str) -> bool {
    if old.contains(|c: char| c.is_ascii_digit()) {
        return old == new;
    }
    let mut letters = new.chars();
    new.starts_with(old)
        || old.len() * 2 >= new.len() && old.chars().all(|c| letters.any(|n| n == c))
}

// Every sign other than letters and digits stands for itself.
fn words(text: &str) -> Vec<&str> {
    let mut words = Vec::new();
    for part in text.split_whitespace() {
        let mut start = 0;
        let mut inside = false;
        for (i, c) in part.char_indices() {
            let letter = c.is_alphanumeric();
            if i > 0 && !(letter && inside) {
                words.push(&part[start..i]);
                start = i;
            }
            inside = letter;
        }
        words.push(&part[start..]);
    }
    words
}

// Diffy groups touching hunks into a conflict. Retry using half-open
// ranges: an insertion just after a replacement does not touch its text.
fn adjacent(base: &[u8], mine: &[u8], theirs: &[u8]) -> Merge {
    let mut diff = diffy::DiffOptions::new();
    diff.set_context_len(0);
    let original = offsets(base);
    let mut edits = Vec::new();
    for side in [mine, theirs] {
        let changed = offsets(side);
        for h in diff.create_patch_bytes(base, side).hunks() {
            let (start, end) = byte_range(&original, h.old_range());
            let (a, b) = byte_range(&changed, h.new_range());
            edits.push((start, end, &side[a..b]));
        }
    }
    edits.sort_unstable();
    edits.dedup();
    let mut result = Vec::new();
    let mut pos = 0;
    let mut insertion = None;
    for (start, end, text) in edits {
        if start < pos || (start == end && insertion == Some(start)) {
            return Merge::Conflict;
        }
        if start == end {
            insertion = Some(start)
        }
        result.extend_from_slice(&base[pos..start]);
        if !text.is_empty() && !result.is_empty() && !result.ends_with(b"\n") {
            return Merge::Conflict;
        }
        result.extend_from_slice(text);
        pos = end;
    }
    result.extend_from_slice(&base[pos..]);
    // Repeated lines can be matched up in more than one way. If that cost a
    // line that all three have, the changes were not independent.
    let (ours, theirs, all) = (count(mine), count(theirs), count(&result));
    let of = |lines: &HashMap<&[u8], usize>, line| lines.get(line).copied().unwrap_or(0);
    for (line, n) in count(base) {
        if of(&all, line) < n.min(of(&ours, line)).min(of(&theirs, line)) {
            return Merge::Conflict;
        }
    }
    Merge::Clean(result)
}

fn offsets(bytes: &[u8]) -> Vec<usize> {
    let mut offsets = vec![0];
    let mut pos = 0;
    for line in bytes.split_inclusive(|b| *b == b'\n') {
        pos += line.len();
        offsets.push(pos);
    }
    offsets
}

fn byte_range(offsets: &[usize], range: diffy::HunkRange) -> (usize, usize) {
    // Unified diff counts lines from one, but an empty range names the
    // number of lines *before* the insertion.
    let i = range.start() - usize::from(!range.is_empty());
    (offsets[i], offsets[i + range.len()])
}

pub(crate) fn unanchored(base: &[u8], side: &[u8]) -> bool {
    if base.len().max(side.len()) < 4096 {
        return false;
    }
    let lines = |s: &[u8]| s.iter().filter(|&&b| b == b'\n').count();
    if lines(base).max(lines(side)) < 1024 {
        return false;
    }
    let mut counts = HashMap::new();
    for l in base.split_inclusive(|b| *b == b'\n') {
        *counts.entry(l).or_insert(0usize) += 1;
    }
    let mut novel = 0;
    for l in side.split_inclusive(|b| *b == b'\n') {
        if let Some(n) = counts.get_mut(l)
            && *n > 0
        {
            *n -= 1;
        } else {
            novel += 1
        }
    }
    novel + counts.values().sum::<usize>() > 1024
}
