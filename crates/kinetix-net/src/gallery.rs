// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The addons that who makes the client read and put in a list. The list is signed, and says what each file has to be.

use std::collections::BTreeMap;
use std::io;
use std::sync::mpsc::{Receiver, sync_channel};
use std::thread;

use serde::Deserialize;
use sha2::{Digest as _, Sha256};

use crate::update::{Announced, UpdateError, UpdateKey, bytes, fetch, signed};

const MOST_TOLD: u64 = 512 * 1024;
/// The rest of a longer list is left out.
const MOST_OFFERS: usize = 200;
/// Packed. An addon has texts and small pictures.
const LARGEST: u64 = 4 * 1024 * 1024;

/// An addon of the list.
#[derive(Debug, Clone, Deserialize)]
pub struct Offer {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    /// What it does, by language.
    #[serde(default)]
    pub about: BTreeMap<String, String>,
    /// What it asks for, by the names of `addon.toml`.
    #[serde(default)]
    pub permissions: Vec<String>,
    pub api: i64,
    /// Where its code can be read.
    #[serde(default)]
    pub page: String,
    file: Announced,
}

impl Offer {
    pub fn size(&self) -> u64 {
        self.file.size
    }
}

#[derive(Deserialize)]
struct Told {
    addons: Vec<Offer>,
}

/// The list, when it comes. Dropping it forgets the answer.
pub struct Gallery {
    answer: Receiver<Result<Vec<Offer>, UpdateError>>,
}

impl Gallery {
    /// Returns at once. The signature is in the same address with `.sig`.
    pub fn start(address: String, key: UpdateKey, wake: impl Fn() + Send + 'static) -> io::Result<Self> {
        ask(move || read(&signed(&address, &key, MOST_TOLD)?), wake).map(|answer| Self { answer })
    }

    /// Only once.
    pub fn next(&self) -> Option<Result<Vec<Offer>, UpdateError>> {
        self.answer.try_recv().ok()
    }
}

/// The packed files of an addon, when they come.
pub struct Brought {
    answer: Receiver<Result<Vec<u8>, UpdateError>>,
}

impl Brought {
    /// Returns at once.
    pub fn start(offer: &Offer, wake: impl Fn() + Send + 'static) -> io::Result<Self> {
        let file = offer.file.clone();
        ask(move || bring(&file), wake).map(|answer| Self { answer })
    }

    /// Only once, and only when it is what the list says.
    pub fn next(&self) -> Option<Result<Vec<u8>, UpdateError>> {
        self.answer.try_recv().ok()
    }
}

type Answer<T> = Receiver<Result<T, UpdateError>>;

fn ask<T: Send + 'static>(
    question: impl FnOnce() -> Result<T, UpdateError> + Send + 'static,
    wake: impl Fn() + Send + 'static,
) -> io::Result<Answer<T>> {
    let (send, answer) = sync_channel(1);
    thread::Builder::new().name("gallery".into()).spawn(move || {
        // It only fails when nobody waits anymore.
        if send.send(question()).is_ok() {
            wake();
        }
    })?;
    Ok(answer)
}

fn read(told: &[u8]) -> Result<Vec<Offer>, UpdateError> {
    let mut told: Told = serde_json::from_slice(told).map_err(|_| UpdateError::BadAnswer)?;
    told.addons.truncate(MOST_OFFERS);
    Ok(told.addons)
}

fn bring(file: &Announced) -> Result<Vec<u8>, UpdateError> {
    let expected: [u8; 32] = bytes(&file.sha256).ok_or(UpdateError::BadAnswer)?;
    if file.size > LARGEST {
        return Err(UpdateError::BadAnswer);
    }
    // One more byte than it has shows a file that is too long.
    let packed = fetch(&file.address, file.size + 1)?;
    let is_right = packed.len() as u64 == file.size && Sha256::digest(&packed).as_slice() == expected;
    if is_right { Ok(packed) } else { Err(UpdateError::WrongFile) }
}

#[cfg(test)]
mod tests;
