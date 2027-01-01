// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_core::ItemParts;

use crate::flags::Flags;
use crate::trade::Traders;
use crate::wire::{Field, Fields};
use crate::{AssetError, Catalog, Market, Trade};

type Result<T> = std::result::Result<T, &'static str>;

/// What one click does with a thing, when the mouse chooses by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FirstAction {
    #[default]
    None,
    Look,
    Use,
    Open,
    /// Walks to it.
    Walk,
}

/// How an animation goes on after its last picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Runs {
    #[default]
    Endless,
    /// It comes back picture by picture.
    Back,
    /// It is seen this many times.
    // ASSUMED(15.40): the few objects that have it go on without an end, until each one has its own clock.
    Times(u16),
}

/// Whether something can be written on a thing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Writing {
    #[default]
    Never,
    /// Only while it is empty.
    Once,
    Always,
}

/// How a thing is drawn. The lists of sprites of all things are together, in [`Appearances`].
#[derive(Debug, Clone, Copy, Default)]
pub struct Appearance {
    pub flags: Flags,
    /// What the server says about it, if it is an item.
    pub parts: ItemParts,
    pub first_action: FirstAction,
    pub writing: Writing,
    /// Pixels to the left and up.
    pub shift: (u16, u16),
    /// Pixels that what comes above is raised.
    pub elevation: u16,
    /// How slow it is to walk on, if it is a ground.
    pub slowness: u16,
    /// Tiles that its light reaches, and the number of the color.
    pub light: (u8, u8),
    /// The number of its color on the small map. Zero when it is not on it.
    pub map_color: u8,
    /// The object that this one is while nobody wears it. Zero when it is always the same.
    pub unworn: u16,
    first_sprite: u32,
    sprites: u32,
    first_phase: u32,
    /// Pictures of the animation; one when it does not move.
    pub phases: u16,
    runs: Runs,
    /// Variations by position, or directions and addons for creatures.
    pub width: u8,
    pub height: u8,
    pub depth: u8,
    pub layers: u8,
}

/// Which variation of a thing is wanted. Larger numbers start again from the first.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Look {
    pub x: u32,
    pub y: u32,
    pub z: u32,
    pub phase: u32,
    /// Of an outfit, 1 is the mask that says where each color goes. A layer that does not exist has no sprite.
    pub layer: u32,
}

/// What every object and creature looks like.
#[derive(Debug, Default)]
pub struct Appearances {
    objects: Vec<Appearance>,
    outfits: Vec<Appearance>,
    /// What appears for a moment over a tile.
    effects: Vec<Appearance>,
    /// What flies from a tile to another.
    missiles: Vec<Appearance>,
    /// The same creatures while they walk.
    walkers: Vec<Appearance>,
    sprites: Vec<u32>,
    /// Moment, in milliseconds from the start of the animation, when each phase ends.
    phase_ends: Vec<u32>,
    /// The names of the objects, one after the other.
    names: String,
    /// Which object has each one, and where the name begins.
    named: Vec<(u16, u32)>,
    /// What shopkeepers pay and ask, only of the objects that they trade.
    traded: Vec<(u16, Trade)>,
    traders: Traders,
}

impl Appearances {
    pub fn open(catalog: &Catalog) -> std::result::Result<Self, AssetError> {
        let path = catalog.appearances();
        let failed = |reason: String| AssetError::File { path: path.clone(), reason };
        let bytes = std::fs::read(&path).map_err(|error| failed(error.to_string()))?;
        Self::read(&bytes).map_err(|reason| failed(reason.into()))
    }

    pub fn read(bytes: &[u8]) -> Result<Self> {
        let mut all = Self::default();
        let mut fields = Fields::new(bytes);
        while let Some((number, field)) = fields.next_field()? {
            if !matches!(number, 1..=4) {
                continue;
            }
            let (id, still, walking) = all.appearance(field.message()?)?;
            if number == 1 {
                all.take_name(id, field.message()?)?;
                // As with the names, one that cannot be read is no reason to have no map.
                let trade = Trade::read(id, field.message()?, &mut all.traders).unwrap_or_default();
                if trade != Trade::default() {
                    all.traded.push((id, trade));
                }
            }
            let list = match number {
                1 => &mut all.objects,
                2 => &mut all.outfits,
                3 => &mut all.effects,
                _ => &mut all.missiles,
            };
            put(list, id, still);
            if number == 2 && walking.sprites > 0 {
                put(&mut all.walkers, id, walking);
            }
        }
        all.named.sort_unstable();
        all.traded.sort_unstable_by_key(|(object, _)| *object);
        all.traded.shrink_to_fit();
        all.traders.finish();
        all.names.shrink_to_fit();
        all.named.shrink_to_fit();
        all.objects.shrink_to_fit();
        all.effects.shrink_to_fit();
        all.missiles.shrink_to_fit();
        all.outfits.shrink_to_fit();
        all.walkers.shrink_to_fit();
        all.sprites.shrink_to_fit();
        all.phase_ends.shrink_to_fit();
        Ok(all)
    }

    /// `None` when the files have no such object.
    pub fn object(&self, id: u16) -> Option<&Appearance> {
        self.objects.get(usize::from(id)).filter(|object| object.sprites > 0)
    }

    /// What an object is called, in English and without an article. Empty for the ones without a name in the files.
    pub fn name(&self, id: u16) -> &str {
        let found = self.named.binary_search_by_key(&id, |(object, _)| *object).ok();
        let start = found.and_then(|found| self.named.get(found)).map(|(_, start)| *start as usize);
        start.and_then(|start| self.names.get(start..)?.split('\n').next()).unwrap_or_default()
    }

    /// What the shopkeepers of the game pay and ask for an object, and how the market knows it.
    pub fn trade(&self, id: u16) -> Trade {
        let found = self.traded.binary_search_by_key(&id, |(object, _)| *object).ok();
        found.and_then(|found| self.traded.get(found)).map(|(_, trade)| *trade).unwrap_or_default()
    }

    /// What some NPC buys or sells.
    pub fn traded(&self) -> impl Iterator<Item = u16> {
        self.traded.iter().filter(|(_, trade)| trade.pays > 0 || trade.asks > 0).map(|(object, _)| *object)
    }

    /// What the market trades.
    pub fn marketed(&self) -> impl Iterator<Item = (u16, Market)> {
        self.traded.iter().filter_map(|(object, trade)| Some((*object, trade.market?)))
    }

    /// Who buys something from the players.
    pub fn buyers(&self) -> &[String] {
        self.traders.names()
    }

    pub fn is_bought_by(&self, object: u16, buyer: &str) -> bool {
        self.traders.buys(buyer, object)
    }

    /// Whether an object becomes another one when it is put on, as the rings whose time only passes then.
    pub fn changes_when_worn(&self, id: u16) -> bool {
        id > 0 && self.objects().any(|object| object.unworn == id)
    }

    pub fn effect(&self, id: u16) -> Option<&Appearance> {
        self.effects.get(usize::from(id)).filter(|effect| effect.sprites > 0)
    }

    pub fn missile(&self, id: u16) -> Option<&Appearance> {
        self.missiles.get(usize::from(id)).filter(|missile| missile.sprites > 0)
    }

    pub fn outfit(&self, id: u16) -> Option<&Appearance> {
        self.outfits.get(usize::from(id)).filter(|outfit| outfit.sprites > 0)
    }

    /// The creature while it walks. `None` when it only slides.
    pub fn walker(&self, id: u16) -> Option<&Appearance> {
        self.walkers.get(usize::from(id)).filter(|walker| walker.sprites > 0)
    }

    pub fn objects(&self) -> impl Iterator<Item = &Appearance> {
        self.objects.iter().filter(|object| object.sprites > 0)
    }

    pub fn sprite(&self, of: &Appearance, look: Look) -> Option<u32> {
        let [width, height, depth, layers] = [of.width, of.height, of.depth, of.layers].map(u32::from);
        let index = look.phase % u32::from(of.phases);
        let index = index * depth + look.z % depth;
        let index = index * height + look.y % height;
        let index = (index * width + look.x % width) * layers + look.layer;
        let id = *self.sprites.get((of.first_sprite + index) as usize)?;
        (look.layer < layers && index < of.sprites && id > 0).then_some(id)
    }

    /// The phase of the animation at a moment and how many milliseconds it still lasts. `None` when it does not move.
    pub fn phase(&self, of: &Appearance, milliseconds: u64) -> Option<(u32, u32)> {
        if of.phases < 2 {
            return None;
        }
        let start = of.first_phase as usize;
        let ends = self.phase_ends.get(start..start + usize::from(of.phases))?;
        let whole = u64::from(*ends.last()?);
        let mut now = milliseconds % whole;
        if of.runs == Runs::Back
            && let [first, .., last, _] = *ends
        {
            // The pictures between the first and the last are seen again on the way back.
            now = milliseconds % (whole + u64::from(last - first));
            if let Some(back) = now.checked_sub(whole) {
                let now = last - 1 - back as u32;
                let phase = ends.partition_point(|&end| end <= now);
                return Some((phase as u32, now + 1 - ends.get(phase.checked_sub(1)?)?));
            }
        }
        let now = now as u32;
        let phase = ends.partition_point(|&end| end <= now);
        Some((phase as u32, ends.get(phase)? - now))
    }

    /// Milliseconds that something that appears for a moment is seen. `None` when it stays until it is taken away.
    // ASSUMED(15.40): the few effects without animation also stay.
    pub fn lasts(&self, of: &Appearance) -> Option<u64> {
        let last = (of.first_phase as usize + usize::from(of.phases)).checked_sub(1)?;
        let Runs::Times(times) = of.runs else { return None };
        Some(u64::from(*self.phase_ends.get(last)?) * u64::from(times))
    }

    fn take_name(&mut self, id: u16, mut fields: Fields<'_>) -> Result<()> {
        while let Some((number, field)) = fields.next_field()? {
            if number == 4 {
                // A name that cannot be read is no reason to have no map.
                let name = field.text().unwrap_or_default();
                self.named.push((id, u32::try_from(self.names.len()).map_err(|_| "too many names")?));
                self.names.extend([name.lines().next().unwrap_or_default(), "\n"]);
            }
        }
        Ok(())
    }

    fn appearance(&mut self, mut fields: Fields<'_>) -> Result<(u16, Appearance, Appearance)> {
        let mut id = None;
        let mut appearance = Appearance::default();
        let mut walking = Appearance::default();
        while let Some((number, field)) = fields.next_field()? {
            match number {
                1 => id = Some(field.small()?),
                2 => {
                    let mut group = field.message()?;
                    let mut kind = STILL;
                    while let Some((number, field)) = group.next_field()? {
                        match number {
                            1 => kind = field.number()?,
                            3 if kind == WALKING && walking.sprites == 0 => {
                                self.sprites_of(&mut walking, field.message()?)?;
                            }
                            3 if appearance.sprites == 0 => self.sprites_of(&mut appearance, field.message()?)?,
                            _ => {}
                        }
                    }
                }
                3 => flags(&mut appearance, field.message()?)?,
                _ => {}
            }
        }
        // Some creatures are always walking, and some files have only that.
        if appearance.sprites == 0 {
            let Appearance { flags, parts, first_action, shift, elevation, .. } = appearance;
            appearance = Appearance { flags, parts, first_action, shift, elevation, ..walking };
        }
        walking.shift = appearance.shift;
        Ok((id.ok_or("something has no number")?, appearance, walking))
    }

    fn sprites_of(&mut self, appearance: &mut Appearance, mut fields: Fields<'_>) -> Result<()> {
        let first_sprite = self.sprites.len();
        let first_phase = self.phase_ends.len();
        let mut pattern = [1_u8; 4];
        while let Some((number, field)) = fields.next_field()? {
            match number {
                1..=4 => {
                    if let Some(size) = pattern.get_mut(number as usize - 1) {
                        *size = field.small::<u8>()?.max(1);
                    }
                }
                5 => field.numbers(&mut self.sprites)?,
                6 => appearance.runs = self.animation(field.message()?)?,
                _ => {}
            }
        }
        let size = |from: usize, to: usize| u32::try_from(to - from).map_err(|_| "too many sprites");
        [appearance.width, appearance.height, appearance.depth, appearance.layers] = pattern;
        appearance.first_sprite = size(0, first_sprite)?;
        appearance.sprites = size(first_sprite, self.sprites.len())?;
        appearance.first_phase = size(0, first_phase)?;
        appearance.phases =
            u16::try_from(self.phase_ends.len() - first_phase).map_err(|_| "an animation is too long")?.max(1);
        Ok(())
    }

    fn animation(&mut self, mut fields: Fields<'_>) -> Result<Runs> {
        let (mut end, mut kind, mut times) = (0_u32, Runs::Endless, 1_u32);
        while let Some((number, field)) = fields.next_field()? {
            match number {
                4 => {
                    kind = match field.number() {
                        Ok(0) => Runs::Endless,
                        Ok(_) => Runs::Times(1),
                        // Less than zero, which is written as a number that is too large.
                        Err(_) => Runs::Back,
                    }
                }
                5 => times = field.number()?,
                _ => {}
            }
            if number != 6 {
                continue;
            }
            let mut limits = [0_u32; 2];
            let mut phase = field.message()?;
            while let Some((number, field)) = phase.next_field()? {
                match number {
                    1 => limits[0] = field.number()?,
                    2 => limits[1] = field.number()?,
                    _ => {}
                }
            }
            // ASSUMED(15.40): the client draws a time between the two; until things have their own clock, the middle.
            let time = (limits[0] / 2 + limits[1] / 2).max(1);
            end = end.checked_add(time).ok_or("an animation is too long")?;
            self.phase_ends.push(end);
        }
        Ok(match kind {
            Runs::Times(_) => Runs::Times(times.clamp(1, u16::MAX.into()) as u16),
            _ => kind,
        })
    }
}

/// Groups of sprites of a creature. Objects have only the first.
const STILL: u32 = 0;
const WALKING: u32 = 1;

fn put(list: &mut Vec<Appearance>, id: u16, appearance: Appearance) {
    if list.len() <= usize::from(id) {
        list.resize(usize::from(id) + 1, Appearance::default());
    }
    if let Some(place) = list.get_mut(usize::from(id)) {
        *place = appearance;
    }
}

fn parts(number: u32) -> ItemParts {
    match number {
        5 => ItemParts::CONTAINER,
        6 | 12 | 19 => ItemParts::AMOUNT,
        46 => ItemParts::PODIUM,
        53 => ItemParts::CHARGES,
        54..=56 => ItemParts::TIME,
        57 => ItemParts::PACKED,
        _ => ItemParts::default(),
    }
}

fn flags(appearance: &mut Appearance, mut fields: Fields<'_>) -> Result<()> {
    let pair = |field: Field<'_>| -> Result<(u16, u16)> {
        let mut fields = field.message()?;
        let mut pair = (0, 0);
        while let Some((number, field)) = fields.next_field()? {
            match number {
                1 => pair.0 = field.small()?,
                2 => pair.1 = field.small()?,
                _ => {}
            }
        }
        Ok(pair)
    };
    while let Some((number, field)) = fields.next_field()? {
        let flag = match number {
            1 => {
                appearance.slowness = pair(field)?.0;
                Flags::GROUND
            }
            10 | 11 => {
                appearance.writing = if number == 10 { Writing::Always } else { Writing::Once };
                continue;
            }
            21 => match pair(field)?.0 {
                1 => Flags::HOOK_SOUTH,
                2 => Flags::HOOK_EAST,
                _ => Flags::default(),
            },
            23 => {
                let (level, color) = pair(field)?;
                appearance.light = (level.min(255) as u8, color.min(255) as u8);
                continue;
            }
            26 => {
                appearance.shift = pair(field)?;
                continue;
            }
            27 => {
                appearance.elevation = pair(field)?.0;
                continue;
            }
            30 => {
                appearance.map_color = pair(field)?.0.min(255) as u8;
                continue;
            }
            35 => {
                appearance.first_action = match pair(field)?.0 {
                    1 => FirstAction::Look,
                    2 => FirstAction::Use,
                    3 => FirstAction::Open,
                    4 => FirstAction::Walk,
                    _ => FirstAction::None,
                };
                continue;
            }
            41 => {
                appearance.unworn = pair(field)?.0;
                continue;
            }
            48 => {
                if pair(field)?.0 > 0 {
                    appearance.parts = appearance.parts.with(ItemParts::TIER);
                }
                continue;
            }
            _ if field.is_true() => {
                appearance.parts = appearance.parts.with(parts(number));
                Flags::from_field(number)
            }
            _ => continue,
        };
        appearance.flags.0 |= flag.0;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(number: u8, inside: &[u8]) -> Vec<u8> {
        [&[number << 3 | 2, inside.len() as u8], inside].concat()
    }

    /// Object 100: ground raised 8 pixels, two variations across, two phases of 100 and 300 ms.
    fn file() -> Vec<u8> {
        let phases = [field(6, &[8, 100, 16, 100]), field(6, &[8, 0xac, 2, 16, 0xac, 2])].concat();
        let sprites = [vec![8, 2, 16, 1], field(6, &phases), vec![40, 11, 40, 12], field(5, &[13, 14])].concat();
        let flags = [
            field(1, &[8, 0x96, 1]),
            vec![0x78, 1],
            vec![0xda, 1, 2, 8, 8],
            vec![40, 1, 0x82, 3, 2, 8, 1],
            vec![0xba, 1, 5, 8, 6, 16, 0xce, 1],
            // Used with something, a pool, taken, and opened by one click.
            vec![72, 1, 96, 1, 0x90, 1, 1, 0x9a, 2, 2, 8, 3],
            // Another one while nobody wears it.
            vec![0xca, 2, 2, 8, 90],
            // Avoided, and with a color on the small map.
            vec![0x80, 1, 1, 0xf2, 1, 3, 8, 210, 1],
        ]
        .concat();
        field(1, &[vec![8, 100], field(2, &field(3, &sprites)), field(3, &flags), field(4, b"wall")].concat())
    }

    #[test]
    fn variations_phases_and_flags_are_read() {
        let all = Appearances::read(&file()).unwrap();
        let object = all.object(100).unwrap();
        assert!(
            object.flags.has(Flags::GROUND) && object.flags.has(Flags::BLOCKS_SIGHT) && !object.flags.has(Flags::TOP)
        );
        assert!(
            [Flags::USED_WITH, Flags::POOL, Flags::LIQUID, Flags::TAKEN].into_iter().all(|flag| object.flags.has(flag))
        );
        assert!(!object.flags.has(Flags::USABLE) && object.first_action == FirstAction::Open);
        assert_eq!((object.elevation, object.slowness, object.light), (8, 150, (6, 206)));
        assert!(object.unworn == 90 && all.changes_when_worn(90) && !all.changes_when_worn(100));
        assert!(!all.changes_when_worn(0));
        assert!(object.flags.has(Flags::AVOIDED) && object.map_color == 210);
        assert_eq!(all.sprite(object, Look { layer: 1, ..Look::default() }), None);
        assert_eq!(object.parts, ItemParts::AMOUNT.with(ItemParts::CONTAINER).with(ItemParts::TIER));
        let sprite = |x, phase| all.sprite(object, Look { x, phase, ..Look::default() }).unwrap();
        assert_eq!([sprite(0, 0), sprite(1, 0), sprite(0, 1), sprite(3, 1)], [11, 12, 13, 14]);
        assert_eq!(
            [0, 99, 100, 399, 400].map(|at| all.phase(object, at).unwrap()),
            [(0, 100), (0, 1), (1, 300), (1, 1), (0, 100)]
        );
        assert_eq!((all.name(100), all.name(99)), ("wall", ""));
        assert!(all.object(99).is_none() && all.object(101).is_none() && all.outfit(100).is_none());
    }

    #[test]
    fn what_appears_for_a_moment_ends_with_its_animation() {
        let phase = field(6, &[8, 100, 16, 100]);
        let thing = |kind, more: &[u8]| {
            let animation = field(6, &[more, &phase, &phase].concat());
            field(kind, &[vec![8, 9], field(2, &field(3, &[animation, vec![40, 1, 40, 2]].concat()))].concat())
        };
        let read = |more: &[u8]| Appearances::read(&[thing(3, more), thing(4, &[])].concat()).unwrap();
        let lasts = |more: &[u8]| {
            let all = read(more);
            assert!(all.missile(9).is_some() && all.missile(8).is_none());
            all.lasts(all.effect(9).unwrap())
        };
        assert_eq!([lasts(&[32, 1, 40, 3]), lasts(&[32, 1]), lasts(&[32, 0, 40, 3])], [Some(600), Some(200), None]);
    }

    #[test]
    fn some_animations_come_back_by_the_same_way() {
        let back = [&[32][..], &[255; 9], &[1]].concat();
        let phases = [50, 100, 30, 20].map(|time| field(6, &[8, time, 16, time])).concat();
        let sprites = [field(6, &[back, phases].concat()), vec![40, 1, 40, 2, 40, 3, 40, 4]].concat();
        let all = Appearances::read(&field(3, &[vec![8, 9], field(2, &field(3, &sprites))].concat())).unwrap();
        let effect = all.effect(9).unwrap();
        let seen = [0, 50, 179, 180, 199, 200, 229, 230, 329, 330].map(|at| all.phase(effect, at).unwrap());
        let way = [(0, 50), (1, 100), (2, 1), (3, 20), (3, 1), (2, 30), (2, 1), (1, 100), (1, 1), (0, 50)];
        assert_eq!((seen, all.lasts(effect)), (way, None));
    }

    #[test]
    fn a_file_cut_or_changed_anywhere_never_stops_the_client() {
        let good = file();
        for at in 0..good.len() {
            let _ = Appearances::read(&good[..at]);
            for byte in 0..=255 {
                let mut bad = good.clone();
                bad[at] = byte;
                let Ok(all) = Appearances::read(&bad) else { continue };
                for object in all.objects() {
                    all.phase(object, 12345);
                    all.sprite(object, Look { x: 7, y: 7, z: 7, phase: 7, layer: 1 });
                }
            }
        }
    }
}
