// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Which pictures show a thing: the variation of an item, and the body, the addons and the mount of a creature.

use kinetix_assets::{Appearance, Appearances, Flags, Look};
use kinetix_core::{Direction, Position};

use super::land::Creature;

/// The color of each liquid, by its number: nothing, water, mana, beer, oil, blood, slime, mud, lemonade, milk, wine,
/// health, urine, rum, fruit juice, coconut milk, tea, mead, ink, candy and chocolate.
const LIQUIDS: [u32; 21] = [0, 1, 7, 3, 3, 2, 4, 3, 5, 6, 7, 2, 5, 3, 5, 6, 3, 3, 8, 10, 9];

/// A thing and the variation of it that is seen.
#[derive(Clone, Copy)]
pub struct Figure<'a> {
    pub thing: &'a Appearance,
    pub look: Look,
    /// Lines of pictures over the first one, from below: the addons of an outfit.
    over: [Option<u32>; 2],
    /// What the mask is painted with, if it is an outfit.
    pub colors: Option<[u8; 4]>,
}

impl<'a> Figure<'a> {
    pub fn new(thing: &'a Appearance, look: Look) -> Self {
        Self { thing, look, over: [None; 2], colors: None }
    }

    /// An item, by what is with it on the tile.
    pub fn item(object: &'a Appearance, at: Position, hook: u32, amount: u8) -> Self {
        Self::new(object, look(object, at, hook, amount))
    }

    /// The same moment for the body and for what goes over it.
    pub fn looks(self, phase: u32) -> impl Iterator<Item = Look> {
        let look = Look { phase, ..self.look };
        std::iter::once(look).chain(self.over.into_iter().flatten().map(move |y| Look { y, ..look }))
    }

    /// Every sprite of a moment, with the masks.
    pub fn sprites(self, files: &Appearances, phase: u32) -> impl Iterator<Item = u32> {
        self.looks(phase)
            .flat_map(move |look| [Some(look), self.mask(look)])
            .flatten()
            .filter_map(move |look| files.sprite(self.thing, look))
    }

    pub fn mask(self, look: Look) -> Option<Look> {
        self.colors.map(|_| Look { layer: 1, ..look })
    }

    /// Who wears this, on foot and seen from the front.
    pub fn front(files: &'a Appearances, id: u16, colors: [u8; 4], worn: u8) -> Option<Self> {
        Self::turned(files, id, colors, worn, Direction::South)
    }

    /// The same, turned to another side.
    pub fn turned(files: &'a Appearances, id: u16, colors: [u8; 4], worn: u8, to: Direction) -> Option<Self> {
        let thing = files.outfit(id)?;
        let look = Look { x: to as u32, ..Look::default() };
        let over = addons(thing, worn, to);
        Some(Self { thing, look, over, colors: (thing.layers > 1).then_some(colors) })
    }

    fn outfit(thing: &'a Appearance, creature: &Creature, colors: [u8; 4]) -> Self {
        let look = Look { x: creature.direction as u32, ..Look::default() };
        Self { thing, look, over: [None; 2], colors: (thing.layers > 1).then_some(colors) }
    }
}

/// A creature, from below: the mount and who is on it. Each one standing and, if it has feet, walking.
#[derive(Clone, Copy)]
pub struct Body<'a> {
    pub still: Figure<'a>,
    pub walking: Option<Figure<'a>>,
}

/// What a creature looks like, which may be an item.
pub fn bodies<'a>(files: &'a Appearances, creature: &Creature, at: Position) -> [Option<Body<'a>>; 2] {
    if creature.outfit == 0 {
        let item = files.object(creature.item).map(|object| Figure::item(object, at, 0, 1));
        return [None, item.map(|still| Body { still, walking: None })];
    }
    let body = |id, dress: &dyn Fn(Figure<'a>) -> Figure<'a>, colors| {
        let still = dress(Figure::outfit(files.outfit(id)?, creature, colors));
        // Both are the same outfit, and the file only says once how it is.
        let walking = files.walker(id).map(|thing| Figure { thing, ..still });
        Some(Body { still, walking })
    };
    let mount = body(creature.mount, &|figure| figure, creature.mount_colors).filter(|_| creature.mount != 0);
    let dress = |mut figure: Figure<'a>| {
        figure.look.z = u32::from(creature.mount != 0);
        figure.over = addons(figure.thing, creature.addons, creature.direction);
        figure
    };
    [mount, body(creature.outfit, &dress, creature.colors)]
}

/// The lines of the addons that it wears, from below. Some outfits have the second one below on some sides.
fn addons(thing: &Appearance, worn: u8, direction: Direction) -> [Option<u32>; 2] {
    let has = |addon: u8| (worn & 1 << (addon - 1) != 0 && addon < thing.height).then(|| addon.into());
    let swap = Flags::SWAPS_ADDONS.get(direction as usize).is_some_and(|&flag| thing.flags.has(flag));
    if swap { [has(2), has(1)] } else { [has(1), has(2)] }
}

/// Everything a creature may look like soon: standing, walking and, for the player, turned to any side.
pub fn figures<'a>(
    files: &'a Appearances,
    creature: &Creature,
    at: Position,
) -> impl Iterator<Item = Figure<'a>> + use<'a> {
    let creature = *creature;
    let sides = if creature.is_own { 4 } else { 1 };
    let turned = Direction::ALL.into_iter().cycle().skip(creature.direction as usize).take(sides);
    turned
        .flat_map(move |direction| bodies(files, &Creature { direction, ..creature }, at))
        .flatten()
        .flat_map(|body| [Some(body.still), body.walking])
        .flatten()
}

/// The side of the wall on this tile, which things that hang turn to.
pub fn hook<'a>(things: impl Iterator<Item = &'a Appearance>) -> u32 {
    things.fold(0, |hook, object| match object.flags {
        flags if flags.has(Flags::HOOK_SOUTH) => 1,
        flags if flags.has(Flags::HOOK_EAST) => 2,
        _ => hook,
    })
}

fn look(object: &Appearance, at: Position, hook: u32, amount: u8) -> Look {
    match object.flags {
        flags if flags.has(Flags::COUNTED) => pile(object, amount),
        flags if flags.has(Flags::LIQUID) => {
            let color = LIQUIDS.get(usize::from(amount)).copied().unwrap_or(0);
            Look { x: color % 4, y: color / 4, ..Look::default() }
        }
        flags if flags.has(Flags::HANGS) => Look { x: hook, ..Look::default() },
        _ => Look { x: at.x.into(), y: at.y.into(), z: at.z.into(), ..Look::default() },
    }
}

/// Things that come in piles have a picture for one, two, three, four, five, ten, 25 and fifty.
fn pile(object: &Appearance, amount: u8) -> Look {
    if (object.width, object.height) != (4, 2) {
        return Look::default();
    }
    let size = [2, 3, 4, 5, 10, 25, 50].iter().take_while(|&&least| amount >= least).count() as u32;
    Look { x: size % 4, y: size / 4, ..Look::default() }
}

/// The picture of the feet after some time walking.
// ASSUMED(15.40): the pace is the one of the OTClient, still to be compared with the official client.
pub fn foot(time: u64, takes: u64, phases: u32) -> u32 {
    (time / foot_takes(takes, phases) % u64::from(phases.max(1))) as u32
}

/// How long who walks stays in the same phase.
pub fn foot_takes(takes: u64, phases: u32) -> u64 {
    let phases = u64::from(phases.max(1));
    if phases > 2 { (takes * 3 / (phases * 2)).clamp(30, 80) } else { (takes / phases).clamp(20, 205) }
}

#[cfg(test)]
pub mod tests;
