// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::io::{BufRead as _, BufReader};
use std::net::TcpListener;
use std::time::Instant;

use ed25519_dalek::{Signer as _, SigningKey};

use super::*;

const PROGRAM: &[u8] = b"a new client";

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn told(version: &str, address: &str, program: &[u8]) -> String {
    let print = hex(&Sha256::digest(program));
    let installer = serde_json::json!({ "address": address, "size": program.len(), "sha256": print });
    serde_json::json!({ "version": version, "installers": { "windows-x64": installer, "linux-x64": installer } })
        .to_string()
}

/// A site with the last version: what tells about it, its signature and the installer.
fn site(version: &str, key: &SigningKey, changes: impl Fn(&str) -> String, program: &'static [u8]) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let news = told(version, &format!("{address}/moved"), PROGRAM);
    let signature = hex(&key.sign(news.as_bytes()).to_bytes());
    let news = changes(&news);
    thread::spawn(move || {
        for player in listener.incoming() {
            let mut player = player.unwrap();
            let mut lines = BufReader::new(player.try_clone().unwrap()).lines().map(Result::unwrap);
            let asked = lines.next().unwrap();
            lines.find(String::is_empty);
            let (status, body) = match asked.split(' ').nth(1).unwrap() {
                "/update.json" => ("200 OK", news.as_bytes()),
                "/update.json.sig" => ("200 OK", signature.as_bytes()),
                // GitHub keeps the files in another place.
                "/moved" => ("302 Found\r\nLocation: /program", &b""[..]),
                "/program" => ("200 OK", program),
                _ => ("404 Not Found", &b""[..]),
            };
            let head = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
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

fn search(address: &str, key: &SigningKey) -> Result<Option<Update>, UpdateError> {
    let key = UpdateKey::from_hex(&hex(key.verifying_key().as_bytes())).unwrap();
    let search = Search::start(format!("{address}/update.json"), key, "0.9.10", || {}).unwrap();
    wait(|| search.next())
}

fn download(update: &Update, name: &str) -> (PathBuf, Result<PathBuf, UpdateError>) {
    let folder = std::env::temp_dir().join(format!("kinetix-update-{name}-{}", std::process::id()));
    let download = Download::start(update, folder.clone(), || {}).unwrap();
    let brought = wait(|| download.next());
    (folder, brought)
}

#[test]
fn a_newer_version_is_found_and_brought() {
    let key = SigningKey::from_bytes(&[7; 32]);
    let update = search(&site("0.10.0", &key, str::to_owned, PROGRAM), &key).unwrap().unwrap();
    assert_eq!((update.version.as_str(), update.size()), ("0.10.0", Some(12)));
    let (folder, brought) = download(&update, "right");
    let file = brought.unwrap();
    assert_eq!(
        (file.file_name().unwrap().to_str(), fs::read(&file).unwrap().as_slice()),
        (Some("Kinetix-0.10.0-setup.exe"), PROGRAM)
    );
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn the_same_version_or_an_older_one_is_not_an_update() {
    let key = SigningKey::from_bytes(&[7; 32]);
    for version in ["0.9.10", "0.9.9", "0.1.0"] {
        assert!(search(&site(version, &key, str::to_owned, PROGRAM), &key).unwrap().is_none(), "{version}");
    }
}

#[test]
fn what_somebody_else_signed_or_changed_is_refused() {
    let (key, other) = (SigningKey::from_bytes(&[7; 32]), SigningKey::from_bytes(&[8; 32]));
    let signed_by_other = search(&site("0.10.0", &other, str::to_owned, PROGRAM), &key);
    assert!(matches!(signed_by_other, Err(UpdateError::BadSignature)));
    let changed = search(&site("0.10.0", &key, |news| news.replace("0.10.0", "0.11.0"), PROGRAM), &key);
    assert!(matches!(changed, Err(UpdateError::BadSignature)));
}

#[test]
fn a_program_that_is_not_the_announced_one_does_not_stay() {
    let key = SigningKey::from_bytes(&[7; 32]);
    for (name, program) in [("other", &b"a bad client"[..]), ("long", b"a new client and more"), ("short", b"a new")] {
        let update = search(&site("0.10.0", &key, str::to_owned, program), &key).unwrap().unwrap();
        let (folder, brought) = download(&update, name);
        assert!(matches!(brought, Err(UpdateError::WrongFile)), "{name}");
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 0, "{name}");
        fs::remove_dir_all(folder).unwrap();
    }
}

#[test]
fn a_version_is_three_numbers() {
    assert!(number("1.2.3") < number("1.10.0"));
    assert!(["", "1.2", "1.2.3.4", "1.2.x", "../1.2.3", "-1.2.3"].iter().all(|version| number(version).is_none()));
}

#[test]
fn a_key_has_only_digits() {
    assert!(["", "zz", &"g".repeat(64), &"é".repeat(32)].iter().all(|key| UpdateKey::from_hex(key).is_none()));
}
