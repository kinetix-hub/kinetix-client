// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The real windows of the chat, without a server.

use kinetix_protocol::Speech;
use kinetix_script::Command;
use kinetix_ui::{Key, Keyboard};

use super::*;
use crate::arguments::Arguments;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

struct Player {
    stage: Stage,
    talk: Talk,
}

impl Player {
    fn new(language: &str) -> Self {
        let given = ["--root", PROJECT, "--language", language].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1280, 720, 1.0);
        let talk = Talk::new(&mut stage);
        Talk::open(&mut stage);
        let mut new = Self { stage, talk };
        new.step();
        new
    }

    /// One turn of the window. Returns what was asked about the chat.
    fn step(&mut self) -> Vec<ChatCommand> {
        self.stage.update();
        let asked = std::mem::take(&mut self.stage.requests);
        self.talk.show(Instant::now(), &mut self.stage);
        self.stage.update();
        self.stage.paint(|_| {});
        let asked = asked.into_iter().map(|command| match command {
            Command::Chat(command) => command,
            other => panic!("{other:?}"),
        });
        asked.collect()
    }

    fn hear(&mut self, message: &Message) {
        self.talk.hear(message, Instant::now(), &self.stage.interface);
        self.step();
    }

    fn key(&mut self, key: Key, shift: bool) -> Vec<ChatCommand> {
        assert!(self.stage.interface.key(key, shift));
        self.step()
    }

    fn click(&mut self, selector: &str) -> Vec<ChatCommand> {
        self.stage.click(selector).unwrap();
        self.step()
    }

    fn keyboard(&self) -> Keyboard {
        self.stage.interface.keyboard()
    }

    fn shows(&self, text: &str) -> bool {
        self.stage.interface.texts().any(|shown| shown == text)
    }
}

fn say(text: &str, voice: &str) -> ChatCommand {
    ChatCommand::Say { text: text.into(), voice: voice.into() }
}

fn said(mode: u8, channel: Option<u16>, text: &str) -> Message {
    let speech = Speech { number: 1, who: "Ana".into(), level: 8, mode, at: None, channel, text: text.into() };
    Message::Speech(speech)
}

#[test]
fn what_is_written_is_said_and_remembered() {
    let mut player = Player::new("en");
    assert_eq!(player.keyboard(), Keyboard::Shared);
    player.stage.interface.write("hello");
    assert_eq!(player.key(Key::Enter, false), [say("hello", "say")]);
    assert_eq!(player.stage.text("chat-input.text"), "");
    assert!(player.key(Key::Enter, false).is_empty());
    // The arrows alone walk.
    assert!(!player.stage.interface.key(Key::Up, false));
    player.key(Key::Up, true);
    assert_eq!(player.stage.text("chat-input.text"), "hello");
    player.click("#voice");
    assert_eq!(player.key(Key::Enter, false), [say("hello", "yell")]);
    assert_eq!(player.key(Key::Tab, false), [ChatCommand::ShowNext]);
    assert_eq!(player.key(Key::Tab, true), [ChatCommand::ShowPrevious]);
}

#[test]
fn the_chat_can_be_turned_off_and_on_for_one_text() {
    let mut player = Player::new("en");
    player.click("#mode");
    assert_eq!(player.keyboard(), Keyboard::Game);
    player.key(Key::Enter, false);
    assert!(player.keyboard() == Keyboard::Shared && player.shows("Chat On*"));
    player.stage.interface.write("x");
    assert_eq!(player.key(Key::Enter, false), [say("x", "say")]);
    assert!(player.keyboard() == Keyboard::Game && player.shows("Chat Off"));
}

#[test]
fn channels_are_chosen_from_the_list_and_have_tabs() {
    let mut player = Player::new("pt");
    assert!(player.shows("Chat Local") && player.stage.interface.area("#close").is_none());
    assert_eq!(player.click("#new"), [ChatCommand::AskChannels]);
    player.talk.waits_channels = true;
    player.hear(&Message::Channels(vec![(3, "World Chat".into()), (7, "Help".into())]));
    assert!(player.shows("Abrir Canal") && player.keyboard() == Keyboard::Interface);
    player.key(Key::Down, false);
    assert_eq!(player.key(Key::Enter, false), [ChatCommand::OpenChannel(7)]);
    assert_eq!(player.keyboard(), Keyboard::Shared);

    player.hear(&Message::ChannelOpened { channel: 7, name: "Help".into() });
    player.hear(&said(7, Some(7), "question"));
    assert!(player.shows("Help"));
    player.talk.chat.show(&Tab::Channel(7));
    player.talk.has_changed = true;
    player.step();
    let line = player.stage.text("chat.lines.0.text");
    assert!(line.ends_with(" Ana [8]: question"), "{line}");
    assert_eq!(player.click("#close"), [ChatCommand::Close("channel-7".into())]);
    assert!(player.stage.interface.area("#voice").is_none());
}

#[test]
fn everything_is_in_its_place_in_every_language() {
    for language in ["en", "pt"] {
        let mut player = Player::new(language);
        player.hear(&Message::Text { mode: 22, channel: None, text: "center".into() });
        player.hear(&Message::Text { mode: 19, channel: None, text: "event".into() });
        player.hear(&Message::Text { mode: 30, channel: None, text: "status".into() });
        player.hear(&said(4, None, "psst"));
        let area = |part: &str| player.stage.interface.area(part).unwrap_or_else(|| panic!("{part}"));
        let (map, chat) = (area("#map"), area("#chat"));
        assert!(map.bottom() <= chat.y + 0.5 && chat.bottom() <= 720.0 && chat.height >= 90.0, "{map:?} {chat:?}");
        for part in [".said", "#text", "#mode", "#voice", "#new"] {
            let area = area(part);
            assert!(
                area.y >= chat.y && area.bottom() <= chat.bottom() && area.right() <= chat.right(),
                "{part} {area:?}"
            );
        }
        assert!((area(".center").bottom() + 1.0 - map.height / 2.0).abs() < 1.0, "{:?}", area(".center"));
        assert!((area(".notice").y - map.height / 2.0).abs() < 1.0, "{:?}", area(".notice"));
        assert!((area(".private").bottom() + 1.0 - map.height / 4.0).abs() < 1.0);
        assert!((area(".status").bottom() - (map.height - 8.0)).abs() < 1.0);
        let raw = |text: &&str| text.contains("chat.") || text.contains("messages.");
        assert_eq!(player.stage.interface.texts().find(raw), None, "{language}");
    }
}

// The official client writes these as it writes what is said by someone.
#[test]
fn a_long_message_over_the_map_breaks_at_nine_tiles() {
    let mut player = Player::new("en");
    let mut area = |text: &str| {
        player.hear(&Message::Text { mode: 22, channel: None, text: text.into() });
        (player.stage.interface.area(".center").unwrap(), player.stage.interface.area("#map").unwrap())
    };
    let (short, _) = area("You advanced.");
    let (long, map) = area("Someone has been invited to join the party (Share range: 34-75). Open the party channel.");
    assert!(long.width <= 288.0 && long.height > short.height * 1.9, "{short:?} {long:?}");
    assert!((long.x + long.width / 2.0 - map.x - map.width / 2.0).abs() < 1.0, "{long:?} {map:?}");
    assert!((long.bottom() + 1.0 - map.y - map.height / 2.0).abs() < 1.0, "{long:?}");
}

#[test]
fn a_long_chat_stays_at_its_end() {
    let mut player = Player::new("en");
    for number in 0..1_500 {
        player.talk.hear(&said(1, None, &format!("line {number}")), Instant::now(), &player.stage.interface);
        if number % 100 == 0 {
            player.step();
        }
    }
    player.step();
    let line = |place: u32| player.stage.text(&format!("chat.lines.{place}.text"));
    assert!(line(0).ends_with("line 500") && line(999).ends_with("line 1499") && line(1_000).is_empty());
    assert!(player.stage.list.len() < 3_000, "{}", player.stage.list.len());
}

#[test]
fn what_the_server_says_follows_the_language_and_what_players_say_does_not() {
    let mut player = Player::new("pt");
    let sentence = "You are exhausted.";
    player.hear(&Message::Text { mode: 22, channel: None, text: sentence.into() });
    player.hear(&said(1, None, sentence));
    player.hear(&said(4, None, sentence));
    let mut look = |tab: Tab, language: &str| {
        player.stage.set_language(language);
        player.talk.chat.show(&tab);
        player.talk.has_changed = true;
        player.step();
        let text = |path: &str| player.stage.text(path);
        (text("chat.lines.0.text"), text("messages.center.text"), text("messages.private.text"))
    };
    for language in ["pt", "en", "pt"] {
        let (log, center, private) = look(Tab::Log, language);
        let own = if language == "pt" { "Você está exausto." } else { sentence };
        assert!(log.ends_with(&format!(" {own}")) && center == own, "{log} {center}");
        assert!(private.ends_with(sentence), "{private}");
        let (spoken, ..) = look(Tab::Local, language);
        assert!(spoken.ends_with(&format!(" Ana [8]: {sentence}")), "{spoken}");
    }
}

fn told(mode: u8, text: &str) -> Message {
    Message::Text { mode, channel: None, text: text.into() }
}

#[test]
fn the_player_chooses_what_is_read_in_the_chat_and_over_the_map() {
    let mut player = Player::new("en");
    let (log, over_map) = (Log::default(), OverMap::default());
    player.talk.own = "Ana".into();
    let seen = |player: &Player, message: &Message| (player.talk.is_kept(message), player.talk.is_seen(message));
    let (look, level, spell) = (told(22, "You see"), told(19, "You advanced"), said(9, None, "exura"));
    for message in [&look, &level, &spell, &told(LOOT, "Loot of")] {
        assert_eq!(seen(&player, message), (true, true));
    }
    player.talk.follow(Log { info: false, ..log }, OverMap { spells_of_others: false, loot: false, ..over_map });
    assert_eq!(
        [&look, &level, &spell].map(|message| seen(&player, message)),
        [(false, true), (true, true), (true, true)]
    );
    assert_eq!(seen(&player, &told(LOOT, "Loot of")), (false, false));
    player.talk.own = "Eva".into();
    assert_eq!(seen(&player, &spell), (true, false));
    player.talk.follow(log, OverMap { messages: false, ..over_map });
    assert_eq!([&look, &level].map(|message| seen(&player, message)), [(true, false); 2]);
}

#[test]
fn lines_are_written_again_when_the_player_wants_them_in_another_way() {
    let mut player = Player::new("en");
    player.hear(&said(1, None, "hello"));
    let line = |player: &Player| player.stage.text("chat.lines.0.text");
    let log = Log::default();
    assert!(line(&player).ends_with(" Ana [8]: hello"), "{}", line(&player));
    player.talk.follow(Log { levels: false, times: false, ..log }, OverMap::default());
    player.step();
    assert_eq!(line(&player), "Ana: hello");
    player.talk.follow(Log { seconds: true, ..log }, OverMap::default());
    player.step();
    assert_eq!(line(&player).matches(':').count(), 3, "{}", line(&player));

    // Who writes for the first time has a tab only when it is wanted.
    let private = said(4, None, "psst");
    player.hear(&private);
    assert!(!player.shows("Ana"));
    player.talk.follow(Log { private_tabs: true, ..log }, OverMap::default());
    player.hear(&private);
    assert!(player.shows("Ana"));
}

#[test]
fn the_menu_of_a_tab_clears_it_and_hides_who_comes_and_goes() {
    let mut player = Player::new("en");
    player.hear(&Message::ChannelOpened { channel: 0, name: "Knights".into() });
    let tab = Tab::Channel(0);
    let visit = Message::ChannelVisit { channel: 0, who: "Bob".into(), event: 0 };
    let lines = |player: &Player| player.talk.chat.channel(&tab).unwrap().lines.len();
    player.hear(&visit);
    player.talk.follow(Log { visits: false, ..Log::default() }, OverMap::default());
    player.hear(&visit);
    assert_eq!(lines(&player), 1);
    // Only of the channels whose menu has it.
    assert!(player.talk.is_kept(&Message::ChannelVisit { channel: 12, who: "Bob".into(), event: 0 }));
    assert_eq!(player.stage.text("chat.tabs.2.is-guild"), "true");
    player.talk.chat.clear(&tab);
    assert_eq!(lines(&player), 0);
}
