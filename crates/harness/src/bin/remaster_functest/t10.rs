//! Remaster modules t_10a_rng_board, t_10b_fish, t_10c_food, t_10d_coins_input
//! (T0005..T0553): the remaster's `NativeTank` core run against our `Board`,
//! `Fish`, `Food`, `Coin` and `BonusRound`.
//!
//! Mapping of the remaster's dictionary fields onto ours: `reserve` → `hunger`,
//! `thresh` → `growth_needed`, `progress` → `growth`, `state` → `mode`,
//! `t1` → `mode_timer`, `drop_thr`/`drop_cnt` → `coin_interval`/`coin_timer`,
//! `flag228` → `announces`, `dir` → `patrol_dir`, `div` → `divisor`, `face` →
//! `facing`, `ix`/`iy` → `widget_x`/`widget_y`, `col` → `cel`, `imp_v` →
//! `vy_damp_timer`, `alien_type`/`wave_timer` → `wave_kind`/`wave_countdown`,
//! `unlocked` → `shop.revealed`, `food_capacity`/`food_quality`/`food_cost` →
//! `max_food`/`food_level`/`food_price`, `weapon` → `laser`, `hint_text`/
//! `hint_t`/`hint_blink` → `message.text`/`timer`/`flash`. Remaster shop actions
//! 0..=11 are our `Slot::ALL` order.

mod a;
mod autofeed;
mod b;
mod c;
mod d;

use crate::reg::Reg;
use insaniquarium_sim::Board;
use insaniquarium_sim::alien::{ArtifactPlan, Shot};
use insaniquarium_sim::coin::Coin;
use insaniquarium_sim::fish::{DeadFish, Fish, FishEnv, FishKind, World};
use insaniquarium_sim::food::Food;
use insaniquarium_sim::message::{HINTS, Message};
use insaniquarium_sim::shop::Slot;
use insaniquarium_sim::sound::Played;
use sexy_core::rand::MtRand;

pub fn register(r: &mut Reg) {
    a::register(r);
    autofeed::register(r);
    b::register(r);
    c::register(r);
    d::register(r);
}

/// The remaster's NativeRand takes a 64-bit seed and keeps the low 32 bits.
pub fn rng(seed: u64) -> MtRand {
    MtRand::new(seed as u32)
}

/// How many draws `r` has made since it was seeded with `seed` (our MtRand has
/// no counter; replay a fresh stream until the state matches).
pub fn draws(seed: u64, r: &MtRand) -> u32 {
    let mut f = rng(seed);
    for n in 0..200_000 {
        if f.state() == r.state() {
            return n;
        }
        f.next_u31();
    }
    u32::MAX
}

/// A started Adventure level (the remaster's `H.level`), classic rules.
pub fn level(seed: u64, tank: i32, stage: i32) -> Board {
    level_pets(seed, tank, stage, &[])
}

pub fn level_pets(seed: u64, tank: i32, stage: i32, pets: &[i32]) -> Board {
    let s = seed as u32;
    let mut b = Board::start_level_with(crate::reg::RULES, MtRand::new(s), MtRand::new(s ^ 0x5eed), tank, stage, pets);
    b.rules = crate::reg::RULES;
    b
}

/// The remaster's `H.empty`: a new board before `start_level` (no fish, nothing
/// drawn). Ours is a started level with its creatures removed, its app RNG
/// re-seeded (so later draws line up with a board that has drawn nothing) and
/// no message on screen (the remaster's `hint_t` 0).
pub fn empty(seed: u64, tank: i32, stage: i32) -> Board {
    let mut b = level(seed, tank, stage);
    b.rng = rng(seed);
    b.guppies.clear();
    b.breeders.clear();
    b.carnivores.clear();
    b.pets.clear();
    b.fish_pets.clear();
    b.t6w.pets.clear();
    b.coins.clear();
    b.foods.clear();
    b.aliens.clear();
    b.boss = None;
    b.has_aliens = false;
    b.message = Message {
        timer: 0,
        ..Message::default()
    };
    // A new board has given out no object ids and counted nothing yet.
    b.next_seq = 0;
    b.remaster_state = Default::default();
    b
}

/// [`empty`], with the alien wave held off (the remaster's single-object tests
/// never run the wave timer).
pub fn quiet(seed: u64, tank: i32, stage: i32) -> Board {
    let mut b = empty(seed, tank, stage);
    b.wave_countdown = 1_000_000;
    b
}

/// The remaster's `H.guppy` pins: every random field fixed.
pub fn pinned(f: &mut Fish, stage: i32, hunger: i32) {
    f.vx = 0.0;
    f.vy = 0.0;
    f.facing = 1.0;
    f.divisor = 2.0;
    f.hunger = hunger;
    f.growth_needed = 5;
    f.mode = 0;
    f.coin_interval = 200;
    f.stage = stage;
    f.announces = false;
}

/// A guppy (the ctor's 6 draws) with the `H.guppy` pins.
pub fn guppy(r: &mut MtRand, x: i32, y: i32, stage: i32, hunger: i32) -> Fish {
    let mut f = Fish::new(x, y, r);
    pinned(&mut f, stage, hunger);
    f
}

/// A pinned guppy added to a board's list; returns its index.
pub fn board_guppy(b: &mut Board, x: i32, y: i32, stage: i32, hunger: i32) -> usize {
    b.add_guppy_at(x, y);
    let f = b.guppies.last_mut().unwrap();
    pinned(f, stage, hunger);
    b.guppies.len() - 1
}

/// The board state one fish update reads and writes (the remaster's
/// `update_fish(board, f)` on a board holding nothing else).
pub struct Tank {
    pub foods: Vec<Food>,
    pub coins: Vec<Coin>,
    pub rng: MtRand,
    pub global: MtRand,
    pub clock: i32,
    pub sample_last: [i32; 64],
    pub stamps: Vec<usize>,
    pub sounds: Vec<Played>,
    /// remaster: the event queue a fish update writes.
    pub events: Vec<insaniquarium_sim::event::Event>,
    pub stage_ups: Vec<i32>,
    pub message: Message,
    pub hints: [bool; HINTS],
    pub tutorial: bool,
    pub dead: Vec<DeadFish>,
    pub potions: Vec<Fish>,
    pub shots: Vec<Shot>,
    pub artifacts: ArtifactPlan,
    pub song: bool,
    pub star_hints: bool,
    pub babies: Vec<Fish>,
    pub env: FishEnv,
    pub seed: u64,
    /// remaster: the board's `potion_kills` (what the updates reported).
    pub potion_kills: i32,
}

impl Tank {
    pub fn new(seed: u64) -> Self {
        Tank {
            foods: Vec::new(),
            coins: Vec::new(),
            rng: rng(seed),
            global: rng(seed ^ 0x5eed),
            clock: 0,
            sample_last: [i32::MIN / 2; 64],
            stamps: Vec::new(),
            sounds: Vec::new(),
            events: Vec::new(),
            stage_ups: Vec::new(),
            message: Message {
                timer: 0,
                ..Message::default()
            },
            hints: [false; HINTS],
            tutorial: false,
            dead: Vec::new(),
            potions: Vec::new(),
            shots: Vec::new(),
            artifacts: ArtifactPlan::default(),
            song: false,
            star_hints: false,
            babies: Vec::new(),
            env: FishEnv::default(),
            seed,
            potion_kills: 0,
        }
    }

    pub fn guppy(&mut self, x: i32, y: i32, stage: i32, hunger: i32) -> Fish {
        guppy(&mut self.rng, x, y, stage, hunger)
    }

    pub fn draws(&self) -> u32 {
        draws(self.seed, &self.rng)
    }

    /// One `Fish::update` of `f`; `others` is the guppy list prey-eaters see.
    pub fn step_with(&mut self, f: &mut Fish, others: &[Fish]) {
        self.clock += 1;
        self.with_world(others, |w, env| f.update(env, w));
    }

    /// `run` with the world one fish update sees (no clock step): for the
    /// single-helper hooks (`Fish::hunger_only`, `eat_test_only`, ...).
    pub fn with_world<R>(&mut self, others: &[Fish], run: impl FnOnce(&mut World<'_>, FishEnv) -> R) -> R {
        let mut eaten = Vec::new();
        let mut larvae_eaten = Vec::new();
        let mut w = World {
            foods: &mut self.foods,
            coins: &mut self.coins,
            rng: &mut self.rng,
            global: &mut self.global,
            clock: self.clock,
            sample_last: &mut self.sample_last,
            sample_stamps: &mut self.stamps,
            sounds: &mut self.sounds,
            events: &mut self.events,
            stage_ups: &mut self.stage_ups,
            message: &mut self.message,
            hints: &mut self.hints,
            tutorial: self.tutorial,
            dead_fish: &mut self.dead,
            guppies: others,
            eaten: &mut eaten,
            larvae: &[],
            larvae_eaten: &mut larvae_eaten,
            star_hints: self.star_hints,
            potions: &mut self.potions,
            shots: &mut self.shots,
            artifacts: &mut self.artifacts,
            song: self.song,
            shelter: None,
            lure: None,
            fed: false,
            potion_kills: 0,
            babies: &mut self.babies,
            remaster: crate::reg::RULES.remaster,
        };
        let out = run(&mut w, self.env);
        self.potion_kills += w.potion_kills;
        out
    }

    pub fn step(&mut self, f: &mut Fish) {
        self.step_with(f, &[]);
    }
}

/// Shop slots unlocked (bay or not), as remaster action numbers.
pub fn unlocked(b: &Board) -> Vec<usize> {
    b.shop.unlocked_slots()
}

/// The pet id of a fish-type pet (`FishTypePet +0x234`).
pub fn pet_id(k: FishKind) -> i32 {
    use FishKind as K;
    match k {
        K::Itchy => 2,
        K::Prego => 3,
        K::Zorf => 4,
        K::Vert => 6,
        K::Meryl => 8,
        K::Wadsworth => 9,
        K::Seymour => 10,
        K::Shrapnel => 11,
        K::Gumbo => 12,
        K::Blip => 13,
        K::Nimbus => 15,
        K::Amp => 16,
        K::Gash => 17,
        K::Angie => 18,
        K::Presto => 19,
        K::Brinkley => 20,
        K::Nostradamus => 21,
        K::Stanley => 22,
        K::Walter => 23,
        _ => -1,
    }
}

/// Every creature a remaster board keeps in `board.fish`.
pub fn all_fish(b: &Board) -> usize {
    b.guppies.len()
        + b.breeders.len()
        + b.carnivores.len()
        + b.ultravores.len()
        // The remaster's fish list holds a revived one twice (`entries`).
        + b.starcatchers.iter().map(|s| usize::from(s.entries)).sum::<usize>()
        + b.guppycrunchers.iter().map(|g| usize::from(g.entries)).sum::<usize>()
        + b.beetlemunchers.len()
}
