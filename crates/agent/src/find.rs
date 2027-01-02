// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::{
    collections::{HashMap, HashSet},
    fs, io,
    path::Path,
};
use zehin_core::search::{
    Index,
    ask::{Answer, Fit, Passage},
};
use zehin_memory::{Memory, Roles, replaced, rows, shown, starter};

pub const NOTHING: &str = "Nothing in the notes seems to answer this.";
pub const PARTLY: &str = "These lines have part of what was asked:";
pub const UNCLEAR: &str = "Nothing in the notes clearly answers this. The closest lines:";

/// Reading the notes takes the most time and needs no lock.
pub fn ask(root: &Path, state: &Path, phrases: &[String]) -> io::Result<Answer> {
    let mut index = Index::for_agents(root, state);
    index.refresh(|| false)?;
    index.ask(phrases, Roles::of(root).archive.trim_end_matches('/'))
}

pub struct Shown {
    pub text: String,
    /// Note and line of every passage, best first.
    pub found: Vec<(String, usize)>,
}

fn cut(s: &str, n: usize) -> String {
    let marker = " … [cut]";
    if s.chars().count() <= n {
        return s.into();
    }
    let mut s = s
        .chars()
        .take(n.saturating_sub(marker.chars().count()))
        .collect::<String>();
    s.push_str(marker);
    s
}
/// A long line around the place that was found, from one sentence end to another.
fn excerpt(p: &Passage, n: usize) -> String {
    let s = p.sentence.as_str();
    if s.chars().count() <= n.min(700) {
        return s.into();
    }
    let n = n.min(700);
    if p.spot.is_empty() {
        return cut(s, n);
    }
    let size = s[p.spot.clone()].chars().count();
    let room = n.saturating_sub(size + 16) / 2;
    let back = s[..p.spot.start].char_indices().rev().take(room).last();
    let mut from = back.map_or(p.spot.start, |(i, _)| i);
    if from > 0 {
        let lead = &s[from..p.spot.start];
        from += lead
            .find(['.', '!', '?'])
            .map(|i| i + 1)
            .or_else(|| lead.find(' '))
            .unwrap_or(0);
    }
    let rest = s[from..].trim_start();
    let gap = if from > 0 { "… " } else { "" };
    format!("{gap}{}", cut(rest, n - gap.chars().count()))
}
pub fn display(m: &Memory, answer: &Answer) -> io::Result<Shown> {
    let mut result = String::new();
    let mut found = vec![];
    let mut seen = HashSet::new();
    let mut authors = HashMap::new();
    let mut entries = vec![];
    for p in &answer.passages {
        if entries.len() >= 6 {
            break;
        }
        if starter::explains(&p.sentence) {
            continue;
        }
        // The search found it here. A name agents may not write to can
        // still be read.
        let path = m.root.join(&p.path);
        if !authors.contains_key(&p.path) {
            let Ok(raw) = fs::read_to_string(&path) else {
                continue;
            };
            let writers = m.authors(&p.path, &raw);
            authors.insert(p.path.clone(), (raw, writers));
        }
        let (raw, writers) = &authors[&p.path];
        if rows(raw).nth(p.line - 1) != Some(&p.sentence) {
            continue;
        }
        // In place of a crossed out line stands the one that holds now.
        let (mut line, mut sentence) = (p.line, p.sentence.as_str());
        while let Some(old) = replaced::crossed_out(sentence)
            && let Some((at, now)) = replaced::successor(raw, &old)
            && at + 1 > line
        {
            (line, sentence) = (at + 1, now)
        }
        let mut now = Passage {
            path: p.path.clone(),
            line,
            heading: p.heading.clone(),
            date: p.date.clone(),
            sentence: sentence.into(),
            spot: p.spot.clone(),
            score: p.score,
        };
        if line != p.line {
            let (heading, day) = replaced::whereabouts(raw, line - 1);
            now.heading = heading.into();
            now.date = day.unwrap_or(&p.date).into();
            now.spot = 0..0
        }
        let p = now;
        if !seen.insert((p.path.clone(), p.sentence.clone())) {
            continue;
        }
        let who = writers[p.line - 1].label();
        let header = format!(
            "{}:{} · {} · {} · {}\n",
            shown(&path),
            p.line,
            cut(&p.heading, 125),
            p.date,
            who
        );
        entries.push((p, header));
    }
    if entries.is_empty() {
        return Ok(Shown {
            text: format!("{NOTHING}\n"),
            found,
        });
    }
    let (lead, label, words) = match answer.fit {
        Fit::Clear => ("", "", &answer.missing),
        Fit::Partly => (PARTLY, "Not in the best one", &answer.missing),
        Fit::Weak => (UNCLEAR, "In no note", &answer.absent),
    };
    if !lead.is_empty() {
        result = format!("{lead}\n");
        if !words.is_empty() {
            result += &format!("{label}: {}\n", cut(&words.join(", "), 200));
        }
        result.push('\n');
    }
    let mut left = 4000 - result.chars().count();
    let mut budget = vec![];
    for (p, h) in &entries {
        let fixed = h.chars().count() + 4;
        if left < fixed + 40 {
            break;
        }
        let s = excerpt(p, left - fixed);
        left -= fixed + s.chars().count();
        budget.push(s);
    }
    // The answer is often a few lines further on. What is best gets the most
    // room, and no line is shown twice.
    let mut taken = (entries.iter().take(budget.len()))
        .map(|(p, _)| (p.path.clone(), p.line))
        .collect::<HashSet<_>>();
    let mut context = vec![(String::new(), String::new()); budget.len()];
    for (i, (p, _)) in entries.iter().take(budget.len()).enumerate() {
        let (raw, writers) = &authors[&p.path];
        let lines = rows(raw).collect::<Vec<_>>();
        // The name above the answer does not stand for its neighbours.
        let strange = |n: usize| writers[n - 1].withheld() && !writers[n - 1].approved;
        let reach = if i < 3 { 5 } else { 1 };
        let mut open = [true; 2];
        for step in 1..=reach {
            for (side, open) in open.iter_mut().enumerate() {
                let at = if side == 0 {
                    p.line.checked_sub(step)
                } else {
                    Some(p.line + step)
                };
                let line = at
                    .filter(|&n| n > 0)
                    .and_then(|n| Some((n, lines.get(n - 1)?)));
                let Some((n, line)) = line.filter(|_| *open) else {
                    continue;
                };
                let mark = match strange(n) && !strange(p.line) {
                    true => " [outside]",
                    false => "",
                };
                let size = line.chars().count() + mark.len() + 3;
                let part = line.starts_with('#') || *line == "---";
                if (part && step > 1) || size > left.min(500) || !taken.insert((p.path.clone(), n))
                {
                    *open = false;
                } else if !line.trim().is_empty() {
                    left -= size;
                    if side == 0 {
                        context[i].0.insert_str(0, &format!("  {line}{mark}\n"))
                    } else {
                        context[i].1 += &format!("  {line}{mark}\n")
                    }
                }
            }
        }
    }
    for (((p, h), s), (before, after)) in entries.iter().zip(budget).zip(context) {
        result += &format!("{h}{before}> {s}\n{after}\n");
        found.push((p.path.clone(), p.line));
    }
    Ok(Shown {
        text: result,
        found,
    })
}
