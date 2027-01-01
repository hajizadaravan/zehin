// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::{byte_at, utf16_len};
use std::{cmp::Reverse, ops::Range, time::SystemTime};

// Two lists can be alive at once while a query replaces its predecessor.
// Keep the text and marks together, with no allocation per matching line.
#[derive(Default, Debug)]
pub struct Results {
    text: String,
    marks: Vec<u32>,
    records: Vec<Record>,
    order: Vec<usize>,
    pub notes: usize,
    pub lines: usize,
}

#[derive(Default, Debug)]
struct Record {
    path: Range<usize>,
    text: Range<usize>,
    marks: Range<usize>,
    line: Option<usize>,
    from: u32,
    to: u32,
    more: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Row<'a> {
    pub path: &'a str,
    pub line: Option<usize>,
    pub text: &'a str,
    pub marks: &'a [u32],
    pub from: u32,
    pub to: u32,
    pub more: usize,
}

pub(super) struct Found {
    rank: u8,
    modified: SystemTime,
    rows: Range<usize>,
    path: Range<usize>,
}

impl Results {
    pub fn row(&self, i: usize) -> Option<Row<'_>> {
        let r = &self.records[*self.order.get(i)?];
        Some(Row {
            path: &self.text[r.path.clone()],
            text: &self.text[r.text.clone()],
            marks: &self.marks[r.marks.clone()],
            line: r.line,
            from: r.from,
            to: r.to,
            more: r.more,
        })
    }

    pub fn rows(&self) -> impl ExactSizeIterator<Item = Row<'_>> + DoubleEndedIterator {
        (0..self.order.len()).map(|i| self.row(i).unwrap())
    }

    // Avoid growing and copying the large buffers repeatedly while the
    // previous list is still visible. The first dense group gives an estimate.
    pub(super) fn reserve(&mut self, notes: usize) {
        self.records.reserve_exact(4 * notes);
        self.text.reserve_exact(400 * notes);
        self.marks.reserve_exact(12 * notes);
    }

    pub(super) fn note(&mut self, path: &str, modified: SystemTime, rank: u8) -> Found {
        let start = self.text.len();
        self.text.push_str(path);
        let first = self.records.len();
        Found {
            rank,
            modified,
            rows: first..first,
            path: start..self.text.len(),
        }
    }

    pub(super) fn header(&mut self, note: &mut Found, marks: Vec<Range<u32>>) {
        let first = self.marks.len();
        for m in marks {
            self.marks.extend([m.start, m.end]);
        }
        self.records.push(Record {
            path: note.path.clone(),
            marks: first..self.marks.len(),
            ..Record::default()
        });
        note.rows.end += 1;
    }

    pub(super) fn more(&mut self, count: usize) {
        self.records.last_mut().unwrap().more = count;
        self.lines += count;
    }

    pub(super) fn excerpt(&mut self, note: &mut Found, line: usize, s: &str, marks: &[Range<u32>]) {
        let Some(hit) = marks.first() else {
            return;
        };
        let mut start = 0;
        let mut part = s;
        if s.len() > 180 {
            let a = byte_at(s, hit.start.saturating_sub(55) as usize);
            start = utf16_len(&s[..a]) as u32;
            let b = a + byte_at(&s[a..], (hit.end - start).max(180) as usize);
            part = &s[a..b];
        }
        let end = if part.len() == s.len() {
            u32::MAX
        } else {
            start + utf16_len(part) as u32
        };
        let first = self.marks.len();
        for r in marks.iter().take_while(|r| r.start < end) {
            self.marks.extend([r.start - start, r.end.min(end) - start]);
        }
        let at = self.text.len();
        self.text.push_str(part);
        self.records.push(Record {
            path: note.path.clone(),
            text: at..self.text.len(),
            line: Some(line),
            from: hit.start,
            to: hit.end,
            marks: first..self.marks.len(),
            more: 0,
        });
        note.rows.end += 1;
        self.lines += 1;
    }

    pub(super) fn finish(mut self, mut notes: Vec<Found>) -> Self {
        notes.sort_unstable_by(|a, b| {
            (a.rank, Reverse(a.modified), &self.text[a.path.clone()]).cmp(&(
                b.rank,
                Reverse(b.modified),
                &self.text[b.path.clone()],
            ))
        });
        self.notes = notes.len();
        self.order.reserve_exact(self.records.len());
        for note in notes {
            self.order.extend(note.rows);
        }
        self
    }
}
