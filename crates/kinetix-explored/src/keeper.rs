// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Reads and writes the files in a thread of its own, so that the game never waits for the disk.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::thread::JoinHandle;

use crate::file::{self, Key, Sheets};

/// Errands that wait for their turn. What does not fit is asked again later.
const MOST_WAITING: usize = 64;

enum Errand {
    Read(Key),
    Write(Key, Box<Sheets>),
    /// Any other file, by its path.
    Put(PathBuf, Vec<u8>),
}

/// What was in the files of a square.
pub enum Read {
    Nothing,
    Sheets(Box<Sheets>),
    /// They are there and cannot be read now. They must not be written over.
    Failed,
}

pub struct Keeper {
    errands: Option<SyncSender<Errand>>,
    done: Receiver<(Key, Read)>,
    thread: Option<JoinHandle<()>>,
}

impl Keeper {
    /// `wake` is called, from the thread, when something was read.
    pub fn open(folder: PathBuf, wake: impl Fn() + Send + 'static) -> std::io::Result<Self> {
        let (errands, asked) = sync_channel(MOST_WAITING);
        // One for each errand, and one more that is being sent.
        let (answer, done) = sync_channel(MOST_WAITING + 1);
        let work = move || {
            let mut has_failed = false;
            for errand in asked {
                let result = match errand {
                    Errand::Read(key) => {
                        let read = read(&folder, key);
                        if answer.send((key, read)).is_err() {
                            // Nobody listens any more, and there may still be something to write.
                            continue;
                        }
                        wake();
                        Ok(())
                    }
                    Errand::Write(key, sheets) => file::write(&folder, key, &sheets),
                    Errand::Put(path, bytes) => file::put(&path, &bytes),
                };
                if let Err(error) = result
                    && !std::mem::replace(&mut has_failed, true)
                {
                    eprintln!("the map that was seen could not be kept: {error}");
                }
            }
        };
        let thread = std::thread::Builder::new().name("explored map".into()).spawn(work)?;
        Ok(Self { errands: Some(errands), done, thread: Some(thread) })
    }

    fn try_send(&self, errand: Errand) -> Result<(), Errand> {
        let Some(errands) = &self.errands else { return Err(errand) };
        errands.try_send(errand).map_err(|error| match error {
            std::sync::mpsc::TrySendError::Full(errand) | std::sync::mpsc::TrySendError::Disconnected(errand) => errand,
        })
    }

    /// False when it has to be asked again.
    pub fn read(&self, key: Key) -> bool {
        self.try_send(Errand::Read(key)).is_ok()
    }

    /// False when it has to be asked again.
    pub fn write(&self, key: Key, sheets: &Sheets) -> bool {
        self.try_send(Errand::Write(key, Box::new(sheets.clone()))).is_ok()
    }

    /// The same, waiting for its turn if there is no room.
    pub fn write_all(&self, key: Key, sheets: Sheets) {
        if let Some(errands) = &self.errands {
            // Without the thread there is nobody to write it, and it was already told why.
            let _ = errands.send(Errand::Write(key, Box::new(sheets)));
        }
    }

    pub fn put(&self, path: PathBuf, bytes: Vec<u8>) {
        if let Some(errands) = &self.errands {
            let _ = errands.send(Errand::Put(path, bytes));
        }
    }

    pub fn take(&self) -> Option<(Key, Read)> {
        self.done.try_recv().ok()
    }
}

impl Drop for Keeper {
    /// Waits until everything is written.
    fn drop(&mut self) {
        self.errands = None;
        // What was read and nobody will use must not keep the thread waiting for room.
        while self.done.recv().is_ok() {}
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn read(folder: &Path, key: Key) -> Read {
    match file::read(folder, key) {
        Ok(Some(sheets)) => Read::Sheets(Box::new(sheets)),
        Ok(None) => Read::Nothing,
        Err(error) => {
            eprintln!("a part of the map that was seen could not be read: {error}");
            Read::Failed
        }
    }
}
