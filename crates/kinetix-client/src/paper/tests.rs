// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_protocol::Item;
use kinetix_script::Command;
use kinetix_ui::Key;

use super::*;
use crate::arguments::Arguments;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
/// Objects made for the tests: one to write on, one to write on once and one to read.
const BOOK: u8 = 100;
const NOTE: u8 = 101;
const SIGN: u8 = 102;

struct Reading {
    stage: Stage,
    files: Appearances,
    papers: Papers,
}

fn field(number: u8, inside: &[u8]) -> Vec<u8> {
    [&[number << 3 | 2, inside.len() as u8], inside].concat()
}

impl Reading {
    fn new() -> Self {
        let given = ["--root", PROJECT, "--language", "en", "--open", "splitter"].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1366, 768, 1.0);
        let object =
            |id: u8, flags: &[u8]| field(1, &[vec![8, id], field(2, &field(3, &[40, 1])), field(3, flags)].concat());
        let files = [object(BOOK, &field(10, &[8, 9])), object(NOTE, &field(11, &[8, 9])), object(SIGN, &[])];
        Self { stage, files: Appearances::read(&files.concat()).unwrap(), papers: Papers::default() }
    }

    fn step(&mut self) -> Vec<Order> {
        self.stage.update();
        let mut orders = Vec::new();
        for request in std::mem::take(&mut self.stage.requests) {
            if let Command::Game(command) = request {
                orders.extend(self.papers.order_of(command, &mut self.stage));
            }
        }
        self.papers.update(&self.files, &mut self.stage);
        self.stage.update();
        self.stage.paint(|_| {});
        assert_eq!(self.stage.problem(), None);
        orders
    }

    fn show(&mut self, item: u8, text: &str, writer: &str) {
        let item = Item { id: item.into(), ..Item::default() };
        let paper = Paper { number: 7, item, most: 200, text: text.into(), writer: writer.into(), ..Paper::default() };
        self.papers.hear(&Message::Paper(Box::new(paper)));
        assert_eq!(self.step(), []);
    }

    fn write(&mut self, text: &str) {
        assert!(self.stage.interface.write(text));
        self.step();
    }

    fn press(&mut self, keys: &[Key]) {
        for key in keys {
            assert!(self.stage.interface.key(*key, false));
            self.step();
        }
    }

    fn click(&mut self, selector: &str) -> Vec<Order> {
        self.stage.click(selector).unwrap_or_else(|| panic!("{selector} is not there"));
        self.step()
    }

    fn is_open(&self) -> bool {
        self.stage.interface.is_open(WINDOW)
    }

    fn text(&self) -> String {
        self.stage.text(TEXT)
    }
}

#[test]
fn what_is_written_goes_to_the_paper_that_was_shown() {
    let mut ana = Reading::new();
    ana.show(BOOK, "one\r\nthree", "");
    assert_eq!((ana.text(), ana.stage.text("paper.about")), ("one\nthree".into(), "no-writer".into()));
    // The cursor begins after the text, and goes by lines.
    ana.write("!");
    ana.press(&[Key::Up, Key::End, Key::Enter]);
    ana.write("two");
    ana.press(&[Key::Down, Key::Home, Key::Delete]);
    ana.write("T");
    assert_eq!(ana.text(), "one\ntwo\nThree!");
    // The only field keeps its cursor.
    ana.press(&[Key::Tab]);
    ana.write("h");
    assert_eq!(ana.text(), "one\ntwo\nThhree!");
    assert_eq!(ana.click("#paper #ok"), [Order::WritePaper { number: 7, text: "one\ntwo\nThhree!".into() }]);
    assert!(!ana.is_open() && ana.text().is_empty());
    assert_eq!(ana.step(), []);
}

#[test]
fn what_is_only_read_is_not_changed() {
    let mut ana = Reading::new();
    for (item, text) in [(SIGN, "Keep out"), (NOTE, "Dear Bob")] {
        ana.show(item, text, "Ana");
        assert_eq!(
            (ana.stage.text("paper.title"), ana.stage.text("paper.about")),
            ("show-text".into(), "writer".into())
        );
        ana.write("x");
        ana.press(&[Key::Delete]);
        assert_eq!(ana.text(), text);
        ana.stage.interface.select_all();
        assert_eq!(ana.stage.interface.selected().as_deref(), Some(text));
        ana.press(&[Key::Enter]);
        assert!(!ana.is_open());
    }
    assert_eq!(ana.papers.order_of(GameCommand::WriteText, &mut ana.stage), None);
    ana.show(SIGN, "", "");
    assert_eq!(ana.stage.text("paper.about"), "empty");
    ana.show(NOTE, "", "");
    assert_eq!(ana.stage.text("paper.about"), "empty-writable");
    ana.write("x");
    assert_eq!(ana.text(), "x");
}

#[test]
fn a_list_of_names_has_one_in_each_line() {
    let mut ana = Reading::new();
    ana.papers.hear(&Message::NameList { kind: 1, number: 9, text: "Ana".into() });
    ana.step();
    ana.write("\nBob\nCid");
    assert_eq!(ana.click("#paper #ok"), [Order::WriteNames { kind: 1, number: 9, text: "Ana\nBob\nCid".into() }]);
    // Giving up sends nothing, and the next one begins as the server says.
    ana.papers.hear(&Message::NameList { kind: 1, number: 9, text: "Ana".into() });
    ana.step();
    ana.write("zzz");
    ana.press(&[Key::Escape]);
    assert!(!ana.is_open() && ana.papers.sheet.is_none());
}

#[test]
fn the_message_of_the_guild_has_its_limit_and_may_be_empty() {
    let mut ana = Reading::new();
    ana.papers.hear(&Message::GuildMessage("Meet at noon".into()));
    ana.step();
    assert!(ana.stage.interface.area("#paper .about").is_none());
    ana.write(&"x".repeat(300));
    assert_eq!(ana.text().chars().count(), 255);
    assert!(matches!(&ana.click("#paper #ok")[..], [Order::WriteGuildMessage(text)] if text.len() == 255));
    ana.papers.hear(&Message::GuildMessage(String::new()));
    ana.step();
    assert_eq!(ana.click("#paper #ok"), [Order::WriteGuildMessage(String::new())]);
}

#[test]
fn a_long_text_scrolls_to_where_it_is_written_and_has_a_limit() {
    let mut ana = Reading::new();
    ana.show(BOOK, &"line\n".repeat(39), "");
    let scrolled = |ana: &mut Reading| {
        // Where the pointer is over the first line that is seen says how far the text went.
        ana.stage.click("#paper text-edit").unwrap();
        ana.step();
        ana.stage.interface.write("#");
        ana.step();
        ana.text().lines().position(|line| line.contains('#')).unwrap()
    };
    let low = scrolled(&mut ana);
    assert!(low > 20, "{low}");
    ana.press(&[Key::Backspace]);
    for _ in 0..40 {
        ana.press(&[Key::Up]);
    }
    let high = scrolled(&mut ana);
    assert!(high < low, "{high} and {low}");
    ana.write(&"x".repeat(50));
    assert_eq!(ana.text().chars().count(), 200);
}
