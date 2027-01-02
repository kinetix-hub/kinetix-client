// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

mod addons;
mod menu;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use anyhow::{Context as _, Result, anyhow};
use kinetix_render::{DrawList, Fonts, Frame, Images, Rect, World};
use kinetix_script::{Access, Command, Limits, Script, ScriptError};
use kinetix_ui::{Interface, Library, NoThings, Store, Things, UiError, Value, overlap};

use crate::addons::Addons;
use crate::arguments::Arguments;
use crate::map;
use crate::options::{self, Choices};
use crate::pictures::ItemPictures;
use crate::prices::Prices;
pub use menu::Asker;
use menu::Menu;

const FIRST_WINDOWS: [&str; 2] = ["skills", "options"];
const ERRORS_WINDOW: &str = "file-errors";
/// Parts of the data that windows can change. The rest comes from the server.
const WRITABLE: &[&str] = &[
    "options",
    "login",
    "secret",
    "characters",
    "crash-choice",
    "update-choice",
    "gallery-choice",
    "chat-input",
    "open-channel",
    "layout",
    "examples",
    "addon-request",
    "move-amount",
    "container-question",
    "battle-name",
    "assign",
    "spell-list",
    "analyser-target",
    "analyser-source",
    "blessings",
    "bot-choice",
    "bot-terms",
    "loot",
    "clear-loot-list",
    "hotkeys",
    "map-mark",
    "npc-input",
    "npc-size",
    "trade",
    "trade-warning",
    "stash-search",
    "locker-choice",
    "market-choice",
    "paper-text",
    "quest-choice",
    "cyclopedia-choice",
    "boss-difficulty-choice",
    "guild-choice",
    "store-choice",
    "prey-choice",
    "imbuing-choice",
    "forge-choice",
    "proficiency-choice",
    "reward-choice",
    "highscore-choice",
    "vip-choice",
    "vip-edit",
    "vip-name",
    "social-choice",
    "social-marks",
    "team-choice",
    "wheel-choice",
    "wheel-preset",
    "task-choice",
    "calendar-choice",
    "outfit-choice",
    "podium-choice",
    "soulseals-choice",
    "outfit-name",
];
/// Things asked by the windows that are for the client. Nobody asks for so many before they are seen.
const MOST_REQUESTS: usize = 64;
const MOST_ERRORS_SHOWN: usize = 8;

/// A script that is running, and of which addon.
struct Running {
    script: Script,
    addon: Option<String>,
    mistakes: u32,
}

/// The room beside the map and between it and the chat that the bars with actions have, in interface pixels.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Taken {
    pub left: f32,
    pub right: f32,
    pub below: f32,
}

/// What is needed to paint over the map.
pub struct Over<'a> {
    pub list: &'a mut DrawList,
    pub images: &'a mut Images,
    pub fonts: &'a mut Fonts,
    pub interface: &'a Interface,
}

/// The interface with its data and scripts, wherever it is drawn.
pub struct Stage {
    root: PathBuf,
    store: Rc<RefCell<Store>>,
    pub interface: Interface,
    scripts: Vec<Running>,
    addons: Addons,
    /// The files of the client, without addons, and what is in use.
    base: Arc<Library>,
    library: Arc<Library>,
    /// There is no game to show, and addons cannot open windows.
    is_outside: bool,
    pub fonts: Fonts,
    pub images: Images,
    pub list: DrawList,
    nothing: DrawList,
    menu: Menu,
    /// Which entry was chosen in the menu of a thing.
    chosen: Option<(Asker, usize)>,
    /// The items of the game. Nothing without its files.
    pub pictures: Option<ItemPictures>,
    /// What they are worth.
    pub prices: Rc<Prices>,
    pub taken: Taken,
    /// The options, and how many times something of them changed.
    pub choices: Choices,
    pub option_changes: u32,
    /// What the windows asked for and the stage cannot do.
    pub requests: Vec<Command>,
}

/// What is shown when there is no server to tell it, to see the windows while they are made.
fn made_up(root: &Path) -> Result<Value> {
    let data = root.join("tests/screens/simulated.toml");
    let data = std::fs::read_to_string(&data).with_context(|| data.display().to_string())?;
    Ok(toml::from_str::<toml::Value>(&data)?.into())
}

impl Stage {
    pub fn open(arguments: &Arguments) -> Result<Self> {
        let root = arguments.root.clone();
        let library = load(&root).map_err(|errors| anyhow!("{}", lines(&errors).join("\n")))?;
        let store = Store::new(if arguments.is_made_up() { made_up(&root)? } else { Value::map([]) });
        let store = Rc::new(RefCell::new(store));
        let mut stage = Self {
            interface: Interface::new(library.clone(), store.clone(), "en"),
            store,
            scripts: Vec::new(),
            addons: Addons::default(),
            base: library.clone(),
            library: library.clone(),
            is_outside: false,
            fonts: Fonts::load(&system_fonts()),
            images: Images::new(root.join("assets/images")),
            list: DrawList::default(),
            nothing: DrawList::default(),
            menu: Menu::default(),
            chosen: None,
            pictures: None,
            prices: Rc::default(),
            taken: Taken::default(),
            choices: Choices::default(),
            option_changes: 0,
            requests: Vec::new(),
            root,
        };
        stage.change("client.playing", Value::Bool(true));
        options::begin(&mut stage);
        stage.show_languages();
        if let Some(language) = &arguments.language {
            stage.set_language(language);
        }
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

    /// The scripts of the client. The ones of addons are started when their files are added.
    fn start_scripts(&mut self, library: &Library) {
        self.scripts.clear();
        for path in library.scripts() {
            let name = path.strip_prefix(&self.root).unwrap_or(path).to_string_lossy().replace('\\', "/");
            let source = match std::fs::read_to_string(path) {
                Ok(source) => source,
                Err(error) => {
                    self.report(vec![format!("{name}: {error}")]);
                    continue;
                }
            };
            match Script::start(&name, &source, &self.store, &Access::Client(WRITABLE), Limits::default()) {
                Ok(script) => self.scripts.push(Running { script, addon: None, mistakes: 0 }),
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
        self.stop_addons();
        self.start_scripts(&library);
        self.base = library;
        self.addons.look();
        self.use_addons();
        self.show_languages();
    }

    /// Changes every text, and what the options say is chosen.
    pub fn set_language(&mut self, language: &str) {
        self.interface.set_language(language);
        self.change("options.language", Value::Text(self.interface.language().to_owned()));
    }

    fn show_languages(&mut self) {
        let languages = self.interface.languages().map(|language| Value::Text(language.to_owned())).collect();
        self.change("choices.language", Value::List(languages));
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
            let interface = &self.interface;
            let answered = self.scripts.iter_mut().map(|running| running.script.handle(&event, interface)).collect();
            self.finish(answered);
        }
        self.tell_changes(Instant::now());
        self.read_options();
        let mut changed = self.interface.update(&mut self.fonts);
        if self.interface.let_go() {
            self.tell_changes(Instant::now());
            self.read_options();
            self.interface.update(&mut self.fonts);
            changed = true;
        }
        // What it says about an element depends on where the element was put.
        if self.interface.inspect() {
            self.interface.update(&mut self.fonts);
            return true;
        }
        changed
    }

    /// Does what the scripts asked for and shows their mistakes, given in the order of the scripts.
    fn finish(&mut self, answered: Vec<Vec<ScriptError>>) {
        let mut errors = Vec::new();
        let mut commands = Vec::new();
        for (number, (running, mistakes)) in self.scripts.iter_mut().zip(answered).enumerate() {
            running.mistakes += mistakes.len() as u32;
            errors.extend(mistakes.iter().map(ToString::to_string));
            commands.extend(running.script.take_commands().into_iter().map(|command| (number, command)));
        }
        commands.into_iter().for_each(|(script, command)| self.obey(script, command));
        if !errors.is_empty() {
            errors.extend(self.stop_failing());
            self.report(errors);
        }
    }

    /// Does what one of the scripts asked for.
    fn obey(&mut self, script: usize, command: Command) {
        let is_of_addon = self.scripts.get(script).is_some_and(|running| running.addon.is_some());
        match command {
            Command::Open(_) if is_of_addon && self.is_outside => {}
            Command::TurnAddon(id, on) => self.turn_addon(&id, on),
            Command::OpenAddon(id) => self.open_addon(&id),
            Command::OpenAddonFolder => self.open_addon_folder(),
            Command::Menu(entries) => self.open_menu(Menu::Script(script), entries),
            Command::Open(window) => self.open_window(&window),
            Command::Close(window) => self.interface.close(&window),
            Command::SetLanguage(language) => self.set_language(&language),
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
        self.is_outside = outside;
        self.change("client.playing", Value::Bool(!outside));
        if outside {
            self.close_addon_dialogs();
        }
    }

    /// Where the map goes, in pixels of the screen.
    pub fn map_place(&self) -> Rect {
        let mut room = self.interface.area("#map").unwrap_or_default();
        if self.interface.is_open("map-frame") {
            let scale = self.interface.letters().1;
            room.x += self.taken.left * scale;
            room.width -= (self.taken.left + self.taken.right) * scale;
            map::framed(room, scale, self.choices.whole_sizes)
        } else {
            map::place(room, self.choices.whole_sizes)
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

    /// Where the files of the client are.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// From now on the windows show the items of these files.
    pub fn see_things(&mut self, pictures: ItemPictures) {
        Rc::make_mut(&mut self.prices).files = pictures.files.clone();
        self.pictures = Some(pictures);
    }

    /// Paints the interface over what `below` paints over the world.
    pub fn paint(&mut self, below: impl FnOnce(Over<'_>)) {
        self.list.clear();
        self.images.next_frame();
        if let Some(pictures) = &mut self.pictures {
            pictures.follow(&self.prices, self.choices.loot_color);
            pictures.begin(&mut self.images);
        }
        self.interface.paint_behind(&mut self.list, &mut self.images, &mut self.fonts);
        self.list.put_world();
        let (images, fonts, interface) = (&mut self.images, &mut self.fonts, &self.interface);
        below(Over { list: &mut self.list, images, fonts, interface });
        let mut nothing = NoThings;
        let things: &mut dyn Things = match &mut self.pictures {
            Some(pictures) => pictures,
            None => &mut nothing,
        };
        self.interface.paint(&mut self.list, &mut self.images, &mut self.fonts, things);
        if let Some(pictures) = &mut self.pictures {
            pictures.finish();
        }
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
        self.scripts.iter().map(|running| running.script.memory()).sum()
    }

    pub fn text(&self, path: &str) -> String {
        self.store.borrow().get(path).map(ToString::to_string).unwrap_or_default()
    }

    pub fn number(&self, path: &str) -> Option<f64> {
        self.store.borrow().get(path).and_then(Value::number)
    }

    /// Reads the options again when something changed in them.
    fn read_options(&mut self) {
        let store = self.store.borrow();
        if store.changes().iter().any(|change| overlap(options::OPTIONS, change)) {
            self.choices = store.get(options::OPTIONS).map(Choices::read).unwrap_or_default();
            self.option_changes = self.option_changes.wrapping_add(1);
        }
    }

    /// A copy of what is there.
    pub fn value(&self, path: &str) -> Value {
        self.store.borrow().get(path).cloned().unwrap_or_default()
    }

    /// What a window asked for, which is then forgotten. `None` when nothing is there.
    pub fn take(&mut self, path: &str) -> Option<Value> {
        let value = Some(self.value(path)).filter(|value| *value != Value::Nil)?;
        self.change(path, Value::Nil);
        Some(value)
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
