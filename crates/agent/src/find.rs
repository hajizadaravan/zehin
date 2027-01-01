// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::{
    collections::{HashMap, HashSet},
    fs, io,
};
use zehin_core::search::{Index, ask::Passage};
use zehin_memory::{Memory, rows};

pub const NOTHING: &str = "Nothing in the notes seems to answer this.";

pub fn search(m: &Memory, phrases: &[String]) -> io::Result<String> {
    let mut index = Index::new(&m.root, &m.state);
    index.refresh(|| false)?;
    let ranked = index.ask(phrases)?;
    Ok(display(m, &ranked)?.0)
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
pub fn display(m: &Memory, ranked: &[Passage]) -> io::Result<(String, Vec<String>)> {
    let mut result = String::new();
    let mut notes = vec![];
    let mut seen = HashSet::new();
    let mut authors = HashMap::new();
    let mut entries = vec![];
    for p in ranked {
        if entries.len() >= 6 {
            break;
        }
        if !seen.insert((&p.path, &p.sentence)) {
            continue;
        }
        let Ok(path) = m.path(&p.path) else { continue };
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
        let who = writers[p.line - 1].label();
        let header = format!(
            "{}:{} · {} · {} · {}\n",
            path.display(),
            p.line,
            cut(&p.heading, 125),
            p.date,
            who
        );
        entries.push((p, header));
    }
    if entries.is_empty() {
        return Ok((format!("{NOTHING}\n"), vec![]));
    }
    let mut left = 4000usize;
    let mut budget = vec![];
    for (p, h) in &entries {
        let fixed = h.chars().count() + 4;
        if left < fixed + 40 {
            break;
        }
        let s = cut(&p.sentence, (left - fixed).min(1100));
        left -= fixed + s.chars().count();
        budget.push(s);
    }
    let mut context = vec![(String::new(), String::new()); budget.len()];
    for (i, (p, _)) in entries.iter().take(budget.len()).enumerate() {
        {
            let (a, b) = &mut context[i];
            for (line, dest) in [(&p.before, a), (&p.after, b)] {
                let n = line.chars().count() + 3;
                if !line.trim().is_empty() && n <= left && !seen.contains(&(&p.path, line)) {
                    *dest = format!("  {line}\n");
                    left -= n;
                }
            }
        }
    }
    for (((p, h), s), (before, after)) in entries.iter().zip(budget).zip(context) {
        result += &format!("{h}{before}> {s}\n{after}\n");
        notes.push(p.path.clone());
    }
    Ok((result, notes))
}
