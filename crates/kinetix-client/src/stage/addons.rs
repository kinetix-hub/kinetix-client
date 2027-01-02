// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Addons on the stage: their files join the ones of the client, and their scripts run apart from the others.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use anyhow::Result;
use kinetix_render::Images;
use kinetix_script::{Access, Grant, Limits, Script};
use kinetix_ui::{Value, overlap};

use super::menu::Menu;
use super::{Running, Stage, lines};
use crate::addons::{Addons, Problem};
use crate::settings::Kept;

/// After this many mistakes an addon is stopped, so that it does not bother who is playing.
const MOST_MISTAKES: u32 = 5;
const SCRIPT: &str = "main.luau";
const LIMITS: Limits = Limits { memory: 8 * 1024 * 1024, time: std::time::Duration::from_millis(20) };
const MOST_BYTES: u64 = 1024 * 1024;

impl Stage {
    /// Finds the addons and starts the ones that the player left on.
    pub fn open_addons(&mut self, kept: Option<Kept>) {
        self.addons = Addons::open(kept, self.root.join("addons"));
        self.use_addons();
    }

    pub fn addons(&self) -> &Addons {
        &self.addons
    }

    /// Lets the files of an addon change, with nothing of it running. It is off after that when it goes away.
    pub fn change_addon(&mut self, id: &str, goes_away: bool, change: impl FnOnce() -> Result<()>) -> Result<()> {
        self.stop_addon(id);
        let changed = change();
        if goes_away && changed.is_ok() {
            self.addons.turn(id, false);
        }
        self.addons.look();
        self.use_addons();
        changed
    }

    pub fn addon_folders(&self) -> &[PathBuf] {
        self.addons.folders()
    }

    /// Joins the files of the addons that are on to the ones of the client, and starts the scripts that are not running.
    pub(super) fn use_addons(&mut self) {
        // It could be showing what an addon asked for before its file changed.
        self.interface.close("addon-request");
        let mut library = self.base.clone();
        let mut images = Images::new(self.root.join("assets/images"));
        let mut added = Vec::new();
        let mut errors = Vec::new();
        for package in self.addons.wanted() {
            match library.with_addon(&package) {
                Ok(joined) => {
                    library = joined;
                    images.add_folder(&format!("addons/{}", package.id), package.folder.clone());
                    added.push(package);
                }
                Err(mistakes) => {
                    let mut mistakes = lines(&mistakes);
                    mistakes.dedup();
                    self.addons.fail(&package.id, Problem::Files(mistakes.first().cloned().unwrap_or_default()));
                    errors.extend(mistakes);
                }
            }
        }
        let gone = self.library.addon_windows().filter(|name| !library.addon_windows().any(|own| own == *name));
        let gone: Vec<_> = gone.map(str::to_owned).collect();
        gone.iter().for_each(|window| self.interface.close(window));
        self.library = library.clone();
        self.images = images;
        if let Err(mistakes) = self.interface.reload(library.clone()) {
            errors.extend(lines(&mistakes));
        }
        for package in added {
            if self.scripts.iter().any(|running| running.addon.as_ref() == Some(&package.id)) {
                continue;
            }
            let saved = Value::Map([("saved".to_owned(), self.addons.read(&package.id))].into());
            self.change(&format!("addons.{}", package.id), saved);
            if let Err(mistake) = self.start_addon(&package.id, package.folder.join(SCRIPT)) {
                self.addons.fail(&package.id, Problem::Files(mistake.clone()));
                errors.push(mistake);
            }
        }
        self.show_addons();
        if !errors.is_empty() {
            self.report(errors);
        }
    }

    /// An addon with only windows has no script.
    fn start_addon(&mut self, id: &str, path: PathBuf) -> Result<(), String> {
        let name = format!("addons/{id}/{SCRIPT}");
        let source = match std::fs::metadata(&path) {
            Err(_) => String::new(),
            Ok(about) if about.len() > MOST_BYTES => return Err(format!("{name}: larger than 1 MB")),
            Ok(_) => std::fs::read_to_string(&path).map_err(|error| format!("{name}: {error}"))?,
        };
        let permissions = self.addons.find(id).map(|addon| addon.manifest.permissions.clone()).unwrap_or_default();
        let windows = self.library.windows_of(id).map(str::to_owned).collect();
        let access = Access::Addon(Grant { id: id.to_owned(), windows, permissions });
        let script = Script::start(&name, &source, &self.store, &access, LIMITS).map_err(|error| error.to_string())?;
        self.scripts.push(Running { script, addon: Some(id.to_owned()), mistakes: 0 });
        // What it asked for when it started.
        self.finish(vec![Vec::new(); self.scripts.len()]);
        Ok(())
    }

    pub(super) fn turn_addon(&mut self, id: &str, on: bool) {
        self.addons.turn(id, on);
        self.addons.look();
        if !on {
            self.stop_addon(id);
        }
        self.use_addons();
        if on && !self.is_outside && self.addons.find(id).is_some_and(|addon| addon.problem.is_none()) {
            self.open_addon(id);
        }
    }

    /// Its main window has its own name.
    pub(super) fn open_addon(&mut self, id: &str) {
        let has_window = self.library.windows_of(id).any(|window| window == id);
        if has_window && !self.is_outside {
            self.open_window(id);
        }
    }

    pub(super) fn open_addon_folder(&mut self) {
        // The first is the one of the player, when there is one.
        if let Some(folder) = self.addons.folders().first()
            && let Err(error) = open::that_detached(folder)
        {
            eprintln!("the folder of addons did not open: {error}");
        }
    }

    /// Everything it made goes away; what it keeps is written.
    fn stop_addon(&mut self, id: &str) {
        self.save_addons(None, Some(id));
        self.scripts.retain(|running| running.addon.as_deref() != Some(id));
        // Who asked for the open menu may have changed place in the list.
        self.interface.close_popups(None);
        self.menu = Menu::Field;
        let windows: Vec<_> = self.library.windows_of(id).map(str::to_owned).collect();
        windows.iter().for_each(|window| self.interface.close(window));
        self.change(&format!("addons.{id}"), Value::Nil);
    }

    pub(super) fn stop_addons(&mut self) {
        self.save_addons(None, None);
        self.scripts.retain(|running| running.addon.is_none());
    }

    /// Stops the ones that failed too much, and says which.
    pub(super) fn stop_failing(&mut self) -> Vec<String> {
        let failing = |running: &&Running| running.mistakes >= MOST_MISTAKES || running.script.is_stopped();
        let failing: Vec<_> = self.scripts.iter().filter(failing).filter_map(|running| running.addon.clone()).collect();
        let mut said = Vec::new();
        for id in &failing {
            self.stop_addon(id);
            self.addons.fail(id, Problem::Stopped);
            let name = self.addons.find(id).map(|addon| addon.manifest.name.clone()).unwrap_or_default();
            said.push(self.interface.translate("addons.was-stopped", &[("name", Value::Text(name))]));
        }
        if !failing.is_empty() {
            self.use_addons();
        }
        said
    }

    /// Tells the scripts what is new in the data, and remembers which addons have something to keep.
    pub(super) fn tell_changes(&mut self, now: Instant) {
        let changes = self.store.borrow().changes().to_vec();
        if !changes.is_empty() {
            let told = self.scripts.iter_mut().map(|running| running.script.tell(&changes)).collect();
            self.finish(told);
            let ids: Vec<_> = self.scripts.iter().filter_map(|running| running.addon.clone()).collect();
            let changes = self.store.borrow().changes().to_vec();
            for id in ids {
                let saved = format!("addons.{id}.saved");
                if changes.iter().any(|change| overlap(&saved, change)) {
                    self.addons.mark(&id, now);
                }
            }
        }
        self.save_addons(Some(now), None);
    }

    fn save_addons(&mut self, now: Option<Instant>, only: Option<&str>) {
        for id in self.addons.due(now, only) {
            let saved = self.store.borrow().get(&format!("addons.{id}.saved")).cloned().unwrap_or_default();
            if let Err(error) = self.addons.keep(&id, &saved) {
                self.report(vec![format!("{error:#}")]);
            }
        }
    }

    /// Writes what is still waiting, when the client closes.
    pub fn close_addons(&mut self) {
        self.save_addons(None, None);
    }

    pub fn wake_at(&self) -> Option<Instant> {
        self.addons.wake_at()
    }

    fn show_addons(&mut self) {
        let shown = self.addons.shown();
        self.change("addon-list", shown);
    }

    /// Outside the game nothing of an addon is on the screen: a window there could ask for the password.
    pub(super) fn close_addon_dialogs(&mut self) {
        let library = Arc::clone(&self.library);
        for window in library.addon_windows() {
            // The panels are closed with the others, after where they were is kept.
            if !self.interface.is_panel(window) {
                self.interface.close(window);
            }
        }
    }
}

#[cfg(test)]
mod tests;
