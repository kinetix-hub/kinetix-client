// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use super::*;
use crate::map::dressed_files;

const SIZE: (u32, u32) = (159, 95);
const MIDDLE: (i32, i32) = (80, 48);

/// A sprite, where it is and how far it is moved.
type Put = (u32, (i32, i32), (i32, i32));

fn seen(posed: Posed) -> Vec<Put> {
    let files = dressed_files(&[]);
    let pieces = pieces_of(&posed, SIZE, 0, &files, &mut u64::MAX.clone());
    pieces.into_iter().map(|piece| (piece.sprite, piece.at, piece.shift)).collect()
}

#[test]
fn who_is_dressed_stands_in_the_middle_and_the_familiar_beside() {
    let outfit = Outfit { look: 5, colors: [1, 2, 3, 4], ..Outfit::default() };
    let alone = Posed { outfit, ..Posed::default() };
    let none = (0, 0);
    assert_eq!(seen(alone), [(3, MIDDLE, none)]);
    let east = Posed { direction: Direction::East, ..alone };
    assert_eq!(seen(east), [(2, MIDDLE, none)]);
    // The mount below and the familiar between both, as in the official window.
    let mounted = Posed { outfit: Outfit { mount: 9, ..outfit }, familiar: 9, ..alone };
    assert_eq!(seen(mounted), [(5002, (48, 48), none), (5002, (112, 48), none), (103, (48, 48), none)]);
    assert_eq!(seen(Posed::default()), []);
}

#[test]
fn the_pictures_wait_for_their_sprites_and_are_forgotten() {
    let files = dressed_files(&[]);
    let (mut figures, mut images) = (Figures::default(), Images::new("nowhere"));
    let outfit = Outfit { look: 5, ..Outfit::default() };
    figures.show("one", (64, 64), Posed { outfit, ..Posed::default() });
    let (mut missing, next) = figures.draw(&files, &HashSet::new(), &mut images);
    missing.sort_unstable();
    assert_eq!((missing, next), (vec![3, 1003], Duration::from_millis(u32::MAX.into())));
    assert!(images.drawing("one").is_some(), "its place is there, with nothing in it");
    let sprite = Sprite { width: 32, height: 32, pixels: vec![255; 4096] };
    assert!(figures.hear(3, &sprite) && figures.hear(1003, &sprite) && !figures.hear(3, &sprite));
    assert!(figures.draw(&files, &HashSet::new(), &mut images).0.is_empty());
    assert_eq!(figures.shown["one"].drawn.len(), 1);
    figures.hide("one");
    assert!(figures.shown.is_empty());
}
