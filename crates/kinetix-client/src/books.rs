// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Everything with a text to read: what is written on things, the log of the quests, the guilds, the Cyclopedia, the
//! preys, the task board, the shrine, the forge, the wheel, the weapons, the daily rewards, the VIPs, the
//! friends, the highscores, the podiums and the Soulpit.

use std::time::Instant;

use kinetix_protocol::{Message, Order};
use kinetix_script::GameCommand;

use crate::clock;
use crate::cyclopedia::Cyclopedia;
use crate::forge::Forge;
use crate::game::Game;
use crate::guild::Guilds;
use crate::hands::Hands;
use crate::highscores::Ranks;
use crate::imbuing::Imbuing;
use crate::inspect::Inspections;
use crate::layouts::Layouts;
use crate::paper::Papers;
use crate::podium::Podiums;
use crate::prey::Preys;
use crate::proficiency::Masteries;
use crate::quests::Quests;
use crate::rewards::Rewards;
use crate::social::Social;
use crate::soulseals::Soulseals;
use crate::stage::Stage;
use crate::tasks::Tasks;
use crate::vips::Vips;
use crate::wardrobe::Dressing;
use crate::wheel::Destiny;

#[derive(Default)]
pub struct Books {
    papers: Papers,
    quests: Quests,
    guilds: Guilds,
    cyclopedia: Cyclopedia,
    inspections: Inspections,
    dressing: Dressing,
    preys: Preys,
    tasks: Tasks,
    imbuing: Imbuing,
    forge: Forge,
    destiny: Destiny,
    masteries: Masteries,
    rewards: Rewards,
    vips: Vips,
    social: Social,
    ranks: Ranks,
    podiums: Podiums,
    soulpit: Soulseals,
}

impl Books {
    pub fn hear(&mut self, message: &Message, now: Instant) {
        self.papers.hear(message);
        self.quests.hear(message, now);
        self.guilds.hear(message, now);
        self.cyclopedia.hear(message);
        self.inspections.hear(message);
        self.dressing.hear(message);
        self.preys.hear(message, now);
        self.tasks.hear(message);
        self.imbuing.hear(message, now);
        self.forge.hear(message);
        self.destiny.hear(message);
        self.masteries.hear(message);
        self.rewards.hear(message, now);
        self.vips.hear(message, now);
        self.social.hear(message);
        self.ranks.hear(message);
        self.podiums.hear(message);
        self.soulpit.hear(message);
    }

    /// Reads what this character chose.
    pub fn open(&mut self, stage: &mut Stage, layouts: &Layouts) {
        self.quests.open(stage, layouts);
        self.cyclopedia.open(layouts);
        self.guilds.close(stage);
        self.dressing.open(layouts);
        self.imbuing.open(layouts);
        self.destiny.open(layouts);
        self.vips.open(layouts);
    }

    /// Nothing of who played stays for the next character.
    pub fn close(&mut self, stage: &mut Stage) {
        self.papers.close(stage);
        self.quests.close(stage);
        self.cyclopedia.close(stage);
        self.inspections.close(stage);
        self.dressing.close(stage);
        self.preys.close(stage);
        self.tasks.close(stage);
        self.imbuing.close(stage);
        self.forge.close(stage);
        self.destiny.close(stage);
        self.masteries.close(stage);
        self.rewards.close(stage);
        self.vips.close(stage);
        self.social.close(stage);
        self.ranks.close(stage);
        self.podiums.close(stage);
        self.soulpit.close(stage);
        self.guilds.close(stage);
    }

    /// Does what the windows asked for. `None` when it is not about this.
    pub fn order_of(&mut self, command: GameCommand, stage: &mut Stage) -> Option<Order> {
        self.papers.order_of(command, stage)
    }

    /// Returns what to ask the server for.
    pub fn update(
        &mut self,
        now: Instant,
        game: &Game,
        hands: &mut Hands,
        stage: &mut Stage,
        layouts: &Layouts,
    ) -> Vec<Order> {
        self.papers.update(&game.appearances, stage);
        self.inspections.update(&game.appearances, game.own(), stage);
        let mut orders = self.quests.update(now, stage, layouts);
        orders.extend(self.guilds.update(now, stage));
        orders.extend(self.cyclopedia.update(now, game, stage, layouts));
        orders.extend(self.dressing.update(now, game, stage, layouts));
        orders.extend(self.preys.update(now, game, stage));
        orders.extend(self.tasks.update(now, game, stage));
        orders.extend(self.imbuing.update(now, game, hands, stage, layouts));
        orders.extend(self.forge.update(now, game, stage));
        orders.extend(self.destiny.update(now, game, stage, layouts));
        orders.extend(self.masteries.update(now, game, stage));
        orders.extend(self.rewards.update(now, game, stage));
        orders.extend(self.vips.update(now, &game.state, stage, layouts));
        orders.extend(self.social.update(game, stage));
        orders.extend(self.ranks.update(clock::now(), stage));
        orders.extend(self.podiums.update(&game.races, stage));
        orders.extend(self.soulpit.update(game, stage));
        orders
    }

    /// What the player has to know, as when the server tells it.
    pub fn take_told(&mut self) -> Vec<String> {
        self.vips.take_told()
    }

    pub fn wake_at(&self) -> Option<Instant> {
        let wakes = [
            self.quests.wake_at(),
            self.guilds.wake_at(),
            self.cyclopedia.wake_at(),
            self.dressing.wake_at(),
            self.preys.wake_at(),
            self.tasks.wake_at(),
            self.imbuing.wake_at(),
            self.forge.wake_at(),
            self.destiny.wake_at(),
            self.masteries.wake_at(),
            self.rewards.wake_at(),
            self.vips.wake_at(),
        ];
        wakes.into_iter().flatten().min()
    }
}
