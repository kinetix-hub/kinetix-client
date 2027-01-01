// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is marked on the map: who is there, the marks of the player, the passages and everything else.

use kinetix_assets::{Houses, WorldMap};
use kinetix_core::{GROUND_FLOOR, Position};
use kinetix_explored::{ICONS, Marks};
use kinetix_render::Point;

use super::camera::Camera;
use super::known::Known;
use super::paint::Looks;
use super::taste::{Picked, Taste};

/// Pixels outside of the picture where something still can be seen.
const AROUND: i32 = 16;
/// Of each kind. More at once would only cover the map.
const MOST: usize = 2000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Person,
    Passage,
    ChosenPassage,
    House,
    Mark,
    Point,
    Raid,
    Own,
}

impl Look {
    pub const ALL: [Self; 8] =
        [Self::Person, Self::Passage, Self::ChosenPassage, Self::House, Self::Mark, Self::Point, Self::Raid, Self::Own];

    pub fn file(self) -> &'static str {
        match self {
            Self::Person => "windows/cyclopedia/cyclopedia/map-person.png",
            Self::Passage => "windows/cyclopedia/cyclopedia/map-passage.png",
            Self::ChosenPassage => "windows/cyclopedia/cyclopedia/map-passage-chosen.png",
            Self::House => "windows/cyclopedia/cyclopedia/map-houses.png",
            Self::Mark => "components/map-mark-icon/marks.png",
            Self::Point => "windows/cyclopedia/cyclopedia/map-point.png",
            Self::Raid => "windows/cyclopedia/cyclopedia/map-raid.png",
            Self::Own => "windows/cyclopedia/cyclopedia/map-own.png",
        }
    }

    pub fn has_many(self) -> bool {
        matches!(self, Self::Mark | Self::House)
    }
}

/// What is said of something when the pointer rests on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Says {
    Text(String),
    /// The name of a text of the languages.
    Phrase(&'static str),
    Passage(Vec<u16>),
    /// A house, and the name of the text that says how it is.
    House(u32, &'static str),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pin {
    pub look: Look,
    pub figure: u8,
    /// The pixel of its middle.
    pub at: (i32, i32),
    pub tile: Position,
    /// On another floor.
    pub is_far: bool,
    pub says: Says,
}

/// Everything that is marked in what is seen, from what is behind to what is in front.
pub fn all(
    camera: &Camera,
    taste: &Taste,
    (world, houses): (&WorldMap, &Houses),
    known: &Known,
    marks: &Marks,
    own: Option<Position>,
) -> Vec<Pin> {
    let pin = |look: Look, figure: u8, tile: Position, says: Says| {
        let is_far = tile.z != camera.floor;
        // Above the ground every floor is seen, and below it only one.
        if is_far && (tile.z > GROUND_FLOOR || camera.floor > GROUND_FLOOR) {
            return None;
        }
        let at = camera.place_of(tile);
        let is_near = |at: i32, size: u32| (-AROUND..size as i32 + AROUND).contains(&at);
        (is_near(at.0, camera.size.0) && is_near(at.1, camera.size.1)).then_some(Pin {
            look,
            figure,
            at,
            tile,
            is_far,
            says,
        })
    };
    let mut pins = Vec::new();
    if taste.people {
        let met = world.people.iter().filter(|person| known.is_done(person.subarea));
        let met = met.filter_map(|person| pin(Look::Person, 0, person.at, Says::Text(person.name.to_string())));
        pins.extend(met.take(MOST));
    }
    if taste.passages {
        let mut passages: Vec<_> = known.passages.iter().collect();
        passages.sort_by_key(|(at, _)| (at.z, at.y, at.x));
        let look = |at| if taste.picked == Some(Picked::Passage(at)) { Look::ChosenPassage } else { Look::Passage };
        pins.extend(passages.into_iter().filter_map(|(at, to)| pin(look(*at), 0, *at, Says::Passage(to.clone()))));
    }
    if taste.houses {
        // ASSUMED(15.40): their places among the other marks.
        let houses = houses.iter().filter_map(|house| {
            let (figure, phrase) = match house.number {
                own if known.own_houses.contains(&own) => (0, "map.house.own"),
                number if known.auctioned.contains(&number) => (1, "map.house.auctioned"),
                _ => (2, "map.house.rented"),
            };
            pin(Look::House, figure, house.at, Says::House(house.number, phrase))
        });
        pins.extend(houses.take(MOST));
    }
    let floors = if camera.floor > GROUND_FLOOR { camera.floor..=camera.floor } else { 0..=GROUND_FLOOR };
    for floor in floors {
        let (first, last) = camera.corners(floor);
        let edge = (f64::from(AROUND) / camera.scale).ceil() as i32;
        let near = |(x, y): (u16, u16), by: i32| (i32::from(x) + by, i32::from(y) + by);
        let marks = marks.between(near(first, -edge), near(last, edge), floor);
        let marks = marks.filter(|mark| mark.icon < ICONS && taste.shows(mark.icon)).take(MOST);
        pins.extend(marks.filter_map(|mark| pin(Look::Mark, mark.icon, mark.at, Says::Text(mark.text.clone()))));
    }
    let mut points: Vec<_> = known.found().collect();
    points.sort_by_key(|at| (at.z, at.y, at.x));
    pins.extend(points.into_iter().filter_map(|at| pin(Look::Point, 0, at, Says::Phrase("map.point"))));
    let mut raids: Vec<_> = known.raids.iter().copied().collect();
    raids.sort_by_key(|at| (at.z, at.y, at.x));
    pins.extend(raids.into_iter().filter_map(|at| pin(Look::Raid, 0, at, Says::Phrase("map.raid"))));
    pins.extend(own.and_then(|at| pin(Look::Own, 0, at, Says::Phrase("map.own"))));
    pins
}

/// What is in front under a point of the picture.
pub fn under<'a>(at: Point, pins: &'a [Pin], looks: &Looks) -> Option<&'a Pin> {
    pins.iter().rev().find(|pin| {
        looks.place(pin).is_some_and(|((x, y), (width, height))| {
            (x..x + width).contains(&(at.x as i32)) && (y..y + height).contains(&(at.y as i32))
        })
    })
}
