// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The report of a client that ended by itself. It is shown the next time that it opens, and only goes to the site if
//! the player sends it.

use std::path::Path;
use std::time::Duration;

use anyhow::{Context as _, Result};
use arboard::Clipboard;
use kinetix_net::ReportSent;
use kinetix_ui::Value;

use crate::account;
use crate::settings::Kept;
use crate::stage::Stage;

const WINDOW: &str = "crash-report";
const FILE: &str = "crash.toml";
const ASKED: &str = "crash-choice.asked";
const COMMENT: &str = "crash-choice.comment";
/// What the field of the window takes.
const LONGEST_COMMENT: usize = 1_000;
/// Shorter names are in too many words.
const SHORTEST_NAME: usize = 3;

pub struct Report {
    /// What is needed to understand it: which client, which system and how it ended.
    about: String,
    /// The last things that the client wrote.
    log: String,
}

impl Report {
    pub fn new(how: &str, after: Duration, log: String) -> Self {
        let when = jiff::Zoned::now().strftime("%Y-%m-%d %H:%M");
        let (version, system, kind) = (env!("CARGO_PKG_VERSION"), std::env::consts::OS, std::env::consts::ARCH);
        let about = format!("Kinetix {version}\n{system} {kind}\n{when}, after {} s\n{how}", after.as_secs());
        Self { about, log }
    }

    /// Until the client opens again.
    pub fn keep(&self, kept: &Kept) -> Result<()> {
        let table = [("about", &self.about), ("log", &self.log)];
        let table = table.into_iter().map(|(name, text)| (name.to_owned(), text.as_str().into())).collect();
        kept.beside(Path::new(FILE)).context("no folder")?.write(&table)
    }

    /// The one that waits, once.
    fn take(kept: &Kept) -> Option<Self> {
        let file = kept.beside(Path::new(FILE))?;
        let mut table = file.all()?;
        if let Err(error) = file.forget() {
            eprintln!("the report could not be taken away: {error:#}");
        }
        let mut text = |name| table.remove(name).and_then(|text| Some(text.as_str()?.to_owned()));
        Some(Self { about: text("about")?, log: text("log")? })
    }
}

/// What says who the player is, and is not needed to find a mistake.
pub fn names(kept: &Kept) -> Vec<String> {
    let home = std::env::var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).ok();
    let user = home.as_deref().and_then(|home| Path::new(home).file_name()?.to_str().map(str::to_owned));
    home.into_iter().chain(kept.email()).chain(user).filter(|name| name.chars().count() >= SHORTEST_NAME).collect()
}

/// The names are given from the longest to the shortest.
pub fn without_names(text: &str, names: &[String]) -> String {
    names.iter().fold(text.to_owned(), |text, name| {
        // In a path, both bars are the same, and some errors write each one twice.
        let (bars, twice) = (name.replace('\\', "/"), name.replace('\\', "\\\\"));
        text.replace(&twice, "***").replace(name, "***").replace(&bars, "***")
    })
}

#[derive(Default)]
pub struct CrashReport {
    report: Option<Report>,
    /// Where the site receives it, if it does.
    address: Option<String>,
    sending: Option<ReportSent>,
}

impl CrashReport {
    /// Shows the report of the last time, if it ended badly.
    pub fn open(kept: &Kept, address: Option<&str>, stage: &mut Stage) -> Self {
        for path in [ASKED, COMMENT] {
            stage.change(path, "".into());
        }
        let Some(report) = Report::take(kept) else { return Self::default() };
        stage.change("crash.about", report.about.as_str().into());
        stage.change("crash.log", report.log.as_str().into());
        stage.change("crash.can-send", Value::Bool(address.is_some()));
        stage.open_window(WINDOW);
        Self { report: Some(report), address: address.map(str::to_owned), sending: None }
    }

    pub fn update(&mut self, stage: &mut Stage, wake: impl Fn() + Send + 'static) {
        if let Some(sent) = self.sending.as_ref().and_then(ReportSent::next) {
            self.sending = None;
            match sent {
                Ok(()) => account::tell(stage, "report-sent"),
                Err(error) => {
                    eprintln!("the report was not sent: {error}");
                    account::fail(stage, "report-not-sent");
                }
            }
        }
        let Some(report) = &self.report else { return };
        let asked = stage.text(ASKED);
        if asked.is_empty() {
            return;
        }
        stage.change(ASKED, "".into());
        let comment: String = stage.text(COMMENT).trim().chars().take(LONGEST_COMMENT).collect();
        match (asked.as_str(), &self.address) {
            ("copy", _) => {
                let text = format!("{}\n\n{comment}\n\n{}", report.about, report.log);
                if let Err(error) = Clipboard::new().and_then(|mut clipboard| clipboard.set_text(text)) {
                    eprintln!("the report was not copied: {error}");
                }
            }
            ("send", Some(address)) => {
                let question = serde_json::json!({
                    "type": "crashreport", "about": report.about, "comment": comment, "log": report.log,
                });
                match ReportSent::start(address.clone(), question, wake) {
                    Ok(sending) => self.sending = Some(sending),
                    Err(error) => eprintln!("the report was not sent: {error}"),
                }
                self.report = None;
                stage.close(WINDOW);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
