// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Tells the site how the client ended, when the player wants to.

use std::io;
use std::sync::mpsc::{Receiver, sync_channel};
use std::thread;
use std::time::Duration;

use crate::account::{SiteError, agent, check, post};

const ANSWERING: Duration = Duration::from_secs(20);

pub struct ReportSent {
    answer: Receiver<Result<(), SiteError>>,
}

impl ReportSent {
    /// Returns at once. `wake` is called, from another thread, when it was received or not.
    pub fn start(address: String, report: serde_json::Value, wake: impl Fn() + Send + 'static) -> io::Result<Self> {
        let (send, answer) = sync_channel(1);
        thread::Builder::new().name("report".into()).spawn(move || {
            let sent = check(&address).and_then(|()| post(&agent(ANSWERING), &address, &report)).map(drop);
            // It only fails when the client is already closing.
            if send.send(sent).is_ok() {
                wake();
            }
        })?;
        Ok(Self { answer })
    }

    /// Whether it was received, once.
    pub fn next(&self) -> Option<Result<(), SiteError>> {
        self.answer.try_recv().ok()
    }
}
