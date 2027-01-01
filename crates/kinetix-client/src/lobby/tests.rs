// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_net::Occasion;

use super::*;
use crate::arguments::Arguments;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
/// Some day of January of 2027 at noon in Berlin.
const fn january(day: u32) -> u32 {
    1_798_801_200 + (day - 1) * 86_400
}

fn occasion(name: &str, days: [u32; 2], priority: u32, mark: Option<u32>) -> Occasion {
    Occasion {
        name: name.into(),
        about: format!("About {name}."),
        begins: january(days[0]),
        ends: january(days[1]),
        color: "#112233".into(),
        color_away: "#445566".into(),
        priority,
        mark,
    }
}

fn stage() -> Stage {
    let given = ["--root", PROJECT].map(str::to_owned);
    let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
    stage.set_view(1280, 720, 1.0);
    stage
}

fn names(calendar: &Calendar, now: u32) -> [Vec<String>; 2] {
    calendar.columns(now).map(|column| {
        let Some(Value::List(events)) = column.get("events").cloned() else { return Vec::new() };
        events.iter().map(|event| event.get("text").unwrap().to_string()).collect()
    })
}

#[test]
fn an_event_begins_and_ends_when_the_server_saves() {
    let calendar = Calendar::new(vec![
        occasion("Later", [9, 10], 0, None),
        occasion("Zeal", [5, 7], 1, None),
        occasion("Arena", [5, 6], 1, None),
        occasion("Also Later", [9, 12], 9, None),
    ]);
    let save = |day| january(day) - 2 * 3600;
    assert_eq!(names(&calendar, save(5) - 1), [vec![], vec!["Arena", "Zeal"]]);
    assert_eq!(names(&calendar, save(5)), [vec!["Arena", "Zeal"], vec!["Later", "Also Later"]]);
    assert_eq!(names(&calendar, save(6)), [vec!["Zeal"], vec!["Later", "Also Later"]]);
    assert_eq!(names(&calendar, save(12)), [Vec::<&str>::new(), vec![]]);
    assert!(calendar.has_new(save(6) - 1) && !calendar.has_new(save(6)) && !calendar.has_new(save(5) - 1));
    assert_eq!((calendar.changes_at(save(5)), calendar.changes_at(save(12))), (Some(save(6)), None));
}

#[test]
fn a_month_has_six_weeks_and_says_where_events_begin_and_end() {
    let mut stage = stage();
    let many = (0..5).map(|number| occasion(&format!("Event {number}"), [4, 6], number, None));
    let marked = [
        occasion("Winter", [4, 5], 0, Some(0)),
        occasion("Gift", [4, 4], 0, Some(1)),
        occasion("?", [4, 4], 0, Some(7)),
    ];
    let calendar = Calendar::new(many.chain(marked).collect());
    let month = calendar.month(january(3), 0, &stage.interface);
    stage.change("month", month);
    let text = |path: &str| stage.text(&format!("month.{path}"));
    assert_eq!((text("caption"), text("time")), ("January 2027".into(), "2027-01-03, 12:00 CET".into()));
    assert_eq!((text("weeks.0.days.0.number"), text("weeks.0.days.0.kind")), ("28".into(), "away".into()));
    assert_eq!((text("weeks.1.days.0.number"), text("weeks.1.days.0.kind")), ("4".into(), "near".into()));
    // Three lines fit, and the others are only told.
    assert_eq!(
        (text("weeks.1.days.0.events.0.text"), text("weeks.1.days.1.events.0.text")),
        ("*Event 0".into(), "Event 0".into())
    );
    assert!(
        stage.value("month.weeks.1.days.0.events.3") == Value::Nil
            && text("weeks.1.days.0.about").ends_with("About Event 4.")
    );
    assert_eq!(
        (text("weeks.1.days.0.marks.0.name"), text("weeks.1.days.0.marks.1.name")),
        ("season".into(), "reward".into())
    );
    assert!(
        stage.value("month.weeks.1.days.0.marks.2") == Value::Nil && !text("weeks.1.days.0.about").contains("Winter")
    );
    let room = |path: &str, count: usize, name: &str| -> f64 {
        (0..count).map(|at| stage.value(&format!("month.{path}.{at}.{name}")).number().unwrap()).sum()
    };
    assert_eq!((room("weeks", 6, "height"), room("weeks.0.days", 7, "width")), (410.0, 747.0));
    assert_eq!(calendar.month(january(3), 11, &stage.interface).get("caption").unwrap().to_string(), "December 2027");
}

#[test]
fn what_the_site_told_is_seen_and_the_calendar_turns() {
    let mut stage = stage();
    let mut lobby = Lobby::default();
    let now = Instant::now();
    lobby.open(None, &mut stage, || {});
    lobby.update(now, &mut stage);
    assert!(stage.text("lobby.title") == "Hint" && stage.text("lobby.border") == "#00000000");
    let today = clock::now();
    let new = Occasion { begins: today - 86_400, ends: today + 5 * 86_400, ..occasion("Now", [1, 1], 0, None) };
    lobby.hear(Posted::Occasions(vec![new]), today);
    let advice = |title: &str, until| Advice { title: title.into(), text: "Text".into(), from: None, until };
    lobby.hear(Posted::Advice(vec![advice("Old", Some(1)), advice("Good", None)]), today);
    lobby.update(now, &mut stage);
    lobby.update(now + BREATH, &mut stage);
    assert_eq!((stage.text("lobby.title"), stage.text("lobby.now.events.0.text")), ("Good".into(), "Now".into()));
    // Yesterday at this hour may be before the save: then it is a day older than what is new.
    let is_new = lobby.calendar.has_new(today);
    assert_eq!(stage.text("lobby.border"), if is_new { "#ffffffff" } else { "#00000000" });
    lobby.update(now + BREATH * 2 * BREATHS, &mut stage);
    assert!(stage.text("lobby.border") == "#00000000" && lobby.breathes.is_none());

    stage.update();
    stage.paint(|_| {});
    stage.click("#open-calendar").unwrap();
    stage.update();
    lobby.update(now, &mut stage);
    assert!(stage.interface.is_open("event-calendar") && stage.is_true("calendar.is-first"));
    stage.change(MONTH, Value::Number(99.0));
    lobby.update(now, &mut stage);
    assert!(stage.is_true("calendar.is-last") && !stage.is_true("calendar.is-first"));
    lobby.close(&mut stage);
    assert!(!stage.interface.is_open("event-calendar") && !stage.interface.is_open(WINDOW));
}

#[test]
fn another_advice_is_told_each_time() {
    let mut lobby = Lobby { advice: vec![Advice::default(); 3], ..Lobby::default() };
    for now in 0..9 {
        let before = lobby.told;
        lobby.tell(now);
        assert!(lobby.told.is_some() && lobby.told != before);
    }
    lobby.advice.clear();
    lobby.tell(1);
    assert_eq!(lobby.told, None);
}

#[test]
fn nobody_is_boosted_until_the_site_tells_who() {
    let mut stage = stage();
    let mut lobby = Lobby::default();
    lobby.open(None, &mut stage, || {});
    lobby.hear(Posted::Boosted { creature: 0, boss: 0 }, clock::now());
    lobby.update(Instant::now(), &mut stage);
    lobby.show_boosted(|| anyhow::bail!("nobody is looked for"), &mut stage);
    stage.update();
    assert_eq!((lobby.has_looked, stage.value("lobby.creature")), (false, Value::Nil));
    stage.paint(|_| {});
    assert!(stage.interface.area(".nobody").is_some());
}
