// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The sprites of a scene that is drawn into one picture of the interface.

use std::collections::{HashMap, HashSet};

use kinetix_assets::{Appearances, Sprite};

use super::{painted, put_at};
use crate::map::Figure;

pub const TILE: i32 = 32;

/// A sprite, the mask of its colors, and the corner of its tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Piece {
    pub sprite: u32,
    pub mask: Option<(u32, [u8; 4])>,
    pub at: (i32, i32),
    /// Pixels to the left and up.
    pub shift: (i32, i32),
}

/// How far a thing is from the corner of its tile.
pub fn shift_of(figure: Figure<'_>) -> (i32, i32) {
    (figure.thing.shift.0.into(), figure.thing.shift.1.into())
}

/// Everything of a figure at a moment, from below.
pub fn add(figure: Figure<'_>, phase: u32, at: (i32, i32), files: &Appearances, pieces: &mut Vec<Piece>) {
    let sprite = |look| files.sprite(figure.thing, look);
    for look in figure.looks(phase) {
        if let Some(id) = sprite(look) {
            let mask = figure.mask(look).and_then(sprite).zip(figure.colors);
            pieces.push(Piece { sprite: id, mask, at, shift: shift_of(figure) });
        }
    }
}

/// The sprites that were asked for to draw scenes.
#[derive(Default)]
pub struct Store {
    sprites: HashMap<u32, Sprite>,
    wanted: HashSet<u32>,
}

impl Store {
    /// Keeps a sprite, if it was asked for.
    pub fn hear(&mut self, id: u32, sprite: &Sprite) -> bool {
        let is_wanted = self.wanted.remove(&id);
        if is_wanted {
            self.sprites.insert(id, sprite.clone());
        }
        is_wanted
    }

    /// What has to be asked for before these can be drawn. When there would be more than `most`, the others go.
    pub fn missing(&mut self, pieces: &[Piece], broken: &HashSet<u32>, most: usize) -> Vec<u32> {
        let needed = pieces.iter().flat_map(|piece| [Some(piece.sprite), piece.mask.map(|(mask, _)| mask)]).flatten();
        let needed: HashSet<u32> = needed.filter(|id| !broken.contains(id)).collect();
        if self.sprites.len() + needed.len() > most {
            self.sprites.retain(|id, _| needed.contains(id));
        }
        let missing: Vec<u32> = needed.into_iter().filter(|id| !self.sprites.contains_key(id)).collect();
        self.wanted.extend(&missing);
        missing
    }

    /// Puts the pieces over this picture, which has this corner.
    pub fn put(&self, whole: &mut Sprite, pieces: &[Piece], corner: (i32, i32)) {
        for piece in pieces {
            let Some(sprite) = self.sprites.get(&piece.sprite) else { continue };
            let place = |at: i32, corner: i32, size: u32, shift: i32| at - corner + TILE - size as i32 - shift;
            let x = place(piece.at.0, corner.0, sprite.width, piece.shift.0);
            let y = place(piece.at.1, corner.1, sprite.height, piece.shift.1);
            match piece.mask.and_then(|(mask, colors)| Some((self.sprites.get(&mask)?, colors))) {
                Some((mask, colors)) => put_at(whole, &painted(sprite, Some(mask), colors), x, y),
                None => put_at(whole, sprite, x, y),
            }
        }
    }

    /// How far the corner of the sprite of a piece is from where the piece is.
    pub fn corner_of(&self, piece: &Piece) -> (i32, i32) {
        let size = self.sprites.get(&piece.sprite).map_or((0, 0), |sprite| (sprite.width as i32, sprite.height as i32));
        (TILE - size.0 - piece.shift.0, TILE - size.1 - piece.shift.1)
    }

    #[cfg(test)]
    pub fn of(sprites: HashMap<u32, Sprite>) -> Self {
        Self { sprites, wanted: HashSet::new() }
    }
}

pub fn empty(width: u32, height: u32) -> Sprite {
    Sprite { width, height, pixels: vec![0; (width * height * 4) as usize] }
}
