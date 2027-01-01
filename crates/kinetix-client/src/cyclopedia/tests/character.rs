// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_assets::Achievements;
use kinetix_protocol::{
    Achieved, Against, Augment, Belonging, Bought, Death, Defence, General, Look, Looks, Miscellany, OfSkill, Offence,
    Origin, Outfit, Profile, ProfileBase, ProfilePage, ProfilePart, Resistance, Title, Unseen,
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
        ["general", "deaths", "achievements", "belongings", "looks", "bought", "titles"]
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

fn seen<'a>(value: &'a Value, path: &str) -> &'a Value {
    path.split('.').fold(value, |value, part| value.get(part).unwrap_or_else(|| panic!("{part} of {path}")))
}

#[test]
fn each_strength_says_where_it_comes_from() {
    let mut client = Client::at_character();
    client.hear_of(base());
    client.stage.change("cyclopedia-choice.character-page", "offence".into());
    assert_eq!(client.step(), asked(&[ProfilePage::Offence]));
    let skill = OfSkill { skill: 8, part: 0.0, amount: 100.0 };
    client.hear_of(Profile::Offence(Box::new(Offence {
        flat_bonus: [24, 24, 0],
        attack: [180, 24, 56],
        skill,
        critical_chance: [0.15, 0.05, 0.1, 0.0, 0.0, 0.0, 0.0],
        accuracy: vec![(1, 0.9), (2, 0.9), (3, 0.75)],
        perfect_shot: [0, 0, 0, 65, 0, 0, 0],
        of_skills: [vec![OfSkill { skill: 8, part: 0.1, amount: 10.5 }], vec![], vec![]],
        against: Against { powerful: 0.02, beasts: vec![("Dragon".into(), 0.05)] },
        ..Offence::default()
    })));
    assert!(!client.is("is-loading"));
    let page = client.stage.value("cyclopedia.character.offence");
    // Only one part: it is the number itself.
    assert_eq!(seen(&page, "left.0.parts"), &Value::Nil);
    assert_eq!(seen(&page, "left.1.parts.2.text"), &"strength.skills.sword".into());
    assert_eq!(seen(&page, "left.2.parts.1.text"), &"strength.powerful".into());
    assert_eq!(seen(&page, "left.3.parts.0.percent"), &10.0.into());
    assert!(page.get("left").unwrap().get("4").is_none(), "nothing else was told");
    assert_eq!(seen(&page, "has-critical"), &true.into());
    assert_eq!((seen(&page, "critical.0.value"), seen(&page, "critical.0.unit")), (&15.0.into(), &"%".into()));
    assert_eq!(seen(&page, "right.0.parts.0.last"), &2.into());
    assert_eq!(seen(&page, "right.1.parts.0.first"), &4.into());
    client.stage.update();
}

#[test]
fn what_makes_the_damage_worse_is_seen() {
    let mut client = Client::at_character();
    client.hear_of(base());
    client.stage.change("cyclopedia-choice.character-page", "defence".into());
    assert_eq!(client.step(), asked(&[ProfilePage::Defence]));
    client.hear_of(Profile::Defence(Box::new(Defence {
        mitigation: [0.055, 1.05, 0.02, 0.03, 1.0],
        magic_shield: (120, 100, 1.2),
        resistances: vec![Resistance { element: 1, part: -0.05 }, Resistance { element: 9, part: 0.1 }],
        ..Defence::default()
    })));
    let page = client.stage.value("cyclopedia.character.defence");
    assert_eq!(seen(&page, "left.2.text"), &"skills.mitigation".into());
    assert_eq!(seen(&page, "left.2.parts.2.sign"), &"* ".into());
    assert!(seen(&page, "left.2.parts").get("3").is_none(), "what multiplies by one changes nothing");
    assert_eq!(seen(&page, "left.3.parts.1.value"), &120.0.into());
    assert_eq!((seen(&page, "right.0.change"), seen(&page, "right.1.change")), (&"same".into(), &"worse".into()));
    assert_eq!(
        (seen(&page, "right.7.element"), seen(&page, "right.7.change")),
        (&"life-drain".into(), &"better".into())
    );
}

#[test]
fn better_spells_are_told_once_each() {
    let mut client = Client::at_character();
    client.hear_of(base());
    client.stage.change("cyclopedia-choice.character-page", "misc".into());
    assert_eq!(client.step(), asked(&[ProfilePage::Miscellany]));
    let augment = |spell, kind, amount| Augment { spell, kind, amount };
    client.hear_of(Profile::Miscellany(Box::new(Miscellany {
        blessings: (2, 7),
        concoctions: vec![(3725, 3_660)],
        augments: [
            vec![augment(9, 6, -2.0), augment(1, 8, 1.0), augment(9, 2, 0.05), augment(9, 99, 1.0)],
            vec![],
            vec![],
        ],
        ..Miscellany::default()
    })));
    let page = client.stage.value("cyclopedia.misc");
    assert_eq!(seen(&page, "origins.0.spells.0.parts.0.value"), &Value::Nil);
    let sword = seen(&page, "origins.0.spells.1.parts");
    assert_eq!((seen(sword, "0.value"), seen(sword, "0.unit")), (&(-2.0).into(), &"s".into()));
    assert_eq!((seen(sword, "1.value"), sword.get("2")), (&5.0.into(), None));
    assert_eq!(seen(&page, "concoctions.0.thing.count"), &"1h01".into());
    assert!(seen(&page, "stats").get("0").is_none());
}

#[test]
fn what_was_bought_says_what_there_is_none_of() {
    let mut client = Client::at_character();
    client.hear_of(base());
    client.stage.change("cyclopedia-choice.character-page", "bought".into());
    assert_eq!(client.step(), asked(&[ProfilePage::Bought]));
    client.hear_of(Profile::Bought(Bought {
        boosts: (2_759, 90_000),
        blessings: vec![("Twist of Fate".into(), 2)],
        has_weekly_tasks: true,
        // The last is a job that nobody knows.
        hireling_jobs: vec![0, 3, 9],
        house_items: vec![(3043, "Statue".into(), 2)],
        ..Bought::default()
    }));
    let page = client.stage.value("cyclopedia.character.bought");
    assert_eq!((seen(&page, "store-boost"), seen(&page, "daily-boost")), (&"00:45".into(), &"25:00".into()));
    assert_eq!((seen(&page, "weekly-tasks"), seen(&page, "charm-expansion")), (&"yes".into(), &"no".into()));
    assert_eq!(seen(&page, "blessings.0.count"), &2.into());
    assert_eq!((seen(&page, "jobs.1"), seen(&page, "jobs").get("2")), (&"steward".into(), None));
    assert_eq!(seen(&page, "house-items.0.thing.id"), &3043.into());
    assert_eq!(seen(&page, "dresses"), &Value::Nil);
}

#[test]
fn a_title_is_searched_and_chosen() {
    let mut client = Client::at_character();
    client.hear_of(base());
    client.stage.change("cyclopedia-choice.character-page", "titles".into());
    assert_eq!(client.step(), asked(&[ProfilePage::Titles]));
    let title = |number, name: &str, is_permanent, is_unlocked| Title {
        number,
        name: name.into(),
        about: String::new(),
        is_permanent,
        is_unlocked,
    };
    let all = vec![title(3, "trolltrasher", true, true), title(1, "Apex", true, false), title(2, "Bane", false, false)];
    client.hear_of(Profile::Titles { shown: 2, all });
    let names = |client: &Client| {
        let lines = client.stage.value("cyclopedia.titles.lines");
        ["0", "1", "2"].map(|place| lines.get(place).map(|line| seen(line, "name").clone()))
    };
    assert_eq!(names(&client), ["Apex", "Bane", "trolltrasher"].map(|name| Some(name.into())));
    let page = client.stage.value("cyclopedia.titles");
    assert_eq!((seen(&page, "worn"), seen(&page, "is-waiting")), (&"Bane".into(), &true.into()));

    client.stage.change("cyclopedia-choice.titles.filter", "permanent".into());
    client.stage.change("cyclopedia-choice.titles.search", "TROLL".into());
    client.stage.change("cyclopedia-choice.titles.line", 3.into());
    client.step();
    assert_eq!(names(&client), [Some("trolltrasher".into()), None, None]);
    assert_eq!(seen(&client.stage.value("cyclopedia.titles"), "lines.0.can-be-chosen"), &true.into());

    let mut choose = |number: u32| {
        client.stage.change("cyclopedia-choice.title", number.into());
        client.step()
    };
    let base = Order::Profile { player: 0, page: ProfilePage::Base };
    assert_eq!(choose(3), [Order::ShowTitle(3), base.clone()]);
    assert_eq!(choose(0), [Order::ShowTitle(0), base]);
    // What is locked for good, what is not there and what is already shown ask for nothing.
    assert_eq!((choose(1), choose(200), choose(2)), (vec![], vec![], vec![]));
}

#[test]
fn the_character_itself_opens_what_it_wears() {
    use kinetix_protocol::{Seen, Worn, WornThing};

    let mut client = Client::at_character();
    client.stage.click(".character-box").unwrap();
    assert_eq!(client.step(), asked(&[ProfilePage::Worn]));
    let blade = Seen { name: "blade".into(), ..Seen::default() };
    let things = vec![WornThing { slot: 6, thing: blade }];
    client.hear_of(Profile::Worn(Worn { name: "Ana".into(), things, ..Worn::default() }));
    let name = |client: &Client| client.stage.text("cyclopedia.character.worn.name");
    assert_eq!(name(&client), "Ana");
    for expected in ["blade", "Ana"] {
        client.stage.change("cyclopedia-choice.worn.slot", "left-hand".into());
        assert_eq!((client.step(), name(&client).as_str()), (vec![], expected));
    }
}
