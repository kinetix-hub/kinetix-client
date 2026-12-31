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
