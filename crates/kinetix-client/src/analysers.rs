// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the analysers show: what a hunt gives, what it costs, and how hard everyone hits.
//!
//! The server only tells each thing that happens. All the sums are made here, as in the official client.

mod choices;
mod drops;
mod figures;
mod gains;
mod growth;
mod hits;
mod hunt;
mod received;
mod recent;
mod shown;

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use kinetix_assets::{Appearances, Flags};
use kinetix_protocol::{Hunted, MOST_PRICES, Message, Order, PartyHunt};
use kinetix_script::{Analyser, AnalyserStep};
use kinetix_state::State;
use kinetix_ui::Value;

use self::choices::Choices;
use self::drops::Drops;
use self::gains::Gains;
use self::growth::Gained;
use self::hits::Hits;
use self::hunt::Hunt;
use self::received::Received;
use self::shown::Timetable;
pub use self::shown::is_in_party;
use crate::layouts::Layouts;
use crate::prices::Prices;
use crate::stage::Stage;

const DATA: &str = "analysers";
/// Where the greatest hit and the greatest healing of a character are kept.
const RECORDS: &str = "records";
const FOLDER: &str = "hunts";
/// The window that asks for what the player wants to reach.
const TARGET: &str = "analyser-target";
/// More things than are found between two times that the window is drawn.
const MOST_FOUND: usize = 10_000;
/// The element of a hit without any other.
const PHYSICAL: u8 = 0;

/// The greatest ones that the character ever did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Records {
    damage: u32,
    healing: u32,
}

pub struct Analysers {
    start: Instant,
    hunt: Hunt,
    loot: Gains,
    supplies: Gains,
    damage: Hits,
    healing: Hits,
    received: Received,
    drops: Drops,
    raw: Gained,
    gained: Gained,
    party: Option<PartyHunt>,
    /// The hunt of a party does not always come with them.
    names: BTreeMap<u32, String>,
    /// The change of the prices that the sums were made with.
    prices_seen: u32,
    records: Records,
    kept_records: Records,
    choices: Choices,
    timetable: Timetable,
    /// What was found, until the files of the game say whether it has a number.
    found: Vec<(u64, Hunted)>,
    /// Something was told since the last time that it was shown.
    is_running: bool,
}

impl Default for Analysers {
    fn default() -> Self {
        Self {
            start: Instant::now(),
            hunt: Hunt::default(),
            loot: Gains::default(),
            supplies: Gains::default(),
            damage: Hits::default(),
            healing: Hits::default(),
            received: Received::default(),
            drops: Drops::default(),
            raw: Gained::default(),
            gained: Gained::default(),
            party: None,
            names: BTreeMap::new(),
            prices_seen: 0,
            records: Records::default(),
            kept_records: Records::default(),
            choices: Choices::default(),
            timetable: Timetable::default(),
            found: Vec::new(),
            is_running: false,
        }
    }
}

impl Analysers {
    /// Shows what this player wants to see.
    pub fn open(&mut self, stage: &mut Stage, layouts: &Layouts) {
        self.choices = Choices::open(stage, layouts);
        let kept = layouts.read_own(RECORDS);
        let record = |name: &str| {
            let kept = kept.as_ref().and_then(|kept| kept.get(name)?.as_integer());
            kept.and_then(|kept| u32::try_from(kept).ok()).unwrap_or_default()
        };
        self.kept_records = Records { damage: record("damage"), healing: record("healing") };
        self.records.damage = self.records.damage.max(self.kept_records.damage);
        self.records.healing = self.records.healing.max(self.kept_records.healing);
        self.drops = Drops::open(layouts);
        self.timetable.everything();
    }

    /// Nothing of who played stays for the next character.
    pub fn close(&mut self, stage: &mut Stage) {
        stage.close(TARGET);
        stage.change(DATA, Value::Nil);
        *self = Self::default();
    }

    fn milliseconds(&self, now: Instant) -> u64 {
        now.saturating_duration_since(self.start).as_millis() as u64
    }

    pub fn hear(&mut self, message: &Message, now: Instant) {
        let now = self.milliseconds(now);
        let second = now / 1000;
        match message {
            Message::Hunted(what @ (Hunted::Looted { .. } | Hunted::Killed { .. }))
                if self.found.len() < MOST_FOUND =>
            {
                self.found.push((now, what.clone()));
            }
            Message::Hunted(what) => self.add(now, what),
            Message::Experience { raw, total } => {
                self.hunt.grow(now, *raw, *total);
                self.raw.add(second, *raw);
                self.gained.add(second, *total);
            }
            Message::MarketPrices(_) => self.timetable.soon(),
            Message::PartyHunt(party) => {
                self.learn_party(party);
                self.timetable.soon();
            }
            _ => return,
        }
        self.is_running = true;
    }

    fn add(&mut self, now: u64, what: &Hunted) {
        let second = now / 1000;
        self.hunt.hear(now, what);
        match what {
            Hunted::Healed(amount) => {
                // Healing has no kinds in the message, so all of it is of one.
                self.healing.add(now, PHYSICAL, *amount);
                self.records.healing = self.records.healing.max(*amount);
            }
            Hunted::Dealt { physical, other, element } => {
                self.damage.add(now, PHYSICAL, *physical);
                self.damage.add(now, *element, *other);
                self.records.damage = self.records.damage.max(physical.saturating_add(*other));
            }
            Hunted::Taken { amount, element, from } => self.received.add(second, *element, *amount, from),
            Hunted::Used(item) => self.supplies.add(second, *item, 1),
            Hunted::Looted { item, .. } => self.loot.add(second, item.id, item.amount.max(1).into()),
            Hunted::Killed { .. } => {}
        }
    }

    fn learn_party(&mut self, party: &PartyHunt) {
        let mut party = party.clone();
        let mut names = BTreeMap::new();
        for hunter in &mut party.hunters {
            match self.names.remove(&hunter.number) {
                Some(known) if hunter.name.is_empty() => hunter.name = known,
                _ => {}
            }
            names.insert(hunter.number, hunter.name.clone());
        }
        self.names = names;
        self.party = Some(party);
    }

    /// What the player has to read about what creatures left.
    pub fn update(
        &mut self,
        now: Instant,
        state: &State,
        files: &Appearances,
        stage: &mut Stage,
        layouts: &Layouts,
    ) -> Vec<String> {
        let mut told = Vec::new();
        let prices_seen = std::mem::replace(&mut self.prices_seen, stage.prices.changes);
        if self.choices.follow(stage, layouts) || prices_seen != self.prices_seen {
            self.timetable.everything();
        }
        for (then, mut what) in std::mem::take(&mut self.found) {
            // For the others it says which liquid they have.
            if let Hunted::Looted { item, .. } = &mut what
                && !files.object(item.id).is_some_and(|object| object.flags.has(Flags::COUNTED))
            {
                item.amount = 1;
            }
            if let Hunted::Killed { name, look, left } = &what {
                told.extend(self.drops.hear(
                    (name, look, left),
                    seconds(),
                    state.standing().has_premium,
                    stage,
                    layouts,
                ));
            }
            self.add(then, &what);
        }
        let now = self.milliseconds(now);
        if self.records != self.kept_records && !self.timetable.is_early(now) {
            let kept = [("damage", self.records.damage), ("healing", self.records.healing)];
            let kept = kept.into_iter().map(|(name, record)| (name.to_owned(), i64::from(record).into())).collect();
            layouts.keep_own(RECORDS, Some(toml::Value::Table(kept)));
            self.kept_records = self.records;
        }
        self.drops.update(seconds(), stage, layouts);
        self::shown::show_buttons(stage);
        self.show(now, state, files, stage);
        told
    }

    /// When the numbers have to be made again. Nothing changes before the first one comes.
    pub fn wake_at(&self) -> Option<Instant> {
        self.is_running.then(|| self.start + Duration::from_millis(self.timetable.next()))
    }

    /// What the server has to be told, and what the player has to read.
    pub fn obey(
        &mut self,
        step: AnalyserStep,
        state: &State,
        stage: &Stage,
        layouts: &Layouts,
    ) -> (Vec<Order>, Option<String>) {
        self.timetable.everything();
        match step {
            AnalyserStep::Reset(analyser) => self.reset(analyser),
            AnalyserStep::ForgetRecords => self.records = Records::default(),
            AnalyserStep::ResetParty if self::shown::leads(state) => return (vec![Order::ResetPartyHunt], None),
            // Only the last one, of a party that the character already left.
            AnalyserStep::ResetParty if !self::shown::is_in_party(state) => self.party = None,
            AnalyserStep::ResetParty => {}
            AnalyserStep::PriceByLeader(is_by_leader) => {
                if !self::shown::leads(state) {
                    return (Vec::new(), None);
                }
                let prices = is_by_leader.then(|| Order::TellPrices(self.own_prices(&stage.prices)));
                return (prices.into_iter().chain([Order::PriceByLeader(is_by_leader)]).collect(), None);
            }
            AnalyserStep::SaveHunt { as_json } => return (Vec::new(), Some(self.save(as_json, stage, layouts))),
        }
        (Vec::new(), None)
    }

    fn reset(&mut self, analyser: Analyser) {
        match analyser {
            Analyser::Hunt => self.hunt = Hunt::default(),
            Analyser::Loot => self.loot.reset(),
            Analyser::Supplies => self.supplies.reset(),
            Analyser::Impact => (self.damage, self.healing) = Default::default(),
            Analyser::Received => self.received = Received::default(),
            Analyser::Experience => (self.raw, self.gained) = Default::default(),
        }
    }

    /// What was found and used counts first, and then what is worth the most: not everything fits.
    // ASSUMED(15.40): what is not worth its loot value, as a potion, goes with what it costs.
    fn own_prices(&self, prices: &Prices) -> Vec<(u16, u64)> {
        let mut known: Vec<u16> = self.loot.items().chain(self.supplies.items()).collect();
        known.sort_unstable();
        known.dedup();
        let price = |item: u16| (item, prices.of_loot(item).max(prices.of_supply(item)));
        let mut others: Vec<_> = prices.files.traded().map(price).collect();
        others.retain(|(item, price)| *price > 0 && known.binary_search(item).is_err());
        others.sort_unstable_by_key(|(_, price)| std::cmp::Reverse(*price));
        let mut prices: Vec<_> = known.into_iter().map(price).filter(|(_, price)| *price > 0).chain(others).collect();
        prices.truncate(MOST_PRICES);
        prices
    }

    /// Says where the file is.
    fn save(&self, as_json: bool, stage: &Stage, layouts: &Layouts) -> String {
        let now = self.milliseconds(Instant::now());
        let totals = self.hunt.totals(&stage.prices);
        let (kind, text) = match as_json {
            true => ("json", self.hunt.json(&totals, now)),
            false => ("txt", self.hunt.text(&totals, now)),
        };
        let folder = layouts.shared().and_then(|shared| shared.folder()).map(|folder| folder.join(FOLDER));
        let written = folder.ok_or_else(|| std::io::Error::other("there is no folder")).and_then(|folder| {
            std::fs::create_dir_all(&folder)?;
            let at = jiff::Zoned::now().strftime("%Y-%m-%d_%H-%M-%S").to_string();
            let file = folder.join(format!("Hunting_Session_{at}.{kind}"));
            std::fs::write(&file, text)?;
            Ok(file)
        });
        match written {
            Ok(file) => {
                let file = file.display().to_string();
                stage.interface.translate("analysers.hunt.saved", &[("file", file.into())])
            }
            Err(error) => {
                eprintln!("the hunt could not be saved: {error}");
                stage.interface.translate("analysers.hunt.not-saved", &[])
            }
        }
    }
}

/// Since 1970.
fn seconds() -> i64 {
    jiff::Timestamp::now().as_second()
}

#[cfg(test)]
mod tests;
