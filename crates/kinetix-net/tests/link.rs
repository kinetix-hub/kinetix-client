// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The connection against a server made for the tests, which also behaves badly.

#![allow(clippy::expect_used, clippy::indexing_slicing, clippy::panic, clippy::unwrap_used)]

mod fake;

use std::io::Write as _;
use std::net::{Shutdown, TcpListener};
use std::thread;
use std::time::{Duration, Instant};

use fake::{Server, entered, frame, link_to};
use kinetix_net::{Ended, Event, Link};
use kinetix_protocol::{PING, PING_BACK};

const PATIENCE: Duration = Duration::from_secs(5);

fn ended(link: &Link) -> Ended {
    loop {
        match link.wait(PATIENCE).expect("it never ended") {
            Event::Ended(ended) => return ended,
            Event::Entered(_) | Event::Messages(_) => {}
        }
    }
}

#[test]
fn a_whole_session() {
    let (listener, link) = link_to();
    let server = thread::spawn(move || {
        let mut server = Server::accept(&listener);
        assert_eq!(
            (server.world.as_str(), server.session.as_str(), server.character.as_str()),
            ("Test", "secret", "Olá")
        );
        server.send(&[&entered()[..], &[0x1A, 0]].concat());
        server.send(&[PING]);
        assert_eq!(server.receive(), [PING_BACK]);
        server.send(&[1, 2, 3]);
        assert_eq!(server.receive(), [0x14]);
        server.send(&[0x18, 0]);
    });
    let Some(Event::Entered(greeting)) = link.wait(PATIENCE) else { panic!("not in") };
    assert_eq!(greeting.player, 9);
    let mut messages = Vec::new();
    for _ in 0..2 {
        let Some(Event::Messages(bytes)) = link.wait(PATIENCE) else { panic!("no message") };
        messages.push(bytes);
    }
    assert!(messages[0][0] == 0x17 && messages[0].ends_with(&[0x1A, 0]));
    assert_eq!(messages[1], [1, 2, 3]);
    assert!(link.send(vec![0x14]));
    assert!(matches!(link.wait(PATIENCE), Some(Event::Messages(bytes)) if bytes == [0x18, 0]));
    assert!(matches!(ended(&link), Ended::Closed));
    server.join().unwrap();
}

#[test]
fn a_refusal_brings_the_reason() {
    for (code, last) in [(0x14, 0), (0x16, 20)] {
        let (listener, link) = link_to();
        let server = thread::spawn(move || Server::accept(&listener).send(&[code, 2, 0, b'N', b'o', last]));
        match ended(&link) {
            Ended::Refused(text) => assert_eq!((code, text.as_str()), (0x14, "No")),
            Ended::Wait { text, seconds } => assert_eq!((code, text.as_str(), seconds), (0x16, "No", 20)),
            other => panic!("{other}"),
        }
        server.join().unwrap();
    }
}

#[test]
fn nobody_there() {
    let (listener, link) = link_to();
    drop(listener);
    assert!(matches!(ended(&link), Ended::Network(_) | Ended::Closed));
}

/// A server that is not one of ours, or that stops in the middle of anything.
#[test]
fn strange_servers_only_end_the_session() {
    let challenge = frame(&[0x1F, 1, 2, 3, 4, 5]);
    let mut starts: Vec<Vec<u8>> = (0..challenge.len()).map(|size| challenge[..size].to_vec()).collect();
    starts.extend([b"HTTP/1.1 400 Bad Request\r\n\r\n".to_vec(), vec![0; 64], vec![0xFF; 700_000], frame(&[7, 7])]);
    for start in starts {
        let (listener, link) = link_to();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            // The client may hang up before it takes everything.
            let _ = stream.write_all(&start);
            let _ = stream.shutdown(Shutdown::Write);
            thread::sleep(Duration::from_millis(20));
        });
        assert!(!matches!(ended(&link), Ended::Stopped | Ended::Silent));
        server.join().unwrap();
    }
}

#[test]
fn a_repeated_message_ends_the_session() {
    let (listener, link) = link_to();
    let server = thread::spawn(move || {
        let mut server = Server::accept(&listener);
        server.send(&entered());
        let bytes = server.sending.seal(&[1]).unwrap();
        server.stream.write_all(&[&bytes[..], &bytes].concat()).unwrap();
        // Keeps the connection until the client leaves it.
        server.wait_for_the_end();
    });
    assert!(matches!(ended(&link), Ended::Message(_)));
    server.join().unwrap();
}

/// While the game does not listen the queue stays at its limit, and nothing is lost.
#[test]
fn a_busy_game_loses_nothing() {
    const COUNT: u32 = 20_000;
    let (listener, link) = link_to();
    let server = thread::spawn(move || {
        let mut server = Server::accept(&listener);
        server.send(&entered());
        for number in 0..COUNT {
            server.send(&number.to_le_bytes());
        }
    });
    thread::sleep(Duration::from_millis(300));
    assert!(matches!(link.wait(PATIENCE), Some(Event::Entered(_))));
    assert!(matches!(link.wait(PATIENCE), Some(Event::Messages(bytes)) if bytes == entered()));
    let mut expected = 0u32;
    while expected < COUNT {
        match link.wait(PATIENCE).expect("stuck") {
            Event::Messages(bytes) => {
                assert_eq!(bytes, expected.to_le_bytes());
                expected += 1;
            }
            other => panic!("{other:?} after {expected}"),
        }
    }
    server.join().unwrap();
}

#[test]
fn letting_go_closes_the_connection_soon() {
    // One that is quiet, and one that waits for a game that does not listen.
    for messages in [0, 3_000u32] {
        let (listener, link) = link_to();
        let server = thread::spawn(move || {
            let mut server = Server::accept(&listener);
            server.send(&entered());
            for _ in 0..messages {
                server.send(&[1; 9]);
            }
            server.wait_for_the_end();
            Instant::now()
        });
        assert!(matches!(link.wait(PATIENCE), Some(Event::Entered(_))));
        thread::sleep(Duration::from_millis(200));
        let left = Instant::now();
        drop(link);
        assert!(server.join().unwrap() - left < Duration::from_secs(1));
    }
}

#[test]
fn a_wrong_address_is_said_to_be_so() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let link = fake::open("not an address", listener.local_addr().unwrap().port());
    assert!(matches!(ended(&link), Ended::NoAddress));
}
