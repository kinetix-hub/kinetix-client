// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The thread of the sounds, and how the rest of the client talks to it.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use kinetix_assets::Sounds;

use crate::chance::Chance;
use crate::device::{self, Device};
use crate::nearby::Nearby;
use crate::player::{Heard, Inbox, Player};
use crate::settings::Settings;
use crate::sooner;

/// Between two attempts to open a device that does not open.
const RETRY: u64 = 5000;

/// What the options need to know of the sounds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct State {
    /// The names of what the sounds can go to.
    pub devices: Vec<String>,
    /// Why nothing is heard, when it should be.
    pub problem: Option<String>,
}

#[derive(Default)]
struct Desk {
    inbox: Inbox,
    /// Another device was chosen. `None` inside is the one of the system.
    device: Option<Option<String>>,
    looks_for_devices: bool,
    is_lost: bool,
    ends: bool,
    has_news: bool,
    state: State,
}

#[derive(Default)]
struct Shared {
    desk: Mutex<Desk>,
    bell: Condvar,
}

impl Shared {
    fn desk(&self) -> MutexGuard<'_, Desk> {
        self.desk.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn tell(&self, change: impl FnOnce(&mut Desk)) {
        let mut desk = self.desk();
        change(&mut desk);
        desk.has_news = true;
        drop(desk);
        self.bell.notify_one();
    }
}

/// Closing it ends the sounds.
pub struct Audio {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Audio {
    /// `changed` is called from the thread of the sounds when the state is another. With `tells`, each sound is written.
    pub fn start(sounds: Arc<Sounds>, tells: bool, changed: impl Fn() + Send + 'static) -> std::io::Result<Self> {
        let shared = Arc::new(Shared::default());
        let own = shared.clone();
        let thread = std::thread::Builder::new().name("sounds".into()).spawn(move || {
            Worker { shared: own, sounds, tells, device: None, wanted: None, retry_at: 0 }.run(&changed);
        })?;
        Ok(Self { shared, thread: Some(thread) })
    }

    pub fn follow(&self, settings: Settings) {
        self.shared.tell(|desk| desk.inbox.settings = Some(settings));
    }

    /// `None` is the one of the system.
    pub fn choose_device(&self, name: Option<String>) {
        self.shared.tell(|desk| desk.device = Some(name));
    }

    /// The names of the devices are read again, because one may have come or gone.
    pub fn look_for_devices(&self) {
        self.shared.tell(|desk| desk.looks_for_devices = true);
    }

    /// Zero for a place without any.
    pub fn set_ambience(&self, id: u32) {
        self.shared.tell(|desk| desk.inbox.ambience = Some(id));
    }

    /// Zero for none.
    pub fn set_music(&self, id: u32) {
        self.shared.tell(|desk| desk.inbox.music = Some(id));
    }

    pub fn set_nearby(&self, around: Vec<Nearby>) {
        self.shared.tell(|desk| desk.inbox.nearby = Some(around));
    }

    /// All of them happened at the same time.
    pub fn play(&self, heard: impl IntoIterator<Item = Heard>) {
        self.shared.tell(|desk| heard.into_iter().for_each(|one| desk.inbox.hear(one)));
    }

    pub fn state(&self) -> State {
        self.shared.desk().state.clone()
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        self.shared.tell(|desk| desk.ends = true);
        if let Some(thread) = self.thread.take() {
            // It only fails when that thread already failed.
            let _ = thread.join();
        }
    }
}

struct Worker {
    shared: Arc<Shared>,
    sounds: Arc<Sounds>,
    tells: bool,
    device: Option<Device>,
    /// The name of the one that was chosen.
    wanted: Option<String>,
    /// Not before this moment, when the last attempt failed.
    retry_at: u64,
}

impl Worker {
    fn run(mut self, changed: &impl Fn()) {
        let start = Instant::now();
        let mut player = Player::new(self.sounds.clone(), Chance::new());
        self.set_state(|state| state.devices = device::names(), changed);
        let mut due = None;
        loop {
            let now = || start.elapsed().as_millis() as u64;
            let Some((inbox, looks)) = self.wait(due.map(|due: u64| due.saturating_sub(now())), &mut player) else {
                return;
            };
            player.receive(inbox);
            if looks {
                self.set_state(|state| state.devices = device::names(), changed);
            }
            if !player.is_on() && self.device.take().is_some() {
                player.forget();
            }
            let moment = now();
            if player.is_on() && self.device.is_none() && moment >= self.retry_at {
                self.open(moment, changed);
            }
            due = match &mut self.device {
                Some(device) => sooner(player.update(moment, device), device.tend(moment)),
                None => {
                    player.forget();
                    player.is_on().then_some(self.retry_at)
                }
            };
        }
    }

    /// Waits for news, or for so many milliseconds. `None` when it is time to end.
    fn wait(&mut self, time: Option<u64>, player: &mut Player) -> Option<(Inbox, bool)> {
        let mut desk = self.shared.desk();
        if !desk.has_news {
            desk = match time {
                Some(time) => {
                    let waited = self.shared.bell.wait_timeout(desk, Duration::from_millis(time));
                    waited.unwrap_or_else(PoisonError::into_inner).0
                }
                None => self.shared.bell.wait(desk).unwrap_or_else(PoisonError::into_inner),
            };
        }
        if desk.ends {
            return None;
        }
        desk.has_news = false;
        let chosen = desk.device.take().filter(|chosen| *chosen != self.wanted);
        let is_lost = std::mem::take(&mut desk.is_lost);
        let (inbox, looks) = (std::mem::take(&mut desk.inbox), std::mem::take(&mut desk.looks_for_devices));
        drop(desk);
        if is_lost || chosen.is_some() {
            self.device = None;
            player.forget();
            self.retry_at = 0;
        }
        self.wanted = chosen.unwrap_or(self.wanted.take());
        Some((inbox, looks || is_lost))
    }

    fn open(&mut self, now: u64, changed: &impl Fn()) {
        let shared = self.shared.clone();
        let lost = move || shared.tell(|desk| desk.is_lost = true);
        let problem = match Device::open(self.sounds.clone(), self.wanted.as_deref(), self.tells, lost) {
            Ok(device) => {
                self.device = Some(device);
                None
            }
            Err(problem) => {
                self.retry_at = now + RETRY;
                Some(problem)
            }
        };
        self.set_state(|state| state.problem = problem, changed);
    }

    fn set_state(&self, change: impl FnOnce(&mut State), changed: &impl Fn()) {
        let mut state = self.shared.desk().state.clone();
        change(&mut state);
        let mut desk = self.shared.desk();
        if desk.state != state {
            desk.state = state;
            drop(desk);
            changed();
        }
    }
}
