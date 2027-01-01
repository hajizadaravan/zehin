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
    pub line: String,
    // Only replace an entry still belonging to this session.
    pub replace: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct Pending {
    request: Request,
    base: Option<String>,
    after: String,
}

impl Request {
    fn edit(&self, old: &str, authors: &[Author]) -> io::Result<String> {
        if self.line.contains(['\r', '\n']) || self.line.trim().is_empty() {
            return Err(invalid("Expected one non-empty line"));
        }
        let mut text = old.to_owned();
        if let Some(id) = &self.replace {
            let mut offset = old.len() - old.strip_prefix('\u{feff}').unwrap_or(old).len();
            for (line, writer) in rows(old).zip(authors) {
                if writer.id == *id && writer.session == self.author.session {
                    text.replace_range(offset..offset + line.len(), &self.line);
                    return Ok(text);
                }
                offset += line.len();
                offset += if old[offset..].starts_with("\r\n") {
                    2
                } else {
                    1
                };
            }
        }
        let eol = if old.contains("\r\n") { "\r\n" } else { "\n" };
        if !old.is_empty() && !old.ends_with('\n') && old != "\u{feff}" {
            text.push_str(eol)
        }
        text.push_str(&self.line);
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
        save(&self.dir.join("pending.json"), &p)?;
        self.finish(p)
    }

    fn completed(&self, id: &str) -> io::Result<bool> {
        let path = self.dir.join("receipts").join(key(id));
        Ok(optional(fs::read_to_string(path))?.as_deref() == Some(id))
    }

    pub(super) fn recover(&mut self) -> io::Result<()> {
        if let Some(bytes) = optional(fs::read(self.dir.join("pending.json")))? {
            self.finish(serde_json::from_slice(&bytes)?)?;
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
                if current.is_none() && p.base.is_some() {
                    return Err(invalid("Note was removed during the write"));
                }
                let Merge::Clean(bytes) =
                    merge(base.as_bytes(), p.after.as_bytes(), text.as_bytes())
                else {
                    return Err(invalid(
                        "The note changed during the write. Review pending.json",
                    ));
                };
                if bytes != text.as_bytes() {
                    match disk::replace_checked(
                        &path,
                        current.as_deref().map(str::as_bytes),
                        |f| f.write_all(&bytes),
                        || Ok(()),
                    )? {
                        disk::Swap::Raced => continue,
                        disk::Swap::Displaced => {
                            report(&self.dir, &"A simultaneous edit was kept beside the note")
                        }
                        disk::Swap::Done => (),
                    }
                }
                self.record(&r.note, &p.after, &by)?;
                self.record(
                    &r.note,
                    std::str::from_utf8(&bytes).map_err(|_| invalid("Invalid note text"))?,
                    &Observation::outside(),
                )?;
            } else {
                self.record(&r.note, text, &by)?;
            }
            append(
                &log,
                &json!({"type":"done","id":id,"time":now(),"note":r.note}),
            )?;
            let receipts = self.dir.join("receipts");
            private(&receipts)?;
            write_atomic(&receipts.join(key(id)), id.as_bytes())?;
            return fs::remove_file(pending);
        }
        Err(io::ErrorKind::WouldBlock.into())
    }
}
