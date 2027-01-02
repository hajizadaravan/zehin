// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! cargo run --release -p zehin-agent --example measure -- questions.json [previous.json]
//! Set ZEHIN_FOLDER and ZEHIN_STATE to a trial folder and a separate state.
//! stdout is a reusable comparison file. No note text is copied into it.
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, env, fs, io};
use zehin_core::search::{Index, ask::Fit};
use zehin_memory::{Memory, active, state};

#[derive(Deserialize)]
struct Case {
    id: String,
    question: String,
    phrases: Vec<String>,
    notes: Vec<String>,
    sentence: Vec<String>,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct Hit {
    note: Option<usize>,
    sentence: bool,
    // Shown as an answer, rather than as the closest lines.
    clear: bool,
}

type Report = BTreeMap<String, Hit>;
fn main() -> io::Result<()> {
    let mut args = env::args().skip(1);
    let cases: Vec<Case> =
        serde_json::from_slice(&fs::read(args.next().expect("questions.json"))?)?;
    let previous: Report = match args.next() {
        Some(p) => serde_json::from_slice(&fs::read(p)?)?,
        None => Report::new(),
    };
    let mut report = Report::new();
    let state = state()?;
    let m = Memory::open(&state, &active(&state)?)?;
    let mut index = Index::new(&m.root, &state);
    index.refresh(|| false)?;
    for mode in ["phrases", "question"] {
        let (mut notes, mut sentences, mut none, mut total, mut absent, mut doubted) =
            (0, 0, 0, 0, 0, 0);
        for c in &cases {
            let args = if mode == "phrases" {
                &c.phrases
            } else {
                std::slice::from_ref(&c.question)
            };
            let hits = index.ask(args, &m.roles.archive)?;
            let shown = zehin_agent::find::display(&m, &hits)?;
            let fit = hits.fit;
            let hits = hits.passages;
            let hit = Hit {
                note: shown
                    .found
                    .iter()
                    .position(|(p, _)| c.notes.contains(p))
                    .map(|n| n + 1),
                sentence: c.sentence.iter().any(|s| shown.text.contains(s)),
                clear: !shown.found.is_empty() && fit != Fit::Weak,
            };
            let key = format!("{} {mode}", c.id);
            let missed = if c.notes.is_empty() {
                absent += 1;
                none += usize::from(!hit.clear);
                hit.clear
            } else {
                total += 1;
                doubted += usize::from(!hit.clear);
                let right = hit.note.is_some_and(|n| n <= 3);
                notes += usize::from(right);
                sentences += usize::from(hit.sentence);
                !right || !hit.sentence
            };
            if previous.get(&key).is_some_and(|old| *old != hit) {
                eprintln!("changed {key} {:?} → {hit:?}", previous[&key]);
            }
            if missed {
                eprintln!("miss {key} {hit:?}")
            }
            if env::var_os("ZEHIN_SCORES").is_some() {
                eprintln!(
                    "{key} top {:.2} note {:?} sentence {:?}",
                    hits.first().map_or(0., |h| h.score),
                    hits.iter().position(|h| c.notes.contains(&h.path)),
                    hits.iter()
                        .position(|h| c.sentence.iter().any(|s| h.sentence.contains(s)))
                );
            }
            report.insert(key, hit);
        }
        eprintln!(
            "{mode}: first three {notes}/{total}, sentence {sentences}/{total}, doubted {doubted}/{total}; absent answers doubted {none}/{absent}"
        );
    }
    serde_json::to_writer_pretty(io::stdout(), &report)?;
    Ok(())
}
