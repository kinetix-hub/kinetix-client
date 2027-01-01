// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The looks that the player keeps with a name, and how they go to another client: as the official one writes them.

use kinetix_protocol::Outfit;
use serde_json::{Map, Value as Json, json};
use toml::{Table, Value as Kind};

use super::choice::known;

/// The window shows a picture of each one.
pub const MOST: usize = 50;
pub const MOST_LETTERS: usize = 32;
const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
/// Much more than one of these needs.
const MOST_COPIED: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Preset {
    pub name: String,
    /// With the mount, also of who walks.
    pub outfit: Outfit,
    pub familiar: u16,
}

/// What can be taken from the clipboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Copied {
    All(Preset),
    Colors([u8; 4]),
}

impl Preset {
    pub fn kept(&self) -> Kind {
        let number = |number: u16| Kind::Integer(number.into());
        let colors = |colors: [u8; 4]| Kind::Array(colors.map(|color| number(color.into())).into());
        Kind::Table(Table::from_iter(
            [
                ("name", Kind::String(self.name.clone())),
                ("outfit", number(self.outfit.look)),
                ("colors", colors(self.outfit.colors)),
                ("addons", number(self.outfit.addons.into())),
                ("mount", number(self.outfit.mount)),
                ("mount-colors", colors(self.outfit.mount_colors)),
                ("familiar", number(self.familiar)),
            ]
            .map(|(name, value)| (name.to_owned(), value)),
        ))
    }

    /// What is missing or wrong in the file counts as nothing.
    pub fn read(kept: &Kind) -> Self {
        let number = |name: &str| kept.get(name).and_then(Kind::as_integer).and_then(|it| it.try_into().ok());
        let colors = |name: &str| {
            let given = kept.get(name).and_then(Kind::as_array).into_iter().flatten();
            let mut given = given.map(|color| color.as_integer().and_then(|it| it.try_into().ok()).unwrap_or(0));
            known([(); 4].map(|()| given.next().unwrap_or(0)))
        };
        let name = kept.get("name").and_then(Kind::as_str).unwrap_or_default();
        Self {
            name: name.chars().take(MOST_LETTERS).collect(),
            outfit: Outfit {
                look: number("outfit").unwrap_or(0),
                colors: colors("colors"),
                addons: number("addons").unwrap_or(0) as u8 & 3,
                mount: number("mount").unwrap_or(0),
                mount_colors: colors("mount-colors"),
                item: 0,
            },
            familiar: number("familiar").unwrap_or(0),
        }
    }

    pub fn copied(&self) -> String {
        let outfit = &self.outfit;
        let whole = json!({
            "name": self.name,
            "outfit": {
                "id": outfit.look,
                "color": colors_of(outfit.colors),
                "firstAddOn": outfit.addons & 1 != 0,
                "secondAddOn": outfit.addons & 2 != 0,
            },
            "mount": { "id": outfit.mount, "color": colors_of(outfit.mount_colors) },
            "summon": { "id": self.familiar },
        });
        encode(whole.to_string().as_bytes())
    }
}

fn colors_of([head, torso, legs, detail]: [u8; 4]) -> Json {
    json!({ "head": head, "torso": torso, "legs": legs, "detail": detail })
}

pub fn copied_colors(colors: [u8; 4]) -> String {
    encode(colors_of(colors).to_string().as_bytes())
}

/// Anything may be in the clipboard. What is not one of these is nothing.
pub fn read_copied(text: &str) -> Option<Copied> {
    let bytes = decode(text.trim())?;
    let whole: Map<String, Json> = serde_json::from_slice(&bytes).ok()?;
    let colors = |of: &Map<String, Json>| {
        let color = |name: &str| of.get(name)?.as_u64()?.try_into().ok();
        Some(known([color("head")?, color("torso")?, color("legs")?, color("detail")?]))
    };
    let part = |name: &str| whole.get(name).and_then(Json::as_object);
    let number = |of: &Map<String, Json>| of.get("id").and_then(Json::as_u64).and_then(|id| id.try_into().ok());
    let painted = |of: &Map<String, Json>| of.get("color").and_then(Json::as_object).and_then(&colors);
    let Some(outfit) = part("outfit") else { return colors(&whole).map(Copied::Colors) };
    let has = |name: &str| outfit.get(name).and_then(Json::as_bool).unwrap_or(false);
    let mount = part("mount")?;
    Some(Copied::All(Preset {
        name: whole.get("name").and_then(Json::as_str).unwrap_or_default().chars().take(MOST_LETTERS).collect(),
        outfit: Outfit {
            look: number(outfit)?,
            colors: painted(outfit)?,
            addons: u8::from(has("firstAddOn")) | u8::from(has("secondAddOn")) << 1,
            mount: number(mount)?,
            mount_colors: painted(mount)?,
            item: 0,
        },
        familiar: part("summon").and_then(number).unwrap_or(0),
    }))
}

fn encode(bytes: &[u8]) -> String {
    let mut text = String::new();
    for three in bytes.chunks(3) {
        let whole = three.iter().enumerate().fold(0, |whole, (at, byte)| whole | u32::from(*byte) << (16 - 8 * at));
        for at in 0..4 {
            let letter = ALPHABET.get((whole >> (18 - 6 * at) & 63) as usize).copied().unwrap_or(b'=');
            text.push(if at > three.len() { '=' } else { char::from(letter) });
        }
    }
    text
}

fn decode(text: &str) -> Option<Vec<u8>> {
    if text.is_empty() || text.len() > MOST_COPIED || !text.len().is_multiple_of(4) {
        return None;
    }
    let letters = text.trim_end_matches('=').as_bytes();
    if text.len() - letters.len() > 2 {
        return None;
    }
    let mut bytes = Vec::with_capacity(text.len() / 4 * 3);
    for four in letters.chunks(4) {
        let mut whole = 0;
        for (at, letter) in four.iter().enumerate() {
            whole |= (ALPHABET.iter().position(|known| known == letter)? as u32) << (18 - 6 * at);
        }
        let [_, one, two, three] = whole.to_be_bytes();
        bytes.extend([one, two, three].into_iter().take(four.len().checked_sub(1)?));
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn preset() -> Preset {
        let outfit = Outfit {
            look: 128,
            colors: [1, 2, 3, 132],
            addons: 2,
            mount: 368,
            mount_colors: [5, 6, 7, 8],
            ..Outfit::default()
        };
        Preset { name: "Hunt".into(), outfit, familiar: 991 }
    }

    #[test]
    fn a_look_comes_back_from_the_file_as_it_was() {
        assert_eq!(Preset::read(&preset().kept()), preset());
        let wrong = Kind::Table(Table::from_iter([("colors".to_owned(), Kind::Array(vec![Kind::Integer(-1)]))]));
        assert_eq!(Preset::read(&wrong), Preset::default());
    }

    #[test]
    fn what_is_copied_is_written_as_the_official_client_writes_it() {
        assert_eq!(
            ["", "f", "fo", "foo", "foob"].map(|text| encode(text.as_bytes())),
            ["", "Zg==", "Zm8=", "Zm9v", "Zm9vYg=="]
        );
        assert_eq!(decode("Zm9vYg=="), Some(b"foob".to_vec()));
        assert_eq!(read_copied(&preset().copied()), Some(Copied::All(preset())));
        assert_eq!(read_copied(&copied_colors([9, 8, 7, 200])), Some(Copied::Colors([9, 8, 7, 0])));
    }

    #[test]
    fn anything_else_in_the_clipboard_is_nothing() {
        let other = encode(br#"{"head":1}"#);
        let huge = "A".repeat(MOST_COPIED + 4);
        let half = encode(br#"{"outfit":{"id":70000},"mount":{"id":1}}"#);
        for text in ["", "hello", "====", "A===", "Zm9v", "\u{e9}\u{e9}", &other, &huge, &half] {
            assert_eq!(read_copied(text), None, "{text:.20}");
        }
    }
}
