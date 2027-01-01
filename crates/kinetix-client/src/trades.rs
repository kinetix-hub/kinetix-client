// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Everything where things change hands: the shops, other players, the locker, the market and the store.

use std::time::Instant;

use kinetix_protocol::{Message, Order};
use kinetix_script::GameCommand;

use crate::analysers::Prices;
use crate::barter::Barter;
use crate::game::Game;
use crate::layouts::Layouts;
use crate::locker::Locker;
use crate::market::Market;
use crate::npc::Npcs;
use crate::stage::Stage;
use crate::store::Store;

#[derive(Default)]
pub struct Trades {
    pub npcs: Npcs,
    barter: Barter,
    pub locker: Locker,
    market: Market,
    store: Store,
}

impl Trades {
    pub fn hear(&mut self, message: &Message) {
        self.npcs.hear(message);
        self.barter.hear(message);
        self.locker.hear(message);
        self.market.hear(message);
        self.store.hear(message);
    }

    /// Reads what this character chose.
    pub fn open(&mut self, stage: &mut Stage, layouts: &Layouts) {
        self.npcs.open(stage, layouts);
        self.locker.open(stage, layouts);
    }

    /// Nothing of who played stays for the next character.
    pub fn close(&mut self, stage: &mut Stage, layouts: &Layouts) {
        self.npcs.close(stage, layouts);
        self.barter.close(stage);
        self.locker.close(stage);
        self.market.close(stage);
        self.store.close(stage);
    }

    pub fn wake_at(&self) -> Option<Instant> {
        self.npcs.is_waiting().then(Instant::now).into_iter().chain(self.store.wake_at()).min()
    }

    /// Does what the windows asked for. `None` when it is not about this.
    pub fn order_of(&mut self, command: GameCommand, game: Option<&Game>, stage: &Stage) -> Option<Order> {
        let order = self.npcs.order_of(command).or_else(|| self.barter.order_of(command));
        let files = &game?.appearances;
        order.or_else(|| self.locker.order_of(command, files, stage)).or_else(|| self.market.order_of(command, stage))
    }

    /// Returns what to ask the server for.
    pub fn update(&mut self, game: &Game, prices: &Prices, stage: &mut Stage, layouts: &Layouts) -> Vec<Order> {
        self.npcs.update(&game.state, &game.appearances, stage, layouts);
        let barter = self.barter.update(&game.appearances, stage);
        let locker = self.locker.update(game, prices, stage, layouts);
        let market = self.market.update(&game.state, &game.appearances, stage);
        let store = self.store.update(Instant::now(), &game.state, stage);
        barter.into_iter().chain(locker).chain(market).chain(store).collect()
    }
}
