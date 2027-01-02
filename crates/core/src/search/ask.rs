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
    ops::Range,
};

#[derive(Debug)]
pub struct Passage {
    pub path: String,
    pub line: usize,
    pub heading: String,
    pub date: String,
    pub sentence: String,
    /// Where a long line speaks about it, in bytes.
    pub spot: Range<usize>,
    pub score: f64,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, PartialOrd)]
pub enum Fit {
    #[default]
    Weak,
    Partly,
    Clear,
}

/// Words alone cannot prove that an answer is absent. When the evidence is
/// thin, say so beside the closest lines instead of hiding them.
#[derive(Debug, Default)]
pub struct Answer {
    pub passages: Vec<Passage>,
    pub fit: Fit,
    /// Asked words that occur in no note.
    pub absent: Vec<String>,
    /// Asked words the best passage and its note do not have.
    pub missing: Vec<String>,
}

// Endings of Azerbaijani, Turkish and English, without accents.
const ENDINGS: [&str; 78] = [
    "larindan", "lerinden", "larinda", "lerinde", "larimiz", "lerimiz", "imizda", "imizde",
    "lardan", "lerden", "larina", "lerine", "larini", "lerini", "larin", "lerin", "sindan",
    "sinden", "sinda", "sinde", "indan", "inden", "undan", "unden", "larda", "lerde", "lara",
    "lere", "lari", "leri", "lar", "ler", "inda", "inde", "unda", "unde", "imiz", "umuz", "iniz",
    "unuz", "dan", "den", "tan", "ten", "nin", "nun", "sini", "sunu", "sina", "sine", "ini", "unu",
    "dir", "dur", "tir", "tur", "lik", "luk", "daki", "deki", "yla", "yle", "ing", "ers", "ed",
    "es", "da", "de", "ta", "te", "si", "su", "in", "un", "yi", "yu", "ya", "ye",
];

/// What is left of a word without its endings. The last consonant changes
/// before some of them (otaq, otağı), so it is compared in one form.
fn root(w: &str) -> String {
    let mut w = w;
    for _ in 0..3 {
        let shorter = ENDINGS
            .iter()
            .filter_map(|e| w.strip_suffix(e))
            .find(|b| b.len() >= 4)
            .or_else(|| {
                w.strip_suffix(['a', 'e', 'i', 'u', 's', 'm', 'n'])
                    .filter(|b| b.len() >= 4)
            });
        match shorter {
            Some(b) => w = b,
            None => break,
        }
    }
    let mut r = w.to_owned();
    if let Some(last) = r.pop() {
        r.push(match last {
            'g' | 'q' => 'k',
            'b' => 'p',
            'd' => 't',
            c => c,
        });
    }
    r
}
fn prefix(w: &str) -> &str {
    &w[..w.floor_char_boundary(w.len().min(3))]
}
struct Word {
    text: String,
    root: String,
    plain: bool,
    weight: f64,
}
fn plain(w: &str) -> bool {
    w.bytes().all(|b| b.is_ascii_alphabetic())
}
fn similarity(a: &str, root_a: &mut Option<String>, b: &Word) -> f64 {
    if a == b.text {
        return 1.;
    }
    if a.len().min(b.text.len()) <= 2 || !b.plain || !plain(a) {
        return 0.;
    }
    let short = a.len().min(b.text.len()) <= 3;
    let (long, base) = if a.len() > b.text.len() {
        (a, &*b.text)
    } else {
        (&*b.text, a)
    };
    if let Some(rest) = long.strip_prefix(base)
        && (ENDINGS.contains(&rest) || (!short && rest.len() == 1))
    {
        return if short { 0.8 } else { 0.92 };
    }
    if short {
        return 0.;
    }
    if *root_a.get_or_insert_with(|| root(a)) == b.root {
        return 0.9;
    }
    let same = a
        .bytes()
        .zip(b.text.bytes())
        .take_while(|(x, y)| x == y)
        .count();
    if same >= 5 && same == base.len() {
        0.81
    } else if same >= 5 && same * 3 >= long.len() * 2 {
        0.67
    } else {
        0.
    }
}

/// One letter wrong, missing, doubled or swapped; two in a long word.
fn misspelt(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let limit = 1 + usize::from(a.len().min(b.len()) >= 8);
    if a.len().abs_diff(b.len()) > limit || a[0] != b[0] {
        return false;
    }
    let mut rows = [[0_usize; 33]; 3];
    if a.len() > 32 || b.len() > 32 {
        return false;
    }
    for (j, x) in rows[0].iter_mut().enumerate() {
        *x = j
    }
    for i in 1..=a.len() {
        let (now, last, before) = (i % 3, (i - 1) % 3, (i + 1) % 3);
        rows[now][0] = i;
        for j in 1..=b.len() {
            let mut d = (rows[last][j] + 1)
                .min(rows[now][j - 1] + 1)
                .min(rows[last][j - 1] + usize::from(a[i - 1] != b[j - 1]));
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d = d.min(rows[before][j - 2] + 1)
            }
            rows[now][j] = d;
        }
    }
    rows[a.len() % 3][b.len()] <= limit
}

// Words that only carry the sentence. They still count a little: a note may
// be about nothing else.
const FILLER: &str = "ben sen o biz siz onlar men bana sana ona bize size onlara mene sene bizi sizi onu beni seni meni onun benim senin menim bizim sizin \
    simdi indi sonra evvel once daha en cok cox az var vardi yok yox yoxdur oldu olsun olacak olacaq olan oldugu olarak \
    ki ama amma fakat ancak ancaq lakin cunku eger yani yeni hem hemin sey bir iki diye deye gibi kadar qeder gore icinde \
    kac nece neydi neyi nerede nereden nereye harada haradan hara kim kime kimin hangi hansi niye nicin neler neden \
    acaba galiba sanki belki hani bak bakalim peki tamam evet hayir yazar misin lazim gerek lazimdi istiyorum isteyirem \
    zaten artik hala yine gene hep hic butun bazi ayni oyle boyle bunu bunun buna bunlar sunu suna orada burada \
    i you he she we they my your our me us them this that these those be been are am has have had will would can could should \
    with from by as or but if so not no yes please there here about into our";

/// The first full date in the text, `2026-07-03` or `03.07.2026`, year first.
fn date(s: &str) -> Option<String> {
    let b = s.as_bytes();
    (0..b.len().saturating_sub(9)).find_map(|i| {
        let w = &b[i..i + 10];
        let form = |gaps: [usize; 2], sign| {
            (0..10).all(|j| match gaps.contains(&j) {
                true => w[j] == sign,
                false => w[j].is_ascii_digit(),
            })
        };
        let get = |r: std::ops::Range<usize>| std::str::from_utf8(&w[r]).unwrap_or_default();
        if form([4, 7], b'-') {
            Some(get(0..10).to_owned())
        } else if form([2, 5], b'.') {
            Some(format!("{}-{}-{}", get(6..10), get(3..5), get(0..2)))
        } else {
            None
        }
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

// Spoken requests are full of verbs that say nothing about the subject:
// an everyday one in any form, and any other in a personal form.
const DOING: &str = "yap ol et eyle ele ver al getir gotur apar iste de soyle bak bax git get gel koy qoy cik cix \
    yaz bul tap kal qal dur bil sor ara gec kec dus basla konus danis hatirla goster dusun gonder yolla bekle \
    kullan islet ayarla degis deyis unut ode calis isle bitir ac kapat";
const FORMS: &str = "di du ti tu mi mu ma me iyo uyo yo aca ece yaca yece ar er ir ur an en ya ye ip up ib ub inc unc \
    ay ey dig dug tig tug dik duk tik tuk sek sak sin sun se sa il ul in un";
fn verb(w: &str) -> bool {
    let personal = [
        "yorum", "yorsun", "yoruz", "yordu", "yorduk", "yormus", "yorlar", "yor", "acagim",
        "ecegim", "acak", "ecek", "acam", "ecem", "acagiz", "ecegiz", "mistik", "mustuk", "mistim",
        "mustum", "misti", "mustu", "dik", "duk", "tik", "tuk", "dim", "dum", "tim", "tum", "iriz",
        "uruz", "iram", "irem", "irik", "uram", "urem", "uruk", "acagam", "eceyem", "misdik",
        "mekti", "makti", "mak", "mek", "sana", "sene", "ayim", "eyim", "meli",
    ];
    (w.len() > 5 && personal.iter().any(|e| w.ends_with(e)))
        || DOING.split_whitespace().any(|root| {
            w.strip_prefix(root)
                .is_some_and(|rest| FORMS.split_whitespace().any(|f| rest.starts_with(f)))
        })
}

// An archived note keeps this part of its score. Its numbers were true once; it
// is still the answer when no note in use has one.
const ARCHIVED: f64 = 0.5;
// What a dated line loses at most to a newer one, half of it in a week. More
// would put a newer line on another subject before the answer.
const AGED: f64 = 0.45;
// How much of a long line is read as one statement.
const SPOT: usize = 420;

/// Is the line only a link, such as `Source: [[Note]]`?
fn points(line: &str) -> bool {
    let s = line.trim_start_matches(|c: char| !c.is_alphanumeric() && c != '[');
    let s = match s.split_once(": ") {
        Some((name, rest)) if !name.contains(['[', ' ']) => rest.trim(),
        _ => s,
    };
    (s.strip_prefix("[[").and_then(|s| s.strip_suffix("]]"))).is_some_and(|s| !s.contains("]]"))
        || (s.starts_with("http") && !s.contains(' '))
}

/// Days from some start, close enough to compare two dates.
fn days(date: &str) -> Option<i64> {
    let mut n = date.split('-').map(|n| n.parse::<i64>().ok());
    Some(n.next()?? * 372 + n.next()?? * 31 + n.next()??)
}

type Hits = Vec<(usize, f64)>;
struct Candidate {
    group: usize,
    page: usize,
    line: usize,
    heading: Vec<usize>,
    hits: Hits,
    bonus: f64,
    whole: usize,
}
/// How often each word is in a note, and how long the note is.
struct Whole {
    counts: Vec<f64>,
    size: f64,
}

struct Query {
    terms: Vec<Word>,
    // As typed, for showing.
    typed: Vec<String>,
    phrases: Vec<Vec<usize>>,
    df: Vec<usize>,
    pages: usize,
    dates: Vec<String>,
    // Asks about a day, a month or a year of its own.
    timed: bool,
    question: bool,
}
impl Query {
    fn new(phrases: &[String]) -> Self {
        let mut terms: Vec<Word> = vec![];
        let mut typed = vec![];
        let mut groups = vec![];
        let mut dates = vec![];
        let mut timed = false;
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
                timed |= previous_month.is_some()
                    || word.len() == 4
                        && word.parse().is_ok_and(|y: u16| (1900..2100).contains(&y));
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
                let i = terms
                    .iter()
                    .position(|t| t.text == word)
                    .unwrap_or_else(|| {
                        let weight = if FILLER.split_whitespace().any(|f| f == word)
                        // "That", and water without the accent.
                        || original.to_lowercase() == "şu"
                        {
                            0.03
                        } else if verb(word) {
                            0.45
                        } else {
                            1.
                        };
                        terms.push(Word {
                            root: root(word),
                            plain: plain(word),
                            text: word.to_owned(),
                            weight,
                        });
                        typed.push(original.to_owned());
                        terms.len() - 1
                    });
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
            timed: timed || phrases.iter().any(|p| date(p).is_some()),
            dates,
            question: phrases.len() == 1 && phrases[0].trim_end().ends_with('?'),
        }
    }

    // Tell an answer from a mention of the project alone. Several
    // short phrasings need agreement on the subject outside proper names.
    // A full question has more grammatical words and needs less coverage.
    /// The stretch of a long line that says most of what was asked, and the
    /// words in it. A dictated note is often a single line.
    fn spot(&self, line: &str) -> (Range<usize>, Hits) {
        let start = line.as_ptr() as usize;
        let mut met = vec![];
        for w in words(line) {
            let folded = fold(w);
            let mut root = None;
            let at = w.as_ptr() as usize - start;
            for (i, t) in self.terms.iter().enumerate() {
                let s = similarity(&folded, &mut root, t);
                if s > 0. {
                    met.push((at, at + w.len(), i, s))
                }
            }
        }
        let mut best = (0., 0..0, Hits::new());
        for (n, first) in met.iter().enumerate() {
            let mut hits = Hits::new();
            let mut end = first.1;
            for &(_, to, i, s) in met[n..].iter().take_while(|m| m.1 <= first.0 + SPOT) {
                end = to;
                match hits.iter_mut().find(|h| h.0 == i) {
                    Some(h) => h.1 = h.1.max(s),
                    None => hits.push((i, s)),
                }
            }
            let sum = hits
                .iter()
                .map(|&(i, s)| s * self.terms[i].weight)
                .sum::<f64>();
            if sum > best.0 {
                best = (sum, first.0..end, hits)
            }
        }
        (best.1, best.2)
    }
    fn value(&self, i: usize) -> f64 {
        (((self.pages + 1) as f64 / (self.df[i] + 1) as f64).ln() + 0.4) * self.terms[i].weight
    }
    // Is this about what was asked, or does it share a word with it? One way
    // of putting the question is enough, and rare words weigh more.
    fn fit(&self, c: &Candidate) -> Fit {
        let shares = self.phrases.iter().map(|group| {
            let (mut met, mut all, mut n) = (0., 0., 0.);
            for &i in group {
                let v = self.value(i);
                all += v;
                met += v * c.hits.iter().find(|h| h.0 == i).map_or(0., |h| h.1.min(1.));
                n += self.terms[i].weight;
            }
            // A dictated question also tells how it came up.
            met / all * (n / 4_f64).max(1.).sqrt()
        });
        let (best, sum) = shares.fold((0_f64, 0.), |(a, b), x| (a.max(x), b + x.min(1.)));
        // Several ways of asking have to agree for more than half.
        let all = sum / self.phrases.len() as f64;
        if best >= 0.65 && all > 0.5 {
            Fit::Clear
        } else if best >= 0.4 {
            Fit::Partly
        } else {
            Fit::Weak
        }
    }
    fn rank(&self, c: &Candidate) -> f64 {
        let mut scores = vec![0.; self.terms.len()];
        for &(i, strength) in &c.hits {
            scores[i] = strength * self.value(i)
        }
        let mut fit = 0_f64;
        for group in &self.phrases {
            let all = group.iter().map(|&i| self.value(i)).sum::<f64>();
            let score = group.iter().map(|&i| scores[i]).sum::<f64>();
            fit = fit.max(score * (score / all).sqrt());
        }
        let total = scores.iter().sum::<f64>();
        (fit + total) * total.sqrt() * c.bonus
    }
}

impl Index {
    /// How the notes spell words that are in none of them as typed.
    fn spellings(&mut self, q: &Query, buf: &mut Vec<u8>) -> io::Result<HashMap<String, usize>> {
        let mut open = (0..q.terms.len())
            .filter(|&i| q.terms[i].plain && q.terms[i].text.len() >= 5 && q.terms[i].weight == 1.)
            .collect::<Vec<_>>();
        let mut found = HashMap::new();
        for group in self.groups.iter_mut().flatten() {
            if open.is_empty() {
                break;
            }
            group.read(0, group.catalog.terms, buf)?;
            let mut postings = &buf[..];
            while !postings.is_empty() {
                let n = number(&mut postings)?;
                let word = text(postings.split_off(..n).ok_or(io::ErrorKind::InvalidData)?)?;
                let len = number(&mut postings)?;
                postings
                    .split_off(..len * 4)
                    .ok_or(io::ErrorKind::InvalidData)?;
                let mut root = None;
                open.retain(|&i| {
                    let t = &q.terms[i];
                    if prefix(word) == prefix(&t.text) && similarity(word, &mut root, t) > 0. {
                        return false;
                    }
                    if word.len() >= 4 && plain(word) && misspelt(word, &t.text) {
                        found.insert(word.to_owned(), i);
                    }
                    true
                });
            }
        }
        found.retain(|_, i| open.contains(i));
        Ok(found)
    }

    /// Notes in the `archive` folder come after the ones in use. Empty: there is
    /// no such folder.
    pub fn ask(&mut self, phrases: &[String], archive: &str) -> io::Result<Answer> {
        self.repair(&|| false)?;
        let mut q = Query::new(phrases);
        if q.terms.is_empty() {
            return Ok(Answer::default());
        }
        let mut keys: HashMap<_, Vec<_>> = HashMap::new();
        for (i, w) in q.terms.iter().enumerate() {
            keys.entry(prefix(&w.text).to_owned()).or_default().push(i)
        }
        let mut candidates = vec![];
        let mut notes: Vec<Whole> = vec![];
        let mut buf = Vec::new();
        let fuzzy = self.spellings(&q, &mut buf)?;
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
                let other = fuzzy.get(word);
                let ids = keys.get(prefix(word));
                if other.is_none() && ids.is_none() {
                    continue;
                }
                let mut root = None;
                for &i in ids.into_iter().flatten().chain(other) {
                    let weight = match similarity(word, &mut root, &q.terms[i]) {
                        0. if other == Some(&i) => 0.6,
                        w => w,
                    };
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
                // A note is called by its file, its folder and the names
                // written in its properties.
                let mut title = hits[p.first].clone();
                let mut add = |k: usize, w: f64| match title.iter_mut().find(|h| h.0 == k) {
                    Some(h) => h.1 = h.1.max(w),
                    None => title.push((k, w)),
                };
                let folder = p.stamp.path.rsplit_once('/').map_or("", |f| f.0);
                for w in words(folder) {
                    let w = fold(w);
                    let mut root = None;
                    for &i in keys.get(prefix(&w)).into_iter().flatten() {
                        let s = similarity(&w, &mut root, &q.terms[i]);
                        if s > 0. {
                            add(i, s)
                        }
                    }
                }
                let mut head = 0;
                if p.count > 1 && raw[p.first + 1].trim_ascii_end() == b"---" {
                    let rows = &raw[p.first + 2..=p.first + p.count];
                    if let Some(end) = rows.iter().position(|r| r.trim_ascii_end() == b"---") {
                        head = end + 2;
                        let mut named = false;
                        for (j, r) in rows[..end].iter().enumerate() {
                            if !r.starts_with(b" ") && !r.starts_with(b"-") {
                                named = [
                                    &b"title:"[..],
                                    b"aliases:",
                                    b"alias:",
                                    b"project:",
                                    b"tags:",
                                ]
                                .iter()
                                .any(|n| r.starts_with(n));
                            }
                            if named {
                                for &(k, w) in &hits[p.first + 2 + j] {
                                    add(k, w)
                                }
                            }
                        }
                    }
                }
                let title = &title;
                let mut headings: Vec<(usize, usize)> = vec![];
                let mut table = None;
                // The rest of the note says what its short lines are about.
                let mut whole = vec![0_f64; q.terms.len()];
                let size: usize = (0..p.count).map(|j| raw[p.first + 1 + j].len()).sum();
                for row in &hits[p.first + 1..=p.first + p.count] {
                    for &(k, w) in row {
                        whole[k] = whole[k].max(w)
                    }
                }
                let mut counts = vec![0_f64; q.terms.len()];
                for row in &hits[p.first + 1..=p.first + p.count] {
                    for &(k, w) in row {
                        counts[k] += w
                    }
                }
                for &(k, w) in title {
                    counts[k] += 1.5 * w
                }
                notes.push(Whole {
                    counts,
                    size: size as f64 + 60.,
                });
                let archived = (p.stamp.path.strip_prefix(archive))
                    .is_some_and(|rest| !archive.is_empty() && rest.starts_with('/'));
                let around = 0.1 / (1. + 0.2 * (1. + size as f64 / 1000.).ln());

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
                    if hits[row].is_empty() || j < head && p.count > head {
                        continue;
                    }
                    let mut evidence = hits[row].clone();
                    if raw[row].len() > SPOT * 3 / 2 && evidence.len() > 1 {
                        let near = q.spot(line).1;
                        for (k, w) in &mut evidence {
                            if let Some(h) = near.iter().find(|h| h.0 == *k) {
                                *w = h.1
                            } else {
                                *w *= 0.35
                            }
                        }
                    }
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
                    for (k, &w) in whole.iter().enumerate() {
                        if w > 0. && !evidence.iter().any(|e| e.0 == k) {
                            evidence.push((k, w * around))
                        }
                    }
                    // A complete number in a cell matters more than a digit
                    // found inside a price, date or time.
                    for (id, w) in &mut evidence {
                        let term = &q.terms[*id].text;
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
                    let mut bonus = if archived { ARCHIVED } else { 1. };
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
                    if points(line) {
                        bonus *= 0.6
                    }
                    if line.starts_with("**") || line.contains('→') {
                        bonus *= 1.1
                    }
                    candidates.push(Candidate {
                        bonus,
                        whole: notes.len() - 1,
                        group: g,
                        page: i,
                        line: j,
                        heading: headings.iter().map(|&(_, j)| j).collect(),
                        hits: evidence,
                    });
                }
                seen.extend(title.iter().map(|&(k, _)| k));
                for k in seen {
                    q.df[k] += 1
                }
            }
        }
        let mean = notes.iter().map(|n| n.size).sum::<f64>() / notes.len().max(1) as f64;
        let fits = notes
            .iter()
            .map(|n| {
                let room = 1.2 * (0.3 + 0.7 * n.size / mean);
                (n.counts.iter().enumerate())
                    .map(|(i, &c)| q.value(i) * c * 2.2 / (c + room))
                    .sum::<f64>()
            })
            .collect::<Vec<_>>();
        let most = fits.iter().copied().fold(f64::MIN_POSITIVE, f64::max);
        let mut ranked = candidates
            .into_iter()
            .filter_map(|c| {
                let score = q.rank(&c) * (fits[c.whole] / most).powf(0.8);
                (score > 0.).then_some((score, c))
            })
            .collect::<Vec<_>>();
        ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
        let best = (ranked.iter().take(3).map(|(_, c)| (q.fit(c), c)))
            .reduce(|a, b| if b.0 > a.0 { b } else { a });
        let fit = best.map_or(Fit::Weak, |b| b.0);
        let missing = (0..q.terms.len())
            .filter(|&i| q.terms[i].weight == 1.)
            .filter(|&i| best.is_some_and(|(_, c)| c.hits.iter().all(|h| h.0 != i)))
            .map(|i| q.typed[i].clone())
            .collect();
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
                .unwrap_or_else(|| "unknown".into());
            result.push(Passage {
                path,
                line: c.line + 1,
                heading: headings.join(" / "),
                date,
                score,
                spot: if s.len() > SPOT { q.spot(s).0 } else { 0..0 },
                sentence: s.clone(),
            });
        }
        // A newer line about the same thing replaces an older one, unless the
        // question names its own time.
        if !q.timed {
            let top = result.iter().map(|p| p.score).fold(0., f64::max);
            let newest = (result.iter().filter(|p| p.score >= top * 0.5))
                .filter_map(|p| days(&p.date))
                .max();
            for p in &mut result {
                if let Some((newest, day)) = newest.zip(days(&p.date)) {
                    let age = (newest - day).max(0) as f64;
                    p.score *= 1. - AGED * (1. - 0.5_f64.powf(age / 7.))
                }
            }
        }
        // Logarithmic buckets keep the date tie-break transitive.
        let band = |p: &Passage| (p.score.ln() * 16.).round() as i64;
        result.sort_by(|a, b| {
            let dated = |p: &Passage| p.date != "unknown";
            band(b)
                .cmp(&band(a))
                .then_with(|| dated(b).cmp(&dated(a)))
                .then_with(|| b.date.cmp(&a.date))
                .then_with(|| b.score.total_cmp(&a.score))
        });
        // Of two lines from the same day in one note the lower one is newer.
        for i in 0..result.len() {
            for j in i + 1..result.len() {
                let (a, b) = (&result[i], &result[j]);
                if a.date != b.date || band(a) != band(b) {
                    break;
                }
                if a.date != "unknown" && a.path == b.path && a.line < b.line {
                    result.swap(i, j)
                }
            }
        }
        Ok(Answer {
            passages: result,
            fit,
            absent,
            missing,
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
            .ask(&["çiçək rəng".into(), "dağlar".into()], "")
            .unwrap()
            .passages;
        assert_eq!(a[0].sentence, "Çiçəklərin rəngləri soldu.");
        assert_eq!(a[0].heading, "Plan / Dağlar 2026-07-03");
        assert_eq!(a[0].date, "2026-07-03");
        assert_eq!(
            index.ask(&["işçi haber".into()], "").unwrap().passages[0].line,
            4
        );
        assert_eq!(
            index.ask(&["paint boat".into()], "").unwrap().passages[0].line,
            5
        );
        let a = index.ask(&["XQ 23".into()], "").unwrap().passages;
        assert_eq!(a.len(), 2);
        assert_eq!(a[0].date, "2026-09-01");
        assert_eq!(a[1].date, "2026-08-01");
        let a = index
            .ask(&["XQQ".into(), "hosting bill".into()], "")
            .unwrap();
        assert_eq!(a.passages[0].sentence, "- XQQ 230");
        assert_eq!(a.absent, ["hosting", "bill"]);
        assert_eq!(a.fit, Fit::Partly);
        let a = index.ask(&["hosting bill".into()], "").unwrap();
        assert!(a.passages.is_empty() && a.fit == Fit::Weak);
        fs::write(path, "Changed by hand").unwrap();
        assert!(
            index
                .ask(&["XQ 23".into()], "")
                .unwrap()
                .passages
                .is_empty()
        );
    }

    #[test]
    fn a_dictated_question_finds_the_short_note_and_the_place_in_a_long_line() {
        let root = crate::test_dir();
        let state = crate::test_dir();
        let put = |name: &str, text: &str| {
            let path = root.path().join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap()
        };
        let talk = "bu gün otel üçün danışdıq, sonra fatura və qiymət barədə yox, hava barədə. ";
        put(
            "Səs.md",
            &format!(
                "{}Sobanın bağı 740 dərəcədə açılır. {}",
                talk.repeat(40),
                talk.repeat(40)
            ),
        );
        put(
            "Pişik otel/baxım.md",
            "---\ntitle: Aylıq baxım\n---\nYeni qiymət 8.900.\n",
        );
        for i in 0..30 {
            put(
                &format!("Gündəlik/{i}.md"),
                "Hava yaxşı idi, sonra evə getdim.\n",
            );
        }
        let mut index = Index::new(root.path(), state.path());
        index.refresh(|| false).unwrap();
        let mut ask = |s: &str| index.ask(&[s.into()], "").unwrap();
        let a = ask(
            "indi mühasib soruşur, pişik otelə aylıq baxım qiyməti neçə idi, mən sonra ona yazım",
        );
        assert_eq!(a.passages[0].path, "Pişik otel/baxım.md");
        let a = ask("sobanın bağı neçə dərəcədə açılırdı");
        let p = &a.passages[0];
        assert!(p.sentence[p.spot.clone()].contains("740"));
        // A letter is missing and the ending differs.
        assert_eq!(ask("sobann dərəcəsi").passages[0].path, "Səs.md");
    }

    #[test]
    fn an_archived_note_comes_after_the_one_in_use_and_still_answers_alone() {
        let root = crate::test_dir();
        let state = crate::test_dir();
        for (name, text) in [
            ("Old/Receipt.md", "# Card balance\nCard balance: 41.20\n"),
            (
                "Shop/Guide.md",
                "# Selling\nThe card balance is 105.15 today, the rest is on the way.\n",
            ),
            ("Old/Band.md", "# Band\nThe album has nine songs.\n"),
            ("Old plans/Boat.md", "# Boat\nPaint the boat blue.\n"),
            ("Old/Boat.md", "# Boat\nPaint the boat blue.\n"),
        ] {
            let path = root.path().join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        let mut index = Index::new(root.path(), state.path());
        index.refresh(|| false).unwrap();
        let mut first = |s: &str, archive: &str| {
            let a = index.ask(&[s.into()], archive).unwrap();
            (a.passages[0].path.clone(), a.fit)
        };
        assert_eq!(first("card balance", "").0, "Old/Receipt.md");
        assert_eq!(first("card balance", "Old").0, "Shop/Guide.md");
        assert_eq!(
            first("album songs", "Old"),
            ("Old/Band.md".into(), Fit::Clear)
        );
        // A folder that only begins with the same word is not the archive.
        assert_eq!(first("paint boat", "Old").0, "Old plans/Boat.md");
    }

    #[test]
    fn the_newer_line_comes_first_unless_the_question_names_its_time() {
        let root = crate::test_dir();
        let state = crate::test_dir();
        for (name, text) in [
            (
                "2026-11-12.md",
                "# Card\nThe card balance is 59.11.\nThe boat keys are in the blue box.\n",
            ),
            (
                "2026-12-30.md",
                "# Day\nPut money on the card, so the balance is 105.15 now and nothing is owed.\n\
                 Source: [[Shop/Receipt|card balance]]\nA box came by post.\n",
            ),
        ] {
            fs::write(root.path().join(name), text).unwrap();
        }
        let mut index = Index::new(root.path(), state.path());
        index.refresh(|| false).unwrap();
        let mut first = |s: &str| {
            let a = index.ask(&[s.into()], "").unwrap();
            a.passages[0].sentence.clone()
        };
        assert!(first("card balance").contains("105.15"));
        assert!(first("card balance in november").contains("59.11"));
        // A newer line on another subject does not push the answer away.
        assert!(first("boat keys box").contains("blue box"));
        assert_eq!(date("Paid 03.07.2026 in cash").unwrap(), "2026-07-03");
        assert_eq!(date("2026-07-03T10:00").unwrap(), "2026-07-03");
        assert_eq!(date("Version 10.20.30.40"), None);
    }

    #[test]
    fn words_meet_in_other_forms_but_not_by_chance() {
        let meet = |a: &str, b: &str| {
            let b = fold(b);
            let word = Word {
                root: root(&b),
                plain: plain(&b),
                text: b,
                weight: 1.,
            };
            similarity(&fold(a), &mut None, &word) > 0.
        };
        for (a, b) in [
            ("otaq", "otağından"),
            ("kitabın", "kitap"),
            ("qeydlərimizdə", "qeyd"),
            ("müşteriler", "müşteriye"),
            ("painted", "painter"),
        ] {
            assert!(meet(a, b), "{a} {b}")
        }
        for (a, b) in [
            ("ana", "anbar"),
            ("230", "23"),
            ("kart", "karton"),
            ("bal", "balans"),
        ] {
            assert!(!meet(a, b), "{a} {b}")
        }
        assert!(misspelt("supabase", "supbase") && misspelt("yazici", "yazcii"));
        assert!(!misspelt("masa", "kasa") && !misspelt("kitab", "kabin"));
    }
}
