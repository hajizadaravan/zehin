// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::cache::Group;
use crate::fold;
use std::{io, ops::Range};
use unicode_normalization::char::is_combining_mark;

pub(super) fn words(s: &str) -> impl Iterator<Item = &str> {
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
}

pub(super) struct Term {
    text: String,
    exact: bool,
}

pub(super) fn parse(query: &str) -> Vec<Term> {
    let mut terms = Vec::new();
    let folded = fold(query);
    for (i, part) in folded.split('"').enumerate() {
        if part.is_empty() {
            continue;
        }
        if i % 2 == 1 {
            terms.push(Term {
                text: part.to_owned(),
                exact: true,
            });
        } else {
            for token in part.split_whitespace() {
                if words(token).next().is_none() {
                    terms.push(Term {
                        text: token.to_owned(),
                        exact: true,
                    });
                } else {
                    terms.extend(words(token).map(|w| Term {
                        text: w.to_owned(),
                        exact: false,
                    }));
                }
            }
        }
    }
    terms
}

pub(super) fn number(input: &mut &[u8]) -> io::Result<usize> {
    let (n, rest) = input
        .split_first_chunk()
        .ok_or(io::ErrorKind::InvalidData)?;
    *input = rest;
    Ok(u32::from_le_bytes(*n) as usize)
}

impl Term {
    // Mark each matching row once per term, including the title. Different
    // words of a query need not occur on the same line.
    pub fn mark(&self, group: &mut Group, buf: &mut Vec<u8>, hits: &mut [bool]) -> io::Result<()> {
        let catalog = &group.catalog;
        if self.exact {
            group.read(catalog.terms, catalog.folded, buf)?;
            let pattern = memchr::memmem::Finder::new(self.text.as_bytes());
            let mut start = 0;
            for (hit, end) in hits.iter_mut().zip(memchr::memchr_iter(b'\n', buf)) {
                *hit = pattern.find(&buf[start..end]).is_some();
                start = end + 1;
            }
            return Ok(());
        }
        let keys = &catalog.keys;
        let prefix = self.text.as_str();
        let first = keys
            .partition_point(|(key, _)| &**key <= prefix)
            .saturating_sub(1);
        let last = keys.partition_point(|(key, _)| &**key <= prefix || key.starts_with(prefix));
        let offset = |i: usize| keys.get(i).map_or(catalog.terms, |k| k.1);
        group.read(offset(first), offset(last), buf)?;
        let mut input = buf.as_slice();
        while !input.is_empty() {
            let n = number(&mut input)?;
            let key = input.split_off(..n).ok_or(io::ErrorKind::InvalidData)?;
            let count = number(&mut input)?;
            let list = input
                .split_off(..count * 4)
                .ok_or(io::ErrorKind::InvalidData)?;
            if key.starts_with(prefix.as_bytes()) {
                for row in list.as_chunks::<4>().0 {
                    *hits
                        .get_mut(u32::from_le_bytes(*row) as usize)
                        .ok_or(io::ErrorKind::InvalidData)? = true;
                }
            }
        }
        Ok(())
    }
}

// Translate folded byte positions back to the original line. A decomposed
// accent belongs to the letter before it, including at the end of a hit.
fn original(s: &str, ranges: &[Range<usize>]) -> Vec<Range<u32>> {
    if s.is_ascii()
        || ranges.last().is_some_and(|r| {
            s.as_bytes()
                .get(..r.end)
                .is_some_and(|prefix| prefix.is_ascii())
                && s.as_bytes().get(r.end).is_none_or(u8::is_ascii)
        })
    {
        return ranges
            .iter()
            .map(|r| r.start as u32..r.end as u32)
            .collect();
    }
    let mut marks = Vec::new();
    let mut col = 0;
    let mut offset = 0;
    let mut chars = s.chars().peekable();
    let mut start = None;
    for range in ranges {
        while let Some(c) = chars.next() {
            let mut n = 0;
            crate::text::fold_char(c, |c| n += c.len_utf8());
            if offset + n > range.start {
                start.get_or_insert(col);
            }
            col += c.len_utf16() as u32;
            offset += n;
            if offset >= range.end {
                while chars.peek().is_some_and(|&c| is_combining_mark(c)) {
                    col += chars.next().unwrap().len_utf16() as u32;
                }
                if let Some(from) = start.take() {
                    marks.push(from..col);
                }
                break;
            }
        }
    }
    marks
}

pub(super) fn matches(line: &str, terms: &[Term]) -> Vec<Range<u32>> {
    let key = fold(line);
    let mut ranges = Vec::new();
    for term in terms {
        for (at, word) in key.match_indices(&term.text) {
            if term.exact || !key[..at].ends_with(char::is_alphanumeric) {
                ranges.push(at..at + word.len());
            }
        }
    }
    ranges.sort_unstable_by_key(|r| r.start);
    ranges.dedup_by(|b, a| {
        if b.start < a.end {
            a.end = a.end.max(b.end);
            true
        } else {
            false
        }
    });
    original(line, &ranges)
}
