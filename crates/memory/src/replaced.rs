// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A line that no longer holds stays in its place, crossed out, with the
//! day of the line that holds now. That one names the words it replaced, so
//! a search for the old words finds it. Both are plain Markdown.
use crate::{depth, properties, rows, starter};
use zehin_core::fold;

/// What makes a line an item of a list, and the rest of it.
fn split(line: &str) -> (&str, &str) {
    let text = line.trim_start();
    let digits = text.trim_start_matches(|c: char| c.is_ascii_digit());
    let numbered = (digits.len() < text.len())
        .then(|| digits.strip_prefix(". ").or(digits.strip_prefix(") ")))
        .flatten();
    let marked = ["- [ ] ", "- [x] ", "- [X] ", "- ", "* ", "+ "];
    let text = (marked.iter().find_map(|m| text.strip_prefix(m)))
        .or(numbered)
        .unwrap_or(text);
    line.split_at(line.len() - text.len())
}

fn is_day(s: &str) -> bool {
    s.len() == 10
        && (s.bytes().enumerate()).all(|(i, b)| match i {
            4 | 7 => b == b'-',
            _ => b.is_ascii_digit(),
        })
}

pub fn cross_out(line: &str, day: &str) -> String {
    let (lead, text) = split(line.trim_end());
    format!("{lead}~~{text}~~ → {day}")
}

/// What a crossed out line said before.
pub fn crossed_out(line: &str) -> Option<String> {
    let (lead, text) = split(line.trim_end());
    let (old, day) = text.strip_prefix("~~")?.rsplit_once("~~ → ")?;
    is_day(day).then(|| format!("{lead}{old}"))
}

// The day a line begins with, and the rest of it.
pub(super) fn dated(line: &str) -> (Option<&str>, &str) {
    let (_, text) = split(line);
    match text.split_once(" · ") {
        Some((day, rest)) if is_day(day) => (Some(day), rest),
        _ => (None, text),
    }
}

// The words of a line, without its day and what it replaced itself.
fn words(line: &str) -> &str {
    let (_, text) = dated(line);
    text.rsplit_once(" (← ").map_or(text, |(s, _)| s).trim()
}

/// Goes behind the line that holds now.
pub fn instead_of(line: &str) -> String {
    let words = words(line);
    let short = words.chars().take(160).collect::<String>();
    let gap = if short.len() < words.len() { "…" } else { "" };
    format!(" (← {short}{gap})")
}

/// The line without the words that it replaced itself.
pub fn now(line: &str) -> &str {
    match line.trim_end().ends_with(')') {
        true => line.rsplit_once(" (← ").map_or(line, |(s, _)| s),
        false => line,
    }
}

/// The line that holds now in place of one with these words.
pub fn after<'a>(text: &'a str, phrase: &str) -> Option<&'a str> {
    let phrase = fold(phrase.trim());
    rows(text)
        .filter(|l| crossed_out(l).is_none())
        .filter(|l| fold(&l[now(l).len()..]).contains(&phrase))
        .last()
}

/// The line that took the place of a crossed out one.
pub fn successor<'a>(text: &'a str, old: &str) -> Option<(usize, &'a str)> {
    let behind = instead_of(old);
    let is = |l: &str| crossed_out(l).as_deref().unwrap_or(l).ends_with(&behind);
    rows(text).enumerate().filter(|(_, l)| is(l)).last()
}

/// The heading above a line, and the day either of them names.
pub fn whereabouts(text: &str, at: usize) -> (&str, Option<&str>) {
    let lines = rows(text).take(at + 1).collect::<Vec<_>>();
    let heading = lines.iter().rev().find(|l| depth(l) > 0);
    let heading = heading.map_or("", |l| l.trim_start_matches('#').trim());
    let day = lines.last().and_then(|l| dated(l).0);
    (heading, day.or(is_day(heading).then_some(heading)))
}

/// The lines somebody may mean by a few of their words.
pub fn lines_with<'a>(text: &'a str, phrase: &str) -> Vec<(usize, &'a str)> {
    let mut code = false;
    let lines = rows(text)
        .enumerate()
        .skip(properties(text))
        .filter(|(_, l)| {
            let fence = l.trim_start().starts_with("```") || l.trim_start().starts_with("~~~");
            code ^= fence;
            !code && !fence && depth(l) == 0 && crossed_out(l).is_none() && !starter::explains(l)
        })
        .map(|(i, l)| (i, l, fold(now(l))))
        .collect::<Vec<_>>();
    let phrase = fold(phrase.trim());
    let all = |found: &dyn Fn(&str) -> bool| {
        let found = lines.iter().filter(|(_, _, folded)| found(folded));
        found.map(|(i, l, _)| (*i, *l)).collect::<Vec<_>>()
    };
    let exact = all(&|l| fold(words(l)) == phrase || l.trim() == phrase);
    if !exact.is_empty() {
        return exact;
    }
    let whole = all(&|l| l.contains(&phrase));
    if !whole.is_empty() {
        return whole;
    }
    let parts = phrase
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>();
    all(&|l| !parts.is_empty() && parts.iter().all(|w| l.contains(w)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_crossed_out_and_read_back() {
        for (line, after) in [
            (
                "- 2027-01-02 · Postgres",
                "- ~~2027-01-02 · Postgres~~ → 2027-01-03",
            ),
            ("  - [ ] Ask", "  - [ ] ~~Ask~~ → 2027-01-03"),
            (
                "12. Öz sözüm ~~yox~~",
                "12. ~~Öz sözüm ~~yox~~~~ → 2027-01-03",
            ),
            ("Price: 240", "~~Price: 240~~ → 2027-01-03"),
        ] {
            assert_eq!(cross_out(line, "2027-01-03"), after);
            assert_eq!(crossed_out(after).as_deref(), Some(line));
            assert_eq!(crossed_out(line), None);
        }
        assert_eq!(crossed_out("- ~~no~~ → later"), None);
    }

    #[test]
    fn the_new_line_names_the_old_words_only() {
        let first = "- 2027-01-02 · SQLite (← Postgres)";
        assert_eq!(instead_of(first), " (← SQLite)");
        let long = format!("- {}", "ə".repeat(300));
        assert_eq!(instead_of(&long).chars().count(), 166);
        let note = format!("- a\n- b (← a)\n- c{}\n", instead_of(&long));
        assert_eq!(successor(&note, "- a"), Some((1, "- b (← a)")));
        assert_eq!(successor(&note, &long).unwrap().0, 2);
        assert_eq!(successor(&note, "- none"), None);
    }

    #[test]
    fn a_few_words_find_their_line() {
        let note = "---\na: Postgres\n---\n# Postgres\n- Database: Postgres, big\n- ~~Postgres~~ → 2027-01-01\n```\nPostgres\n```\n- Backup of postgres at night\n";
        let at = |s: &str| {
            lines_with(note, s)
                .into_iter()
                .map(|(i, _)| i)
                .collect::<Vec<_>>()
        };
        assert_eq!(at("database: postgres"), [4]);
        assert_eq!(at("Postgres night"), [9]);
        assert_eq!(at("postgres"), [4, 9]);
        assert!(at("oracle").is_empty() && at("  ").len() == 2);
        // What a line replaced is not what it says.
        let note = "- ~~Postgres~~ → 2027-01-01\n- SQLite (← Postgres)\n";
        assert!(lines_with(note, "postgres").is_empty());
        assert_eq!(after(note, "postgres"), Some("- SQLite (← Postgres)"));
        assert_eq!(after(note, "sqlite"), None);
    }
}
