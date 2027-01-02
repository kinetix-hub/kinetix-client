// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! A new version of the client. What tells about it is signed by who makes the client, so whoever has the place where it
//! is kept, or is on the way, still cannot put another program in the computer of the player.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read, Write as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, sync_channel};
use std::thread;
use std::time::Duration;

use ed25519_dalek::{Signature, VerifyingKey};
use serde::Deserialize;
use sha2::{Digest as _, Sha256};

use crate::account::{SiteError, check, following};

const ANSWERING: Duration = Duration::from_secs(20);
/// A slow connection still gets all of it.
const DOWNLOADING: Duration = Duration::from_secs(2 * 60 * 60);
const MOST_TOLD: u64 = 64 * 1024;
/// Far more than the client with every file of the game.
const LARGEST: u64 = 2 * 1024 * 1024 * 1024;
const PIECE: usize = 64 * 1024;
const SYSTEM: &str = if cfg!(windows) { "windows-x64" } else { "linux-x64" };

#[derive(Debug, thiserror::Error)]
pub enum UpdateError {
    #[error(transparent)]
    Site(#[from] SiteError),
    #[error("it was not signed by who makes the client")]
    BadSignature,
    #[error("what tells about it was not understood")]
    BadAnswer,
    #[error("the file is not the one that was announced")]
    WrongFile,
    #[error(transparent)]
    File(#[from] io::Error),
}

/// The public half of the key of who makes the client.
#[derive(Debug, Clone)]
pub struct UpdateKey(VerifyingKey);

impl UpdateKey {
    /// 64 digits, as `sign_update` writes them.
    pub fn from_hex(text: &str) -> Option<Self> {
        VerifyingKey::from_bytes(&bytes(text)?).ok().map(Self)
    }

    fn accepts(&self, told: &[u8], signature: &[u8]) -> bool {
        let signature = std::str::from_utf8(signature).ok().and_then(|text| bytes(text.trim()));
        signature.is_some_and(|signature| self.0.verify_strict(told, &Signature::from_bytes(&signature)).is_ok())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Announced {
    pub address: String,
    pub size: u64,
    pub sha256: String,
}

/// A version that is newer than this one.
#[derive(Debug, Clone, Deserialize)]
pub struct Update {
    pub version: String,
    /// The page where a person finds it.
    #[serde(default)]
    pub page: String,
    /// What is new, by language.
    #[serde(default)]
    pub notes: BTreeMap<String, String>,
    installers: BTreeMap<String, Announced>,
}

impl Update {
    fn read(told: &[u8]) -> Option<Self> {
        let update: Self = serde_json::from_slice(told).ok()?;
        number(&update.version).map(|_| update)
    }

    fn is_newer_than(&self, version: &str) -> bool {
        number(&self.version) > number(version)
    }

    fn installer(&self) -> Option<&Announced> {
        self.installers.get(SYSTEM)
    }

    /// Of its installer, when there is one for this system.
    pub fn size(&self) -> Option<u64> {
        self.installer().map(|installer| installer.size)
    }
}

/// Looks for a new version. Dropping it forgets the answer.
pub struct Search {
    answer: Receiver<Result<Option<Update>, UpdateError>>,
}

impl Search {
    /// Returns at once. `address` tells about the last version, and the same one with `.sig` has the signature.
    pub fn start(
        address: String,
        key: UpdateKey,
        version: &'static str,
        wake: impl Fn() + Send + 'static,
    ) -> io::Result<Self> {
        let (send, answer) = sync_channel(1);
        thread::Builder::new().name("update".into()).spawn(move || {
            let found = look(&address, &key).map(|update| Some(update).filter(|update| update.is_newer_than(version)));
            // It only fails when nobody waits anymore.
            if send.send(found).is_ok() {
                wake();
            }
        })?;
        Ok(Self { answer })
    }

    /// The newer version, or `None` when this is the last one. Only once.
    pub fn next(&self) -> Option<Result<Option<Update>, UpdateError>> {
        self.answer.try_recv().ok()
    }
}

/// Brings the installer. Dropping it stops.
pub struct Download {
    size: u64,
    come: Arc<AtomicU64>,
    answer: Receiver<Result<PathBuf, UpdateError>>,
}

impl Download {
    /// Returns at once. The file is put in `folder`, and only has its name when it is the one that was announced.
    pub fn start(update: &Update, folder: PathBuf, wake: impl Fn() + Send + 'static) -> Result<Self, UpdateError> {
        let installer = update.installer().ok_or(UpdateError::BadAnswer)?.clone();
        let (major, minor, patch) = number(&update.version).ok_or(UpdateError::BadAnswer)?;
        let file = folder.join(format!("Kinetix-{major}.{minor}.{patch}-setup.exe"));
        let (size, come) = (installer.size, Arc::new(AtomicU64::new(0)));
        let (send, answer) = sync_channel(1);
        let told = come.clone();
        thread::Builder::new().name("update".into()).spawn(move || {
            let brought = bring(&installer, &file, &told).map(|()| file);
            if send.send(brought).is_ok() {
                wake();
            }
        })?;
        Ok(Self { size, come, answer })
    }

    pub fn percent(&self) -> f64 {
        self.come.load(Ordering::Relaxed) as f64 * 100.0 / self.size.max(1) as f64
    }

    /// Where the installer is, once.
    pub fn next(&self) -> Option<Result<PathBuf, UpdateError>> {
        self.answer.try_recv().ok()
    }
}

fn look(address: &str, key: &UpdateKey) -> Result<Update, UpdateError> {
    Update::read(&signed(address, key, MOST_TOLD)?).ok_or(UpdateError::BadAnswer)
}

/// What is at an address, if its signature is beside it.
pub(crate) fn signed(address: &str, key: &UpdateKey, most: u64) -> Result<Vec<u8>, UpdateError> {
    let (told, signature) = (fetch(address, most)?, fetch(&format!("{address}.sig"), MOST_TOLD)?);
    // Nothing of it is read before.
    if key.accepts(&told, &signature) { Ok(told) } else { Err(UpdateError::BadSignature) }
}

fn get(address: &str, answering: Duration, most: u64) -> Result<impl Read, SiteError> {
    check(address)?;
    let answer = following(address, answering).get(address).call();
    let answer = answer.map_err(|error| SiteError::Unreachable(error.to_string()))?;
    if !answer.status().is_success() {
        return Err(SiteError::Status(answer.status().as_u16()));
    }
    Ok(answer.into_body().into_reader().take(most))
}

pub(crate) fn fetch(address: &str, most: u64) -> Result<Vec<u8>, SiteError> {
    let mut told = Vec::new();
    let read = get(address, ANSWERING, most)?.read_to_end(&mut told);
    read.map_err(|error| SiteError::Unreachable(error.to_string()))?;
    Ok(told)
}

fn bring(installer: &Announced, file: &Path, come: &Arc<AtomicU64>) -> Result<(), UpdateError> {
    let expected: [u8; 32] = bytes(&installer.sha256).ok_or(UpdateError::BadAnswer)?;
    if installer.size > LARGEST {
        return Err(UpdateError::BadAnswer);
    }
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    // One more byte than it has shows a file that is too long.
    let mut from = get(&installer.address, DOWNLOADING, installer.size + 1)?;
    let part = file.with_extension("part");
    let (mut to, mut print, mut piece) = (File::create(&part)?, Sha256::new(), vec![0; PIECE]);
    loop {
        let count = from.read(&mut piece)?;
        let read = piece.get(..count).unwrap_or_default();
        if read.is_empty() {
            break;
        }
        to.write_all(read)?;
        print.update(read);
        come.fetch_add(read.len() as u64, Ordering::Relaxed);
        if Arc::strong_count(come) == 1 {
            // The player gave up.
            drop(to);
            fs::remove_file(&part)?;
            return Err(UpdateError::WrongFile);
        }
    }
    to.sync_all()?;
    drop(to);
    if come.load(Ordering::Relaxed) != installer.size || print.finalize().as_slice() != expected {
        fs::remove_file(&part)?;
        return Err(UpdateError::WrongFile);
    }
    fs::rename(&part, file)?;
    Ok(())
}

/// A version is three numbers.
fn number(version: &str) -> Option<(u32, u32, u32)> {
    let mut parts = version.split('.').map(|part| part.parse().ok());
    let number = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(number)
}

pub(crate) fn bytes<const COUNT: usize>(hex: &str) -> Option<[u8; COUNT]> {
    if hex.len() != COUNT * 2 || !hex.is_ascii() {
        return None;
    }
    let mut bytes = [0; COUNT];
    for (at, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(hex.get(at * 2..at * 2 + 2)?, 16).ok()?;
    }
    Some(bytes)
}

#[cfg(test)]
mod tests;
