// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::{Document, Entry, fold, style};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub(super) fn path(entry: &Entry) -> String {
    let s = entry.path.to_string_lossy();
    if cfg!(windows) {
        s.replace('\\', "/")
    } else {
        s.into_owned()
    }
}

// Like a link in the editor, a name may be relative to the root, relative
// to the writer, or just the last part of a path. Keep tree order for ties.
fn plain(name: &str) -> String {
    let mut parts = Vec::new();
    for part in name.split('/') {
        match part {
            "" | "." => (),
            ".." if parts.last().is_some_and(|p| *p != "..") => {
                parts.pop();
            }
            ".." if name.starts_with('/') => (),
            _ => parts.push(part),
        }
    }
    let mut s = parts.join("/");
    if s.as_bytes()
        .last_chunk::<3>()
        .is_some_and(|end| end.eq_ignore_ascii_case(b".md"))
    {
        s.truncate(s.len() - 3);
    }
    fold(&s)
}

fn nearest<'a>(
    paths: impl Iterator<Item = &'a str>,
    whole: &str,
    name: &str,
    from: &str,
    wiki: bool,
) -> Option<&'a str> {
    let here = if from.is_empty() {
        whole.to_owned()
    } else {
        plain(&format!("{from}/{name}"))
    };
    let tail = format!("/{whole}");
    paths
        .filter_map(|path| {
            let key = plain(path);
            let rank = if key == whole || key == here {
                usize::from((key == whole) != wiki)
            } else if key.ends_with(&tail) {
                let near = path.strip_prefix(from).is_some_and(|s| s.starts_with('/'));
                (if near { 2 } else { 1000 }) + key.matches('/').count()
            } else {
                return None;
            };
            Some((rank, path))
        })
        .min_by_key(|pair| pair.0)
        .map(|pair| pair.1)
}

#[derive(Default)]
pub(crate) struct Names(HashMap<String, Vec<String>>);

impl Names {
    pub fn add(&mut self, entry: &Entry) {
        self.0
            .entry(fold(&entry.name))
            .or_default()
            .push(path(entry));
    }

    pub fn find(&self, name: &str, from: &str, wiki: bool) -> Option<&str> {
        let whole = plain(name);
        let candidates = self.0.get(whole.rsplit('/').next()?)?;
        nearest(
            candidates.iter().map(String::as_str),
            &whole,
            name,
            from,
            wiki,
        )
    }

    pub(super) fn resolve(&self, source: &str, target: &str, wiki: bool) -> Option<&str> {
        let target = target.trim();
        if let Some((scheme, _)) = target.split_once(':')
            && scheme.len() >= 2
            && scheme.as_bytes()[0].is_ascii_alphabetic()
            && scheme
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"+.-".contains(&c))
            && (!wiki
                || matches!(
                    scheme.to_ascii_lowercase().as_str(),
                    "http" | "https" | "mailto"
                ))
        {
            return None;
        }
        let from = source.rsplit_once('/').map_or("", |(p, _)| p);
        let sharp = wiki && target.contains('#') && self.find(target, from, true).is_some();
        let name = if sharp {
            target
        } else {
            target.split('#').next()?
        };
        let decoded = if wiki { name.to_owned() } else { decode(name) };
        let name = decoded.trim().replace('\\', "/");
        if name.is_empty() {
            return None;
        }
        self.find(&name, from, wiki)
    }
}

fn decode(s: &str) -> String {
    let mut bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    while let Some((&b, rest)) = bytes.split_first() {
        if b == b'%'
            && rest.len() >= 2
            && let (Some(a), Some(c)) = (
                (rest[0] as char).to_digit(16),
                (rest[1] as char).to_digit(16),
            )
        {
            out.push((16 * a + c) as u8);
            bytes = &rest[2..];
        } else {
            out.push(b);
            bytes = rest;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[derive(Serialize, Deserialize)]
pub(super) struct Reference {
    pub line: u32,
    pub from: u32,
    pub to: u32,
    // Where the destination stands in the text of all destinations.
    target: (u32, u32),
    pub wiki: bool,
}

impl Reference {
    pub fn target<'a>(&self, all: &'a str) -> &'a str {
        &all[self.target.0 as usize..self.target.1 as usize]
    }
}

// Use exactly the clickable spans. This also handles escaped table bars,
// inline and fenced code, front matter and formatted Markdown labels.
pub(super) fn references(
    doc: &Document,
    line: usize,
    out: &mut Vec<Reference>,
    targets: &mut String,
) {
    if !doc.line(line).contains('[') {
        return;
    }
    for span in doc.spans(line) {
        if span.style & (style::LINK | style::MARKER) != style::LINK {
            continue;
        }
        if let Some(prev) = out.last_mut()
            && prev.line == line as u32
            && prev.to == span.from
        {
            prev.to = span.to;
        } else if let Some(link) = doc.link(line, span.from as usize) {
            let start = targets.len() as u32;
            targets.push_str(&link.target);
            out.push(Reference {
                line: line as u32,
                from: span.from,
                to: span.to,
                target: (start, targets.len() as u32),
                wiki: link.wiki,
            });
        }
    }
}
