// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::rc::Rc;

use kinetix_core::Position;
use kinetix_protocol::WardrobeRequest;

use super::*;
use crate::arguments::Arguments;
use crate::map::dressed_files;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
/// The files have this outfit, with colors and two addons, and this mount, with none.
const LOOK: u16 = 5;
const MOUNT: u16 = 9;

fn garment(look: u16, name: &str, addons: u8, source: Source) -> Garment {
    Garment { look, name: name.into(), addons, source }
}

fn wardrobe(dressed: Dressed) -> Wardrobe {
    Wardrobe {
        outfit: Outfit { look: LOOK, colors: [1, 2, 3, 200], addons: 1, ..Outfit::default() },
        familiar: 0,
        outfits: vec![
            garment(7, "Mage", 3, Source::Store(70)),
            garment(8, "Golden", 0, Source::Golden),
            garment(LOOK, "Citizen", 3, Source::Owned),
        ],
        mounts: vec![garment(MOUNT, "Horse", 0, Source::Owned), garment(3, "Widow", 0, Source::Store(3))],
        familiars: Vec::new(),
        rides: false,
        dressed,
    }
}

struct Dresser {
    stage: Stage,
    game: Game,
    layouts: Layouts,
    dressing: Dressing,
    now: Instant,
}

impl Dresser {
    fn new(dressed: Dressed) -> Self {
        let given = ["--root", PROJECT, "--language", "en", "--open", "splitter"].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1366, 768, 1.0);
        let game = Game::new(Rc::new(dressed_files(&[])));
        let mut new =
            Self { stage, game, layouts: Layouts::default(), dressing: Dressing::default(), now: Instant::now() };
        new.dressing.hear(&Message::Wardrobe(Box::new(wardrobe(dressed))));
        assert_eq!(new.step(), None);
        assert!(new.stage.interface.is_open(WINDOW));
        new
    }

    fn step(&mut self) -> Option<Order> {
        self.stage.update();
        let order = self.dressing.update(self.now, &self.game, &mut self.stage, &self.layouts);
        self.stage.update();
        self.stage.paint(|_| {});
        assert_eq!(self.stage.problem(), None);
        order
    }

    fn click(&mut self, selector: &str) -> Option<Order> {
        self.stage.click(selector).unwrap_or_else(|| panic!("{selector} is not there"));
        self.step()
    }

    fn set(&mut self, path: &str, value: Value) -> Option<Order> {
        self.stage.change(&format!("{CHOICE}.{path}"), value);
        self.step()
    }

    fn check(&mut self, name: &str, is_on: bool) {
        self.set(&format!("checks.{name}"), is_on.into());
    }

    fn names(&self) -> Vec<String> {
        let Value::List(cards) = self.stage.value("outfit.cards") else { return Vec::new() };
        cards.iter().filter_map(|card| card.get("name")).map(ToString::to_string).collect()
    }

    fn choice(&self) -> &Choice {
        &self.dressing.open.as_ref().unwrap().choice
    }

    fn checks(&self) -> Vec<&'static str> {
        CHECKS.iter().filter(|(check, _)| self.choice().is_on(*check)).map(|(_, name)| *name).collect()
    }
}

#[test]
fn what_is_owned_comes_first_and_the_list_is_filtered() {
    let mut ana = Dresser::new(Dressed::Own { any_mount: false });
    assert_eq!(ana.names(), ["Citizen", "Golden", "Mage"]);
    ana.set("search", "GOLD".into());
    assert_eq!(ana.names(), ["Golden"]);
    ana.set("search", "".into());
    ana.set("mine", true.into());
    assert_eq!(ana.names(), ["Citizen"]);
    // Another kind begins without a filter.
    ana.set("kind", "mounts".into());
    assert_eq!(ana.names(), ["Horse", "Widow"]);
    assert!(!ana.stage.is_true("outfit-choice.mine"));
}

#[test]
fn the_outfit_or_the_mount_is_always_shown() {
    let mut ana = Dresser::new(Dressed::Own { any_mount: false });
    assert_eq!(ana.checks(), ["outfit", "floor", "first-addon"]);
    assert!(ana.choice().checked(Check::Outfit).is_off_limits && ana.choice().checked(Check::Familiar).is_off_limits);
    ana.check("mount", true);
    ana.check("outfit", false);
    assert_eq!(ana.checks(), ["floor", "mount"]);
    assert!(ana.choice().checked(Check::FirstAddon).is_off_limits);
    // Without the mount the outfit comes back, with the addon that it had.
    ana.check("mount", false);
    assert_eq!(ana.checks(), ["outfit", "floor", "first-addon"]);
}

#[test]
fn a_podium_may_have_nothing_on_it() {
    let at = Position { x: 1, y: 2, z: 7 };
    let (pairs, direction) = (vec![(LOOK, 6)], Direction::East);
    let dressed = Dressed::Podium { pairs, at, id: 40, stack: 1, shows_podium: false, shows_outfit: true, direction };
    let mut ana = Dresser::new(dressed);
    assert_eq!(ana.stage.text("outfit.sex"), "male");
    ana.click("outfit-colors icon-button .icon.female");
    assert_eq!((ana.choice().worn().look, ana.stage.text("outfit.sex")), (6, "female".into()));
    ana.check("outfit", false);
    assert_eq!(ana.checks(), ["floor", "podium"]);
    assert!(ana.choice().checked(Check::Podium).is_off_limits);
    ana.click(".turn.to-right");
    let order = ana.click("#ok");
    let Some(Order::Wardrobe(WardrobeRequest::Show { outfit, direction, shows_podium, .. })) = order else {
        panic!("{order:?}");
    };
    assert_eq!((outfit, direction, shows_podium), (Outfit::default(), Direction::North, true));
}

#[test]
fn what_is_chosen_is_asked_for_when_it_is_owned() {
    let mut ana = Dresser::new(Dressed::Own { any_mount: true });
    ana.click(".outfit-card.sold-true");
    assert!(!ana.stage.is_true("outfit.can-confirm"));
    assert_eq!(ana.stage.value("outfit.kinds.0.offer").to_string(), "offer-70");
    assert_eq!(ana.set("press", "ok".into()), None);
    assert!(ana.stage.interface.is_open(WINDOW));
    ana.click(".outfit-card");
    ana.check("mount", true);
    let order = ana.click("#ok");
    let outfit = Outfit { look: LOOK, colors: [1, 2, 3, 0], addons: 1, mount: MOUNT, mount_colors: [0; 4], item: 0 };
    let wear = WardrobeRequest::Wear { outfit, rides: true, familiar: 0, any_mount: true };
    assert_eq!(order, Some(Order::Wardrobe(wear)));
    assert!(!ana.stage.interface.is_open(WINDOW));
}

#[test]
fn a_color_goes_to_the_part_that_is_chosen() {
    let mut ana = Dresser::new(Dressed::Own { any_mount: false });
    assert_eq!(ana.stage.number("outfit-choice.color"), Some(1.0));
    ana.set("part", "secondary".into());
    assert_eq!(ana.stage.number("outfit-choice.color"), Some(3.0));
    ana.set("color", 94.into());
    assert_eq!(ana.choice().colors, [1, 2, 94, 0]);
    // The mount cannot be painted.
    ana.set("kind", "mounts".into());
    assert!(!ana.stage.is_true("outfit.is-painted"));
    ana.set("color", 50.into());
    assert_eq!((ana.choice().colors, ana.choice().mount_colors), ([1, 2, 94, 0], [0; 4]));
}

#[test]
fn looks_are_kept_with_a_name() {
    let mut ana = Dresser::new(Dressed::Own { any_mount: false });
    ana.set("kind", "presets".into());
    assert!(ana.names().is_empty());
    ana.set("press", "new".into());
    assert_eq!(ana.dressing.presets.len(), 1);
    ana.click(".outfit-card.preset");
    ana.set("press", "rename".into());
    assert!(ana.stage.interface.is_open(NAMING));
    ana.stage.change("outfit-name.text", " Hunt ".into());
    ana.set("press", "rename-ok".into());
    assert_eq!(ana.dressing.presets[0].name, "Hunt");
    assert!(!ana.stage.interface.is_open(NAMING));

    // It brings back what it was kept with.
    ana.set("kind", "outfits".into());
    ana.set("color", 94.into());
    ana.check("mount", true);
    ana.set("kind", "presets".into());
    ana.click(".outfit-card.preset");
    assert_eq!(ana.choice().colors, [1, 2, 3, 0]);
    ana.set("press", "delete".into());
    assert!(ana.dressing.presets.is_empty());
    assert!(!ana.stage.is_true("outfit.has-preset"));
    (0..MOST + 5).for_each(|_| drop(ana.set("press", "new".into())));
    assert_eq!(ana.dressing.presets.len(), MOST);
}

#[test]
fn what_was_copied_can_be_pasted() {
    let mut ana = Dresser::new(Dressed::Own { any_mount: false });
    assert!(!ana.stage.is_true("outfit.can-paste"));
    let open = ana.dressing.open.as_mut().unwrap();
    assert!(!open.look_at_clipboard("anything".into()));
    assert!(open.look_at_clipboard(copied_colors([9, 8, 7, 6])));
    ana.set("press", "paste".into());
    assert_eq!(ana.choice().colors, [9, 8, 7, 6]);
    assert_eq!(ana.stage.text("outfit.paste"), "paste-colors");
}

#[test]
fn the_page_of_the_character_only_shows_what_there_is() {
    let mut ana = Dresser::new(Dressed::TriedOutfit);
    assert!(!ana.stage.is_true("outfit.confirms"));
    ana.click("#close");
    let look = |number, name: &str| Look { number, name: name.into(), ..Look::default() };
    let looks = Looks { outfits: vec![look(LOOK, "Citizen")], mounts: vec![look(MOUNT, "Horse")], ..Looks::default() };
    ana.dressing.hear(&Message::Profile(Box::new(Profile::Looks(looks))));
    ana.stage.change("cyclopedia-choice.looks.kind", "mounts".into());
    ana.set("see", u32::from(MOUNT).into());
    assert_eq!(ana.stage.text("outfit.purpose"), "seen");
    assert_eq!(ana.choice().worn().mount, MOUNT);
    assert_eq!(ana.set("press", "ok".into()), None);
}

#[test]
fn every_purpose_has_its_window_in_both_languages() {
    for language in ["en", "pt"] {
        for dressed in [Dressed::TriedMount, Dressed::Hireling(4), Dressed::TriedHireling(vec![(LOOK, 7)])] {
            let mut ana = Dresser::new(dressed);
            ana.stage.interface.set_language(language);
            ana.step();
            ana.click("#close");
            assert!(ana.dressing.open.is_none());
        }
    }
}
