// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// cargo run --release -p zehin-core --example search
use std::{fs, time::Instant};
use zehin_core::search::Index;

fn main() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("notes");
    fs::create_dir(&root).unwrap();
    let mut bytes = 0;
    for i in 0..10000 {
        let mut note = format!("# Day {i}\n[[Day {}]]\n", (i + 1) % 10000);
        if i % 20 == 0 {
            note.push_str("Serverin ünvanı dəyişdi.\n");
        }
        for j in 0..50 {
            note.push_str(&format!("Meeting {} with team {} about the tickets and payment for the evening concert in Bakı. 🎟️\n",i*50+j,i%31));
        }
        bytes += note.len();
        fs::write(root.join(format!("Day {i}.md")), note).unwrap();
    }
    println!("{} bytes", bytes);
    for run in 0..3 {
        let at = Instant::now();
        let mut index = Index::new(&root, tmp.path());
        index.refresh(|| false).unwrap();
        println!("Read {run}: {:.1?}", at.elapsed());
        let mut times = vec![];
        for q in [
            "s",
            "se",
            "ser",
            "serv",
            "serve",
            "server",
            "server b",
            "server bak",
            "day 999",
            "payment",
            "meeting",
            "\"evening concert\"",
        ] {
            let at = Instant::now();
            let results = index.search(q, &Default::default(), || false).unwrap();
            times.push(at.elapsed());
            println!(
                "{q:?} {} notes, {} lines: {:.1?}",
                results.notes,
                results.lines,
                times.last().unwrap()
            );
        }
        times.sort();
        println!("Median: {:.1?}", (times[5] + times[6]) / 2);
    }
}
