// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the window shows over the map and at its side.

use kinetix_assets::{Races, Region, WorldMap};
use kinetix_explored::ICONS;
use kinetix_protocol::Occurrence;
use kinetix_ui::Value;

use super::camera::Camera;
use super::known::{Known, Progress};
use super::pins::Says;
use super::taste::{Picked, Taste};
use crate::cyclopedia::bestiary::{look, name};
use crate::stage::Stage;

/// Pixels outside of the picture where a name still can be seen.
const AROUND: i32 = 60;

/// What is asked for in the languages.
type Words<'a> = &'a dyn Fn(&str, &[(&str, Value)]) -> String;

fn whole(number: impl Into<u32>) -> Value {
    number.into().into()
}

fn gold(amount: u64) -> Value {
    Value::Number(amount as f64)
}

fn named(region: Option<&Region>) -> String {
    region.map(|region| region.name.to_string()).unwrap_or_default()
}

/// The area that a subarea is in.
pub fn area_of(world: &WorldMap, subarea: u16) -> Option<&Region> {
    world.regions().iter().find(|region| region.is_area && region.subareas.contains(&subarea))
}

/// The names of the areas from far, and the ones of the subareas from near.
pub fn names(camera: &Camera, world: &WorldMap, known: &Known, picked: Option<Picked>) -> Value {
    let near = (camera.scale - 1.0).clamp(0.0, 1.0);
    let mut names = Vec::new();
    for region in world.regions() {
        let opacity = if region.is_area { 1.0 - near } else { near };
        let Some(label) = region.label.filter(|_| opacity > 0.0) else { continue };
        let (x, y) = camera.place_of(label);
        let is_near = |at: i32, size: u32| (-AROUND..size as i32 + AROUND).contains(&at);
        if !is_near(x, camera.size.0) || !is_near(y, camera.size.1) {
            continue;
        }
        let number = region.number;
        let state = if region.is_area {
            match known.percent(number) {
                _ if picked == Some(Picked::Area(number)) => "chosen",
                _ if known.is_whole(number) => "done",
                Some(0) => "open",
                Some(_) => "current",
                None => "closed",
            }
        } else if picked == Some(Picked::Subarea(number)) {
            "chosen"
        } else if known.is_done(number) {
            "done"
        } else if known.current == number {
            "current"
        } else if known.can_discover(number) {
            "open"
        } else {
            "closed"
        };
        names.push(Value::map([
            ("number", whole(number)),
            ("name", region.name.to_string().into()),
            ("x", f64::from(x).into()),
            ("y", f64::from(y).into()),
            ("state", state.into()),
            ("opacity", opacity.into()),
            ("raids", Some(known.raids_of(number)).filter(|&raids| raids > 0).map_or(Value::Nil, whole)),
            ("is-improved", known.is_improved(number).into()),
        ]));
    }
    Value::List(names)
}

/// The kinds of marks that can be hidden.
pub fn filters(taste: &Taste) -> Value {
    let icon = |icon: u8| Value::map([("icon", whole(icon)), ("is-on", taste.shows(icon).into())]);
    Value::map([
        ("marks", Value::List((0..ICONS).map(icon).collect())),
        ("people", taste.people.into()),
        ("passages", taste.passages.into()),
        ("houses", taste.houses.into()),
        ("all", taste.shows_all().into()),
    ])
}

/// What is said of what the pointer rests on.
pub fn said(says: &Says, world: &WorldMap, words: Words<'_>) -> String {
    match says {
        Says::Text(text) => text.clone(),
        Says::Phrase(phrase) | Says::House(_, phrase) => words(phrase, &[]),
        Says::Passage(subareas) => {
            let names: Vec<_> = subareas.iter().map(|subarea| named(world.region(*subarea))).collect();
            words("map.passage-to", &[("names", names.join(", ").into())])
        }
    }
}

/// Who lives in a subarea, in the groups that are not empty.
fn place(subarea: u16, world: &WorldMap, known: &Known, races: &Races) -> Value {
    let kinds = [("common", Occurrence::Common), ("rare", Occurrence::Rare), ("varying", Occurrence::Varying)];
    let groups = kinds.into_iter().filter_map(|(kind, occurrence)| {
        let creature = |dweller: kinetix_protocol::Dweller| {
            let race = races.find(dweller.race);
            let shown = if dweller.is_known { name(race, dweller.race) } else { Value::Nil };
            Value::map([
                ("number", whole(dweller.race)),
                ("name", shown),
                ("look", look(race, !dweller.is_known)),
                ("is-known", dweller.is_known.into()),
            ])
        };
        let creatures: Vec<_> = known.dwellers(subarea, occurrence).map(creature).collect();
        let is_any = !creatures.is_empty();
        is_any.then(|| Value::map([("kind", kind.into()), ("creatures", Value::List(creatures))]))
    });
    let groups = groups.collect();
    Value::map([("name", named(world.region(subarea)).into()), ("groups", Value::List(groups))])
}

/// What an area got to have its creatures back sooner.
fn donation(area: u16, world: &WorldMap, known: &Known, words: Words<'_>) -> Value {
    let given = known.donated(area);
    let share = if known.price == 0 { 0.0 } else { (given as f64 / known.price as f64).min(1.0) };
    let all = known.donations();
    let lines = all.iter().map(|donated| {
        let values = [("name", named(world.region(donated.area)).into()), ("gold", gold(donated.gold))];
        words("map.donated", &values)
    });
    let overview = if all.is_empty() {
        words("map.no-donations", &[])
    } else {
        [words("map.donations", &[])].into_iter().chain(lines).collect::<Vec<_>>().join("\n")
    };
    Value::map([
        ("given", gold(given)),
        ("price", gold(known.price)),
        ("percent", (share * 100.0).into()),
        ("overview", overview.into()),
    ])
}

/// What is at the side about what was picked.
pub fn picked(picked: Picked, world: &WorldMap, known: &Known, races: &Races, words: Words<'_>) -> Value {
    let mut shown = Vec::new();
    let (area, subarea) = match picked {
        Picked::Area(area) => (world.region(area), None),
        Picked::Subarea(subarea) => (area_of(world, subarea), world.region(subarea)),
        Picked::Passage(at) => {
            let to = known.passages.get(&at).into_iter().flatten();
            let places = to.map(|subarea| place(*subarea, world, known, races)).collect();
            return Value::map([("kind", "passage".into()), ("places", Value::List(places))]);
        }
    };
    if area.is_none() && subarea.is_none() {
        return Value::Nil;
    }
    shown.push(("kind", if subarea.is_some() { "subarea" } else { "area" }.into()));
    if let Some(area) = area {
        shown.push(("area", area.name.to_string().into()));
        shown.push(("percent", known.percent(area.number).map_or(Value::Nil, whole)));
        if !area.is_apart {
            shown.push(("donation", donation(area.number, world, known, words)));
        }
    }
    if let Some(subarea) = subarea {
        let number = subarea.number;
        let (state, found, total) = match known.progress(number, area.map(|area| area.number)) {
            Progress::Closed => ("closed", 0, 0),
            Progress::Waited => ("waited", 0, 0),
            Progress::Found(found, total) => ("found", found, total),
            Progress::Done => ("done", 1, 1),
        };
        let can_reset = state != "done" && known.can_discover(number) && known.current == number;
        shown.extend([
            ("name", subarea.name.to_string().into()),
            ("state", state.into()),
            ("found", whole(found)),
            ("total", whole(total)),
            ("found-percent", (f64::from(found) * 100.0 / f64::from(total.max(1))).into()),
            ("can-reset", can_reset.into()),
            ("places", Value::List(vec![place(number, world, known, races)])),
        ]);
    }
    Value::map(shown)
}

/// A text in the language in use.
pub fn words(stage: &Stage) -> impl Fn(&str, &[(&str, Value)]) -> String {
    |key, values| stage.interface.translate(key, values)
}
