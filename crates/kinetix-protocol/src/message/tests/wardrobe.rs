// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use super::*;

/// Two outfits, a mount that is sold and no familiar.
fn start() -> Output {
    let out = Output::default().u8(0xC8).u16(128).bytes(&[1, 2, 3, 4, 3]).u16(368).bytes(&[5, 6, 7, 8]).u16(0);
    let out = out.u16(2).u16(128).text("Citizen").u8(3).u8(0).u16(129).text("Hunter").u8(0).u8(2);
    out.u16(1).u16(368).text("Widow Queen").u8(1).u32(7).u16(0)
}

fn wardrobe(rides: bool, dressed: Dressed) -> Message {
    let garment = |look, name: &str, addons, source| Garment { look, name: name.into(), addons, source };
    Message::Wardrobe(Box::new(Wardrobe {
        outfit: Outfit {
            look: 128,
            colors: [1, 2, 3, 4],
            addons: 3,
            mount: 368,
            mount_colors: [5, 6, 7, 8],
            ..Outfit::default()
        },
        familiar: 0,
        outfits: vec![garment(128, "Citizen", 3, Source::Owned), garment(129, "Hunter", 0, Source::Golden)],
        mounts: vec![garment(368, "Widow Queen", 0, Source::Store(7))],
        familiars: Vec::new(),
        rides,
        dressed,
    }))
}

#[test]
fn what_can_be_worn_comes_with_who_is_dressed() {
    assert_eq!(one(start().u8(0).u8(1).u8(1)), wardrobe(true, Dressed::Own { any_mount: true }));
    assert_eq!(one(start().u8(1).u8(0)), wardrobe(false, Dressed::TriedOutfit));
    assert_eq!(one(start().u8(3).u8(0).u32(9)), wardrobe(false, Dressed::Hireling(9)));
    assert_eq!(one(start().u8(4).u8(0).u16(1).u16(8).u16(9)), wardrobe(false, Dressed::TriedHireling(vec![(8, 9)])));
    let podium = start().u8(5).u8(1).u16(0).u16(100).u16(200).u8(7).u16(40).u8(1).u8(1).u8(0).u8(3);
    let dressed = Dressed::Podium {
        pairs: Vec::new(),
        at: Position { x: 100, y: 200, z: 7 },
        id: 40,
        stack: 1,
        shows_podium: true,
        shows_outfit: false,
        direction: Direction::West,
    };
    assert_eq!(one(podium), wardrobe(true, dressed));
    // Nobody knows what is in the window of another number.
    assert!(read(&mut Reader::default(), &start().u8(9).u8(0).done()).is_err());
}

#[test]
fn without_an_outfit_there_are_no_colors() {
    let out = Output::default().u8(0xC8).u16(0).u16(0).bytes(&[0; 4]).u16(991).u16(0).u16(0).u16(0).u8(2).u8(0);
    let Message::Wardrobe(wardrobe) = one(out) else { panic!("it is a wardrobe") };
    assert_eq!((wardrobe.outfit, wardrobe.familiar), (Outfit::default(), 991));
}

#[test]
fn a_podium_shows_creatures_or_bosses_which_bring_their_looks() {
    let end = |out: Output| out.u16(100).u16(200).u8(7).u16(5).u8(1).u8(1).u8(0).u8(1);
    let podium = |outfit, race, skins| {
        Message::CreaturePodium(Box::new(CreaturePodium {
            outfit,
            race,
            skins,
            at: Position { x: 100, y: 200, z: 7 },
            id: 5,
            stack: 1,
            shows_podium: true,
            shows_creature: false,
            direction: Direction::East,
        }))
    };
    let beasts = Output::default().u8(0xC2).u16(0).u16(0).u16(0).u8(0).u16(2).u16(21).u16(35);
    let skins = [21, 35].map(|race| Skin { race, own: None }).to_vec();
    assert_eq!(one(end(beasts)), podium(Outfit::default(), 0, skins));
    let rat = Outfit { look: 21, colors: [1, 2, 3, 4], addons: 1, ..Outfit::default() };
    let figure = |out: Output| out.u16(21).bytes(&[1, 2, 3, 4]).u8(1);
    let bosses = figure(Output::default().u8(0xC2)).u16(7).u8(1).u16(2).u16(7).text("Ratto");
    let bosses = figure(bosses).u16(8).text("Head").u16(0).u16(39003);
    let head = Outfit { item: 39003, ..Outfit::default() };
    let skins =
        vec![Skin { race: 7, own: Some(("Ratto".into(), rat)) }, Skin { race: 8, own: Some(("Head".into(), head)) }];
    assert_eq!(one(end(bosses)), podium(rat, 7, skins));
}
