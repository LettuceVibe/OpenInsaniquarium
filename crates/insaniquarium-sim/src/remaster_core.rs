//! Remaster board bookkeeping and single-step hooks for the core loop
//! (remaster port; `docs/remaster-port/remaster-core.md`): a child module of
//! `board`, so it can use the board's private helpers.
//!
//! The remaster's board (`NativeTank.new_board`) keeps a few counters the
//! Deluxe board has no use for: money earned from coins, the time of the
//! last click, the guppies a star potion killed. They live in
//! [`RemasterState`] and are only written under `rules.remaster`. The
//! hooks below run one remaster helper (`new_fish`, `new_food`,
//! `spawn_food`, `growth_unlock`, the food or coin pass) alone, like the
//! hooks in `remaster_update.rs`.

use super::*;

/// The remaster's board counters with no Deluxe counterpart. `static`
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemasterState {
    /// `earned`: money credited by coins reaching the counter (pet pickups
    /// included); refunds and settled coins at the level's end are not.
    /// Not capped.
    pub earned: i32,
    /// `last_click_ms`: the level tick of the last press that reached the
    /// feeding path, Gus's free food or the laser, times 28 ms. −100000
    /// before the first.
    pub last_click_ms: i32,
    /// `potion_kills`: small or medium guppies killed by a star potion.
    pub potion_kills: i32,
}

impl Default for RemasterState {
    fn default() -> Self {
        RemasterState {
            earned: 0,
            last_click_ms: -100_000,
            potion_kills: 0,
        }
    }
}

/// The remaster's tick length in ms (`NativeTank.TICK_MS`).
const TICK_MS: i32 = 28;

impl Board {
    /// The id the next new object gets (the remaster's `next_id`, 1 on a
    /// new board): one past the last insertion number. Fish, pets, foods,
    /// coins, pearls, notes and corpses take theirs when stamped
    /// (`stamp_new`), Bilateruses and missiles when made (`take_id`).
    /// Aliens take none (the remaster numbers them too).
    pub fn next_id(&self) -> u64 {
        self.next_seq + 1
    }

    /// remaster: `last_click_ms` is now (a press reached the food path, Gus,
    /// or the laser).
    pub(super) fn note_click(&mut self) {
        if self.rules.remaster {
            self.remaster_state.last_click_ms = self.tick as i32 * TICK_MS;
        }
    }

    /// remaster: `coin_value(c, board)`, a coin's worth on this board: the
    /// Virtual Tank values on a Virtual Tank board, else the normal ones.
    pub fn coin_value(&self, c: &crate::coin::Coin) -> i32 {
        if self.rules.remaster && self.virtual_mode {
            c.value_virtual()
        } else {
            c.value()
        }
    }

    /// remaster: `_credit(…, earned = true)`, coins reaching the counter.
    pub(super) fn note_earned(&mut self, amount: i32) {
        if self.rules.remaster {
            self.remaster_state.earned += amount;
        }
    }

    /// The remaster's `new_fish`: a guppy made with the board's RNG (6
    /// draws) and the next id, not added to the tank. A tutorial board
    /// makes it a tutorial fish, as [`Self::add_guppy_at`] does.
    pub fn new_fish(&mut self, x: i32, y: i32) -> Fish {
        let mut f = Fish::new(x, y, &mut self.rng);
        f.announces = self.tutorial;
        self.next_seq += 1;
        f.seq = self.next_seq;
        f
    }

    /// The remaster's `new_food`: a pellet object (one draw) with the next
    /// id, not added to the tank.
    pub fn new_food(&mut self, x: i32, y: i32, launch: i32) -> Food {
        let mut f = Food::new(x, y, launch, &mut self.rng);
        self.next_seq += 1;
        f.seq = self.next_seq;
        f
    }

    /// The remaster's `spawn_food(x, y, blocked)`: a player pellet at
    /// (`x`, `y`) without paying for it, edible after `delay` ticks; a drop
    /// over the limit gives the price back (`Board::AddFood`'s refund).
    /// True when the pellet went in.
    pub fn spawn_food(&mut self, x: i32, y: i32, delay: i32) -> bool {
        let ok = self.add_food_delay(x, y, delay) == ClickResult::FoodDropped;
        self.stamp_new();
        ok
    }

    /// The board's answer to a fish reaching growth `stage` alone (the
    /// remaster's `growth_unlock`): shop reveals and their messages.
    pub fn stage_up_only(&mut self, stage: i32) {
        self.on_stage_up(stage);
    }

    /// The food pass alone (the remaster tests' `update_food` on each
    /// pellet), with its effects: the star potion's burst, removals.
    pub fn update_foods_only(&mut self) {
        self.update_foods();
    }

    /// The coin and pearl passes alone (the remaster tests' `update_coin`
    /// on each coin), with what they bank.
    pub fn update_coins_only(&mut self) {
        let banked = self.update_coins() + self.update_pearls();
        self.money = (self.money + banked).min(9_999_999);
        self.note_earned(banked);
    }
}
