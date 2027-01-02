// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

pub struct Rng(pub u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
    pub fn range(&mut self, n: usize) -> usize {
        (self.next() as usize) % n
    }
    pub fn chance(&mut self, num: usize, den: usize) -> bool {
        self.range(den) < num
    }
}

pub fn sequences(run_range: fn(u64, u64) -> (usize, usize)) {
    let total = if std::env::var_os("ZEHIN_STRESS").is_some() {
        20_000
    } else {
        120
    };
    std::thread::scope(|s| {
        for i in 0..3 {
            s.spawn(move || {
                let (ok, refused) = run_range(i * total / 3, (i + 1) * total / 3);
                assert_eq!(ok + refused, ((i + 1) * total / 3 - i * total / 3) as usize);
                assert!(ok > 0);
                eprintln!("{ok} succeeded, {refused} refused");
            });
        }
    });
}
