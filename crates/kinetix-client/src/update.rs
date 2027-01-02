// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! A new version of the client: who plays is told when it opens, and chooses when it is put in the place of this one.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result};
use kinetix_net::{Download, Search, Update, UpdateKey};
use kinetix_ui::Value;

use crate::account;
use crate::settings::Kept;
use crate::stage::Stage;

const WINDOW: &str = "update";
const ASKED: &str = "update-choice.asked";
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Where the installers are kept until the next time.
const FOLDER: &str = "updates";
/// How often the bar moves while it comes.
const TICK: Duration = Duration::from_millis(250);
const MEGABYTE: f64 = 1024.0 * 1024.0;

/// Where the client is told about new versions.
#[derive(Debug, Clone)]
pub struct Channel {
    pub address: String,
    pub key: UpdateKey,
}

#[derive(Default)]
pub struct NewVersion {
    /// Where the installers go.
    folder: Option<PathBuf>,
    /// What the installer put there can be changed by it. A folder that somebody copied cannot.
    place: Option<PathBuf>,
    search: Option<Search>,
    found: Option<Update>,
    is_shown: bool,
    download: Option<Download>,
    is_installing: bool,
}

impl NewVersion {
    /// Begins to look for it. The answer is shown by `update`.
    pub fn open(channel: Option<&Channel>, kept: &Kept, wake: impl Fn() + Send + 'static) -> Self {
        let folder = kept.folder().map(|folder| folder.join(FOLDER));
        forget_installers(folder.as_deref());
        let search = channel.and_then(|channel| {
            Search::start(channel.address.clone(), channel.key.clone(), VERSION, wake)
                .inspect_err(|error| eprintln!("no new version was looked for: {error}"))
                .ok()
        });
        Self { folder, place: installed(), search, ..Self::default() }
    }

    /// `is_free` is whether the player is not in the middle of something else.
    pub fn update(&mut self, is_free: bool, stage: &mut Stage, wake: impl Fn() + Send + 'static) {
        if let Some(answer) = self.search.as_ref().and_then(Search::next) {
            self.search = None;
            match answer {
                Ok(found) => self.found = found,
                // The client works without it, and there is nothing that the player could do.
                Err(error) => eprintln!("no new version was found: {error}"),
            }
        }
        let Some(found) = &self.found else { return };
        if !self.is_shown {
            if is_free {
                self.is_shown = true;
                show(found, self.can_install(found), stage);
            }
            return;
        }
        if !stage.interface.is_open(WINDOW) {
            // The player does not want it now.
            (self.found, self.download) = (None, None);
            return;
        }
        if let Some(download) = &self.download {
            stage.change("update.percent", Value::Number(download.percent().round()));
            if let Some(brought) = download.next() {
                self.download = None;
                let started = brought.map_err(Into::into).and_then(|file| self.install(&file, stage));
                self.is_installing = started.is_ok();
                if let Err(error) = started {
                    eprintln!("the new version was not installed: {error:#}");
                    stage.close(WINDOW);
                    account::fail(stage, "not-updated");
                }
            }
        }
        let asked = stage.text(ASKED);
        if asked.is_empty() {
            return;
        }
        stage.change(ASKED, "".into());
        match asked.as_str() {
            "install" if self.download.is_none() && self.can_install(found) => {
                let Some(folder) = self.folder.clone() else { return };
                match Download::start(found, folder, wake) {
                    Ok(download) => self.download = Some(download),
                    Err(error) => eprintln!("the new version was not brought: {error}"),
                }
                stage.change("update.is-coming", Value::Bool(self.download.is_some()));
            }
            "page" if is_page(&found.page) => {
                if let Err(error) = open::that_detached(&found.page) {
                    eprintln!("the browser did not open: {error}");
                }
                stage.close(WINDOW);
            }
            _ => {}
        }
    }

    /// The client has to end, so that its files can be changed.
    pub fn is_installing(&self) -> bool {
        self.is_installing
    }

    pub fn wake_at(&self) -> Option<Instant> {
        self.download.as_ref().map(|_| Instant::now() + TICK)
    }

    fn can_install(&self, found: &Update) -> bool {
        self.place.is_some() && self.folder.is_some() && found.size().is_some()
    }

    /// It shows its own window, and opens the client again at the end.
    fn install(&self, installer: &Path, stage: &Stage) -> Result<()> {
        let mut place = std::ffi::OsString::from("/DIR=");
        place.push(self.place.as_ref().context("nobody installed this client")?);
        let language = if stage.text("options.language") == "pt" { "pt" } else { "en" };
        Command::new(installer)
            .args(["/SILENT", "/NORESTART", "/OPEN=1", &format!("/LANG={language}")])
            .arg(place)
            .spawn()
            .context("the installer did not open")?;
        Ok(())
    }
}

fn show(found: &Update, can_install: bool, stage: &mut Stage) {
    let language = stage.text("options.language");
    let notes = found.notes.get(&language).or_else(|| found.notes.get("en")).map_or("", String::as_str);
    let size = found.size().map_or(0.0, |size| (size as f64 / MEGABYTE).ceil());
    for (path, value) in [
        ("update.version", found.version.as_str().into()),
        ("update.own", VERSION.into()),
        ("update.notes", notes.trim().into()),
        ("update.size", Value::Number(size)),
        ("update.can-install", Value::Bool(can_install)),
        ("update.has-page", Value::Bool(!can_install && is_page(&found.page))),
        ("update.is-coming", Value::Bool(false)),
        ("update.percent", Value::Number(0.0)),
        (ASKED, "".into()),
    ] {
        stage.change(path, value);
    }
    stage.open_window(WINDOW);
}

/// Anything else could start a program instead of the browser.
fn is_page(address: &str) -> bool {
    address.starts_with("https://")
}

/// Where this client is, if the installer put it there.
fn installed() -> Option<PathBuf> {
    let place = std::env::current_exe().ok()?.parent()?.to_owned();
    (cfg!(all(windows, feature = "packaged")) && place.join("unins000.exe").is_file()).then_some(place)
}

/// The ones of the last time. One that is still open is taken away the next time.
fn forget_installers(folder: Option<&Path>) {
    for file in folder.and_then(|folder| std::fs::read_dir(folder).ok()).into_iter().flatten().flatten() {
        if file.path().extension().is_some_and(|end| end == "exe" || end == "part") {
            let _ = std::fs::remove_file(file.path());
        }
    }
}

#[cfg(test)]
mod tests;
