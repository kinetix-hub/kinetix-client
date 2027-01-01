// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use super::super::land::{Creature, Item};
use super::*;

/// As the options begin.
const BETWEEN_FLOORS: f32 = 0.8;
const UNDER_CLOUDS: f32 = 0.75;
const GROUND: u16 = 100;
const LAMP: u16 = 101;
const GLASS: u16 = 102;
const X: u16 = 1000;
const Y: u16 = 1000;
/// Where that tile is in the map of light, when the camera is on it.
const MIDDLE: usize = 6 * WIDE as usize + 8;

/// A ground that hides what is below, a white lamp that reaches three tiles and a floor of glass.
fn files() -> Appearances {
    let object = |id: u16, flags: &[u8]| {
        let sprites = [0x12, 6, 0x1A, 4, 0x08, 1, 0x28, 1];
        let inside = [&[8, id as u8][..], &sprites, &[0x1A, flags.len() as u8], flags].concat();
        [&[0x0A, inside.len() as u8][..], &inside].concat()
    };
    let ground = [0x0A, 2, 8, 100, 0x80, 2, 1];
    let glass = [0x0A, 2, 8, 100, 0xC8, 1, 1, 0x80, 2, 1];
    let bytes = [object(GROUND, &ground), object(LAMP, &[0xBA, 1, 5, 8, 3, 16, 0xD7, 1]), object(GLASS, &glass)];
    Appearances::read(&bytes.concat()).unwrap()
}

struct Room {
    camera: u8,
    day: (u8, u8),
    /// What is on every tile of a floor, or only on the one in the middle.
    everywhere: Vec<(u8, u16)>,
    here: Vec<(u8, u16)>,
    player: Option<(u8, u8)>,
}

impl Land for Room {
    fn camera(&self) -> Option<(Position, (f32, f32))> {
        None
    }

    fn daylight(&self) -> (u8, u8) {
        self.day
    }

    fn read(&self, at: Position, contents: &mut Contents) {
        let is_here = (at.x, at.y) == (X, Y);
        let here = self.here.iter().filter(|_| is_here);
        let things = self.everywhere.iter().chain(here).filter(|(z, _)| *z == at.z);
        contents.items.extend(things.map(|&(_, id)| Item {
            id,
            amount: 0,
            is_lit: false,
            has_loot: false,
            podium: None,
        }));
        if is_here && at.z == self.camera {
            contents.creatures.extend(self.player.map(|light| Creature { light, is_own: true, ..Creature::default() }));
        }
    }
}

/// The light on some tiles of the same line, counted from the middle.
fn light(room: &Room, tiles: &[usize]) -> Vec<[u8; 3]> {
    let camera = Position { x: X, y: Y, z: room.camera };
    let corner = ((i32::from(X) - 7) * TILE, (i32::from(Y) - 5) * TILE);
    let (highest, deepest) = kinetix_core::View { center: camera }.floors();
    let highest = if room.camera > GROUND_FLOOR { highest.max(GROUND_FLOOR + 1) } else { highest };
    let mut map = LightMap::default();
    Lights::default().fill(&mut map, room, &files(), Seen { corner, camera, highest, deepest }, 0);
    assert_eq!(map.colors.len(), TILES);
    tiles.iter().map(|tile| *map.colors[MIDDLE + tile].first_chunk().unwrap()).collect()
}

fn cave() -> Room {
    Room { camera: 9, day: (250, 215), everywhere: vec![(9, GROUND)], here: Vec::new(), player: None }
}

#[test]
fn underground_there_is_only_a_little_light() {
    assert_eq!(light(&cave(), &[0, 3]), [[31; 3]; 2]);
}

#[test]
fn the_player_always_sees_around() {
    let around = |light_of| light(&Room { player: Some(light_of), ..cave() }, &[0, 1, 2]);
    assert_eq!(around((0, 0)), [[102; 3], [51; 3], [31; 3]]);
    // With its own light, it is that one: red, five steps from the edge.
    assert_eq!(around((7, 180)), [[255, 31, 31]; 3]);
}

#[test]
fn a_lamp_fades_to_the_edge() {
    let room = Room { here: vec![(9, LAMP)], ..cave() };
    assert_eq!(light(&room, &[0, 1, 2, 3]), [[153; 3], [102; 3], [51; 3], [31; 3]]);
}

#[test]
fn a_lamp_below_is_only_seen_where_there_is_no_ground() {
    let below = Room { here: vec![(10, LAMP)], ..cave() };
    assert_eq!(light(&below, &[0]), [[31; 3]]);
    // Without a ground, floor 10 is seen one tile to the side, with what is left of its light.
    let open = Room { everywhere: Vec::new(), ..below };
    let seen = light(&open, &[WIDE as usize + 1]);
    assert_eq!(seen, [[(153.0 * BETWEEN_FLOORS * BETWEEN_FLOORS) as u8; 3]]);
}

#[test]
fn a_roof_takes_light_and_glass_does_not() {
    let field = Room { camera: 7, day: (200, 215), everywhere: vec![(7, GROUND)], here: Vec::new(), player: None };
    let open = light(&field, &[0])[0];
    let base = with_ambient([200.0; 3], AMBIENT_COLORS[0], 0.25);
    let least = base.map(|channel| (channel * UNDER_CLOUDS) as u8);
    assert!(open[0] >= least[0] && f32::from(open[0]) <= base[0], "{open:?}");
    // The floor above covers it, but is not seen: only the light tells.
    let shade = base.map(|channel| (channel * UNDER_CLOUDS * UNDER_CLOUDS) as u8);
    let mut roofs = Roofs::default();
    let at = Position { x: X, y: Y, z: 7 };
    for (roof, expected) in [(GROUND, true), (GLASS, false), (LAMP, false)] {
        roofs.forget();
        let room = Room { here: vec![(5, roof)], ..cave() };
        assert_eq!(roofs.over(at, &room, &files(), &mut Contents::default()), expected, "{roof}");
    }
    let house = Room { here: vec![(5, GROUND)], ..field };
    assert_eq!(light(&house, &[0]), [shade]);
}

#[test]
fn clouds_stay_between_the_shade_and_the_day() {
    let seen: Vec<_> =
        (0..5000).map(|step| cloud((step % 70) as f32, (step / 70) as f32, step * 977, UNDER_CLOUDS)).collect();
    assert!(seen.iter().all(|shade| (UNDER_CLOUDS..=1.0).contains(shade)));
    assert!(seen.contains(&1.0) && seen.iter().any(|&shade| shade < UNDER_CLOUDS + 0.05));
}

#[test]
fn the_day_goes_little_by_little() {
    let mut day = Day::default();
    // The first one comes at once.
    assert_eq!(day.at((40, 215), 5000), [40.0; 3]);
    assert_eq!(day.at((42, 215), 5000), [40.0; 3]);
    assert_eq!(day.at((42, 215), 5000 + DAY_MOVES), [41.0; 3]);
    assert_eq!(day.at((42, 215), 5000 + 90 * DAY_MOVES), [42.0; 3]);
    // Time that passed before the new one was said does not count.
    let later = 5000 + 900 * DAY_MOVES;
    assert_eq!(
        [day.at((42, 215), later), day.at((0, 215), later), day.at((0, 215), later + DAY_MOVES)],
        [[42.0; 3], [42.0; 3], [41.0; 3]]
    );
}
