// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::io::{BufRead as _, BufReader, Write as _};
use std::net::TcpListener;
use std::time::{Duration, Instant};

use ed25519_dalek::{Signer as _, SigningKey};

use super::*;

const PACKED: &[u8] = b"the files of an addon";

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// A site with a list of one addon, whose file is `sent`.
fn site(key: &SigningKey, sent: &'static [u8]) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let list = serde_json::json!({ "addons": [{
        "id": "mine", "name": "Mine", "version": "1", "author": "Ana", "api": 1, "permissions": ["act.chat"],
        "file": { "address": format!("{address}/mine.zip"), "size": PACKED.len(), "sha256": hex(&Sha256::digest(PACKED)) },
    }] })
    .to_string();
    let signature = hex(&key.sign(list.as_bytes()).to_bytes());
    thread::spawn(move || {
        for player in listener.incoming() {
            let mut player = player.unwrap();
            let mut lines = BufReader::new(player.try_clone().unwrap()).lines().map(Result::unwrap);
            let asked = lines.next().unwrap();
            lines.find(String::is_empty);
            let body = match asked.split(' ').nth(1).unwrap() {
                "/addons.json" => list.as_bytes(),
                "/addons.json.sig" => signature.as_bytes(),
                _ => sent,
            };
            let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            // Who found a mistake does not wait for the end.
            let _ = player.write_all(head.as_bytes()).and_then(|()| player.write_all(body));
        }
    });
    address
}

fn wait<T>(next: impl Fn() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(answer) = next() {
            return answer;
        }
        assert!(start.elapsed() < Duration::from_secs(10));
        thread::sleep(Duration::from_millis(5));
    }
}

fn list(address: &str, key: &SigningKey) -> Result<Vec<Offer>, UpdateError> {
    let key = UpdateKey::from_hex(&hex(key.verifying_key().as_bytes())).unwrap();
    let gallery = Gallery::start(format!("{address}/addons.json"), key, || {}).unwrap();
    wait(|| gallery.next())
}

#[test]
fn an_addon_comes_only_if_it_is_the_one_of_the_list() {
    let key = SigningKey::from_bytes(&[7; 32]);
    for (sent, is_right) in [(PACKED, true), (b"the files of an enemy", false), (b"the", false)] {
        let offers = list(&site(&key, sent), &key).unwrap();
        let brought = Brought::start(&offers[0], || {}).unwrap();
        assert_eq!(wait(|| brought.next()).is_ok_and(|packed| packed == PACKED), is_right);
    }
}

#[test]
fn a_list_that_somebody_else_signed_is_refused() {
    let address = site(&SigningKey::from_bytes(&[8; 32]), PACKED);
    assert!(matches!(list(&address, &SigningKey::from_bytes(&[7; 32])), Err(UpdateError::BadSignature)));
}

#[test]
fn what_tells_about_the_client_is_not_a_list_of_addons() {
    assert!(matches!(read(br#"{ "version": "1.0.0", "installers": {} }"#), Err(UpdateError::BadAnswer)));
}
