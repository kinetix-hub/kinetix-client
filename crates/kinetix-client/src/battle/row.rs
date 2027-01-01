// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! A creature as its line in the list shows it.

use kinetix_protocol::{Kind, Outfit};
use kinetix_state::{Creature, State};
use kinetix_ui::Value;

use crate::character::step;
use crate::fight::{Fight, Tone};
use crate::overhead::glow_name;

/// Around the picture, from the official `BattleListEntry.qml`.
const FRAME: u32 = 20;
/// Marks that there are images for.
const PARTY: std::ops::RangeInclusive<u8> = 1..=11;
const SKULLS: std::ops::RangeInclusive<u8> = 1..=6;
const GUILDS: std::ops::RangeInclusive<u8> = 1..=5;

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    number: u32,
    name: String,
    outfit: Outfit,
    health: u8,
    /// Only of the players in the list of the party.
    mana: Option<u8>,
    /// What it has left is not known, for being too far away.
    is_far: bool,
    frames: [Option<Tone>; 3],
    marks: Vec<String>,
    glow: &'static str,
    is_pointed: bool,
    /// Not on the screen.
    is_away: bool,
}

impl Row {
    pub fn new(number: u32, creature: &Creature, state: &State, fight: &Fight, time: u64, is_away: bool) -> Self {
        let own = state.greeting().map(|greeting| greeting.player);
        let mark = |group: &str, known: std::ops::RangeInclusive<u8>, number: u8| {
            known.contains(&number).then(|| format!("{group}-{number}"))
        };
        let servant = match creature.kind {
            Kind::Servant(owner) if Some(owner) == own => Some("servant-own".to_owned()),
            Kind::Servant(_) | Kind::ServantOfOther => Some("servant-other".to_owned()),
            _ => None,
        };
        // ASSUMED(15.40): in the order that they have over the creature.
        let marks = [
            mark("party", PARTY, creature.shield),
            mark("skull", SKULLS, creature.skull),
            servant,
            mark("guild", GUILDS, creature.emblem),
        ];
        Self {
            number,
            name: creature.name.clone(),
            outfit: creature.outfit,
            health: creature.health.min(100),
            mana: None,
            is_far: false,
            frames: fight.frames(number, creature.frame, time),
            marks: marks.into_iter().flatten().collect(),
            glow: glow_name(creature).unwrap_or("none"),
            is_pointed: fight.pointed() == Some(number),
            is_away,
        }
    }

    /// As the list of the party shows it, which has more than the others.
    pub fn in_party(self, creature: &Creature, is_party: bool) -> Self {
        let mana = (is_party && matches!(creature.kind, Kind::Player(_))).then(|| creature.mana.min(100));
        Self { mana, is_far: is_party && !creature.is_near, ..self }
    }

    pub fn value(&self) -> Value {
        // One inside of the other, around the picture.
        let frames = (0_u32..).zip(self.frames.iter().flatten()).map(|(at, [red, green, blue])| {
            let color = format!("#{red:02x}{green:02x}{blue:02x}");
            Value::map([("color", color.into()), ("at", at.into()), ("size", (FRAME - 2 * at).into())])
        });
        let state = match (self.is_pointed, self.is_away) {
            (true, _) => "pointed",
            (_, true) => "away",
            _ => "near",
        };
        // Whole when it is not known.
        let known = |left: u8| if self.is_far { 100 } else { u32::from(left) };
        Value::map([
            ("number", self.number.into()),
            ("name", self.name.clone().into()),
            ("look", look(&self.outfit)),
            ("life", known(self.health).into()),
            ("step", if self.is_far { "far" } else { step(self.health.into()) }.into()),
            ("mana", self.mana.map_or(Value::Nil, |mana| known(mana).into())),
            ("frames", Value::List(frames.collect())),
            ("marks", Value::List(self.marks.iter().map(|mark| mark.clone().into()).collect())),
            ("glow", self.glow.into()),
            ("state", state.into()),
        ])
    }
}

/// How an `item` of a window shows it. The mount is not in the list.
pub fn look(outfit: &Outfit) -> Value {
    let number = |number: u16| Value::from(u32::from(number));
    if outfit.look == 0 {
        return if outfit.item == 0 { Value::Nil } else { Value::map([("id", number(outfit.item))]) };
    }
    let colors = outfit.colors.map(|color| number(color.into()));
    Value::map([
        ("outfit", number(outfit.look)),
        ("colors", Value::List(colors.into())),
        ("addons", number(outfit.addons.into())),
    ])
}
