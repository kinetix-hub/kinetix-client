// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Bytes of the 15.40 protocol, without any network.

mod bytes;
mod frame;
mod login;
mod message;
mod order;
mod recording;
mod rsa;
mod session;
mod xtea;

pub use bytes::{Input, Output, ReadError};
pub use frame::{BodyError, Receiving, Sending, body_size, open_first, seal_login};
pub use login::{Challenge, Greeting, LoginError, LoginRequest, Reply};
pub use message::{
    Creature, Effect, Item, ItemTypes, Kind, Message, MessageError, MessageProblem, Messages, News, Outfit, Place,
    Player, Podium, Reader, Speech, Thing, Tile, Trail,
};
pub use order::{Order, Voice};
pub use recording::{Recorded, Recorder, Recording};
pub use rsa::{BadKey, ServerKey};
pub use session::{PING, PING_BACK, SESSION_ENDED};
pub use xtea::Key;
