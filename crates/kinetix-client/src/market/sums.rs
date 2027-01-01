// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What an offer costs and how much of something fits in one, as the official client counts them.

/// The coins of the store that can change hands, which are only dealt in packets.
pub const COINS: u16 = 22118;
const PACKET: u32 = 25;
/// What all the things of an offer may cost together.
pub const HIGHEST_TOTAL: u64 = 999_999_999_999;
const LEAST_FEE: u64 = 20;
const HIGHEST_FEE: u64 = 2_500_000;
/// Units in an offer, of what is piled and of the rest.
const MOST_UNITS: [u32; 2] = [64_000, 2_000];

pub fn packet(id: u16) -> u32 {
    if id == COINS { PACKET } else { 1 }
}

/// Only whole packets.
pub fn packed(amount: u32, packet: u32) -> u32 {
    amount - amount % packet.max(1)
}

/// What is paid to make an offer: 2.5%, inside limits.
pub fn fee(worth: u64) -> u64 {
    worth.saturating_mul(25).div_ceil(1_000).clamp(LEAST_FEE, HIGHEST_FEE)
}

/// The most units in an offer that the character can pay for. `has` is what it could sell.
pub fn most_to_make(is_selling: bool, price: u64, money: u64, has: u32, is_piled: bool) -> u32 {
    if price == 0 {
        return 0;
    }
    let [piled, apart] = MOST_UNITS;
    let most = u64::from(if is_piled { piled } else { apart }).min(HIGHEST_TOTAL / price);
    let most = if is_selling {
        let paid = match money {
            0..LEAST_FEE => 0,
            LEAST_FEE..HIGHEST_FEE => money.saturating_mul(1_000) / price.saturating_mul(25),
            _ => u64::MAX,
        };
        most.min(has.into()).min(paid)
    } else {
        let is_paid =
            |units: u64| price.saturating_mul(units).saturating_add(fee(price.saturating_mul(units))) <= money;
        // The more units, the more it costs.
        let (mut least, mut above) = (0, most.min(money / price) + 1);
        while above - least > 1 {
            let middle = u64::midpoint(least, above);
            if is_paid(middle) { least = middle } else { above = middle }
        }
        least
    };
    u32::try_from(most).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fee_is_a_part_of_the_price_inside_limits() {
        assert_eq!([0, 800, 801, 10_000, 100_000_000, HIGHEST_TOTAL].map(fee), [20, 20, 21, 250, 2_500_000, 2_500_000]);
    }

    #[test]
    fn an_offer_has_as_much_as_can_be_paid() {
        assert_eq!(most_to_make(true, 0, 1_000, 5, true), 0);
        assert_eq!(most_to_make(true, 100, 19, 5, true), 0);
        assert_eq!(most_to_make(true, 100, 20, 50, true), 8);
        assert_eq!(most_to_make(true, 100, 5_000_000, 50, true), 50);
        assert_eq!(most_to_make(true, 1, 5_000_000, 65_000, true), 64_000);
        assert_eq!(most_to_make(true, 1, 5_000_000, 65_000, false), 2_000);
        assert_eq!(most_to_make(true, 500_000_000_000, 5_000_000, 9, true), 1);
        // Ten cost 1,000 and the fee is 25.
        assert_eq!([1_024, 1_025].map(|money| most_to_make(false, 100, money, 0, true)), [9, 10]);
        assert_eq!(most_to_make(false, 100, 100, 0, true), 0);
        assert_eq!((packed(60, packet(COINS)), packed(60, packet(1))), (50, 60));
    }
}
