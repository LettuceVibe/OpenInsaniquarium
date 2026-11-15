//! The Virtual Tank's board update (remaster port; spec
//! `docs/remaster-port/virtual-tank.md` §0, §3). A child module of `board`,
//! run instead of the Adventure update when `Board::virtual_mode` is set,
//! so Adventure boards never reach any of this.
//!
//! The board only animates and eats: owned fish swim and hunt with their
//! Adventure AI, and every owned fish that eats is reported in
//! `Board::vt_meals`. Mood, meals per day, growth and shell drops belong to
//! the persistent `VirtualTank` (`virtual_tank.rs`).
//!
//! VT rules applied here:
//! - Fish can't die: hunger is held at ≥ 5 before each update (the
//!   remaster's `reserve = max(reserve, 5)`, `VV 1132`; help text "Virtual
//!   Tank fish can not die").
//! - No Adventure income: coins the fish drop (guppy coins, diamonds,
//!   beetle coins, chests) go to a scratch list and vanish (§3.5: "don't
//!   port the twin diamonds").
//! - No prey among owned fish: carnivores and Guppycrunchers hunt feeder
//!   guppies only (§3.9: "the port must make VT fish uneatable by fish").
//!   The other feed-bar foods (options 1–7) are not board objects: they
//!   are `VirtualScreen::foods`, eaten by steering the records (§3.3), so
//!   the board's stars, larvæ and feeder carnivores stay empty.
//! - No waves, no game over, no messages, no growth by Adventure rules
//!   (VT growth comes from meals, `virtual_tank.rs`).

use super::Board;
use crate::alien::Shot;
use crate::coin::CoinStep;
use crate::fish::{Fish, FishEnv, World};
use crate::food::FoodStep;

/// Hunger floor that keeps VT fish alive (`VV 1132`).
const MIN_HUNGER: i32 = 5;
/// Feeder hunger: well fed, so they never chase pellets (`VV 1136–1139`).
const FEEDER_HUNGER: i32 = 900;

impl Board {
    /// `Board::Update` in Virtual Tank mode, after the clock and pause
    /// checks.
    pub(super) fn update_virtual(&mut self) {
        self.level_ticks += 1;
        self.move_lights();
        self.vt_meals.clear();
        // No death: hold every owned fish's hunger at the floor; feeders
        // are kept fed so they never compete for pellets or hunt.
        for f in self
            .guppies
            .iter_mut()
            .chain(&mut self.carnivores)
            .chain(&mut self.beetlemunchers)
            .chain(&mut self.ultravores)
            .chain(&mut self.breeders)
        {
            f.hunger = f.hunger.max(MIN_HUNGER);
        }
        for s in &mut self.starcatchers {
            s.hunger = s.hunger.max(MIN_HUNGER);
        }
        for g in &mut self.guppycrunchers {
            g.hunger = g.hunger.max(MIN_HUNGER);
        }
        for f in self.feeders.iter_mut().chain(&mut self.feeder_carnivores) {
            f.hunger = FEEDER_HUNGER;
        }
        // Pellets fall (and fade at the bottom).
        let mut i = 0;
        while i < self.foods.len() {
            match self.foods[i].update() {
                FoodStep::Keep => i += 1,
                _ => {
                    self.foods.remove(i);
                }
            }
        }
        let hunger_before: Vec<(u32, i32)> = self.owned_hunger();
        let env = FishEnv::default();
        let mut scratch_coins = Vec::new();
        let mut stage_ups = Vec::new();
        let mut dead = Vec::new();
        let mut potions = Vec::new();
        // One World per fish list: they differ in prey and what eats report.
        macro_rules! world {
            ($guppies:expr, $eaten:expr, $larvae:expr, $larvae_eaten:expr, $babies:expr) => {
                World {
                    foods: &mut self.foods,
                    coins: &mut scratch_coins,
                    rng: &mut self.rng,
                    global: &mut self.global_rng,
                    clock: self.clock,
                    sample_last: &mut self.sample_last,
                    sample_stamps: &mut self.sample_stamps,
                    sounds: &mut self.sounds,
                    events: &mut self.events,
                    stage_ups: &mut stage_ups,
                    message: &mut self.message,
                    hints: &mut self.hints,
                    tutorial: false,
                    dead_fish: &mut dead,
                    guppies: $guppies,
                    eaten: $eaten,
                    larvae: $larvae,
                    larvae_eaten: $larvae_eaten,
                    potions: &mut potions,
                    star_hints: false,
                    shots: &mut self.shots,
                    artifacts: &mut self.artifacts,
                    song: false,
                    shelter: None,
                    lure: None,
                    fed: false,
                    potion_kills: 0,
                    babies: $babies,
                    remaster: self.rules.remaster,
                }
            };
        }
        // Owned guppies and the feeders: pellets only.
        {
            let mut w = world!(&[], &mut Vec::new(), &[], &mut Vec::new(), &mut Vec::new());
            for f in &mut self.guppies {
                update_keeping_stage(f, env, &mut w);
            }
        }
        // Carnivores hunt feeder guppies only.
        let mut eaten = Vec::new();
        {
            let mut w = world!(
                &self.feeders,
                &mut eaten,
                &[],
                &mut Vec::new(),
                &mut Vec::new()
            );
            for f in &mut self.carnivores {
                update_keeping_stage(f, env, &mut w);
            }
        }
        remove_indices(&mut self.feeders, eaten);
        {
            let mut w = world!(&[], &mut Vec::new(), &[], &mut Vec::new(), &mut Vec::new());
            for f in &mut self.feeders {
                update_keeping_stage(f, env, &mut w);
            }
        }
        // Beetlemunchers (no larvæ on this board: their food is a
        // `VirtualScreen` food).
        let mut larvae_eaten = Vec::new();
        {
            let mut w = world!(
                &[],
                &mut Vec::new(),
                &self.larvae,
                &mut larvae_eaten,
                &mut Vec::new()
            );
            for f in &mut self.beetlemunchers {
                update_keeping_stage(f, env, &mut w);
            }
        }
        remove_indices(&mut self.larvae, larvae_eaten);
        // Ultravores hunt feeder carnivores only (none here); Breeders eat pellets and
        // their babies become feeder guppies.
        let mut ultra_eaten = Vec::new();
        let mut babies = Vec::new();
        {
            let mut w = world!(
                &self.feeder_carnivores,
                &mut ultra_eaten,
                &[],
                &mut Vec::new(),
                &mut babies
            );
            for f in &mut self.ultravores {
                update_keeping_stage(f, env, &mut w);
            }
            for f in &mut self.breeders {
                // remaster: the remaster deletes Breeder babies (`VV
                // 1115–1117`). Here a Breeder's stage is its VT growth, and
                // its babies join the (unsaved) feeder guppies.
                let stage = f.stage;
                f.update(env, &mut w);
                f.stage = stage;
                f.growth = 0;
            }
        }
        remove_indices(&mut self.feeder_carnivores, ultra_eaten);
        self.update_vt_pets();
        // Feeder carnivores swim but never hunt (no prey list).
        {
            let mut w = world!(&[], &mut Vec::new(), &[], &mut Vec::new(), &mut Vec::new());
            for f in &mut self.feeder_carnivores {
                update_keeping_stage(f, env, &mut w);
            }
        }
        for mut b in babies {
            if self.feeders.len() < crate::virtual_tank::MAX_FEEDERS {
                b.announces = false;
                b.hunger = FEEDER_HUNGER;
                self.feeders.push(b);
            }
        }
        // Starcatchers swim with their own AI (no coins to eat here; their
        // star food is a `VirtualScreen` food).
        for k in 0..self.starcatchers.len() {
            let out = self.starcatchers[k].update(false, &self.coins, &mut self.rng);
            if let Some((ci, ..)) = out.ate {
                self.coins.remove(ci);
            }
        }
        // Guppycrunchers hunt feeder guppies; their own larva drops are
        // replaced by the VT shell drop (`virtual_tank.rs`, 7 shells).
        for k in 0..self.guppycrunchers.len() {
            let out = self.guppycrunchers[k].update(false, &self.feeders, &mut self.rng);
            if let Some(gi) = out.ate {
                self.feeders.remove(gi);
            }
        }
        // Meals: an owned fish whose hunger went up ate this tick.
        let after = self.owned_hunger();
        for ((id, before), (_, now)) in hunger_before.into_iter().zip(after) {
            if now > before {
                self.vt_meals.push(id);
            }
        }
        self.shots.retain_mut(Shot::update);
        // Board coins (none are added in VT mode) fall and wait on the floor.
        let mut i = 0;
        while i < self.coins.len() {
            match self.coins[i].update_with(false, false) {
                CoinStep::Keep => {
                    self.coins[i].floor_time = 0;
                    i += 1;
                }
                _ => {
                    self.coins.remove(i);
                }
            }
        }
        self.message.update();
        self.tick += 1;
    }

    /// Put the displayed pets in the tank (spec §5.6): the board's pets are
    /// replaced by `ids`, in that order, each placed by `AddPet`'s draws.
    pub fn vt_set_pets(&mut self, ids: &[i32]) {
        self.pets.clear();
        self.fish_pets.clear();
        self.t6w.pets.clear();
        for &id in ids {
            self.add_pet(id);
        }
    }

    /// The displayed pets' update (spec §5.6). remaster: the remaster runs
    /// the Adventure pet AI on its twin board and deletes every coin it
    /// makes; here pets run their Adventure update with what a Virtual Tank
    /// has: no coins to collect (the feed-bar stars are hidden from them),
    /// no aliens, and no owned fish as prey (Gash sees no guppies). What
    /// they make that pays in Adventure (coins, pearls, bombs, notes) is
    /// dropped. Zorf's food falls as a pellet (up to the pellet limit),
    /// Brinkley eats pellets, Prego's babies join the feeder guppies.
    /// The original's VT pet branches (`docs/re/objects/pet-*.md`: Meryl
    /// 4320, the sleepy flag, …) are not applied.
    fn update_vt_pets(&mut self) {
        let coins = std::mem::take(&mut self.coins);
        for i in 0..self.pets.len() {
            self.update_pet(i);
        }
        self.coins = coins;
        self.pearls.clear();
        let hungry = self
            .guppies
            .iter()
            .chain(&self.breeders)
            .any(|g| g.hunger < 300);
        let brinkley = self
            .fish_pets
            .iter()
            .any(|f| f.kind == crate::fish::FishKind::Brinkley);
        for i in 0..self.fish_pets.len() {
            let ctx = crate::itchy::PetCtx {
                aliens: &[],
                hungry,
                guppies: &[],
                coins: &[],
                foods: &self.foods,
                reveal_due: false,
                corpses: &[],
                brinkley,
                balled: &[],
                missiles: &[],
                heads: &[],
                remaster: false,
                level_ticks: 0,
            };
            let out = self.fish_pets[i].update_fish_pet(ctx, &mut self.rng);
            if let Some((x, y, motion)) = out.food
                && self.foods.len() < crate::virtual_tank::MAX_PELLETS
            {
                let mut f = crate::food::Food::new_thrown(x, y, motion, &mut self.rng);
                f.update();
                self.foods.push(f);
            }
            if let Some(fi) = out.eat
                && fi < self.foods.len()
            {
                self.foods.remove(fi);
            }
            if self.fish_pets[i].is_prego() {
                let born = out.birth.is_some();
                if let Some((x, y)) = out.birth
                    && self.feeders.len() < crate::virtual_tank::MAX_FEEDERS
                {
                    let mut b = Fish::new(x, y, &mut self.rng);
                    b.announces = false;
                    b.hunger = FEEDER_HUNGER;
                    self.feeders.push(b);
                    self.play(0x108, crate::sound::Sound::Baby);
                }
                let n = self.guppies.len() + self.feeders.len();
                self.fish_pets[i].finish_prego(born, n);
            }
        }
    }

    /// `(vt_id, hunger)` of every owned VT fish, in a fixed list order.
    fn owned_hunger(&self) -> Vec<(u32, i32)> {
        self.guppies
            .iter()
            .chain(&self.carnivores)
            .chain(&self.beetlemunchers)
            .chain(&self.ultravores)
            .chain(&self.breeders)
            .map(|f| (f.vt_id, f.hunger))
            .chain(self.starcatchers.iter().map(|s| (s.vt_id, s.hunger)))
            .chain(self.guppycrunchers.iter().map(|g| (g.vt_id, g.hunger)))
            .collect()
    }

    /// Drop a free pellet for a Virtual Tank click (`VV _gui_input` step
    /// 4): at most `max` on the board, level `level` (1 with the Food
    /// Upgrade), DROPFOOD. Returns whether one was dropped.
    pub fn vt_drop_pellet(&mut self, x: i32, y: i32, level: i32, max: usize) -> bool {
        if self.foods.len() >= max {
            return false;
        }
        let x = x.clamp(31, 586);
        let y = y.max(61);
        let food = crate::food::Food::new_pellet(x - 10, y - 10, level, &mut self.rng);
        self.foods.push(food);
        self.play(0x118, crate::sound::Sound::DropFood);
        true
    }

    /// A feeder guppy (feed-bar option 0, `VV _drop_special` 293–307): a
    /// bought guppy (`NT spawn_bought_guppy`: x and y draws, the
    /// constructor, splashing in from y 30 at 18–22 px/tick, the damping
    /// timer) moved to `x`, flagged as prey.
    pub fn vt_add_feeder(&mut self, x: f64) {
        let sx = self.rng.next_range(520) as i32 + 20;
        let sy = self.rng.next_range(265) as i32 + 105;
        let mut f = Fish::new(sx, sy, &mut self.rng);
        f.announces = false;
        f.vy = f64::from(self.rng.next_range(5) + 18);
        (f.y, f.widget_y) = (30.0, 30);
        f.vy_damp_timer = self.rng.next_range(10) as i32 + 45;
        (f.x, f.widget_x) = (x, x as i32);
        f.hunger = FEEDER_HUNGER;
        self.feeders.push(f);
        self.vt_play_drop();
    }

    /// DROPFOOD for a feed-bar food.
    pub fn vt_play_drop(&mut self) {
        self.play(0x118, crate::sound::Sound::DropFood);
    }
}

/// `Fish::update` without Adventure growth: VT growth is by meals per day.
fn update_keeping_stage(f: &mut Fish, env: FishEnv, w: &mut World<'_>) {
    let stage = f.stage;
    f.update(env, w);
    f.stage = stage;
    f.growth = 0;
}

/// Remove the (possibly unsorted, possibly repeated) indices from `v`.
fn remove_indices<T>(v: &mut Vec<T>, mut idx: Vec<usize>) {
    idx.sort_unstable();
    idx.dedup();
    for i in idx.into_iter().rev() {
        if i < v.len() {
            v.remove(i);
        }
    }
}
