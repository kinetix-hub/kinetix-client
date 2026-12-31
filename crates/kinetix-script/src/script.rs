// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use kinetix_ui::{EVENTS, Event, Interface, Store, Value};
use mlua::chunk::ChunkMode;
use mlua::{Function, Lua, LuaOptions, StdLib, Table, VmState};

use crate::chat::{self, ChatCommand};
use crate::convert::{from_script, to_script};
use crate::menu::{self, Chosen};

/// A script that takes too long this many times is stopped for good.
const MOST_DELAYS: u32 = 3;
const MOST_HANDLERS: usize = 256;
/// Commands are taken after each event; more than this in one event is a mistake.
const MOST_COMMANDS: usize = 64;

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
    /// Opens a page of the site, by its name, in the browser.
    OpenPage(String),
    Chat(ChatCommand),
    /// Opens a menu where the pointer is, with these entries.
    Menu(Vec<Value>),
}

/// What the player typed and no script can read, such as the password.
const SECRET: &str = "secret";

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
type Commands = Rc<RefCell<Vec<Command>>>;

/// One script, with its own memory.
pub struct Script {
    name: String,
    lua: Lua,
    handlers: Handlers,
    commands: Commands,
    chosen: Chosen,
    deadline: Rc<Cell<Instant>>,
    limits: Limits,
    delays: u32,
}

impl Script {
    /// Runs the file once, which is when it says what it wants to hear about. `writable` are the parts of the data it
    /// can change; what comes from the server is never one of them.
    pub fn start(
        name: &str,
        source: &str,
        store: &Rc<RefCell<Store>>,
        writable: &'static [&'static str],
        limits: Limits,
    ) -> Result<Self, ScriptError> {
        let failed = |error: mlua::Error| ScriptError { script: name.to_owned(), message: error.to_string() };
        let mut script = Self::prepare(name, store, writable, limits).map_err(failed)?;
        let chunk = script.lua.load(source).set_name(format!("@{name}")).set_mode(ChunkMode::Text);
        let start = chunk.into_function().map_err(failed)?;
        script.call(&start, ())?;
        Ok(script)
    }

    fn prepare(
        name: &str,
        store: &Rc<RefCell<Store>>,
        writable: &'static [&'static str],
        limits: Limits,
    ) -> mlua::Result<Self> {
        let libraries = StdLib::COROUTINE | StdLib::TABLE | StdLib::STRING | StdLib::UTF8 | StdLib::BIT | StdLib::MATH;
        let lua = Lua::new_with(libraries, LuaOptions::default())?;
        lua.set_memory_limit(limits.memory)?;
        let deadline = Rc::new(Cell::new(Instant::now()));
        let until = deadline.clone();
        lua.set_interrupt(move |_| {
            if Instant::now() > until.get() {
                return Err(mlua::Error::runtime("took too long"));
            }
            Ok(VmState::Continue)
        });
        let script = Self {
            name: name.to_owned(),
            lua,
            handlers: Handlers::default(),
            commands: Commands::default(),
            chosen: Chosen::default(),
            deadline,
            limits,
            delays: 0,
        };
        script.add_functions(store, writable)?;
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

    fn add_functions(&self, store: &Rc<RefCell<Store>>, writable: &'static [&'static str]) -> mlua::Result<()> {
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

        let window = lua.create_table()?;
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
                handlers.push(Handler { window: window.get("id")?, event, selector, run });
                Ok(())
            })?,
        )?;
        for (name, make) in
            [("open", Command::Open as fn(String) -> Command), ("close", Command::Close as fn(String) -> Command)]
        {
            let command = command.clone();
            window.set(name, lua.create_function(move |_, window: Table| command(make(window.get("id")?)))?)?;
        }
        window.set("__index", &window)?;
        let ui = lua.create_table()?;
        ui.set(
            "window",
            lua.create_function(move |lua, id: String| {
                let table = lua.create_table()?;
                table.set("id", id)?;
                table.set_metatable(Some(window.clone()))?;
                Ok(table)
            })?,
        )?;
        menu::add_function(lua, &ui, &self.chosen, &command)?;
        globals.set("ui", ui)?;

        let state = lua.create_table()?;
        let read = store.clone();
        state.set(
            "get",
            lua.create_function(move |lua, path: String| {
                if path.split('.').next() == Some(SECRET) {
                    return Err(mlua::Error::runtime(format!("'{path}' cannot be read")));
                }
                read.borrow().get(&path).map_or(Ok(mlua::Value::Nil), |value| to_script(lua, value))
            })?,
        )?;
        let write = store.clone();
        state.set(
            "set",
            lua.create_function(move |_, (path, value): (String, mlua::Value)| {
                let area = path.split('.').next().unwrap_or_default();
                if !writable.contains(&area) {
                    return Err(mlua::Error::runtime(format!("'{path}' can only be read")));
                }
                if write.borrow_mut().set(&path, from_script(value)?) {
                    Ok(())
                } else {
                    Err(mlua::Error::runtime(format!("'{path}' does not exist")))
                }
            })?,
        )?;
        globals.set("state", state)?;

        let client = lua.create_table()?;
        // They are given to `on` as they are, so what comes with the event is ignored.
        for (name, made) in [("login", Command::Login), ("log_out", Command::LogOut), ("cancel", Command::Cancel)] {
            let command = command.clone();
            client.set(name, lua.create_function(move |_, _: mlua::MultiValue| command(made.clone()))?)?;
        }
        for (name, make) in [
            ("set_language", Command::SetLanguage as fn(String) -> Command),
            ("play", Command::Play as fn(String) -> Command),
            ("open_page", Command::OpenPage as fn(String) -> Command),
        ] {
            let command = command.clone();
            client.set(name, lua.create_function(move |_, given: String| command(make(given)))?)?;
        }
        globals.set("client", client)?;
        chat::add_functions(lua, &command)
    }

    fn call(&mut self, function: &Function, arguments: impl mlua::IntoLuaMulti) -> Result<(), ScriptError> {
        let until = Instant::now() + self.limits.time;
        self.deadline.set(until);
        let result = function.call::<()>(arguments);
        if Instant::now() > until {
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
        for (selector, run) in chosen {
            if self.is_stopped() {
                break;
            }
            let result = match interface.find(event, &selector) {
                Ok(None) => continue,
                Ok(Some(node)) => self.event_table(interface, node).and_then(|table| self.call(&run, table)),
                Err(message) => Err(ScriptError { script: self.name.clone(), message }),
            };
            errors.extend(result.err());
        }
        errors
    }

    /// Tells the script which entry of its menu was chosen.
    pub fn choose(&mut self, id: &str) -> Result<(), ScriptError> {
        let run = self.chosen.borrow_mut().take().filter(|_| !self.is_stopped());
        run.map_or(Ok(()), |run| self.call(&run, id))
    }

    fn event_table(&self, interface: &Interface, node: usize) -> Result<Table, ScriptError> {
        let (item, id) = interface.details(node);
        let make = || {
            let table = self.lua.create_table()?;
            table.set("id", id)?;
            table.set("item", to_script(&self.lua, &item)?)?;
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

    const SHORT: Limits = Limits { memory: 2 * 1024 * 1024, time: Duration::from_millis(20) };

    fn run(source: &str) -> Result<(Script, Rc<RefCell<Store>>), String> {
        let store = Rc::new(RefCell::new(Store::default()));
        store.borrow_mut().set("player.level", Value::Number(120.0));
        store.borrow_mut().set("options.sound", Value::Bool(true));
        Script::start("test.luau", source, &store, &["options"], SHORT)
            .map(|script| (script, store))
            .map_err(|error| error.to_string())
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
}
