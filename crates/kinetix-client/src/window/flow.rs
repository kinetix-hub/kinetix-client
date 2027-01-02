// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the window does with the account and the session.

use std::rc::Rc;
use std::time::{Duration, Instant};

use kinetix_protocol::{Message, Order};
use kinetix_script::{Command, GameCommand};
use winit::event_loop::ActiveEventLoop;

use super::{App, Shown, waker};
use crate::account::Request;
use crate::bot::Seen;
use crate::containers::order_of;
use crate::hotkeys::Deed;
use crate::party;
use crate::session::Session;
use crate::split::Split;
use crate::talk::Talk;

/// How long the server has to let the character go. After that, the end of the session has another reason, such as a
/// server that closes.
const FAREWELL: Duration = Duration::from_secs(3);
/// The game is shown even if something of it is still missing after this.
const LONGEST_WAIT: Duration = Duration::from_secs(5);

impl App {
    /// Uses what came from the server.
    pub(super) fn play(&mut self, events: &ActiveEventLoop) {
        if self.close_at.is_some_and(|at| at <= Instant::now()) {
            return events.exit();
        }
        let Some((map, Shown::Session(session))) = &mut self.map else {
            self.session_at = None;
            return;
        };
        if self.session_at.is_none_or(|at| at > Instant::now()) {
            return;
        }
        let (now, interface) = (Instant::now(), &self.stage.interface);
        let progress = session.update(|message| {
            if let Some(talk) = &mut self.talk {
                talk.hear(message, now, interface);
            }
            self.action_bars.hear(message, now);
            self.spell_list.hear(message);
            self.minimap.hear(message, now);
            self.sound.hear(message, self.talk.as_ref());
            self.death.hear(message);
            self.pvp.hear(message);
            self.trades.hear(message);
            self.books.hear(message, now);
            if let Message::MarketPrices(prices) = message {
                Rc::make_mut(&mut self.stage.prices).learn(prices);
            }
            self.analysers.hear(message, now);
            self.bot.hear(message);
        });
        if let Some(talk) = &mut self.talk {
            talk.greet(session);
        }
        self.session_at = progress.next;
        if progress.changed {
            map.land_changed();
            self.minimap.look(&session.game.state, &session.game.appearances);
            self.sound.look(&session.game.state);
            let soon = self.last_frame + self.stage.choices.frame();
            self.next_frame = Some(self.next_frame.map_or(soon, |at| at.min(soon)));
        }
        if self.death.show(&mut self.stage) {
            println!("the character died");
            self.hands.let_go(&mut self.stage);
            // The player may be looking at something else.
            if self.bot.stop("died", &mut self.stage) {
                self.sound.warn();
            }
        }
        if let Some(ended) = progress.ended {
            let at = session.game.state.map().center().unwrap_or_default();
            println!("{}", session.pace);
            println!("the session is over at {at:?}: {ended}");
            if self.close_at.is_some() {
                return events.exit();
            }
            let asked = self.left_at.is_some_and(|at| at.elapsed() < FAREWELL);
            let returns = self.bot.returns();
            let was_on = self.bot.stop("lost", &mut self.stage);
            if was_on && !asked {
                self.sound.warn();
            }
            let comes_back = self.death.close(&mut self.stage) && asked;
            if let Some(entrance) = &mut self.entrance {
                entrance.over(&mut self.stage, &ended, asked, was_on && returns);
                if comes_back {
                    entrance.come_back();
                }
                self.forget_session();
                self.set_title("");
            } else {
                self.set_title(&ended.to_string());
            }
        }
    }

    /// Asks for what the bot wants now, after everything that the player asked for.
    pub(super) fn run_bot(&mut self) {
        let Some((_, Shown::Session(session))) = &mut self.map else { return };
        let (now, waits) = (Instant::now(), self.action_bars.waits());
        let by_hand = session.take_by_hand();
        let (minimap, state, files) = (&self.minimap, &session.game.state, &session.game.appearances);
        let game = Seen {
            state,
            files,
            fight: &session.game.fight,
            waits,
            by_hand: &by_hand,
            cost: &|at, crosses| minimap.cost(state, files, at, crosses),
        };
        for (doing, order) in self.bot.update(now, game, &mut self.stage, &self.layouts) {
            if session.ask_by_itself(order) {
                self.bot.did(&doing, now, &session.game.appearances);
                self.session_at = Some(now);
            }
        }
        if self.bot.take_warning() {
            self.sound.warn();
        }
    }

    fn set_title(&self, more: &str) {
        if let Some(open) = &self.open {
            let title = if more.is_empty() { "Kinetix".to_owned() } else { format!("Kinetix - {more}") };
            open.main.window.set_title(&title);
        }
    }

    /// Closes the connection and gives back the memory of the map.
    fn forget_session(&mut self) {
        self.map = None;
        self.talk = None;
        self.sound.leave();
        self.forget_followed();
        Talk::close(&mut self.stage);
        Split::close(&mut self.stage);
        self.panels.close(&mut self.stage);
        self.character.close(&mut self.stage);
        self.inventory.close(&mut self.stage);
        self.button_bar.close(&mut self.stage);
        self.containers.close(&mut self.stage);
        self.battle.close(&mut self.stage);
        self.minimap.close(&mut self.stage);
        self.action_bars.close(&mut self.stage);
        self.spell_list.close(&mut self.stage);
        self.pvp.close(&mut self.stage);
        self.trades.close(&mut self.stage, &self.layouts);
        self.books.close(&mut self.stage);
        self.analysers.close(&mut self.stage);
        self.bot.close(&mut self.stage, &self.layouts);
        self.loot.close(&mut self.stage);
        self.hands.let_go(&mut self.stage);
        self.stage.pictures = None;
        self.stage.prices = Rc::default();
        self.layouts.leave(&mut self.stage);
        self.session_at = None;
        self.left_at = None;
        if let Some(open) = &mut self.open {
            open.second = None;
        }
    }

    /// Does what the windows of the account asked for.
    pub(super) fn attend(&mut self, events: &ActiveEventLoop) {
        let mut requests = std::mem::take(&mut self.stage.requests);
        if let (Some(talk), Some((_, Shown::Session(session)))) = (&mut self.talk, &mut self.map) {
            for command in &requests {
                if let Command::Chat(command) = command {
                    talk.obey(command.clone(), session);
                    self.session_at = Some(Instant::now());
                }
            }
        }
        for command in &requests {
            match command {
                Command::ComeBack(comes_back) => {
                    if let Some(order) = self.death.answer(*comes_back, &mut self.stage) {
                        self.left_at = Some(Instant::now());
                        self.with_session(|session| {
                            session.ask(order);
                        });
                    }
                }
                Command::Act(name) => {
                    if let Some(deed) = Deed::named(name) {
                        self.does(events, deed);
                    }
                }
                Command::Game(GameCommand::Stop) => self.stop(),
                Command::Game(GameCommand::AskBlessings) => self.ask(vec![Order::AskBlessings]),
                Command::Game(GameCommand::ChooseAmount(agrees)) => self.hands.choose_amount(*agrees, &mut self.stage),
                Command::Game(GameCommand::AnswerStow(agrees)) => self.hands.answer_stow(*agrees),
                Command::Game(GameCommand::TakeOut { id, asks }) => self.take_out(*id, *asks),
                Command::Game(GameCommand::Assign(answer)) => self.answer_window(*answer),
                Command::Game(GameCommand::ChooseObject) => {
                    self.action_bars.choose_object(&mut self.hands, &mut self.stage);
                }
                Command::Game(GameCommand::Hotkeys(step)) => self.change_hotkeys(*step),
                Command::Game(GameCommand::Loot(step)) => {
                    self.loot.obey(*step, &mut self.hands, &mut self.stage, &self.layouts);
                }
                Command::Game(GameCommand::Analyser(step)) => {
                    let Some((_, Shown::Session(session))) = &self.map else { continue };
                    let state = &session.game.state;
                    let (orders, told) = self.analysers.obey(*step, state, &self.stage, &self.layouts);
                    self.ask(orders);
                    self.refuse(told.as_deref());
                }
                Command::Game(GameCommand::ClearBar(bar)) => self.action_bars.clear(*bar, &self.layouts),
                Command::Game(command) if self.minimap.obey(*command, Instant::now(), &mut self.stage) => {}
                Command::Game(command) if let Some(order) = self.trade_order(*command) => self.ask(vec![order]),
                Command::Game(command) => self.with_session(|session| {
                    let game = &session.game;
                    let order = game.fight.order_of(*command, &game.state);
                    if let Some(order) = order
                        .or_else(|| order_of(*command, &game.state))
                        .or_else(|| party::order_of(*command, &game.state))
                    {
                        session.ask(order);
                    }
                }),
                _ => {}
            }
        }
        requests.retain(|command| {
            !matches!(command, Command::Chat(_) | Command::Game(_) | Command::ComeBack(_) | Command::Act(_))
        });
        let Some(entrance) = &mut self.entrance else {
            // Without a login, a notice is always of a window of the game.
            if requests.contains(&Command::Cancel) {
                self.stage.close("notice");
            }
            return;
        };
        entrance.look_around(&mut self.stage, waker(&self.proxy));
        if entrance.is_leaving() {
            self.close_at = Some(Instant::now());
        }
        entrance.lobby.show_boosted(|| self.arguments.open_game(), &mut self.stage);
        let mut asked = entrance.update(&mut self.stage);
        for command in requests {
            asked = entrance.obey(command, &mut self.stage, waker(&self.proxy)).or(asked);
        }
        let result = match asked {
            Some(Request::Enter(target, request)) => {
                let start = Instant::now();
                entrance.lobby.files.take().map_or_else(|| self.arguments.open_game(), Ok).and_then(|(view, game)| {
                    println!("files of the game opened in {:.0} ms", start.elapsed().as_secs_f64() * 1000.0);
                    Ok((view, Session::join(target, request, game, waker(&self.proxy))?))
                })
            }
            Some(Request::GiveUp) => return self.forget_session(),
            None => return,
        };
        match result {
            Ok((view, session)) => {
                match view.pictures() {
                    Ok(pictures) => self.stage.see_things(pictures),
                    Err(error) => eprintln!("the items are not seen: {error:#}"),
                }
                self.map = Some((view, Shown::Session(Box::new(session))));
                self.talk = Some(Talk::new(&mut self.stage));
                self.forget_followed();
                self.session_at = Some(Instant::now());
                self.next_frame = Some(Instant::now());
            }
            Err(error) => {
                eprintln!("{error:#}");
                entrance.failed(&mut self.stage, "no-files");
            }
        }
    }

    fn trade_order(&mut self, command: GameCommand) -> Option<Order> {
        if let Some(order) = self.books.order_of(command, &mut self.stage) {
            return Some(order);
        }
        let game = if let Some((_, Shown::Session(session))) = &self.map { Some(&session.game) } else { None };
        self.trades.order_of(command, game, &self.stage)
    }

    /// Changes the login for the game when there is a whole picture of it.
    pub(super) fn reveal(&mut self) {
        let Some(entrance) = self.entrance.as_mut().filter(|entrance| entrance.is_entering()) else { return };
        let Some((map, Shown::Session(session))) = &self.map else { return };
        if session.game.state.map().center().is_some() && (map.is_loaded() || session.age() > LONGEST_WAIT) {
            entrance.entered(&mut self.stage);
            self.layouts.enter(entrance.character(), &mut self.stage);
            let title = entrance.character().to_owned();
            let returned = entrance.take_return();
            self.set_title(&title);
            self.open_game();
            if returned {
                self.bot.go_on(&mut self.stage);
            }
        }
    }

    /// Opens the windows of the game, as this player left them.
    pub(super) fn open_game(&mut self) {
        self.sound.enter();
        self.open_layout();
        Talk::open(&mut self.stage);
    }

    pub(super) fn open_layout(&mut self) {
        self.split.open(&mut self.stage, &self.layouts);
        self.action_bars.open(&mut self.stage, &self.layouts);
        self.panels.open(&mut self.stage, &self.layouts);
        self.character.open(&mut self.stage, &self.layouts);
        self.spell_list.open(&mut self.stage, &self.layouts);
        // Over the inventory.
        self.minimap.open(&mut self.stage);
        self.inventory.open(&mut self.stage, &self.layouts);
        self.button_bar.open(&mut self.stage, &self.layouts);
        self.battle.open(&mut self.stage, &self.layouts);
        self.containers.open(&mut self.stage, &self.layouts);
        self.loot.open(&mut self.stage, &self.layouts);
        Rc::make_mut(&mut self.stage.prices).open(&self.layouts);
        self.analysers.open(&mut self.stage, &self.layouts);
        self.trades.open(&mut self.stage, &self.layouts);
        self.books.open(&mut self.stage, &self.layouts);
        self.bot.open(&mut self.stage, &self.layouts);
    }

    /// The server is told first, so that the character does not stay behind.
    pub(super) fn close(&mut self, events: &ActiveEventLoop) {
        let left = match &mut self.map {
            Some((_, Shown::Session(session))) => session.leave(),
            _ => false,
        };
        if !left {
            return events.exit();
        }
        self.sound.close();
        self.session_at = Some(Instant::now());
        self.close_at = Some(Instant::now() + FAREWELL);
        if let Some(open) = &mut self.open {
            open.second = None;
            open.main.window.set_visible(false);
        }
    }
}
