// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Reads the files of the game: which files exist, what each thing looks like, its sprites and what is heard. Knows
//! nothing about the screen.

mod achievements;
mod appearances;
mod catalog;
mod error;
mod flags;
mod houses;
mod loader;
mod previews;
mod proficiencies;
mod quests;
mod races;
mod sheet;
mod sounds;
mod spells;
mod trade;
pub mod wire;
mod world;

pub use achievements::{Achievement, Achievements};
pub use appearances::{Appearance, Appearances, FirstAction, Look, Writing};
pub use catalog::Catalog;
pub use error::AssetError;
pub use flags::Flags;
pub use houses::{Blueprint, Blueprints, Furniture, House, Houses};
pub use loader::{Loaded, SpriteLoader};
pub use previews::{Deed, Preview, Previews};
pub use proficiencies::{Perk, Proficiencies, Tree};
pub use quests::QuestNames;
pub use races::{Race, Races};
pub use sheet::Sprite;
pub use sounds::{Ambience, Music, MusicKind, SoundEffect, SoundKind, Sounds, ThingSound};
pub use spells::{Parameter, Rune, Scale, Source, Spell, SpellGroup, Spells, Vocation};
pub use trade::{Deal, Market, Trade, Training};
pub use world::{Ground, Mask, Person, Picture, Piece, Region, WorldMap};
