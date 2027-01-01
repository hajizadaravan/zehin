// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::{byte_at, utf16_len};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pos {
    pub line: usize,
    pub col: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Change {
    pub first: usize,
    pub removed: usize,
    pub added: usize,
    pub cursor: Pos,
}

#[derive(Debug)]
pub struct NotText;

#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
enum Ending {
    None,
    Lf,
    CrLf,
}

#[derive(Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Line {
    pub text: String,
    ending: Ending,
}

impl Line {
    pub(crate) fn valid_at(&self, last: bool) -> bool {
        (self.ending == Ending::None) == last
            && !self.text.contains('\n')
            && !(self.ending == Ending::Lf && self.text.ends_with('\r'))
    }
}

pub(crate) fn lines(s: &str) -> Vec<Line> {
    let mut parts = s.split('\n').peekable();
    let mut lines = Vec::new();
    while let Some(part) = parts.next() {
        let (text, ending) = if parts.peek().is_none() {
            (part, Ending::None)
        } else if let Some(body) = part.strip_suffix('\r') {
            (body, Ending::CrLf)
        } else {
            (part, Ending::Lf)
        };
        lines.push(Line {
            text: text.to_owned(),
            ending,
        });
    }
    lines
}

fn file_lines(bytes: &[u8]) -> Result<(Vec<Line>, bool), NotText> {
    let text = std::str::from_utf8(bytes).map_err(|_| NotText)?;
    let body = text.strip_prefix('\u{feff}');
    Ok((lines(body.unwrap_or(text)), body.is_some()))
}

// Lines that differ between two versions, as one range: first, removed, added.
pub(crate) fn span(old: &[Line], new: &[Line]) -> (usize, usize, usize) {
    let first = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let suffix = old[first..]
        .iter()
        .rev()
        .zip(new[first..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let first = first.min(old.len() - 1).min(new.len() - 1);
    (
        first,
        old.len() - first - suffix,
        new.len() - first - suffix,
    )
}

struct Part {
    first: usize,
    len: usize,
    other: Vec<Line>,
}

// A step owns the side of the edit that is currently off screen.
// Undo and redo swap those lines with the ones in the document.
// Positions count from the older side of the whole step. Undo restores
// the lowest part first and redo starts at the highest, so every position
// is still true when its turn comes. `parts` is kept in that next order.
struct Step {
    parts: Vec<Part>,
    bom: bool,
    before: Pos,
    after: Pos,
}

impl Step {
    fn delta(&self) -> isize {
        self.parts
            .iter()
            .map(|p| p.other.len() as isize - p.len as isize)
            .sum()
    }
    // The first line and the end of the last part, on the older side.
    fn cover(&self) -> (usize, usize) {
        let first = self.parts.iter().map(|p| p.first).min().unwrap_or(0);
        let end = self.parts.iter().map(|p| p.first + p.len).max();
        (first, end.unwrap_or(0))
    }
}

struct Hunk {
    first: usize,
    removed: usize,
    lines: Vec<Line>,
}

/// Line edits worked out away from the document, highest position first.
pub(crate) struct Patch {
    hunks: Vec<Hunk>,
    bom: Option<bool>,
}

impl Patch {
    // Only the text is needed here. The receiving document updates its blocks
    // and a visible view can request word counts for any lines that changed.
    pub fn between(old: &[u8], new: &[u8]) -> Result<Self, NotText> {
        let (before, old_bom) = file_lines(old)?;
        let (next, new_bom) = file_lines(new)?;
        let bom = (old_bom != new_bom).then_some(new_bom);
        let (first, removed, added) = span(&before, &next);
        let mut ranges = Vec::new();
        if !crate::merge::unanchored(old, new) {
            let mut opts = diffy::DiffOptions::new();
            opts.set_context_len(0);
            // A byte order mark in front is no part of the first line.
            let mark = "\u{feff}".as_bytes();
            let [old, new] = [old, new].map(|b| b.strip_prefix(mark).unwrap_or(b));
            for h in opts.create_patch_bytes(old, new).hunks().iter().rev() {
                let start =
                    |r: diffy::HunkRange| r.start().saturating_sub(usize::from(!r.is_empty()));
                let (a, b) = (h.old_range(), h.new_range());
                ranges.push((start(a), a.len(), start(b), b.len()));
            }
        }
        // The diff does not see the empty line after a final line break.
        let (mut a, mut b) = (0, 0);
        let exact = ranges.iter().rev().all(|r| {
            let same = before[a..r.0] == next[b..r.2];
            (a, b) = (r.0 + r.1, r.2 + r.3);
            same
        }) && before[a..] == next[b..];
        if !exact || ranges.len() > 64 || ranges.is_empty() && bom.is_some() {
            ranges = vec![(first, removed, first, added)];
        }
        let hunks = ranges
            .into_iter()
            .filter(|r| r.1 + r.3 > 0)
            .map(|(first, removed, from, added)| Hunk {
                first,
                removed,
                lines: next[from..from + added].to_vec(),
            })
            .collect();
        Ok(Self { hunks, bom })
    }

    // Move the hunks past edits made since the older side was copied.
    // False when both touched the same lines.
    fn follow(&mut self, typed: &[Change]) -> bool {
        for c in typed {
            for h in &mut self.hunks {
                if h.first + h.removed <= c.first {
                    continue;
                }
                if h.first < c.first + c.removed {
                    return false;
                }
                h.first = h.first - c.removed + c.added;
            }
        }
        true
    }
}

pub struct Document {
    pub(crate) markdown: crate::markdown::Markdown,
    undo: Vec<Step>,
    redo: Vec<Step>,
    joining: bool,
    pub(crate) lines: Vec<Line>,
    pub(crate) bom: bool,
    /// For new lines where no line around them has an ending.
    ending: Ending,
}

impl Document {
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, NotText> {
        let (lines, bom) = file_lines(bytes)?;
        let mut markdown = crate::markdown::Markdown::default();
        markdown.update(&lines, 0, 0, lines.len());
        Ok(Self {
            markdown,
            undo: Vec::new(),
            redo: Vec::new(),
            joining: false,
            ending: match lines[0].ending {
                Ending::None => Ending::Lf,
                other => other,
            },
            lines,
            bom,
        })
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let size = self.lines.iter().map(|l| l.text.len() + 2).sum::<usize>() + 3;
        let mut out = Vec::with_capacity(size);
        if self.bom {
            out.extend_from_slice(b"\xef\xbb\xbf")
        }
        for line in &self.lines {
            out.extend_from_slice(line.text.as_bytes());
            out.extend_from_slice(match line.ending {
                Ending::None => b"",
                Ending::Lf => b"\n",
                Ending::CrLf => b"\r\n",
            });
        }
        out
    }

    pub fn line_count(&self) -> usize {
        self.lines.len()
    }
    pub fn line(&self, i: usize) -> &str {
        &self.lines[i].text
    }

    fn bounds(&self, a: Pos, b: Pos) -> (Pos, Pos) {
        let clamp = |p: Pos| {
            let line = p.line.min(self.line_count() - 1);
            Pos {
                line,
                col: byte_at(self.line(line), p.col),
            }
        };
        (clamp(a.min(b)), clamp(a.max(b)))
    }

    pub fn slice(&self, from: Pos, to: Pos) -> String {
        let (a, b) = self.bounds(from, to);
        let mut out = String::new();
        for i in a.line..=b.line {
            let s = self.line(i);
            let start = if i == a.line {
                a.col
            } else {
                out.push('\n');
                0
            };
            let end = if i == b.line { b.col } else { s.len() };
            out.push_str(&s[start..end]);
        }
        out
    }

    pub fn replace(&mut self, from: Pos, to: Pos, text: &str) -> Change {
        let (a, b) = self.bounds(from, to);
        let mut insert = lines(text);
        let last = insert.len() - 1;
        let ending = match self.lines[a.line].ending {
            Ending::None if a.line > 0 => self.lines[a.line - 1].ending,
            Ending::None => self.ending,
            other => other,
        };
        for line in &mut insert[..last] {
            line.ending = ending
        }
        insert[0].text.insert_str(0, &self.line(a.line)[..a.col]);
        let mut cursor = Pos {
            line: a.line + last,
            col: utf16_len(&insert[last].text),
        };
        insert[last].text.push_str(&self.line(b.line)[b.col..]);
        insert[last].ending = self.lines[b.line].ending;
        // At the very start of a note it is the byte order mark of the file.
        let mark = a.line == 0 && !self.bom && insert[0].text.starts_with('\u{feff}');
        if mark {
            insert[0].text.remove(0);
            if last == 0 {
                cursor.col = cursor.col.saturating_sub(1);
            }
        }
        // Keep a literal CR distinct from the line ending on the next open.
        for line in &mut insert {
            if line.ending == Ending::Lf && line.text.ends_with('\r') {
                line.ending = Ending::CrLf;
            }
        }
        let change = Change {
            first: a.line,
            removed: b.line - a.line + 1,
            added: insert.len(),
            cursor,
        };
        let before = Pos {
            line: a.line,
            col: utf16_len(&self.line(a.line)[..a.col]),
        };
        let single = a == b && last == 0 && text.chars().count() == 1;
        let join = single && self.joining && self.undo.last().is_some_and(|s| s.after == before);
        self.apply(change, insert, before, self.bom || mark, join);
        self.joining = single && !text.starts_with(char::is_whitespace);
        change
    }

    fn apply(&mut self, c: Change, insert: Vec<Line>, before: Pos, bom: bool, join: bool) {
        let removed = self.lines.splice(c.first..c.first + c.removed, insert);
        if join {
            drop(removed);
            self.undo.last_mut().unwrap().after = c.cursor;
        } else {
            self.undo.push(Step {
                parts: vec![Part {
                    first: c.first,
                    len: c.added,
                    other: removed.collect(),
                }],
                bom: self.bom,
                before,
                after: c.cursor,
            });
        }
        self.markdown
            .update(&self.lines, c.first, c.removed, c.added);
        self.bom = bom;
        self.redo.clear();
    }

    pub fn set_to(&mut self, bytes: &[u8]) -> Result<Option<Change>, NotText> {
        let mut next = Self::from_bytes(bytes)?;
        if self.lines == next.lines && self.bom == next.bom {
            return Ok(None);
        }
        let (first, removed, added) = span(&self.lines, &next.lines);
        let c = Change {
            first,
            removed,
            added,
            cursor: Pos {
                line: first,
                col: 0,
            },
        };
        self.break_undo();
        self.apply(
            c,
            next.lines.drain(first..first + c.added).collect(),
            c.cursor,
            next.bom,
            false,
        );
        Ok(Some(c))
    }

    // Keep an outside revision as one undo step, but expose its separate line
    // edits in descending order so an unchanged paragraph stays put. None when
    // the same lines were edited since the patch was made; nothing changes then.
    pub(crate) fn adopt(&mut self, mut patch: Patch, typed: &[Change]) -> Option<Vec<Change>> {
        if !patch.follow(typed) {
            return None;
        }
        let Some(lowest) = patch.hunks.last() else {
            return Some(Vec::new());
        };
        let cursor = Pos {
            line: lowest.first,
            col: 0,
        };
        let mut changes = Vec::new();
        let mut step = Step {
            parts: Vec::new(),
            bom: self.bom,
            before: cursor,
            after: cursor,
        };
        for h in patch.hunks {
            let c = Change {
                first: h.first,
                removed: h.removed,
                added: h.lines.len(),
                cursor,
            };
            step.parts.push(Part {
                first: h.first,
                len: c.added,
                other: self
                    .lines
                    .splice(h.first..h.first + h.removed, h.lines)
                    .collect(),
            });
            self.markdown
                .update(&self.lines, c.first, c.removed, c.added);
            changes.push(c);
        }
        step.parts.reverse();
        self.bom = patch.bom.unwrap_or(self.bom);
        self.break_undo();
        self.undo.push(step);
        self.rebase_redo(&changes);
        Some(changes)
    }

    // Rebase each redo in replay order. Future steps refer to the
    // document after the preceding step, so shift the hunks as well.
    fn rebase_redo(&mut self, changes: &[Change]) {
        let mut hunks = changes.to_vec();
        for mut step in std::mem::take(&mut self.redo).into_iter().rev() {
            let (first, end) = step.cover();
            let delta = step.delta();
            let mut shift = 0isize;
            for h in &mut hunks {
                if h.first + h.removed <= first {
                    shift += h.added as isize - h.removed as isize;
                } else if end <= h.first {
                    h.first = h.first.saturating_add_signed(delta);
                } else {
                    self.redo.reverse();
                    return;
                }
            }
            for part in &mut step.parts {
                part.first = part.first.saturating_add_signed(shift);
            }
            step.before.line = step.before.line.saturating_add_signed(shift);
            step.after.line = step.after.line.saturating_add_signed(shift);
            self.redo.push(step)
        }
        self.redo.reverse();
    }

    pub fn break_undo(&mut self) {
        self.joining = false
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    // `redo`: the document is on the older side, where the positions count.
    fn swap_step(&mut self, step: &mut Step, redo: bool) -> Change {
        self.break_undo();
        let delta = step.delta();
        let (first, end) = step.cover();
        for part in &mut step.parts {
            let removed = part.len;
            let added = std::mem::take(&mut part.other);
            part.len = added.len();
            part.other = self
                .lines
                .splice(part.first..part.first + removed, added)
                .collect();
            self.markdown
                .update(&self.lines, part.first, removed, part.len);
        }
        let (removed, added) = if redo {
            (end - first, (end - first).saturating_add_signed(delta))
        } else {
            let end = step.cover().1;
            ((end - first).saturating_add_signed(-delta), end - first)
        };
        let change = Change {
            first,
            removed,
            added,
            cursor: step.before,
        };
        step.parts.reverse();
        std::mem::swap(&mut step.before, &mut step.after);
        std::mem::swap(&mut self.bom, &mut step.bom);
        change
    }

    pub fn undo(&mut self) -> Option<Change> {
        let mut step = self.undo.pop()?;
        let c = self.swap_step(&mut step, false);
        self.redo.push(step);
        Some(c)
    }

    pub fn redo(&mut self) -> Option<Change> {
        let mut step = self.redo.pop()?;
        let c = self.swap_step(&mut step, true);
        self.undo.push(step);
        Some(c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORDS: [&str; 8] = [
        "ə",
        "**x**",
        "```",
        "- [ ] iş",
        "",
        "https://a.az/_b_",
        "# T",
        "a b\r",
    ];

    fn check(d: &Document, wanted: &[u8]) {
        let shown = String::from_utf8_lossy(wanted);
        assert_eq!(d.to_bytes(), wanted, "{shown:?}");
        let fresh = Document::from_bytes(wanted).unwrap();
        assert_eq!(d.words(), fresh.words(), "{shown:?}");
        for i in 0..fresh.line_count() {
            assert_eq!(d.block(i), fresh.block(i), "{shown:?} {i}");
            assert_eq!(d.spans(i), fresh.spans(i), "{shown:?} {i}");
        }
    }

    #[test]
    fn an_outside_edit_waits_for_a_reader_to_count_words() {
        let before = b"old";
        let after = "ə **bir**\r\n".repeat(800);
        let mut d = Document::from_bytes(before).unwrap();
        assert_eq!(d.words(), 1);
        let patch = Patch::between(before, after.as_bytes()).unwrap();
        d.adopt(patch, &[]).unwrap();
        assert!(d.word_batch().is_some());
        assert_eq!(d.words(), 1600);
        d.undo();
        assert_eq!(d.words(), 1);
        d.redo();
        assert_eq!(d.words(), 1600);
    }

    // Both sides edit at random. The way back and forth has to agree with a
    // plain merge and with a document read afresh.
    #[test]
    fn outside_edits_can_be_undone_and_redone() {
        let mut random = 88_172_645_463_325_252u64;
        let mut pick = move |below: usize| {
            random ^= random << 13;
            random ^= random >> 7;
            random ^= random << 17;
            (random >> 11) as usize % below
        };
        let (mut merges, mut late, mut crossed) = (0, 0, 0);
        for round in 0..8_000 {
            let base: Vec<String> = (0..pick(12))
                .map(|i| format!("{i} {}\n", WORDS[pick(8)]))
                .collect();
            let mut theirs = base.clone();
            for _ in 0..=pick(4) {
                let at = pick(theirs.len() + 1);
                match pick(3) {
                    0 if at < theirs.len() => drop(theirs.remove(at)),
                    1 if at < theirs.len() => theirs[at] = format!("{}\n", WORDS[pick(8)]),
                    _ => theirs.insert(at, format!("{}\n", WORDS[pick(8)])),
                }
            }
            let (base, theirs) = (base.concat(), theirs.concat());
            let mut d = Document::from_bytes(base.as_bytes()).unwrap();
            let mut edit = |d: &mut Document| {
                let from = Pos {
                    line: pick(d.line_count()),
                    col: pick(3),
                };
                let to = Pos {
                    line: (from.line + pick(2)).min(d.line_count() - 1),
                    col: from.col,
                };
                let text = [WORDS[pick(8)], "\n", "x\ny"][pick(3)];
                d.replace(from, to, text)
            };
            for _ in 0..round % 3 {
                edit(&mut d);
            }
            let ours = d.to_bytes();
            let crate::Merge::Clean(merged) =
                crate::merge(base.as_bytes(), &ours, theirs.as_bytes())
            else {
                continue;
            };
            merges += 1;
            let patch = Patch::between(&ours, &merged).unwrap();
            let typed: Vec<_> = (0..round / 3 % 3).map(|_| edit(&mut d)).collect();
            let before = d.to_bytes();
            let Some(changes) = d.adopt(patch, &typed) else {
                crossed += 1;
                check(&d, &before);
                continue;
            };
            let after = d.to_bytes();
            if typed.is_empty() {
                assert_eq!(after, merged);
            } else {
                late += 1;
            }
            check(&d, &after);
            if !changes.is_empty() {
                d.undo().unwrap();
                check(&d, &before);
                d.redo().unwrap();
                check(&d, &after);
            }
            while d.undo().is_some() {}
            check(&d, base.as_bytes());
            while d.redo().is_some() {}
            check(&d, &after);
        }
        assert!(
            merges > 2000 && late > 400 && crossed > 200,
            "{merges} {late} {crossed}"
        );
    }

    // Undone typing can still be redone after an outside edit elsewhere.
    #[test]
    fn redo_follows_an_adopted_edit() {
        let mut d = Document::from_bytes(b"a\nb\nc\nd\n").unwrap();
        let at = |line| Pos { line, col: 0 };
        d.replace(at(1), at(1), "x\n");
        d.break_undo();
        d.replace(at(4), at(4), "y");
        d.undo();
        d.undo();
        let patch = Patch::between(b"a\nb\nc\nd\n", b"new\na\nb\nc\nd\nend\n").unwrap();
        assert_eq!(d.adopt(patch, &[]).unwrap().len(), 2);
        d.redo().unwrap();
        check(&d, b"new\na\nx\nb\nc\nd\nend\n");
        d.redo().unwrap();
        check(&d, b"new\na\nx\nb\nc\nyd\nend\n");
        while d.undo().is_some() {}
        check(&d, b"a\nb\nc\nd\n");
    }
}
