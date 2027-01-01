// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! A piece of the map in a file, to prove the drawing before there is a server to send it.

use std::path::Path;

use anyhow::{Context as _, Result, bail, ensure};
use kinetix_core::{Direction, Position};

use super::land::{Contents, Creature as Shown, Item, Land};

struct Tile {
    at: Position,
    first_item: u32,
    items: u16,
}

struct Creature {
    at: Position,
    outfit: u16,
    direction: u8,
    /// The four colors, the addons and the mount.
    dress: [u16; 6],
}

/// Tiles and items in two lists without gaps, in the order they are drawn.
pub struct Scene {
    camera: Position,
    light: (u8, u8),
    tiles: Vec<Tile>,
    items: Vec<u16>,
    creatures: Vec<Creature>,
}

impl Default for Scene {
    /// Nothing, at noon.
    fn default() -> Self {
        let (tiles, items, creatures) = (Vec::new(), Vec::new(), Vec::new());
        Self { camera: Position::default(), light: (250, 215), tiles, items, creatures }
    }
}

impl Scene {
    pub fn open(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path).with_context(|| path.display().to_string())?;
        Self::read(&text).with_context(|| path.display().to_string())
    }

    /// Lines with `camera x y z`, `light level color`, `tile x y z items...` and `creature x y z outfit direction`,
    /// which may go on with `head body legs feet addons mount`.
    fn read(text: &str) -> Result<Self> {
        let mut scene = Self::default();
        for (line, content) in (1..).zip(text.lines()) {
            scene.read_line(content).with_context(|| format!("line {line}"))?;
        }
        ensure!(scene.tiles.is_sorted_by(|left, right| left.at < right.at), "the tiles are not in order");
        scene.creatures.sort_unstable_by_key(|creature| creature.at);
        Ok(scene)
    }

    fn read_line(&mut self, line: &str) -> Result<()> {
        let mut words = line.split_ascii_whitespace();
        let Some(kind) = words.next() else {
            return Ok(());
        };
        let numbers = words.map(str::parse).collect::<Result<Vec<u16>, _>>()?;
        if let ("light", &[level, color]) = (kind, &*numbers) {
            self.light = (u8::try_from(level)?, u8::try_from(color)?);
            return Ok(());
        }
        let (&[x, y, z], rest) = numbers.split_first_chunk().context("a position has three numbers")?;
        let at = Position { x, y, z: u8::try_from(z).ok().filter(|z| *z < 16).context("there are 16 floors")? };
        match (kind, rest) {
            ("camera", []) => self.camera = at,
            ("tile", items) => {
                let (first_item, count) = (u32::try_from(self.items.len())?, u16::try_from(items.len())?);
                self.tiles.push(Tile { at, first_item, items: count });
                self.items.extend(items);
            }
            ("creature", &[outfit, direction, ref dress @ ..]) if matches!(dress.len(), 0 | 6) => {
                let dress = dress.first_chunk().copied().unwrap_or_default();
                self.creatures.push(Creature { at, outfit, direction: u8::try_from(direction)?, dress });
            }
            _ => bail!("'{kind}' is not known or has the wrong amount of numbers"),
        }
        Ok(())
    }

    /// Items from the ground up; nothing where there is no tile.
    fn items(&self, at: Position) -> &[u16] {
        let found = self.tiles.binary_search_by_key(&at, |tile| tile.at).ok().and_then(|index| self.tiles.get(index));
        found.map_or(&[], |tile| self.items_of(tile))
    }

    fn creatures_at(&self, at: Position) -> &[Creature] {
        let first = self.creatures.partition_point(|creature| creature.at < at);
        let after = self.creatures.partition_point(|creature| creature.at <= at);
        self.creatures.get(first..after).unwrap_or_default()
    }

    fn items_of(&self, tile: &Tile) -> &[u16] {
        let first = tile.first_item as usize;
        self.items.get(first..first + usize::from(tile.items)).unwrap_or_default()
    }
}

impl Land for Scene {
    fn camera(&self) -> Option<(Position, (f32, f32))> {
        Some((self.camera, (0.0, 0.0)))
    }

    fn daylight(&self) -> (u8, u8) {
        self.light
    }

    fn read(&self, at: Position, contents: &mut Contents) {
        contents.items.extend(self.items(at).iter().map(|&id| Item {
            id,
            amount: 0,
            is_lit: false,
            has_loot: false,
            podium: None,
        }));
        contents.creatures.extend(self.creatures_at(at).iter().map(|creature| {
            let direction = Direction::ALL.get(usize::from(creature.direction)).copied().unwrap_or_default();
            let [colors @ .., addons, _] = creature.dress.map(|number| number.to_le_bytes()[0]);
            let mount = creature.dress[5];
            Shown {
                outfit: creature.outfit,
                colors: [colors[0], colors[1], colors[2], colors[3]],
                addons,
                mount,
                direction,
                ..Shown::default()
            }
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_are_found_by_position() {
        let scene =
            Scene::read("camera 5 5 7\ntile 4 5 7 1 2\ntile 5 5 7 3\ntile 9 5 7 4\ntile 4 6 7 5\ncreature 5 5 7 21 2")
                .unwrap();
        let at = |x, y| Position { x, y, z: 7 };
        assert_eq!(scene.items(at(4, 5)), [1, 2]);
        assert!(scene.items(at(6, 5)).is_empty());
        assert_eq!((scene.creatures_at(at(5, 5)).len(), scene.creatures_at(at(4, 5)).len()), (1, 0));
    }

    #[test]
    fn a_wrong_file_says_the_line() {
        for wrong in
            ["tile 1 2", "tile 1 2 16", "tile 1 2 7 70000", "house 1 2 7", "creature 1 2 7 5", "tile 2 1 7\ntile 1 1 7"]
        {
            assert!(Scene::read(wrong).is_err(), "{wrong}");
        }
    }
}
