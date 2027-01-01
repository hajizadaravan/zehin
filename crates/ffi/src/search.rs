// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::{ZText, ZVault, result};
use std::ffi::c_void;
use zehin_core::search::{Index, Results};

type Stop = extern "C" fn(*mut c_void) -> bool;

#[unsafe(no_mangle)]
pub extern "C" fn z_vault_find(v: &mut ZVault, name: ZText, from: ZText, wiki: bool) -> ZText {
    ZText::new(
        v.inner
            .find(name.text(), from.text(), wiki)
            .unwrap_or_default(),
    )
}

#[unsafe(no_mangle)]
pub extern "C" fn z_index_open(root: ZText, state: ZText) -> Box<Index> {
    Box::new(Index::new(root.path(), state.path()))
}

#[unsafe(no_mangle)]
pub extern "C" fn z_index_close(_: Option<Box<Index>>) {}

#[unsafe(no_mangle)]
pub extern "C" fn z_index_refresh(index: &mut Index, stop: Stop, ctx: *mut c_void) -> bool {
    result(index.refresh(|| stop(ctx)).map(|_| true))
}

#[unsafe(no_mangle)]
pub extern "C" fn z_index_search(
    index: &mut Index,
    query: ZText,
    expanded: ZText,
    stop: Stop,
    ctx: *mut c_void,
) -> Option<Box<Results>> {
    let paths = expanded
        .text()
        .split_terminator('\0')
        .map(str::to_owned)
        .collect();
    result(
        index
            .search(query.text(), &paths, || stop(ctx))
            .map(|r| Some(Box::new(r))),
    )
}

#[unsafe(no_mangle)]
pub extern "C" fn z_index_links(
    index: &mut Index,
    path: ZText,
    stop: Stop,
    ctx: *mut c_void,
) -> Option<Box<Results>> {
    result(
        index
            .links(path.text(), || stop(ctx))
            .map(|r| Some(Box::new(r))),
    )
}

#[unsafe(no_mangle)]
pub extern "C" fn z_results_close(_: Option<Box<Results>>) {}

#[repr(C)]
#[derive(Default)]
pub struct ZRow {
    path: ZText,
    text: ZText,
    line: i32,
    more: usize,
    from: u32,
    to: u32,
    marks: *const u32,
    count: usize,
}

#[unsafe(no_mangle)]
pub extern "C" fn z_results_row(list: &Results, i: usize) -> ZRow {
    let Some(row) = list.row(i) else {
        return ZRow::default();
    };
    ZRow {
        path: ZText::new(row.path),
        text: ZText::new(row.text),
        line: row.line.map_or(-1, |n| n as i32),
        more: row.more,
        from: row.from,
        to: row.to,
        marks: row.marks.as_ptr(),
        count: row.marks.len(),
    }
}

#[repr(C)]
pub struct ZChanges {
    count: usize,
    notes: usize,
    lines: usize,
    first: usize,
    suffix: usize,
    same_keys: bool,
}

#[unsafe(no_mangle)]
pub extern "C" fn z_results_changes(list: &Results, old: Option<&Results>) -> ZChanges {
    let empty = Results::default();
    let prev = old.unwrap_or(&empty);
    let first = prev
        .rows()
        .zip(list.rows())
        .take_while(|(a, b)| a == b)
        .count();
    let suffix = prev
        .rows()
        .skip(first)
        .rev()
        .zip(list.rows().skip(first).rev())
        .take_while(|(a, b)| a == b)
        .count();
    let same_keys = prev.rows().len() == list.rows().len()
        && prev
            .rows()
            .zip(list.rows())
            .skip(first)
            .take(list.rows().len() - first - suffix)
            .all(|(a, b)| a.path == b.path && a.line == b.line);
    ZChanges {
        count: list.rows().len(),
        notes: list.notes,
        lines: list.lines,
        first,
        suffix,
        same_keys,
    }
}
