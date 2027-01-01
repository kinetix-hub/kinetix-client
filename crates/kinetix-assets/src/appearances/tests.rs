// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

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
    assert!(object.flags.has(Flags::GROUND) && object.flags.has(Flags::BLOCKS_SIGHT) && !object.flags.has(Flags::TOP));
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

#[test]
fn a_creature_tells_where_it_is_when_it_looks_to_the_front() {
    let square = |x| field(9, &[8, x, 16, 2, 24, 30, 32, 40]);
    let read = |squares: &[u8]| {
        let sprites = field(3, &[squares, &[40, 1]].concat());
        let all = Appearances::read(&field(2, &[vec![8, 9], field(2, &sprites)].concat())).unwrap();
        all.outfit(9).unwrap().front
    };
    assert_eq!(read(&[square(1), square(3), square(5), square(7)].concat()), [5, 2, 30, 40]);
    // One that is the same from every side has only one.
    assert_eq!((read(&square(1)), read(&[])), ([1, 2, 30, 40], [0; 4]));
}
