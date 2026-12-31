// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use num_bigint::BigUint;
use thiserror::Error;

/// Bytes of what is hidden with the key of the server.
pub(crate) const BLOCK: usize = 128;
const EXPONENT: u32 = 65_537;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("the public key of the server must be a number of 1024 bits, in hexadecimal")]
pub struct BadKey;

/// The public half of the key of a server. Only that server can read what is hidden with it.
#[derive(Debug, Clone)]
pub struct ServerKey(BigUint);

impl ServerKey {
    /// From the modulus in hexadecimal, as `openssl rsa -modulus` writes it.
    pub fn from_hex(text: &str) -> Result<Self, BadKey> {
        let digits = text.trim().trim_start_matches("Modulus=");
        // Longer texts are refused before any work is spent on them.
        let number = Some(digits).filter(|digits| digits.len() == BLOCK * 2);
        let number = number.and_then(|digits| BigUint::parse_bytes(digits.as_bytes(), 16)).ok_or(BadKey)?;
        // An even number is never a key.
        if number.bits() != BLOCK as u64 * 8 || !number.bit(0) {
            return Err(BadKey);
        }
        Ok(Self(number))
    }

    /// `block` must start with a zero, so that it is less than the key.
    pub(crate) fn hide(&self, block: &[u8; BLOCK]) -> [u8; BLOCK] {
        let hidden = BigUint::from_bytes_be(block).modpow(&EXPONENT.into(), &self.0).to_bytes_be();
        let mut whole = [0; BLOCK];
        // The number can be short; what is missing are zeros at the start.
        for (to, from) in whole.iter_mut().rev().zip(hidden.iter().rev()) {
            *to = *from;
        }
        whole
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_what_is_not_a_key() {
        for text in ["", "zz", &"0".repeat(256), &"f".repeat(255), &format!("{}e", "f".repeat(255)), &"g".repeat(256)] {
            assert_eq!(ServerKey::from_hex(text).unwrap_err(), BadKey);
        }
        assert!(ServerKey::from_hex(&format!("Modulus={}\n", "F".repeat(256))).is_ok());
    }

    /// 2^65537 modulo 2^1024 - 1 is 2, because the powers of two go around every 1024.
    #[test]
    fn keeps_the_zeros_at_the_start() {
        let key = ServerKey::from_hex(&"f".repeat(256)).unwrap();
        let mut two = [0; BLOCK];
        two[BLOCK - 1] = 2;
        assert_eq!(key.hide(&two), two);
    }
}
