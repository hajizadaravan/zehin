// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::{io, thread, time::Duration};

/// Another program at work on the file. While Zehin reads it, Windows turns
/// other writers away for a moment, and they try again.
#[allow(dead_code)]
pub fn outside<T>(mut work: impl FnMut() -> io::Result<T>) -> T {
    for _ in 0..1000 {
        match work() {
            Err(e) if cfg!(windows) && e.raw_os_error() == Some(32) => {
                thread::sleep(Duration::from_millis(1))
            }
            done => return done.unwrap(),
        }
    }
    panic!("The file stayed locked");
}

pub fn temp() -> tempfile::TempDir {
    tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap()
}
