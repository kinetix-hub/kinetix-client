// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::io::{ErrorKind, Read};
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use kinetix_protocol::body_size;

use crate::link::Ended;

/// How often a quiet connection looks if it was told to stop.
pub(crate) const LOOK: Duration = Duration::from_millis(100);
/// The server asks for the client every few seconds, so a silence this long means that the network is gone.
const SILENCE: Duration = Duration::from_secs(30);

/// Reads whole messages.
pub(crate) struct Incoming<'a> {
    pub stream: &'a TcpStream,
    pub stop: &'a AtomicBool,
    pub body: Vec<u8>,
}

impl Incoming<'_> {
    /// The next message, still closed.
    pub fn next(&mut self) -> Result<&mut [u8], Ended> {
        let mut size = [0; 2];
        self.fill(&mut size)?;
        let mut body = std::mem::take(&mut self.body);
        body.resize(body_size(size), 0);
        self.fill(&mut body)?;
        self.body = body;
        Ok(&mut self.body)
    }

    fn fill(&self, mut space: &mut [u8]) -> Result<(), Ended> {
        let mut heard = Instant::now();
        while !space.is_empty() {
            if self.stop.load(Ordering::Relaxed) {
                return Err(Ended::Stopped);
            }
            let mut stream = self.stream;
            match stream.read(space) {
                Ok(0) => return Err(Ended::Closed),
                Ok(count) => {
                    space = space.get_mut(count..).unwrap_or_default();
                    heard = Instant::now();
                }
                Err(error) => match error.kind() {
                    ErrorKind::Interrupted => {}
                    ErrorKind::WouldBlock | ErrorKind::TimedOut if heard.elapsed() < SILENCE => {}
                    ErrorKind::WouldBlock | ErrorKind::TimedOut => return Err(Ended::Silent),
                    ErrorKind::ConnectionReset | ErrorKind::ConnectionAborted => return Err(Ended::Closed),
                    _ => return Err(error.into()),
                },
            }
        }
        Ok(())
    }
}
