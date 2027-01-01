// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_assets::Achievements;
use kinetix_protocol::{
    Achieved, Belonging, Death, General, Look, Looks, Origin, Outfit, Profile, ProfileBase, ProfilePage, ProfilePart,
    Unseen,
};

use super::*;

const PAGE: &str = "cyclopedia.character";

fn asked(pages: &[ProfilePage]) -> Vec<Order> {
    pages.iter().map(|&page| Order::Profile { player: 0, page }).collect()
}

fn base() -> Profile {
    let outfit = Outfit { look: 131, colors: [1, 2, 3, 4], ..Outfit::default() };
    Profile::Base(ProfileBase { name: "Aurora".into(), level: 120, outfit, ..ProfileBase::default() })
}

fn deaths(page: u16, cause: &str) -> Profile {
    Profile::Deaths(ProfilePart { page, pages: 3, lines: vec![Death { at: 1_700_000_000, cause: cause.into() }] })
}

impl Client {
    fn hear_of(&mut self, profile: Profile) -> Vec<Order> {
        self.cyclopedia.hear(&Message::Profile(Box::new(profile)));
        self.step()
    }

    fn at_character() -> Self {
        let mut client = Self::opened();
        client.stage.change("cyclopedia-choice.tab", "character".into());
        assert_eq!(client.step(), asked(&[ProfilePage::Base, ProfilePage::Account, ProfilePage::General]));
        client
    }

    fn is(&self, part: &str) -> bool {
        self.stage.is_true(&format!("{PAGE}.{part}"))
    }
}

#[test]
fn the_character_is_asked_for_when_its_tab_is_seen() {
    let mut client = Client::at_character();
    assert!(client.is("is-loading") && !client.is("is-known"));
    client.hear_of(base());
    assert_eq!(client.stage.text("cyclopedia.character.name"), "Aurora");
    assert!(client.is("is-known") && client.is("is-loading"));
    client.hear_of(Profile::General(Box::new(General { level: 120, soul: 100, ..General::default() })));
    assert!(!client.is("is-loading"));
    assert_eq!(client.stage.value("cyclopedia.character.general.soul").number(), Some(100.0));
    // Seen again, it is asked for again.
    client.stage.change("cyclopedia-choice.tab", "bestiary".into());
    client.step();
    client.stage.change("cyclopedia-choice.tab", "character".into());
    assert_eq!(client.step().len(), 3);
}

#[test]
fn the_menu_opens_a_part_and_the_lists_turn_their_pages() {
    let mut client = Client::at_character();
    client.hear_of(base());
    client.hear_of(Profile::General(Box::default()));
    assert_eq!(
        client.texts("cyclopedia.character.menu", "to"),
        ["general", "deaths", "achievements", "belongings", "looks"]
    );
    client.stage.change("cyclopedia-choice.character-page", "deaths".into());
    assert_eq!(client.step(), asked(&[ProfilePage::Deaths(1)]));
    client.hear_of(deaths(1, "a rat"));
    assert!(client.is("deaths.is-first") && !client.is("deaths.is-last"));

    client.stage.change("cyclopedia-choice.character-turn", Value::Number(1.0));
    assert_eq!(client.step(), asked(&[ProfilePage::Deaths(2)]));
    // Neither button works until it comes, and the lines stay there.
    assert!(client.is("deaths.is-first") && client.is("deaths.is-last") && !client.is("is-loading"));
    assert_eq!(client.texts("cyclopedia.character.deaths.lines", "text"), ["a rat"]);
    client.stage.change("cyclopedia-choice.character-turn", Value::Number(1.0));
    assert_eq!(client.step(), []);
    client.hear_of(deaths(2, "a bat"));
    assert!(!client.is("deaths.is-first") && !client.is("deaths.is-last"));
    assert_eq!(client.texts("cyclopedia.character.deaths.lines", "text"), ["a bat"]);
}

#[test]
fn what_may_not_be_seen_is_said_once() {
    let mut client = Client::at_character();
    let page = ProfilePage::General.number();
    client.hear_of(Profile::Unseen { page, why: Unseen::NoData });
    assert!(client.stage.interface.is_open("notice"));
    assert_eq!(client.stage.text("notice.about"), "no-character-data");
    client.stage.close("notice");
    // One that nobody waits for says nothing.
    client.hear_of(Profile::Unseen { page, why: Unseen::NoData });
    assert!(!client.stage.interface.is_open("notice"));
}

fn achievements() -> Achievements {
    let one = |number: u8, name: &str, grade: u8| {
        group(3, &[&[8, number][..], &group(2, name.as_bytes()), &group(3, b"About it."), &[32, grade]].concat())
    };
    Achievements::read(&[one(1, "Zeal", 1), one(2, "Ardor", 3), one(3, "Calm", 2)].concat()).unwrap()
}

fn turn_to(client: &mut Client, page: &str) -> Vec<Order> {
    client.stage.change("cyclopedia-choice.character-page", page.into());
    client.step()
}

#[test]
fn the_achievements_are_told_by_grade_and_the_locked_ones_come_from_the_files() {
    let mut client = Client::at_character();
    client.game.achievements = achievements();
    assert_eq!(turn_to(&mut client, "achievements"), asked(&[ProfilePage::Achievements]));
    let own = |number, at, secret| Achieved { number, at, secret };
    let secret = own(9, 300_000, Some(("Burrow".into(), "Deep.".into(), 2)));
    let own = vec![own(1, 200_000, None), secret, own(77, 1, None)];
    client.hear_of(Profile::Achievements(kinetix_protocol::Achievements { points: 12, secrets: 40, own }));
    let names = |client: &Client| client.texts("cyclopedia.achievements.lines", "name");
    // One that the files do not know has no name to be shown.
    assert_eq!(names(&client), ["Burrow", "Zeal"]);
    let number = |path: &str| client.stage.number(&format!("cyclopedia.achievements.{path}"));
    assert_eq!((number("points"), number("secret.own"), number("secret.all")), (Some(12.0), Some(1.0), Some(40.0)));
    assert_eq!((number("regular.own"), number("regular.all")), (Some(2.0), Some(3.0)));

    client.stage.change("cyclopedia-choice.achievements.filter", "all".into());
    client.stage.change("cyclopedia-choice.achievements.order", "date".into());
    client.step();
    assert_eq!(names(&client), ["Burrow", "Zeal", "Ardor", "Calm"]);
    // Nothing that is locked has a date.
    client.stage.change("cyclopedia-choice.achievements.filter", "locked".into());
    client.step();
    assert_eq!(client.stage.text("cyclopedia-choice.achievements.order"), "name");
    client.stage.change("cyclopedia-choice.achievements.order", "grade".into());
    client.step();
    assert_eq!(names(&client), ["Ardor", "Calm"]);
}

#[test]
fn the_belongings_are_counted_in_the_places_that_were_chosen() {
    let mut client = Client::at_character();
    assert_eq!(turn_to(&mut client, "belongings"), asked(&[ProfilePage::Belongings]));
    let carried = Belonging { item: 3031, inventory: 50, stash: 20_000, ..Belonging::default() };
    let away = Belonging { item: 3035, depot: 7, ..Belonging::default() };
    client.hear_of(Profile::Belongings(vec![away, carried]));
    let line = |client: &Client, part: &str| match client.stage.value("cyclopedia.belongings.lines") {
        Value::List(lines) => lines.iter().filter_map(|line| line.get(part)?.number()).collect::<Vec<_>>(),
        _ => Vec::new(),
    };
    assert_eq!((line(&client, "item"), line(&client, "total")), (vec![3031.0], vec![50.0]));
    client.stage.change("cyclopedia-choice.belongings.stash", true.into());
    client.stage.change("cyclopedia-choice.belongings.depot", true.into());
    client.step();
    assert_eq!((line(&client, "item"), line(&client, "total")), (vec![3031.0, 3035.0], vec![20_050.0, 7.0]));
    client.stage.change("cyclopedia-choice.belongings.search", "sword".into());
    client.step();
    assert_eq!(line(&client, "item"), Vec::<f64>::new());
}

#[test]
fn the_appearances_are_chosen_by_kind_and_by_where_they_come_from() {
    let mut client = Client::at_character();
    assert_eq!(turn_to(&mut client, "looks"), asked(&[ProfilePage::Looks]));
    let look = |name: &str, origin| Look { number: 128, name: name.into(), addons: 1, origin };
    let outfits = vec![look("Citizen", Origin::Standard), look("Warmaster", Origin::Store)];
    let mounts = vec![look("War Bear", Origin::Quest), look("Gear", Origin::Store)];
    client.hear_of(Profile::Looks(Looks { outfits, mounts, ..Looks::default() }));
    let names = |client: &Client| client.texts("cyclopedia.looks.lines", "name");
    assert_eq!(names(&client), ["Citizen", "Warmaster"]);
    client.stage.change("cyclopedia-choice.looks.origin", "store".into());
    client.step();
    assert_eq!(names(&client), ["Warmaster"]);
    // Only the mounts keep what was chosen before.
    client.stage.change("cyclopedia-choice.looks.kind", "mounts".into());
    client.step();
    assert_eq!(names(&client), ["Gear"]);
    client.stage.change("cyclopedia-choice.looks.kind", "familiars".into());
    client.step();
    assert_eq!(
        (names(&client), client.stage.text("cyclopedia-choice.looks.origin")),
        (Vec::<String>::new(), "all".to_owned())
    );
}
