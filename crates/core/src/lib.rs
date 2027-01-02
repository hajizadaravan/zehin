// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

pub mod document;
pub mod text;
pub use document::{Change, Document, NotText, Pos};
pub use text::{byte_at, utf16_len};
pub mod markdown;
pub use markdown::{Block, Callout, Fold, Kind, Link, Property, Span, style};
pub mod disk;
mod journal;
mod live;
pub mod merge;
pub mod note;
mod save;
pub use disk::write_atomic;
pub use merge::{Merge, bring_back, merge};
pub use note::{Note, Outside};
pub use save::move_history;

#[cfg(test)]
fn test_dir() -> tempfile::TempDir {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
    std::fs::create_dir_all(&root).unwrap();
    tempfile::tempdir_in(root).unwrap()
}

pub mod vault;
pub mod watch;
pub use text::fold;
pub use vault::{Entry, HIDDEN, NameError, Trashed, Vault, hidden};
pub use watch::{Watch, watch};

pub use journal::Draft;
pub mod search;
