// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use serde_json::json;
use std::collections::HashMap;
use std::fs;
use tempfile::tempdir;
use zehin_memory::*;

mod random;
use random::Rng;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Eol {
    Lf,
    CrLf,
    None,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stage {
    Pre,
    Target,
    Post,
}

#[derive(Clone, Debug)]
struct ModelLine {
    text: String,
    eol: Eol,
    stage: Stage,
}

#[derive(Clone, Debug)]
struct Doc {
    bom: bool,
    lines: Vec<ModelLine>,
}

impl Doc {
    fn render(&self) -> String {
        let mut out = String::new();
        if self.bom {
            out.push('\u{feff}');
        }
        for (i, line) in self.lines.iter().enumerate() {
            out.push_str(&line.text);
            let last = i + 1 == self.lines.len();
            match line.eol {
                Eol::Lf => out.push('\n'),
                Eol::CrLf => out.push_str("\r\n"),
                Eol::None if last => {}
                Eol::None => out.push('\n'),
            }
        }
        out
    }

    fn normalize_eols(&mut self) {
        let n = self.lines.len();
        for (i, line) in self.lines.iter_mut().enumerate() {
            if i + 1 < n && line.eol == Eol::None {
                line.eol = Eol::Lf;
            }
        }
        if let Some(last) = self.lines.last_mut()
            && last.text.is_empty()
            && last.eol == Eol::None
        {
            last.eol = Eol::Lf;
        }
    }
}

const POOL: &[&str] = &[
    "",
    "a",
    "b",
    "c",
    "  ",
    "ə ı ö ğ ş ç",
    "ə ı ö ğ ş ç 😃 e\u{301}",
    "🦀 şüşə çörək ğ",
    "👨‍👩‍👧‍👦 a\u{308}",
    "dup",
    "same line",
    "- item 1",
    "## 2026-12-31",
    "trailing  ",
];

fn random_line(rng: &mut Rng, tag: &mut u64, allow_dup: bool) -> String {
    if allow_dup && rng.chance(6, 10) {
        POOL[rng.range(POOL.len())].to_owned()
    } else {
        *tag += 1;
        let base = POOL[rng.range(POOL.len())];
        if base.is_empty() && rng.chance(1, 3) {
            String::new()
        } else {
            format!("{base} #{tag}")
        }
    }
}

fn random_eol(rng: &mut Rng, last: bool) -> Eol {
    match rng.range(if last { 3 } else { 2 }) {
        0 => Eol::Lf,
        1 => Eol::CrLf,
        _ => Eol::None,
    }
}

fn random_doc(rng: &mut Rng, tag: &mut u64) -> Doc {
    let bom = rng.chance(1, 4);
    let n = rng.range(7);
    let mut lines = Vec::with_capacity(n);
    for i in 0..n {
        let last = i + 1 == n;
        lines.push(ModelLine {
            text: random_line(rng, tag, true),
            eol: random_eol(rng, last),
            stage: Stage::Pre,
        });
    }
    let mut doc = Doc { bom, lines };
    doc.normalize_eols();
    doc
}

fn mutate(doc: &mut Doc, rng: &mut Rng, tag: &mut u64, stage: Stage, unique_bias: bool) {
    let ops = 1 + rng.range(3);
    for _ in 0..ops {
        match rng.range(9) {
            // Insert a line
            0 | 1 => {
                let pos = rng.range(doc.lines.len() + 1);
                let text = random_line(rng, tag, !unique_bias);
                let eol = random_eol(rng, pos == doc.lines.len());
                doc.lines.insert(pos, ModelLine { text, eol, stage });
                doc.normalize_eols();
            }
            // Delete a line
            2 => {
                if !doc.lines.is_empty() {
                    let pos = rng.range(doc.lines.len());
                    doc.lines.remove(pos);
                    doc.normalize_eols();
                }
            }
            // Modify a line's text
            3 => {
                if !doc.lines.is_empty() {
                    let pos = rng.range(doc.lines.len());
                    doc.lines[pos].text = random_line(rng, tag, !unique_bias);
                    doc.lines[pos].stage = stage;
                    doc.normalize_eols();
                }
            }
            // Move a line
            4 => {
                if doc.lines.len() >= 2 {
                    let from = rng.range(doc.lines.len());
                    let mut item = doc.lines.remove(from);
                    if stage == Stage::Target {
                        item.stage = Stage::Target;
                    }
                    let to = rng.range(doc.lines.len() + 1);
                    doc.lines.insert(to, item);
                    doc.normalize_eols();
                }
            }
            // Duplicate a line
            5 => {
                if !doc.lines.is_empty() {
                    let from = rng.range(doc.lines.len());
                    let mut item = doc.lines[from].clone();
                    item.stage = stage;
                    let to = rng.range(doc.lines.len() + 1);
                    doc.lines.insert(to, item);
                    doc.normalize_eols();
                }
            }
            // Toggle/swap line ending
            6 => {
                if !doc.lines.is_empty() {
                    let pos = rng.range(doc.lines.len());
                    let last = pos + 1 == doc.lines.len();
                    doc.lines[pos].eol = random_eol(rng, last);
                    doc.normalize_eols();
                }
            }
            // Toggle BOM
            7 => {
                doc.bom = !doc.bom;
            }
            // Insert empty line or clear
            _ => {
                if rng.chance(1, 5) {
                    doc.lines.clear();
                } else {
                    let pos = rng.range(doc.lines.len() + 1);
                    doc.lines.insert(
                        pos,
                        ModelLine {
                            text: String::new(),
                            eol: random_eol(rng, pos == doc.lines.len()),
                            stage,
                        },
                    );
                    doc.normalize_eols();
                }
            }
        }
    }
}

fn record_note(m: &mut Memory, note: &str, text: &str, who: &str, session: &str) {
    fs::write(m.root.join(note), text).unwrap();
    m.record(
        note,
        text,
        &Observation {
            author: Author {
                session: session.into(),
                model: "test".into(),
                ..Author::named(who)
            },
            ..Observation::outside()
        },
    )
    .unwrap();
}

fn row_counts(text: &str) -> HashMap<String, isize> {
    let mut map = HashMap::new();
    for r in rows(text) {
        *map.entry(r.to_owned()).or_insert(0) += 1;
    }
    map
}

fn is_subsequence(needle: &[&str], haystack: &[&str]) -> bool {
    let mut j = 0;
    for &item in haystack {
        if j < needle.len() && item == needle[j] {
            j += 1;
        }
    }
    j == needle.len()
}

fn run_range(start: u64, end: u64) -> (usize, usize) {
    let mut succeeded = 0usize;
    let mut refused = 0usize;

    for seed in start..end {
        let dir = tempdir().unwrap();
        let state = tempdir().unwrap();
        let mut m = Memory::open(state.path(), dir.path()).unwrap();
        let note = "A.md";
        let path = m.root.join(note);
        let mut rng = Rng(seed.wrapping_mul(0x517cc1b727220a95) ^ 0x123456789abcdef);
        let mut tag = seed * 100;

        let mut doc = random_doc(&mut rng, &mut tag);
        let d0 = doc.render();
        record_note(&mut m, note, &d0, "you", "s0");

        if rng.chance(1, 2) {
            mutate(&mut doc, &mut rng, &mut tag, Stage::Pre, false);
            let d1 = doc.render();
            if d1 != d0 {
                let who = if rng.chance(1, 2) { "you" } else { "claude" };
                record_note(&mut m, note, &d1, who, "s1");
            }
        }

        let t_pre = fs::read_to_string(&path).unwrap();

        let mut t_post = t_pre.clone();
        for _ in 0..5 {
            mutate(&mut doc, &mut rng, &mut tag, Stage::Target, false);
            t_post = doc.render();
            if t_post != t_pre {
                break;
            }
        }
        if t_post == t_pre {
            doc.lines.push(ModelLine {
                text: random_line(&mut rng, &mut tag, false),
                eol: Eol::Lf,
                stage: Stage::Target,
            });
            doc.normalize_eols();
            t_post = doc.render();
        }
        let target_sess = format!("codex-{seed}");
        record_note(&mut m, note, &t_post, "codex", &target_sess);

        let changes = m
            .changes(&json!({"note": note, "session": target_sess, "limit": 1}))
            .unwrap();
        let target_id = changes["items"][0]["id"].as_str().unwrap().to_owned();

        let post_steps = rng.range(5);
        for step in 0..post_steps {
            let prev = fs::read_to_string(&path).unwrap();
            let unique_bias = rng.chance(1, 2);
            mutate(&mut doc, &mut rng, &mut tag, Stage::Post, unique_bias);
            let next = doc.render();
            if next == prev {
                continue;
            }
            let unrecorded_last = step + 1 == post_steps && rng.chance(1, 4);
            if unrecorded_last {
                fs::write(&path, &next).unwrap();
            } else {
                let who = match rng.range(3) {
                    0 => "you",
                    1 => "claude",
                    _ => "outside",
                };
                record_note(&mut m, note, &next, who, &format!("p-{seed}-{step}"));
            }
        }

        let t_cur = fs::read_to_string(&path).unwrap();
        let bytes_before = fs::read(&path).unwrap();

        let c_pre = row_counts(&t_pre);
        let c_post = row_counts(&t_post);
        let c_cur = row_counts(&t_cur);

        let mut delta_t: HashMap<String, isize> = HashMap::new();
        for (k, v) in &c_post {
            *delta_t.entry(k.clone()).or_insert(0) += *v;
        }
        for (k, v) in &c_pre {
            *delta_t.entry(k.clone()).or_insert(0) -= *v;
        }

        // Lines newly introduced/modified by post-target edits whose text did not appear in t_pre or t_post
        // (so target never touched/moved them) must survive intact in exact relative order.
        let post_lines_expected: Vec<&str> = doc
            .lines
            .iter()
            .filter(|l| {
                l.stage == Stage::Post
                    && !c_pre.contains_key(&l.text)
                    && !c_post.contains_key(&l.text)
            })
            .map(|l| l.text.as_str())
            .collect();

        // Pre-target lines that were untouched by target AND whose text had identical count and no target move.
        let pre_untouched_expected: Vec<&str> = doc
            .lines
            .iter()
            .filter(|l| {
                l.stage == Stage::Pre
                    && delta_t.get(&l.text).copied().unwrap_or(0) == 0
                    && c_pre.get(&l.text).copied().unwrap_or(0) == 1
                    && c_cur.get(&l.text).copied().unwrap_or(0) == 1
            })
            .map(|l| l.text.as_str())
            .collect();

        let Ok(res) = m.restore(&target_id) else {
            refused += 1;
            assert_eq!(fs::read(&path).unwrap(), bytes_before, "seed {seed}");
            continue;
        };
        succeeded += 1;
        let after = fs::read_to_string(&path).unwrap();
        let after_rows: Vec<_> = rows(&after).collect();
        let mut expected = c_cur;
        for (line, delta) in delta_t {
            *expected.entry(line).or_default() -= delta;
        }
        expected.retain(|_, v| *v != 0);
        assert_eq!(row_counts(&after), expected, "seed {seed}");
        assert!(
            is_subsequence(&post_lines_expected, &after_rows),
            "seed {seed}"
        );
        assert!(
            is_subsequence(&pre_untouched_expected, &after_rows),
            "seed {seed}"
        );
        if t_pre.starts_with('\u{feff}') == t_post.starts_with('\u{feff}') {
            assert_eq!(
                after.starts_with('\u{feff}'),
                t_cur.starts_with('\u{feff}'),
                "seed {seed}"
            );
        }
        assert!(
            !after
                .strip_prefix('\u{feff}')
                .unwrap_or(&after)
                .contains('\u{feff}')
        );
        m.restore(res["change"].as_str().unwrap())
            .unwrap_or_else(|e| panic!("seed {seed}: {e}"));
        assert_eq!(fs::read(&path).unwrap(), bytes_before, "seed {seed}");
    }
    (succeeded, refused)
}

#[test]
fn random_restore_sequences() {
    random::sequences(run_range);
}
