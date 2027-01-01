// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The numbers of the character, for the windows: life, mana, skills and what it does in a fight.

mod conditions;

use kinetix_protocol::{Boost, Player, Skill, Skills};
use kinetix_state::State;
use kinetix_ui::Value;
use toml::Value as Kind;

pub use self::conditions::is_under;
use crate::layouts::Layouts;
use crate::stage::Stage;

const BAR_WINDOW: &str = "status-bar";
const HIDDEN: &str = "layout.skills.hidden";
const PART: &str = "skills";
/// The conditions between the life and the mana, as the compact style of the official client.
const COMPACT: &str = "layout.status-bar.compact";
const BAR_PART: &str = "status-bar";
/// What the player can hide in the window of the skills: a bar, or one of the groups at the end.
const CAN_HIDE: [&str; 14] = [
    "level",
    "stamina",
    "offline-training",
    "magic",
    "fist",
    "club",
    "sword",
    "axe",
    "distance",
    "shielding",
    "fishing",
    "offence",
    "defence",
    "misc",
];
/// In the order in which the server tells them, after the magic.
const SKILLS: [&str; 7] = ["fist", "club", "sword", "axe", "distance", "shielding", "fishing"];
/// By the number that the server gives them.
pub const ELEMENTS: [&str; 11] =
    ["physical", "fire", "earth", "energy", "ice", "holy", "death", "healing", "drowning", "life-drain", "mana-drain"];
/// In minutes. Over the first there is more experience, for premium accounts; under the second there is less.
const RESTED: u16 = 39 * 60;
const TIRED: u16 = 14 * 60;
const MOST_STAMINA: u16 = 42 * 60;
const MOST_TRAINING: u16 = 12 * 60;

#[derive(Default)]
pub struct Character {
    /// What the windows have now.
    given: Option<(Player, Skills, u16)>,
    hidden: Vec<&'static str>,
    conditions: Vec<&'static str>,
    is_compact: bool,
}

impl Character {
    /// Shows what this player wants to see.
    pub fn open(&mut self, stage: &mut Stage, layouts: &Layouts) {
        let read = layouts.read(PART);
        let names = read.as_ref().and_then(Kind::as_array).into_iter().flatten().filter_map(Kind::as_str);
        let names: Vec<_> = names.collect();
        self.hidden = CAN_HIDE.into_iter().filter(|name| names.contains(name)).collect();
        let hidden = self.hidden.iter().map(|name| ((*name).to_owned(), Value::Bool(true)));
        stage.change(HIDDEN, Value::Map(hidden.collect()));
        self.is_compact = layouts.read(BAR_PART).and_then(|kept| kept.as_bool()).unwrap_or(false);
        stage.change(COMPACT, Value::Bool(self.is_compact));
        self.follow_choice(stage);
    }

    /// The player may not want the bars over the map.
    fn follow_choice(&self, stage: &mut Stage) {
        match stage.choices.status_bar {
            wanted if wanted == stage.interface.is_open(BAR_WINDOW) => {}
            true => stage.open_window(BAR_WINDOW),
            false => stage.close(BAR_WINDOW),
        }
    }

    /// Nothing of who played stays for the next character.
    pub fn close(&mut self, stage: &mut Stage) {
        stage.close(BAR_WINDOW);
        stage.change("player", Value::Nil);
        *self = Self::default();
    }

    /// Tells the windows what changed, and remembers what the player hid.
    pub fn update(&mut self, state: &State, stage: &mut Stage, layouts: &Layouts) {
        self.follow_choice(stage);
        let own = state.greeting().and_then(|greeting| state.creatures().get(greeting.player));
        let (player, skills) = (state.player(), state.skills());
        let speed = own.map_or(player.base_speed, |own| own.speed);
        let is_new =
            |(known, abilities, pace): &(Player, Skills, u16)| known != player || abilities != skills || *pace != speed;
        if self.given.as_ref().is_none_or(is_new) {
            for (name, value) in numbers(player, skills, speed) {
                stage.change(&format!("player.{name}"), value);
            }
            self.given = Some((*player, skills.clone(), speed));
        }
        let conditions = conditions::names(state);
        if conditions != self.conditions {
            let shown = conditions.iter().map(|name| (*name).into()).collect();
            stage.change("player.conditions", Value::List(shown));
            self.conditions = conditions;
        }
        let is_compact = stage.is_true(COMPACT);
        if is_compact != self.is_compact {
            layouts.keep(BAR_PART, Some(Kind::Boolean(is_compact)));
            self.is_compact = is_compact;
        }
        let is_hidden = |name: &&str| stage.is_true(&format!("{HIDDEN}.{name}"));
        let hidden: Vec<_> = CAN_HIDE.into_iter().filter(is_hidden).collect();
        if hidden != self.hidden {
            layouts.keep(PART, Some(Kind::Array(hidden.iter().map(|name| (*name).into()).collect())));
            self.hidden = hidden;
        }
    }
}

pub fn numbers(player: &Player, skills: &Skills, speed: u16) -> Vec<(&'static str, Value)> {
    let number = |number: u32| Value::Number(number.into());
    let life = share(player.health, player.most_health);
    let (shield, most_shield) = player.mana_shield;
    let (capacity, most_capacity) = (player.free_capacity / 100, skills.capacity.0 / 100);
    let list = SKILLS.into_iter().zip(&skills.others).chain([("magic", &skills.magic)]);
    vec![
        ("level", number(player.level.into())),
        ("level-percent", hundredths(player.progress)),
        ("level-to-go", to_go(player.progress)),
        ("level-state", nearness(player.progress).into()),
        // Up to nine thousand million million, a number of the interface has every digit.
        ("experience", Value::Number(player.experience as f64)),
        ("rate", rate(player)),
        ("hit-points", number(player.health)),
        ("most-hit-points", number(player.most_health)),
        ("hit-points-percent", life.into()),
        ("hit-points-step", step(life).into()),
        ("mana", number(player.mana)),
        ("most-mana", number(player.most_mana)),
        ("mana-percent", share(player.mana, player.most_mana).into()),
        ("mana-shield", if most_shield > 0 { number(shield) } else { Value::Nil }),
        ("most-mana-shield", number(most_shield)),
        ("mana-shield-percent", share(shield, most_shield).into()),
        ("soul", number(player.soul.into())),
        ("capacity", number(capacity)),
        ("most-capacity", number(most_capacity)),
        (
            "capacity-change",
            match (capacity, skills.capacity) {
                (0, _) => "worse",
                (_, (all, own)) if all > own => "better",
                _ => "same",
            }
            .into(),
        ),
        ("speed", number(speed.into())),
        ("base-speed", number(player.base_speed.into())),
        ("speed-change", change(speed, player.base_speed).into()),
        ("food", time(player.food)),
        ("food-state", if player.food == 0 { "hungry" } else { "fed" }.into()),
        ("stamina", time(player.stamina)),
        ("stamina-percent", share(player.stamina.into(), MOST_STAMINA.into()).into()),
        ("stamina-state", stamina_state(player.stamina).into()),
        ("offline-training", time(player.offline_training)),
        ("offline-training-percent", share(player.offline_training.into(), MOST_TRAINING.into()).into()),
        ("skills", Value::Map(list.map(|(name, skill)| (name.to_owned(), skill_of(skill))).collect())),
        ("offence", offence(skills)),
        ("defence", defence(skills)),
        ("misc", misc(skills)),
    ]
}

fn skill_of(skill: &Skill) -> Value {
    // ASSUMED(15.40): compared without what loyalty adds, as the OTClient does.
    Value::map([
        ("level", u32::from(skill.level).into()),
        ("base", u32::from(skill.base).into()),
        ("percent", hundredths(skill.progress)),
        ("to-go", to_go(skill.progress)),
        ("state", nearness(skill.progress).into()),
        ("difference", f64::from(skill.level.abs_diff(skill.base)).into()),
        ("change", change(skill.level, skill.base).into()),
    ])
}

/// How much experience hunting gives, and why.
fn rate(player: &Player) -> Value {
    let rates = &player.rates;
    let parts = [rates.base, rates.low_level, rates.store.percent, rates.daily.percent, rates.calendar];
    let all = parts.into_iter().map(f64::from).sum::<f64>() * f64::from(rates.stamina) / 100.0;
    let boost = |boost: Boost| {
        let state = match boost {
            Boost { seconds: 0, .. } => "none",
            Boost { percent: 0, .. } => "paused",
            _ => "running",
        };
        let minutes = boost.seconds.div_ceil(60);
        Value::map([("percent", u32::from(boost.percent).into()), ("time", time(minutes)), ("state", state.into())])
    };
    let stamina = match rates.stamina {
        100 => "none",
        101.. => "bonus",
        _ => "malus",
    };
    let is_any = |percent: u16| if percent > 0 { "some" } else { "none" }.into();
    Value::map([
        ("percent", all.into()),
        ("change", if all == 0.0 { "short" } else { change_of(all, 100.0) }.into()),
        ("base", u32::from(rates.base).into()),
        ("low-level", u32::from(rates.low_level).into()),
        ("low-level-state", is_any(rates.low_level)),
        ("store", boost(rates.store)),
        ("is-sold", rates.is_sold.into()),
        ("daily", boost(rates.daily)),
        ("calendar", u32::from(rates.calendar).into()),
        ("calendar-state", is_any(rates.calendar)),
        ("stamina", (f64::from(rates.stamina) / 100.0).into()),
        ("stamina-state", stamina.into()),
    ])
}

/// A line of the three groups at the end of the window. What is nothing is not shown.
fn line(name: &str, value: f64, unit: &str) -> Option<Value> {
    (value != 0.0).then(|| {
        let sign = if value > 0.0 && !unit.is_empty() { "+" } else { "" };
        Value::map([
            ("id", name.into()),
            ("text", format!("skills.{name}").into()),
            ("hint", format!("skills.{name}-hint").into()),
            ("value", value.into()),
            ("sign", sign.into()),
            ("unit", unit.into()),
        ])
    })
}

fn part(name: &str, value: f64) -> Option<Value> {
    line(name, percent(value), "%")
}

/// The same line with something else in it.
fn with(line: Option<Value>, name: &str, value: Value) -> Option<Value> {
    line.map(|mut line| {
        if let Value::Map(parts) = &mut line {
            parts.insert(name.to_owned(), value);
        }
        line
    })
}

/// Without any line, the group is not there.
fn group(lines: impl IntoIterator<Item = Option<Value>>) -> Value {
    let lines: Vec<_> = lines.into_iter().flatten().collect();
    if lines.is_empty() { Value::Nil } else { Value::List(lines) }
}

pub fn element(number: u8) -> Value {
    ELEMENTS.get(usize::from(number)).map_or(Value::Nil, |name| (*name).into())
}

fn offence(skills: &Skills) -> Value {
    let critical = [("critical-chance", skills.critical_chance), ("critical-damage", skills.critical_damage)]
        .map(|(name, value)| with(part(name, value), "kind", "inner".into()));
    let has_critical = critical.iter().any(Option::is_some);
    let title = has_critical.then(|| {
        Value::map([
            ("id", "critical".into()),
            ("text", "skills.critical".into()),
            ("hint", "skills.critical-hint".into()),
        ])
    });
    let lines = [
        line("flat-bonus", skills.flat_bonus.into(), ""),
        with(line("attack", skills.attack.0.into(), ""), "element", element(skills.attack.1)),
        with(part("converted", skills.converted.0), "element", element(skills.converted.1)),
        part("life-leech", skills.life_leech),
        part("mana-leech", skills.mana_leech),
        title,
    ];
    group(lines.into_iter().chain(critical).chain([part("onslaught", skills.onslaught)]))
}

fn defence(skills: &Skills) -> Value {
    let resistances = skills.resistances.iter().map(|&(number, value)| {
        let Value::Text(name) = element(number) else { return None };
        let line = with(part("resistance", value), "text", format!("elements.{name}").into());
        with(line, "element", name.into())
    });
    let lines = [
        line("defense", skills.defense.into(), ""),
        line("armor", skills.armor.into(), ""),
        line("mantra", skills.mantra.into(), ""),
        part("mitigation", skills.mitigation),
        part("dodge", skills.dodge),
        line("reflection", skills.reflection.into(), ""),
    ];
    group(resistances.chain(lines))
}

fn misc(skills: &Skills) -> Value {
    group([
        part("momentum", skills.momentum),
        part("transcendence", skills.transcendence),
        part("amplification", skills.amplification),
    ])
}

/// How much of the whole there is, in percent.
fn share(part: u32, whole: u32) -> f64 {
    if whole == 0 { 0.0 } else { (f64::from(part) / f64::from(whole) * 100.0).min(100.0) }
}

/// The name of the color and of the image that a life has.
pub fn step(life: f64) -> &'static str {
    match life {
        ..4.0 => "4",
        ..10.0 => "10",
        ..30.0 => "30",
        ..60.0 => "60",
        ..95.0 => "95",
        _ => "100",
    }
}

fn change(now: u16, base: u16) -> &'static str {
    change_of(now.into(), base.into())
}

fn change_of(now: f64, base: f64) -> &'static str {
    match now.total_cmp(&base) {
        std::cmp::Ordering::Greater => "better",
        std::cmp::Ordering::Less => "worse",
        std::cmp::Ordering::Equal => "same",
    }
}

pub fn percent(part: f64) -> f64 {
    (part * 10_000.0).round() / 100.0
}

fn hundredths(number: u16) -> Value {
    (f64::from(number) / 100.0).into()
}

/// What is missing for the next one, in percent.
fn to_go(progress: u16) -> Value {
    hundredths(10_000_u16.saturating_sub(progress))
}

/// Whether what is missing is worth a number.
fn nearness(progress: u16) -> &'static str {
    if progress > 9_900 { "near" } else { "far" }
}

/// Minutes as hours, or seconds as minutes.
fn time(small: u16) -> Value {
    format!("{}:{:02}", small / 60, small % 60).into()
}

fn stamina_state(stamina: u16) -> &'static str {
    if stamina == 0 {
        "none"
    } else if stamina <= TIRED {
        "tired"
    } else if stamina <= RESTED {
        "normal"
    } else {
        "rested"
    }
}

#[cfg(test)]
mod tests;
