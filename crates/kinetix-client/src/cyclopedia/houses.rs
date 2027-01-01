// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The houses of the world: which ones are free, who lives in the others and what can be done with them.

mod deed;
mod listing;
mod reasons;
mod shown;

use std::collections::HashMap;
use std::time::{Duration, Instant};

use kinetix_protocol::{HouseLimits, HouseListing, HouseNews, HouseOutcome, HouseRequest, HouseState, Message, Order};
use kinetix_ui::Value;

use super::{CHOICE, put, take};
use crate::game::Game;
use crate::stage::Stage;
use deed::{Deed, Form, Money};
use listing::{Filter, GUILDHALLS, SORTS, STATES, is_mine};

pub const DATA: &str = "cyclopedia.houses";
const QUESTION: &str = "house-question";
const ANSWER: &str = "house-answer";
/// Much more than there are, so that a wrong server does not fill the memory.
const MOST: usize = 20_000;
/// The gold of the character and the one of its guild, which are only numbers.
const BANK: u8 = 0;
const GUILD_BANK: u8 = 2;
/// How often the time that is left of the auctions is written again. In the last hour the seconds are seen.
const SLOW: Duration = Duration::from_secs(30);
const FAST: Duration = Duration::from_secs(1);
const HOUR: u32 = 3600;

/// What the list was made from.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Given {
    filter: Filter,
    language: String,
}

#[derive(Default)]
pub struct Houses {
    limits: HouseLimits,
    told: HashMap<u32, HouseListing>,
    filter: Filter,
    given: Option<Given>,
    rows: Vec<u32>,
    chosen: Option<u32>,
    form: Option<Deed>,
    /// What waits for the player to agree.
    asked: Option<HouseRequest>,
    outcome: Option<HouseOutcome>,
    /// Something new was told.
    is_stale: bool,
    tick_at: Option<Instant>,
}

fn choice(name: &str) -> String {
    format!("{CHOICE}.houses.{name}")
}

fn data(name: &str) -> String {
    format!("{DATA}.{name}")
}

fn names(names: impl IntoIterator<Item = impl Into<Value>>) -> Value {
    Value::List(names.into_iter().map(Into::into).collect())
}

impl Houses {
    pub fn hear(&mut self, message: &Message) {
        let Message::Houses(news) = message else { return };
        match &**news {
            HouseNews::Limits(limits) => self.limits = limits.clone(),
            HouseNews::Listed(all) => {
                // Who only hears of its own houses hears of all of them.
                if all.iter().all(is_mine) {
                    self.told.retain(|_, listing| !is_mine(listing));
                }
                if self.told.len() + all.len() > MOST {
                    self.told.clear();
                }
                self.told.extend(all.iter().take(MOST).map(|listing| (listing.house, listing.clone())));
            }
            HouseNews::Done(outcome) => self.outcome = Some(*outcome),
        }
        self.is_stale = true;
    }

    /// The page is no longer seen. What was looked for is still there the next time.
    pub fn leave(&mut self, stage: &mut Stage) {
        if self.given.take().is_none() {
            return;
        }
        (self.form, self.asked, self.outcome, self.chosen, self.tick_at) = (None, None, None, None, None);
        for window in [QUESTION, ANSWER] {
            stage.close(window);
            stage.change(window, Value::Nil);
        }
        stage.change(DATA, Value::Nil);
        stage.change(&format!("{CHOICE}.houses"), Value::Nil);
    }

    pub fn wake_at(&self) -> Option<Instant> {
        self.tick_at
    }

    fn begin(&self, game: &Game, stage: &mut Stage) {
        let mut towns: Vec<&str> =
            game.houses.iter().map(|house| &*house.town).filter(|town| !town.is_empty()).collect();
        towns.sort_unstable_by(|one, other| listing::natural(one, other));
        towns.dedup();
        stage.change(&data("towns"), names([""].into_iter().chain(towns)));
        stage.change(&data("states"), names(STATES));
        stage.change(&data("sorts"), names(SORTS));
        let Filter { town, state, sort, kind } = &self.filter;
        for (name, chosen) in [("town", town), ("state", state), ("sort", sort), ("kind", kind)] {
            stage.change(&choice(name), chosen.as_str().into());
        }
    }

    /// `wanted` is a house that another window asked for, and `now` the seconds since 1970.
    pub fn update(
        &mut self,
        tick: Instant,
        now: u32,
        wanted: Option<u32>,
        game: &Game,
        stage: &mut Stage,
    ) -> Vec<Order> {
        let mut requests = Vec::new();
        if let Some(house) = wanted.and_then(|wanted| game.houses.find(wanted)) {
            let kind = if house.is_guildhall { GUILDHALLS } else { "houses" };
            self.filter = Filter { town: (*house.town).to_owned(), kind: kind.to_owned(), ..Filter::default() };
            self.begin(game, stage);
        }
        let is_first = self.given.is_none();
        if is_first {
            self.begin(game, stage);
        }
        let [town, state, sort, kind] = ["town", "state", "sort", "kind"].map(|name| stage.text(&choice(name)));
        let filter = Filter { town, state, sort, kind };
        let is_other_town = self.given.as_ref().is_none_or(|given| given.filter.town != filter.town);
        if take(stage, "houses.refreshes").is_some() || is_other_town {
            requests.push(HouseRequest::Show(filter.town.clone()));
        }
        self.filter = filter.clone();
        let given = Given { filter, language: stage.interface.language().to_owned() };
        let is_new = self.given.as_ref() != Some(&given);
        self.given = Some(given);
        let has_news = std::mem::take(&mut self.is_stale);
        let is_due = self.tick_at.is_some_and(|at| at <= tick);
        if is_new || has_news || is_due {
            self.list(tick, now, game, stage);
        }
        self.choose(wanted, is_new || has_news, game, stage);
        requests.extend(self.act(now, game, stage));
        self.tell(game, stage);
        requests.into_iter().map(Order::Houses).collect()
    }

    fn list(&mut self, tick: Instant, now: u32, game: &Game, stage: &mut Stage) {
        let all = listing::listed(&self.filter, &game.houses, &self.told);
        self.rows = all.iter().map(|(house, _)| house.number).collect();
        let rows = all.iter().map(|entry| shown::row(*entry, now, &stage.interface)).collect();
        let ends = all.iter().filter_map(|(_, listing)| match &(*listing)?.state {
            HouseState::Auctioned { best, .. } => best.as_ref().map(|best| best.ends_at.saturating_sub(now)),
            _ => None,
        });
        let next = ends.filter(|left| *left > 0).min();
        self.tick_at = next.map(|left| tick + if left <= HOUR { FAST } else { SLOW });
        put(stage, &data("rows"), Value::List(rows));
    }

    fn choose(&mut self, wanted: Option<u32>, has_news: bool, game: &Game, stage: &mut Stage) {
        let chosen = wanted.or_else(|| stage.number(&choice("chosen")).map(|number| number as u32));
        let place = chosen.and_then(|chosen| self.rows.iter().position(|row| *row == chosen));
        let steps = take(stage, "houses.steps").and_then(|steps| steps.number()).filter(|_| self.form.is_none());
        let place = match (place, steps) {
            (Some(place), Some(steps)) => place.saturating_add_signed(steps as isize).min(self.rows.len() - 1),
            (place, _) => place.unwrap_or(0),
        };
        let chosen = self.rows.get(place).copied();
        put(stage, &choice("chosen"), chosen.map_or(Value::Nil, Value::from));
        let is_other = self.chosen != chosen;
        if is_other {
            self.chosen = chosen;
            stage.change(&choice("form"), Value::Nil);
        }
        if is_other || has_news {
            let house = chosen.and_then(|chosen| game.houses.find(chosen));
            let about =
                house.map(|house| shown::about((house, self.told.get(&house.number)), &self.limits, &stage.interface));
            put(stage, &data("about"), about.unwrap_or(Value::Nil));
            put(stage, &data("seen"), chosen.map_or(Value::Nil, Value::from));
        }
    }

    /// Fills in the form, and asks before anything is done.
    fn act(&mut self, now: u32, game: &Game, stage: &mut Stage) -> Option<HouseRequest> {
        let money = Money { bank: game.state.resource(BANK), guild: game.state.resource(GUILD_BANK) };
        let amount = |amount: u64| Value::Number(amount as f64);
        put(stage, &data("bank"), amount(money.bank));
        let guild = game.state.has_resource(GUILD_BANK).then(|| amount(money.guild));
        put(stage, &data("guild-bank"), guild.unwrap_or(Value::Nil));
        let house = self.chosen.and_then(|chosen| game.houses.find(chosen));
        let listing = self.chosen.and_then(|chosen| self.told.get(&chosen));
        let deed = Deed::named(&stage.text(&choice("form")));
        if self.form != deed {
            self.form = deed;
            if let Some(deed) = deed {
                deed::begin(deed, listing, now, stage);
            }
        }
        let acts = take(stage, "houses.acts").is_some();
        let form = deed.zip(house).map(|(deed, house)| Form::read(deed, house, listing, money, now, stage));
        put(stage, &data("form"), form.as_ref().map_or(Value::Nil, Form::shown));
        if let Some((form, house)) = form.zip(house).filter(|(form, _)| acts && form.can_be_sent()) {
            self.asked = Some(form.request(house.number));
            let text = form.question(house, listing, &stage.interface);
            stage.change(QUESTION, Value::map([("text", text.into())]));
            stage.open_window(QUESTION);
            return None;
        }
        let is_agreed = take(stage, "houses.agreed").is_some();
        if self.asked.is_none() || stage.interface.is_open(QUESTION) && !is_agreed {
            return None;
        }
        stage.close(QUESTION);
        let request = self.asked.take().filter(|_| is_agreed);
        if request.is_some() {
            stage.change(&choice("form"), Value::Nil);
            stage.change(&data("form"), Value::Nil);
            self.form = None;
        }
        request
    }

    /// What came of it.
    fn tell(&mut self, game: &Game, stage: &mut Stage) {
        let Some(outcome) = self.outcome.take() else { return };
        let Some(deed) = Deed::numbered(outcome.action) else { return };
        let name = deed.name();
        let tr = |key: String| stage.interface.translate(&key, &[]);
        let text = if outcome.refusal == 0 {
            let way = if outcome.is_outbid { "outbid" } else { name };
            tr(format!("houses.done.{way}"))
        } else {
            let is_guildhall = game.houses.find(outcome.house).is_some_and(|house| house.is_guildhall);
            let why = reasons::reason(deed, outcome.refusal, is_guildhall, &self.limits, &stage.interface);
            format!("{}\n{why}", tr(format!("houses.failed.{name}")))
        };
        stage.change(ANSWER, Value::map([("text", text.into())]));
        stage.open_window(ANSWER);
    }
}
