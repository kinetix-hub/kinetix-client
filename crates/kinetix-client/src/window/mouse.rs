// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The mouse in the window: what it presses, and how its pointer looks.

use std::path::Path;
use std::time::Instant;

use kinetix_protocol::{Message, Order};
use kinetix_render::{Point, Rect};
use kinetix_script::{Answer, ChatCommand};
use kinetix_ui::{Cursor, Keyboard};
use winit::event::{ElementState, KeyEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{KeyCode, ModifiersState, PhysicalKey};
use winit::window::{Cursor as Look, CursorIcon, CustomCursor};

use super::{App, Shown};
use crate::action_bars::Press;
use crate::hands::{Button, Grip, Held, Reach};
use crate::map::MapView;
use crate::session::Session;

/// How the server tells what cannot be done.
const REFUSAL: u8 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pointer {
    #[default]
    Arrow,
    ResizeVertical,
    Crosshair,
    CrosshairReject,
}

/// What each one is called in the images, the pixel that points, and which one of the system takes its place.
const POINTERS: [(Pointer, &str, (u16, u16), CursorIcon); 4] = [
    (Pointer::Arrow, "foundation/pointers/default.png", (0, 0), CursorIcon::Default),
    (Pointer::ResizeVertical, "foundation/pointers/resize-vertical.png", (4, 10), CursorIcon::NsResize),
    (Pointer::Crosshair, "foundation/pointers/crosshair.png", (9, 9), CursorIcon::Crosshair),
    (Pointer::CrosshairReject, "foundation/pointers/crosshair-reject.png", (9, 9), CursorIcon::NotAllowed),
];

/// The pointers of the game. The ones of the system are used in the place of what is missing.
#[derive(Default)]
pub struct Cursors(Vec<(Pointer, CustomCursor)>);

impl Cursors {
    pub fn open(root: &Path, events: &ActiveEventLoop) -> Self {
        let folder = root.join("assets/images");
        let open = |(pointer, name, (x, y), _): (Pointer, &str, (u16, u16), CursorIcon)| {
            let (width, height, pixels) = kinetix_render::read_image(&folder.join(name)).ok()?;
            let (width, height) = (u16::try_from(width).ok()?, u16::try_from(height).ok()?);
            let source = CustomCursor::from_rgba(pixels, width, height, x, y).ok()?;
            Some((pointer, events.create_custom_cursor(source)))
        };
        Self(POINTERS.into_iter().filter_map(open).collect())
    }

    pub fn of(&self, pointer: Pointer) -> Look {
        let own = self.0.iter().find(|(own, _)| *own == pointer).map(|(_, cursor)| cursor.clone().into());
        let system = POINTERS.iter().find(|(known, ..)| *known == pointer).map(|&(.., icon)| icon);
        own.unwrap_or_else(|| system.unwrap_or_default().into())
    }
}

pub fn held(modifiers: ModifiersState) -> Held {
    Held { shift: modifiers.shift_key(), ctrl: modifiers.control_key(), alt: modifiers.alt_key() }
}

/// Only a session has things to do something with.
fn reach(map: &Option<(MapView, Shown)>, room: Rect) -> Option<Reach<'_>> {
    let Some((view, Shown::Session(session))) = map else { return None };
    let game = &session.game;
    Some(Reach { view, state: &game.state, files: &game.appearances, fight: &game.fight, room })
}

impl App {
    fn room(&self) -> Rect {
        self.open.as_ref().map_or(Rect::default(), |open| open.main.place)
    }

    /// The pointer moved.
    pub(super) fn reach_out(&mut self) {
        let at = Point { x: self.typing.pointer.0 as f32, y: self.typing.pointer.1 as f32 };
        if let Some(reach) = reach(&self.map, self.room()) {
            self.hands.moved(at, &reach, &mut self.stage);
            self.action_bars.moved(at, &mut self.stage);
        }
        self.minimap.moved(at, &self.stage);
    }

    pub(super) fn click(&mut self, button: Button, state: ElementState) {
        let room = self.room();
        // The hands look first when it goes down, before a menu closes, and last when it goes up.
        if state == ElementState::Pressed {
            if !self.hands.is_busy() {
                let at = Point { x: self.typing.pointer.0 as f32, y: self.typing.pointer.1 as f32 };
                self.minimap.press(button, at, &self.stage);
            }
            if let Some(reach) = reach(&self.map, room) {
                self.action_bars.press(button, &self.hands, &self.stage);
                self.hands.press(button, &reach, &self.stage);
            }
            match button {
                Button::Left => self.typing.press(&mut self.stage.interface),
                Button::Right => self.stage.interface.pointer_pressed_right(),
            }
            return;
        }
        match button {
            Button::Left => self.stage.interface.pointer_released(),
            Button::Right => self.stage.interface.pointer_released_right(),
        }
        if let Some(reach) = reach(&self.map, room) {
            self.hands.release(button, &reach, &mut self.stage);
            if let Some(object) = self.hands.dropped.take() {
                self.action_bars.receive(object, &reach, &mut self.stage);
            }
            self.action_bars.release(button, &reach, &mut self.hands, &mut self.stage, &self.layouts);
        }
        self.minimap.release(button, &mut self.stage);
    }

    /// Whether the key was for a button of the bars.
    pub(super) fn presses_action(&mut self, event: &KeyEvent) -> bool {
        let PhysicalKey::Code(code) = event.physical_key else { return false };
        if event.state == ElementState::Released {
            self.action_bars.key_released(code);
            return false;
        }
        let room = self.room();
        let Some(reach) = reach(&self.map, room) else { return false };
        let press = Press { code, held: held(self.modifiers), is_new: !event.repeat };
        self.action_bars.key(press, &reach, &mut self.hands, &mut self.stage, &self.layouts)
    }

    pub(super) fn answer_window(&mut self, answer: Answer) {
        let room = self.room();
        if let Some(reach) = reach(&self.map, room) {
            self.action_bars.answer(answer, &reach, &mut self.stage, &self.layouts);
        }
    }

    /// Whether the hands used the key. Escape stops what the character does, also while the chat has the keyboard.
    pub(super) fn grips_key(&mut self, event: &KeyEvent) -> bool {
        let PhysicalKey::Code(code) = event.physical_key else { return false };
        if event.state == ElementState::Released {
            return self.presses_action(event);
        }
        if self.hands.key(code, &mut self.stage) || self.moves_minimap(code) || self.presses_action(event) {
            return true;
        }
        let interface = &self.stage.interface;
        let is_free = !interface.has_popup() && interface.keyboard() != Keyboard::Interface;
        if code == KeyCode::Escape && is_free && !event.repeat {
            self.stop();
        }
        false
    }

    pub(super) fn stop(&mut self) {
        self.minimap.give_up();
        self.with_session(|session| {
            session.ask(Order::Stop);
        });
    }

    /// Asks the server for what the hands did.
    pub(super) fn use_hands(&mut self) {
        let room = self.room();
        let Some(reach) = reach(&self.map, room) else { return };
        self.action_bars.update(Instant::now(), &reach, &mut self.hands, &mut self.stage, &self.layouts);
        let mut orders = self.hands.update(&reach, &mut self.stage);
        if let Some(at) = self.hands.walk_to.take() {
            self.minimap.go(at);
        }
        let (path, no_way) = self.minimap.travel(reach.state, reach.files);
        orders.extend(path);
        let pointed = self.hands.pointed(&reach, &self.stage);
        self.ask(orders);
        let refusal = self.hands.refusal.take();
        self.refuse(refusal.or(no_way));
        let spoken_to = self.hands.spoken_to.take();
        for text in std::mem::take(&mut self.action_bars.said) {
            if let (Some(talk), Some((_, Shown::Session(session)))) = (&mut self.talk, &mut self.map) {
                talk.obey(ChatCommand::Say { text, voice: "say".into() }, session);
                self.session_at = Some(Instant::now());
            }
        }
        if let (Some(name), Some(talk), Some((_, Shown::Session(session)))) = (spoken_to, &mut self.talk, &mut self.map)
        {
            talk.obey(ChatCommand::OpenPrivate(name), session);
            self.session_at = Some(Instant::now());
        }
        if let Some((_, Shown::Session(session))) = &mut self.map {
            let fight = &mut session.game.fight;
            fight.point(pointed);
            fight.dress(&self.stage.interface);
            if fight.take_change() {
                self.next_frame = Some(Instant::now());
            }
        }
    }

    /// Says why something is not done, as when the server says it.
    pub(super) fn refuse(&mut self, reason: Option<&str>) {
        if let (Some(reason), Some(talk)) = (reason, &mut self.talk) {
            let refusal = Message::Text { mode: REFUSAL, channel: None, text: reason.into() };
            talk.hear(&refusal, Instant::now(), &self.stage.interface);
        }
    }

    pub(super) fn ask(&mut self, orders: Vec<Order>) {
        if !orders.is_empty() {
            self.with_session(|session: &mut Session| {
                orders.into_iter().for_each(|order| {
                    session.ask(order);
                });
            });
        }
    }

    pub(super) fn pointer(&self) -> Pointer {
        let grip = reach(&self.map, self.room()).and_then(|reach| self.hands.grip(&reach, &self.stage));
        // What is carried can also go to a button of the bars.
        let grip = grip.map(|grip| match grip {
            Grip::Refused if self.hands.is_carrying() && self.action_bars.is_receiving(&self.stage) => Grip::Aims,
            grip => grip,
        });
        match (grip, self.stage.interface.cursor()) {
            (Some(Grip::Aims), _) => Pointer::Crosshair,
            (Some(Grip::Refused), _) => Pointer::CrosshairReject,
            (None, Cursor::Arrow) => Pointer::Arrow,
            (None, Cursor::ResizeVertical) => Pointer::ResizeVertical,
        }
    }
}
