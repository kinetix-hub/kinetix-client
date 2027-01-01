// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The dragon over the most important windows, which blinks from time to time.

use std::time::Duration;

/// Until when, in milliseconds, each picture is seen.
const PICTURES: [(u64, u32); 6] = [(150, 1), (300, 2), (600, 3), (750, 4), (900, 5), (TURN, 6)];
const TURN: u64 = 3900;

/// The picture of the dragon some time after the window was opened, and how long it is seen from then on.
pub fn picture(passed: Duration) -> (u32, Duration) {
    let now = passed.as_millis() as u64 % TURN;
    let (until, picture) = PICTURES.into_iter().find(|(until, _)| now < *until).unwrap_or((TURN, 0));
    (picture, Duration::from_millis(until - now))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_blinks_and_rests() {
        let at = |passed| {
            let (picture, left) = picture(Duration::from_millis(passed));
            (picture, left.as_millis())
        };
        assert_eq!([at(0), at(299), at(300), at(900), at(3900)], [(1, 150), (2, 1), (3, 300), (6, 3000), (1, 150)]);
    }
}
