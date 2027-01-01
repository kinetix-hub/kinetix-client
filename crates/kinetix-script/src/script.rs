// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use kinetix_ui::{EVENTS, Event, Interface, Store, Value, overlap};
use mlua::chunk::ChunkMode;
use mlua::{Function, Lua, LuaOptions, StdLib, Table, VmState};

use crate::access::{Access, MOST_OWN, Turn};
use crate::act::{self, GameCommand};
use crate::chat::{self, ChatCommand};
use crate::convert::{from_script, to_script};
use crate::menu::{self, Chosen};

/// A script that takes too long this many times is stopped for good.
const MOST_DELAYS: u32 = 3;
const MOST_HANDLERS: usize = 256;
/// Commands are taken after each event; more than this in one event is a mistake.
const MOST_COMMANDS: usize = 64;
/// In a busy computer the time passes while a script does nothing: it is only late after this many steps.
const LEAST_STEPS: u32 = 10_000;
/// How long after its time it is late, however little it did.
const GRACE: Duration = Duration::from_millis(500);
/// The events where the player chose to do something. The others also come by themselves.
const PRESSES: [&str; 9] =
    ["click", "double-click", "right-click", "submit", "cancel", "up", "down", "next", "previous"];

/// What a script asks the client to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Open(String),
    Close(String),
    SetLanguage(String),
    Log(String),
    /// Asks the site, with what is in the fields.
    Login,
    /// Forgets the account.
    LogOut,
    /// Enters with a character.
    Play(String),
    /// Gives up what is going on, or closes the notice.
    Cancel,
    /// After a death: back to the game, or to the list of characters.
    ComeBack(bool),
    /// Does what a key would do, by its name in the file of the keys.
    Act(String),
    /// Opens a page of `config/client.toml`, by its name, in the browser.
    OpenLink(String),
    Chat(ChatCommand),
    Game(GameCommand),
    /// Opens a menu where the pointer is, with these entries.
    Menu(Vec<Value>),
    /// Starts or stops an addon.
    TurnAddon(String, bool),
    /// Opens the main window of an addon.
    OpenAddon(String),
    /// Shows the folder where the player puts addons.
    OpenAddonFolder,
}

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub memory: usize,
    pub time: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self { memory: 16 * 1024 * 1024, time: Duration::from_millis(50) }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{script}: {message}")]
pub struct ScriptError {
    pub script: String,
    pub message: String,
}

struct Handler {
    window: String,
    event: String,
    selector: String,
    run: Function,
}

type Handlers = Rc<RefCell<Vec<Handler>>>;
type Watches = Rc<RefCell<Vec<(String, Function)>>>;
type Commands = Rc<RefCell<Vec<Command>>>;

/// What a script did of what it may do in one answer.
#[derive(Clone, Copy)]
struct Clock {
    until: Instant,
    steps: u32,
}

impl Clock {
    fn is_late(self) -> bool {
        let now = Instant::now();
        now > self.until && (self.steps > LEAST_STEPS || now > self.until + GRACE)
    }
}

/// One script, with its own memory.
pub struct Script {
    name: String,
    lua: Lua,
    handlers: Handlers,
    watches: Watches,
    commands: Commands,
    chosen: Chosen,
    turn: Turn,
    clock: Rc<Cell<Clock>>,
    limits: Limits,
    delays: u32,
}

impl Script {
    /// Runs the file once, which is when it says what it wants to hear about.
    pub fn start(
        name: &str,
        source: &str,
        store: &Rc<RefCell<Store>>,
        access: &Access,
        limits: Limits,
    ) -> Result<Self, ScriptError> {
        let failed = |error: mlua::Error| ScriptError { script: name.to_owned(), message: error.to_string() };
        let mut script = Self::prepare(name, store, access, limits).map_err(failed)?;
        let chunk = script.lua.load(source).set_name(format!("@{name}")).set_mode(ChunkMode::Text);
        let start = chunk.into_function().map_err(failed)?;
        script.call(&start, ())?;
        Ok(script)
    }

    fn prepare(name: &str, store: &Rc<RefCell<Store>>, access: &Access, limits: Limits) -> mlua::Result<Self> {
        let libraries = StdLib::COROUTINE | StdLib::TABLE | StdLib::STRING | StdLib::UTF8 | StdLib::BIT | StdLib::MATH;
        let lua = Lua::new_with(libraries, LuaOptions::default())?;
        lua.set_memory_limit(limits.memory)?;
        let clock = Rc::new(Cell::new(Clock { until: Instant::now(), steps: 0 }));
        let passed = clock.clone();
        lua.set_interrupt(move |_| {
            let now = passed.get();
            let now = Clock { steps: now.steps.saturating_add(1), ..now };
            passed.set(now);
            if now.is_late() {
                return Err(mlua::Error::runtime("took too long"));
            }
            Ok(VmState::Continue)
        });
        let script = Self {
            name: name.to_owned(),
            lua,
            handlers: Handlers::default(),
            watches: Watches::default(),
            commands: Commands::default(),
            chosen: Chosen::default(),
            turn: Turn::default(),
            clock,
            limits,
            delays: 0,
        };
        script.add_functions(store, access)?;
        // From here on the functions of the client cannot be replaced by the script.
        script.lua.sandbox(true)?;
        Ok(script)
    }

    fn command(&self) -> impl Fn(Command) -> mlua::Result<()> + Clone + 'static {
        let commands = self.commands.clone();
        move |command| {
            let mut commands = commands.borrow_mut();
            if commands.len() >= MOST_COMMANDS {
                return Err(mlua::Error::runtime("asked for too many things at once"));
            }
            commands.push(command);
            Ok(())
        }
    }

    fn add_functions(&self, store: &Rc<RefCell<Store>>, access: &Access) -> mlua::Result<()> {
        let lua = &self.lua;
        let globals = lua.globals();
        for name in ["loadstring", "require", "collectgarbage", "getfenv", "setfenv"] {
            globals.raw_remove(name)?;
        }
        let command = self.command();
        let log = command.clone();
        globals.set(
            "print",
            lua.create_function(move |_, values: mlua::Variadic<mlua::Value>| {
                let words = values.iter().map(mlua::Value::to_string).collect::<mlua::Result<Vec<_>>>()?;
                log(Command::Log(words.join(" ")))
            })?,
        )?;

        // The functions receive the table of a window, which a script could also make by itself.
        let known = access.clone();
        let id_of = move |window: &Table| {
            let id = window.get::<String>("id")?;
            known.window(&id).map_err(|_| mlua::Error::runtime("the window must be the one made by 'ui.window'"))?;
            Ok::<_, mlua::Error>(id)
        };
        let window = lua.create_table()?;
        let given = id_of.clone();
        let handlers = self.handlers.clone();
        window.set(
            "on",
            lua.create_function(move |_, (window, event, selector, run): (Table, String, String, Function)| {
                let mut handlers = handlers.borrow_mut();
                if handlers.len() >= MOST_HANDLERS {
                    return Err(mlua::Error::runtime("too many calls to 'on'"));
                }
                if !EVENTS.contains(&event.as_str()) {
                    let known = EVENTS.join(", ");
                    return Err(mlua::Error::runtime(format!("unknown event '{event}', use one of: {known}")));
                }
                handlers.push(Handler { window: given(&window)?, event, selector, run });
                Ok(())
            })?,
        )?;
        for (name, make) in
            [("open", Command::Open as fn(String) -> Command), ("close", Command::Close as fn(String) -> Command)]
        {
            let (command, given) = (command.clone(), id_of.clone());
            window.set(name, lua.create_function(move |_, window: Table| command(make(given(&window)?)))?)?;
        }
        window.set("__index", &window)?;
        // The methods must not be reached, or an addon could give them the table of another window.
        window.set("__metatable", false)?;
        let ui = lua.create_table()?;
        let known = access.clone();
        ui.set(
            "window",
            lua.create_function(move |lua, id: String| {
                known.window(&id)?;
                let table = lua.create_table()?;
                table.set("id", id)?;
                table.set_metatable(Some(window.clone()))?;
                Ok(table)
            })?,
        )?;
        menu::add_function(lua, &ui, &self.chosen, &command)?;
        globals.set("ui", ui)?;

        let state = lua.create_table()?;
        let (read, known) = (store.clone(), access.clone());
        state.set(
            "get",
            lua.create_function(move |lua, path: String| {
                let path = known.readable(&path)?;
                read.borrow().get(&path).map_or(Ok(mlua::Value::Nil), |value| to_script(lua, value))
            })?,
        )?;
        let (write, known) = (store.clone(), access.clone());
        state.set(
            "set",
            lua.create_function(move |_, (asked, value): (String, mlua::Value)| {
                let path = known.writable(&asked)?;
                let value = from_script(value)?;
                let mut store = write.borrow_mut();
                if let Some(own) = known.own() {
                    let weight = |path: &str| store.get(path).map_or(0, Value::weight);
                    if weight(&own).saturating_sub(weight(&path)) + value.weight() > MOST_OWN {
                        return Err(mlua::Error::runtime(format!("'{asked}' would have too much in it")));
                    }
                }
                if store.set(&path, value) {
                    Ok(())
                } else {
                    Err(mlua::Error::runtime(format!("'{asked}' does not exist")))
                }
            })?,
        )?;
        let (watches, known) = (self.watches.clone(), access.clone());
        state.set(
            "watch",
            lua.create_function(move |_, (path, run): (String, Function)| {
                let mut watches = watches.borrow_mut();
                if watches.len() >= MOST_HANDLERS {
                    return Err(mlua::Error::runtime("too many calls to 'watch'"));
                }
                watches.push((known.readable(&path)?, run));
                Ok(())
            })?,
        )?;
        globals.set("state", state)?;

        chat::add_functions(lua, &command, access, &self.turn)?;
        act::add_functions(lua, &command, access, &self.turn)?;
        // The account, the settings and the other addons are only for the windows of the client.
        if matches!(access, Access::Addon(_)) {
            return Ok(());
        }
        let client = lua.create_table()?;
        // They are given to `on` as they are, so what comes with the event is ignored.
        for (name, made) in [
            ("login", Command::Login),
            ("log_out", Command::LogOut),
            ("cancel", Command::Cancel),
            ("come_back", Command::ComeBack(true)),
            ("stay_out", Command::ComeBack(false)),
            ("open_addon_folder", Command::OpenAddonFolder),
        ] {
            let command = command.clone();
            client.set(name, lua.create_function(move |_, _: mlua::MultiValue| command(made.clone()))?)?;
        }
        for (name, make) in [
            ("set_language", Command::SetLanguage as fn(String) -> Command),
            ("play", Command::Play as fn(String) -> Command),
            ("act", Command::Act as fn(String) -> Command),
            ("open_link", Command::OpenLink as fn(String) -> Command),
            ("open_addon", Command::OpenAddon as fn(String) -> Command),
        ] {
            let command = command.clone();
            client.set(name, lua.create_function(move |_, given: String| command(make(given)))?)?;
        }
        let turn = command.clone();
        let turn = lua.create_function(move |_, (id, on): (String, bool)| turn(Command::TurnAddon(id, on)))?;
        client.set("turn_addon", turn)?;
        globals.set("client", client)
    }

    fn call(&mut self, function: &Function, arguments: impl mlua::IntoLuaMulti) -> Result<(), ScriptError> {
        self.clock.set(Clock { until: Instant::now() + self.limits.time, steps: 0 });
        let result = function.call::<()>(arguments);
        if self.clock.get().is_late() {
            self.delays += 1;
        }
        result.map_err(|error| {
            let stopped = if self.is_stopped() { "; the script was stopped" } else { "" };
            ScriptError { script: self.name.clone(), message: format!("{error}{stopped}") }
        })
    }

    pub fn is_stopped(&self) -> bool {
        self.delays >= MOST_DELAYS
    }

    /// Bytes in use by the script.
    pub fn memory(&self) -> usize {
        self.lua.used_memory()
    }

    /// Tells the script what happened, if it asked to know. One mistake does not stop the other functions.
    pub fn handle(&mut self, event: &Event, interface: &Interface) -> Vec<ScriptError> {
        let mut errors = Vec::new();
        let chosen: Vec<_> = self
            .handlers
            .borrow()
            .iter()
            .filter(|handler| *handler.window == *event.window && handler.event == event.name)
            .map(|handler| (handler.selector.clone(), handler.run.clone()))
            .collect();
        self.turn.set(PRESSES.contains(&event.name));
        for (selector, run) in chosen {
            if self.is_stopped() {
                break;
            }
            let result = match interface.find(event, &selector) {
                Ok(None) => continue,
                Ok(Some(node)) => self.event_table(interface, event, node).and_then(|table| self.call(&run, table)),
                Err(message) => Err(ScriptError { script: self.name.clone(), message }),
            };
            errors.extend(result.err());
        }
        self.turn.set(false);
        errors
    }

    /// Tells the script that what it watches changed. What it changes in answer is not told to it again.
    pub fn tell(&mut self, changes: &[String]) -> Vec<ScriptError> {
        let is_changed = |path: &String| changes.iter().any(|change| overlap(path, change));
        let watches = self.watches.borrow();
        let chosen: Vec<_> = watches.iter().filter(|(path, _)| is_changed(path)).map(|(_, run)| run.clone()).collect();
        drop(watches);
        let mut errors = Vec::new();
        for run in chosen {
            if !self.is_stopped() {
                errors.extend(self.call(&run, ()).err());
            }
        }
        errors
    }

    /// Tells the script which entry of its menu was chosen.
    pub fn choose(&mut self, id: &str) -> Result<(), ScriptError> {
        let run = self.chosen.borrow_mut().take().filter(|_| !self.is_stopped());
        self.turn.set(true);
        let result = run.map_or(Ok(()), |run| self.call(&run, id));
        self.turn.set(false);
        result
    }

    fn event_table(&self, interface: &Interface, event: &Event, node: usize) -> Result<Table, ScriptError> {
        let (item, id) = interface.details(node);
        let make = || {
            let table = self.lua.create_table()?;
            table.set("id", id)?;
            table.set("item", to_script(&self.lua, &item)?)?;
            table.set("word", Some(&*event.word).filter(|word| !word.is_empty()))?;
            table.set("shift", event.shift)?;
            Ok(table)
        };
        make().map_err(|error: mlua::Error| ScriptError { script: self.name.clone(), message: error.to_string() })
    }

    pub fn take_commands(&self) -> Vec<Command> {
        self.commands.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::access::{Grant, Permission};

    const SHORT: Limits = Limits { memory: 2 * 1024 * 1024, time: Duration::from_millis(20) };

    fn run(source: &str) -> Result<(Script, Rc<RefCell<Store>>), String> {
        let store = Rc::new(RefCell::new(Store::default()));
        store.borrow_mut().set("player.level", Value::Number(120.0));
        store.borrow_mut().set("options.sound", Value::Bool(true));
        start(source, &store, &Access::Client(&["options"]))
            .map(|script| (script, store))
            .map_err(|error| error.to_string())
    }

    fn start(source: &str, store: &Rc<RefCell<Store>>, access: &Access) -> Result<Script, ScriptError> {
        Script::start("test.luau", source, store, access, SHORT)
    }

    fn mistake(source: &str) -> String {
        run(source).err().unwrap_or_default()
    }

    #[test]
    fn reads_everything_and_changes_only_what_is_allowed() {
        let (script, store) = run("state.set('options.level', state.get('player.level') + 1) print('hi', 2)").unwrap();
        assert_eq!(store.borrow().get("options.level"), Some(&Value::Number(121.0)));
        assert_eq!(script.take_commands(), [Command::Log("hi 2".into())]);
        assert!(mistake("state.set('player.level', 999)").contains("can only be read"));
        assert!(mistake("state.set('playe', 1)").contains("can only be read"));
        assert!(mistake("state.get('secret.password')").contains("cannot be read"));
        assert!(mistake("state.get('secret')").contains("cannot be read"));
    }

    #[test]
    fn the_chat_is_asked_by_name() {
        let (script, _) = run("chat.say('hi') chat.open_channel(3) chat.close('c3') chat.ask_channels(nil)").unwrap();
        let asked = [
            ChatCommand::Say { text: "hi".into(), voice: String::new() },
            ChatCommand::OpenChannel(3),
            ChatCommand::Close("c3".into()),
            ChatCommand::AskChannels,
        ];
        assert_eq!(script.take_commands(), asked.map(Command::Chat));
        assert!(!mistake("chat.open_channel(70000)").is_empty() && !mistake("chat.say()").is_empty());
    }

    #[test]
    fn a_menu_tells_what_was_chosen_once() {
        let source = "ui.menu({ { id = 'copy', text = 'Copy' }, '-' }, function(id) print(id) end)";
        let (mut script, _) = run(source).unwrap();
        let entries = vec![menu::entry_of("copy", "Copy", "", None, false), menu::separator()];
        assert_eq!(script.take_commands(), [Command::Menu(entries)]);
        script.choose("copy").unwrap();
        script.choose("copy").unwrap();
        assert_eq!(script.take_commands(), [Command::Log("copy".into())]);
        assert!(mistake("ui.menu({}, print)").contains("from 1 to"));
        assert!(mistake("ui.menu({ { id = 'copy' } }, print)").contains("'id' and 'text'"));
        assert!(mistake("ui.menu({ { id = 'copy', text = 'Copy', tr = 'chat.copy' } }, print)").contains("or 'tr'"));
    }

    fn addon(permissions: &[Permission], source: &str) -> Result<(Script, Rc<RefCell<Store>>), String> {
        let store = Rc::new(RefCell::new(Store::default()));
        store.borrow_mut().set("player.level", Value::Number(120.0));
        store.borrow_mut().set("chat.shown", Value::Text("local".into()));
        store.borrow_mut().set("addons.other.text", Value::Text("hidden".into()));
        let grant = Grant { id: "mine".into(), windows: vec!["mine".into()], permissions: permissions.to_vec() };
        let script = start(source, &store, &Access::Addon(grant));
        script.map(|script| (script, store)).map_err(|error| error.to_string())
    }

    #[test]
    fn an_addon_only_reaches_what_is_its_own_and_what_was_allowed() {
        let (_, store) =
            addon(&[], "state.set('own.saved.count', 1) assert(state.get('own.saved').count == 1)").unwrap();
        assert_eq!(store.borrow().get("addons.mine.saved.count"), Some(&Value::Number(1.0)));
        let mistake = |permissions: &[Permission], source: &str| addon(permissions, source).err().unwrap_or_default();
        assert!(mistake(&[], "state.get('player.level')").contains("needs 'read.player'"));
        assert!(addon(&[Permission::ReadPlayer], "assert(state.get('player.level') == 120)").is_ok());
        assert!(mistake(&[Permission::ReadPlayer], "state.get('chat.shown')").contains("needs 'read.chat'"));
        for path in
            ["secret.password", "account.characters", "login.email", "addons.other.text", "addons", "", "options"]
        {
            let all = Permission::ALL;
            assert!(mistake(&all, &format!("state.get('{path}')")).contains("no addon can read it"), "{path}");
            assert!(mistake(&all, &format!("state.watch('{path}', print)")).contains("no addon can read it"), "{path}");
            assert!(mistake(&all, &format!("state.set('{path}', 1)")).contains("can only be read"), "{path}");
        }
        assert!(mistake(&Permission::ALL, "state.set('player.level', 1)").contains("can only be read"));
        assert!(mistake(&[], "ui.window('login')").contains("no window 'login'"));
        assert!(mistake(&[], "ui.window('mine').open({ id = 'login' })").contains("made by 'ui.window'"));
        assert!(addon(&[], "assert(client == nil and getmetatable(ui.window('mine')) == false)").is_ok());
        assert!(mistake(&[], "state.set('own.text', string.rep('x', 300000))").contains("too much"));
        let slowly = "for n = 1, 100 do state.set('own.t' .. n, string.rep('x', 10000)) end";
        assert!(mistake(&[], slowly).contains("too much"));
    }

    #[test]
    fn an_addon_acts_once_and_only_when_the_player_does() {
        let mistake = |permissions: &[Permission], source: &str| addon(permissions, source).err().unwrap_or_default();
        assert!(mistake(&[], "chat.say('hi')").contains("needs the permission 'act.chat'"));
        assert!(mistake(&[Permission::ActChat], "chat.say('hi')").contains("once for each"));
        let source = "ui.menu({ { id = 'a', text = 'A' } }, function() chat.say('hi') chat.say('again') end)
            state.watch('own.text', function() chat.say('by itself') end)";
        let (mut script, _) = addon(&[Permission::ActChat], source).unwrap();
        script.take_commands();
        assert!(script.choose("a").unwrap_err().to_string().contains("once for each"));
        assert_eq!(script.take_commands().len(), 1);
        assert_eq!(script.tell(&["addons.mine".into()]).len(), 1);
        assert_eq!((script.tell(&["addons.mine2".into()]).len(), script.take_commands().len()), (0, 0));
    }

    #[test]
    fn a_busy_computer_does_not_stop_a_script() {
        let clock = |ago, steps| Clock { until: Instant::now().checked_sub(ago).unwrap(), steps };
        assert!(!clock(Duration::from_millis(100), 50).is_late());
        assert!(clock(Duration::from_millis(100), LEAST_STEPS + 1).is_late());
        assert!(clock(GRACE * 2, 1).is_late());
    }

    #[test]
    fn a_script_that_never_ends_is_stopped() {
        assert!(mistake("while true do end").contains("took too long"));
        assert!(mistake("while true do pcall(function() while true do end end) end").contains("took too long"));
        let start = Instant::now();
        assert!(
            !mistake("string.find(string.rep('a', 60), string.rep('a?', 60) .. string.rep('a', 60) .. 'b')").is_empty()
        );
        assert!(start.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn a_script_cannot_take_all_the_memory() {
        assert!(
            mistake("local all = {} while true do all[#all + 1] = string.rep('x', 10000) .. #all end")
                .contains("memory")
        );
        assert!(mistake("string.rep('x', 1e9)").contains("memory"));
    }

    #[test]
    fn nothing_of_the_computer_is_within_reach() {
        for name in ["io", "os", "require", "loadstring", "dofile", "package", "debug", "getfenv"] {
            assert!(run(&format!("assert({name} == nil)")).is_ok(), "{name}");
        }
        assert!(mistake("string.format = nil").contains("readonly"));
        assert!(mistake("state.set('options.me', print)").contains("cannot be kept"));
        assert!(mistake("local t = {} t.t = t state.set('options.me', t)").contains("inside each other"));
        assert!(mistake("local = 1").contains("test.luau"));
    }

    /// The names in the first column of the tables that begin with this title.
    fn listed(page: &str, title: &str) -> std::collections::BTreeSet<String> {
        let path = format!("{}/../../docs/{page}", env!("CARGO_MANIFEST_DIR"));
        let text = std::fs::read_to_string(path).unwrap();
        let mut inside = false;
        let mut names = std::collections::BTreeSet::new();
        for line in text.lines() {
            let first = line.strip_prefix('|').and_then(|line| line.split('|').next());
            inside = first.is_some_and(|first| inside || first.trim() == title);
            let quoted = first.filter(|_| inside).and_then(|first| first.split('`').nth(1));
            names.extend(quoted.map(|name| name.split('(').next().unwrap_or(name).to_owned()));
        }
        names
    }

    #[test]
    fn everything_an_addon_can_call_or_ask_for_is_documented() {
        let source = "for _, area in { 'ui', 'state', 'chat', 'game' } do
            for name in _G[area] do print(area .. '.' .. name) end
        end";
        let (script, _) = addon(&[], source).unwrap();
        let mut functions: std::collections::BTreeSet<_> = script
            .take_commands()
            .into_iter()
            .filter_map(|command| if let Command::Log(name) = command { Some(name) } else { None })
            .collect();
        // Those of a window cannot be listed by a script.
        functions.extend(["window:on", "window:open", "window:close"].map(str::to_owned));
        assert_eq!(listed("scripts.md", "Function"), functions);
        let permissions = Permission::ALL.map(|permission| permission.name().to_owned());
        assert_eq!(listed("addons.md", "Permission"), permissions.into());
    }
}
