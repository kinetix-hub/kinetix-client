// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The bars with buttons that cast spells, use things and say texts, below the map and at its sides, and the keys that
//! press them. They only ask: the server says what happens.

mod board;
mod hotkeys;
mod menu;
mod presets;
mod show;
mod trigger;
mod view;
mod waits;
mod windows;

use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, Instant};

use kinetix_assets::Spells;
use kinetix_protocol::Message;
use kinetix_render::Point;
use kinetix_script::Answer;
use kinetix_ui::Value;
use winit::keyboard::KeyCode;

use crate::hands::{Aimed, Button as Mouse, Hands, Held as Keys, Reach};
use crate::layouts::Layouts;
use crate::stage::Stage;
use board::{Board, Button, Side, Slot};
use hotkeys::Combo;
use menu::Act;
use show::Seen;
use view::Scene;
use waits::Waits;
use windows::Draft;

const PART: &str = "actions";
const DATA: &str = "actions";
const WAITING: &str = "cooldowns";
const WINDOWS: [&str; 3] = ["action-bars", "side-action-bars", "carried-action"];
const CARRIED: &str = "actions.carried";
/// How far the pointer goes with the button down before it carries an action, in pixels of the screen.
const FAR: f32 = 4.0;

/// Something that is pressed again and again while it is held.
struct Held {
    slot: Slot,
    /// `None` for the mouse.
    key: Option<KeyCode>,
    next: Instant,
}

/// A key that goes down.
#[derive(Debug, Clone, Copy)]
pub struct Press {
    pub code: KeyCode,
    pub held: Keys,
    /// Not the repeat of one that is held.
    pub is_new: bool,
}

struct Pressed {
    slot: Slot,
    button: Mouse,
    at: Point,
}

#[derive(Default)]
pub struct ActionBars {
    spells: Spells,
    board: Board,
    is_ready: bool,
    /// The vocation that the actions are from, while the player changed none of them.
    given: Option<u8>,
    waits: Waits,
    /// The button that shows all of its actions.
    opened: Option<Slot>,
    seen: BTreeMap<Side, Seen>,
    waited: BTreeMap<String, (u32, String)>,
    waiting: [Vec<view::Waiting>; 2],
    /// Something that the buttons show may be another.
    is_stale: bool,
    is_chat_on: bool,
    language: String,
    next_tick: Option<Instant>,
    pointer: Point,
    pressed: Option<Pressed>,
    carried: Option<Slot>,
    held: Option<Held>,
    /// What each entry of the menu does, and for which button.
    acts: Vec<Act>,
    menu_of: Option<Slot>,
    draft: Option<Draft>,
    /// Texts to say.
    pub said: Vec<String>,
}

impl ActionBars {
    /// Without the list, the spells are only texts.
    pub fn new(root: &Path) -> Self {
        let spells = Spells::open(&root.join("assets/spells.json"));
        let spells = spells.inspect_err(|error| eprintln!("the spells are not known: {error}")).unwrap_or_default();
        Self { spells, ..Self::default() }
    }

    /// Below the splitter and over the chat, which is opened after them.
    pub fn open(&mut self, stage: &mut Stage, layouts: &Layouts) {
        let kept = layouts.read(PART);
        self.given = kept.is_none().then_some(0);
        self.board = kept.map_or_else(|| presets::board(0), |kept| Board::read(&kept));
        self.opened = None;
        self.is_ready = true;
        self.forget_seen(stage);
        for window in WINDOWS {
            if !stage.interface.is_open(window) {
                stage.open_window(window);
            }
        }
        stage.taken = self.taken();
    }

    pub fn close(&mut self, stage: &mut Stage) {
        if let Some(draft) = self.draft.take() {
            Draft::close(stage, draft.kind);
        }
        WINDOWS.iter().for_each(|window| stage.close(window));
        stage.change(DATA, Value::Nil);
        stage.change(WAITING, Value::Nil);
        stage.taken = Default::default();
        *self = Self { spells: std::mem::take(&mut self.spells), ..Self::default() };
    }

    pub fn hear(&mut self, message: &Message, now: Instant) {
        match message {
            Message::SpellWaits { .. } | Message::GroupWaits { .. } | Message::UseWaits(_) => {
                self.waits.hear(message, now);
                self.next_tick = Some(now);
            }
            Message::Spells(_)
            | Message::SpellChanges(_)
            | Message::Belongings(_)
            | Message::Player(_)
            | Message::Standing(_)
            | Message::Worn { .. } => {}
            _ => return,
        }
        self.is_stale = true;
    }

    pub fn wake_at(&self) -> Option<Instant> {
        self.held.as_ref().map(|held| held.next).into_iter().chain(self.next_tick).min()
    }

    fn scene<'a>(&'a self, reach: &'a Reach<'_>, stage: &'a Stage) -> Scene<'a> {
        Scene {
            state: reach.state,
            files: reach.files,
            spells: &self.spells,
            board: &self.board,
            waits: &self.waits,
            is_chat_on: self.is_chat_on,
            now: Instant::now(),
            interface: &stage.interface,
        }
    }

    /// Writes down what the player changed.
    fn keep(&mut self, layouts: &Layouts) {
        self.given = None;
        self.is_stale = true;
        layouts.keep(PART, Some(self.board.kept()));
    }

    /// Follows the game, the windows and what is held.
    pub fn update(&mut self, now: Instant, reach: &Reach<'_>, hands: &mut Hands, stage: &mut Stage, layouts: &Layouts) {
        if !self.is_ready {
            return;
        }
        let vocation = reach.state.standing().vocation;
        if self.given.is_some_and(|given| given != vocation) {
            self.board = presets::board(vocation);
            self.given = Some(vocation);
            self.is_stale = true;
        }
        let is_chat_on = stage.text("chat-input.mode") != "off";
        if self.is_chat_on != is_chat_on || self.language != stage.interface.language() {
            self.is_chat_on = is_chat_on;
            stage.interface.language().clone_into(&mut self.language);
            self.is_stale = true;
        }
        self.follow_choices(stage, layouts);
        self.follow_menu(reach, stage, layouts);
        self.follow_draft(reach, hands, stage);
        if self.held.as_ref().is_some_and(|held| held.next <= now) {
            self.repeat(now, reach, hands, stage);
        }
        let had = self.waits.count();
        self.waits.forget_past(now);
        self.is_stale |= self.waits.count() != had;
        self.show(now, reach, stage);
    }

    /// The buttons at the ends of the bars and the locks change the data by themselves.
    fn follow_choices(&mut self, stage: &mut Stage, layouts: &Layouts) {
        let mut has_changed = false;
        for (side, seen) in &self.seen {
            for (place, bar) in seen.bars.iter().enumerate() {
                let first = stage.number(&format!("{DATA}.{}.bars.{place}.first", side.name()));
                let first = first.map(|first| first.clamp(0.0, bar.last().into()) as u8);
                if let Some(first) = first.filter(|&first| first != bar.first) {
                    self.board.first.insert(bar.number, first);
                    self.opened = None;
                    has_changed = true;
                }
            }
            let is_locked = stage.is_true(&format!("{DATA}.{}.locked", side.name()));
            if is_locked != self.board.locked.contains(side) {
                if is_locked {
                    self.board.locked.insert(*side);
                } else {
                    self.board.locked.remove(side);
                }
                has_changed = true;
            }
        }
        if has_changed {
            self.keep(layouts);
        }
    }

    /// The button under the pointer.
    fn under(&self, stage: &Stage) -> Option<Slot> {
        self.slot_at(stage.interface.thing_under()?)
    }

    /// Before the interface knows of it, so that a press that closes a menu does nothing else.
    pub fn press(&mut self, button: Mouse, hands: &Hands, stage: &Stage) {
        self.held = None;
        self.pressed = None;
        if hands.is_busy() || self.carried.is_some() || stage.interface.has_popup() {
            return;
        }
        let Some(slot) = self.under(stage) else { return };
        self.pressed = Some(Pressed { slot, button, at: self.pointer });
        if button == Mouse::Left && matches!(self.board.button(slot), Some(Button::One(_))) {
            self.hold(slot, None);
        }
    }

    pub fn moved(&mut self, at: Point, stage: &mut Stage) {
        self.pointer = at;
        let is_far = |pressed: &Pressed| {
            pressed.button == Mouse::Left && (pressed.at.x - at.x).hypot(pressed.at.y - at.y) >= FAR
        };
        if let Some(pressed) = self.pressed.take_if(|pressed| is_far(pressed)) {
            let is_empty = match pressed.slot.part {
                Some(_) => self.board.action(pressed.slot).is_none(),
                None => self.board.button(pressed.slot).is_none(),
            };
            if is_empty || self.board.is_locked(pressed.slot) {
                self.pressed = Some(pressed);
            } else {
                self.held = None;
                self.carried = Some(pressed.slot);
                if pressed.slot.part.is_none() {
                    self.opened = None;
                }
                self.is_stale = true;
            }
        }
        if let Some(carried) = self.carried {
            stage.interface.mark_receiver(true);
            self.show_carried(carried, stage);
        }
    }

    pub fn release(
        &mut self,
        button: Mouse,
        reach: &Reach<'_>,
        hands: &mut Hands,
        stage: &mut Stage,
        layouts: &Layouts,
    ) {
        let under = self.under(stage);
        self.held = None;
        if let Some(carried) = self.carried.take_if(|_| button == Mouse::Left) {
            stage.interface.mark_receiver(false);
            stage.change(CARRIED, Value::Nil);
            if let Some(slot) = under.filter(|&slot| slot != carried && !self.board.is_locked(slot)) {
                self.board.swap(carried, slot);
                self.keep(layouts);
            }
            return;
        }
        let Some(pressed) = self.pressed.take_if(|pressed| pressed.button == button) else { return };
        if under != Some(pressed.slot) {
            return;
        }
        match button {
            Mouse::Right => self.open_menu(pressed.slot, stage),
            // The actions inside of a button are only there to be chosen.
            Mouse::Left if pressed.slot.part.is_none() => self.trigger(pressed.slot, reach, hands, stage),
            Mouse::Left => {}
        }
    }

    /// Something was carried from the game and let go, maybe over a button.
    pub fn receive(&mut self, object: (u16, u8), reach: &Reach<'_>, stage: &mut Stage) {
        let Some(slot) = self.under(stage).filter(|&slot| self.receives(slot)) else { return };
        self.start_draft(windows::Kind::Object, slot, reach, stage);
        if let Some(draft) = &mut self.draft {
            draft.object = Some(object);
        }
    }

    /// A button that has many only receives something inside of it.
    fn receives(&self, slot: Slot) -> bool {
        let is_many = slot.part.is_none() && matches!(self.board.button(slot), Some(Button::Many(_)));
        !self.board.is_locked(slot) && !is_many
    }

    /// Whether what is carried can be let go where the pointer is.
    pub fn is_receiving(&self, stage: &Stage) -> bool {
        self.under(stage).is_some_and(|slot| self.receives(slot))
    }

    /// Returns whether the key was for the bars.
    pub fn key(
        &mut self,
        press: Press,
        reach: &Reach<'_>,
        hands: &mut Hands,
        stage: &mut Stage,
        layouts: &Layouts,
    ) -> bool {
        let Press { code, held: keys, is_new } = press;
        if self.draft.is_some() && !hands.is_choosing() {
            return self.key_in_window(code, keys, reach, stage, layouts);
        }
        if stage.interface.keyboard() == kinetix_ui::Keyboard::Interface || stage.interface.has_popup() {
            return false;
        }
        let slot = Combo::new(code, keys).and_then(|combo| self.board.keys.slot(combo, self.is_chat_on));
        // A key of a button that does nothing is as any other.
        let Some(slot) = slot.filter(|&slot| self.scene(reach, stage).current(slot).is_some()) else { return false };
        if is_new {
            self.trigger(slot, reach, hands, stage);
            self.hold(slot, Some(code));
        }
        true
    }

    fn key_in_window(
        &mut self,
        code: KeyCode,
        keys: Keys,
        reach: &Reach<'_>,
        stage: &mut Stage,
        layouts: &Layouts,
    ) -> bool {
        match code {
            KeyCode::Escape => self.answer(Answer::Cancel, reach, stage, layouts),
            KeyCode::Enter | KeyCode::NumpadEnter => self.answer(Answer::Ok, reach, stage, layouts),
            _ => match &mut self.draft {
                Some(draft) if draft.kind == windows::Kind::Hotkey => draft.capture(code, keys),
                _ => return false,
            },
        }
        true
    }

    pub fn key_released(&mut self, code: KeyCode) {
        self.held.take_if(|held| held.key == Some(code));
    }

    /// Gives up what is held and carried.
    pub fn let_go(&mut self, stage: &mut Stage) {
        (self.held, self.pressed) = (None, None);
        if self.carried.take().is_some() {
            stage.interface.mark_receiver(false);
            stage.change(CARRIED, Value::Nil);
        }
    }

    fn start_draft(&mut self, kind: windows::Kind, slot: Slot, reach: &Reach<'_>, stage: &mut Stage) {
        let (draft, data) = Draft::new(kind, slot, &self.scene(reach, stage));
        draft.open(data, stage);
        self.draft = Some(draft);
    }

    /// Shows in the window what follows from what was chosen in it.
    fn follow_draft(&mut self, reach: &Reach<'_>, hands: &mut Hands, stage: &mut Stage) {
        let Some(mut draft) = self.draft.take() else { return };
        // The window goes away while the player points at something.
        if !stage.interface.is_open(draft.kind.window()) {
            if hands.is_choosing() {
                self.draft = Some(draft);
                return;
            }
            draft.object = hands.picked.take().or(draft.object);
            stage.open_window(draft.kind.window());
        }
        let changes = draft.follow(&self.scene(reach, stage), stage);
        changes.into_iter().for_each(|(path, value)| stage.change(&path, value));
        self.draft = Some(draft);
    }

    /// What was pressed in one of the windows.
    pub fn answer(&mut self, answer: Answer, reach: &Reach<'_>, stage: &mut Stage, layouts: &Layouts) {
        let Some(draft) = self.draft.take() else { return };
        if matches!(answer, Answer::Ok | Answer::Apply) {
            // What was typed after the last look at the window is also taken.
            let is_ready = stage.is_true("assign.ready");
            match draft.kind {
                windows::Kind::Hotkey if is_ready => self.board.keys.give(draft.slot, draft.combo, self.is_chat_on),
                windows::Kind::Hotkey => {
                    self.draft = Some(draft);
                    return;
                }
                _ => {
                    let Some(action) = draft.action(&self.scene(reach, stage), stage) else {
                        self.draft = Some(draft);
                        return;
                    };
                    self.board.put(draft.slot, Some(action));
                }
            }
            self.keep(layouts);
        }
        match answer {
            Answer::Clear => {
                self.board.keys.give(draft.slot, None, self.is_chat_on);
                self.keep(layouts);
            }
            Answer::Apply => {
                self.draft = Some(draft);
                return;
            }
            Answer::Ok | Answer::Cancel => {}
        }
        Draft::close(stage, draft.kind);
    }

    /// Lets the player point at the thing that a button will use.
    pub fn choose_object(&mut self, hands: &mut Hands, stage: &mut Stage) {
        if let Some(draft) = self.draft.as_ref().filter(|draft| draft.kind == windows::Kind::Object) {
            stage.close(draft.kind.window());
            hands.picked = None;
            hands.aim(Aimed::Choice);
        }
    }
}

/// Repeats of an action and of a text, as in the official client.
fn pace(is_text: bool) -> Duration {
    Duration::from_millis(if is_text { 2500 } else { 500 })
}

#[cfg(test)]
mod tests;
