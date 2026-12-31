// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::io::{self, Write as _};
use std::net::{TcpStream, ToSocketAddrs as _};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TrySendError, sync_channel};
use std::thread;
use std::time::Duration;

use kinetix_protocol::{
    BodyError, Challenge, Greeting, Key, LoginError, LoginRequest, PING, PING_BACK, Receiving, Reply, Sending,
    ServerKey, open_first, seal_login,
};
use thiserror::Error;

use crate::stream::{Incoming, LOOK};

/// Messages waiting for the game. When it is full the network waits, and then the server does.
const MOST_WAITING: usize = 512;
/// Orders waiting to go out. Nobody gives so many before the first ones leave.
const MOST_ORDERS: usize = 256;
const CONNECTING: Duration = Duration::from_secs(10);
const SENDING: Duration = Duration::from_secs(15);

/// Where to connect.
#[derive(Debug, Clone)]
pub struct Target {
    /// As in "127.0.0.1:7172".
    pub address: String,
    /// The name of the world, which the server checks.
    pub world: String,
    pub key: ServerKey,
}

#[derive(Debug)]
pub enum Event {
    Entered(Greeting),
    /// One or more messages of the game together. The greeting is the first.
    Messages(Vec<u8>),
    /// Always the last one.
    Ended(Ended),
}

/// Why a connection ended.
#[derive(Debug, Error)]
pub enum Ended {
    #[error("the address of the server was not found")]
    NoAddress,
    #[error("the server closed the connection")]
    Closed,
    #[error("the server stopped answering")]
    Silent,
    #[error("the client left")]
    Stopped,
    #[error("the server refused: {0}")]
    Refused(String),
    #[error("the world is full: {text}")]
    Wait { text: String, seconds: u8 },
    #[error("too many orders at once")]
    Flooded,
    #[error("no random numbers in this system")]
    NoRandom,
    #[error(transparent)]
    Network(#[from] io::Error),
    #[error(transparent)]
    Message(#[from] BodyError),
    #[error(transparent)]
    Login(#[from] LoginError),
}

/// One session with a server. Dropping it closes the connection.
#[derive(Debug)]
pub struct Link {
    events: Receiver<Event>,
    orders: SyncSender<Vec<u8>>,
    stop: Arc<AtomicBool>,
}

impl Link {
    /// Returns at once. What happens comes as events, also when it does not connect.
    /// `wake` is called after each one, from another thread, for who does not wait here.
    pub fn open(target: Target, request: LoginRequest, wake: impl Fn() + Send + Sync + 'static) -> io::Result<Self> {
        let (events_in, events) = sync_channel(MOST_WAITING);
        let (orders, orders_out) = sync_channel(MOST_ORDERS);
        let stop = Arc::new(AtomicBool::new(false));
        let line = Line { events: events_in, orders: orders.clone(), stop: stop.clone(), wake: Box::new(wake) };
        thread::Builder::new().name("network".into()).spawn(move || {
            let ended = line.run(&target, &request, orders_out).unwrap_or_else(|ended| ended);
            line.tell(Event::Ended(ended));
        })?;
        Ok(Self { events, orders, stop })
    }

    /// What has already come, without waiting.
    pub fn next(&self) -> Option<Event> {
        self.events.try_recv().ok()
    }

    /// Waits for the next event for some time.
    pub fn wait(&self, time: Duration) -> Option<Event> {
        self.events.recv_timeout(time).ok()
    }

    /// Never waits. False when the connection is over or cannot take more.
    pub fn send(&self, message: Vec<u8>) -> bool {
        self.orders.try_send(message).is_ok()
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// The side of the connection that lives in the threads.
struct Line {
    events: SyncSender<Event>,
    orders: SyncSender<Vec<u8>>,
    stop: Arc<AtomicBool>,
    wake: Box<dyn Fn() + Send + Sync>,
}

impl Line {
    /// Always returns why it ended; `Err` only lets the code use `?`.
    fn run(&self, target: &Target, request: &LoginRequest, orders: Receiver<Vec<u8>>) -> Result<Ended, Ended> {
        let stream = connect(&target.address)?;
        let mut incoming = Incoming { stream: &stream, stop: &self.stop, body: Vec::new() };
        // The world goes first, alone in a line, for who has several behind one address.
        (&stream).write_all(format!("{}\n", target.world).as_bytes())?;
        let challenge = Challenge::read(open_first(incoming.next()?)?)?;
        let mut random = [0; 16];
        getrandom::fill(&mut random).map_err(|_| Ended::NoRandom)?;
        let key = Key::new(random);
        (&stream).write_all(&seal_login(&request.write(challenge, &target.key, &key)?)?)?;

        let mut receiving = Receiving::new(key.clone());
        let answer = receiving.open(incoming.next()?)?;
        match Reply::read(answer)? {
            Reply::Entered(greeting) => {
                self.tell(Event::Entered(greeting));
                self.tell(Event::Messages(answer.to_vec()));
            }
            Reply::Refused(text) => return Ok(Ended::Refused(text)),
            Reply::Wait { text, seconds } => return Ok(Ended::Wait { text, seconds }),
        }
        let stop = &self.stop;
        thread::scope(|threads| {
            let name = thread::Builder::new().name("network, sending".into());
            let writer = name.spawn_scoped(threads, || send_all(&stream, Sending::new(key), orders, stop))?;
            let ended = self.receive_all(&mut incoming, &mut receiving);
            // Wakes the other thread, and frees one that waits to send.
            stop.store(true, Ordering::Relaxed);
            let _ = stream.shutdown(std::net::Shutdown::Both);
            let sent = writer.join().unwrap_or(Ok(()));
            // When sending is what failed, receiving only noticed it later.
            match (ended, sent) {
                (Ended::Stopped, Err(error)) => Err(error),
                (ended, _) => Ok(ended),
            }
        })
    }

    fn receive_all(&self, incoming: &mut Incoming, receiving: &mut Receiving) -> Ended {
        loop {
            let message = match incoming.next().and_then(|body| Ok(receiving.open(body)?)) {
                Ok(message) => message,
                Err(ended) => return ended,
            };
            // Answered here, so the server knows that the client lives even while the game is busy.
            if message == [PING] {
                match self.orders.try_send(vec![PING_BACK]) {
                    Ok(()) => continue,
                    Err(TrySendError::Full(_)) => return Ended::Flooded,
                    Err(TrySendError::Disconnected(_)) => return Ended::Stopped,
                }
            }
            if !self.tell(Event::Messages(message.to_vec())) {
                return Ended::Stopped;
            }
        }
    }

    /// Waits for room. False when nobody listens anymore.
    fn tell(&self, event: Event) -> bool {
        let heard = self.events.send(event).is_ok();
        (self.wake)();
        heard
    }
}

fn connect(address: &str) -> Result<TcpStream, Ended> {
    let mut last = Ended::NoAddress;
    for place in address.to_socket_addrs().map_err(|_| Ended::NoAddress)? {
        match TcpStream::connect_timeout(&place, CONNECTING) {
            Ok(stream) => {
                // Orders are small and must leave at once.
                stream.set_nodelay(true)?;
                stream.set_read_timeout(Some(LOOK))?;
                stream.set_write_timeout(Some(SENDING))?;
                return Ok(stream);
            }
            Err(error) => last = error.into(),
        }
    }
    Err(last)
}

fn send_all(
    mut stream: &TcpStream,
    mut sending: Sending,
    orders: Receiver<Vec<u8>>,
    stop: &AtomicBool,
) -> Result<(), Ended> {
    while !stop.load(Ordering::Relaxed) {
        let order = match orders.recv_timeout(LOOK) {
            Ok(order) => order,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        let sent = sending.seal(&order).map_err(Ended::from).and_then(|bytes| Ok(stream.write_all(&bytes)?));
        if let Err(error) = sent {
            stop.store(true, Ordering::Relaxed);
            return Err(error);
        }
    }
    Ok(())
}
