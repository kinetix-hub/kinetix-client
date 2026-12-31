// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

mod menu;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use anyhow::{Context as _, Result, anyhow};
use kinetix_render::{DrawList, Fonts, Frame, Images, Rect, World};
use kinetix_script::{Command, Limits, Script};
use kinetix_ui::{Interface, Library, Store, UiError, Value};

use crate::arguments::Arguments;
use crate::map;
use menu::Menu;

const FIRST_WINDOWS: [&str; 2] = ["skills", "options"];
const ERRORS_WINDOW: &str = "file-errors";
/// Parts of the data that windows can change. The rest comes from the server.
const WRITABLE: &[&str] =
    &["options", "login", "secret", "characters", "chat-input", "open-channel", "layout", "examples"];
/// Things asked by the windows that are for the client. Nobody asks for so many before they are seen.
const MOST_REQUESTS: usize = 64;
const MOST_ERRORS_SHOWN: usize = 8;

/// The interface with its data and scripts, wherever it is drawn.
pub struct Stage {
    root: PathBuf,
    store: Rc<RefCell<Store>>,
    pub interface: Interface,
    scripts: Vec<Script>,
    pub fonts: Fonts,
    pub images: Images,
    pub list: DrawList,
    nothing: DrawList,
    menu: Menu,
    /// What the windows asked for and the stage cannot do.
    pub requests: Vec<Command>,
}

impl Stage {
    pub fn open(arguments: &Arguments) -> Result<Self> {
        let root = arguments.root.clone();
        let library = load(&root).map_err(|errors| anyhow!("{}", lines(&errors).join("\n")))?;
        let data = root.join("tests/screens/simulated.toml");
        let data = std::fs::read_to_string(&data).with_context(|| data.display().to_string())?;
        let mut store = Store::new(toml::from_str::<toml::Value>(&data)?.into());
        store.set("options.language", Value::Text(arguments.language.clone()));
        let store = Rc::new(RefCell::new(store));
        let mut stage = Self {
            interface: Interface::new(library.clone(), store.clone(), &arguments.language),
            store,
            scripts: Vec::new(),
            fonts: Fonts::load(&system_fonts()),
            images: Images::new(root.join("assets/images")),
            list: DrawList::default(),
            nothing: DrawList::default(),
            menu: Menu::default(),
            requests: Vec::new(),
            root,
        };
        // The options would cover the map, and what the skills show is made up.
        let given = arguments.windows.iter().map(String::as_str).collect::<Vec<_>>();
        let windows = match arguments {
            _ if !given.is_empty() => &given[..],
            Arguments { connect: Some(_), .. } | Arguments { replay: Some(_), .. } => &[][..],
            Arguments { scene: Some(_), .. } => &FIRST_WINDOWS[..1],
            // The account opens its own.
            _ if arguments.logs_in() => &[],
            _ => &FIRST_WINDOWS,
        };
        for window in windows {
            stage.interface.open(window).map_err(|errors| anyhow!("{}", lines(&errors).join("\n")))?;
        }
        stage.start_scripts(&library);
        Ok(stage)
    }

    fn start_scripts(&mut self, library: &Library) {
        self.scripts.clear();
        for (_, path) in library.scripts() {
            let name = path.strip_prefix(&self.root).unwrap_or(path).to_string_lossy().replace('\\', "/");
            let source = match std::fs::read_to_string(path) {
                Ok(source) => source,
                Err(error) => {
                    self.report(vec![format!("{name}: {error}")]);
                    continue;
                }
            };
            match Script::start(&name, &source, &self.store, WRITABLE, Limits::default()) {
                Ok(script) => self.scripts.push(script),
                Err(error) => self.report(vec![error.to_string()]),
            }
        }
    }

    pub fn set_view(&mut self, width: u32, height: u32, scale: f32) {
        self.fonts.forget_glyphs();
        self.interface.set_view(width as f32, height as f32, scale);
    }

    /// Reads the files again. With a mistake in them, what was on the screen stays and the mistake is shown.
    pub fn reload(&mut self) {
        self.interface.close_popups(None);
        self.interface.close(ERRORS_WINDOW);
        let library = match load(&self.root) {
            Ok(library) => library,
            Err(errors) => return self.report(lines(&errors)),
        };
        self.images = Images::new(self.root.join("assets/images"));
        if let Err(errors) = self.interface.reload(library.clone()) {
            self.report(lines(&errors));
        }
        self.start_scripts(&library);
    }

    fn report(&mut self, errors: Vec<String>) {
        errors.iter().for_each(|error| eprintln!("{error}"));
        let shown = errors.into_iter().take(MOST_ERRORS_SHOWN).map(Value::Text).collect();
        self.store.borrow_mut().set("file-errors", Value::List(shown));
        if self.interface.open(ERRORS_WINDOW).is_err() {
            eprintln!("the window '{ERRORS_WINDOW}' could not be opened");
        }
    }

    /// Runs what the player caused and updates the screen. Returns whether there is something new to draw.
    pub fn update(&mut self) -> bool {
        for event in self.interface.take_events() {
            if self.answer_menu(&event) {
                continue;
            }
            let mut errors = Vec::new();
            let mut commands = Vec::new();
            for (number, script) in self.scripts.iter_mut().enumerate() {
                errors.extend(script.handle(&event, &self.interface).iter().map(ToString::to_string));
                commands.extend(script.take_commands().into_iter().map(|command| (number, command)));
            }
            commands.into_iter().for_each(|(script, command)| self.obey(script, command));
            if !errors.is_empty() {
                self.report(errors);
            }
        }
        self.interface.update(&mut self.fonts)
    }

    /// Does what one of the scripts asked for.
    fn obey(&mut self, script: usize, command: Command) {
        match command {
            Command::Menu(entries) => self.open_menu(Menu::Script(script), entries),
            Command::Open(window) => self.open_window(&window),
            Command::Close(window) => self.interface.close(&window),
            Command::SetLanguage(language) => self.interface.set_language(&language),
            Command::Log(line) => println!("{line}"),
            other if self.requests.len() < MOST_REQUESTS => self.requests.push(other),
            _ => {}
        }
    }

    pub fn open_window(&mut self, window: &str) {
        if let Err(errors) = self.interface.open(window) {
            self.report(lines(&errors));
        }
    }

    pub fn close(&mut self, window: &str) {
        self.interface.close(window);
    }

    /// Whether there is no game to show.
    pub fn mark_outside(&mut self, outside: bool) {
        self.interface.mark_screen("outside", outside);
    }

    /// Where the map goes, in pixels of the screen.
    pub fn map_place(&self) -> Rect {
        let room = self.interface.area("#map").unwrap_or_default();
        if self.interface.is_open("map-frame") {
            map::framed(room, self.interface.letters().1)
        } else {
            map::place(room)
        }
    }

    /// Presses and releases in the middle of an element. `None` when it is not on the screen.
    pub fn click(&mut self, selector: &str) -> Option<()> {
        let area = self.interface.area(selector)?;
        self.interface.pointer_moved(area.x + area.width / 2.0, area.y + area.height / 2.0);
        self.interface.pointer_pressed();
        self.interface.pointer_released();
        Some(())
    }

    /// Rests the pointer in the middle of an element, until what explains it is shown.
    pub fn point(&mut self, selector: &str) -> Option<()> {
        let area = self.interface.area(selector)?;
        self.interface.pointer_moved(area.x + area.width / 2.0, area.y + area.height / 2.0);
        let now = std::time::Instant::now();
        self.interface.tick(now);
        self.interface.tick(now + std::time::Duration::from_secs(1));
        Some(())
    }

    /// Paints the interface over what `below` paints over the world.
    pub fn paint(&mut self, below: impl FnOnce(&mut DrawList, &mut Fonts, &Interface)) {
        self.list.clear();
        self.interface.paint_behind(&mut self.list, &mut self.images, &mut self.fonts);
        self.list.put_world();
        below(&mut self.list, &mut self.fonts, &self.interface);
        self.interface.paint(&mut self.list, &mut self.images, &mut self.fonts);
    }

    /// What was painted, over the world.
    pub fn frame<'a>(&'a mut self, world: Option<(&'a mut World, Rect)>) -> Frame<'a> {
        Frame { world, list: &self.list, images: &mut self.images, fonts: &mut self.fonts }
    }

    /// Only the world, for windows without interface.
    pub fn bare_frame<'a>(&'a mut self, world: Option<(&'a mut World, Rect)>) -> Frame<'a> {
        Frame { world, list: &self.nothing, images: &mut self.images, fonts: &mut self.fonts }
    }

    pub fn script_memory(&self) -> usize {
        self.scripts.iter().map(Script::memory).sum()
    }

    pub fn text(&self, path: &str) -> String {
        self.store.borrow().get(path).map(ToString::to_string).unwrap_or_default()
    }

    pub fn is_true(&self, path: &str) -> bool {
        self.store.borrow().get(path).is_some_and(Value::is_true)
    }

    /// Adds to the end of a list, which loses its first ones when it has too many.
    pub fn push(&mut self, path: &str, value: Value, most: usize) {
        self.store.borrow_mut().push(path, value, most);
    }

    pub fn change(&mut self, path: &str, value: Value) {
        self.store.borrow_mut().set(path, value);
    }
}

pub fn load(root: &std::path::Path) -> Result<Arc<Library>, Vec<UiError>> {
    Library::load(&root.join("interface"), &root.join("locales"))
}

fn lines(errors: &[UiError]) -> Vec<String> {
    errors.iter().map(ToString::to_string).collect()
}

/// Verdana, used by the official client, comes with the system and cannot be given with ours.
fn system_fonts() -> Vec<PathBuf> {
    let folder = std::env::var_os("WINDIR").map(|windows| PathBuf::from(windows).join("Fonts"));
    folder.map(|folder| ["verdana.ttf", "verdanab.ttf"].map(|name| folder.join(name)).to_vec()).unwrap_or_default()
}

#[cfg(test)]
mod tests;
