// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_protocol::{Death, General, Outfit, Profile, ProfileBase, ProfilePage, ProfilePart, Unseen};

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
    assert_eq!(client.texts("cyclopedia.character.menu", "to"), ["general", "deaths"]);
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
