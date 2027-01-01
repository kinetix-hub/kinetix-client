// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The store of the game: its pages, what is paid with the coins of the account, and what was paid before. The server
//! decides what is sold, for how much and to whom.

mod description;
mod dialogs;
mod past;
mod shelf;

use std::collections::HashMap;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use kinetix_protocol::{
    Message, Order, StoreEnd, StoreLink, StoreNews, StorePage, StoreProduct, StoreRequest, StoreSection, StoreTarget,
};
use kinetix_state::State;
use kinetix_ui::Value;

use crate::stage::Stage;
use dialogs::Dialog;
use past::Past;
use shelf::{Purse, Sight};

const WINDOW: &str = "store";
const DATA: &str = "store";
/// What the player does in the windows.
const CHOICE: &str = "store-choice";
/// The resource with the tokens that pay for looks.
const COSMETIC_TOKENS: u8 = 0x59;
/// More than the store has. After that the first ones are asked for again.
const MOST_DESCRIPTIONS: usize = 500;
const FEWEST_LETTERS: usize = 3;
/// The lines of the history that fit in the window.
const LINES: u8 = 26;
/// Before the number of an offer that another window opens.
const OFFER: &str = "offer-";
/// From where the player came, as the server counts it.
const FROM_WINDOW: u8 = 0;
const FROM_STORE: u8 = 1;
/// The page that the client shows before the others.
const HOME: &str = "Home";
const ORDERS: [&str; 3] = ["popular", "name", "newest"];
/// The pages and the offers that other windows open, which have numbers that never change.
const PAGES: [&str; 8] = ["premium", "boosts", "blessings", "potions", "runes", "outfits", "mounts", "services"];
const PREY_SLOT: u8 = 0;
const PREY_WILDCARDS: u8 = 1;
const REWARD_TOKENS: u8 = 2;
const CHARM_EXPANSION: u8 = 3;
const DEATH_REDEMPTION: u8 = 11;
const WEEKLY_EXPANSION: u8 = 13;
/// A banner that says nothing about its time.
const LEAST_TURN: u64 = 2;

/// What the button that opens the store shows, and where it leads while it shows something.
#[derive(Default)]
struct Button {
    has_sale: bool,
    has_new: bool,
    opens: Option<StoreLink>,
}

/// The large pictures of the first page take turns.
#[derive(Default)]
struct Banners {
    place: usize,
    next_at: Option<Instant>,
}

#[derive(Default)]
pub struct Store {
    sections: Vec<StoreSection>,
    page: Option<StorePage>,
    /// It is seen in the place of the page.
    past: Option<Past>,
    descriptions: HashMap<u32, String>,
    asked_about: Option<u32>,
    /// The first offer of the product that is looked at.
    chosen: u32,
    /// The sex that the player chose to see.
    shows_male: Option<bool>,
    banners: Banners,
    button: Button,
    dialog: Option<dialogs::Open>,
    /// It opens when the first page comes.
    is_opening: bool,
    is_open: bool,
    is_loading: bool,
    /// The page came now, and decides what is chosen in it.
    is_fresh: bool,
    /// What was bought may change what can be bought.
    asks_again: bool,
    last: Option<StoreLink>,
    /// The player does not want to confirm again until it leaves.
    pays_at_once: bool,
    seen: Option<(Purse, Value, String)>,
    is_stale: bool,
}

fn put(stage: &mut Stage, path: &str, value: Value) {
    if stage.value(path) != value {
        stage.change(path, value);
    }
}

/// What the player asked for, which is done once.
fn take(stage: &mut Stage, name: &str) -> Option<Value> {
    let path = format!("{CHOICE}.{name}");
    let value = stage.value(&path);
    if value == Value::Nil {
        return None;
    }
    stage.change(&path, Value::Nil);
    Some(value)
}

fn take_text(stage: &mut Stage, name: &str) -> Option<String> {
    take(stage, name).map(|value| value.to_string())
}

fn take_number(stage: &mut Stage, name: &str) -> Option<u32> {
    take(stage, name)?.number().map(|number| number.max(0.0) as u32)
}

fn chosen(stage: &Stage, name: &str) -> String {
    stage.text(&format!("{CHOICE}.{name}"))
}

/// Seconds since 1970.
fn today() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |now| now.as_secs().cast_signed())
}

fn first_offer(product: &StoreProduct) -> u32 {
    product.amounts.first().map_or(0, |amount| amount.offer)
}

impl Store {
    pub fn hear(&mut self, message: &Message) {
        let Message::Store(news) = message else { return };
        self.is_stale = true;
        match &**news {
            StoreNews::Sections(sections) => self.sections.clone_from(sections),
            StoreNews::Page(page) if self.is_open || self.is_opening => {
                (self.past, self.is_loading, self.is_fresh) = (None, false, true);
                self.banners = Banners::default();
                self.page = Some(page.clone());
            }
            StoreNews::Page(_) | StoreNews::CoinsKnown(_) => {}
            StoreNews::Description { offer, text } => {
                if self.descriptions.len() >= MOST_DESCRIPTIONS {
                    self.descriptions.clear();
                }
                self.descriptions.insert(*offer, text.clone());
            }
            StoreNews::Button { has_sale, has_new } => {
                (self.button.has_sale, self.button.has_new) = (*has_sale, *has_new);
            }
            StoreNews::ButtonOpens(link) => self.button.opens = Some(link.clone()),
            StoreNews::History { page, pages, lines } => {
                self.is_loading = false;
                if self.is_open {
                    self.past = Some(Past { page: *page, pages: *pages, lines: lines.clone() });
                }
            }
            StoreNews::Trouble { about, text } => {
                (self.is_loading, self.is_opening) = (false, false);
                self.dialog = Some(Dialog::trouble(*about, text).into());
            }
            StoreNews::Bought(text) => {
                self.asks_again = true;
                let animation = dialogs::Animation::default();
                self.dialog = Some(Dialog::Bought { text: text.clone(), animation }.into());
            }
            StoreNews::Question { offer, question } => {
                self.dialog = Some(Dialog::Question { offer: *offer, question: question.clone() }.into());
            }
            StoreNews::HirelingName { offer, hireling } => {
                self.dialog = Some(Dialog::HirelingName { offer: *offer, hireling: *hireling }.into());
            }
            StoreNews::Deal { deal, .. } => self.dialog = Some(Dialog::Deal(deal.clone()).into()),
        }
    }

    /// Nothing of who played stays for the next character.
    pub fn close(&mut self, stage: &mut Stage) {
        dialogs::close_all(stage);
        stage.close(WINDOW);
        for path in [DATA, CHOICE] {
            stage.change(path, Value::Nil);
        }
        *self = Self::default();
    }

    pub fn wake_at(&self) -> Option<Instant> {
        let animation = self.dialog.as_ref().and_then(dialogs::Open::wake_at);
        [self.banners.next_at.filter(|_| self.is_open), animation].into_iter().flatten().min()
    }

    /// Returns what to ask the server for.
    pub fn update(&mut self, now: Instant, state: &State, stage: &mut Stage) -> Vec<Order> {
        let mut requests = Vec::new();
        if let Some(what) = take_text(stage, "open") {
            requests.extend(self.open(&what));
        }
        if self.is_opening && self.page.is_some() {
            self.is_opening = false;
            self.begin(stage);
            stage.open_window(WINDOW);
        }
        let is_open = stage.interface.is_open(WINDOW);
        if std::mem::replace(&mut self.is_open, is_open) && !is_open {
            self.end(stage);
        }
        let button = [("has-sale", self.button.has_sale.into()), ("has-new", self.button.has_new.into())];
        put(stage, &format!("{DATA}.button"), Value::map(button));
        if is_open {
            if let (Some(pictures), Some(greeting)) = (&mut stage.pictures, state.greeting()) {
                pictures.remote.follow(&greeting.store_images);
            }
            if std::mem::take(&mut self.is_fresh) {
                self.look_at_page(stage);
            }
            let can_search = chosen(stage, "search").trim().chars().count() >= FEWEST_LETTERS;
            put(stage, &format!("{DATA}.can-search"), can_search.into());
            requests.extend(self.obey(stage));
            self.turn_banners(now, stage);
        }
        // A question may come from what was asked before the window was closed.
        requests.extend(self.follow_dialog(now, state, stage));
        if is_open {
            if std::mem::take(&mut self.asks_again)
                && let Some(link) = self.last.clone()
            {
                requests.push(StoreRequest::Show(link));
            }
            requests.extend(self.describe(stage));
            self.show(state, stage);
        }
        requests.into_iter().map(Order::Store).collect()
    }

    /// Something outside of the store opens it. `what` is the button, the name of what is looked for or the number of
    /// an offer.
    fn open(&mut self, what: &str) -> Vec<StoreRequest> {
        let shows = self.button.has_sale || self.button.has_new;
        let target = match what {
            "button" => None,
            "prey-slot" => Some(StoreTarget::KnownOffer(PREY_SLOT)),
            "prey-wildcards" => Some(StoreTarget::KnownOffer(PREY_WILDCARDS)),
            "instant-access" => Some(StoreTarget::KnownOffer(REWARD_TOKENS)),
            "charm-expansion" => Some(StoreTarget::KnownOffer(CHARM_EXPANSION)),
            "death-redemption" => Some(StoreTarget::KnownOffer(DEATH_REDEMPTION)),
            "weekly-expansion" => Some(StoreTarget::KnownOffer(WEEKLY_EXPANSION)),
            offer if offer.starts_with(OFFER) => {
                offer.strip_prefix(OFFER).and_then(|number| number.parse().ok()).map(StoreTarget::Offer)
            }
            page => PAGES.iter().position(|name| *name == page).map(|place| StoreTarget::KnownPage(place as u8)),
        };
        let link = match target {
            Some(target) => Some(StoreLink { target, sorting: 0, from: FROM_WINDOW }),
            None => self.button.opens.take().filter(|_| shows),
        };
        self.is_opening = true;
        self.page = None;
        self.last = Some(StoreLink { target: StoreTarget::Home, sorting: 0, from: FROM_STORE });
        let mut requests = vec![StoreRequest::Open];
        if let Some(link) = link {
            self.last = Some(link.clone());
            requests.push(StoreRequest::Show(link));
        }
        requests
    }

    fn begin(&mut self, stage: &mut Stage) {
        (self.is_fresh, self.is_stale) = (true, true);
        if chosen(stage, "sorting").is_empty() {
            for (name, first) in [("search", ""), ("group", ""), ("sorting", "popular")] {
                put(stage, &format!("{CHOICE}.{name}"), first.into());
            }
        }
        // The window is built with something in it.
        self.look_at_page(stage);
    }

    fn end(&mut self, stage: &mut Stage) {
        (self.page, self.past, self.dialog, self.seen, self.last) = (None, None, None, None, None);
        (self.is_loading, self.asks_again) = (false, false);
        self.banners = Banners::default();
        dialogs::close_all(stage);
        stage.change(DATA, Value::Nil);
        put(stage, &format!("{CHOICE}.search"), "".into());
    }

    /// What is chosen in a page that came now.
    fn look_at_page(&mut self, stage: &mut Stage) {
        let Some(page) = &self.page else { return };
        let group = if page.groups.contains(&page.group) { page.group.as_str() } else { "" };
        put(stage, &format!("{CHOICE}.group"), group.into());
        if let Some(name) = usize::from(page.sorting).checked_sub(1).and_then(|place| ORDERS.get(place)) {
            put(stage, &format!("{CHOICE}.sorting"), (*name).into());
        }
        let has = |offer: u32| {
            let of = page.products.iter().find(|product| product.amounts.iter().any(|amount| amount.offer == offer));
            of.map(first_offer)
        };
        if let Some(offer) = has(page.marked).or_else(|| has(self.chosen)) {
            self.chosen = offer;
        } else {
            (self.chosen, self.shows_male) = (0, None);
        }
        if matches!(page.end, StoreEnd::Search { has_more: true }) {
            let words = match &self.last {
                Some(StoreLink { target: StoreTarget::Search(words), .. }) => words.clone(),
                _ => String::new(),
            };
            self.dialog = Some(Dialog::TooMany(words).into());
        }
        self.is_stale = true;
    }

    fn go_to(&mut self, target: StoreTarget) -> StoreRequest {
        let link = StoreLink { target, sorting: 0, from: FROM_STORE };
        self.follow(link)
    }

    fn follow(&mut self, link: StoreLink) -> StoreRequest {
        (self.is_loading, self.is_stale) = (true, true);
        self.last = Some(link.clone());
        StoreRequest::Show(link)
    }

    fn banner_count(&self) -> usize {
        match &self.page {
            Some(StorePage { end: StoreEnd::Home { banners, .. }, .. }) if self.past.is_none() => banners.len(),
            _ => 0,
        }
    }

    /// Does what the buttons of the window ask for.
    fn obey(&mut self, stage: &mut Stage) -> Vec<StoreRequest> {
        let mut requests = Vec::new();
        if let Some(section) = take_text(stage, "section") {
            let target = if self.sections.iter().any(|one| one.name == section) {
                // Its own page is the first one inside of it, which the server knows.
                StoreTarget::Page { name: section, group: String::new() }
            } else {
                StoreTarget::Home
            };
            requests.push(self.go_to(target));
        }
        if let Some(offer) = take_number(stage, "card") {
            if matches!(self.page, Some(StorePage { end: StoreEnd::Home { .. }, .. })) {
                requests.push(self.go_to(StoreTarget::Offer(offer)));
            } else {
                (self.chosen, self.shows_male, self.is_stale) = (offer, None, true);
            }
        }
        if let Some(sex) = take_text(stage, "sex") {
            (self.shows_male, self.is_stale) = (Some(sex == "male"), true);
        }
        if let Some(step) = take_text(stage, "turn-banner") {
            let count = self.banner_count().max(1);
            let step = if step == "back" { count - 1 } else { 1 };
            self.banners = Banners { place: (self.banners.place + step) % count, next_at: None };
            self.is_stale = true;
        }
        if let Some(link) = take(stage, "banner").and_then(|_| self.banner_link()) {
            requests.push(self.follow(link));
        }
        for (name, with_tokens) in [("buy", false), ("buy-with-tokens", true)] {
            if let Some(offer) = take_number(stage, name) {
                requests.extend(self.buy(offer, with_tokens));
            }
        }
        if let Some(page) = take_number(stage, "past-page") {
            self.is_loading = true;
            requests.push(StoreRequest::TurnHistory { page, lines: LINES });
        }
        if let Some(line) = take_number(stage, "examine") {
            requests.push(StoreRequest::Examine(line));
        }
        match take_text(stage, "do").as_deref() {
            Some("search") => {
                let text = chosen(stage, "search").trim().to_owned();
                if text.chars().count() >= FEWEST_LETTERS {
                    put(stage, &format!("{CHOICE}.search"), "".into());
                    requests.push(self.go_to(StoreTarget::Search(text)));
                }
            }
            Some("history") => {
                self.is_loading = true;
                requests.push(StoreRequest::OpenHistory(LINES));
            }
            Some("gift") => self.dialog = Some(Dialog::Gift.into()),
            _ => {}
        }
        requests
    }

    fn banner_link(&self) -> Option<StoreLink> {
        let Some(StorePage { end: StoreEnd::Home { banners, .. }, .. }) = &self.page else { return None };
        Some(banners.get(self.banners.place)?.opens.clone())
    }

    /// While the pointer is over the picture, it stays.
    fn turn_banners(&mut self, now: Instant, stage: &Stage) {
        let Some(StorePage { end: StoreEnd::Home { banners, seconds }, .. }) = &self.page else {
            self.banners.next_at = None;
            return;
        };
        if banners.len() < 2 || self.past.is_some() {
            self.banners.next_at = None;
            return;
        }
        let turn = Duration::from_secs(u64::from(*seconds).max(LEAST_TURN));
        if stage.interface.is_pointed("#store .banner") || self.banners.next_at.is_none() {
            self.banners.next_at = Some(now + turn);
        } else if self.banners.next_at.is_some_and(|at| at <= now) {
            self.banners = Banners { place: (self.banners.place + 1) % banners.len(), next_at: Some(now + turn) };
            self.is_stale = true;
        }
    }

    fn buy(&mut self, offer: u32, with_tokens: bool) -> Option<StoreRequest> {
        let page = self.page.as_ref()?;
        let (product, amount) = page.products.iter().find_map(|product| {
            let amount = product.amounts.iter().find(|amount| amount.offer == offer)?;
            Some((product, amount))
        })?;
        // What asks for something is confirmed with the answer.
        if product.asks || (self.pays_at_once && amount.refusals.is_none()) {
            return Some(dialogs::payment(offer, with_tokens));
        }
        self.dialog = Some(Dialog::Payment { offer, with_tokens }.into());
        None
    }

    fn follow_dialog(&mut self, now: Instant, state: &State, stage: &mut Stage) -> Option<StoreRequest> {
        let given = dialogs::Given {
            page: self.page.as_ref(),
            coins: state.transferable_coins(),
            pack: state.greeting().map_or(1, |greeting| greeting.coins_in_a_pack.max(1)).into(),
            now,
        };
        let answer = dialogs::follow(&mut self.dialog, &given, stage);
        self.pays_at_once |= answer.pays_at_once;
        answer.request
    }

    /// What is told of the product that is looked at, when it is not known yet.
    fn describe(&mut self, stage: &Stage) -> Option<StoreRequest> {
        if self.past.is_some() {
            return None;
        }
        let offer = first_offer(shelf::looked_at(self.page.as_ref()?, self.chosen, stage)?);
        if self.descriptions.contains_key(&offer) || self.asked_about == Some(offer) {
            return None;
        }
        self.asked_about = Some(offer);
        Some(StoreRequest::Describe(offer))
    }

    /// Writes all that the window shows, when something of it is another.
    fn show(&mut self, state: &State, stage: &mut Stage) {
        let purse = Purse {
            coins: state.coins(),
            transferable: state.transferable_coins(),
            tokens: state.resource(COSMETIC_TOKENS),
        };
        let choices = Value::List(["group", "sorting"].map(|name| chosen(stage, name).into()).to_vec());
        let seen = Some((purse, choices, stage.interface.language().to_owned()));
        if !std::mem::take(&mut self.is_stale) && self.seen == seen {
            return;
        }
        self.seen = seen;
        let sight = Sight { purse, now: today(), shows_male: self.shows_male, stage };
        let mode = match (&self.past, &self.page) {
            (Some(_), _) => "past",
            (None, Some(StorePage { end: StoreEnd::Home { .. }, .. })) => "home",
            _ => "page",
        };
        let on = self.page.as_ref().filter(|_| self.past.is_none());
        let mut parts = vec![
            ("mode", mode.into()),
            ("is-loading", self.is_loading.into()),
            ("purse", purse.shown()),
            ("sections", shelf::sections(&self.sections, on, stage)),
            ("is-search", on.is_some_and(|page| matches!(page.end, StoreEnd::Search { .. })).into()),
        ];
        if let Some(past) = &self.past {
            parts.push(("past", past.shown(stage)));
        } else if let Some(page) = &self.page {
            let products = shelf::visible(page, stage);
            let looked = shelf::looked_at(page, self.chosen, stage);
            let card = |product: &&StoreProduct| {
                let is_chosen = mode == "page" && looked.is_some_and(|looked| std::ptr::eq(looked, *product));
                sight.card(product, is_chosen)
            };
            parts.push(("cards", Value::List(products.iter().map(card).collect())));
            parts.push(("has-groups", (!page.groups.is_empty()).into()));
            let groups = std::iter::once(String::new()).chain(page.groups.iter().cloned());
            parts.push(("groups", Value::List(groups.map(Value::Text).collect())));
            parts.push(("orders", Value::List(ORDERS.iter().map(|name| (*name).into()).collect())));
            if let Some(product) = looked.filter(|_| mode == "page") {
                let text = self.descriptions.get(&first_offer(product)).map_or("", String::as_str);
                parts.push(("product", sight.product(product, page, text)));
            }
            if let StoreEnd::Home { banners, .. } = &page.end {
                let picture = banners.get(self.banners.place).map_or("", |banner| banner.picture.as_str());
                let banner = [("picture", picture.into()), ("has-others", (banners.len() > 1).into())];
                parts.push(("banner", Value::map(banner)));
            }
        }
        for name in ["past", "cards", "groups", "orders", "product", "banner"] {
            if !parts.iter().any(|(part, _)| *part == name) {
                parts.push((name, Value::Nil));
            }
        }
        for (name, value) in parts {
            put(stage, &format!("{DATA}.{name}"), value);
        }
    }
}

#[cfg(test)]
mod tests;
