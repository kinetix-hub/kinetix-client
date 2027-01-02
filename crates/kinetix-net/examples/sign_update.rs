// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! For who makes the client: signs what tells about a new version.
//!
//! `new <file>` makes a key, which must never be published nor lost: with it anyone can send a program to the players,
//! and without it nobody can. `sign <key> <file>` writes the signature beside the file.

use std::fs::{self, OpenOptions};
use std::io::Write as _;

use ed25519_dalek::{Signer as _, SigningKey};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let given: Vec<String> = std::env::args().skip(1).collect();
    match given.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["new", file] => {
            let mut secret = [0; 32];
            getrandom::fill(&mut secret).map_err(|error| error.to_string())?;
            // One that is already there is never lost.
            OpenOptions::new().write(true).create_new(true).open(file)?.write_all(hex(&secret).as_bytes())?;
            println!("the key for the [update] of client.toml:");
            println!("{}", hex(SigningKey::from_bytes(&secret).verifying_key().as_bytes()));
        }
        ["sign", key, file] => {
            let key = key_of(fs::read_to_string(key)?.trim()).ok_or("this is not a key")?;
            fs::write(format!("{file}.sig"), hex(&key.sign(&fs::read(file)?).to_bytes()))?;
            println!("{}", hex(key.verifying_key().as_bytes()));
        }
        _ => return Err("use: new <file of the key>, or sign <file of the key> <file>".into()),
    }
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn key_of(text: &str) -> Option<SigningKey> {
    let mut secret = [0; 32];
    if text.len() != 64 || !text.is_ascii() {
        return None;
    }
    for (at, byte) in secret.iter_mut().enumerate() {
        *byte = u8::from_str_radix(text.get(at * 2..at * 2 + 2)?, 16).ok()?;
    }
    Some(SigningKey::from_bytes(&secret))
}
