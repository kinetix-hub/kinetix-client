// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

mod flow;
mod mouse;
mod shortcuts;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Result;
use kinetix_render::{Gpu, Rect, Screen};
use notify::{RecursiveMode, Watcher as _};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{Ime, MouseButton, MouseScrollDelta, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::ModifiersState;
use winit::window::{Window, WindowId};

use crate::account::Entrance;
use crate::action_bars::ActionBars;
use crate::arguments::Arguments;
use crate::battle::Battle;
use crate::character::Character;
use crate::containers::Containers;
use crate::hands::{Button, Hands};
use crate::inventory::Inventory;
use crate::language::Language;
use crate::layouts::Layouts;
use crate::map::{self, Land, MapView, Scene};
use crate::measure::Tour;
use crate::minimap::Minimap;
use crate::overhead::Overhead;
use crate::panels::Panels;
use crate::pictures::ItemPictures;
use crate::session::Session;
use crate::settings::Kept;
use crate::split::Split;
use crate::stage::Stage;
use crate::talk::Talk;
use crate::typing::Typing;
use mouse::{Cursors, Pointer, held};

/// Editors write a file in several steps; the files are read after they finish.
const SAVE_TIME: Duration = Duration::from_millis(80);
/// The map is drawn at most sixty times in a second, and less when nothing on it moves.
const FRAME: Duration = Duration::from_micros(16_667);
const PIXELS_PER_STEP: f64 = 48.0;
/// As in the official client.
const SMALLEST: LogicalSize<u32> = LogicalSize::new(1020, 650);
const SECOND_SIZE: PhysicalSize<u32> = PhysicalSize::new(800, 600);

/// What other threads tell the one of the window.
enum Signal {
    FilesChanged,
    /// Something came from the server.
    Network,
}

/// What the map shows.
enum Shown {
    Scene(Scene),
    Session(Box<Session>),
}

impl Shown {
    /// As it is at this moment.
    fn land(&mut self) -> &dyn Land {
        match self {
            Self::Scene(scene) => scene,
            Self::Session(session) => {
                session.game.settle();
                &session.game
            }
        }
    }
}

pub fn run(arguments: Arguments) -> Result<()> {
    let events = EventLoop::<Signal>::with_user_event().build()?;
    let mut stage = Stage::open(&arguments)?;
    // Only who plays has choices remembered; a proof would change the ones of the player.
    let kept = (arguments.logs_in() || arguments.data.is_some()).then(|| Kept::open(arguments.data.clone()));
    stage.open_addons(kept.clone());
    let language = Language::open(kept.clone(), arguments.language.as_deref(), &mut stage);
    let entrance =
        arguments.logs_in().then(|| Entrance::open(arguments.open_server(), arguments.data.clone(), &mut stage));
    let _watcher = watch(&arguments, stage.addon_folders(), events.create_proxy())?;
    let explored = kept.as_ref().and_then(Kept::folder).map(|folder| folder.join("minimap"));
    let minimap = Minimap::new(explored, Arc::new(waker(&events.create_proxy())));
    let mut layouts = Layouts::new(kept);
    let mut map = None;
    let mut talk = None;
    if let Some(scene) = arguments.open_scene()? {
        let view = arguments.open_game()?.0;
        stage.pictures = Some(view.pictures()?);
        map = Some((view, Shown::Scene(scene)));
    } else if arguments.connect.is_some() || arguments.replay.is_some() {
        let (view, game) = arguments.open_game()?;
        stage.pictures = Some(view.pictures()?);
        let wake = waker(&events.create_proxy());
        let session = match (&arguments.connect, &arguments.replay) {
            (None, Some(recording)) => Session::replay(recording, game)?,
            (Some(connect), _) => Session::enter(connect, game, wake)?,
            (None, None) => return Ok(()),
        };
        map = Some((view, Shown::Session(Box::new(session))));
        talk = Some(Talk::new(&mut stage));
        if let Some(connect) = &arguments.connect {
            layouts.enter(&connect.character, &mut stage);
        }
    }
    let action_bars = ActionBars::new(&arguments.root);
    let start = Instant::now();
    let proxy = events.create_proxy();
    let mut app = App {
        entrance,
        typing: Typing::default(),
        has_help: false,
        left_at: None,
        proxy,
        arguments,
        stage,
        map,
        talk,
        overhead: Overhead::default(),
        character: Character::default(),
        inventory: Inventory::default(),
        containers: Containers::default(),
        battle: Battle::default(),
        minimap,
        hands: Hands::default(),
        action_bars,
        language,
        layouts,
        split: Split::default(),
        panels: Panels::default(),
        cursor: Pointer::default(),
        cursors: Cursors::default(),
        tour: None,
        start,
        next_frame: Some(start),
        last_frame: start,
        session_at: Some(start),
        close_at: None,
        modifiers: ModifiersState::empty(),
        open: None,
        reload_at: None,
        failure: None,
    };
    if app.talk.is_some() {
        app.open_game();
    }
    events.run_app(&mut app)?;
    app.stage.close_addons();
    app.failure.map_or(Ok(()), Err)
}

/// Wakes the window from another thread.
fn waker(proxy: &EventLoopProxy<Signal>) -> impl Fn() + Send + Sync + 'static {
    let proxy = proxy.clone();
    move || {
        // It only fails when the client is already closing.
        let _ = proxy.send_event(Signal::Network);
    }
}

fn watch(
    arguments: &Arguments,
    addons: &[PathBuf],
    proxy: EventLoopProxy<Signal>,
) -> Result<notify::RecommendedWatcher> {
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        if event.is_ok_and(|event| !event.kind.is_access()) {
            // It only fails when the client is already closing.
            let _ = proxy.send_event(Signal::FilesChanged);
        }
    })?;
    let own = ["interface", "locales", "assets"].map(|folder| arguments.root.join(folder));
    for folder in own.iter().chain(addons) {
        if folder.is_dir() {
            watcher.watch(folder, RecursiveMode::Recursive)?;
        }
    }
    Ok(watcher)
}

/// A window of the system.
struct Pane {
    screen: Screen,
    window: Arc<Window>,
    /// Minimized, or with something else in front. Nothing is drawn on it.
    hidden: bool,
    /// Where the map goes.
    place: Rect,
}

impl Pane {
    fn redraw(&self) {
        if !self.hidden {
            self.window.request_redraw();
        }
    }

    /// Returns false when there is nothing to fit in, because the window is minimized.
    fn resize(&mut self, gpu: &Gpu, size: PhysicalSize<u32>) -> bool {
        self.hidden = size.width == 0 || size.height == 0;
        if !self.hidden {
            gpu.resize(&mut self.screen, size.width, size.height);
        }
        !self.hidden
    }
}

/// The windows share the graphics card and everything on it.
struct Open {
    gpu: Gpu,
    main: Pane,
    /// Only the map, to see it on another monitor.
    second: Option<Pane>,
}

struct App {
    arguments: Arguments,
    /// The login, when the client was opened by the player.
    entrance: Option<Entrance>,
    typing: Typing,
    /// Whether the system helps to write, as for Japanese. It would take the keys of the game.
    has_help: bool,
    /// When the player asked to leave the game.
    left_at: Option<Instant>,
    proxy: EventLoopProxy<Signal>,
    stage: Stage,
    map: Option<(MapView, Shown)>,
    /// The chat of the session.
    talk: Option<Talk>,
    /// The names and the marks over the creatures.
    overhead: Overhead,
    character: Character,
    inventory: Inventory,
    containers: Containers,
    battle: Battle,
    minimap: Minimap,
    /// What the mouse does with the things of the game.
    hands: Hands,
    action_bars: ActionBars,
    language: Language,
    layouts: Layouts,
    split: Split,
    panels: Panels,
    cursor: Pointer,
    cursors: Cursors,
    tour: Option<Tour>,
    start: Instant,
    /// When the map changes again; `None` when nothing on it moves.
    next_frame: Option<Instant>,
    last_frame: Instant,
    /// When to look at the session, even if nothing comes.
    session_at: Option<Instant>,
    /// The window is closed, and only waits for the server until then.
    close_at: Option<Instant>,
    modifiers: ModifiersState,
    open: Option<Open>,
    reload_at: Option<Instant>,
    failure: Option<anyhow::Error>,
}

impl App {
    fn open_window(&mut self, events: &ActiveEventLoop) -> Result<()> {
        let (width, height) = self.arguments.size;
        let attributes = Window::default_attributes()
            .with_title("Kinetix")
            .with_inner_size(PhysicalSize::new(width, height))
            .with_min_inner_size(SMALLEST);
        let window = Arc::new(events.create_window(attributes)?);
        let size = window.inner_size();
        let (gpu, surface) =
            Gpu::new(self.arguments.backends, self.arguments.card.as_deref(), Some(window.clone().into()))?;
        let screen = gpu.screen(surface, window.clone(), size.width, size.height)?;
        println!("drawing with {}", gpu.description());
        let main = Pane { screen, window, hidden: false, place: Rect::default() };
        self.open = Some(Open { gpu, main, second: None });
        self.fit(size);
        if self.arguments.second {
            self.toggle_second(events)?;
        }
        self.cursors = Cursors::open(&self.arguments.root, events);
        self.cursor = Pointer::default();
        if let Some(open) = &self.open {
            open.main.window.set_cursor(self.cursors.of(self.cursor));
        }
        self.tour = self.arguments.measure.then(Tour::start);
        Ok(())
    }

    fn toggle_second(&mut self, events: &ActiveEventLoop) -> Result<()> {
        let Some(open) = &mut self.open else { return Ok(()) };
        if open.second.take().is_some() || self.map.is_none() {
            return Ok(());
        }
        let mut attributes = Window::default_attributes().with_title("Kinetix - map").with_inner_size(SECOND_SIZE);
        // On another monitor when there is one.
        let current = open.main.window.current_monitor();
        if let Some(other) = events.available_monitors().find(|monitor| Some(monitor) != current.as_ref()) {
            let corner = other.position();
            attributes = attributes.with_position(PhysicalPosition::new(corner.x + 80, corner.y + 80));
        }
        let window = Arc::new(events.create_window(attributes)?);
        let size = window.inner_size();
        let screen = open.gpu.screen(None, window.clone(), size.width, size.height)?;
        open.second = Some(Pane { screen, window, hidden: false, place: Rect::default() });
        self.fit_second(size);
        Ok(())
    }

    fn fit(&mut self, size: PhysicalSize<u32>) {
        let Some(open) = &mut self.open else { return };
        if !open.main.resize(&open.gpu, size) {
            return;
        }
        let scale = open.main.window.scale_factor() as f32 * self.arguments.scale;
        self.stage.set_view(size.width, size.height, scale);
    }

    fn fit_second(&mut self, size: PhysicalSize<u32>) {
        let Some(open) = &mut self.open else { return };
        if let Some(second) = &mut open.second
            && second.resize(&open.gpu, size)
        {
            second.place = map::place(Rect::new(0.0, 0.0, size.width as f32, size.height as f32));
            second.redraw();
        }
    }

    fn draw(&mut self) {
        let Some(open) = &mut self.open else { return };
        let place = open.main.place;
        self.stage.paint(|mut over| {
            let Some((view, shown)) = &self.map else { return };
            if let Shown::Session(session) = shown {
                self.overhead.paint(&mut over, &view.spots, place, &session.game.state, Instant::now());
            }
            if let Some(talk) = &mut self.talk {
                talk.paint(&mut over, view, place);
            }
        });
        let start = Instant::now();
        let world = self.map.as_mut().map(|(map, _)| (&mut map.world, open.main.place));
        if !open.gpu.show(&open.main.screen, self.stage.frame(world)) {
            open.main.redraw();
        }
        if let Some(tour) = &mut self.tour {
            tour.shown(start);
        }
    }

    fn draw_second(&mut self) {
        let Some(open) = &mut self.open else { return };
        let Some(second) = open.second.as_ref().filter(|second| !second.hidden) else { return };
        let world = self.map.as_mut().map(|(map, _)| (&mut map.world, second.place));
        if !open.gpu.show(&second.screen, self.stage.bare_frame(world)) {
            second.redraw();
        }
        if let Some(tour) = &mut self.tour {
            tour.shown_second();
        }
    }

    /// What happens in the second window never reaches the interface, which is in the main one.
    fn second_event(&mut self, events: &ActiveEventLoop, event: WindowEvent) {
        let Some(second) = self.open.as_mut().and_then(|open| open.second.as_mut()) else { return };
        match event {
            WindowEvent::CloseRequested => {
                if let Some(open) = &mut self.open {
                    open.second = None;
                }
            }
            WindowEvent::RedrawRequested => self.draw_second(),
            WindowEvent::Resized(size) => self.fit_second(size),
            WindowEvent::Occluded(hidden) => {
                second.hidden = hidden;
                second.redraw();
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if !self.presses_action(&event) && !event.repeat {
                    self.key(events, event.physical_key, event.state);
                }
            }
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers = modifiers.state(),
            WindowEvent::Focused(false) => self.with_session(Session::release_all),
            _ => {}
        }
    }

    /// Prepares the map when it is time to. Returns whether there is something new to draw.
    fn move_map(&mut self, events: &ActiveEventLoop) -> bool {
        let now = Instant::now();
        let (Some((map, shown)), Some(at)) = (&mut self.map, self.next_frame.filter(|at| *at <= now)) else {
            return false;
        };
        let moment = (now - self.start).as_millis() as u64;
        let changes_in = match &mut self.tour {
            Some(tour) => tour.prepare(map, shown.land(), moment),
            None => Some(map.prepare(shown.land(), moment)),
        };
        self.last_frame = now;
        let Some(changes_in) = changes_in else {
            events.exit();
            return false;
        };
        // Counted from when this frame should have come, so that small delays do not add up.
        let next = (at + FRAME).max(now + Duration::from_millis(changes_in.into()));
        self.next_frame = (changes_in < u32::MAX).then_some(if next + FRAME < now { now } else { next });
        true
    }

    /// Does something with the session, if there is one, and lets it act at once.
    fn with_session(&mut self, act: impl FnOnce(&mut Session)) {
        if let Some((_, Shown::Session(session))) = &mut self.map {
            act(session);
            self.session_at = Some(Instant::now());
        }
    }
}

impl ApplicationHandler<Signal> for App {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.open.is_none()
            && let Err(error) = self.open_window(events)
        {
            self.failure = Some(error);
            events.exit();
        }
    }

    fn user_event(&mut self, _: &ActiveEventLoop, signal: Signal) {
        match signal {
            Signal::FilesChanged => self.reload_at = Some(Instant::now() + SAVE_TIME),
            Signal::Network => self.session_at = Some(Instant::now()),
        }
    }

    fn new_events(&mut self, _: &ActiveEventLoop, _: StartCause) {
        if self.reload_at.is_some_and(|at| Instant::now() >= at) {
            self.reload_at = None;
            let start = Instant::now();
            self.stage.reload();
            println!("files read again in {:.1} ms", start.elapsed().as_secs_f64() * 1000.0);
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if self.open.as_ref().is_some_and(|open| open.main.window.id() != id) {
            return self.second_event(events, event);
        }
        let interface = &mut self.stage.interface;
        match event {
            WindowEvent::CloseRequested => self.close(events),
            WindowEvent::RedrawRequested => self.draw(),
            WindowEvent::Resized(size) => self.fit(size),
            WindowEvent::ScaleFactorChanged { .. } => {
                if let Some(size) = self.open.as_ref().map(|open| open.main.window.inner_size()) {
                    self.fit(size);
                }
            }
            WindowEvent::Occluded(hidden) => {
                if let Some(open) = &mut self.open {
                    open.main.hidden = hidden;
                    open.main.redraw();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.typing.pointer = (position.x, position.y);
                interface.pointer_moved(position.x as f32, position.y as f32);
                self.reach_out();
            }
            WindowEvent::CursorLeft { .. } => interface.pointer_left(),
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => self.click(Button::Left, state),
            WindowEvent::MouseInput { state, button: MouseButton::Right, .. } => self.click(Button::Right, state),
            WindowEvent::MouseWheel { delta, .. } => interface.wheel(match delta {
                MouseScrollDelta::LineDelta(_, steps) => steps,
                MouseScrollDelta::PixelDelta(moved) => (moved.y / PIXELS_PER_STEP) as f32,
            }),
            WindowEvent::KeyboardInput { event, is_synthetic, .. } => {
                // Keys that were already down when the window came to the front are not typed again.
                let is_typed = !is_synthetic
                    && (self.grips_key(&event) || self.typing.key(&event, self.modifiers, &mut self.stage.interface));
                if !is_typed && !event.repeat {
                    self.key(events, event.physical_key, event.state);
                }
            }
            WindowEvent::Ime(Ime::Commit(text)) => self.typing.write(&text, interface),
            WindowEvent::ModifiersChanged(modifiers) => {
                self.modifiers = modifiers.state();
                self.hands.held = held(self.modifiers);
            }
            WindowEvent::Focused(false) => {
                interface.close_popups(None);
                self.hands.let_go(&mut self.stage);
                self.action_bars.let_go(&mut self.stage);
                self.with_session(Session::release_all);
            }
            _ => {}
        }
    }

    /// Nothing is drawn while nothing changes.
    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        self.play(events);
        let moved = self.move_map(events);
        self.reveal();
        let mut changed = self.stage.update();
        self.attend();
        self.use_hands();
        changed |= self.stage.pictures.as_ref().and_then(ItemPictures::wake_at).is_some_and(|at| at <= Instant::now());
        changed |= self.talk.as_mut().is_some_and(|talk| talk.show(Instant::now(), &mut self.stage));
        changed |= self.overhead.is_due(Instant::now());
        self.language.update(&self.stage);
        if self.layouts.update(&mut self.stage) {
            self.panels.close(&mut self.stage);
            self.open_layout();
        }
        if let Some((_, Shown::Session(session))) = &self.map {
            let game = &session.game;
            changed |= self.minimap.update(Instant::now(), &game.state, &mut self.stage);
            self.character.update(&game.state, &mut self.stage, &self.layouts);
            self.inventory.update(Instant::now(), &game.state, &game.appearances, &mut self.stage, &self.layouts);
            let orders = self.containers.update(&game.state, &game.appearances, &mut self.stage, &self.layouts);
            let refusal = self.battle.update(&game.state, &game.fight, game.now(), &mut self.stage, &self.layouts);
            self.ask(orders);
            self.refuse(refusal);
        }
        self.split.update(Instant::now(), &mut self.stage, &self.layouts);
        self.panels.update(Instant::now(), &mut self.stage, &self.layouts);
        let tick_at = self.stage.interface.tick(Instant::now());
        let blink_at = self.typing.blink(&mut self.stage.interface);
        changed |= self.stage.update();
        let place = self.stage.map_place();
        let is_typing = self.stage.interface.is_typing();
        let cursor = self.pointer();
        if let Some(open) = &mut self.open {
            if self.cursor != cursor {
                self.cursor = cursor;
                open.main.window.set_cursor(self.cursors.of(cursor));
            }
            changed |= open.main.place != place;
            open.main.place = place;
            if self.has_help != is_typing {
                open.main.window.set_ime_allowed(is_typing);
                self.has_help = is_typing;
            }
            if changed || moved {
                open.main.redraw();
            }
            if let Some(second) = &open.second {
                if moved {
                    second.redraw();
                }
                let hide = self.tour.as_ref().is_some_and(Tour::hides_second);
                if self.tour.is_some() && second.window.is_minimized() != Some(hide) {
                    second.window.set_minimized(hide);
                }
            }
        }
        let map_at = self.next_frame.filter(|_| self.map.is_some());
        let wake = [
            self.reload_at,
            map_at,
            self.session_at,
            self.close_at,
            blink_at,
            tick_at,
            self.talk.as_ref().and_then(Talk::wake_at),
            self.overhead.wake_at(),
            self.inventory.wake_at(),
            self.battle.wake_at(),
            self.minimap.wake_at(),
            self.action_bars.wake_at(),
            self.stage.pictures.as_ref().and_then(ItemPictures::wake_at),
            self.split.wake_at(),
            self.panels.wake_at(),
            self.stage.wake_at(),
            self.entrance.as_ref().and_then(Entrance::wake_at),
        ]
        .into_iter()
        .flatten()
        .min();
        events.set_control_flow(wake.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }
}
