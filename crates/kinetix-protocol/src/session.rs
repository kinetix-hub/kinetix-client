// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Messages that keep the connection alive and end it. Each one is only its code.

/// The server wants to know if the client is there, or the other way around.
pub const PING: u8 = 0x1D;
/// The answer to it.
pub const PING_BACK: u8 = 0x1E;
/// Asks to leave the world.
pub(crate) const LEAVE: u8 = 0x14;
/// The server lets the character go. A reason comes after it.
pub const SESSION_ENDED: u8 = 0x18;
