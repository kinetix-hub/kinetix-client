// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Looking closely at a player or at a thing: the windows with everything that there is to tell of them.

mod person;
#[cfg(test)]
mod tests;

use kinetix_assets::Appearances;
use kinetix_protocol::{CloserWindow, Message, Seen};
use kinetix_ui::Value;

use crate::hands::copy;
use crate::inventory::{Left, described};
use crate::stage::Stage;
pub use person::{Person, look};

const PLAYER: &str = "inspect-character";
const THING: &str = "inspect-object";
/// What is shown, for each of the windows by its name.
const DATA: &str = "inspect";
/// What the player pressed.
const CHOICE: &str = "inspect-choice";
/// Of what the server tells of one thing or player.
const MOST_LINES: usize = 64;

#[derive(Default)]
pub struct Inspections {
    person: Option<Person>,
    /// The number of that player.
    player: u32,
    things: Vec<Seen>,
    is_new_person: bool,
    has_new_things: bool,
}

impl Inspections {
    pub fn hear(&mut self, message: &Message) {
        match message {
            Message::CloserPlayer { player, worn } => {
                (self.person, self.player, self.is_new_person) = (Some(Person::new(worn)), *player, true);
            }
            Message::Closer { window: CloserWindow::Inspection, things } if !things.is_empty() => {
                (self.things, self.has_new_things) = (things.clone(), true);
            }
            _ => {}
        }
    }

    /// Nothing of who played stays for the next character.
    pub fn close(&mut self, stage: &mut Stage) {
        for window in [PLAYER, THING] {
            stage.close(window);
        }
        for data in [DATA, CHOICE] {
            stage.change(data, Value::Nil);
        }
        *self = Self::default();
    }

    /// Only the weapons of the character, whose number is `own`, lead to what it learned.
    pub fn update(&mut self, files: &Appearances, own: Option<u32>, stage: &mut Stage) {
        let is_new = std::mem::take(&mut self.is_new_person);
        if let Some(person) = &mut self.person {
            let has_changed = person.choose(CHOICE, false, stage);
            if is_new || has_changed {
                stage.change(&format!("{DATA}.character"), person.shown(files));
                stage.change(&format!("{DATA}.character.id"), f64::from(self.player).into());
                stage.change(&format!("{DATA}.character.is-own"), (Some(self.player) == own).into());
            }
            if is_new {
                stage.open_window(PLAYER);
            }
        }
        if std::mem::take(&mut self.has_new_things) {
            let things = self.things.iter().map(|thing| Value::map(about(thing, files))).collect();
            stage.change(&format!("{DATA}.things"), Value::List(things));
            stage.open_window(THING);
        }
        match stage.text(&format!("{CHOICE}.copy")).as_str() {
            "character" => copy(self.person.as_ref().map(Person::text).unwrap_or_default()),
            "things" => copy(self.things.iter().map(text_of).collect::<Vec<_>>().join("\n\n")),
            _ => return,
        }
        stage.change(&format!("{CHOICE}.copy"), Value::Nil);
    }
}

fn about(thing: &Seen, files: &Appearances) -> Vec<(&'static str, Value)> {
    let now = std::time::Instant::now();
    vec![
        ("name", thing.name.as_str().into()),
        ("picture", described(&(thing.item.clone(), now), files, now, Left::All)),
        ("text", lines(&thing.about).into()),
        ("imbuements", Value::List(thing.imbuements.iter().map(|icon| imbuement(*icon)).collect())),
        ("trains", trains(thing.item.id, files)),
    ]
}

/// The thing itself, for its button, when the character learns something with it.
pub fn trains(id: u16, files: &Appearances) -> Value {
    files.trade(id).training.map(|_| u32::from(id).into()).unwrap_or_default()
}

/// The picture of an imbuement. They are in two images.
pub fn imbuement(icon: u16) -> Value {
    const IN_FIRST: u16 = 64;
    let (sheet, cell) = if icon < IN_FIRST { ("first", icon) } else { ("second", icon - IN_FIRST) };
    Value::map([("sheet", sheet.into()), ("cell", u32::from(cell).into())])
}

fn lines(about: &[(String, String)]) -> String {
    let lines = about.iter().take(MOST_LINES).map(|(name, value)| format!("{name}: {value}"));
    lines.collect::<Vec<_>>().join("\n")
}

// ASSUMED(15.40): the name and then what is told, as the window shows them.
fn text_of(thing: &Seen) -> String {
    format!("{}\n{}", thing.name, lines(&thing.about))
}
