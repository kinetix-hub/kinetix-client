// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::rc::Rc;

use kinetix_assets::Appearances;

use super::*;

/// Files with a ground, 100, and a coin, 200.
fn files() -> Rc<Appearances> {
    let object = |id: u8, flags: &[u8]| {
        let sprites = [0x12, 6, 0x1A, 4, 0x08, 1, 0x28, 1];
        let inside = [&[8, id][..], &sprites, &[0x1A, flags.len() as u8], flags].concat();
        [&[0x0A, inside.len() as u8][..], &inside].concat()
    };
    let ground = object(100, &[0x0A, 2, 8, 100]);
    let bytes = [ground, object(110, &[]), object(111, &[])].concat();
    Rc::new(Appearances::read(&bytes).unwrap())
}

#[test]
fn loose_items_come_from_the_lowest_to_the_one_on_top() {
    let mut game = Game::new(files());
    let at = Position { x: 100, y: 100, z: 7 };
    // A map without any tile, and then one tile: ground, and 110 on top of 111.
    let mut package = vec![0x64, 100, 0, 100, 0, 7];
    (0..7).for_each(|_| package.extend([0xFF, 0xFF]));
    package.extend([223, 0xFF]);
    package.extend([0x69, 100, 0, 100, 0, 7, 100, 0, 110, 0, 111, 0, 0, 0xFF]);
    assert_eq!(game.camera(), None);
    game.receive(&package, &mut Vec::new(), |_| {}).unwrap();
    let mut contents = Contents::default();
    game.read(at, &mut contents);
    assert_eq!(contents.items.iter().map(|item| item.id).collect::<Vec<_>>(), [100, 111, 110]);
    assert_eq!((game.camera(), game.mismatches), (Some((at, (0.0, 0.0))), 0));
}

#[test]
fn a_podium_shows_an_outfit_a_thing_or_only_a_mount() {
    let podium = |outfit| Podium { outfit, direction: Direction::West, is_seen: true };
    assert_eq!(podium(Outfit::default()).who(), None);
    let dressed = Outfit { look: 5, mount: 9, colors: [1, 2, 3, 4], addons: 3, ..Outfit::default() };
    let who = podium(dressed).who().unwrap();
    assert_eq!((who.outfit, who.mount, who.addons, who.direction), (5, 9, 3, Direction::West));
    assert_eq!(podium(Outfit { item: 110, ..Outfit::default() }).who().unwrap().item, 110);
    // The mount is the one that is seen, with its own colors.
    let mount = podium(Outfit { look: 0, mount_colors: [7; 4], ..dressed }).who().unwrap();
    assert_eq!((mount.outfit, mount.colors, mount.mount, mount.addons), (9, [7; 4], 0, 0));
}
