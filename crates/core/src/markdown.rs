// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::{Change, Document, Pos, byte_at, document::Line, utf16_len};
use pulldown_cmark::{Event, Options, Parser, Tag};
use std::{cell::Cell, ops::Range};
use unicode_segmentation::UnicodeSegmentation;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    Text,
    Heading,
    Bullet,
    Number,
    Task,
    Quote,
    Fence,
    Code,
    Rule,
    Table,
    Image,
    Meta,
}
/// A quote that starts with `[!note]` is a box with a title.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Callout {
    #[default]
    None,
    Note,
    Abstract,
    Info,
    Todo,
    Tip,
    Important,
    Success,
    Question,
    Warning,
    Failure,
    Danger,
    Bug,
    Example,
    Quote,
}
/// `[!note]-` starts out folded.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Fold {
    #[default]
    None,
    Open,
    Closed,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Block {
    pub kind: Kind,
    pub level: u8,
    pub checked: bool,
    /// The line stands in a quote. `kind` tells what is in it.
    pub quote: bool,
    /// The box a quoted line belongs to. `first` and `count` are its lines.
    pub callout: Callout,
    pub fold: Fold,
    pub prefix: u32,
    pub first: u32,
    pub count: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub from: u32,
    pub to: u32,
    pub style: u16,
}
/// A link that somebody has followed. `wiki` is the kind with two brackets,
/// which names a note instead of a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub target: String,
    pub wiki: bool,
}
pub mod style {
    pub const MARKER: u16 = 1;
    pub const BOLD: u16 = 2;
    pub const ITALIC: u16 = 4;
    pub const STRIKE: u16 = 8;
    pub const HIGHLIGHT: u16 = 16;
    pub const CODE: u16 = 32;
    pub const LINK: u16 = 64;
    pub const TAG: u16 = 128;
    pub const MATH: u16 = 256;
    pub const DISPLAY: u16 = 512;
}
use style::*;

fn single(s: &str) -> Block {
    let t = s.trim_start_matches([' ', '\t']);
    let mut block = Block {
        count: 1,
        ..Block::default()
    };
    let Some(first) = t.chars().next() else {
        return block;
    };
    let tail = t.trim_start_matches('#');
    let n = t.len() - tail.len();
    let mut content = "";
    let spaces = |c: char| matches!(c, ' ' | '\t');
    if t.len() == s.len() && (1..=6).contains(&n) && (tail.is_empty() || tail.starts_with(spaces)) {
        block.kind = Kind::Heading;
        block.level = n as u8;
        content = tail.trim_start_matches(spaces);
    } else if first == '>' {
        let body = t[1..].strip_prefix(spaces).unwrap_or(&t[1..]);
        content = body.trim_start_matches(spaces);
        if !content.starts_with('>') {
            let inner = single(body);
            if matches!(
                inner.kind,
                Kind::Heading | Kind::Bullet | Kind::Number | Kind::Task | Kind::Rule
            ) {
                return Block {
                    quote: true,
                    prefix: inner.prefix + (s.len() - body.len()) as u32,
                    ..inner
                };
            }
        }
        block.kind = Kind::Quote;
        block.quote = true;
    } else if matches!(first, '*' | '-' | '_')
        && t.chars().all(|c| c == first || spaces(c))
        && t.matches(first).count() >= 3
    {
        block.kind = Kind::Rule;
    } else if t.starts_with("![") && standalone_image(t.trim_end()) {
        block.kind = Kind::Image;
        return block;
    } else {
        let digits = t.trim_start_matches(|c: char| c.is_ascii_digit());
        let rest = if matches!(first, '-' | '*' | '+') {
            block.kind = Kind::Bullet;
            &t[1..]
        } else if t.len() > digits.len() && digits.starts_with(['.', ')']) {
            block.kind = Kind::Number;
            &digits[1..]
        } else {
            return block;
        };
        if !rest.starts_with(spaces) {
            return Block {
                count: 1,
                ..Block::default()
            };
        }
        block.level = (s[..s.len() - t.len()]
            .bytes()
            .map(|c| if c == b'\t' { 2usize } else { 1 })
            .sum::<usize>()
            / 2)
        .min(255) as u8;
        content = rest.trim_start_matches(spaces);
        if matches!(content.get(..3), Some("[ ]" | "[x]" | "[X]"))
            && (content.len() == 3 || content[3..].starts_with(spaces))
        {
            block.kind = Kind::Task;
            block.checked = content.as_bytes()[1] != b' ';
            content = content[3..].trim_start_matches(spaces);
        }
    }
    block.prefix = utf16_len(&s[..s.len() - content.len()]) as u32;
    block
}

fn quoted(line: &Line) -> bool {
    line.text.trim_start_matches([' ', '\t']).starts_with('>')
}

fn callout(s: &str) -> Option<Block> {
    let spaces = [' ', '\t'];
    let body = s.trim_start_matches(spaces).strip_prefix('>')?;
    let (word, tail) = body
        .trim_start_matches(spaces)
        .strip_prefix("[!")?
        .split_once(']')?;
    // Obsidian allows a hint for its themes after a bar.
    let word = word.split('|').next()?.trim().to_lowercase();
    if word.is_empty() || word.contains('[') {
        return None;
    }
    let (fold, tail) = match tail.as_bytes().first() {
        Some(b'+') => (Fold::Open, &tail[1..]),
        Some(b'-') => (Fold::Closed, &tail[1..]),
        _ => (Fold::None, tail),
    };
    if !tail.is_empty() && !tail.starts_with(spaces) {
        return None;
    }
    let title = tail.trim_start_matches(spaces);
    Some(Block {
        kind: Kind::Quote,
        quote: true,
        callout: match word.as_str() {
            "abstract" | "summary" | "tldr" => Callout::Abstract,
            "info" => Callout::Info,
            "todo" => Callout::Todo,
            "tip" | "hint" => Callout::Tip,
            "important" => Callout::Important,
            "success" | "check" | "done" => Callout::Success,
            "question" | "help" | "faq" => Callout::Question,
            "warning" | "caution" | "attention" => Callout::Warning,
            "failure" | "fail" | "missing" => Callout::Failure,
            "danger" | "error" => Callout::Danger,
            "bug" => Callout::Bug,
            "example" => Callout::Example,
            "quote" | "cite" => Callout::Quote,
            _ => Callout::Note,
        },
        fold,
        prefix: utf16_len(&s[..s.len() - title.len()]) as u32,
        count: 1,
        ..Block::default()
    })
}

fn standalone_image(s: &str) -> bool {
    if let Some(wiki) = s.strip_prefix("![[") {
        return wiki
            .split_once("]]")
            .is_some_and(|(label, tail)| !label.is_empty() && tail.is_empty());
    }
    Parser::new(s).into_offset_iter().any(|(event, range)| {
        matches!(event, Event::Start(Tag::Image { .. })) && range == (0..s.len())
    })
}

fn fence(s: &str) -> Option<(char, usize)> {
    if !s.contains("~~~") && !s.contains("```") {
        return None;
    }
    let block = single(s);
    let t = if block.quote {
        return None;
    } else if matches!(block.kind, Kind::Bullet | Kind::Task | Kind::Number) {
        &s[block.prefix as usize..]
    } else {
        s
    };
    let ch = t.chars().next()?;
    if !matches!(ch, '`' | '~') {
        return None;
    }
    let rest = t.trim_start_matches(ch);
    let n = t.len() - rest.len();
    (n >= 3 && (ch != '`' || !rest.contains(ch))).then_some((ch, n))
}

/// Source byte ranges including both delimiters. A math atom shields its
/// contents from emphasis, link and table parsing.
pub fn math_ranges(s: &str) -> Vec<Range<usize>> {
    if !s.contains('$') {
        return vec![];
    }
    let mut excluded = addresses(s);
    if s.contains('`') {
        for (event, range) in Parser::new(s).into_offset_iter() {
            if matches!(event, Event::Code(_)) {
                excluded.push(range);
            }
        }
        excluded.sort_by_key(|r| r.start);
    }
    let mut spans = Vec::new();
    let mut open = None;
    let mut skip = 0;
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        while skip < excluded.len() && excluded[skip].end <= i {
            skip += 1;
        }
        if let Some(r) = excluded.get(skip)
            && r.start <= i
        {
            open = None;
            i = r.end;
            continue;
        }
        match bytes[i] {
            b'\\' => {
                i += 2;
                continue;
            }
            b'$' => {}
            _ => {
                i += 1;
                continue;
            }
        }
        let start = i;
        while i < bytes.len() && bytes[i] == b'$' {
            i += 1;
        }
        let n = i - start;
        if n > 2 {
            open = None;
            continue;
        }
        let before = &s[..start];
        let after = &s[i..];
        if let Some((from, width)) = open
            && n == width
            && start > from + n
            && (n == 2
                || (!before.ends_with(char::is_whitespace)
                    && !after.starts_with(|c: char| c.is_ascii_digit())))
        {
            spans.push(from..i);
            open = None;
            continue;
        }
        if n == 2 || (!after.starts_with(char::is_whitespace) && !after.is_empty()) {
            open = Some((start, n));
        }
    }
    spans
}

fn display_body(s: &str, block: Block) -> &str {
    let offset = byte_at(s, block.prefix as usize);
    s[offset..].trim()
}

impl Markdown {
    // Only unmatched display delimiters can join several lines. Keep
    // their row numbers separately so ordinary keystrokes do not scan
    // a long file for a closing dollar.
    fn update_displays(&mut self, lines: &[Line], first: usize, removed: usize, added: usize) {
        let changes = first..first + added;
        let mut dirty = false;
        self.delimiters.retain_mut(|line| {
            if *line < first {
                return true;
            }
            if *line < first + removed {
                dirty = true;
                return false;
            }
            if added != removed {
                *line = *line - removed + added;
                dirty = true;
            }
            true
        });
        for i in changes.clone() {
            let s = lines[i].text.trim();
            if s.contains("$$") && s.match_indices("$$").count() == 1 {
                self.delimiters.push(i);
                dirty = true;
            }
        }
        if self.delimiters.is_empty() {
            self.displays.clear();
            return;
        }
        if dirty {
            self.delimiters.sort_unstable();
        }
        self.displays.clear();
        let mut open = None;
        for &i in &self.delimiters {
            let b = self.rows[i].block;
            if matches!(b.kind, Kind::Code | Kind::Fence | Kind::Meta | Kind::Table) {
                open = None;
                continue;
            }
            let s = display_body(&lines[i].text, b);
            if let Some(first) = open.take()
                && s.ends_with("$$")
                && !s.ends_with(r"\$$")
                && i - first <= 256
            {
                let rows = &self.rows[first..=i];
                if rows.iter().all(|r| {
                    r.block.quote == b.quote
                        && !matches!(
                            r.block.kind,
                            Kind::Code | Kind::Fence | Kind::Meta | Kind::Table
                        )
                }) {
                    self.displays.push(first..i + 1);
                    continue;
                }
            }
            if s.starts_with("$$") {
                open = Some(i);
            }
        }
    }
}

impl Document {
    pub fn display_math(&self, line: usize) -> Range<usize> {
        let all = &self.markdown.displays;
        let i = all.partition_point(|r| r.end <= line);
        all.get(i)
            .filter(|r| r.contains(&line))
            .cloned()
            .unwrap_or_default()
    }
}

fn cells(s: &str) -> impl Iterator<Item = &str> {
    let s = s.trim();
    let s = s.strip_prefix('|').unwrap_or(s);
    let mut escaped = false;
    let math = math_ranges(s);
    let mut at = 0;
    let mut index = 0;
    s.strip_suffix('|')
        .unwrap_or(s)
        .split(move |c: char| {
            while index < math.len() && math[index].end <= at {
                index += 1;
            }
            let split = c == '|' && !escaped && !math.get(index).is_some_and(|m| m.contains(&at));
            at += c.len_utf8();
            escaped = c == '\\' && !escaped;
            split
        })
        .map(str::trim)
}

fn scan(lines: &[Line], i: usize) -> (Block, bool) {
    let s = lines[i].text.trim();
    let mut closed = false;
    let mut block = Block {
        first: i as u32,
        count: 1,
        ..Block::default()
    };
    let rest = &lines[i + 1..];
    if i == 0
        && s == "---"
        && let Some(end) = rest.iter().position(|l| l.text.trim() == "---")
    {
        block.kind = Kind::Meta;
        block.count = end as u32 + 2;
    } else if let Some((ch, n)) = fence(s) {
        block.kind = Kind::Fence;
        let end = rest.iter().position(|l| {
            let t = l.text.trim();
            t.len() >= n && t.trim_start_matches(ch).is_empty()
        });
        closed = end.is_some();
        block.count = end.map_or(rest.len() + 1, |p| p + 2) as u32;
    } else if s.contains('|')
        && let Some(divider) = rest.first().map(|l| l.text.as_str())
        && divider.contains('|')
        && cells(s).count() == cells(divider).count()
        && cells(divider).all(|c| {
            let d = c.trim_matches(':');
            !d.is_empty() && d.trim_matches('-').is_empty()
        })
    {
        block.kind = Kind::Table;
        block.count = 1 + rest.iter().take_while(|l| l.text.contains('|')).count() as u32;
    } else if s.starts_with('>')
        && (i == 0 || !quoted(&lines[i - 1]))
        && let Some(head) = callout(&lines[i].text)
    {
        block = head;
        block.first = i as u32;
        block.count = 1 + rest.iter().take_while(|l| quoted(l)).count() as u32;
    } else {
        block = single(&lines[i].text);
        block.first = i as u32;
    }
    (block, closed)
}

#[derive(Default)]
struct Row {
    // Store the distance to the first line. Inserting above a block never
    // invalidates its metadata or its cached word count.
    block: Block,
    // Zero means unknown. A count plus one fits, even for a line of isize::MAX bytes.
    words: Cell<usize>,
}
impl Row {
    fn count(&self) -> Option<usize> {
        self.words.get().checked_sub(1)
    }
}
#[derive(Default)]
pub(crate) struct Markdown {
    rows: Vec<Row>,
    delimiters: Vec<usize>,
    displays: Vec<Range<usize>>,
    // Includes every cached row. Only rows in pending may still need counting.
    total: Cell<usize>,
    pending: Cell<Range<usize>>,
}
impl Markdown {
    pub fn update(&mut self, lines: &[Line], first: usize, removed: usize, added: usize) {
        let mut i = first;
        // A table can start on the preceding line. A closing delimiter
        // anywhere can turn an initial rule into front matter.
        if i > 0 {
            i -= 1;
            i -= self.rows[i].block.first as usize;
        }
        if lines[0].text.trim() == "---"
            && self
                .rows
                .first()
                .is_none_or(|r| r.block.kind != Kind::Meta || first < r.block.count as usize)
        {
            i = 0;
        }
        let mut changed = first..first + added;
        let total = self.total.get_mut();
        for row in self
            .rows
            .splice(first..first + removed, (0..added).map(|_| Row::default()))
        {
            *total -= row.count().unwrap_or(0);
        }
        while i < lines.len() {
            let (mut b, closed) = scan(lines, i);
            b.first = 0;
            if i >= first + added && self.rows[i].block == b {
                break;
            }
            for offset in 0..b.count {
                let mut line = b;
                if b.callout != Callout::None && offset > 0 {
                    line = Block {
                        callout: b.callout,
                        fold: b.fold,
                        count: b.count,
                        ..single(&lines[i + offset as usize].text)
                    };
                }
                line.first = offset;
                if b.kind == Kind::Fence && offset > 0 && !(closed && offset + 1 == b.count) {
                    line.kind = Kind::Code;
                }
                let at = i + offset as usize;
                let row = &mut self.rows[at];
                if row.block != line {
                    *total -= row.count().unwrap_or(0);
                    let empty = matches!(line.kind, Kind::Code | Kind::Fence | Kind::Meta)
                        || lines[at].text.is_empty();
                    row.words.set(usize::from(empty));
                    row.block = line;
                    changed.start = changed.start.min(at);
                    changed.end = changed.end.max(at + 1);
                }
            }
            i += b.count as usize;
        }
        self.update_displays(lines, first, removed, added);
        let pending = self.pending.get_mut();
        if pending.start == pending.end {
            *pending = changed;
        } else {
            pending.start = pending.start.min(changed.start);
            pending.end = changed.end.max(pending.end.saturating_sub(removed) + added);
        }
    }

    fn remember(&self, i: usize, words: usize) {
        let row = &self.rows[i];
        if row.count().is_none() {
            row.words.set(words + 1);
            self.total.set(self.total.get() + words);
        }
    }
}

impl Document {
    pub fn block(&self, i: usize) -> Block {
        let mut b = self.markdown.rows[i].block;
        b.first = i as u32 - b.first;
        b
    }
    pub fn toggle_task(&mut self, i: usize) -> Option<Change> {
        let b = self.block(i);
        if b.kind != Kind::Task {
            return None;
        }
        let col = self.line(i).find('[')? + 1;
        self.break_undo();
        Some(self.replace(
            Pos { line: i, col },
            Pos {
                line: i,
                col: col + 1,
            },
            if b.checked { " " } else { "x" },
        ))
    }
    pub fn spans(&self, i: usize) -> Vec<Span> {
        let b = self.block(i);
        let s = self.line(i);
        let flags = inline_flags(s, b);
        if flags.is_empty() {
            return vec![];
        }
        let mut result = Vec::new();
        let mut from = 0;
        let mut col = 0;
        let mut style = 0;
        for (at, c) in s.char_indices() {
            if flags[at] != style {
                if style != 0 {
                    result.push(Span {
                        from,
                        to: col,
                        style,
                    });
                }
                style = flags[at];
                from = col;
            }
            col += c.len_utf16() as u32;
        }
        if style != 0 {
            result.push(Span {
                from,
                to: col,
                style,
            });
        }
        result
    }
    /// Where the link at this place leads. None next to its text.
    pub fn link(&self, i: usize, col: usize) -> Option<Link> {
        let shown = |s: &Span| s.style & LINK != 0 && s.style & MARKER == 0;
        self.spans(i)
            .iter()
            .find(|s| shown(s) && (s.from as usize..s.to as usize).contains(&col))?;
        let line = self.line(i);
        let prefix = byte_at(line, self.block(i).prefix as usize);
        let (s, at) = (&line[prefix..], byte_at(line, col) - prefix);
        let link = |target: &str, wiki| {
            Some(Link {
                target: target.trim().to_string(),
                wiki,
            })
        };
        let written = format!("x {s}");
        let found = Parser::new_ext(&written, Options::ENABLE_STRIKETHROUGH)
            .into_offset_iter()
            .find_map(|(event, range)| match event {
                Event::Start(Tag::Link { dest_url, .. }) if range.contains(&(at + 2)) => {
                    Some(dest_url.to_string())
                }
                _ => None,
            });
        if let Some(target) = found {
            return link(&target, false);
        }
        if let Some(open) = s[..at].rfind("[[")
            && let Some(n) = s[open + 2..].find("]]")
            && open + 2 + n >= at
        {
            // In a table, the bar between the name and the text is escaped.
            let name = s[open + 2..open + 2 + n].split('|').next().unwrap();
            return link(name.strip_suffix('\\').unwrap_or(name), true);
        }
        let address = addresses(s).into_iter().find(|a| a.contains(&at))?;
        link(&s[address], false)
    }
    pub fn words(&self) -> usize {
        for i in self.markdown.pending.take() {
            self.line_words(i);
        }
        self.markdown.total.get()
    }
    fn line_words(&self, i: usize) -> usize {
        let row = &self.markdown.rows[i];
        if let Some(words) = row.count() {
            return words;
        }
        let words = count_words(self.line(i), row.block);
        self.markdown.remember(i, words);
        words
    }
    /// A limited amount of work for another thread. None when words() is ready.
    pub fn word_batch(&self) -> Option<WordBatch> {
        let mut pending = self.markdown.pending.take();
        let first = pending.find(|&i| self.markdown.rows[i].count().is_none())?;
        let range = first..pending.end;
        self.markdown.pending.set(range.clone());
        // Ordinary typing and short notes need no round trip to another thread.
        if range.len() <= 4 && range.clone().all(|i| self.line(i).len() <= 256) {
            self.words();
            return None;
        }
        // Keep a whole line together for Unicode boundaries and inline markup.
        let mut batch = WordBatch::default();
        for i in range.take(256) {
            let row = &self.markdown.rows[i];
            if row.count().is_some() {
                continue;
            }
            let text = self.line(i);
            let start = batch.text.len();
            if start != 0 && start + text.len() > 64 * 1024 {
                break;
            }
            batch.text.push_str(text);
            batch.lines.push(WordLine {
                i,
                block: row.block,
                text: start..batch.text.len(),
                words: None,
            });
        }
        Some(batch)
    }

    /// An edit can change the meaning of lines it never touched, e.g. a code fence.
    pub fn accept_words(&self, batch: &WordBatch) {
        for line in &batch.lines {
            if let Some(words) = line.words
                && let Some(row) = self.markdown.rows.get(line.i)
                && row.block == line.block
                && self.line(line.i) == &batch.text[line.text.clone()]
            {
                self.markdown.remember(line.i, words);
            }
        }
    }
}

struct WordLine {
    i: usize,
    block: Block,
    text: Range<usize>,
    words: Option<usize>,
}

#[derive(Default)]
pub struct WordBatch {
    lines: Vec<WordLine>,
    text: String,
}

impl WordBatch {
    pub fn count(&mut self) {
        for line in &mut self.lines {
            line.words = Some(count_words(&self.text[line.text.clone()], line.block));
        }
    }
}

fn count_words(s: &str, b: Block) -> usize {
    if matches!(b.kind, Kind::Fence | Kind::Code | Kind::Meta) {
        return 0;
    }
    let flags = inline_flags(s, b);
    if !flags.contains(&MARKER) {
        return s.unicode_words().count();
    }
    let mut visible = String::with_capacity(s.len());
    for (at, c) in s.char_indices() {
        if flags[at] != MARKER {
            visible.push(c);
        }
    }
    visible.unicode_words().count()
}

fn inline_flags(s: &str, b: Block) -> Vec<u16> {
    if matches!(b.kind, Kind::Code | Kind::Fence | Kind::Meta) {
        return vec![];
    }
    let offset = byte_at(s, b.prefix as usize);
    if s.len() > 10000 && utf16_len(s) > 10000 {
        return Vec::new();
    }
    let mut flags = vec![0; s.len()];
    flags[..offset].fill(MARKER);
    let body = &s[offset..];
    let math = math_ranges(body);
    if math.is_empty() {
        inline(body, &mut flags[offset..]);
    } else {
        let mut plain = body.to_owned();
        for range in &math {
            plain.replace_range(range.clone(), &"x".repeat(range.len()));
        }
        inline(&plain, &mut flags[offset..]);
        for range in math {
            let style = if body[range.clone()].starts_with("$$") {
                DISPLAY
            } else {
                MATH
            };
            flags[offset..][range].fill(style);
        }
    }
    if b.kind == Kind::Table {
        // A bar that belongs to the text, not to the table.
        let mut escaped = false;
        for (at, c) in s.char_indices() {
            if c == '|' && escaped && flags[at] & (MATH | DISPLAY) == 0 {
                flags[at - 1] |= MARKER;
            }
            escaped = c == '\\' && !escaped;
        }
    }
    flags
}

/// One entry of the front matter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Property {
    pub name: String,
    pub values: Vec<String>,
    /// Written as a list, even if there is only one value in it.
    pub list: bool,
    /// Where its last value stands.
    pub line: usize,
}

impl Document {
    /// The front matter as names and values. None if there is none, or if it
    /// has something in it that these could not show.
    pub fn properties(&self) -> Option<Vec<Property>> {
        let block = self.block(0);
        if block.kind != Kind::Meta {
            return None;
        }
        let end = block.count as usize - 1;
        let mut found: Vec<Property> = Vec::new();
        for i in 1..end {
            let s = self.line(i).trim_end();
            let t = s.trim_start();
            if t.is_empty() || t.starts_with('#') {
                continue;
            }
            if let Some(item) = t.strip_prefix('-')
                && (item.is_empty() || item.starts_with([' ', '\t']))
            {
                let last = found.last_mut().filter(|p| p.list)?;
                last.values.extend(scalar(item)?);
                last.line = i;
                continue;
            }
            if t.len() < s.len() {
                return None;
            }
            let (name, value) = s
                .split_once(": ")
                .or_else(|| s.strip_suffix(':').map(|name| (name, "")))?;
            // A list may follow, or nothing at all.
            let items = value
                .trim()
                .strip_prefix('[')
                .filter(|v| !v.starts_with('['))
                .map(|v| v.strip_suffix(']').map(flow));
            let (values, list) = match items {
                Some(items) => (items??, true),
                None => (
                    scalar(value)?.into_iter().collect(),
                    value.trim().is_empty(),
                ),
            };
            found.push(Property {
                name: scalar(name)??,
                values,
                list,
                line: i,
            });
        }
        (!found.is_empty()).then_some(found)
    }
}

// The outer option is None for YAML that is more than a plain value, the inner
// one for no value.
fn scalar(s: &str) -> Option<Option<String>> {
    let s = s.trim();
    for quote in ['"', '\''] {
        if let Some(rest) = s.strip_prefix(quote) {
            let text = rest.strip_suffix(quote)?;
            return Some(Some(if quote == '"' {
                text.replace("\\\"", "\"").replace("\\\\", "\\")
            } else {
                text.replace("''", "'")
            }));
        }
    }
    let s = s.split(" #").next()?.trim_end();
    if s.starts_with(['{', '|', '>', '&', '*', '!', '%', '@', '`'])
        || s.contains(": ")
        || s.ends_with(':')
    {
        return None;
    }
    Some((!s.is_empty()).then(|| s.to_owned()))
}

fn flow(s: &str) -> Option<Vec<String>> {
    let mut parts = Vec::new();
    let (mut start, mut quote) = (0, None);
    for (i, c) in s.char_indices() {
        match (c, quote) {
            ('"' | '\'', None) => quote = Some(c),
            (_, Some(q)) if c == q => quote = None,
            (',', None) => {
                parts.push(&s[start..i]);
                start = i + 1;
            }
            _ => (),
        }
    }
    parts.push(&s[start..]);
    let mut values = Vec::new();
    for part in parts {
        values.extend(scalar(part)?);
    }
    Some(values)
}

fn wrap(flags: &mut [u16], start: usize, end: usize, style: u16) {
    if start >= end || end > flags.len() {
        return;
    }
    flags[..start].fill(MARKER);
    for f in &mut flags[start..end] {
        if *f != MARKER {
            *f |= style;
        }
    }
    flags[end..].fill(MARKER);
}

fn inline(s: &str, flags: &mut [u16]) {
    let addresses = addresses(s);
    if addresses.is_empty() && !s.contains(['*', '_', '~', '`', '[', '#', '=', '<']) {
        return;
    }
    // Force paragraph context, even for a tab or three backticks at
    // column zero. Block markers have already been classified above.
    let mut paragraph = format!("x {s}");
    for a in &addresses {
        // Same length, but nothing in an address may open or close a style.
        let plain = s[a.clone()].replace(['*', '_', '~'], "x");
        paragraph.replace_range(a.start + 2..a.end + 2, &plain);
    }
    for (event, range) in
        Parser::new_ext(&paragraph, Options::ENABLE_STRIKETHROUGH).into_offset_iter()
    {
        if range.start < 2 {
            continue;
        }
        let range = range.start - 2..range.end - 2;
        let part = &s[range.clone()];
        let dest = &mut flags[range];
        let n = part.len();
        match event {
            Event::Start(Tag::Strong) => wrap(dest, 2, n - 2, BOLD),
            Event::Start(Tag::Emphasis) => wrap(dest, 1, n - 1, ITALIC),
            Event::Start(Tag::Strikethrough) => {
                let width = if part.starts_with("~~") { 2 } else { 1 };
                wrap(dest, width, n - width, STRIKE)
            }
            Event::Start(Tag::Link { .. } | Tag::Image { .. }) => {
                if part.starts_with('<') {
                    wrap(dest, 1, n - 1, LINK)
                } else if let Some(end) = part.find("](") {
                    wrap(dest, if part.starts_with('!') { 2 } else { 1 }, end, LINK)
                }
            }
            Event::Code(_) => {
                let width = n - part.trim_start_matches('`').len();
                wrap(dest, width, n - width, CODE)
            }
            _ => {}
        }
    }
    // Code keeps its look, and the target of a written link stays what it is.
    for a in addresses.iter().filter(|a| !s[..a.start].ends_with("](")) {
        for f in &mut flags[a.clone()] {
            if *f & (CODE | MARKER) == 0 {
                *f |= LINK;
            }
        }
    }
    extras(s, flags, &addresses)
}

// Bare web addresses, without the punctuation of the sentence around them.
fn addresses(s: &str) -> Vec<Range<usize>> {
    let mut found: Vec<Range<usize>> = Vec::new();
    for (colon, _) in s.match_indices("://") {
        let scheme = ["https", "http"].into_iter().find(|name| {
            let head = &s.as_bytes()[..colon];
            head.len() >= name.len()
                && head[head.len() - name.len()..].eq_ignore_ascii_case(name.as_bytes())
        });
        let Some(start) = scheme.map(|name| colon - name.len()) else {
            continue;
        };
        if s[..start].ends_with(char::is_alphanumeric)
            || found.last().is_some_and(|last| start < last.end)
        {
            continue;
        }
        let body = colon + 3;
        let stop = |c: char| {
            c.is_whitespace()
                || c.is_control()
                || matches!(c, '<' | '>' | '[' | ']' | '`' | '"' | '|')
        };
        let mut end = s[body..].find(stop).map_or(s.len(), |n| body + n);
        while let Some(c) = s[body..end].chars().next_back() {
            let rest = &s[body..end];
            let outside = match c {
                '.' | ',' | ':' | ';' | '?' | '!' | '\'' | '’' | '”' | '»' | '…' => true,
                ')' => rest.matches(')').count() > rest.matches('(').count(),
                // A mark opened before the address closes after it.
                '*' | '_' | '~' => s[..start].contains(c),
                '=' => rest.ends_with("==") && s[..start].contains("=="),
                _ => false,
            };
            if !outside {
                break;
            }
            end -= c.len_utf8();
        }
        if s[body..end].contains(char::is_alphanumeric) {
            found.push(start..end);
        }
    }
    found
}

fn extras(s: &str, flags: &mut [u16], addresses: &[Range<usize>]) {
    let mut i = 0;
    while i < s.len() {
        if let Some(a) = addresses.iter().find(|a| a.contains(&i)) {
            i = a.end;
            continue;
        }
        let t = &s[i..];
        let c = t.chars().next().unwrap();
        if c == '\\' {
            i += 1 + t[1..].chars().next().map_or(0, char::len_utf8);
            continue;
        }
        if flags[i] & (CODE | MARKER) != 0 {
            i += c.len_utf8();
            continue;
        }
        if t.starts_with("[[")
            && let Some(n) = t[2..].find("]]")
        {
            let end = i + 2 + n;
            let start = t[2..2 + n].find('|').map_or(2, |p| p + 3);
            let outer = flags[i];
            flags[i..end + 2].fill(outer);
            if !t[start..2 + n].trim().is_empty() {
                wrap(&mut flags[i..end + 2], start, n + 2, LINK);
            }
            i = end + 2;
            continue;
        }
        if let Some(tail) = t.strip_prefix("==")
            && !s[..i]
                .ends_with(|c: char| c.is_alphanumeric() || matches!(c, '=' | '_' | '/' | '?'))
            && !tail.starts_with(|c: char| c.is_whitespace() || c == '=')
            && let Some((n, _)) = tail.match_indices("==").find(|(n, _)| {
                *n > 0
                    && !tail[..*n].ends_with(|c: char| c.is_whitespace() || matches!(c, '=' | '\\'))
                    && !tail[*n + 2..].starts_with('=')
                    && flags[i + 2 + *n] & (MARKER | CODE) == 0
            })
        {
            wrap(&mut flags[i..i + n + 4], 2, n + 2, HIGHLIGHT);
            i += n + 4;
            continue;
        }
        if c == '#'
            && (i == 0
                || s[..i].ends_with(|c: char| c.is_whitespace() || matches!(c, '(' | '[' | '{')))
        {
            let len = t[1..]
                .chars()
                .take_while(|c| {
                    c.is_alphanumeric()
                        || unicode_normalization::char::is_combining_mark(*c)
                        || matches!(c, '_' | '-' | '/')
                })
                .map(char::len_utf8)
                .sum::<usize>();
            if len > 0 && t[1..1 + len].contains(char::is_alphabetic) {
                for f in &mut flags[i..=i + len] {
                    *f |= TAG;
                }
            }
        }
        i += c.len_utf8();
    }
}
