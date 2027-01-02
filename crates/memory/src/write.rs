// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! An entry is put aside before the note is touched and crossed off after.
//! One that cannot be saved now waits without holding up the others.
use super::*;
use serde_json::json;
use store::append;
use zehin_core::{Merge, merge};

#[derive(Serialize, Deserialize, Clone)]
pub struct Proposal {
    pub text: String,
    pub author: Author,
    /// The rules of one project. Empty: the general ones.
    #[serde(default)]
    pub note: String,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Request {
    pub author: Author,
    pub cwd: PathBuf,
    pub note: String,
    // One or more lines, separated by a line feed.
    pub text: String,
    // The session's own earlier entry. Lines somebody has changed since
    // are no longer part of it and stay.
    pub replace: Vec<String>,
    // Before the first section. The last one may be about something else.
    pub top: bool,
    // Lines that no longer hold, and how they look crossed out.
    #[serde(default)]
    pub crossed: Vec<(String, String)>,
}

#[derive(Serialize, Deserialize)]
struct Pending {
    request: Request,
    time: i64,
    base: Option<String>,
    after: String,
    // The note as it was and as it was to become, for recognising what an
    // interrupted swap has left beside it.
    expected: Option<String>,
    staged: String,
    failed: Option<String>,
}

impl Request {
    fn edit(&self, old: &str, authors: &[Author]) -> io::Result<String> {
        if self.text.contains('\r') || self.text.trim().is_empty() {
            return Err(invalid("Expected text"));
        }
        let crossed = self.cross(old);
        let old = crossed.as_str();
        let eol = if old.contains("\r\n") { "\r\n" } else { "\n" };
        let block = self.text.replace('\n', eol);
        let mut text = String::new();
        let mut placed = false;
        for (line, writer) in old.split_inclusive('\n').zip(authors) {
            if writer.session != self.author.session || !self.replace.contains(&writer.id) {
                text.push_str(line);
            } else if !placed {
                if line.starts_with('\u{feff}') {
                    text.push('\u{feff}')
                }
                text.push_str(&block);
                text.push_str(eol);
                placed = true;
            }
        }
        if placed {
            if !old.ends_with('\n') && text.ends_with(eol) {
                text.truncate(text.len() - eol.len())
            }
            return Ok(text);
        }
        Ok(insert(old, &self.text, self.top))
    }

    fn cross(&self, old: &str) -> String {
        let mut left = self.crossed.clone();
        let lines = old.split_inclusive('\n').map(|line| {
            let start = if line.starts_with('\u{feff}') { 3 } else { 0 };
            let end = line.trim_end_matches(['\n', '\r']).len().max(start);
            match left.iter().position(|(from, _)| *from == line[start..end]) {
                Some(i) => format!("{}{}{}", &line[..start], left.remove(i).1, &line[end..]),
                None => line.to_owned(),
            }
        });
        lines.collect()
    }

    // Whole lines that were not there before. The owner may have written a
    // longer sentence that begins with the same words.
    fn arrived(&self, before: &str, now: &str) -> bool {
        let block = self.text.trim().lines().collect::<Vec<_>>();
        let count = |text: &str| {
            let lines = rows(text).collect::<Vec<_>>();
            lines.windows(block.len()).filter(|w| *w == block).count()
        };
        count(now) > count(before)
    }
}

/// Add lines at the end, or at the top: above the first section.
pub fn insert(old: &str, new: &str, top: bool) -> String {
    let eol = if old.contains("\r\n") { "\r\n" } else { "\n" };
    let block = new.replace('\n', eol);
    if top && let Some((start, section)) = section(old) {
        let end = start + old[start..section].trim_end().len();
        let (head, rest) = old.split_at(end);
        return if end == start {
            format!("{head}{block}{eol}{eol}{}", rest.trim_start())
        } else {
            format!("{head}{eol}{block}{rest}")
        };
    }
    let mut text = old.to_owned();
    if !old.is_empty() && !old.ends_with('\n') && old != "\u{feff}" {
        text.push_str(eol)
    }
    text.push_str(&block);
    if old.is_empty() || old.ends_with('\n') {
        text.push_str(eol)
    }
    text
}

/// The number of lines in the block of properties before a note's text.
pub fn properties(text: &str) -> usize {
    let mut lines = rows(text).map(str::trim_end);
    if lines.next() != Some("---") {
        return 0;
    }
    lines.position(|l| l == "---").map_or(0, |i| i + 2)
}

/// How deep a heading is, or 0 for any other line.
pub fn depth(line: &str) -> usize {
    let rest = line.trim_start_matches('#');
    let depth = line.len() - rest.len();
    if depth <= 6 && (rest.is_empty() || rest.starts_with([' ', '\t'])) {
        depth
    } else {
        0
    }
}

// Where the text begins and where its first section does. The title of the
// note is not a section.
fn section(text: &str) -> Option<(usize, usize)> {
    let skip = properties(text);
    let mut at = if text.starts_with('\u{feff}') { 3 } else { 0 };
    let mut start = at;
    let mut code = false;
    let mut headings = vec![];
    for (i, line) in text[at..].split_inclusive('\n').enumerate() {
        if i == skip {
            start = at
        }
        if i >= skip {
            if line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~") {
                code = !code
            }
            let depth = depth(line.trim_end());
            if depth > 0 && !code {
                headings.push((depth, at))
            }
        }
        at += line.len();
    }
    let titles = headings.iter().filter(|(depth, _)| *depth == 1).count();
    let title = titles == 1 && headings[0].0 == 1;
    headings.get(usize::from(title)).map(|(_, at)| (start, *at))
}

impl Memory {
    pub fn write(&mut self, request: Request) -> io::Result<()> {
        let id = request.author.id.clone();
        if id.is_empty() {
            return Err(invalid("Missing request id"));
        }
        if self.completed(&id)? {
            return Ok(());
        }
        let file = self.pending(&id);
        let retry = file.exists();
        if !retry {
            let path = self.path(&request.note)?;
            let base = optional(fs::read_to_string(&path))?;
            let old = base.as_deref().unwrap_or_default();
            if base.is_some() {
                self.welcome(&request.note, old)?
            }
            self.record(&request.note, old, &Observation::outside())?;
            let after = request.edit(old, &self.authors(&request.note, old))?;
            let p = Pending {
                request,
                time: now(),
                expected: base.clone(),
                staged: after.clone(),
                base,
                after,
                failed: None,
            };
            private(&self.dir.join("pending"))?;
            keep(&file, &p)?;
        }
        self.finish(&file, retry).map_err(|e| {
            io::Error::new(
                e.kind(),
                format!(
                    "Not saved yet: {e}. Zehin keeps the text and tries again with the next command, so do not repeat it"
                ),
            )
        })
    }

    /// Whether the entry is put aside and will still be saved.
    pub fn kept(&self, id: &str) -> bool {
        self.pending(id).exists()
    }

    fn pending(&self, id: &str) -> PathBuf {
        self.dir.join("pending").join(key(id))
    }

    fn completed(&self, id: &str) -> io::Result<bool> {
        let path = self.dir.join("receipts").join(key(id));
        Ok(optional(fs::read_to_string(path))?.as_deref() == Some(id))
    }

    fn entries(&self) -> io::Result<Vec<(PathBuf, Pending)>> {
        let mut list = vec![];
        for entry in optional(fs::read_dir(self.dir.join("pending")))?
            .into_iter()
            .flatten()
        {
            let path = entry?.path();
            if hidden(&path) {
                continue;
            }
            let Some(bytes) = self.ours(&path) else {
                continue;
            };
            match serde_json::from_slice::<Pending>(&bytes) {
                Ok(p) => list.push((path, p)),
                Err(e) => self.aside(&path, &e)?,
            }
        }
        list.sort_by_key(|(_, p)| p.time);
        Ok(list)
    }

    // What waits for a note goes along when the note gets another name.
    pub(super) fn follow_entries(&self, from: &str, to: &str) -> io::Result<()> {
        for (file, mut p) in self.entries()? {
            if p.request.note == from {
                p.request.note = to.into();
                keep(&file, &p)?
            }
        }
        Ok(())
    }

    /// Entries that could not be saved so far: note, text and reason.
    pub fn waiting(&self) -> io::Result<Vec<(String, String, String)>> {
        let list = self.entries()?.into_iter();
        Ok(list
            .map(|(_, p)| (p.request.note, p.request.text, p.failed.unwrap_or_default()))
            .collect())
    }

    pub(super) fn recover(&mut self) -> io::Result<()> {
        for (file, mut p) in self.entries()? {
            if let Err(e) = self.finish(&file, true) {
                let e = e.to_string();
                if p.failed.as_ref() != Some(&e) {
                    report(&self.dir, &format!("{}: {e}", p.request.note));
                    p.failed = Some(e);
                    keep(&file, &p)?
                }
            }
        }
        Ok(())
    }

    fn receipt(&self, file: &Path, note: &str, id: &str) -> io::Result<()> {
        append(
            &self.dir.join("journal.jsonl"),
            &json!({"type":"done","id":id,"time":now(),"note":note}),
            false,
        )?;
        let receipts = self.dir.join("receipts");
        private(&receipts)?;
        cache(&receipts.join(key(id)), id.as_bytes())?;
        fs::remove_file(file)
    }

    fn finish(&mut self, file: &Path, retry: bool) -> io::Result<()> {
        let mut p: Pending = serde_json::from_slice(&fs::read(file)?)
            .map_err(|e| invalid(&format!("Damaged entry: {e}")))?;
        let id = p.request.author.id.clone();
        if self.completed(&id)? {
            return fs::remove_file(file);
        }
        if !self.root.is_dir() {
            return Err(invalid("Notes folder is missing"));
        }
        if p.base.is_some()
            && !self.path(&p.request.note)?.exists()
            && let Some(name) = self.renamed(&p.request.note)
        {
            p.request.note = name;
            keep(file, &p)?
        }
        let note = p.request.note.clone();
        let path = self.path(&note)?;
        // A complete change proves the swap happened. Finish its snapshot
        // once, without replaying the request over any subsequent disk edit.
        if retry && let Some(change) = self.logged_change(&id, &note, &p.request.author.agent)? {
            let (before, authors) = self.previous(&note)?;
            if change["pre"] == shared::hash(&before) {
                let after = [&p.staged, &p.after]
                    .into_iter()
                    .find(|s| change["post"] == shared::hash(s))
                    .ok_or_else(|| invalid("history_gap"))?;
                let mut writer = p.request.author;
                writer.time = change["time"].as_i64();
                let credits = history::follow(&before, &authors, after, &writer, None);
                self.snapshot(&note, after, &credits.authors)?;
            }
            return self.receipt(file, &note, &id);
        }
        let log = self.dir.join("journal.jsonl");
        append(
            &log,
            &json!({"type":"begin","time":now(),"id":id,"note":note}),
            false,
        )?;
        let author = p.request.author.clone();
        let cwd = p.request.cwd.clone();
        let by = Observation {
            author,
            cwd: &cwd,
            overlap: None,
        };
        for _ in 0..5 {
            if path.parent().is_some_and(Path::is_dir) {
                disk::settle_entry(&path, |left| {
                    p.expected.as_deref().is_some_and(|t| t.as_bytes() == left)
                        || p.staged.as_bytes().starts_with(left)
                })?
            }
            let current = optional(fs::read_to_string(&path))?;
            let text = current.as_deref().unwrap_or_default();
            let base = p.base.as_deref().unwrap_or_default();
            if !p.request.crossed.is_empty()
                && text != p.after
                && text != base
                && !p.request.arrived(base, text)
            {
                return Err(invalid("The sentence changed during replacement"));
            }
            if text == p.after {
                self.record(&note, text, &by)?;
            } else {
                let merged = match merge(base.as_bytes(), p.after.as_bytes(), text.as_bytes()) {
                    Merge::Clean(bytes) if current.is_some() || p.base.is_none() => {
                        String::from_utf8(bytes).map_err(|_| invalid("Invalid note text"))?
                    }
                    // Somebody else wrote in the same place. Add to what is
                    // there now, unless the entry already arrived.
                    _ if p.request.arrived(base, text) => text.to_owned(),
                    _ => p.request.edit(text, &self.authors(&note, text))?,
                };
                if merged == text {
                    self.record(&note, &p.after, &by)?;
                    self.record(&note, text, &Observation::outside())?;
                } else {
                    self.record(&note, text, &Observation::outside())?;
                    if let Some(dir) = path.parent() {
                        fs::create_dir_all(dir)?
                    }
                    if p.expected != current || p.staged != merged {
                        p.expected.clone_from(&current);
                        p.staged.clone_from(&merged);
                        keep(file, &p)?
                    }
                    let expected = current.as_deref().map(str::as_bytes);
                    let swap = disk::replace_entry(&path, expected, merged.as_bytes());
                    match swap.map_err(plain)? {
                        disk::Swap::Raced => continue,
                        // Either the old text, or somebody's last edit.
                        disk::Swap::Displaced => {
                            disk::settle_entry(&path, |left| expected.is_some_and(|t| t == left))?
                        }
                        disk::Swap::Done => (),
                    }
                    self.record(&note, &merged, &by)?;
                }
            }
            return self.receipt(file, &note, &id);
        }
        Err(io::Error::new(
            io::ErrorKind::WouldBlock,
            "Another program keeps writing to the note",
        ))
    }
}

// Without the name of a file that is another one at every attempt.
fn plain(e: io::Error) -> io::Error {
    if e.raw_os_error().is_none() && e.get_ref().is_some() {
        e.kind().into()
    } else {
        e
    }
}

fn keep(file: &Path, p: &Pending) -> io::Result<()> {
    cache(file, &serde_json::to_vec(p)?)
}

#[cfg(test)]
mod tests {
    use super::insert;
    #[test]
    fn a_rule_goes_above_the_first_section() {
        for (old, new) in [
            ("", "- x\n"),
            ("- a", "- a\n- x"),
            ("- a\n\n## Never\n- b\n", "- a\n- x\n\n## Never\n- b\n"),
            (
                "# Rules\r\n\r\n## Never\r\n- b",
                "# Rules\r\n- x\r\n\r\n## Never\r\n- b",
            ),
            ("\u{feff}## Never\n- b\n", "\u{feff}- x\n\n## Never\n- b\n"),
            (
                "# Never\n- b\n# Always\n- c\n",
                "- x\n\n# Never\n- b\n# Always\n- c\n",
            ),
            (
                "---\n# hidden\na: b\n---\n## Never\n- b\n",
                "---\n# hidden\na: b\n---\n- x\n\n## Never\n- b\n",
            ),
            (
                "# Rules\n```\n# no\n```\n",
                "# Rules\n```\n# no\n```\n- x\n",
            ),
        ] {
            assert_eq!(insert(old, "- x", true), new, "{old}")
        }
    }
}
