//! The bonus round (level 6 after tanks 1–3): shells and bags fall for
//! 15/20/25 s after a 3-2-1 countdown; clicking one sends it to the shell
//! counter. Ported from the remaster (`docs/remaster-port/tank5-and-bonus.md`
//! §1), **not** replay-tested against the original.

use crate::board::Rules;
use crate::event::{Event, Val};
use crate::sound::{Played, Sound};
use sexy_core::rand::MtRand;

/// Countdown ticks before shells start to fall (§1.6: "3, 2, 1").
pub const COUNTDOWN: u32 = 160;
/// Coin hit box (the generic 72×72 coin box, §1.3).
pub const HIT: i32 = 72;
/// Clicks at or above this y are ignored (§1.3).
pub const TOP: i32 = 75;
const FLOOR: f64 = 370.0;
const WALLET_X: f64 = 550.0;

/// Shells per coin kind (`BONUS_SHELLS`).
pub fn shells_for(kind: i32) -> i32 {
    match kind {
        1 => 1,
        2 => 2,
        4 => 5,
        6 => 10,
        7 => 20,
        _ => 1,
    }
}

#[derive(Debug, Clone)]
pub struct BonusCoin {
    /// remaster: C42, positions and speed are f64 (the remaster's GDScript
    /// floats); Deluxe rules round every step to f32.
    pub x: f64,
    pub y: f64,
    pub ix: i32,
    pub iy: i32,
    /// 1, 2, 4, 6 (shell rows 0–3) or 7 (bag).
    pub kind: i32,
    pub vy: f64,
    pub collected: bool,
    /// Ticks left resting on the floor (0 = falling).
    pub expire: i32,
    /// Animation counter, 0..=79.
    pub anim: i32,
}

#[derive(Debug, Clone)]
pub struct BonusRound {
    pub tank: i32,
    pub tick: u32,
    pub coins: Vec<BonusCoin>,
    /// Shells that reached the counter.
    pub shells: i32,
    pub won: bool,
    /// Ticks since `won` (the view waits 0.8 s before leaving).
    pub won_ticks: u32,
    /// The last tick that spawned shells.
    pub last_spawn: u32,
    pub sounds: Vec<Played>,
    /// remaster: the board's event queue (event.rs), filled only under
    /// `rules.remaster` and never cleared here.
    pub events: Vec<Event>,
    /// The game's rules (`Game::rules`).
    pub rules: Rules,
    /// remaster: C04, the tick each collect sound last played (the
    /// remaster's `_snd_gate`, 3 ticks): points, diamond, pearl, bag.
    pub sound_last: [Option<u32>; 4],
    /// remaster: C42, the extra play width of a wide tank (`TankBounds.extra`,
    /// 213 on the remaster's 853-px view). 0 keeps the 640-wide tank.
    pub extra: i32,
    /// remaster: the round's board money, which `start_level` zeroes for
    /// a bonus round and nothing pays into (shells go to `shells`); its
    /// view still shows the counter.
    pub money: i32,
    rng: MtRand,
}

impl BonusRound {
    pub fn new(tank: i32, rng: MtRand) -> Self {
        BonusRound {
            tank,
            tick: 0,
            coins: Vec::new(),
            shells: 0,
            won: false,
            won_ticks: 0,
            last_spawn: 0,
            sounds: Vec::new(),
            events: Vec::new(),
            rules: Rules::default(),
            sound_last: [None; 4],
            extra: 0,
            money: 0,
            rng,
        }
    }

    /// Round length in seconds after the countdown: 15 / 20 / 25.
    pub fn seconds(&self) -> f32 {
        ([10, 15, 20, 25][(self.tank - 1).clamp(0, 3) as usize] + 5) as f32
    }

    /// Whole seconds left for the "Time Remaining" label.
    pub fn seconds_left(&self) -> i32 {
        let left = if self.tick <= COUNTDOWN {
            self.seconds()
        } else {
            (self.seconds() - (self.tick - COUNTDOWN) as f32 * 0.028).max(0.0)
        };
        left.ceil() as i32
    }

    /// True once the round is over and the 0.8 s pause has passed.
    pub fn done(&self) -> bool {
        self.won && self.won_ticks >= 29
    }

    /// A click at (x, y): collect the last coin under it (§1.3).
    pub fn click(&mut self, x: i32, y: i32) {
        if y <= TOP || self.won {
            return;
        }
        let hit = self.coins.iter().rposition(|c| {
            !c.collected && (c.ix..c.ix + HIT).contains(&x) && (c.iy..c.iy + HIT).contains(&y)
        });
        if let Some(i) = hit {
            self.collect(i);
        }
    }

    /// Collect coin `i` (the remaster's `collect_coin`): it flies to the
    /// shell counter, and its pickup sound plays. Does nothing if it is
    /// already collected.
    pub fn collect(&mut self, i: usize) {
        if self.coins[i].collected {
            return;
        }
        self.coins[i].collected = true;
        let kind = self.coins[i].kind;
        if self.rules.remaster {
            // remaster: C04, `_coin_snd` on a bonus board: each sound
            // is gated to one per 3 ticks, and the points variant is
            // drawn only when its gate opens.
            // `_coin_snd`'s table for every kind (the round itself only
            // drops 1, 2, 4, 6 and 7).
            let (slot, sound) = match kind {
                4 | 5 | 11 | 12 => (1, Sound::Diamond),
                6 | 13 => (2, Sound::Pearl),
                7 | 14 => (3, Sound::BonusCollect),
                _ => (0, Sound::Points),
            };
            let tick = self.tick;
            let last = &mut self.sound_last[slot];
            let mut snd = "";
            if last.is_none_or(|t| tick - t >= 3) {
                *last = Some(tick);
                if slot == 0 {
                    self.rng.next_u31();
                }
                self.sounds.push(Played { sound, volume: 1.0 });
                snd = ["points", "diamond", "pearl", "bonuscollect"][slot];
            }
            // remaster: `collect_coin` queues "coin".
            let c = &self.coins[i];
            let e = Event::at("coin", c.x, c.y)
                .with("kind", Val::I(i64::from(kind)))
                .with("snd", Val::S(snd));
            self.events.push(e);
            return;
        }
        let sound = match kind {
            4 => Sound::Diamond,
            6 => Sound::Pearl,
            7 => Sound::BonusCollect,
            _ => {
                self.rng.next_u31(); // The variant draw; a bonus board always plays `points`.
                Sound::Points
            }
        };
        self.sounds.push(Played { sound, volume: 1.0 });
    }

    pub fn step(&mut self) {
        self.sounds.clear();
        if self.won {
            self.won_ticks += 1;
            return;
        }
        self.tick += 1;
        let mut i = 0;
        while i < self.coins.len() {
            if self.update_coin(i) {
                i += 1;
            } else {
                self.coins.remove(i);
            }
        }
        let active = self.tick > COUNTDOWN;
        let expired = active && (self.tick - COUNTDOWN) as f32 * 28.0 / 1000.0 > self.seconds();
        if active && !expired && self.tick % 10 == 0 {
            self.last_spawn = self.tick;
            let n = 1 + (self.rng.next_u31() & 1);
            for _ in 0..n {
                let x = f64::from(self.rng.next_u31() % (520 + self.extra as u32) + 20);
                let y = f64::from(self.rng.next_u31() % 10 + 50);
                let n = self.rng.next_u31() % 10;
                let vy = if self.rules.remaster {
                    1.0 + 0.3 * f64::from(n)
                } else {
                    f64::from(1.0 + 0.3 * n as f32)
                };
                let kind = match self.rng.next_u31() % 100 {
                    0..20 => 1,
                    20..40 => 2,
                    40..70 => 4,
                    70..90 => 6,
                    _ => 7,
                };
                self.coins.push(BonusCoin {
                    x,
                    y,
                    ix: x as i32,
                    iy: y as i32,
                    kind,
                    vy,
                    collected: false,
                    expire: 0,
                    anim: 0,
                });
            }
        }
        if expired && self.coins.is_empty() {
            self.won = true;
            // remaster: `_update_bonus` queues "bonus_done".
            if self.rules.remaster {
                let e = Event::new("bonus_done").with("shells", Val::I(i64::from(self.shells)));
                self.events.push(e);
            }
        }
    }

    /// One coin tick (§1.4); false when it is removed.
    fn update_coin(&mut self, i: usize) -> bool {
        // Deluxe rules keep f32 arithmetic: every step is rounded to f32
        // (exact, as each f64 op on f32 inputs rounds correctly to f32).
        let f = |v: f64| if self.rules.remaster { v } else { f64::from(v as f32) };
        let wallet = WALLET_X + f64::from(self.extra);
        let c = &mut self.coins[i];
        c.anim += 1;
        if c.anim > 79 {
            c.anim = 0;
        }
        if c.expire != 0 {
            if !c.collected {
                c.expire -= 1;
                return c.expire != 0;
            }
            c.expire = 0;
        }
        if !c.collected {
            c.y = f(c.y + c.vy);
            if c.y >= FLOOR {
                c.y = FLOOR;
                c.expire = 5;
            }
            c.ix = c.x as i32;
            c.iy = c.y as i32;
            return true;
        }
        c.x = f(c.x - f(f(c.x - wallet) / 7.0));
        c.y = f(c.y + f(f(30.0 - c.y) / 7.0));
        if c.iy < 40 {
            self.shells += shells_for(c.kind);
            return false;
        }
        c.ix = c.x as i32;
        c.iy = c.y as i32;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_lengths_and_spawns() {
        for (tank, end) in [(1, 690), (2, 870), (3, 1050)] {
            let mut b = BonusRound::new(tank, MtRand::new(7));
            while !b.won {
                b.step();
                assert!(b.tick < 2000);
            }
            assert_eq!(b.last_spawn, end, "tank {tank}");
            assert_eq!(b.shells, 0);
        }
    }

    #[test]
    fn clicking_collects_shells() {
        let mut b = BonusRound::new(1, MtRand::new(3));
        while b.coins.is_empty() {
            b.step();
        }
        let (x, y, kind) = (b.coins[0].ix + 5, b.coins[0].iy + 5, b.coins[0].kind);
        // A click at y <= 75 is ignored; move the coin down a bit first.
        while b.coins[0].iy + 5 <= TOP {
            b.step();
        }
        let (x, y) = if y <= TOP { (b.coins[0].ix + 5, b.coins[0].iy + 5) } else { (x, y) };
        b.click(x, y);
        assert!(b.coins[0].collected);
        for _ in 0..60 {
            b.step();
        }
        assert!(b.shells >= shells_for(kind));
    }
}
