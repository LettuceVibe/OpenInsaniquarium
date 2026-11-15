//! The Virtual Tank's board update (Deluxe, `docs/re/sim/virtual-tank-sim.md`,
//! all `static`). A child module of `board`, run instead of the Adventure
//! update when `Board::virtual_mode` is set (the original's mode 5), so
//! Adventure boards never reach any of this.
//!
//! The board animates, eats and fights: owned fish swim and hunt with
//! their Adventure AI, and every owned fish that eats is reported in
//! `Board::vt_meals`. Mood, meals per day, growth and shell drops belong to
//! the persistent `VirtualTank` (`virtual_tank.rs`).
//!
//! VT rules applied here:
//! - Owned fish (bodies with `state_ac >= 0`, the original's `+0xac`) never
//!   starve: their hunger runs down to −1000 and stays there
//!   (`0x004d69d0`). Feeders (`state_ac < 0`) are ordinary prey: they get
//!   hungry, eat pellets and starve.
//! - An owned fish that eats is lifted to hunger ≥ 300 (`0x004d6a30`).
//! - No Adventure income: coins the fish drop go to a scratch list and
//!   vanish (VT shells come from `VirtualTank::tick_drops`). Coins the
//!   board itself makes (an alien's diamond) stay in `Board::coins` for
//!   the screen to turn into shells.
//! - No owned fish is prey: carnivores and Guppycrunchers hunt feeder
//!   guppies, aliens and Bilaterus skip owned fish (`0x004fc070`).
//! - Bubbulator bursts replace the ambient bubbles while it is shown.
//! - Aliens only come with the Alien Attractor on: the VT wave block
//!   (warning music and AWOOGA at 275, UNLEASH at 33, the alien at A).
//! - No Adventure hints, waves, game over or messages.

use super::{Board, Warp, alien_event};
use crate::alien::Shot;
use crate::coin::CoinStep;
use crate::fish::{Fish, FishEnv, World};
use crate::food::FoodStep;
use crate::sound::{Music, Sound};

/// An owned fish that eats is lifted to at least this hunger
/// (`0x004d6a30`).
const EAT_FLOOR: i32 = 300;
/// The alien kinds the Attractor calls (`0x005394e0`: `[2,3,4,5,7,6,8]
/// [Rand() % 7]`).
pub const VT_ALIEN_KINDS: [i32; 7] = [2, 3, 4, 5, 7, 6, 8];
/// The countdown after each attracted alien.
pub const VT_ALIEN_COUNTDOWN: i32 = 3000;
/// The Bubbulator cycle (`board+0x448 % 500`).
pub const BUBBULATOR_CYCLE: i32 = 500;

/// The board's Virtual Tank state (Deluxe board fields named in the
/// spec). The screen fills the settings in before each update and reads
/// the counters back into the saved record.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VtBoard {
    /// Bubbulator shown (`board+0x4fd`; needs it owned).
    pub bubbulator: bool,
    /// Alien Attractor on (`board+0x4fe`; needs it owned).
    pub attractor: bool,
    /// Backdrop, 1-based (`board+0x3e8`).
    pub backdrop: i32,
    /// Bubbulator counter and cel (`board+0x448`, `+0x44c`).
    pub bubbulator_counter: i32,
    pub bubbulator_cel: i32,
    /// Bubbles the Bubbulator (or the ambient emitter) let out this tick,
    /// for the view.
    pub bubbles: Vec<(i32, i32)>,
    /// The Attractor's countdown (`board+0x2c0` in mode 5).
    pub alien_countdown: i32,
    /// The next alien kind (`0x005394e0`).
    pub alien_kind: i32,
    /// Arrival glow (`board+0x2c4`), 35 at an arrival.
    pub alien_glow: i32,
    /// Points A (arrival) and B (`0x00539330`).
    pub point_a: (i32, i32),
    pub point_b: (i32, i32),
    /// Aliens attracted so far (`board+0x45c`).
    pub aliens_called: i32,
    /// An alien or Bilaterus was in at the end of the last update.
    pub alien_in: bool,
}

/// The Bubbulator's anchor by backdrop (`0x00538b60`).
pub fn bubbulator_anchor(backdrop: i32) -> (i32, i32) {
    match backdrop {
        1 => (470, 300),
        2 | 3 => (550, 315),
        4 => (10, 325),
        5 => (540, 315),
        6 => (360, 315),
        _ => (480, 300),
    }
}

/// The Alien Attractor's anchor by backdrop (`0x00538c10`).
pub fn attractor_anchor(backdrop: i32) -> (i32, i32) {
    match backdrop {
        1 => (267, 320),
        2 => (255, 310),
        3 => (260, 310),
        4 => (270, 345),
        5 => (292, 320),
        6 => (210, 352),
        _ => (480, 300),
    }
}

impl Board {
    /// `Board::Update` in Virtual Tank mode, after the clock and pause
    /// checks.
    pub(super) fn update_virtual(&mut self) {
        self.level_ticks += 1;
        self.move_lights();
        self.vt_meals.clear();
        self.vt_bubbles();
        self.vt_waves();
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
        // With an alien in, fish neither get hungry nor drop (as in
        // Adventure).
        let env = FishEnv {
            has_aliens: self.aliens_in(),
            ..FishEnv::default()
        };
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
        // Ultravores hunt feeder carnivores; Breeders eat pellets. A
        // Breeder's births are the VT's own (`VirtualTank::tick_drops`,
        // `0x004f4030`): the Adventure births are dropped.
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
                update_keeping_stage(f, env, &mut w);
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
        // Feeders starve like any non-VT object (`0x004d69d0`).
        self.feeders.retain(|f| !f.dead);
        self.feeder_carnivores.retain(|f| !f.dead);
        // Starcatchers swim with their own AI (no coins to eat here; their
        // star food is a `VirtualScreen` food). A VT one never starves.
        for k in 0..self.starcatchers.len() {
            self.starcatchers[k].update(env.has_aliens, &[], &mut self.rng);
        }
        // Guppycrunchers hunt feeder guppies; their own larva drops are
        // replaced by the VT shell drop (`virtual_tank.rs`, 7 shells).
        for k in 0..self.guppycrunchers.len() {
            let out = self.guppycrunchers[k].update(env.has_aliens, &self.feeders, &mut self.rng);
            if let Some(gi) = out.ate {
                self.feeders.remove(gi);
            }
        }
        // Meals: an owned fish whose hunger went up ate this tick; it is
        // lifted to hunger ≥ 300 (`0x004d6a30`).
        let after = self.owned_hunger();
        for ((id, before), (_, now)) in hunger_before.into_iter().zip(after) {
            if now > before {
                self.vt_meals.push(id);
                self.vt_set_hunger(id, now.max(EAT_FLOOR));
            }
        }
        self.vt_update_aliens();
        self.shots.retain_mut(Shot::update);
        // Board coins (an alien's diamond) fall and wait on the floor; the
        // screen turns them into shells.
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

    /// The bubbles (`0x00547610`): while the Bubbulator is shown, its
    /// cycle (cel `off % 20` for the first 60 ticks of every 500; at cel
    /// 13 a burst of `Rand() % 5 + 5` bubbles, `dx = Rand() % 41 − 20`
    /// then `dy = Rand() % 10` each, global stream; BUBBLES only on the
    /// first burst); otherwise the Adventure ambient emitter (app stream).
    fn vt_bubbles(&mut self) {
        self.vt.bubbles.clear();
        if !self.vt.bubbulator {
            if self.rng.next_range(1000) == 0 {
                let n = (self.rng.next_u31() & 3) + 3;
                for _ in 0..n {
                    let x = 150 + self.rng.next_range(22) as i32;
                    let y = 400 + self.rng.next_range(6) as i32;
                    self.vt.bubbles.push((x, y));
                }
                self.play(0x110, Sound::Bubbles);
            }
            return;
        }
        let off = self.vt.bubbulator_counter.rem_euclid(BUBBULATOR_CYCLE);
        self.vt.bubbulator_cel = if off < 60 { off % 20 } else { 0 };
        if self.vt.bubbulator_cel == 13 {
            if off < 20 {
                self.play(0x110, Sound::Bubbles);
            }
            let (ax, ay) = bubbulator_anchor(self.vt.backdrop);
            let n = self.global_rng.next_u31() % 5 + 5;
            for _ in 0..n {
                let dx = (self.global_rng.next_u31() % 41) as i32 - 20;
                let dy = (self.global_rng.next_u31() % 10) as i32;
                self.vt.bubbles.push((ax + dx + 25, ay - dy - 15));
            }
        }
        self.vt.bubbulator_counter += 1;
    }

    /// The VT wave block: only with the Attractor on and no alien,
    /// Bilaterus or missile in. −1 a tick; at 275 the alien music, AWOOGA
    /// and a new point B; at 33 UNLEASH; at ≤ 0 the glow, the alien at A,
    /// the next kind, countdown 3000. No Adventure hints.
    fn vt_waves(&mut self) {
        if self.vt.alien_glow > 0 {
            self.vt.alien_glow -= 1;
        }
        if !self.vt.attractor
            || self.aliens_in()
            || !self.bilaterus.is_empty()
            || !self.missiles.is_empty()
        {
            return;
        }
        self.vt.alien_countdown -= 1;
        match self.vt.alien_countdown {
            275 => {
                self.music = Some(Music::Alien);
                self.play(0x106, Sound::Awooga);
                self.vt_points();
            }
            33 => self.play(0x143, Sound::Unleash),
            c if c <= 0 => {
                self.vt.alien_glow = 35;
                let (kind, (x, y)) = (self.vt.alien_kind, self.vt.point_a);
                self.vt_add_alien(kind, x, y);
                self.vt_pick_alien();
                self.vt.aliens_called += 1;
                self.vt.alien_countdown = VT_ALIEN_COUNTDOWN;
            }
            _ => {}
        }
    }

    /// `AddAlien` for the Attractor: kind 8 is a Bilaterus.
    fn vt_add_alien(&mut self, kind: i32, x: i32, y: i32) {
        if kind == 8 {
            self.spawn_bilaterus(x, y);
            self.log(alien_event(8, f64::from(x), f64::from(y)));
        } else {
            // Kinds 5 and 6 start on the floor (the Adventure ctor); the
            // VT fall from A (`alien-kind5.md`, mode 5) is not modelled.
            let a = self.new_alien(x, y, kind);
            self.log(alien_event(kind, f64::from(x), f64::from(y)));
            self.warps.push(Warp::for_alien(&a));
            self.aliens.push(a);
            self.shadow_draw();
            let arrival = match kind {
                4 => Sound::Guffaw,
                5 => Sound::Interfer,
                6 => Sound::Roar2,
                7 => Sound::Roar3,
                _ => Sound::Roar,
            };
            self.sounds.push(arrival.into());
        }
        self.has_aliens = true;
        self.vt.alien_in = true;
    }

    /// The next alien (`0x005394e0`): a kind from [`VT_ALIEN_KINDS`] (one
    /// global draw), then its points.
    pub fn vt_pick_alien(&mut self) {
        let k = self.global_rng.next_u31() % VT_ALIEN_KINDS.len() as u32;
        self.vt.alien_kind = VT_ALIEN_KINDS[k as usize];
        self.vt_points();
    }

    /// Points A and B (`0x00539330`): A = the Attractor anchor + (−39,
    /// −180), +40 x for a Bilaterus; B = (`Next() % 450 + 20`, `Next() %
    /// 195 + 105`), two app draws, x then y.
    pub fn vt_points(&mut self) {
        let (ax, ay) = attractor_anchor(self.vt.backdrop);
        let bx = if self.vt.alien_kind == 8 { 40 } else { 0 };
        self.vt.point_a = (ax - 39 + bx, ay - 180);
        let x = self.rng.next_range(450) as i32 + 20;
        let y = self.rng.next_range(195) as i32 + 105;
        self.vt.point_b = (x, y);
    }

    /// The aliens, Bilaterus and their corpses in the VT; the tank music
    /// comes back once the last one is gone.
    fn vt_update_aliens(&mut self) {
        let mut i = 0;
        while i < self.aliens.len() {
            if self.update_alien_at(i) {
                i += 1;
            }
        }
        self.update_bilateruses();
        self.update_dead_aliens();
        self.has_aliens = self.aliens_in();
        let any = self.aliens_in() || !self.bilaterus.is_empty();
        if self.vt.alien_in && !any {
            self.music = Some(Music::Tank);
        }
        self.vt.alien_in = any;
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
                && self.foods.len() < self.max_food.max(0) as usize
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

    /// The hunger of owned fish `id`'s body.
    pub fn vt_hunger(&self, id: u32) -> Option<i32> {
        self.owned_hunger()
            .into_iter()
            .find(|&(v, _)| v == id)
            .map(|(_, h)| h)
    }

    /// Set the hunger of owned fish `id`'s body.
    pub fn vt_set_hunger(&mut self, id: u32, hunger: i32) {
        if let Some(f) = self
            .guppies
            .iter_mut()
            .chain(&mut self.carnivores)
            .chain(&mut self.beetlemunchers)
            .chain(&mut self.ultravores)
            .chain(&mut self.breeders)
            .find(|f| f.vt_id == id)
        {
            f.hunger = hunger;
        } else if let Some(s) = self.starcatchers.iter_mut().find(|s| s.vt_id == id) {
            s.hunger = hunger;
        } else if let Some(g) = self.guppycrunchers.iter_mut().find(|g| g.vt_id == id) {
            g.hunger = hunger;
        }
    }

    /// Is owned fish `id`'s body running its colour fade (`+0xa0`)?
    pub fn vt_fading(&self, id: u32) -> bool {
        self.guppies
            .iter()
            .chain(&self.carnivores)
            .chain(&self.beetlemunchers)
            .chain(&self.ultravores)
            .chain(&self.breeders)
            .find(|f| f.vt_id == id)
            .map(|f| f.fade != 0)
            .or_else(|| {
                self.starcatchers
                    .iter()
                    .find(|s| s.vt_id == id)
                    .map(|s| s.fade != 0)
            })
            .or_else(|| {
                self.guppycrunchers
                    .iter()
                    .find(|g| g.vt_id == id)
                    .map(|g| g.fade != 0)
            })
            .unwrap_or(false)
    }

    /// Drop a free pellet for a Virtual Tank click (`0x00543920`; TrySpend
    /// `0x00540b30` always succeeds in mode 5): at most `max` on the board,
    /// at (x − 10, y − 10) inside x 31..586, y ≥ 61, food level `level`,
    /// DROPFOOD. Returns whether one was dropped.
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

    /// A feeder guppy (food category 0): the port's spawner (a bought
    /// guppy's draws — x, y, the constructor, splashing in from y 30 at
    /// 18–22 px/tick, the damping timer — moved to `x`). Deluxe's feeder
    /// spawner `0x00546d70` isn't specified further; kept.
    pub fn vt_add_feeder(&mut self, x: f64) {
        let sx = self.rng.next_range(520) as i32 + 20;
        let sy = self.rng.next_range(265) as i32 + 105;
        let mut f = Fish::new(sx, sy, &mut self.rng);
        f.announces = false;
        f.vy = f64::from(self.rng.next_range(5) + 18);
        (f.y, f.widget_y) = (30.0, 30);
        f.vy_damp_timer = self.rng.next_range(10) as i32 + 45;
        (f.x, f.widget_x) = (x, x as i32);
        self.feeders.push(f);
        self.vt_play_drop();
    }

    /// A feeder baby guppy at `(x, y)` (`0x00546ef0`): a breeder's birth
    /// when feeder guppies are short.
    pub fn vt_add_feeder_baby(&mut self, x: i32, y: i32) {
        let mut b = Fish::new(x, y, &mut self.rng);
        b.announces = false;
        self.rng.next_range(5);
        self.feeders.push(b);
        self.play(0x108, Sound::Baby);
    }

    /// Put feeders back where a short absence left them (no draws beyond
    /// the constructor's).
    pub fn vt_restore_feeders(&mut self, feeders: &[(i32, i32)], carnivores: &[(i32, i32)]) {
        for &(x, y) in feeders {
            let mut f = Fish::new(x, y, &mut self.rng);
            f.announces = false;
            (f.x, f.y, f.widget_x, f.widget_y) = (f64::from(x), f64::from(y), x, y);
            self.feeders.push(f);
        }
        for &(x, y) in carnivores {
            let mut f = Fish::new_carnivore(x, y, &mut self.rng);
            f.announces = false;
            (f.x, f.y, f.widget_x, f.widget_y) = (f64::from(x), f64::from(y), x, y);
            self.feeder_carnivores.push(f);
        }
    }

    /// DROPFOOD for a feed-bar food.
    pub fn vt_play_drop(&mut self) {
        self.play(0x118, crate::sound::Sound::DropFood);
    }

    /// Unpause (`0x0053db80`): point B is drawn again.
    pub fn vt_unpause(&mut self) {
        self.vt_points();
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
