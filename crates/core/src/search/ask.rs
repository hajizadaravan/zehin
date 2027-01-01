// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Passage search. Reuse the editor's vocabulary and posting lists, but
//! rank evidence on a line rather than intersecting whole notes.
use super::{
    Index, lines,
    query::{number, words},
    text,
};
use crate::fold;
use std::{
    collections::{HashMap, HashSet},
    fs, io,
};

#[derive(Debug)]
pub struct Passage {
    pub path: String,
    pub line: usize,
    pub heading: String,
    pub date: String,
    pub sentence: String,
    pub before: String,
    pub after: String,
    pub score: f64,
}

/// Words alone cannot prove that an answer is absent. When the evidence is
/// thin, say so beside the closest lines instead of hiding them.
#[derive(Debug, Default)]
pub struct Answer {
    pub passages: Vec<Passage>,
    pub clear: bool,
    /// Asked words that occur in no note.
    pub absent: Vec<String>,
}

// Match inflections on either side of the query. Require a substantial
// shared root for productive endings. Short names and numbers stay exact.
fn root(w: &str) -> &str {
    if w.len() <= 3 || !w.bytes().all(|b| b.is_ascii_alphabetic()) {
        return w;
    }
    for suffix in [
        "larindan", "lerinden", "lardan", "lerden", "larin", "lerin", "larinin", "lerinin",
        "larina", "lerine", "lari", "leri", "lar", "ler", "dan", "den", "tan", "ten", "nin", "nun",
        "dir", "dur", "lik", "luk", "imiz", "umuz", "imizde", "inda", "inde", "unda", "ini", "unu",
        "si", "su", "da", "de", "ta", "te", "na", "ne", "in", "un", "ya", "ye", "ing", "ers", "ed",
        "es", "s", "i", "u", "a", "e",
    ] {
        if let Some(base) = w.strip_suffix(suffix)
            && base.len() >= 3
        {
            return base;
        }
    }
    w
}
fn prefix(w: &str) -> &str {
    &w[..w.floor_char_boundary(w.len().min(3))]
}
fn similarity(a: &str, b: &str) -> f64 {
    if a == b {
        return 1.;
    }
    if a.len().min(b.len()) <= 3 || a.bytes().chain(b.bytes()).any(|x| x.is_ascii_digit()) {
        return 0.;
    }
    if root(a) == root(b) || root(a) == b || root(b) == a {
        return 0.92;
    }
    let same = a.bytes().zip(b.bytes()).take_while(|(x, y)| x == y).count();
    if same >= 5 && same == a.len().min(b.len()) {
        0.81
    } else if same >= 5 && same * 3 >= a.len().max(b.len()) * 2 {
        0.67
    } else {
        0.
    }
}

fn date(s: &str) -> Option<&str> {
    s.as_bytes().windows(10).find_map(|w| {
        (w[4] == b'-'
            && w[7] == b'-'
            && w[0..4]
                .iter()
                .chain(&w[5..7])
                .chain(&w[8..])
                .all(u8::is_ascii_digit))
        .then(|| std::str::from_utf8(w).ok())
        .flatten()
    })
}

fn month(word: &str) -> Option<usize> {
    const MONTHS: [&str; 12] = [
        "yanvar january ocak",
        "fevral february subat",
        "mart march",
        "aprel april nisan",
        "may mayis",
        "iyun june haziran",
        "iyul july temmuz",
        "avqust august agustos",
        "sentyabr september eylul",
        "oktyabr october ekim",
        "noyabr november kasim",
        "dekabr december aralik",
    ];
    MONTHS
        .iter()
        .position(|names| {
            names.split_whitespace().any(|m| {
                m == word
                    || word
                        .strip_prefix(m)
                        .is_some_and(|s| matches!(s, "in" | "un" | "da" | "de"))
            })
        })
        .map(|i| i + 1)
}

type Hits = Vec<(usize, f64)>;
struct Candidate {
    group: usize,
    page: usize,
    line: usize,
    heading: Vec<usize>,
    hits: Hits,
    len: usize,
    bonus: f64,
    direct: usize,
}

struct Query {
    terms: Vec<String>,
    // As typed, for showing.
    typed: Vec<String>,
    phrases: Vec<Vec<usize>>,
    df: Vec<usize>,
    pages: usize,
    content: HashSet<usize>,
    dates: Vec<String>,
    question: bool,
}
impl Query {
    fn new(phrases: &[String]) -> Self {
        let mut terms = vec![];
        let mut typed = vec![];
        let mut groups = vec![];
        let mut content = HashSet::new();
        let mut dates = vec![];
        for phrase in phrases {
            let mut group = Vec::new();
            let mut previous: Option<u8> = None;
            let mut previous_month = None;
            for original in words(phrase) {
                let lower = fold(original);
                let word = lower.as_str();
                let day = word.parse::<u8>().ok().filter(|&n| n > 0 && n <= 31);
                if let Some((day, month)) = previous
                    .zip(month(word))
                    .or_else(|| day.zip(previous_month))
                {
                    dates.push(format!("{day:02}.{month:02}"));
                    dates.push(format!("{month:02}-{day:02}"));
                }
                previous = day;
                previous_month = month(word);
                if word.len() > 1
                    && matches!(
                        word,
                        "a" | "the"
                            | "an"
                            | "is"
                            | "was"
                            | "were"
                            | "what"
                            | "which"
                            | "when"
                            | "where"
                            | "why"
                            | "how"
                            | "do"
                            | "did"
                            | "for"
                            | "in"
                            | "to"
                            | "and"
                            | "of"
                            | "ve"
                            | "ne"
                            | "bir"
                            | "bu"
                            | "ile"
                            | "hansi"
                            | "niye"
                            | "ucun"
                            | "icin"
                            | "nedir"
                            | "nece"
                            | "neden"
                            | "nasil"
                            | "kimi"
                            | "de"
                            | "da"
                            | "mi"
                            | "mu"
                            | "her"
                            | "un"
                            | "nun"
                            | "nin"
                            | "ya"
                            | "idi"
                            | "qeder"
                    )
                {
                    continue;
                }
                let i = terms.iter().position(|t| t == word).unwrap_or_else(|| {
                    terms.push(word.to_owned());
                    typed.push(original.to_owned());
                    terms.len() - 1
                });
                if word.len() > 2 && !original.chars().any(|c| c.is_uppercase() || c.is_numeric()) {
                    content.insert(i);
                }
                if !group.contains(&i) {
                    group.push(i)
                }
            }
            if !group.is_empty() && !groups.contains(&group) {
                groups.push(group)
            }
        }
        Self {
            df: vec![0; terms.len()],
            terms,
            typed,
            phrases: groups,
            pages: 0,
            content,
            dates,
            question: phrases.len() == 1 && phrases[0].trim_end().ends_with('?'),
        }
    }

    // Tell an answer from a mention of the project alone. Several
    // short phrasings need agreement on the subject outside proper names.
    // A full question has more grammatical words and needs less coverage.
    fn sufficient(&self, c: &Candidate) -> bool {
        let n = c.hits.len();
        let total = self.terms.len();
        let content = c
            .hits
            .iter()
            .filter(|(i, _)| self.content.contains(i))
            .count();
        if self.question {
            return total < 5
                || n >= 4
                || (n >= 3 && !self.dates.is_empty() && c.bonus >= 2.)
                || (n >= 3
                    && content >= 2
                    && c.direct >= 3
                    && c.hits.iter().filter(|(_, s)| *s >= 0.9).count() >= 3);
        }
        if self.phrases.len() < 2 || total < 5 {
            return true;
        }
        n * 3 >= total * 2 || (n * 2 >= total && content * 2 >= self.content.len() && content >= 2)
    }
    fn rank(&self, c: &Candidate) -> f64 {
        let mut scores = vec![0.; self.terms.len()];
        let mut count = 0;
        for &(i, strength) in &c.hits {
            let rarity = ((self.pages + 1) as f64 / (self.df[i] + 1) as f64).ln() + 0.4;
            scores[i] = strength * rarity;
            if strength >= 0.52 {
                count += 1
            }
        }
        // One common word proves little, unless it was asked on its own.
        let alone = |g: &Vec<usize>| g.len() == 1 && scores[g[0]] > 0.;
        if self.terms.len() > 1 && count < 2 && !self.phrases.iter().any(alone) {
            return 0.;
        }
        let mut fit = 0_f64;
        for group in &self.phrases {
            let n = group.iter().filter(|&&i| scores[i] > 0.).count();
            let score = group.iter().map(|&i| scores[i]).sum::<f64>();
            fit = fit.max(score * (n as f64 / group.len() as f64).sqrt());
        }
        let total = scores.iter().sum::<f64>();
        let length = 1. + 0.12 * (1. + c.len as f64 / 180.).ln();
        (fit + total) * (count as f64).sqrt() * c.bonus / length
    }
}

impl Index {
    pub fn ask(&mut self, phrases: &[String]) -> io::Result<Answer> {
        self.repair(&|| false)?;
        let mut q = Query::new(phrases);
        if q.terms.is_empty() {
            return Ok(Answer::default());
        }
        let mut keys: HashMap<_, Vec<_>> = HashMap::new();
        for (i, w) in q.terms.iter().enumerate() {
            keys.entry(prefix(w)).or_default().push(i)
        }
        let mut candidates = vec![];
        let mut buf = Vec::new();
        for (g, group) in self.groups.iter_mut().enumerate() {
            let Some(group) = group else { continue };
            group.read(0, group.catalog.folded, &mut buf)?;
            let mut postings = &buf[..group.catalog.terms];
            let mut hits = vec![Hits::new(); group.catalog.rows];
            while !postings.is_empty() {
                let n = number(&mut postings)?;
                let word = text(postings.split_off(..n).ok_or(io::ErrorKind::InvalidData)?)?;
                let len = number(&mut postings)?;
                let refs = postings
                    .split_off(..len * 4)
                    .ok_or(io::ErrorKind::InvalidData)?;
                let Some(ids) = keys.get(prefix(word)) else {
                    continue;
                };
                for &i in ids {
                    let weight = similarity(word, &q.terms[i]);
                    if weight == 0. {
                        continue;
                    }
                    for chunk in refs.as_chunks::<4>().0 {
                        let row = u32::from_le_bytes(*chunk) as usize;
                        let row = hits.get_mut(row).ok_or(io::ErrorKind::InvalidData)?;
                        if let Some((_, s)) = row.iter_mut().find(|(k, _)| *k == i) {
                            *s = s.max(weight)
                        } else {
                            row.push((i, weight))
                        }
                    }
                }
            }
            let raw = buf[group.catalog.terms..]
                .split(|b| *b == b'\n')
                .collect::<Vec<_>>();
            for (i, p) in group.catalog.pages.iter().enumerate() {
                q.pages += 1;
                let mut seen = HashSet::new();
                let title = &hits[p.first];
                let mut headings: Vec<(usize, usize)> = vec![];
                let mut table = None;

                for j in 0..p.count {
                    let row = p.first + 1 + j;
                    for &(k, _) in &hits[row] {
                        seen.insert(k);
                    }
                    let heading = p.headings.binary_search(&j).is_ok();
                    if heading {
                        let depth = raw[row].iter().take_while(|&&b| b == b'#').count();
                        headings.retain(|&(d, _)| d < depth);
                        headings.push((depth, j));
                    }
                    let line = text(raw[row])?.trim();
                    let cell = line.starts_with('|') && line.ends_with('|');
                    if !cell {
                        table = None
                    } else if table.is_none() {
                        table = Some(row)
                    }
                    if hits[row].is_empty() {
                        continue;
                    }
                    let mut evidence = hits[row].clone();
                    for (other, scale) in std::iter::once((title, 0.76))
                        .chain(table.filter(|&h| h != row).map(|h| (&hits[h], 0.91)))
                        .chain(
                            headings
                                .iter()
                                .filter(|(_, l)| *l != j)
                                .map(|(_, l)| (&hits[p.first + 1 + l], 0.69)),
                        )
                    {
                        for &(k, w) in other {
                            if let Some((_, s)) = evidence.iter_mut().find(|(id, _)| *id == k) {
                                *s += w * 0.18
                            } else {
                                evidence.push((k, w * scale))
                            }
                        }
                    }
                    // A complete number in a cell matters more than a digit
                    // found inside a price, date or time.
                    for (id, w) in &mut evidence {
                        let term = &q.terms[*id];
                        if term.bytes().all(|b| b.is_ascii_digit()) {
                            if line
                                .split(|c: char| !c.is_alphanumeric() && c != '.')
                                .any(|s| s == term)
                            {
                                *w *= 1.3
                            }
                            if line.contains(&format!(" {term}.")) {
                                *w *= 1.25
                            }
                        }
                    }
                    let mut bonus = 1.;
                    if q.dates.iter().any(|d| line.contains(d)) {
                        bonus *= 2.2
                    }
                    if line.contains('`') {
                        bonus *= 1.1
                    }
                    if line.as_bytes().windows(5).any(|w| {
                        w[2] == b':' && w[..2].iter().chain(&w[3..]).all(u8::is_ascii_digit)
                    }) {
                        bonus *= if q.question { 1.25 } else { 1.08 }
                    }
                    let direct = hits[row].len();
                    if !q.question {
                        bonus *= 1. + (direct as f64 / evidence.len() as f64) * 0.12;
                    }
                    if line.starts_with("**") || line.contains('→') {
                        bonus *= 1.1
                    }
                    candidates.push(Candidate {
                        bonus,
                        direct,
                        group: g,
                        page: i,
                        line: j,
                        heading: headings.iter().map(|&(_, j)| j).collect(),
                        hits: evidence,
                        len: raw[row].len(),
                    });
                }
                seen.extend(title.iter().map(|&(k, _)| k));
                for k in seen {
                    q.df[k] += 1
                }
            }
        }
        let mut ranked = candidates
            .into_iter()
            .filter_map(|c| {
                let score = q.rank(&c);
                (score > 0.).then_some((score, c))
            })
            .collect::<Vec<_>>();
        ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
        let clear = ranked.iter().take(3).any(|(_, c)| q.sufficient(c));
        let absent =
            q.df.iter()
                .zip(&q.typed)
                .filter(|(n, _)| **n == 0)
                .map(|(_, w)| w.clone())
                .collect();
        let mut result = vec![];
        let mut verified = HashMap::new();
        for (score, c) in ranked.into_iter().take(64) {
            let group = self.groups[c.group].as_mut().unwrap();
            let path = group.catalog.pages[c.page].stamp.path.clone();
            if !verified.contains_key(&path) {
                group.original(c.page, &mut buf)?;
                if !fs::read(self.root.join(&path)).is_ok_and(|b| b == buf) {
                    continue;
                }
                verified.insert(
                    path.clone(),
                    lines(&buf)
                        .map(|b| String::from_utf8_lossy(b).into_owned())
                        .collect::<Vec<_>>(),
                );
            }
            let raw = &verified[&path];
            let Some(s) = raw.get(c.line) else { continue };
            let headings = c
                .heading
                .iter()
                .filter_map(|&h| raw.get(h))
                .map(|s| s.trim_start_matches('#').trim())
                .collect::<Vec<_>>();
            let date = date(s)
                .or_else(|| headings.iter().rev().find_map(|h| date(h)))
                .or_else(|| date(super::title(&path)))
                .unwrap_or("unknown")
                .into();
            result.push(Passage {
                path,
                line: c.line + 1,
                heading: headings.join(" / "),
                date,
                score,
                sentence: s.clone(),
                before: c
                    .line
                    .checked_sub(1)
                    .and_then(|j| raw.get(j))
                    .cloned()
                    .unwrap_or_default(),
                after: raw.get(c.line + 1).cloned().unwrap_or_default(),
            });
        }
        // Logarithmic buckets keep the date tie-break transitive.
        result.sort_by(|a, b| {
            let band = |p: &Passage| (p.score.ln() * 16.).round() as i64;
            let dated = |p: &Passage| p.date != "unknown";
            band(b)
                .cmp(&band(a))
                .then_with(|| dated(b).cmp(&dated(a)))
                .then_with(|| b.date.cmp(&a.date))
                .then_with(|| b.score.total_cmp(&a.score))
        });
        Ok(Answer {
            passages: result,
            clear,
            absent,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passages_in_three_languages_with_exact_numbers_and_names() {
        let root = crate::test_dir();
        let state = crate::test_dir();
        let path = root.path().join("2025-06-24.md");
        let old = "# Plan\n## Dağlar 2026-07-03\nÇiçəklərin rəngləri soldu.\r\nİşçilerden haberler var.\nWriters painted boats.\n- XQ 23 2026-08-01\n- XQ 23 2026-09-01\n- XQQ 230";
        fs::write(&path, old).unwrap();
        let mut index = Index::new(root.path(), state.path());
        index.refresh(|| false).unwrap();
        let a = index
            .ask(&["çiçək rəng".into(), "dağlar".into()])
            .unwrap()
            .passages;
        assert_eq!(a[0].sentence, "Çiçəklərin rəngləri soldu.");
        assert_eq!(a[0].heading, "Plan / Dağlar 2026-07-03");
        assert_eq!(a[0].date, "2026-07-03");
        assert_eq!(
            index.ask(&["işçi haber".into()]).unwrap().passages[0].line,
            4
        );
        assert_eq!(
            index.ask(&["paint boat".into()]).unwrap().passages[0].line,
            5
        );
        let a = index.ask(&["XQ 23".into()]).unwrap().passages;
        assert_eq!(a.len(), 2);
        assert_eq!(a[0].date, "2026-09-01");
        assert_eq!(a[1].date, "2026-08-01");
        let a = index.ask(&["XQQ".into(), "hosting bill".into()]).unwrap();
        assert_eq!(a.passages[0].sentence, "- XQQ 230");
        assert_eq!(a.absent, ["hosting", "bill"]);
        fs::write(path, "Changed by hand").unwrap();
        assert!(index.ask(&["XQ 23".into()]).unwrap().passages.is_empty());
    }
}
