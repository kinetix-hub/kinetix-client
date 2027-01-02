// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The window with the addons that can be brought. An addon that comes is never turned on by itself.

use anyhow::{Context as _, Result};
use kinetix_net::{Brought, Gallery, Offer};
use kinetix_ui::Value;

use super::package::Places;
use super::{Addons, manifest};
use crate::account;
use crate::settings::Kept;
use crate::stage::Stage;
use crate::update::Channel;

const WINDOW: &str = "addon-gallery";
const INSTALL: &str = "gallery-choice.install";
const REMOVE: &str = "gallery-choice.remove";
const PAGE: &str = "gallery-choice.page";

/// What is seen when there is no list.
#[derive(Default, Clone, Copy, PartialEq)]
enum Look {
    #[default]
    Closed,
    Waiting,
    Failed,
    Ready,
}

#[derive(Default)]
pub struct Shelf {
    channel: Option<Channel>,
    places: Option<Places>,
    look: Look,
    asking: Option<Gallery>,
    offers: Vec<Offer>,
    /// One at a time.
    coming: Option<(Offer, Brought)>,
}

impl Shelf {
    pub fn open(channel: Option<Channel>, kept: &Kept, stage: &mut Stage) -> Self {
        let places = kept.folder().map(Places::of);
        let is_there = channel.is_some() && places.is_some();
        for path in [INSTALL, REMOVE, PAGE] {
            stage.change(path, "".into());
        }
        stage.change("gallery", Value::Map([("is-there".to_owned(), Value::Bool(is_there))].into()));
        Self { channel: channel.filter(|_| is_there), places, ..Self::default() }
    }

    pub fn update(&mut self, stage: &mut Stage, wake: impl Fn() + Send + Clone + 'static) {
        let Some(channel) = &self.channel else { return };
        if !stage.interface.is_open(WINDOW) {
            // The list is asked for again the next time; an addon that is coming still comes.
            (self.look, self.asking) = (Look::Closed, None);
        } else if self.look == Look::Closed {
            self.asking = Gallery::start(channel.address.clone(), channel.key.clone(), wake.clone()).ok();
            self.look = if self.asking.is_some() { Look::Waiting } else { Look::Failed };
            self.show(stage);
        }
        if let Some(answer) = self.asking.as_ref().and_then(Gallery::next) {
            self.asking = None;
            self.look = match answer {
                Ok(offers) => {
                    self.offers = offers;
                    Look::Ready
                }
                Err(error) => {
                    eprintln!("the gallery of addons was not read: {error}");
                    Look::Failed
                }
            };
            self.show(stage);
        }
        if let Some(packed) = self.coming.as_ref().and_then(|(_, brought)| brought.next())
            && let Some((offer, _)) = self.coming.take()
        {
            if let Err(error) = packed.map_err(Into::into).and_then(|packed| self.install(&offer, &packed, stage)) {
                eprintln!("the addon '{}' was not installed: {error:#}", offer.id);
                account::fail(stage, "no-addon");
            }
            self.show(stage);
        }
        self.obey(stage, wake);
    }

    fn obey(&mut self, stage: &mut Stage, wake: impl Fn() + Send + 'static) {
        let mut asked = |path| {
            let id = stage.text(path);
            if id.is_empty() {
                return None;
            }
            stage.change(path, "".into());
            self.offers.iter().find(|offer| offer.id == id).cloned()
        };
        let (install, remove, page) = (asked(INSTALL), asked(REMOVE), asked(PAGE));
        if let Some(offer) = install.filter(|offer| self.coming.is_none() && offer.api == manifest::API) {
            match Brought::start(&offer, wake) {
                Ok(brought) => self.coming = Some((offer, brought)),
                Err(error) => eprintln!("the addon was not brought: {error}"),
            }
            self.show(stage);
        }
        if let (Some(offer), Some(places)) = (remove, &self.places) {
            let removed = stage.change_addon(&offer.id, true, || places.remove(&offer.id));
            if let Err(error) = removed {
                eprintln!("the addon '{}' was not removed: {error:#}", offer.id);
                account::fail(stage, "addon-stays");
            }
            self.show(stage);
        }
        if let Some(offer) = page.filter(|offer| offer.page.starts_with("https://"))
            && let Err(error) = open::that_detached(&offer.page)
        {
            eprintln!("the browser did not open: {error}");
        }
    }

    fn install(&self, offer: &Offer, packed: &[u8], stage: &mut Stage) -> Result<()> {
        let places = self.places.as_ref().context("there is no folder for it")?;
        stage.change_addon(&offer.id, false, || {
            places.install(packed, &offer.id, |own| {
                // The player read the list, and not the file.
                let asks = own.permissions.iter().all(|one| offer.permissions.iter().any(|name| name == one.name()));
                asks && own.version == offer.version && own.author == offer.author && own.name == offer.name
            })
        })
    }

    fn show(&self, stage: &mut Stage) {
        let look = match self.look {
            Look::Closed | Look::Waiting => "waiting",
            Look::Failed => "failed",
            Look::Ready if self.offers.is_empty() => "empty",
            Look::Ready => "ready",
        };
        let language = stage.text("options.language");
        let offers = self.offers.iter().map(|offer| self.described(offer, &language, stage.addons())).collect();
        let offers = if look == "ready" { Value::List(offers) } else { Value::Nil };
        stage.change("gallery.look", look.into());
        stage.change("gallery.offers", offers);
    }

    fn described(&self, offer: &Offer, language: &str, addons: &Addons) -> Value {
        let own = addons.find(&offer.id).map(|addon| addon.manifest.version.as_str());
        let is_coming = self.coming.as_ref().is_some_and(|(coming, _)| coming.id == offer.id);
        let state = match own {
            _ if is_coming => "coming",
            _ if offer.api != manifest::API => "api",
            None => "none",
            Some(version) if version == offer.version => "installed",
            Some(_) => "other",
        };
        let about = offer.about.get(language).or_else(|| offer.about.get("en")).map_or("", String::as_str);
        // In the names of texts a dot separates the parts.
        let asks: Vec<Value> = offer.permissions.iter().map(|name| name.replace('.', "-").as_str().into()).collect();
        let parts = [
            ("id", offer.id.as_str().into()),
            ("name", offer.name.as_str().into()),
            ("version", offer.version.as_str().into()),
            ("author", offer.author.as_str().into()),
            ("about", about.into()),
            ("asks", if asks.is_empty() { Value::Nil } else { Value::List(asks) }),
            ("size", Value::Number(offer.size().div_ceil(1024) as f64)),
            ("state", state.into()),
            ("is-latest", Value::Bool(state == "installed")),
            ("own", own.unwrap_or_default().into()),
            ("can-install", Value::Bool(matches!(state, "none" | "other") && self.coming.is_none())),
            ("can-remove", Value::Bool(!is_coming && self.places.as_ref().is_some_and(|places| places.has(&offer.id)))),
            ("has-page", Value::Bool(offer.page.starts_with("https://"))),
        ];
        Value::Map(parts.map(|(name, value)| (name.to_owned(), value)).into())
    }
}

#[cfg(test)]
mod tests;
