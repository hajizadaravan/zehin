// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use serde_json::json;
use std::fs;
use tempfile::tempdir;
use zehin_memory::*;

mod random;
use random::Rng;

const NOISE_LINES: &[&str] = &[
    "",
    "ə ı ö ğ ş ç 😃 e\u{301}",
    "🦀 şüşə çörək",
    "duplicate noise",
    "- bullet item",
    "## 2026-06-15",
    "   ",
    "Plain prose sentence. Another sentence!",
];

const VALUES: &[&str] = &[
    "96",
    "84",
    "ə ı ö ğ ş ç 😃 e\u{301} 100",
    "🦀 Bakı şüşə 42",
    "👨‍👩‍👧‍👦 77",
    "two words",
    "120 AZN",
];

const PROSE_A: &[&str] = &[
    "The cinema seats 96 people.",
    "Zal 🦀 e\u{301} 96 yerdir.",
    "Qiymət ə ı ö ğ ş ç 100 manatdır.",
    "Server is at Hetzner 😃.",
];

const PROSE_B: &[&str] = &[
    "The cinema seats 84 people.",
    "Zal 🦀 e\u{301} 84 yerdir.",
    "Qiymət ə ı ö ğ ş ç 200 manatdır.",
    "Server is at OVH 😃.",
];

fn eol_str(rng: &mut Rng, last: bool) -> &'static str {
    match rng.range(if last { 3 } else { 2 }) {
        0 => "\n",
        1 => "\r\n",
        _ => "",
    }
}

fn build_file(rng: &mut Rng, fact_line: &str, include_dup_of_fact: bool) -> (String, usize, bool) {
    let bom = rng.chance(1, 3);
    let before_n = rng.range(4);
    let after_n = rng.range(4);
    let mut lines: Vec<String> = Vec::new();
    for _ in 0..before_n {
        lines.push(NOISE_LINES[rng.range(NOISE_LINES.len())].to_owned());
    }
    let mut fact_idx = lines.len();
    lines.push(fact_line.to_owned());
    for _ in 0..after_n {
        lines.push(NOISE_LINES[rng.range(NOISE_LINES.len())].to_owned());
    }
    if include_dup_of_fact {
        let pos = rng.range(lines.len() + 1);
        fact_idx += usize::from(pos <= fact_idx);
        lines.insert(pos, fact_line.to_owned());
    }
    let mut out = String::new();
    if bom {
        out.push('\u{feff}');
    }
    for (i, l) in lines.iter().enumerate() {
        out.push_str(l);
        out.push_str(eol_str(rng, i + 1 == lines.len()));
    }
    (out, fact_idx, bom)
}

fn record_note(m: &mut Memory, note: &str, text: &str, who: &str) {
    fs::write(m.root.join(note), text).unwrap();
    m.record(
        note,
        text,
        &Observation {
            author: Author {
                session: "s".into(),
                model: "m".into(),
                ..Author::named(who)
            },
            ..Observation::outside()
        },
    )
    .unwrap();
}

fn run_range(start: u64, end: u64) -> (usize, usize) {
    let mut succeeded = 0usize;
    let mut refused = 0usize;

    for seed in start..end {
        let dir = tempdir().unwrap();
        let state = tempdir().unwrap();
        let mut rng = Rng(seed.wrapping_mul(0x94d049bb133111eb) ^ 0xfedcba9876543210);
        let is_prose = seed % 2 == 1;
        let same_file = rng.chance(1, 5);

        let (note_a, note_b) = if same_file {
            ("A.md".to_owned(), "A.md".to_owned())
        } else {
            ("A.md".to_owned(), "B.md".to_owned())
        };

        let (val_a, val_b, line_a, line_b, quote_a, quote_b) = if !is_prose {
            let vi = rng.range(VALUES.len());
            let mut vj = rng.range(VALUES.len());
            if vj == vi {
                vj = (vi + 1) % VALUES.len();
            }
            let va = VALUES[vi];
            let vb = VALUES[vj];
            let prefix_a = match rng.range(4) {
                0 => "",
                1 => "- ",
                2 => "- 2026-01-01 · ",
                _ => "  * ",
            };
            let prefix_b = match rng.range(4) {
                0 => "",
                1 => "- ",
                2 => "- 2026-02-01 · ",
                _ => "1. ",
            };
            let trail_a = if rng.chance(1, 3) { "  " } else { "" };
            let trail_b = if rng.chance(1, 3) { " " } else { "" };
            let key_a = if rng.chance(1, 2) { "Qiymət" } else { "Seats" };
            let key_b = if key_a == "Qiymət" {
                "qiymət"
            } else {
                "SEATS"
            };
            (
                va.to_owned(),
                vb.to_owned(),
                format!("{prefix_a}{key_a}:: {va}{trail_a}"),
                format!("{prefix_b}{key_b}:: {vb}{trail_b}"),
                None,
                None,
            )
        } else {
            let pi = rng.range(PROSE_A.len());
            let sa = PROSE_A[pi];
            let sb = PROSE_B[pi];
            let extra_prefix = if rng.chance(1, 2) {
                "Əvvəlki cümlə 😃. "
            } else {
                ""
            };
            let extra_suffix = if rng.chance(1, 2) {
                " Sonrakı cümlə 🦀."
            } else {
                ""
            };
            let date_a = if rng.chance(1, 2) {
                "- 2026-01-01 · "
            } else {
                ""
            };
            let date_b = if rng.chance(1, 2) {
                "- 2026-02-01 · "
            } else {
                ""
            };
            let la = format!("{date_a}{extra_prefix}{sa}{extra_suffix}");
            let lb = format!("{date_b}{sb}");
            let qa = if extra_prefix.is_empty() && extra_suffix.is_empty() {
                None
            } else {
                Some(sa.to_owned())
            };
            (
                sa.to_owned(),
                sb.to_owned(),
                la,
                lb,
                qa,
                Some(sb.to_owned()),
            )
        };

        let mut m = Memory::open(state.path(), dir.path()).unwrap();

        let (idx_a, idx_b) = if same_file {
            let bom = rng.chance(1, 3);
            let mut lines = Vec::new();
            for _ in 0..rng.range(3) {
                lines.push(NOISE_LINES[rng.range(NOISE_LINES.len())].to_owned());
            }
            let ia = lines.len();
            lines.push(line_a.clone());
            for _ in 0..rng.range(3) {
                lines.push(NOISE_LINES[rng.range(NOISE_LINES.len())].to_owned());
            }
            let ib = lines.len();
            lines.push(line_b.clone());
            for _ in 0..rng.range(3) {
                lines.push(NOISE_LINES[rng.range(NOISE_LINES.len())].to_owned());
            }
            if rng.chance(1, 6) {
                lines.push(line_a.clone());
            }
            let mut out = String::new();
            if bom {
                out.push('\u{feff}');
            }
            for (i, l) in lines.iter().enumerate() {
                out.push_str(l);
                out.push_str(eol_str(&mut rng, i + 1 == lines.len()));
            }
            let who = if rng.chance(1, 2) { "you" } else { "codex" };
            record_note(&mut m, &note_a, &out, who);
            (ia, ib)
        } else {
            let dup_a = rng.chance(1, 6);
            let dup_b = rng.chance(1, 8);
            let (ta, ia, _) = build_file(&mut rng, &line_a, dup_a);
            let (tb, ib, _) = build_file(&mut rng, &line_b, dup_b);
            let who_a = if rng.chance(1, 2) { "you" } else { "codex" };
            let who_b = if rng.chance(1, 2) { "you" } else { "claude" };
            record_note(&mut m, &note_a, &ta, who_a);
            record_note(&mut m, &note_b, &tb, who_b);
            (ia, ib)
        };

        if is_prose {
            let ref_a = format!("{note_a}:{}", idx_a + 1);
            let ref_b = format!("{note_b}:{}", idx_b + 1);
            let mut args = if let (Some(qa), Some(qb)) = (&quote_a, &quote_b) {
                vec![ref_a, qa.clone(), ref_b, qb.clone()]
            } else {
                vec![ref_a, ref_b]
            };
            if rng.chance(1, 2) {
                args.push("--newer".into());
                args.push(if rng.chance(1, 2) { "left" } else { "right" }.into());
            }
            m.contradict(&args)
                .unwrap_or_else(|e| panic!("seed {seed}: {e}"));
        }
        let conflicts = m.conflicts(&json!({})).unwrap();
        let items = conflicts["items"].as_array().unwrap();
        assert!(!items.is_empty(), "seed {seed}");
        let pair = &items[0];
        let pair_id = pair["id"].as_str().unwrap().to_owned();
        let newer = pair["newer"].as_str().map(str::to_owned);

        // Sometimes mutate target file on disk before decide to test staleness/refusal
        if rng.chance(1, 10) {
            let mut s = fs::read_to_string(dir.path().join(&note_a)).unwrap();
            s.push_str("\noutside edit\n");
            fs::write(dir.path().join(&note_a), s).unwrap();
        }

        let target_arg = match rng.range(3) {
            0 => None,
            1 => Some("left"),
            _ => Some("right"),
        };

        let read = |name: &str| fs::read_to_string(dir.path().join(name)).unwrap();
        let before = [read(&note_a), read(&note_b)];
        let mut req = json!({"action": "update", "id": pair_id});
        if let Some(t) = target_arg {
            req["target"] = json!(t);
        }
        let Ok(res) = m.decide(&req) else {
            refused += 1;
            assert_eq!([read(&note_a), read(&note_b)], before, "seed {seed}");
            continue;
        };
        succeeded += 1;
        let target = target_arg.unwrap_or_else(|| match newer.as_deref() {
            Some("left") => "right",
            Some("right") => "left",
            _ => panic!("seed {seed}"),
        });
        assert_eq!(res["target"], target);
        assert_eq!(res["overridden"], newer.as_deref() == Some(target));
        let side = &pair[target];
        let source = &pair[if target == "left" { "right" } else { "left" }];
        assert_eq!(res["note"], side["note"]);
        let index = usize::from(side["note"] != note_a);
        let mut expected = before[index].clone();
        let n = side["line"].as_u64().unwrap() as usize;
        let start = expected
            .split_inclusive('\n')
            .take(n)
            .map(str::len)
            .sum::<usize>()
            + 3 * usize::from(n == 0 && expected.starts_with('\u{feff}'));
        let range = |f: &serde_json::Value| {
            let col = |key: &str| {
                zehin_core::byte_at(
                    f["text"].as_str().unwrap(),
                    f[key].as_u64().unwrap() as usize,
                )
            };
            col("from")..col("to")
        };
        let old = range(side);
        let new = &source["text"].as_str().unwrap()[range(source)];
        assert!(new == val_a || new == val_b, "seed {seed}");
        expected.replace_range(start + old.start..start + old.end, new);
        assert_eq!(read(res["note"].as_str().unwrap()), expected, "seed {seed}");
        if !same_file {
            assert_eq!(
                read(source["note"].as_str().unwrap()),
                before[1 - index],
                "seed {seed}"
            );
        }
        m.restore(res["change"].as_str().unwrap())
            .unwrap_or_else(|e| panic!("seed {seed}: {e}"));
        assert_eq!([read(&note_a), read(&note_b)], before, "seed {seed}");
    }
    (succeeded, refused)
}

#[test]
fn random_update_sequences() {
    random::sequences(run_range);
}
