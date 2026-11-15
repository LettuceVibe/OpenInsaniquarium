//! The remaster's difficulty setting (remaster port, cause C06;
//! `docs/remaster-port/remaster-rules-shop.md` §5).
//!
//! The remaster's options menu maps its entries to a board code: "Normal" is
//! 2, "Original (reference)" is 0. Deluxe has no such setting; it plays like
//! code 0. Only these two are ported. The remaster's Easy (−1), Hard (1) and
//! SEGS Brutal (3) also change coin intervals, starving and alien moves.

use crate::board::Rules;

/// How hard a board plays. Kept on `Board` and `Game`, beside (not inside)
/// [`Rules`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Difficulty {
    /// The original's values (remaster code 0).
    #[default]
    Original,
    /// The remaster's default "Normal" (code 2): aliens have ×1.25 health
    /// and egg pieces cost ×1.25, rounded to $10.
    Normal,
    /// remaster: SEGS Brutal (code 3). Only its alien health (×2.5), egg
    /// prices (×2.5) and the Abyss Jaw's brutal branches are ported
    /// (docs/remaster-port/tank6-jaw-pets.md §1); it is not offered by
    /// [`Self::from_code`], so no menu can pick it yet.
    Brutal,
}

impl Difficulty {
    /// What a game under `rules` plays at unless told otherwise: the
    /// remaster's Normal under remaster rules, the original's values else.
    pub fn for_rules(rules: Rules) -> Self {
        if rules.remaster {
            Difficulty::Normal
        } else {
            Difficulty::Original
        }
    }

    /// The remaster's board code (`board["difficulty"]`).
    pub fn code(self) -> i32 {
        match self {
            Difficulty::Original => 0,
            Difficulty::Normal => 2,
            Difficulty::Brutal => 3,
        }
    }

    /// The setting for a remaster board code, if it is ported.
    pub fn from_code(code: i32) -> Option<Self> {
        match code {
            0 => Some(Difficulty::Original),
            2 => Some(Difficulty::Normal),
            _ => None,
        }
    }

    /// Alien health factor (remaster `hp_scale`). Cyrax is not scaled: his
    /// health is set after the scaling (`new_alien`, type 21).
    pub fn hp_scale(self) -> f64 {
        match self {
            Difficulty::Original => 1.0,
            Difficulty::Normal => 1.25,
            Difficulty::Brutal => 2.5,
        }
    }

    /// An egg piece's price at this difficulty (remaster `_egg_scaled`):
    /// `round(price × pct / 1000) × 10`, rounding halves away from zero.
    /// Free pieces stay free.
    pub fn egg_price(self, price: i32) -> i32 {
        let pct = match self {
            Difficulty::Original => 100,
            Difficulty::Normal => 125,
            Difficulty::Brutal => 250,
        };
        if pct == 100 || price <= 0 {
            return price;
        }
        (f64::from(price) * f64::from(pct) / 1000.0).round() as i32 * 10
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_scales_egg_prices_to_ten_dollars() {
        let n = Difficulty::Normal;
        assert_eq!(n.egg_price(5000), 6250);
        assert_eq!(n.egg_price(150), 190);
        assert_eq!(n.egg_price(99999), 125000);
        assert_eq!(n.egg_price(0), 0);
        assert_eq!(Difficulty::Original.egg_price(150), 150);
        assert_eq!(Difficulty::from_code(2), Some(n));
        assert_eq!(n.code(), 2);
    }
}
