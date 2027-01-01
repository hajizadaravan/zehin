// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::*;
use serde_json::json;
use std::io::Write;
use store::append;
use zehin_core::{Merge, merge};

#[derive(Serialize, Deserialize, Clone)]
pub struct Proposal {
    pub text: String,
    pub author: Author,
}

#[derive(Serialize, Deserialize)]
pub struct Request {
    pub author: Author,
    pub cwd: PathBuf,
    pub note: String,
    // One or more lines, separated by a line feed.
    pub text: String,
    // The session's own earlier entry. Lines somebody has changed since
    // are no longer part of it and stay.
    pub replace: Vec<String>,
}

#[derive(Serialize, Deserialize)]
struct Pending {
    request: Request,
    base: Option<String>,
    after: String,
}

impl Request {
    fn edit(&self, old: &str, authors: &[Author]) -> io::Result<String> {
        if self.text.contains('\r') || self.text.trim().is_empty() {
            return Err(invalid("Expected text"));
        }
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
        text = old.to_owned();
        if !old.is_empty() && !old.ends_with('\n') && old != "\u{feff}" {
            text.push_str(eol)
        }
        text.push_str(&block);
        if old.is_empty() || old.ends_with('\n') {
            text.push_str(eol)
        }
        Ok(text)
    }
}

impl Memory {
    pub fn write(&mut self, request: Request) -> io::Result<()> {
        let id = &request.author.id;
        if id.is_empty() {
            return Err(invalid("Missing request id"));
        }
        if self.completed(id)? {
            return Ok(());
        }
        if self.dir.join("pending.json").exists() {
            return Err(invalid(
                "An earlier entry is not saved yet. Run zehin status",
            ));
        }
        let path = self.path(&request.note)?;
        let base = optional(fs::read_to_string(&path))?;
        let old = base.as_deref().unwrap_or_default();
        self.record(&request.note, old, &Observation::outside())?;
        let after = request.edit(old, &self.authors(&request.note, old))?;
        if !self.root.is_dir() {
            return Err(invalid("Notes folder is missing"));
        }
        fs::create_dir_all(path.parent().unwrap())?;
        let p = Pending {
            request,
            base,
            after,
        };
        cache(&self.dir.join("pending.json"), &serde_json::to_vec(&p)?)?;
        self.finish(p)
    }

    fn completed(&self, id: &str) -> io::Result<bool> {
        let path = self.dir.join("receipts").join(key(id));
        Ok(optional(fs::read_to_string(path))?.as_deref() == Some(id))
    }

    pub(super) fn recover(&mut self) -> io::Result<()> {
        if let Some(bytes) = optional(fs::read(self.dir.join("pending.json")))? {
            let result = serde_json::from_slice(&bytes)
                .map_err(|e| invalid(&format!("Damaged entry: {e}")))
                .and_then(|p| self.finish(p));
            // A full or read-only disk may recover. Anything else would
            // fail the same way for ever, so keep the text and move on.
            if let Err(e) = result {
                if e.kind() != io::ErrorKind::InvalidData {
                    return Err(e);
                }
                let aside = self.dir.join(format!("unsaved-{}.json", unique()));
                fs::rename(self.dir.join("pending.json"), &aside)?;
                return Err(invalid(&format!("{e}. Kept in {}", aside.display())));
            }
        }
        Ok(())
    }

    fn finish(&mut self, p: Pending) -> io::Result<()> {
        let r = &p.request;
        let id = &r.author.id;
        let pending = self.dir.join("pending.json");
        if self.completed(id)? {
            return fs::remove_file(pending);
        }
        let path = self.path(&r.note)?;
        let log = self.dir.join("journal.jsonl");
        append(
            &log,
            &json!({"type":"begin","time":now(),"id":id,"note":r.note}),
            false,
        )?;
        let by = Observation {
            author: r.author.clone(),
            cwd: &r.cwd,
            overlap: None,
        };
        for _ in 0..5 {
            let current = optional(fs::read_to_string(&path))?;
            let text = current.as_deref().unwrap_or_default();
            let base = p.base.as_deref().unwrap_or_default();
            if text != p.after {
                let merged = match merge(base.as_bytes(), p.after.as_bytes(), text.as_bytes()) {
                    Merge::Clean(bytes) if current.is_some() || p.base.is_none() => {
                        String::from_utf8(bytes).map_err(|_| invalid("Invalid note text"))?
                    }
                    // Somebody else wrote in the same place. Add to what is
                    // there now, unless the entry already arrived.
                    _ if text.replace("\r\n", "\n").contains(r.text.trim()) => text.to_owned(),
                    _ => r.edit(text, &self.authors(&r.note, text))?,
                };
                if merged != text {
                    self.record(&r.note, text, &Observation::outside())?;
                    if let Some(dir) = path.parent() {
                        fs::create_dir_all(dir)?
                    }
                    match disk::replace_checked(
                        &path,
                        current.as_deref().map(str::as_bytes),
                        |f| f.write_all(merged.as_bytes()),
                        || Ok(()),
                    )? {
                        disk::Swap::Raced => continue,
                        disk::Swap::Displaced => {
                            report(&self.dir, &"A simultaneous edit was kept beside the note")
                        }
                        disk::Swap::Done => (),
                    }
                    self.record(&r.note, &merged, &by)?;
                } else {
                    self.record(&r.note, &p.after, &by)?;
                    self.record(&r.note, text, &Observation::outside())?;
                }
            } else {
                self.record(&r.note, text, &by)?;
            }
            append(
                &log,
                &json!({"type":"done","id":id,"time":now(),"note":r.note}),
                false,
            )?;
            let receipts = self.dir.join("receipts");
            private(&receipts)?;
            cache(&receipts.join(key(id)), id.as_bytes())?;
            return fs::remove_file(pending);
        }
        Err(io::ErrorKind::WouldBlock.into())
    }
}
