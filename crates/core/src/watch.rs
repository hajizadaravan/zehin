// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use notify::{Config, Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

pub struct Watch {
    _watcher: RecommendedWatcher,
    tx: mpsc::Sender<Option<Vec<PathBuf>>>,
    worker: Option<thread::JoinHandle<()>>,
}

impl Drop for Watch {
    fn drop(&mut self) {
        let _ = self.tx.send(None);
        if let Some(worker) = self.worker.take()
            && worker.thread().id() != thread::current().id()
        {
            let _ = worker.join();
        }
    }
}

pub fn watch(
    root: &Path,
    on_change: impl Fn(Vec<PathBuf>) + Send + 'static,
) -> notify::Result<Watch> {
    let (tx, rx) = mpsc::channel();
    let events = tx.clone();
    let root = std::path::absolute(root)?;
    let fallback = root.clone();
    let mut watcher = RecommendedWatcher::new(
        move |event: notify::Result<Event>| {
            let paths = match event {
                Ok(e) if matches!(e.kind, EventKind::Access(_)) => return,
                Ok(e) if !e.need_rescan() && !e.paths.is_empty() => e.paths,
                _ => vec![fallback.clone()],
            };
            let _ = events.send(Some(paths));
        },
        Config::default().with_follow_symlinks(false),
    )?;
    watcher.watch(&root, RecursiveMode::Recursive)?;
    let worker = thread::Builder::new()
        .name("folder".into())
        .spawn(move || {
            while let Ok(Some(first)) = rx.recv() {
                let mut paths = BTreeSet::from_iter(first);
                let until = Instant::now() + Duration::from_millis(100);
                while let Some(remaining) = until.checked_duration_since(Instant::now()) {
                    match rx.recv_timeout(remaining) {
                        Ok(Some(more)) => paths.extend(more),
                        Err(mpsc::RecvTimeoutError::Timeout) => break,
                        _ => return,
                    }
                }
                on_change(paths.into_iter().collect());
            }
        })?;
    Ok(Watch {
        _watcher: watcher,
        tx,
        worker: Some(worker),
    })
}
