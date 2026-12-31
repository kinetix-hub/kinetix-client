// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What each number of a sound is: which files it can be, how high and how loud, and what plays in each place.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::AssetError;
use crate::wire::{Field, Fields};

/// Steps from which a thing is heard when its file does not say.
/// ASSUMED(15.40): as in the OTClient.
const REACH: u32 = 8;

#[derive(Deserialize)]
struct Entry {
    #[serde(rename = "type")]
    kind: String,
    file: String,
}

/// What a sound is about. The player chooses which ones are heard, and how loud.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SoundKind {
    #[default]
    Unknown,
    SpellAttack,
    SpellHealing,
    SpellSupport,
    Weapon,
    CreatureNoise,
    CreatureDeath,
    CreatureAttack,
    Ambience,
    Food,
    MovedItem,
    Event,
    Interface,
    /// Someone writes only to the player, who has no tab for it.
    Whispered,
    ChatLine,
    Party,
    Vip,
    Raid,
    GameMessage,
    Spell,
}

impl SoundKind {
    /// In the order of the file.
    const ALL: [Self; 20] = [
        Self::Unknown,
        Self::SpellAttack,
        Self::SpellHealing,
        Self::SpellSupport,
        Self::Weapon,
        Self::CreatureNoise,
        Self::CreatureDeath,
        Self::CreatureAttack,
        Self::Ambience,
        Self::Food,
        Self::MovedItem,
        Self::Event,
        Self::Interface,
        Self::Whispered,
        Self::ChatLine,
        Self::Party,
        Self::Vip,
        Self::Raid,
        Self::GameMessage,
        Self::Spell,
    ];
}

/// One of the numbers that the server and the client ask for.
#[derive(Debug, Clone, PartialEq)]
pub struct SoundEffect {
    pub kind: SoundKind,
    /// From and to how high it is, where 1 is as in the file.
    pub pitch: (f32, f32),
    /// From and to how loud it is, up to 1.
    pub volume: (f32, f32),
    /// The files that it can be.
    pub files: Vec<u32>,
}

/// What is heard in a place: one sound that goes on, and others that come now and then.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ambience {
    pub file: u32,
    /// The number of each and about how many seconds are between two.
    pub effects: Vec<(u32, u32)>,
}

/// What some things of the map sound like, such as a fire or a waterfall.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ThingSound {
    /// How many there have to be for each file, from the least.
    pub files: Vec<(u32, u32)>,
    /// In steps.
    pub reach: u32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MusicKind {
    /// Waits for the one before it to end.
    #[default]
    Common,
    /// Begins at once.
    Immediate,
    /// The one of the login.
    Title,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Music {
    pub file: u32,
    pub kind: MusicKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SoundFile {
    name: Box<str>,
    is_long: bool,
}

/// Everything that can be heard.
#[derive(Debug, Default)]
pub struct Sounds {
    folder: PathBuf,
    files: HashMap<u32, SoundFile>,
    effects: HashMap<u32, SoundEffect>,
    ambiences: HashMap<u32, Ambience>,
    things: Vec<ThingSound>,
    /// Which of the things above each kind of item is.
    by_item: HashMap<u16, Vec<usize>>,
    musics: HashMap<u32, Music>,
}

impl Sounds {
    /// Reads what `catalog-sound.json` says of the sounds in the folder.
    pub fn open(folder: &Path) -> Result<Self, AssetError> {
        let failed = |path: &Path, reason: String| AssetError::File { path: path.to_owned(), reason };
        let catalog = folder.join("catalog-sound.json");
        let text = std::fs::read(&catalog).map_err(|error| failed(&catalog, error.to_string()))?;
        let name = Self::listed(&text).map_err(|reason| failed(&catalog, reason))?;
        let path = folder.join(name);
        let bytes = std::fs::read(&path).map_err(|error| failed(&path, error.to_string()))?;
        let read = Self::read(&bytes).map_err(|reason| failed(&path, reason.to_owned()))?;
        Ok(Self { folder: folder.to_owned(), ..read })
    }

    /// The name of the file that has the sounds.
    fn listed(text: &[u8]) -> Result<String, String> {
        let entries: Vec<Entry> = serde_json::from_slice(text).map_err(|error| error.to_string())?;
        let entry = entries.into_iter().find(|entry| entry.kind == "sounds").ok_or("it has no sounds")?;
        if !is_plain(&entry.file) {
            return Err(format!("'{}' is not the name of a file of this folder", entry.file));
        }
        Ok(entry.file)
    }

    pub fn read(bytes: &[u8]) -> Result<Self, &'static str> {
        let mut new = Self::default();
        let mut fields = Fields::new(bytes);
        while let Some((number, field)) = fields.next_field()? {
            match number {
                1 => new.add_file(field.message()?)?,
                2 => {
                    let (id, effect) = effect(field.message()?)?;
                    new.effects.insert(id, effect);
                }
                3 => {
                    let (id, ambience) = ambience(field.message()?)?;
                    new.ambiences.insert(id, ambience);
                }
                4 => new.add_thing(field.message()?)?,
                5 => {
                    let (id, music) = music(field.message()?)?;
                    new.musics.insert(id, music);
                }
                _ => {}
            }
        }
        Ok(new)
    }

    fn add_file(&mut self, mut fields: Fields<'_>) -> Result<(), &'static str> {
        let (mut id, mut name, mut is_long) = (0, "", false);
        while let Some((number, field)) = fields.next_field()? {
            match number {
                1 => id = field.number()?,
                2 => name = field.text()?,
                4 => is_long = field.is_true(),
                _ => {}
            }
        }
        if !is_plain(name) {
            return Err("a sound is not the name of a file of this folder");
        }
        self.files.insert(id, SoundFile { name: name.into(), is_long });
        Ok(())
    }

    fn add_thing(&mut self, mut fields: Fields<'_>) -> Result<(), &'static str> {
        let (mut thing, mut items) = (ThingSound { files: Vec::new(), reach: REACH }, Vec::new());
        while let Some((number, field)) = fields.next_field()? {
            match number {
                2 => field.numbers(&mut items)?,
                3 => thing.files.push(pair(field.message()?)?),
                4 => thing.reach = field.number()?,
                _ => {}
            }
        }
        thing.files.sort_unstable();
        for item in items {
            let item = u16::try_from(item).map_err(|_| "an item has a number that is too large")?;
            self.by_item.entry(item).or_default().push(self.things.len());
        }
        self.things.push(thing);
        Ok(())
    }

    /// Where a file is, and whether it is too long to be kept whole in the memory.
    pub fn file(&self, id: u32) -> Option<(PathBuf, bool)> {
        self.files.get(&id).map(|file| (self.folder.join(&*file.name), file.is_long))
    }

    pub fn effect(&self, id: u32) -> Option<&SoundEffect> {
        self.effects.get(&id)
    }

    pub fn ambience(&self, id: u32) -> Option<&Ambience> {
        self.ambiences.get(&id)
    }

    /// What an item sounds like, as numbers for `thing`.
    pub fn things_of(&self, item: u16) -> &[usize] {
        self.by_item.get(&item).map_or(&[], Vec::as_slice)
    }

    pub fn thing(&self, index: usize) -> Option<&ThingSound> {
        self.things.get(index)
    }

    pub fn music(&self, id: u32) -> Option<Music> {
        self.musics.get(&id).copied()
    }

    /// The music of the login.
    pub fn title(&self) -> Option<u32> {
        self.musics.iter().filter(|(_, music)| music.kind == MusicKind::Title).map(|(id, _)| *id).min()
    }

    /// How many files, numbers, places and pieces of music there are.
    pub fn counts(&self) -> [usize; 4] {
        [self.files.len(), self.effects.len(), self.ambiences.len(), self.musics.len()]
    }
}

fn is_plain(name: &str) -> bool {
    !name.is_empty() && !name.contains(['/', '\\', ':']) && !name.contains("..")
}

fn pair(mut fields: Fields<'_>) -> Result<(u32, u32), &'static str> {
    let mut pair = (0, 0);
    while let Some((number, field)) = fields.next_field()? {
        match number {
            1 => pair.0 = field.number()?,
            2 => pair.1 = field.number()?,
            _ => {}
        }
    }
    Ok(pair)
}

/// The least and the most of something, where a strange number becomes the usual one.
fn range(field: Field<'_>, most: f32) -> Result<(f32, f32), &'static str> {
    let mut range = (1.0, 1.0);
    let mut fields = field.message()?;
    while let Some((number, field)) = fields.next_field()? {
        let value = field.float()?;
        let value = if value.is_finite() { value.clamp(0.0, most) } else { 1.0 };
        match number {
            1 => range.0 = value,
            2 => range.1 = value,
            _ => {}
        }
    }
    Ok((range.0.min(range.1), range.0.max(range.1)))
}

fn effect(mut fields: Fields<'_>) -> Result<(u32, SoundEffect), &'static str> {
    const HIGHEST: f32 = 4.0;
    let mut id = 0;
    let mut effect = SoundEffect { kind: SoundKind::Unknown, pitch: (1.0, 1.0), volume: (1.0, 1.0), files: Vec::new() };
    while let Some((number, field)) = fields.next_field()? {
        match number {
            1 => id = field.number()?,
            2 => {
                let kind = usize::try_from(field.number()?).ok();
                effect.kind = kind.and_then(|kind| SoundKind::ALL.get(kind)).copied().unwrap_or_default();
            }
            3 => effect.pitch = range(field, HIGHEST)?,
            4 => effect.volume = range(field, 1.0)?,
            // One file, or some of which one is chosen each time.
            5 | 6 => {
                let mut fields = field.message()?;
                while let Some((number, field)) = fields.next_field()? {
                    if number == 1 {
                        field.numbers(&mut effect.files)?;
                    }
                }
            }
            _ => {}
        }
    }
    Ok((id, effect))
}

fn ambience(mut fields: Fields<'_>) -> Result<(u32, Ambience), &'static str> {
    let (mut id, mut ambience) = (0, Ambience::default());
    while let Some((number, field)) = fields.next_field()? {
        match number {
            1 => id = field.number()?,
            2 => ambience.file = field.number()?,
            3 => ambience.effects.push(pair(field.message()?)?),
            _ => {}
        }
    }
    Ok((id, ambience))
}

fn music(mut fields: Fields<'_>) -> Result<(u32, Music), &'static str> {
    let (mut id, mut music) = (0, Music { file: 0, kind: MusicKind::Common });
    while let Some((number, field)) = fields.next_field()? {
        match number {
            1 => id = field.number()?,
            2 => music.file = field.number()?,
            3 => {
                music.kind = match field.number()? {
                    2 => MusicKind::Immediate,
                    3 => MusicKind::Title,
                    _ => MusicKind::Common,
                }
            }
            _ => {}
        }
    }
    Ok((id, music))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A group of fields: which one it is, its size and what is in it.
    fn group(number: u8, parts: &[&[u8]]) -> Vec<u8> {
        let inside = parts.concat();
        [&[number << 3 | 2, u8::try_from(inside.len()).unwrap()], &inside[..]].concat()
    }

    fn floats(number: u8, least: f32, most: f32) -> Vec<u8> {
        group(number, &[&[0x0D], &least.to_le_bytes(), &[0x15], &most.to_le_bytes()])
    }

    #[test]
    fn everything_of_a_sound_is_read() {
        let bytes = [
            group(1, &[&[0x08, 5], &group(2, &[b"a.ogg"]), &[0x20, 1]]),
            group(
                2,
                &[&[0x08, 9, 0x10, 8], &floats(3, 0.5, 1.5), &floats(4, 9.0, f32::NAN), &group(6, &[&[8, 5, 8, 6]])],
            ),
            group(3, &[&[0x08, 23, 0x10, 5], &group(3, &[&[0x08, 9, 0x10, 60]])]),
            group(4, &[&[0x10, 7], &group(3, &[&[0x08, 5, 0x10, 6]]), &group(3, &[&[0x08, 1, 0x10, 5]]), &[0x20, 3]]),
            group(4, &[&[0x10, 7]]),
            group(5, &[&[0x08, 7, 0x10, 5, 0x18, 3]]),
            group(5, &[&[0x08, 8, 0x10, 5, 0x18, 1]]),
        ];
        let sounds = Sounds::read(&bytes.concat()).unwrap();
        assert_eq!(sounds.file(5), Some((PathBuf::from("a.ogg"), true)));
        let effect =
            SoundEffect { kind: SoundKind::Ambience, pitch: (0.5, 1.5), volume: (1.0, 1.0), files: vec![5, 6] };
        assert_eq!(sounds.effect(9), Some(&effect));
        assert_eq!(sounds.ambience(23), Some(&Ambience { file: 5, effects: vec![(9, 60)] }));
        assert_eq!(sounds.things_of(7), [0, 1]);
        assert_eq!(sounds.thing(0), Some(&ThingSound { files: vec![(1, 5), (5, 6)], reach: 3 }));
        assert_eq!(sounds.thing(1).map(|thing| thing.reach), Some(REACH));
        assert_eq!((sounds.title(), sounds.things_of(8)), (Some(7), &[][..]));
        assert_eq!(sounds.counts(), [1, 1, 1, 2]);
    }

    #[test]
    fn bad_files_are_refused() {
        assert!(Sounds::read(&group(1, &[&[0x08, 5], &group(2, &[b"../a.ogg"])])).is_err());
        assert!(Sounds::read(&group(1, &[&[0x08, 5]])).is_err());
        assert!(Sounds::read(&[0x0A, 9, 1]).is_err());
        assert!(Sounds::listed(br#"[{"type":"sounds","file":"C:a.dat"}]"#).is_err());
        assert!(Sounds::listed(br#"[{"type":"other","file":"a.dat"}]"#).is_err());
        assert!(Sounds::listed(b"[").is_err());
        assert_eq!(Sounds::listed(br#"[{"type":"sounds","file":"a.dat"}]"#).unwrap(), "a.dat");
    }
}
