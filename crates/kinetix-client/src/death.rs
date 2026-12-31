// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the player reads when the character dies, and what comes next.

use kinetix_protocol::{Message, Order, Toll};
use kinetix_ui::Value;

use crate::stage::Stage;

const WINDOW: &str = "death";

#[derive(Default)]
enum Step {
    #[default]
    Alive,
    /// Not shown yet.
    Heard(Toll),
    Reading,
    /// The server was asked to end the session.
    Leaving {
        comes_back: bool,
    },
}

#[derive(Default)]
pub struct Death(Step);

impl Death {
    /// A message of the server.
    pub fn hear(&mut self, message: &Message) {
        if let Message::Died { toll, .. } = message {
            self.0 = Step::Heard(*toll);
        }
    }

    /// Shows what was heard. True when there was something.
    pub fn show(&mut self, stage: &mut Stage) -> bool {
        let Step::Heard(toll) = self.0 else { return false };
        self.0 = Step::Reading;
        let (kind, saved) = match toll {
            Toll::Part(part @ 0..100) => ("unfair", 100 - part),
            Toll::Part(_) => ("regular", 0),
            Toll::Blessed => ("blessed", 100),
            Toll::Free => ("free", 100),
        };
        let data = [("kind", kind.into()), ("saved", Value::Number(saved.into())), ("waiting", false.into())];
        stage.change(WINDOW, Value::map(data));
        stage.close(WINDOW);
        stage.open_window(WINDOW);
        true
    }

    /// The player read it. What the server has to be asked, once.
    pub fn answer(&mut self, comes_back: bool, stage: &mut Stage) -> Option<Order> {
        if !matches!(self.0, Step::Reading) {
            return None;
        }
        self.0 = Step::Leaving { comes_back };
        stage.change("death.waiting", true.into());
        Some(if comes_back { Order::ComeBack } else { Order::Leave })
    }

    /// The session is over. True when the character goes back to the game.
    pub fn close(&mut self, stage: &mut Stage) -> bool {
        stage.close(WINDOW);
        matches!(std::mem::take(&mut self.0), Step::Leaving { comes_back: true })
    }
}

#[cfg(test)]
mod tests {
    use kinetix_script::Command;
    use kinetix_ui::Key;

    use super::*;
    use crate::arguments::Arguments;

    const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

    fn die(language: &str, toll: Toll) -> (Stage, Death) {
        let given = ["--root", PROJECT, "--language", language].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1280, 720, 1.0);
        let mut death = Death::default();
        assert!(!death.show(&mut stage));
        death.hear(&Message::Died { toll, can_redeem: true });
        assert!(death.show(&mut stage) && !death.show(&mut stage));
        stage.update();
        stage.paint(|_| {});
        (stage, death)
    }

    #[test]
    fn it_says_what_was_lost() {
        for language in ["en", "pt"] {
            for (toll, word) in [
                (Toll::Part(100), None),
                (Toll::Part(70), Some("30%")),
                (Toll::Blessed, Some("Adventurer's Blessing")),
                (Toll::Free, None),
            ] {
                let (stage, _) = die(language, toll);
                let texts = stage.interface.texts().collect::<Vec<_>>().join(" ");
                assert!(!texts.contains("death."), "{texts}");
                assert!(word.is_none_or(|word| texts.contains(word)), "{texts}");
                assert_eq!(stage.interface.problems().next(), None);
            }
        }
    }

    #[test]
    fn the_player_goes_back_or_to_the_list_and_answers_once() {
        for (selector, comes_back, order) in [("#ok", true, Order::ComeBack), ("#cancel", false, Order::Leave)] {
            let (mut stage, mut death) = die("en", Toll::Part(100));
            stage.click(&format!("#death {selector}")).unwrap();
            stage.update();
            assert_eq!(std::mem::take(&mut stage.requests), [Command::ComeBack(comes_back)]);
            assert_eq!(death.answer(comes_back, &mut stage), Some(order));
            assert_eq!(death.answer(true, &mut stage), None);
            assert_eq!(death.close(&mut stage), comes_back);
            assert!(!stage.interface.is_open(WINDOW) && !death.close(&mut stage));
        }
        for (key, comes_back) in [(Key::Enter, true), (Key::Escape, false)] {
            let (mut stage, _) = die("en", Toll::Free);
            stage.interface.key(key, false);
            stage.update();
            assert_eq!(stage.requests, [Command::ComeBack(comes_back)]);
        }
    }

    /// The connection may end while the player still reads.
    #[test]
    fn a_session_that_ends_by_itself_does_not_bring_it_back() {
        let (mut stage, mut death) = die("en", Toll::Free);
        assert!(!death.close(&mut stage));
        assert!(!stage.interface.is_open(WINDOW));
    }
}
