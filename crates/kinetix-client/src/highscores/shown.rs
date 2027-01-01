// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the window shows, with the names already as they are read.

use kinetix_protocol::{Highscores, Measure, Ranked};
use kinetix_ui::{Interface, Value};

/// By the number the server gives them, and where the texts are.
pub type Names = (&'static str, &'static [(i32, &'static str)]);

pub const VOCATIONS: Names = (
    "highscores.vocations",
    &[(-1, "all"), (0, "none"), (1, "knight"), (2, "paladin"), (3, "sorcerer"), (4, "druid"), (5, "monk")],
);
/// Those who were promoted come after the others, each one 10 numbers later.
const PROMOTED: [(u8, &str); 5] =
    [(11, "elite-knight"), (12, "royal-paladin"), (13, "master-sorcerer"), (14, "elder-druid"), (15, "exalted-monk")];
/// The numbers are those of the official site.
pub const CATEGORIES: Names = (
    "highscores.categories",
    &[
        (0, "experience"),
        (1, "fist"),
        (2, "club"),
        (3, "sword"),
        (4, "axe"),
        (5, "distance"),
        (6, "shielding"),
        (7, "fishing"),
        (8, "magic"),
        (9, "loyalty"),
        (10, "achievements"),
        (11, "charms"),
        (12, "drome"),
        (13, "taint"),
        (14, "bosses"),
        (15, "bounty"),
        (16, "weekly"),
        (18, "phosphorus"),
    ],
);
/// What may be done to other characters in a world, by number.
pub const KINDS: [&str; 5] = ["open", "optional", "hardcore", "retro-open", "retro-hardcore"];
/// How much the worlds are protected, from -1.
pub const PROTECTIONS: [&str; 4] = ["any", "none", "protected", "since-start"];

/// The name of each one in this language. One that is not known is called as the server does.
pub fn named<T: Copy + Into<i32>>(list: &[(T, String)], names: Names, interface: &Interface) -> Vec<(T, String)> {
    let (texts, known) = names;
    let one = |(number, name): &(T, String)| {
        let known = known.iter().find(|(known, _)| *known == (*number).into());
        let text = known.map(|(_, key)| interface.translate(&format!("{texts}.{key}"), &[]));
        (*number, text.unwrap_or_else(|| name.clone()))
    };
    list.iter().map(one).collect()
}

fn name_of<T: Copy + PartialEq>(list: &[(T, String)], number: T) -> Value {
    list.iter().find(|(known, _)| *known == number).map_or(Value::Nil, |(_, name)| name.as_str().into())
}

fn texts(list: impl IntoIterator<Item = impl Into<Value>>) -> Value {
    Value::List(list.into_iter().map(Into::into).collect())
}

pub fn page(of: &Highscores, now: u32, interface: &Interface) -> Vec<(&'static str, Value)> {
    let worlds = [""].into_iter().chain(of.worlds.iter().map(String::as_str));
    let vocations = named(&of.vocations, VOCATIONS, interface);
    let categories = named(&of.categories, CATEGORIES, interface);
    let rows = (0_u8..).zip(&of.rows).map(|(place, one)| row(one, of.chosen == Some(place), interface));
    let measure = match of.measure {
        Measure::Level => "level",
        Measure::Points => "points",
        Measure::Score => "score",
    };
    vec![
        ("worlds", texts(worlds)),
        ("protections", texts(PROTECTIONS)),
        ("vocations", texts(vocations.into_iter().map(|(_, name)| name))),
        ("categories", texts(categories.into_iter().map(|(_, name)| name))),
        ("rows", Value::List(rows.collect())),
        ("has-titles", of.has_titles.into()),
        ("measure", measure.into()),
        ("page", f64::from(of.page).into()),
        ("pages", f64::from(of.pages).into()),
        ("is-first", (of.page <= 1).into()),
        ("is-last", (of.page >= of.pages).into()),
        ("made", made(now.saturating_sub(of.made_at), interface).into()),
    ]
}

/// What was asked for, as the player would choose it.
pub fn choice(of: &Highscores, interface: &Interface) -> Value {
    let kinds = (0_u8..).zip(KINDS).map(|(number, name)| (name, of.kinds.contains(&number).into()));
    let protection = (-1..).zip(PROTECTIONS).find(|(number, _)| *number == of.protection);
    Value::map([
        ("world", of.world.as_str().into()),
        ("protection", protection.map_or("any", |(_, name)| name).into()),
        ("vocation", name_of(&named(&of.vocations, VOCATIONS, interface), of.vocation)),
        ("category", name_of(&named(&of.categories, CATEGORIES, interface), of.category)),
        ("kinds", Value::map(kinds)),
    ])
}

fn row(one: &Ranked, is_chosen: bool, interface: &Interface) -> Value {
    let base = VOCATIONS.1.iter().find(|(number, _)| *number == i32::from(one.vocation));
    let promoted = PROMOTED.iter().find(|(number, _)| *number == one.vocation);
    let vocation = base.map(|(_, name)| *name).or_else(|| promoted.map(|(_, name)| *name));
    let vocation = vocation.map(|name| interface.translate(&format!("highscores.vocations.{name}"), &[]));
    #[expect(clippy::cast_precision_loss, reason = "it is only read, and no score is so high")]
    let points = interface.number(one.points as f64);
    Value::map([
        ("rank", one.rank.to_string().into()),
        ("name", one.name.as_str().into()),
        ("vocation", vocation.unwrap_or_default().into()),
        ("world", one.world.as_str().into()),
        ("level", one.level.to_string().into()),
        ("title", one.title.as_str().into()),
        ("points", points.into()),
        ("is-own", one.is_own.into()),
        ("is-chosen", is_chosen.into()),
    ])
}

/// How long ago it was made, in seconds up to a minute and in whole minutes after that, as the official client does.
fn made(ago: u32, interface: &Interface) -> String {
    let (key, count) = if ago <= 60 { ("seconds", ago) } else { ("minutes", ago.div_ceil(60)) };
    interface.translate(&format!("highscores.made-{key}"), &[("count", f64::from(count).into())])
}
