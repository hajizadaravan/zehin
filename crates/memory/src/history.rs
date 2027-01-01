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
        if !self.origin.is_empty() {
            return self.origin.clone();
        }
        if self.owner() {
            return "you".into();
        }
        let mut s = match self.agent.as_str() {
            "codex" => "Codex",
            "claude" => "Claude Code",
            other => other,
        }
        .to_owned();
        if !self.model.is_empty() {
            s.push_str(" · ");
            s.push_str(&self.model);
        }
        s
    }
}

#[derive(Serialize, Deserialize)]
pub struct Hunk {
    at: usize,
    before: String,
    after: String,
}

pub struct Change {
    pub authors: Vec<Author>,
    pub hunks: Vec<Hunk>,
}

pub fn rows(s: &str) -> impl Iterator<Item = &str> {
    s.strip_prefix('\u{feff}').unwrap_or(s).lines()
}

// Longest matching contiguous run, breaking ties by the earliest old
// position, then the earliest new one. Subdivide on either side of it.
fn anchors(a: &[&str], b: &[&str]) -> Vec<(usize, usize, usize)> {
    let mut index: HashMap<_, Vec<_>> = HashMap::new();
    for (j, t) in b.iter().enumerate() {
        index.entry(*t).or_default().push(j)
    }
    let mut result = Vec::new();
    let mut todo = vec![(0, a.len(), 0, b.len())];
    let mut lengths = vec![(0, 0); b.len() + 1];
    let mut generation = 0;
    while let Some((lo, hi, start, end)) = todo.pop() {
        if lo == hi || start == end {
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
    result.sort_unstable();
    result.push((a.len(), b.len(), 0));
    result
}

pub fn follow(
    old: &str,
    authors: &[Author],
    new: &str,
    writer: &Author,
    overlap: Option<&str>,
) -> Change {
    let a = rows(old).collect::<Vec<_>>();
    let b = rows(new).collect::<Vec<_>>();
    let before = old.split_inclusive('\n').collect::<Vec<_>>();
    let after = new.split_inclusive('\n').collect::<Vec<_>>();
    let mut left: HashMap<_, VecDeque<_>> = HashMap::new();
    let mut result = vec![None; b.len()];
    let mut hunks = vec![];
    let (mut x, mut y) = (0, 0);
    for (i, j, n) in anchors(&a, &b) {
        for k in x..i {
            left.entry(a[k]).or_default().push_back(&authors[k]);
        }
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
        .map(|(t, known)| {
            if let Some(w) = known {
                return w;
            }
            if !t.trim().is_empty()
                && let Some(w) = left.get_mut(t).and_then(VecDeque::pop_front)
            {
                return w.clone();
            }
            if overlap.is_some_and(|command| !command.contains(t)) {
                Author::named("unknown")
            } else {
                writer.clone()
            }
        })
        .collect();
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
            Some("şüşə"),
        );
        assert_eq!(
            change.authors,
            [Author::named("unknown"), a.clone(), a.clone(), a, b]
        );
    }
}
