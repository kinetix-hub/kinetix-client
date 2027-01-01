// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Pictures that do not come with the client: the server of the game says at which address they are.

use std::io;
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::thread;
use std::time::Duration;

use crate::account::{SiteError, agent, check};

const ANSWERING: Duration = Duration::from_secs(10);
/// Far more than a picture of the store needs.
const MOST_BYTES: u64 = 512 * 1024;
/// That wait for the others. The ones that do not fit are asked for again.
const MOST_WAITING: usize = 32;
const LONGEST_NAME: usize = 120;
const PNG: [u8; 8] = *b"\x89PNG\r\n\x1a\n";

/// A picture that came, or `None` when there is none.
pub type Downloaded = (String, Option<Vec<u8>>);

/// The pictures come one by one, in a thread that ends with this.
pub struct Downloads {
    ask: SyncSender<String>,
    answer: Receiver<Downloaded>,
}

impl Downloads {
    /// Everything that is asked for is below this address.
    pub fn start(address: &str) -> Result<Self, SiteError> {
        check(address)?;
        let address = address.trim_end_matches('/').to_owned();
        let (ask, asked) = sync_channel::<String>(MOST_WAITING);
        let (send, answer) = sync_channel(MOST_WAITING);
        let started: io::Result<_> = thread::Builder::new().name("pictures".into()).spawn(move || {
            let agent = agent(ANSWERING);
            for name in asked {
                let picture = path_of(&name).and_then(|path| download(&agent, &format!("{address}/{path}")));
                if send.send((name, picture)).is_err() {
                    break;
                }
            }
        });
        started.map_err(|error| SiteError::Unreachable(error.to_string()))?;
        Ok(Self { ask, answer })
    }

    /// False when too many others wait.
    pub fn ask(&self, name: &str) -> bool {
        self.ask.try_send(name.to_owned()).is_ok()
    }

    pub fn take(&self) -> Option<Downloaded> {
        self.answer.try_recv().ok()
    }
}

/// How a name is written in an address. The name comes from the server, so it cannot leave the folder of the pictures.
fn path_of(name: &str) -> Option<String> {
    let is_plain = |letter: char| letter.is_ascii_alphanumeric() || " -_.'()/".contains(letter);
    let is_part = |part: &str| !part.is_empty() && !part.starts_with('.');
    let is_right = name.len() <= LONGEST_NAME
        && name.chars().all(is_plain)
        && name.split('/').all(is_part)
        && name.to_ascii_lowercase().ends_with(".png");
    is_right.then(|| name.replace(' ', "%20"))
}

fn download(agent: &ureq::Agent, address: &str) -> Option<Vec<u8>> {
    let mut answer = agent.get(address).header("Accept", "image/png").call().ok()?;
    if !answer.status().is_success() {
        return None;
    }
    let picture = answer.body_mut().with_config().limit(MOST_BYTES).read_to_vec().ok()?;
    picture.starts_with(&PNG).then_some(picture)
}

#[cfg(test)]
mod tests {
    use std::io::{Read as _, Write as _};
    use std::net::TcpListener;
    use std::time::Instant;

    use super::*;

    #[test]
    fn a_name_does_not_leave_its_folder() {
        assert_eq!(path_of("64/Minotaur Backpack.png").as_deref(), Some("64/Minotaur%20Backpack.png"));
        assert_eq!(path_of("home/a_b-c.PNG").as_deref(), Some("home/a_b-c.PNG"));
        let long = format!("{}.png", "a".repeat(LONGEST_NAME));
        for name in ["", "a.gif", "../a.png", "a/../b.png", "//b.png", "/a.png", "a?b.png", "a%2e.png", "ã.png", &long]
        {
            assert_eq!(path_of(name), None, "{name}");
        }
    }

    #[test]
    fn only_a_protected_address_is_taken() {
        assert!(matches!(Downloads::start("http://example.com/a"), Err(SiteError::Unprotected)));
        assert!(matches!(Downloads::start("file:///c:/a"), Err(SiteError::BadAddress)));
        assert!(matches!(Downloads::start(""), Err(SiteError::BadAddress)));
    }

    #[test]
    fn what_is_not_a_picture_is_not_kept() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://127.0.0.1:{}/store/", listener.local_addr().unwrap().port());
        let server = thread::spawn(move || {
            let mut asked = Vec::new();
            for (status, body) in [("200 OK", &PNG[..]), ("200 OK", b"<html>"), ("404 Not Found", &PNG)] {
                let (mut stream, _) = listener.accept().unwrap();
                let mut question = [0; 2048];
                let size = stream.read(&mut question).unwrap();
                asked.push(String::from_utf8_lossy(&question[..size]).lines().next().unwrap().to_owned());
                let size = body.len();
                write!(stream, "HTTP/1.1 {status}\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n").unwrap();
                stream.write_all(body).unwrap();
            }
            asked
        });
        let downloads = Downloads::start(&address).unwrap();
        for name in ["64/a b.png", "64/b.png", "64/c.png", "../d.png"] {
            assert!(downloads.ask(name));
        }
        let (start, mut came) = (Instant::now(), Vec::new());
        while came.len() < 4 && start.elapsed() < Duration::from_secs(20) {
            came.extend(downloads.take());
            thread::sleep(Duration::from_millis(5));
        }
        let none = |name: &str| (name.to_owned(), None);
        let first = ("64/a b.png".to_owned(), Some(PNG.to_vec()));
        assert_eq!(came, [first, none("64/b.png"), none("64/c.png"), none("../d.png")]);
        assert_eq!(server.join().unwrap()[0], "GET /store/64/a%20b.png HTTP/1.1");
    }
}
