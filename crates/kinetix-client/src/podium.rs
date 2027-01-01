// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The window where the player chooses the creature, or the boss, that a podium shows.

#[cfg(test)]
mod tests;

use kinetix_assets::Races;
use kinetix_core::Direction;
use kinetix_protocol::{CreaturePodium, Message, Order, Outfit, WardrobeRequest};
use kinetix_ui::Value;

use crate::pictures::figures::Posed;
use crate::stage::Stage;

const WINDOW: &str = "podium";
/// What is shown.
const DATA: &str = "podium";
/// What the player chose or pressed.
const CHOICE: &str = "podium-choice";
/// The picture, which the window shows twice as large.
const PICTURE: &str = "podium-preview";
const SIZE: (u32, u32) = (159, 95);

pub struct Podiums {
    told: Option<CreaturePodium>,
    open: Option<Open>,
    /// The official client keeps it only until it is closed.
    shows_floor: bool,
}

struct Open {
    podium: CreaturePodium,
    /// Those that can be chosen, by their names.
    skins: Vec<Skinned>,
    search: String,
    /// The cards have to be made again.
    is_stale: bool,
}

struct Skinned {
    race: u16,
    name: String,
    outfit: Outfit,
}

impl Default for Podiums {
    fn default() -> Self {
        Self { told: None, open: None, shows_floor: true }
    }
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

impl Podiums {
    pub fn hear(&mut self, message: &Message) {
        if let Message::CreaturePodium(podium) = message {
            self.told = Some((**podium).clone());
        }
    }

    pub fn close(&mut self, stage: &mut Stage) {
        self.leave(stage);
        self.told = None;
    }

    fn leave(&mut self, stage: &mut Stage) {
        self.open = None;
        stage.close(WINDOW);
        for path in [DATA, CHOICE] {
            stage.change(path, Value::Nil);
        }
        if let Some(pictures) = &mut stage.pictures {
            pictures.figures.hide(PICTURE);
        }
    }

    /// Returns what to ask the server for.
    pub fn update(&mut self, races: &Races, stage: &mut Stage) -> Option<Order> {
        if let Some(podium) = self.told.take() {
            self.begin(podium, races, stage);
        }
        let open = self.open.as_mut()?;
        if !stage.interface.is_open(WINDOW) {
            self.leave(stage);
            return None;
        }
        let pressed = take(stage, "press").map(|pressed| pressed.to_string()).unwrap_or_default();
        open.choose(stage);
        match pressed.as_str() {
            "left" => open.podium.direction = turned(open.podium.direction, false),
            "right" => open.podium.direction = turned(open.podium.direction, true),
            "ok" if open.can_be_confirmed() => {
                let order = open.order();
                self.leave(stage);
                return Some(order);
            }
            _ => {}
        }
        self.shows_floor = stage.is_true(&format!("{CHOICE}.floor"));
        open.show(self.shows_floor, stage);
        None
    }

    fn begin(&mut self, podium: CreaturePodium, races: &Races, stage: &mut Stage) {
        let known = |race: u16| {
            let known = races.find(race)?;
            let item = if known.outfit == 0 { known.item } else { 0 };
            let (look, colors, addons) = (known.outfit, known.colors, known.addons);
            Some((known.name.to_string(), Outfit { look, item, colors, addons, ..Outfit::default() }))
        };
        // One that the files do not have could not be seen.
        let skinned = |skin: &kinetix_protocol::Skin| {
            let (name, outfit) = skin.own.clone().or_else(|| known(skin.race))?;
            Some(Skinned { race: skin.race, name, outfit })
        };
        let mut skins: Vec<Skinned> = podium.skins.iter().filter_map(skinned).collect();
        skins.sort_by_cached_key(|skin| skin.name.clone());
        for (name, value) in [
            ("creature", Value::from(podium.shows_creature)),
            ("podium", podium.shows_podium.into()),
            ("floor", self.shows_floor.into()),
            ("search", "".into()),
        ] {
            stage.change(&format!("{CHOICE}.{name}"), value);
        }
        self.open = Some(Open { podium, skins, search: String::new(), is_stale: true });
        stage.open_window(WINDOW);
    }
}

const SIDES: [Direction; 4] = [Direction::South, Direction::East, Direction::North, Direction::West];

fn turned(direction: Direction, to_right: bool) -> Direction {
    let at = SIDES.iter().position(|side| *side == direction).unwrap_or_default();
    let next = (at + if to_right { 1 } else { SIDES.len() - 1 }) % SIDES.len();
    SIDES.get(next).copied().unwrap_or_default()
}

impl Open {
    /// Reads what the player changed in the window.
    fn choose(&mut self, stage: &mut Stage) {
        self.podium.shows_creature = stage.is_true(&format!("{CHOICE}.creature"));
        self.podium.shows_podium = stage.is_true(&format!("{CHOICE}.podium"));
        let picked = take(stage, "pick").and_then(|race| race.number()).unwrap_or_default();
        if let Some(skin) = self.skins.iter().find(|skin| f64::from(skin.race) == picked) {
            (self.podium.race, self.podium.outfit) = (skin.race, skin.outfit);
            self.is_stale = true;
        }
        let search = stage.text(&format!("{CHOICE}.search")).to_lowercase();
        if search != self.search {
            self.search = search;
            self.is_stale = true;
        }
    }

    /// Something has to be seen. Who looks like a thing is not enough, as in the official window.
    fn can_be_confirmed(&self) -> bool {
        self.podium.shows_podium || (self.podium.shows_creature && self.podium.outfit.look > 0)
    }

    fn order(&self) -> Order {
        let CreaturePodium { race, at, id, stack, direction, shows_podium, shows_creature, .. } = self.podium;
        Order::Wardrobe(WardrobeRequest::ShowCreature { race, at, id, stack, direction, shows_podium, shows_creature })
    }

    fn show(&mut self, shows_floor: bool, stage: &mut Stage) {
        let podium = &self.podium;
        if let Some(pictures) = &mut stage.pictures {
            let posed = Posed {
                outfit: if podium.shows_creature { podium.outfit } else { Outfit::default() },
                direction: podium.direction,
                has_floor: shows_floor,
                podium: if podium.shows_podium { podium.id } else { 0 },
                ..Posed::default()
            };
            pictures.figures.show(PICTURE, SIZE, posed);
        }
        let can_confirm = Value::Bool(self.can_be_confirmed());
        if stage.value("podium.can-confirm") != can_confirm {
            stage.change("podium.can-confirm", can_confirm);
        }
        if !std::mem::take(&mut self.is_stale) {
            return;
        }
        let is_seen = |skin: &&Skinned| skin.name.to_lowercase().contains(&self.search);
        let card = |skin: &Skinned| {
            let is_chosen = (skin.race, skin.outfit.look) == (self.podium.race, self.podium.outfit.look);
            Value::map([
                ("race", u32::from(skin.race).into()),
                ("name", skin.name.as_str().into()),
                ("look", look(skin.outfit)),
                ("is-chosen", is_chosen.into()),
            ])
        };
        let cards = self.skins.iter().filter(is_seen).map(card).collect();
        stage.change("podium.cards", Value::List(cards));
        stage.change("podium.picture", PICTURE.into());
    }
}

fn look(outfit: Outfit) -> Value {
    if outfit.look == 0 {
        return Value::map([("id", u32::from(outfit.item).into())]);
    }
    Value::map([
        ("outfit", u32::from(outfit.look).into()),
        ("colors", Value::List(outfit.colors.map(|color| u32::from(color).into()).into())),
        ("addons", u32::from(outfit.addons).into()),
    ])
}
