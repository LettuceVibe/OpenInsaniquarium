//! Remaster modules t_20a..t_20d (T0554–T0855): Starcatcher, Guppycruncher,
//! Beetlemuncher, Breeder, Ultravore, carnivore, Bilaterus, the final boss's
//! counters, Presto, music, Brinkley, Stanley and Walter.
//!
//! The remaster's tests mostly call one creature's update (`update_fish`) or
//! one of its internal helpers on a bare board. Here the same scenario runs
//! through the creature's own public update (`Starcatcher::update`,
//! `Fish::update`, `Bilaterus::update`, ...) with the small amount of board
//! glue `Board::update` applies around it (helpers below), or through
//! `Board::update` itself when the board's own handling (messages, corpses,
//! pets) is what is measured.

mod a;
mod b;
mod c;
mod d;

use crate::reg::Reg;
use insaniquarium_sim::Board;
use insaniquarium_sim::fish::{DeadFish, Fish, FishEnv, World};
use insaniquarium_sim::shop::Shop;
use serde_json::{Value, json};
use sexy_core::rand::MtRand;

pub fn register(r: &mut Reg) {
    a::register(r);
    b::register(r);
    c::register(r);
    d::register(r);
}

/// A bare board like the remaster's `NativeTank.new_board(seed, tank, stage)`:
/// one seeded RNG, $200, the level's shop, no fish, no waves (kind 0).
pub fn brd(seed: u32, tank: i32, level: i32) -> Board {
    let mut b = Board::new(MtRand::new(seed), MtRand::new(seed));
    b.rules = crate::reg::RULES;
    b.tank = tank;
    b.level = level;
    b.money = 200;
    b.shop = Shop::adventure(tank, level);
    if b.rules.remaster {
        // remaster `new_board` (C05).
        b.shop.unlock_at_creation();
    }
    b.tutorial = tank == 1 && level == 1;
    b.wave_kind = 0;
    b
}

/// The unlocked shop slots, sorted (the remaster's `unlocked` keys).
pub fn unlocked(b: &Board) -> Value {
    json!(b.shop.unlocked_slots())
}

/// A corpse as the remaster lists it: `[class, w, h]`; `size` is the dead
/// creature's widget size.
pub fn corpse(d: &DeadFish, size: i32) -> Value {
    json!([d.kind, size, size])
}

/// Place a fish at (x, y) at rest (the remaster's `H.place` + `H.still`).
pub fn place_fish(f: &mut Fish, x: f64, y: f64) {
    (f.x, f.y) = (x, y);
    (f.widget_x, f.widget_y) = (x as i32, y as i32);
    (f.vx, f.vy) = (0.0, 0.0);
}

/// What a fish's prey list is during its update (as in `Board::update`).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Prey {
    None,
    /// Carnivores hunt the guppy list.
    Guppies,
    /// Ultravores hunt the carnivore list.
    Carnivores,
}

/// What one fish update did (before the glue applied it).
#[derive(Default)]
pub struct Tick {
    pub eaten: Vec<usize>,
    pub larvae_eaten: Vec<usize>,
    pub babies: usize,
    pub dead: Vec<DeadFish>,
}

/// One `Fish::update` of `f` (not in any board list) on board `b`, with the
/// world `Board::update` builds for that list, then the board's handling of
/// its results: eaten prey and Larvæ removed, newborns appended to the
/// guppies, corpses added. Like the remaster's `update_fish(b, f)`.
pub fn fish_tick(b: &mut Board, f: &mut Fish, prey: Prey) -> Tick {
    fish_call(b, f, prey, |f, env, w| {
        f.update(env, w);
    })
}

/// [`fish_tick`] with `op` in place of the whole update: one of the fish
/// update's single-step hooks (`Fish::hunger_only`, `Fish::contact_only`,
/// ...), as the remaster's tests call one helper of `update_fish`.
pub fn fish_call(
    b: &mut Board,
    f: &mut Fish,
    prey: Prey,
    op: impl FnOnce(&mut Fish, FishEnv, &mut World<'_>),
) -> Tick {
    let env = FishEnv {
        paused: false,
        has_aliens: b.aliens_in(),
        gus_first: b.aliens.first().is_some_and(|a| a.kind == 4),
    };
    let mut t = Tick::default();
    let mut noses = Vec::new();
    let mut babies = Vec::new();
    let mut stage_ups = Vec::new();
    {
        let guppies: &[Fish] = match prey {
            Prey::None => &[],
            Prey::Guppies => &b.guppies,
            Prey::Carnivores => &b.carnivores,
        };
        let mut w = World {
            foods: &mut b.foods,
            coins: &mut b.coins,
            rng: &mut b.rng,
            global: &mut b.global_rng,
            clock: b.clock,
            sample_last: &mut b.sample_last,
            sample_stamps: &mut b.sample_stamps,
            sounds: &mut b.sounds,
            events: &mut b.events,
            stage_ups: &mut stage_ups,
            message: &mut b.message,
            hints: &mut b.hints,
            tutorial: b.tutorial,
            dead_fish: &mut t.dead,
            guppies,
            eaten: &mut t.eaten,
            larvae: &b.larvae,
            larvae_eaten: &mut t.larvae_eaten,
            potions: &mut noses,
            star_hints: false,
            shots: &mut b.shots,
            artifacts: &mut b.artifacts,
            song: b.song,
            shelter: b.shelter,
            lure: None,
            fed: false,
            potion_kills: 0,
            babies: &mut babies,
            remaster: crate::reg::RULES.remaster,
        };
        op(f, env, &mut w);
    }
    let mut eaten = t.eaten.clone();
    eaten.sort_unstable();
    for &i in eaten.iter().rev() {
        match prey {
            Prey::Guppies => {
                b.guppies.remove(i);
            }
            Prey::Carnivores => {
                b.carnivores.remove(i);
            }
            Prey::None => {}
        }
    }
    let mut le = t.larvae_eaten.clone();
    le.sort_unstable();
    for &i in le.iter().rev() {
        b.larvae.remove(i);
    }
    t.babies = babies.len();
    b.guppies.extend(babies);
    b.dead_fish.extend(t.dead.iter().cloned());
    t
}

/// `{"<k>": v, ...}` from (key, value) pairs.
pub fn obj<K: ToString>(pairs: impl IntoIterator<Item = (K, Value)>) -> Value {
    Value::Object(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}
