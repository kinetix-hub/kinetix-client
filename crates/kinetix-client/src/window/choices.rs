// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Brings the window and the game up to what the options say.

use std::time::Instant;

use kinetix_protocol::{InspectRequest, Order};
use winit::window::Fullscreen;

use super::{App, Shown};
use crate::fight::Wanted;
use crate::options::Choices;
use crate::session::Session;

#[derive(Default)]
pub struct Followed {
    /// `None` for a game that just began.
    choices: Option<Choices>,
    /// What the server has to know of them: whether the character turns to where it cannot walk, and whether everyone
    /// can inspect it.
    told: Option<[bool; 2]>,
}

impl App {
    /// Everything about them is said again to a new game.
    pub(super) fn forget_followed(&mut self) {
        self.followed = Followed::default();
    }

    pub(super) fn follow_options(&mut self) {
        self.options.update(Instant::now(), &self.stage);
        if self.followed.choices.as_ref() != Some(&self.stage.choices) {
            let choices = self.stage.choices.clone();
            self.overhead.wanted = choices.marks;
            if let Some(talk) = &mut self.talk {
                talk.follow(choices.log, choices.over_map);
            }
            if let Some((view, shown)) = &mut self.map {
                view.follow(&choices);
                if let Shown::Session(session) = shown {
                    let over = choices.over_map;
                    session.game.fight.wanted = Wanted {
                        frames: over.combat_frames,
                        pvp_frames: over.pvp_frames,
                        target_frame: choices.target.frame,
                        target_color: choices.target.color,
                        pointed: choices.marks_pointed,
                    };
                    session.game.effects.wanted = choices.seen;
                    session.hold_for(choices.keys.delay);
                }
                self.next_frame = Some(Instant::now());
            }
            if let Some(open) = &mut self.open {
                open.gpu.wait_for_screen(&mut open.main.screen, choices.vsync);
                let window = &open.main.window;
                if window.fullscreen().is_some() != choices.fullscreen {
                    window.set_fullscreen(choices.fullscreen.then_some(Fullscreen::Borderless(None)));
                }
                window.set_cursor(self.cursors.of(self.cursor, choices.native_pointer));
                open.main.redraw();
                self.followed.choices = Some(choices);
            }
        }
        self.tell_server();
    }

    fn tell_server(&mut self) {
        let keys = self.stage.choices.keys;
        let wanted = [keys.turns_when_blocked, keys.lets_everyone_inspect];
        let Some((_, Shown::Session(session))) = &self.map else { return };
        if self.followed.told == Some(wanted) || session.game.state.map().center().is_none() {
            return;
        }
        let told = self.followed.told.replace(wanted);
        self.with_session(|session: &mut Session| {
            let orders = [Order::TurnWhenBlocked(wanted[0]), Order::Inspect(InspectRequest::AllowAll(wanted[1]))];
            for (place, order) in orders.into_iter().enumerate() {
                if told.is_none_or(|told| told.get(place) != wanted.get(place)) {
                    session.ask(order);
                }
            }
        });
    }
}
