// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::{io::Write, path::Path, time::Duration};
use zehin_core::{Note, Pos};

fn main() {
    let mut args = std::env::args_os().skip(1);
    let dir = std::path::PathBuf::from(args.next().unwrap());
    if let Some(first) = args.next() {
        type_until_killed(&dir, first.to_str().unwrap().parse().unwrap());
    }
    let mut n = Note::open(&dir.join("a.md"), &dir).unwrap();
    for i in 0..1000 {
        let p = Pos { line: 0, col: i };
        n.replace(p, p, "ə");
    }
    std::process::abort();
}

// Types numbered words and saves all the time. A word is reported on the
// standard output as soon as the call that typed it has returned.
fn type_until_killed(dir: &Path, first: u32) -> ! {
    let mut n = Note::open(&dir.join("notes/a.md"), dir).unwrap();
    let mut random = u64::from(first) * 2_654_435_761 + 88_172_645;
    let mut pick = move |below: usize| {
        random ^= random << 13;
        random ^= random >> 7;
        random ^= random << 17;
        (random >> 11) as usize % below
    };
    let mut out = std::io::stdout();
    let mut line = 0;
    for word in first..=u32::MAX {
        if pick(40) == 0 {
            line = pick(n.document().line_count());
        }
        line = line.min(n.document().line_count() - 1);
        let at = Pos {
            line,
            col: usize::MAX,
        };
        let text = format!("ə{word}.");
        n.replace(at, at, &text);
        out.write_all(&word.to_le_bytes()).unwrap();
        match pick(60) {
            0 => n.start(true),
            1..4 => n.start(false),
            4 => drop(n.replace(at, at, "\n")),
            _ => (),
        }
        while n.collect(false).is_some() {
            while n.take_conflict().is_some() {}
        }
        std::thread::sleep(Duration::from_micros(pick(500) as u64));
    }
    unreachable!()
}
