// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Follow unchanged runs first, then account for moves using only removed
//! lines. A copy, unlike a move, belongs to the writer of the new version.
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Author {
    pub agent: String,
    pub model: String,
    pub session: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
    #[serde(default)]
    pub approved: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub origin: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<i64>,
    #[serde(skip)]
    pub remote: bool,
    #[serde(skip)]
    pub unsaved: bool,
}

impl Author {
    pub fn named(name: &str) -> Self {
        Self {
            agent: name.into(),
            ..Self::default()
        }
    }
    pub fn owner(&self) -> bool {
        matches!(self.agent.as_str(), "old" | "you")
    }
    pub fn withheld(&self) -> bool {
        self.origin == "outside"
            || (self.origin.is_empty() && matches!(self.agent.as_str(), "outside" | "unknown" | ""))
    }
    pub fn label(&self) -> String {
        let agent = agent_name(&self.agent);
        // An agent can only say that these are the owner's words.
        if self.origin == "you" && !self.owner() && !matches!(agent, "" | "unknown") {
            return format!("you, through {agent}");
        }
        if !self.origin.is_empty() {
            return self.origin.clone();
        }
        if self.owner() {
            return "you".into();
        }
        let mut s = agent.to_owned();
        if !self.model.is_empty() {
            s.push_str(" · ");
            s.push_str(&self.model);
        }
        s
    }
}

/// The name people know an agent by.
pub fn agent_name(id: &str) -> &str {
    match id {
        "claude" => "Claude Code",
        "codex" => "Codex",
        "opencode" => "OpenCode",
        "antigravity" => "Antigravity",
        "copilot" => "Copilot",
        "cursor" => "Cursor",
        "grok" => "Grok",
        "pi" => "Pi",
        other => other,
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Hunk {
    pub at: usize,
    pub before: String,
    pub after: String,
}

pub struct Change {
    pub authors: Vec<Author>,
    pub hunks: Vec<Hunk>,
}

pub fn rows(s: &str) -> impl Iterator<Item = &str> {
    s.strip_prefix('\u{feff}').unwrap_or(s).lines()
}

// Looking for the longest run again and again takes quadratic time when
// thousands of lines change here and there. Pair equal lines by their order
// instead and keep the longest chain of pairs that do not cross.
fn chain(a: &[&str], b: &[&str]) -> Vec<(usize, usize)> {
    let mut places: HashMap<_, VecDeque<_>> = HashMap::new();
    for (j, t) in b.iter().enumerate() {
        places.entry(*t).or_default().push_back(j)
    }
    let pairs = a
        .iter()
        .enumerate()
        .filter_map(|(i, t)| Some((i, places.get_mut(t)?.pop_front()?)))
        .collect::<Vec<_>>();
    // The smallest end of a chain of each length, and what came before it.
    let mut ends: Vec<usize> = vec![];
    let mut before = vec![None; pairs.len()];
    for (n, &(_, j)) in pairs.iter().enumerate() {
        let k = ends.partition_point(|&e| pairs[e].1 < j);
        before[n] = k.checked_sub(1).map(|k| ends[k]);
        if k == ends.len() {
            ends.push(n)
        } else {
            ends[k] = n
        }
    }
    let mut next = ends.last().copied();
    let mut result = vec![];
    while let Some(n) = next {
        result.push(pairs[n]);
        next = before[n]
    }
    result.reverse();
    result
}

const LARGE: usize = 4000;

// Longest matching contiguous run, breaking ties by the earliest old
// position, then the earliest new one. Subdivide on either side of it.
fn anchors(a: &[&str], b: &[&str]) -> Vec<(usize, usize, usize)> {
    let mut index: HashMap<_, Vec<_>> = HashMap::new();
    for (j, t) in b.iter().enumerate() {
        index.entry(*t).or_default().push(j)
    }
    let mut result = Vec::new();
    let same = |(x, y): &(&&str, &&str)| x == y;
    let start = a.iter().zip(b).take_while(same).count();
    let rest = a.len().min(b.len()) - start;
    let end = a.iter().rev().zip(b.iter().rev()).take(rest);
    let end = end.take_while(same).count();
    result.push((0, 0, start));
    result.push((a.len() - end, b.len() - end, end));
    let mut todo = vec![];
    let (mut x, mut y) = (start, start);
    let (hi, top) = (a.len() - end, b.len() - end);
    if hi - x + top - y > LARGE {
        let (from, to) = (x, y);
        for (i, j) in chain(&a[from..hi], &b[to..top]) {
            let (i, j) = (i + from, j + to);
            todo.push((x, i, y, j));
            result.push((i, j, 1));
            (x, y) = (i + 1, j + 1);
        }
    }
    todo.push((x, hi, y, top));
    let mut lengths = vec![(0, 0); b.len() + 1];
    let mut generation = 0;
    while let Some((lo, hi, start, end)) = todo.pop() {
        // What is still large here has next to nothing in common.
        if lo == hi || start == end || hi - lo + end - start > LARGE * 2 {
            continue;
        }
        generation += 1;
        let mut best = (0, 0, 0);
        for (i, t) in a.iter().enumerate().take(hi).skip(lo) {
            generation += 1;
            let Some(js) = index.get(t) else { continue };
            // A page of identical separators must not cost quadratic time.
            if js.len() > 512 && hi - lo > 1024 {
                continue;
            }
            for &j in js[js.partition_point(|&j| j < start)..js.partition_point(|&j| j < end)]
                .iter()
                .rev()
            {
                let (g, k) = lengths[j];
                let n = if g + 1 == generation { k + 1 } else { 1 };
                lengths[j + 1] = (generation, n);
                if n > best.2 || (n == best.2 && i + 1 - n == best.0 && j + 1 - n < best.1) {
                    best = (i + 1 - n, j + 1 - n, n)
                }
            }
        }
        let (mut i, mut j, mut n) = best;
        if n == 0 {
            i = lo;
            j = start;
        }
        while i > lo && j > start && a[i - 1] == b[j - 1] {
            i -= 1;
            j -= 1;
            n += 1
        }
        while i + n < hi && j + n < end && a[i + n] == b[j + n] {
            n += 1
        }
        if n > 0 {
            result.push((i, j, n));
            todo.extend([(lo, i, start, j), (i + n, hi, j + n, end)]);
        }
    }
    result.retain(|r| r.2 > 0);
    result.sort_unstable();
    result.push((a.len(), b.len(), 0));
    result
}

// The part of a line that is new compared with the line it replaces, in
// whole words. An editing tool often names only those.
fn fresh<'a>(old: &str, new: &'a str) -> Option<&'a str> {
    let common = |a: &mut dyn Iterator<Item = (char, char)>| {
        a.take_while(|(x, y)| x == y)
            .map(|(x, _)| x.len_utf8())
            .sum::<usize>()
    };
    let start = common(&mut old.chars().zip(new.chars()));
    let end = common(&mut old[start..].chars().rev().zip(new[start..].chars().rev()));
    // Otherwise it is another line and not this one changed.
    if (start + end) * 2 < old.len() {
        return None;
    }
    let from = new[..start]
        .rfind(char::is_whitespace)
        .map_or(0, |i| i + new[i..].chars().next().map_or(1, char::len_utf8));
    let to = new.len() - end;
    let to = new[to..]
        .find(char::is_whitespace)
        .map_or(new.len(), |i| to + i);
    let part = new.get(from..to)?.trim();
    (part.chars().count() >= 3).then_some(part)
}

/// What the writer was running and what others were running meanwhile.
pub type Overlap<'a> = (&'a str, &'a [(String, Author)]);

pub fn follow(
    old: &str,
    authors: &[Author],
    new: &str,
    writer: &Author,
    overlap: Option<Overlap>,
) -> Change {
    let a = rows(old).collect::<Vec<_>>();
    let b = rows(new).collect::<Vec<_>>();
    let before = old.split_inclusive('\n').collect::<Vec<_>>();
    let after = new.split_inclusive('\n').collect::<Vec<_>>();
    let mut left: HashMap<_, VecDeque<_>> = HashMap::new();
    let mut result = vec![None; b.len()];
    // The removed lines each new line stands in place of.
    let mut instead = vec![0..0; b.len()];
    let mut hunks = vec![];
    let (mut x, mut y) = (0, 0);
    for (i, j, n) in anchors(&a, &b) {
        for k in x..i {
            left.entry(a[k]).or_default().push_back(&authors[k]);
        }
        instead[y..j].fill(x..i);
        if i > x || j > y {
            hunks.push(Hunk {
                at: y + 1,
                before: before[x..i].concat(),
                after: after[y..j].concat(),
            });
        }
        for k in 0..n {
            result[j + k] = Some(authors[i + k].clone());
            if before[i + k] != after[j + k] {
                hunks.push(Hunk {
                    at: j + k + 1,
                    before: before[i + k].into(),
                    after: after[j + k].into(),
                });
            }
        }
        (x, y) = (i + n, j + n);
    }
    let authors = b
        .into_iter()
        .zip(result)
        .zip(instead)
        .map(|((t, known), instead)| {
            if let Some(w) = known {
                return w;
            }
            if !t.trim().is_empty()
                && let Some(w) = left.get_mut(t).and_then(VecDeque::pop_front)
            {
                return w.clone();
            }
            // Crossing a line out does not make it somebody else's.
            if let Some(w) = crate::replaced::crossed_out(t)
                .and_then(|old| left.get_mut(old.as_str())?.pop_front())
            {
                return w.clone();
            }
            let named = |command: &str| {
                command.contains(t)
                    || a[instead.start..instead.end.min(instead.start + 50)]
                        .iter()
                        .filter_map(|old| fresh(old, t))
                        .any(|part| command.contains(part))
            };
            let Some((command, others)) = overlap else {
                return writer.clone();
            };
            if t.trim().is_empty() {
                return writer.clone();
            }
            // Whoever looks first may be looking at the work of another.
            let mut others = others.iter().filter(|(c, _)| named(c)).map(|(_, a)| a);
            match (named(command), others.next()) {
                (true, None) => writer.clone(),
                (false, Some(a)) if others.all(|b| b.session == a.session) => a.clone(),
                _ => Author::named("unknown"),
            }
        })
        .collect();
    // A lone byte order mark has no row, but still needs a reversible edit.
    if old != new && (old == "\u{feff}" || new == "\u{feff}") {
        hunks = vec![Hunk {
            at: 1,
            before: old.into(),
            after: new.into(),
        }];
    }
    Change { authors, hunks }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn moves_copies_and_overlap() {
        let a = Author::named("claude");
        let b = Author::named("codex");
        let change = follow(
            "bir\r\niki\r\nüç",
            &[a.clone(), a.clone(), a.clone()],
            "iki\r\nüç\r\nbir\r\niki\r\nşüşə",
            &b,
            Some(("şüşə", &[])),
        );
        assert_eq!(
            change.authors,
            [Author::named("unknown"), a.clone(), a.clone(), a, b]
        );
    }

    #[test]
    fn a_word_changed_during_an_overlap() {
        let old = "Görüş bazar ertəsi olacaq\nBaşqa sətir";
        let new = "Görüş çərşənbə günü olacaq\nBaşqa cümlə yazdım";
        let (a, b) = (Author::named("old"), Author::named("claude"));
        let change = follow(
            old,
            &[a.clone(), a],
            new,
            &b,
            Some(("bazar ertəsi\nçərşənbə günü", &[])),
        );
        assert_eq!(change.authors, [b, Author::named("unknown")]);
    }

    #[test]
    fn many_scattered_changes_in_a_long_note_are_quick() {
        let n = 60_000;
        let line = |i: usize, new: bool| format!("sətir {i}{}\n", if new { " yeni" } else { "" });
        let old = (0..n).map(|i| line(i, false)).collect::<String>();
        let new = (0..n).map(|i| line(i, i % 2 == 0)).collect::<String>();
        let (a, b) = (Author::named("old"), Author::named("codex"));
        let start = std::time::Instant::now();
        let change = follow(&old, &vec![a.clone(); n], &new, &b, None);
        assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
        for (i, who) in change.authors.iter().enumerate() {
            assert_eq!(who, if i % 2 == 0 { &b } else { &a })
        }
    }
}
