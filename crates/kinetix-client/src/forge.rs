// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The Exaltation Forge: fusions, transfers, what dust becomes and what was done before.

mod bench;
mod result;
mod shown;
#[cfg(test)]
mod tests;
mod words;

use std::time::Instant;

use kinetix_assets::Appearances;
use kinetix_protocol::{ForgeNews, ForgePast, ForgeRequest, ForgeStock, Message, Order};
use kinetix_ui::Value;

use crate::game::Game;
use crate::stage::Stage;
use bench::{Bench, Cost, Means};
use result::Results;
use words::Words;

pub const WINDOW: &str = "forge";
const DATA: &str = "forge";
/// What the player does in the window.
const CHOICE: &str = "forge-choice";
const FIRST_PAGE: &str = "fusion";
const PAST_PAGE: &str = "history";
const PAGES: [&str; 4] = [FIRST_PAGE, "transfer", "conversion", PAST_PAGE];
/// How the server numbers the gold in the bank and with the character, and what the forge takes.
const GOLD: [u8; 2] = [0, 1];
const DUST: u8 = 0x46;
const SLIVERS: u8 = 0x47;
const CORES: u8 = 0x48;

#[derive(Default)]
pub struct Forge {
    bench: Bench,
    /// What the server told since the window was last shown. `Some(None)` is the end of it.
    came: Option<Option<ForgeStock>>,
    past: Option<ForgePast>,
    results: Results,
    /// What was paid for what was asked last.
    paid: Cost,
    is_open: bool,
    page: String,
    means: Means,
    language: String,
    is_stale: bool,
    pointed: Option<&'static str>,
    unseen: Option<kinetix_protocol::ForgeResult>,
}

fn take(stage: &mut Stage, name: &str) -> Option<Value> {
    let path = format!("{CHOICE}.{name}");
    let value = stage.value(&path);
    if value == Value::Nil {
        return None;
    }
    stage.change(&path, Value::Nil);
    Some(value)
}

fn taken(stage: &mut Stage, name: &str) -> Option<usize> {
    take(stage, name)?.number().map(|number| number as usize)
}

fn put(stage: &mut Stage, path: &str, value: Value) {
    if stage.value(path) != value {
        stage.change(path, value);
    }
}

fn choice(name: &str) -> String {
    format!("{CHOICE}.{name}")
}

impl Forge {
    pub fn hear(&mut self, message: &Message) {
        let Message::Forge(news) = message else { return };
        match &**news {
            ForgeNews::Prices(prices) => (self.bench.prices, self.is_stale) = (prices.clone(), true),
            ForgeNews::Stock(stock) => self.came = Some(Some(stock.clone())),
            ForgeNews::Past(past) => (self.past, self.is_stale) = (Some(past.clone()), true),
            ForgeNews::Result(result) => self.unseen = Some(*result),
            ForgeNews::Closed => self.came = Some(None),
        }
    }

    pub fn close(&mut self, stage: &mut Stage) {
        self.results.close(stage);
        *self = Self::default();
        stage.change(DATA, Value::Nil);
        stage.change(CHOICE, Value::Nil);
        stage.close(WINDOW);
    }

    pub fn wake_at(&self) -> Option<Instant> {
        self.results.wake_at()
    }

    /// Returns what to ask the server for.
    pub fn update(&mut self, now: Instant, game: &Game, stage: &mut Stage) -> Vec<Order> {
        let owned = |kind| game.state.resource(kind);
        let means = Means {
            gold: GOLD.into_iter().map(owned).fold(0, u64::saturating_add),
            dust: owned(DUST),
            slivers: owned(SLIVERS),
            cores: owned(CORES),
        };
        if self.means != means || self.language != stage.interface.language() {
            (self.means, self.is_stale) = (means, true);
            stage.interface.language().clone_into(&mut self.language);
        }
        self.receive(stage);
        self.follow_window(stage);
        let request = if self.is_open { self.obey(&game.appearances, stage) } else { None };
        if self.is_open {
            self.show(&game.appearances, stage);
        }
        if let Some(result) = self.unseen.take() {
            self.results.open(result, self.paid, now, stage);
        }
        if take(stage, "go-on").is_some() {
            self.results.go_on(now, stage);
        }
        self.results.update(now, stage);
        request.map(Order::Forge).into_iter().collect()
    }

    /// Shows what the server told.
    fn receive(&mut self, stage: &mut Stage) {
        let Some(came) = self.came.take() else { return };
        self.is_stale = true;
        match came {
            Some(stock) if self.is_open && self.bench.stock.is_some() => self.bench.restock(stock),
            Some(stock) => {
                self.start(Some(stock), stage);
                stage.open_window(WINDOW);
            }
            None => stage.close(WINDOW),
        }
    }

    fn start(&mut self, stock: Option<ForgeStock>, stage: &mut Stage) {
        self.bench.restart(stock);
        (self.is_open, self.is_stale, self.past) = (true, true, None);
        FIRST_PAGE.clone_into(&mut self.page);
        stage.change(CHOICE, Value::map([("page", FIRST_PAGE.into())]));
    }

    /// The player opens it by its button, away from the forge, and closes it.
    fn follow_window(&mut self, stage: &mut Stage) {
        match (stage.interface.is_open(WINDOW), self.is_open) {
            (true, false) => self.start(None, stage),
            (false, true) => {
                self.bench.restart(None);
                (self.is_open, self.past) = (false, None);
            }
            _ => {}
        }
    }

    fn obey(&mut self, files: &Appearances, stage: &mut Stage) -> Option<ForgeRequest> {
        let page = stage.text(&choice("page"));
        let has_turned = self.page != page;
        if has_turned {
            (self.page, self.is_stale) = (page, true);
        }
        let before = (self.bench.fusion, self.bench.transfer);
        let is_marked = |name: &str| stage.value(&choice(name)) == Value::from(true);
        self.bench.converge_fusion(is_marked("fusion-converges"));
        self.bench.converge_transfer(is_marked("transfer-converges"));
        type Choose = fn(&mut Bench, usize);
        let places: [(&str, Choose); 4] = [
            ("first", Bench::choose_first),
            ("second", Bench::choose_second),
            ("from", Bench::choose_from),
            ("to", Bench::choose_to),
        ];
        for (name, choose) in places {
            if let Some(place) = taken(stage, name) {
                choose(&mut self.bench, place);
            }
        }
        if take(stage, "luck").is_some() {
            self.bench.turn_luck(&self.means);
        }
        if take(stage, "safety").is_some() {
            self.bench.turn_safety(&self.means);
        }
        let request = match take(stage, "act") {
            Some(Value::Text(act)) => self.act(&act, files),
            _ => None,
        };
        self.is_stale |= before != (self.bench.fusion, self.bench.transfer);
        request.or_else(|| (has_turned && self.page == PAST_PAGE).then_some(ForgeRequest::Past(0)))
    }

    fn act(&mut self, act: &str, files: &Appearances) -> Option<ForgeRequest> {
        let can_raise = self.bench.limit_cost().is_some_and(|cost| self.means.dust >= cost);
        let page = self.past.as_ref().map(|past| (past.page, past.pages));
        match act {
            "fuse" => {
                let cost = self.bench.fusion_cost(files);
                self.bench.fuse(&self.means, files).inspect(|_| self.paid = cost)
            }
            "transfer" => {
                let cost = self.bench.transfer_cost(files);
                self.bench.transfer(&self.means, files).inspect(|_| self.paid = cost)
            }
            "slivers" => (self.means.dust >= bench::SLIVERS_DUST).then_some(ForgeRequest::MakeSlivers),
            "core" => (self.means.slivers >= bench::CORE_SLIVERS).then_some(ForgeRequest::MakeCore),
            "limit" => can_raise.then_some(ForgeRequest::RaiseLimit),
            "before" => page.and_then(|(page, _)| page.checked_sub(1)).map(ForgeRequest::Past),
            "more" => page
                .and_then(|(page, pages)| Some(page.checked_add(1)?).filter(|next| *next < pages))
                .map(ForgeRequest::Past),
            _ => None,
        }
    }

    fn show(&mut self, files: &Appearances, stage: &mut Stage) {
        let is_stale = std::mem::take(&mut self.is_stale);
        if is_stale {
            let Means { gold, dust, slivers, cores } = self.means;
            let number = |number: u64| Value::Number(number as f64);
            let purse = [
                ("gold", number(gold)),
                ("dust", number(dust)),
                ("limit", number(bench::limit(self.bench.prices.level))),
                ("slivers", number(slivers)),
                ("cores", number(cores)),
            ];
            let past = self.past.as_ref().map_or(Value::Nil, |past| shown::past(past, &stage.interface));
            let parts = [
                ("purse", Value::map(purse)),
                ("pages", Value::List(PAGES.map(Value::from).to_vec())),
                ("is-away", self.bench.stock.is_none().into()),
                ("fusion", shown::fusion(&self.bench, &self.means, files)),
                ("transfer", shown::transfer(&self.bench, &self.means, files)),
                ("conversion", shown::conversion(&self.bench, &self.means)),
                ("past", past),
            ];
            for (name, value) in parts {
                put(stage, &format!("{DATA}.{name}"), value);
            }
        }
        let pointed = words::pointed(&self.page, &stage.interface);
        if std::mem::replace(&mut self.pointed, pointed) != pointed || is_stale {
            let words = Words { bench: &self.bench, means: &self.means, files, interface: &stage.interface };
            let words = pointed.map(|part| words.of(&self.page, part)).unwrap_or_default();
            put(stage, &format!("{DATA}.words"), words.into());
        }
    }
}
