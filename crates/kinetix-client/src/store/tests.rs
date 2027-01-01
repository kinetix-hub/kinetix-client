// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The windows of the store, with the real files and without a window of the system.

use kinetix_core::Position;
use kinetix_protocol::{
    Greeting, StoreAmount, StoreAnswer, StoreBanner, StoreLine, StoreLook, StoreMark, StoreQuestion, StoreTrouble,
};
use kinetix_ui::Key;

use super::*;
use crate::arguments::Arguments;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

struct Client {
    stage: Stage,
    store: Store,
    state: State,
    now: Instant,
}

fn product(name: &str, offers: &[(u32, u16, u32)]) -> StoreProduct {
    let amount = |(offer, count, price): &(u32, u16, u32)| StoreAmount {
        offer: *offer,
        count: *count,
        price: *price,
        in_transferable: true,
        ..StoreAmount::default()
    };
    StoreProduct {
        name: name.to_owned(),
        amounts: offers.iter().map(amount).collect(),
        look: StoreLook::Picture("Product.png".into()),
        can_be_tried: false,
        group: String::new(),
        popularity: 0,
        new_until: 0,
        asks: false,
        contents: Vec::new(),
    }
}

fn link(target: StoreTarget) -> StoreLink {
    StoreLink { target, sorting: 0, from: FROM_STORE }
}

fn home() -> StorePage {
    let banner = |number: u32| StoreBanner {
        picture: format!("home/{number}.png"),
        opens: StoreLink { target: StoreTarget::Offer(number), sorting: 0, from: 2 },
    };
    StorePage {
        title: "Home".into(),
        products: vec![product("New Mount", &[(9, 1, 870)])],
        end: StoreEnd::Home { banners: vec![banner(50), banner(51)], seconds: 10 },
        ..StorePage::default()
    }
}

fn potions() -> StorePage {
    let mut health = product("Health Potion", &[(1, 100, 18), (2, 250, 41)]);
    (health.popularity, health.group) = (5, "Health".into());
    let mut mana = product("Mana Potion", &[(3, 1, 11)]);
    (mana.popularity, mana.group, mana.new_until) = (9, "Mana".into(), 77);
    mana.amounts[0].takes_tokens = true;
    let mut blocked = product("A Blessing", &[(4, 1, 5)]);
    blocked.amounts[0].refusals = Some(vec![0, 7]);
    StorePage {
        title: "Potions".into(),
        groups: vec!["Health".into(), "Mana".into()],
        refusals: vec!["You have it already.".into()],
        products: vec![health, mana, blocked],
        ..StorePage::default()
    }
}

impl Client {
    fn new(language: &str) -> Self {
        let given = ["--root", PROJECT, "--language", language, "--open", "button-bar"].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1366, 768, 1.0);
        let mut state = State::default();
        for message in [
            Message::Coins { all: 100, transferable: 60 },
            Message::Resource { kind: COSMETIC_TOKENS, amount: 12 },
            Message::Greeting(Greeting {
                player: 1,
                beat: 50,
                speed: [0.0; 3],
                changes_pvp_frame: false,
                has_expert_mode: false,
                store_images: String::new(),
                coins_in_a_pack: 25,
                chooses_who_finds: false,
            }),
        ] {
            let _ = state.apply(&message, &|_| false);
        }
        let _ = Position::default();
        let mut client = Self { stage, store: Store::default(), state, now: Instant::now() };
        client.store.close(&mut client.stage);
        client
    }

    fn step(&mut self) -> Vec<StoreRequest> {
        self.stage.update();
        let orders = self.store.update(self.now, &self.state, &mut self.stage);
        self.stage.update();
        self.stage.paint(|_| {});
        assert_eq!(self.stage.problem(), None);
        let texts = self.stage.interface.texts().collect::<Vec<_>>().join(" | ");
        assert!(!texts.contains("store."), "{texts}");
        let request = |order| match order {
            Order::Store(request) => request,
            other => panic!("{other:?}"),
        };
        orders.into_iter().map(request).collect()
    }

    fn hear(&mut self, news: StoreNews) -> Vec<StoreRequest> {
        self.store.hear(&Message::Store(Box::new(news)));
        self.step()
    }

    fn click(&mut self, selector: &str) -> Vec<StoreRequest> {
        self.stage.click(selector).unwrap_or_else(|| panic!("nothing matches '{selector}'"));
        self.step()
    }

    fn choose(&mut self, name: &str, value: Value) -> Vec<StoreRequest> {
        self.stage.change(&format!("{CHOICE}.{name}"), value);
        self.step()
    }

    fn wait(&mut self, milliseconds: u64) -> Vec<StoreRequest> {
        self.now += Duration::from_millis(milliseconds);
        self.step()
    }

    fn names(&self) -> Vec<String> {
        let Value::List(cards) = self.stage.value("store.cards") else { return Vec::new() };
        cards.iter().filter_map(|card| card.get("name")).map(ToString::to_string).collect()
    }

    fn says(&self, text: &str) -> bool {
        self.stage.interface.texts().any(|own| own.contains(text))
    }

    /// With the potions on the screen.
    fn at_potions(language: &str) -> Self {
        let mut client = Self::new(language);
        client.choose("open", "button".into());
        client.hear(StoreNews::Page(potions()));
        assert!(client.stage.interface.is_open(WINDOW));
        client
    }
}

#[test]
fn the_button_opens_it_when_the_first_page_comes() {
    let mut client = Client::new("en");
    assert!(client.hear(StoreNews::Page(home())).is_empty() && !client.stage.interface.is_open(WINDOW));
    client.hear(StoreNews::Button { has_sale: true, has_new: false });
    client.hear(StoreNews::ButtonOpens(link(StoreTarget::Offer(3))));
    assert!(client.stage.is_true("store.button.has-sale"));
    assert_eq!(
        client.click("#button-bar .store"),
        [StoreRequest::Open, StoreRequest::Show(link(StoreTarget::Offer(3)))]
    );
    assert!(!client.stage.interface.is_open(WINDOW));
    client.hear(StoreNews::Page(home()));
    assert!(client.stage.interface.is_open(WINDOW) && client.says("New Mount"));
    client.click("#store #close");
    assert!(!client.stage.interface.is_open(WINDOW));
    client.step();
    // Where it leads is only for the first time.
    assert_eq!(client.click("#button-bar .store"), [StoreRequest::Open]);
}

#[test]
fn something_outside_of_it_opens_a_page() {
    let mut client = Client::new("en");
    let known = |target| StoreLink { target, sorting: 0, from: FROM_WINDOW };
    let asked = client.choose("open", "blessings".into());
    assert_eq!(asked, [StoreRequest::Open, StoreRequest::Show(known(StoreTarget::KnownPage(2)))]);
    let asked = client.choose("open", "death-redemption".into());
    assert_eq!(asked[1], StoreRequest::Show(known(StoreTarget::KnownOffer(11))));
}

#[test]
fn the_large_pictures_take_turns() {
    let mut client = Client::new("en");
    client.choose("open", "button".into());
    client.hear(StoreNews::Page(home()));
    let picture = |client: &Client| client.stage.text("store.banner.picture");
    assert_eq!(picture(&client), "home/50.png");
    client.wait(9_000);
    assert_eq!(picture(&client), "home/50.png");
    client.wait(1_000);
    assert_eq!(picture(&client), "home/51.png");
    client.click("#store .turn.next");
    assert_eq!(picture(&client), "home/50.png");
    // The pointer is over it now.
    client.wait(30_000);
    assert_eq!(picture(&client), "home/50.png");
    client.click("#store .turn.back");
    let opens = StoreLink { target: StoreTarget::Offer(51), sorting: 0, from: 2 };
    assert_eq!(client.choose("banner", "open".into()), [StoreRequest::Show(opens)]);
    client.hear(StoreNews::Page(home()));
    assert_eq!(client.click("#store store-card"), [StoreRequest::Show(link(StoreTarget::Offer(9)))]);
}

#[test]
fn the_products_are_chosen_sorted_and_filtered() {
    let mut client = Client::at_potions("en");
    assert_eq!(client.names(), ["Mana Potion", "Health Potion", "A Blessing"]);
    assert_eq!(client.stage.text("store.product.name"), "Mana Potion");
    assert_eq!(client.choose("sorting", "name".into()), [StoreRequest::Describe(4)]);
    assert_eq!(client.names(), ["A Blessing", "Health Potion", "Mana Potion"]);
    // Two amounts, and each one says how many it is.
    assert_eq!(client.choose("card", 1_u32.into()), [StoreRequest::Describe(1)]);
    assert!(client.says("Buy 100") && client.says("250x"));
    client.choose("group", "Mana".into());
    assert_eq!(client.names(), ["Mana Potion"]);
    let text = "<i>Good.</i>\n\n{character}\n{limit|5}\n{info} by hand";
    client.hear(StoreNews::Description { offer: 3, text: text.into() });
    assert!(client.says("Good.") && client.says("can own: 5") && client.says("by hand"));
}

#[test]
fn the_keys_go_to_the_next_product() {
    let mut client = Client::at_potions("en");
    // In the field of the search, as without it the arrows walk.
    client.click("#store-search");
    for (key, name) in
        [(Key::Down, "Health Potion"), (Key::Down, "A Blessing"), (Key::Down, "A Blessing"), (Key::Up, "Health Potion")]
    {
        assert!(client.stage.interface.key(key, false));
        client.step();
        client.step();
        assert_eq!(client.stage.text("store.product.name"), name);
    }
}

#[test]
fn what_cannot_be_bought_says_why() {
    let mut client = Client::at_potions("en");
    client.choose("card", 4_u32.into());
    assert!(client.stage.text("store.product.buttons.0.why").ends_with("\n• You have it already."));
    assert!(client.click("#store store-buy button").is_empty() && client.store.dialog.is_none());
    let coins = Message::Coins { all: 40, transferable: 0 };
    client.state.apply(&coins, &|_| false).unwrap();
    client.choose("card", 1_u32.into());
    let blocked = |client: &Client, number| client.stage.is_true(&format!("store.product.buttons.{number}.is-blocked"));
    assert!(!blocked(&client, 0) && blocked(&client, 1));
}

#[test]
fn something_is_bought_after_it_is_confirmed() {
    let mut client = Client::at_potions("en");
    let buy = |with_tokens| StoreRequest::Buy { offer: 3, with_tokens, answer: StoreAnswer::None };
    assert!(client.click("#store store-buy button").is_empty());
    assert!(client.stage.interface.is_open("store-payment") && client.says("Mana Potion"));
    client.click("#store-payment #cancel");
    client.step();
    assert!(client.store.dialog.is_none());
    client.click("#store store-buy button");
    client.choose("at-once", true.into());
    assert_eq!(client.click("#store-payment #ok"), [buy(false)]);
    // Without a question from now on.
    assert_eq!(client.choose("buy-with-tokens", 3_u32.into()), [buy(true)]);
    // What is sold may be another now.
    let again = client.hear(StoreNews::Bought("You have it.".into()));
    assert_eq!(again, [StoreRequest::Show(link(StoreTarget::Home))]);
    assert!(client.says("You have it."));
    client.click("#store-message .seal");
    for _ in 0..30 {
        client.wait(150);
    }
    assert!(!client.stage.interface.is_open("store-message") && client.store.wake_at().is_none());
}

#[test]
fn a_question_is_answered_before_it_is_paid() {
    for language in ["en", "pt"] {
        let mut client = Client::at_potions(language);
        client.hear(StoreNews::Question { offer: 7, question: StoreQuestion::Hireling });
        assert!(client.click("#store-question #ok").is_empty());
        client.choose("name", "Ana".into());
        client.choose("hireling-sex", "female".into());
        let answer = StoreAnswer::Hireling { name: "Ana".into(), is_male: false };
        assert_eq!(client.click("#store-question #ok"), [StoreRequest::Buy { offer: 7, with_tokens: false, answer }]);
        let sibling = kinetix_protocol::StoreSibling {
            name: "Bob".into(),
            world: "Kinetix".into(),
            vocation: "Druid".into(),
            level: 50,
        };
        // One takes the place of the other.
        client.hear(StoreNews::Question { offer: 8, question: StoreQuestion::Name });
        client.hear(StoreNews::Question { offer: 8, question: StoreQuestion::Character(vec![sibling]) });
        client.click("#store-question table-row");
        let answer = StoreAnswer::Character("Bob".into());
        assert_eq!(client.click("#store-question #ok"), [StoreRequest::Buy { offer: 8, with_tokens: false, answer }]);
        let world =
            kinetix_protocol::StoreWorld { name: "Antica".into(), is_locked: false, needs_premium: true, rules: 0 };
        let question = StoreQuestion::World { worlds: vec![world], hindrances: [false, false, true, false, false] };
        client.hear(StoreNews::Question { offer: 8, question });
        client.click("#store-question table-row");
        assert!(client.click("#store-question #ok").is_empty());
        client.hear(StoreNews::HirelingName { offer: 9, hireling: 4 });
        client.choose("name", " Eva ".into());
        let asked = StoreRequest::NameHireling { name: "Eva".into(), offer: 9, hireling: 4 };
        assert_eq!(client.click("#store-question #ok"), [asked]);
        for about in [StoreTrouble::Purchase, StoreTrouble::Network, StoreTrouble::Transfer] {
            client.hear(StoreNews::Trouble { about, text: "No.".into() });
            assert!(client.says("No."));
        }
        client.click("#store-message #ok");
        assert!(!client.stage.interface.is_open("store-message"));
    }
}

#[test]
fn coins_are_given_in_packs() {
    let mut client = Client::at_potions("en");
    client.choose("do", "gift".into());
    assert!(client.says("Transferable Tibia Coins: 60"));
    client.choose("packs", 9_u32.into());
    client.choose("name", "Bob".into());
    assert_eq!(client.click("#store-gift #ok"), [StoreRequest::GiveCoins { to: "Bob".into(), coins: 50 }]);
}

#[test]
fn what_was_paid_has_pages() {
    for language in ["en", "pt"] {
        let mut client = Client::at_potions(language);
        assert_eq!(client.click("#store .history"), [StoreRequest::OpenHistory(LINES)]);
        let line = |number, mode, amount| StoreLine {
            number,
            time: 1_700_000_000,
            mode,
            amount,
            currency: 1,
            text: "Potion".into(),
            has_details: number == 2,
        };
        let lines = vec![line(1, 0, -20), line(2, 0, 250), line(3, 1, 25), line(4, 2, 5), line(5, 0, 0)];
        client.hear(StoreNews::History { page: 0, pages: 2, lines });
        assert!(client.says("-20") && client.says("+250"));
        assert_eq!(client.click("#store .more button"), [StoreRequest::Examine(2)]);
        let deal = kinetix_protocol::StoreDeal::InParts {
            character: "Ana".into(),
            coins: 250,
            sold: 100,
            standing: 150,
            price: 40_000,
            gold: 4_000_000,
            parts: vec![kinetix_protocol::StorePart { time: 1, text: "Bob".into(), is_gold: true, amount: -5 }],
        };
        client.hear(StoreNews::Deal { line: 2, deal });
        assert!(client.stage.interface.is_open("store-deal") && client.says("Bob"));
        client.click("#store-deal #ok");
        assert_eq!(client.choose("past-page", 1_u32.into()), [StoreRequest::TurnHistory { page: 1, lines: LINES }]);
        // A section takes its place.
        assert_eq!(client.choose("section", "Home".into()), [StoreRequest::Show(link(StoreTarget::Home))]);
        client.hear(StoreNews::Page(home()));
        assert_eq!(client.stage.text("store.mode"), "home");
    }
}

#[test]
fn a_search_needs_three_letters() {
    let mut client = Client::at_potions("en");
    client.choose("search", "ab ".into());
    assert!(client.choose("do", "search".into()).is_empty());
    client.choose("search", "abc".into());
    let asked = client.choose("do", "search".into());
    assert_eq!(asked, [StoreRequest::Show(link(StoreTarget::Search("abc".into())))]);
    assert_eq!(client.stage.text("store-choice.search"), "");
    let page = StorePage { title: "Search".into(), end: StoreEnd::Search { has_more: true }, ..potions() };
    client.hear(StoreNews::Page(page));
    assert!(client.stage.interface.is_open("store-message") && client.stage.is_true("store.is-search"));
}

#[test]
fn a_sale_says_how_much_less_it_costs() {
    let mut client = Client::at_potions("en");
    let mut page = potions();
    let until = u32::try_from(today() + 3 * 86_400 + 60).unwrap();
    page.products[1].amounts[0].mark = StoreMark::Sale { until, usual_price: 22 };
    client.hear(StoreNews::Page(page));
    assert_eq!(client.stage.text("store.cards.0.hint"), "-50%, 3 days left");
    assert!(client.says("22") && client.stage.text("store.cards.0.mark") == "sale");
}
