// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! From the login to the game, and back: which window is open and what is being waited for.

use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use kinetix_net::{Account, Answer, Character, CodeKind, Credentials, Ended, Login, SiteError, Target};
use kinetix_protocol::LoginRequest;
use kinetix_script::Command;
use kinetix_ui::Value;

use crate::addons::gallery::Shelf;
use crate::configuration::{Configuration, LINKS};
use crate::crash::CrashReport;
use crate::lobby::{self, Lobby};
use crate::session::Over;
use crate::settings::Kept;
use crate::stage::Stage;
use crate::update::NewVersion;

/// Far more than an account can have; the rest of a wrong answer is left out.
const MOST_CHARACTERS: usize = 200;
/// The page that shows a wheel from its code.
const PLANNER: &str = "wheel-planner";
/// How often a character whose connection fell tries to enter again, and how long it waits before each time, in seconds.
const MOST_RETURNS: u32 = 10;
const FIRST_RETURN: u64 = 5;
const LONGEST_RETURN: u64 = 60;
const DAY: i64 = 24 * 60 * 60;

enum Step {
    /// Nothing is being waited for: the player is in one of the windows.
    Outside,
    Asking(Login),
    /// The server did not answer yet, or its first picture is not ready.
    Entering,
    /// The world is full, and the character tries again at that moment.
    Waiting(Instant),
    Playing,
}

/// What the client has to do because of the account.
pub enum Request {
    Enter(Target, LoginRequest),
    /// The session that was starting is not wanted anymore.
    GiveUp,
}

pub struct Entrance {
    configuration: Option<Configuration>,
    kept: Kept,
    step: Step,
    /// Kept only while the site waits for a code.
    typed: Option<(CodeKind, Credentials)>,
    account: Option<Account>,
    /// Who entered last.
    character: String,
    /// How many times it tried to enter again after the connection fell. Nothing when it does not try.
    returns: Option<u32>,
    /// What is below the login.
    pub lobby: Lobby,
    crash: CrashReport,
    new_version: Option<NewVersion>,
    gallery: Shelf,
    /// The player is before the game again.
    comes_out: bool,
}

impl Entrance {
    /// Shows the login.
    pub fn open(configuration: anyhow::Result<Configuration>, folder: Option<PathBuf>, stage: &mut Stage) -> Self {
        let kept = Kept::open(folder);
        let email = kept.email();
        stage.change("login.remember", Value::Bool(email.is_some()));
        // A remembered email is not shown to who is looking at the screen.
        stage.change("login.show-email", Value::Bool(false));
        stage.change("login.email", Value::Text(email.unwrap_or_default()));
        for name in LINKS {
            let is_there = configuration.as_ref().is_ok_and(|configuration| configuration.link(name).is_some());
            stage.change(&format!("links.{name}"), Value::Bool(is_there));
        }
        // This one is not opened: what is copied from the wheel begins with it.
        let planner = configuration.as_ref().ok().and_then(|configuration| configuration.link(PLANNER));
        stage.change(&format!("links.addresses.{PLANNER}"), planner.unwrap_or_default().into());
        stage.change(&format!("links.{PLANNER}"), planner.is_some().into());
        stage.mark_outside(true);
        let mut new = Self {
            configuration: None,
            kept,
            step: Step::Outside,
            typed: None,
            account: None,
            character: String::new(),
            returns: None,
            lobby: Lobby::default(),
            crash: CrashReport::default(),
            new_version: None,
            gallery: Shelf::default(),
            comes_out: true,
        };
        new.forget(stage);
        match configuration {
            Ok(configuration) => new.configuration = Some(configuration),
            Err(error) => {
                eprintln!("{error:#}");
                sorry(stage, "no-configuration", "");
            }
        }
        let address = new.configuration.as_ref().and_then(|configuration| configuration.reports.as_deref());
        new.crash = CrashReport::open(&new.kept, address, stage);
        let gallery = new.configuration.as_ref().and_then(|configuration| configuration.gallery.clone());
        new.gallery = Shelf::open(gallery, &new.kept, stage);
        new
    }

    /// Leaves the account, back to the login.
    fn forget(&mut self, stage: &mut Stage) {
        self.account = None;
        self.typed = None;
        for (path, value) in [
            ("secret.password", Value::Text(String::new())),
            ("secret.code", Value::Text(String::new())),
            ("account.characters", Value::List(Vec::new())),
            ("characters.rows", Value::List(Vec::new())),
            ("characters.chosen", Value::Nil),
        ] {
            stage.change(path, value);
        }
        stage.close("characters");
        stage.open_window("login");
    }

    /// Looks at what the site tells to everyone, while there is no game.
    pub fn look_around(&mut self, stage: &mut Stage, wake: impl Fn() + Send + Clone + 'static) {
        self.crash.update(stage, wake.clone());
        let channel = self.configuration.as_ref().and_then(|configuration| configuration.update.as_ref());
        let new = self.new_version.get_or_insert_with(|| NewVersion::open(channel, &self.kept, wake.clone()));
        let is_read = ["crash-report", "notice", "code"].into_iter().any(|window| stage.interface.is_open(window));
        let is_free = matches!(self.step, Step::Outside) && self.account.is_none() && !is_read;
        new.update(is_free, stage, wake.clone());
        self.gallery.update(stage, wake.clone());
        if std::mem::take(&mut self.comes_out) {
            self.lobby.open(self.configuration.as_ref(), stage, wake);
        }
        self.lobby.update(Instant::now(), stage);
    }

    /// The client ends, so that a new version takes its place.
    pub fn is_leaving(&self) -> bool {
        self.new_version.as_ref().is_some_and(NewVersion::is_installing)
    }

    pub fn character(&self) -> &str {
        &self.character
    }

    pub fn is_entering(&self) -> bool {
        matches!(self.step, Step::Entering)
    }

    /// When to look again even if nothing happens.
    pub fn wake_at(&self) -> Option<Instant> {
        let step = match self.step {
            // Its notice counts the seconds.
            Step::Waiting(at) => Some(at.min(Instant::now() + Duration::from_millis(250))),
            _ => None,
        };
        let new = self.new_version.as_ref().and_then(NewVersion::wake_at);
        step.into_iter().chain(new).chain(self.lobby.wake_at()).min()
    }

    /// Does what a window asked for.
    pub fn obey(&mut self, command: Command, stage: &mut Stage, wake: impl Fn() + Send + 'static) -> Option<Request> {
        match (command, &self.step) {
            (Command::OpenLink(name), _) => {
                if let Some(page) = self.configuration.as_ref().and_then(|configuration| configuration.link(&name))
                    && let Err(error) = open::that_detached(page)
                {
                    eprintln!("the browser did not open: {error}");
                }
            }
            (Command::Login, Step::Outside) if self.account.is_none() => self.ask(stage, wake),
            (Command::LogOut, Step::Outside) if self.account.is_some() => self.forget(stage),
            (Command::Play(name), Step::Outside) => {
                (self.character, self.returns) = (name, None);
                return self.enter(stage);
            }
            (Command::Cancel, _) => return self.cancel(stage),
            _ => {}
        }
        None
    }

    fn cancel(&mut self, stage: &mut Stage) -> Option<Request> {
        if matches!(self.step, Step::Playing) {
            // Only what a window of the game told.
            stage.close("notice");
            return None;
        }
        self.returns = None;
        // What was being waited for ends here, because it is dropped.
        let was = std::mem::replace(&mut self.step, Step::Outside);
        if stage.interface.is_open("notice") {
            stage.close("notice");
        } else if stage.interface.is_open("code") {
            stage.close("code");
        }
        if !stage.interface.is_open("code") {
            self.typed = None;
        }
        matches!(was, Step::Entering).then_some(Request::GiveUp)
    }

    fn ask(&mut self, stage: &mut Stage, wake: impl Fn() + Send + 'static) {
        let Some(server) = &self.configuration else {
            return sorry(stage, "no-configuration", "");
        };
        let credentials = if let Some((kind, typed)) = &self.typed {
            let code = stage.text("secret.code").trim().to_owned();
            if code.is_empty() {
                return;
            }
            Credentials { code: Some((*kind, code)), ..typed.clone() }
        } else {
            let (email, password) = (stage.text("login.email").trim().to_owned(), stage.text("secret.password"));
            if email.is_empty() || password.is_empty() {
                return;
            }
            let remember = stage.is_true("login.remember");
            if let Err(error) = self.kept.keep_email(remember.then_some(&email)) {
                eprintln!("the email was not remembered: {error}");
            }
            Credentials { email, password, code: None }
        };
        stage.change("secret.password", Value::Text(String::new()));
        stage.change("secret.code", Value::Text(String::new()));
        match Login::start(server.login.clone(), credentials.clone(), wake) {
            Ok(login) => {
                self.step = Step::Asking(login);
                let kind = self.typed.as_ref().map_or(CodeKind::App, |(kind, _)| *kind);
                self.typed = Some((kind, credentials));
                notice(stage, "connecting", "asking", "", true);
            }
            Err(error) => {
                self.typed = None;
                sorry(stage, "unreachable", &error.to_string());
            }
        }
    }

    /// Looks at what is being waited for.
    pub fn update(&mut self, stage: &mut Stage) -> Option<Request> {
        match &self.step {
            Step::Asking(login) => {
                let answer = login.next()?;
                self.step = Step::Outside;
                stage.close("notice");
                self.answered(answer, stage);
                None
            }
            Step::Waiting(at) => {
                let left = at.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    self.step = Step::Outside;
                    return self.enter(stage);
                }
                stage.change("notice.seconds", Value::Number(left.as_secs_f64().ceil()));
                None
            }
            _ => None,
        }
    }

    fn answered(&mut self, answer: Result<Answer, SiteError>, stage: &mut Stage) {
        let had_code = self.typed.as_ref().is_some_and(|(_, typed)| typed.code.is_some());
        match answer {
            Ok(Answer::Entered(account)) => {
                self.typed = None;
                println!("logged in, {} characters", account.characters.len());
                show(&account, stage);
                self.account = Some(account);
                stage.close("code");
                stage.close("login");
                stage.open_window("characters");
                return;
            }
            Ok(Answer::NeedsCode { kind, text }) => {
                if let Some((known, _)) = &mut self.typed {
                    *known = kind;
                }
                let name = match kind {
                    CodeKind::App => "app",
                    CodeKind::Email => "email",
                    CodeKind::Device => "device",
                };
                stage.change("code.kind", Value::Text(name.into()));
                // The first time, the window already says what is needed.
                stage.change("code.reason", Value::Text(if had_code { text } else { String::new() }));
                stage.open_window("code");
                return;
            }
            Ok(Answer::Refused(text)) => {
                println!("the site refused the login");
                sorry(stage, "", &text);
            }
            Err(error) => {
                eprintln!("login: {error}");
                let about = match error {
                    SiteError::BadAddress => "bad-address",
                    SiteError::Unprotected => "unprotected",
                    SiteError::Unreachable(_) => "unreachable",
                    SiteError::Status(_) => "status",
                    SiteError::BadAnswer => "bad-answer",
                };
                sorry(stage, about, "");
            }
        }
        // The window of the code stays, to try again; the password of a login that failed does not.
        if !stage.interface.is_open("code") {
            self.typed = None;
        }
    }

    fn enter(&mut self, stage: &mut Stage) -> Option<Request> {
        let (server, account) = (self.configuration.as_ref()?, self.account.as_ref()?);
        let character = account.characters.iter().find(|one| one.name == self.character)?;
        let world = account.worlds.iter().find(|world| world.id == character.world && !world.host.is_empty());
        let Some(world) = world else {
            sorry(stage, "no-world", "");
            return None;
        };
        let host = if world.host.contains(':') { format!("[{}]", world.host) } else { world.host.clone() };
        let address = format!("{host}:{}", world.port);
        let target = Target { address, world: world.name.clone(), key: server.key.clone() };
        // ASSUMED(15.40): our server does not look at which files the client has.
        let session = account.session.clone();
        let request = LoginRequest { session, character: character.name.clone(), assets: String::new() };
        self.step = Step::Entering;
        notice(stage, "connecting", "entering", "", true);
        Some(Request::Enter(target, request))
    }

    /// The game is on the screen.
    pub fn entered(&mut self, stage: &mut Stage) {
        self.step = Step::Playing;
        stage.close("notice");
        stage.close("characters");
        self.lobby.close(stage);
        stage.mark_outside(false);
    }

    /// The game could not even begin.
    pub fn failed(&mut self, stage: &mut Stage, about: &str) {
        self.step = Step::Outside;
        sorry(stage, about, "");
    }

    /// The one who was playing enters again, at the next look.
    pub fn come_back(&mut self) {
        if matches!(self.step, Step::Outside) {
            self.step = Step::Waiting(Instant::now());
        }
    }

    /// Whether it is back after the connection fell, and so what was on can go on. Only once.
    pub fn take_return(&mut self) -> bool {
        self.returns.take().is_some()
    }

    /// The character that was playing tries to enter again, if it still can.
    fn try_again(&mut self, stage: &mut Stage) -> bool {
        let Some(tries) = self.returns.filter(|tries| *tries < MOST_RETURNS) else { return false };
        self.returns = Some(tries + 1);
        let seconds = (FIRST_RETURN << tries.min(8)).min(LONGEST_RETURN);
        println!("the character tries to enter again in {seconds} s");
        self.step = Step::Waiting(Instant::now() + Duration::from_secs(seconds));
        stage.change("notice.seconds", Value::Number(seconds as f64));
        notice(stage, "connecting", "returning", "", true);
        true
    }

    /// The session ended. `asked` when the player wanted to leave, and `returns` when the character has to enter again
    /// if the connection fell.
    pub fn over(&mut self, stage: &mut Stage, why: &Over, asked: bool, returns: bool) {
        if returns && matches!(self.step, Step::Playing) {
            self.returns = Some(0);
        }
        // Something on the way may close what did not even begin.
        let is_early = matches!(self.step, Step::Entering) && matches!(why, Over::Link(Ended::Closed));
        self.step = Step::Outside;
        // When it ends before it began, what is around the login is still there.
        self.comes_out = !stage.interface.is_open(lobby::WINDOW);
        stage.mark_outside(true);
        stage.close("notice");
        stage.open_window("characters");
        if asked {
            self.returns = None;
            return;
        }
        // Who was sent away by the server does not come back by itself.
        let fell = matches!(why, Over::Link(Ended::Silent | Ended::Network(_) | Ended::NoAddress));
        if (fell || is_early) && self.try_again(stage) {
            return;
        }
        if !matches!(why, Over::Link(Ended::Wait { .. })) {
            self.returns = None;
        }
        match why {
            Over::Link(Ended::Wait { text, seconds }) => {
                self.step = Step::Waiting(Instant::now() + Duration::from_secs((*seconds).max(1).into()));
                stage.change("notice.seconds", Value::Number((*seconds).max(1).into()));
                notice(stage, "connecting", "full", text, true);
            }
            Over::Link(Ended::Refused(text)) => sorry(stage, "", text),
            Over::Link(Ended::NoAddress) => sorry(stage, "not-found", ""),
            Over::Link(Ended::Closed) => sorry(stage, "closed", ""),
            Over::Link(Ended::Silent | Ended::Network(_)) => sorry(stage, "silent", ""),
            Over::Link(_) | Over::Unread(_) => sorry(stage, "broken", ""),
        }
    }
}

fn sorry(stage: &mut Stage, about: &str, text: &str) {
    notice(stage, "sorry", about, text, false);
}

/// Tells the player that something went well.
pub fn tell(stage: &mut Stage, about: &str) {
    notice(stage, "done", about, "", false);
}

/// Tells the player why something of a window could not be seen.
pub fn fail(stage: &mut Stage, about: &str) {
    notice(stage, "error", about, "", false);
}

/// The same, with the text itself.
pub fn fail_with(stage: &mut Stage, text: &str) {
    notice(stage, "error", "", text, false);
}

/// Always over the other windows, so it is opened again when it was already there.
fn notice(stage: &mut Stage, title: &str, about: &str, text: &str, waiting: bool) {
    stage.close("notice");
    stage.change("notice.title", Value::Text(title.into()));
    stage.change("notice.about", Value::Text(about.into()));
    stage.change("notice.text", Value::Text(text.trim().into()));
    stage.change("notice.waiting", Value::Bool(waiting));
    stage.open_window("notice");
}

/// Gives the account to the windows, without its session.
fn show(account: &Account, stage: &mut Stage) {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |now| now.as_secs() as i64);
    let (kind, days) = premium(account, now);
    stage.change("account.kind", Value::Text(kind.into()));
    stage.change("account.days", Value::Number(days as f64));
    let characters = account.characters.iter().take(MOST_CHARACTERS);
    stage.change("account.characters", Value::List(characters.map(|one| describe(one, account)).collect()));
    stage.change("characters.sort", Value::Text("name".into()));
    stage.change("characters.descending", Value::Bool(false));
    let main = account.characters.iter().find(|one| one.is_main && !one.is_hidden);
    stage.change("characters.chosen", main.map_or(Value::Nil, |one| Value::Text(one.name.clone())));
}

fn premium(account: &Account, now: i64) -> (&'static str, i64) {
    match account.premium_until.saturating_sub(now) {
        left if account.is_premium && left > 0 => ("premium", left / DAY + i64::from(left % DAY > 0)),
        _ if account.is_premium => ("endless", 0),
        _ => ("free", 0),
    }
}

fn describe(one: &Character, account: &Account) -> Value {
    let world = account.worlds.iter().find(|world| world.id == one.world);
    let rules = match world.map(|world| world.rules) {
        Some(0) => "open",
        Some(1) => "optional",
        Some(2) => "hardcore",
        Some(3) => "retro-open",
        Some(4) => "retro-hardcore",
        _ => "unknown",
    };
    let text = |text: &str| Value::Text(text.to_owned());
    let fields = [
        ("name", text(&one.name)),
        ("level", Value::Number(one.level.into())),
        ("vocation", text(&one.vocation)),
        ("world", text(world.map_or("", |world| &world.name))),
        ("rules", text(rules)),
        ("reward", text(if one.reward == 0 { "taken" } else { "ready" })),
        ("main", Value::Bool(one.is_main)),
        ("hidden", Value::Bool(one.is_hidden)),
    ];
    Value::Map(fields.into_iter().map(|(name, value)| (name.to_owned(), value)).collect())
}

#[cfg(test)]
mod tests;
