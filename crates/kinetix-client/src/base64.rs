// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Bytes as letters that can be copied, as RFC 4648 has them.

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// With the signs that end it.
pub fn encode(bytes: &[u8]) -> String {
    let mut text = String::new();
    for three in bytes.chunks(3) {
        let whole = three.iter().enumerate().fold(0, |whole, (at, byte)| whole | u32::from(*byte) << (16 - 8 * at));
        for at in 0..4 {
            let letter = ALPHABET.get((whole >> (18 - 6 * at) & 63) as usize).copied().unwrap_or(b'=');
            text.push(if at > three.len() { '=' } else { char::from(letter) });
        }
    }
    text
}

/// `None` when it is not one of these texts. Who calls it limits how long it may be.
pub fn decode(text: &str) -> Option<Vec<u8>> {
    if text.is_empty() || !text.len().is_multiple_of(4) {
        return None;
    }
    let letters = text.trim_end_matches('=').as_bytes();
    if text.len() - letters.len() > 2 {
        return None;
    }
    let mut bytes = Vec::with_capacity(text.len() / 4 * 3);
    for four in letters.chunks(4) {
        let mut whole = 0;
        for (at, letter) in four.iter().enumerate() {
            whole |= (ALPHABET.iter().position(|known| known == letter)? as u32) << (18 - 6 * at);
        }
        let [_, one, two, three] = whole.to_be_bytes();
        bytes.extend([one, two, three].into_iter().take(four.len().checked_sub(1)?));
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_become_letters_and_come_back() {
        for (bytes, text) in [("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foob", "Zm9vYg==")] {
            assert_eq!(encode(bytes.as_bytes()), text);
            assert_eq!(decode(text).unwrap(), bytes.as_bytes());
        }
        for wrong in ["", "Zg", "Z===", "Zm9*", "===="] {
            assert_eq!(decode(wrong), None, "{wrong}");
        }
    }
}
