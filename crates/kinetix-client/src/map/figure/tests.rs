// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use super::*;

/// One object with a picture for each of eight variations, four in a line, and these flags.
fn object(flags: &[u8]) -> Appearances {
    let sprites = [0x08, 4, 0x10, 2, 0x28, 1, 0x28, 2, 0x28, 3, 0x28, 4, 0x28, 5, 0x28, 6, 0x28, 7, 0x28, 8];
    let group = [&[0x1A, sprites.len() as u8][..], &sprites].concat();
    let inside = [&[8, 100, 0x12, group.len() as u8][..], &group, &[0x1A, flags.len() as u8], flags].concat();
    Appearances::read(&[&[0x0A, inside.len() as u8][..], &inside].concat()).unwrap()
}

fn sprites(files: &Appearances, amounts: &[u8]) -> Vec<Option<u32>> {
    let object = files.object(100).unwrap();
    let at = Position { x: 6, y: 5, z: 7 };
    amounts.iter().map(|&amount| files.sprite(object, Figure::item(object, at, 0, amount).look)).collect()
}

#[test]
fn a_pile_grows_with_the_amount() {
    let files = object(&[0x30, 1]);
    let seen = sprites(&files, &[0, 1, 2, 3, 4, 5, 9, 10, 24, 25, 49, 50, 100]);
    assert_eq!(seen, [1, 1, 2, 3, 4, 5, 5, 6, 6, 7, 7, 8, 8].map(Some));
}

#[test]
fn a_liquid_has_its_color_and_the_unknown_ones_none() {
    let files = object(&[0x60, 1]);
    // Nothing, water, wine, slime and a number that does not exist.
    assert_eq!(sprites(&files, &[0, 1, 10, 6, 200]), [1, 2, 8, 5, 1].map(Some));
}

#[test]
fn other_items_change_with_the_place() {
    assert_eq!(sprites(&object(&[]), &[0, 50]), [7, 7].map(Some));
}

/// Outfit 5, with two addons, mounted or not, painted; and outfit 9, a mount without colors. Each picture has a sprite
/// with its own number: 1000 for the mask, 100 for the mount, 10 for the addon and 1 for the side.
pub fn outfits(flags: &[u8]) -> Appearances {
    let message = |field: u8, inside: &[u8]| {
        let length = [inside.len() as u8 & 0x7F | 0x80, (inside.len() >> 7) as u8];
        [&[field << 3 | 2][..], &length, inside].concat()
    };
    let outfit = |id: u8, sizes: [u8; 4], flags: &[u8], number: &dyn Fn(u32) -> u32| {
        let count = sizes.iter().map(|&size| u32::from(size)).product();
        let pattern: Vec<u8> = (1..).zip(sizes).flat_map(|(field, size)| [field << 3, size]).collect();
        let numbers: Vec<u8> =
            (0..count).map(number).flat_map(|id| [id as u8 & 0x7F | 0x80, (id >> 7) as u8]).collect();
        let group = message(3, &[pattern, message(5, &numbers)].concat());
        message(2, &[vec![8, id], message(2, &group), message(3, flags)].concat())
    };
    let dressed = |index: u32| index % 2 * 1000 + index / 24 * 100 + index / 8 % 3 * 10 + index / 2 % 4 + 1;
    let bytes = [outfit(5, [4, 3, 2, 2], flags, &dressed), outfit(9, [4, 1, 1, 1], &[], &|index| 5000 + index)];
    Appearances::read(&bytes.concat()).unwrap()
}

fn drawn(files: &Appearances, creature: Creature) -> Vec<u32> {
    let bodies = bodies(files, &creature, Position::default());
    bodies.into_iter().flatten().flat_map(|body| body.still.sprites(files, 0).collect::<Vec<_>>()).collect()
}

#[test]
fn a_creature_is_drawn_from_the_mount_to_the_addons() {
    let files = outfits(&[]);
    let creature = Creature { outfit: 5, direction: Direction::East, ..Creature::default() };
    assert_eq!(drawn(&files, creature), [2, 1002]);
    assert_eq!(drawn(&files, Creature { addons: 2, ..creature }), [2, 1002, 22, 1022]);
    assert_eq!(drawn(&files, Creature { addons: 3, mount: 9, ..creature }), [5001, 102, 1102, 112, 1112, 122, 1122]);
    // An outfit that does not exist, and a mount that does not.
    assert!(drawn(&files, Creature { outfit: 6, ..creature }).is_empty());
    assert_eq!(drawn(&files, Creature { mount: 700, ..creature }), [102, 1102]);
}

#[test]
fn some_outfits_have_the_second_addon_below_on_some_sides() {
    // Only to the east.
    let files = outfits(&[0x88, 3, 1]);
    let dressed = |direction| Creature { outfit: 5, addons: 3, direction, ..Creature::default() };
    assert_eq!(drawn(&files, dressed(Direction::East)), [2, 1002, 22, 1022, 12, 1012]);
    assert_eq!(drawn(&files, dressed(Direction::West)), [4, 1004, 14, 1014, 24, 1024]);
}

#[test]
fn only_the_player_may_turn_at_any_moment() {
    let files = outfits(&[]);
    let creature = Creature { outfit: 5, direction: Direction::West, ..Creature::default() };
    let sides =
        |creature| figures(&files, &creature, Position::default()).map(|figure| figure.look.x).collect::<Vec<_>>();
    assert_eq!(sides(creature), [3]);
    assert_eq!(sides(Creature { is_own: true, ..creature }), [3, 0, 1, 2]);
}
