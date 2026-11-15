//! remaster: tank 6 on the board (`docs/remaster-port/tank6.md`): level
//! start, buying, the creatures' update, pearls, clicks and the dead-end
//! check. A child module of `board`. Only reached under `rules.remaster`
//! on tank 6.

use super::*;
use crate::fish::FishKind;
use crate::tank6::{self as t6, Act, Clip, Kind, Nut, PEARL_RIPE, PearlRef, T6Board, T6Fish, cfg};

/// The fish kind of a tank-6 creature.
pub fn fish_kind(k: Kind) -> FishKind {
    match k {
        Kind::Bubblefin => FishKind::Bubblefin,
        Kind::Coralback => FishKind::Coralback,
        Kind::BellConch => FishKind::BellConch,
    }
}

fn dist2(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (a.0 - b.0, a.1 - b.1);
    dx * dx + dy * dy
}

fn t6_of(f: &Fish) -> &T6Fish {
    f.t6.as_deref().expect("a tank-6 creature")
}

fn t6_mut(f: &mut Fish) -> &mut T6Fish {
    f.t6.as_deref_mut().expect("a tank-6 creature")
}

/// A creature's mouth (`Tank6.mouth`).
pub fn mouth_of(f: &Fish) -> (f64, f64) {
    t6::mouth(t6_of(f), f.x, f.y, f.facing)
}

/// A Coralback's pearl slot `slot` (`Tank6.pearl_point`).
pub fn pearl_point_of(f: &Fish, slot: usize) -> (f64, f64) {
    t6::pearl_point(t6_of(f), f.x, f.y, f.facing, slot)
}

/// `Tank6.steer`: speed steps toward (`tx`, `ty`) from the mouth, once
/// more than 2 ticks have passed since the last steer.
pub fn steer(f: &mut Fish, tx: f64, ty: f64) {
    if f.mode_timer <= 2 {
        return;
    }
    f.mode_timer = 0;
    let (sx, sy) = mouth_of(f);
    let (mut vx, mut vy) = (f.vx, f.vy);
    let fast = f.hunger < 301;
    let top = if fast { 4.0 } else { 3.0 };
    let stepx = if fast { 1.3 } else { 1.0 };
    if tx + 8.0 < sx {
        if -top < vx {
            vx -= stepx;
        }
    } else if sx < tx - 8.0 {
        if vx < top {
            vx += stepx;
        }
    } else if tx + 4.0 < sx {
        if -top < vx {
            vx -= 0.15;
        }
    } else if sx < tx - 4.0 {
        if vx < top {
            vx += 0.15;
        }
    } else if tx < sx {
        if -top < vx {
            vx -= 0.05;
        }
    } else if sx < tx && vx < top {
        vx += 0.05;
    }
    let topy = if fast { 3.0 } else { 2.0 };
    if ty + 6.0 < sy {
        if -topy < vy {
            vy -= 0.8;
        }
    } else if sy < ty - 6.0 {
        if vy < topy + 1.0 {
            vy += 1.0;
        }
    } else if ty < sy {
        if -topy < vy {
            vy -= 0.4;
        }
    } else if sy < ty && vy < topy + 1.0 {
        vy += 0.5;
    }
    f.vx = vx;
    f.vy = vy;
    if f.anim_frame < 5 {
        f.anim_frame += 1;
    }
}

impl Board {
    /// The tank-6 board state, made on first use (`Tank6.state`).
    pub fn t6_state(&mut self) -> &mut T6Board {
        self.t6.get_or_insert_with(Default::default)
    }

    /// `hint_once` for the tank-6 hint ids (100 and up). The text comes
    /// from the remaster's project ([`t6::install_texts`]).
    pub fn t6_hint_once(&mut self, id: i32) {
        let st = self.t6_state();
        if st.hints_shown.contains(&id) {
            return;
        }
        st.hints_shown.push(id);
        self.message.warning = false;
        self.message.text = t6::hint_text(id).to_string();
        self.message.flash = false;
        self.message.timer = 185;
        self.message.id = id;
    }

    /// `Tank6.make`: a creature from `new_fish` (6 draws, the next id)
    /// with its tank-6 stats; `bought` ones drop in from y 30.
    pub fn t6_make(&mut self, kind: Kind, x: i32, y: i32, bought: bool) -> Fish {
        let mut f = self.new_fish(x, y);
        f.kind = fish_kind(kind);
        f.announces = false;
        let mut t = T6Fish::new(kind);
        f.stage = if kind == Kind::Bubblefin { 0 } else { 2 };
        f.growth = 0;
        f.coin_interval = t6::ticks(cfg::COIN_S);
        f.coin_timer = 0;
        match kind {
            Kind::Bubblefin => {
                f.hunger = cfg::BUB_RESERVE + self.rng.next_range(200) as i32;
            }
            Kind::Coralback => {
                f.ceil_y = t6::CORAL_YMIN;
                f.hunger = cfg::CORAL_RESERVE + self.rng.next_range(200) as i32;
                let wait = t6::ticks(10.0) as u32;
                for pl in &mut t.pearls {
                    pl.p = -(self.rng.next_range(wait) as i32);
                }
            }
            Kind::BellConch => f.hunger = cfg::CONCH_RESERVE,
        }
        if bought {
            f.vy = f64::from(self.rng.next_range(5) + 18);
            f.y = 30.0;
            f.widget_y = 30;
            f.vy_damp_timer = self.rng.next_range(10) as i32 + 45;
        }
        f.t6 = Some(Box::new(t));
        f
    }

    /// `Tank6.spawn_bought`: a bought creature at a random x (2 draws, the
    /// y unused), added to the tank. Its index.
    pub fn t6_spawn_bought(&mut self, kind: Kind) -> usize {
        let x = self.rng.next_range(520) as i32 + 20;
        self.rng.next_u31();
        let f = self.t6_make(kind, x, 65, true);
        self.guppies.push(f);
        self.guppies.len() - 1
    }

    /// `start_level`, tank 6: two Bubblefin (medium from stage 2), only
    /// the Bubblefin bay unlocked, the stage's money and first wave.
    pub(super) fn start_tank6(&mut self) {
        for _ in 0..2 {
            let x = self.rng.next_range(520) as i32 + 20;
            let y = self.rng.next_range(265) as i32 + 105;
            let mut f = self.t6_make(Kind::Bubblefin, x, y, false);
            f.growth = 1;
            if self.level >= 2 {
                t6_mut(&mut f).g = 1;
                f.growth = cfg::BUB_MID;
            }
            self.guppies.push(f);
        }
        self.shop.lock_all();
        self.shop.reveal(Slot::Bubblefin, false);
        self.t6 = Some(Default::default());
        if self.level == 1 {
            self.t6_hint_once(100);
        }
        let st = (self.level.clamp(1, 5) - 1) as usize;
        self.wave_kind = t6::FIRST[st];
        self.wave_countdown = t6::FIRST_WAVE_TICKS[st];
        self.money = t6::START_MONEY[st];
    }

    /// Slots 12-14 (`_buy`): pay, then the creature drops in. A Coralback
    /// on 6-1 explains itself.
    pub(super) fn buy_t6(&mut self, slot: Slot, price: i32) -> bool {
        if !self.try_spend(price) {
            return false;
        }
        let kind = match slot {
            Slot::Bubblefin => Kind::Bubblefin,
            Slot::Coralback => Kind::Coralback,
            _ => Kind::BellConch,
        };
        self.t6_spawn_bought(kind);
        if slot == Slot::Coralback {
            if self.level < 2 {
                self.t6_hint_once(102);
            } else if self.tank == 6 {
                // `purchase_unlock(13)` on 6-2 and later.
                self.t6_hint_once(103);
            }
        }
        true
    }

    fn t6_index(&self, id: u64) -> Option<usize> {
        self.guppies.iter().position(|f| f.seq == id && !f.dead)
    }

    /// `Tank6._fish_by_id`: the creature with object id `id`, if in the tank.
    pub fn t6_fish_by_id(&self, id: u64) -> Option<&Fish> {
        self.t6_index(id).map(|i| &self.guppies[i])
    }

    /// `_kill_fish` for a creature: dead, its "starved" record and corpse.
    /// It stays in the list until its update ends.
    pub(crate) fn t6_kill(&mut self, i: usize) {
        let f = &mut self.guppies[i];
        if f.dead {
            return;
        }
        f.dead = true;
        let d = DeadFish::from_fish(f);
        let (x, y) = (f.x, f.y);
        self.log(Event::starved(d.kind, x, y));
        self.dead_fish.push(d);
        self.play(0x117, Sound::Die);
    }

    /// `Tank6.hunger` (Coralback, BellConch): starve, die at 0, the
    /// hungry hint, and below 700 seek food. True while seeking.
    pub(super) fn t6_hunger(&mut self, i: usize) -> bool {
        if !self.aliens_in() {
            // `_starve_step`: Taro's skip ticks, Brutal's extra point
            // (`pets_t6.rs`).
            self.t6_creature_starve_step(i);
            if self.guppies[i].hunger < -1000 {
                self.guppies[i].hunger = -1000;
            }
        }
        let f = &self.guppies[i];
        if f.hunger < 1 {
            self.t6_kill(i);
            return false;
        }
        let coral = f.kind == FishKind::Coralback;
        if f.hunger < 300 && self.message.timer < 1 {
            self.t6_hint_once(if coral { 108 } else { 109 });
        }
        if self.guppies[i].hunger < cfg::SEEK_BELOW {
            return if coral {
                self.t6_seek_coral(i)
            } else {
                self.t6_seek_conch(i)
            };
        }
        false
    }

    /// `_nearest_nutrient`: the nearest bubble free or already this
    /// creature's (index into the bubble list).
    pub fn t6_nearest_nutrient(&self, i: usize) -> Option<usize> {
        let f = &self.guppies[i];
        let m = mouth_of(f);
        let mut best = 1e12;
        let mut target = None;
        for (k, n) in self.t6.as_ref()?.nuts.iter().enumerate() {
            if n.claim != 0 && n.claim != f.seq {
                continue;
            }
            let d = dist2((n.x, n.y), m);
            if d < best {
                best = d;
                target = Some(k);
            }
        }
        target
    }

    /// `seek_coral`: claim the nearest bubble, steer to it, eat it within
    /// 16 px (+600 food, capped at 1100).
    pub fn t6_seek_coral(&mut self, i: usize) -> bool {
        let n = self.t6_nearest_nutrient(i);
        let me = self.guppies[i].seq;
        let st = self.t6_state();
        for (k, o) in st.nuts.iter_mut().enumerate() {
            if o.claim == me && Some(k) != n {
                o.claim = 0;
            }
        }
        let Some(k) = n else {
            return false;
        };
        st.nuts[k].claim = me;
        let (nx, ny) = (st.nuts[k].x, st.nuts[k].y);
        steer(&mut self.guppies[i], nx, ny);
        let m = mouth_of(&self.guppies[i]);
        if dist2(m, (nx, ny)).sqrt() < 16.0 {
            self.t6_state().nuts.remove(k);
            let f = &mut self.guppies[i];
            f.hunger = cfg::RESERVE_CAP_CORAL.min(f.hunger + cfg::NUTRIENT_FEED);
            let t = t6_mut(f);
            t.act = Act::Eat;
            t.act_t = 0;
            self.log(Event::at("t6_nutrient_eat", nx, ny));
        }
        true
    }

    /// `_pearl_target`: the BellConch's pearl, kept while still ripe,
    /// of its generation and free (or its own); else the nearest ripe
    /// free one.
    pub fn t6_pearl_target(&mut self, i: usize) -> Option<PearlRef> {
        let me = self.guppies[i].seq as i64;
        if let Some(tg) = t6_of(&self.guppies[i]).target {
            if let Some(c) = self.t6_fish_by_id(tg.cid)
                && c.kind == FishKind::Coralback
            {
                let pl = t6_of(c).pearls[tg.slot];
                if pl.generation == tg.generation
                    && pl.s == PEARL_RIPE
                    && (pl.claim == 0 || pl.claim == me)
                {
                    return Some(tg);
                }
            }
            t6_mut(&mut self.guppies[i]).target = None;
        }
        let m = mouth_of(&self.guppies[i]);
        let mut best = 1e12;
        let mut found = None;
        for c in self
            .guppies
            .iter()
            .filter(|c| c.kind == FishKind::Coralback && !c.dead)
        {
            for s in 0..3 {
                let pl = t6_of(c).pearls[s];
                if pl.s == PEARL_RIPE && pl.claim == 0 {
                    let d = dist2(pearl_point_of(c, s), m);
                    if d < best {
                        best = d;
                        found = Some(PearlRef {
                            cid: c.seq,
                            slot: s,
                            generation: pl.generation,
                        });
                    }
                }
            }
        }
        t6_mut(&mut self.guppies[i]).target = found;
        found
    }

    /// `seek_conch`: steer to the target pearl; within 20 px, claim it and
    /// start the bite. A busy BellConch counts as seeking.
    pub fn t6_seek_conch(&mut self, i: usize) -> bool {
        if t6_of(&self.guppies[i]).act != Act::None {
            return true;
        }
        let Some(tg) = self.t6_pearl_target(i) else {
            return false;
        };
        let Some(ci) = self.t6_index(tg.cid) else {
            return true;
        };
        let p = pearl_point_of(&self.guppies[ci], tg.slot);
        steer(&mut self.guppies[i], p.0, p.1);
        let me = self.guppies[i].seq as i64;
        if dist2(mouth_of(&self.guppies[i]), p).sqrt() < 20.0
            && t6_of(&self.guppies[i]).act == Act::None
            && t6::claim_pearl(
                &mut t6_mut(&mut self.guppies[ci]).pearls,
                tg.slot,
                tg.generation,
                me,
            )
        {
            let t = t6_mut(&mut self.guppies[i]);
            t.act = Act::Eat;
            t.act_t = 0;
            t.bite_slot = Some(tg);
        }
        true
    }

    /// `_reset_pearl`: the slot restarts empty, waiting 0-6 s (1 draw).
    pub fn t6_reset_pearl(&mut self, ci: usize, slot: usize) {
        let rng = &mut self.rng;
        let pl = &mut t6_mut(&mut self.guppies[ci]).pearls[slot];
        t6::reset_pearl(pl, |n| rng.next_range(n));
    }

    /// `Tank6.update_board`: bubbles drift and pop, pearls grow,
    /// BellConchs digest; stale pearl claims are released.
    pub fn t6_update_board(&mut self) {
        let life = t6::ticks(cfg::NUTRIENT_LIFE_S);
        let mut popped = Vec::new();
        let st = self.t6_state();
        st.nuts.retain_mut(|n| {
            n.age += 1;
            n.x += (f64::from(n.age) * 0.07 + n.id as f64).sin() * 0.25;
            if n.y > t6::NUTRIENT_CEIL {
                n.y -= 0.22;
            } else if n.y < t6::NUTRIENT_CEIL {
                n.y += 0.6;
            }
            if n.age > life {
                popped.push((n.x, n.y));
                return false;
            }
            true
        });
        for (x, y) in popped {
            self.log(Event::at("t6_nutrient_pop", x, y));
        }
        let order: Vec<u64> = self
            .guppies
            .iter()
            .filter(|f| matches!(f.kind, FishKind::Coralback | FishKind::BellConch))
            .map(|f| f.seq)
            .collect();
        for id in order {
            let Some(i) = self.t6_index(id) else { continue };
            if self.guppies[i].kind == FishKind::Coralback {
                self.t6_update_pearls(i);
            } else {
                self.t6_update_conch(i);
            }
        }
        for c in 0..self.guppies.len() {
            if self.guppies[c].kind != FishKind::Coralback {
                continue;
            }
            for s in 0..3 {
                let claim = t6_of(&self.guppies[c]).pearls[s].claim;
                if claim != 0 {
                    let biting = u64::try_from(claim)
                        .ok()
                        .and_then(|id| self.t6_fish_by_id(id))
                        .is_some_and(|h| h.kind == FishKind::BellConch && t6_of(h).act == Act::Eat);
                    if !biting {
                        t6_mut(&mut self.guppies[c]).pearls[s].claim = 0;
                    }
                }
            }
        }
    }

    /// `_update_pearls`: a Coralback with 250+ food grows its pearls: a
    /// wait, then 20-30 s of growth (1 draw), then ripe.
    pub fn t6_update_pearls(&mut self, i: usize) {
        let well_fed = self.guppies[i].hunger >= cfg::PEARL_MIN_RESERVE;
        // Taro's aura (`Tank6Pets.extra_tick`, `pets_t6.rs`).
        let boost = self.t6_extra_tick(i);
        let lo = t6::ticks(cfg::PEARL_LO_S);
        let span = t6::ticks(cfg::PEARL_HI_S - cfg::PEARL_LO_S).max(1) as u32;
        let id = self.guppies[i].seq;
        for s in 0..3 {
            let pl = t6_of(&self.guppies[i]).pearls[s];
            match pl.s {
                0 if well_fed => {
                    let p = pl.p + 1;
                    let (ns, np, need) = if p >= 0 {
                        (1, 0, lo + self.rng.next_range(span) as i32)
                    } else {
                        (0, p, pl.need)
                    };
                    let pl = &mut t6_mut(&mut self.guppies[i]).pearls[s];
                    (pl.s, pl.p, pl.need) = (ns, np, need);
                }
                1 if well_fed => {
                    let t = t6_mut(&mut self.guppies[i]);
                    t.pearls[s].p += 1 + boost;
                    if t.pearls[s].p >= t.pearls[s].need {
                        t.pearls[s].s = PEARL_RIPE;
                        if t.act == Act::None {
                            t.act = Act::Produce;
                            t.act_t = 0;
                        }
                        self.log(Event::new("t6_pearl_ripe").with("id", Val::I(id as i64)));
                    }
                }
                _ => {}
            }
        }
    }

    /// `_update_conch`: digestion counts down; 8 ticks into a bite the
    /// pearl is eaten (+450 food, capped at 1600; digestion starts if
    /// idle); 3 pearls and digestion done start a cluster.
    pub fn t6_update_conch(&mut self, i: usize) {
        let me = self.guppies[i].seq as i64;
        let t = t6_mut(&mut self.guppies[i]);
        if t.digest > 0 {
            t.digest -= 1;
        }
        if t.act == Act::Eat
            && let Some(bs) = t.bite_slot
            && t.act_t >= 8
        {
            t.bite_slot = None;
            if let Some(ci) = self.t6_index(bs.cid) {
                let pl = t6_of(&self.guppies[ci]).pearls[bs.slot];
                if pl.claim == me && pl.generation == bs.generation && pl.s == PEARL_RIPE {
                    self.t6_reset_pearl(ci, bs.slot);
                    let f = &mut self.guppies[i];
                    f.hunger = cfg::CONCH_CAP.min(f.hunger + cfg::CONCH_PEARL_FEED);
                    let (x, y) = (f.x, f.y);
                    let t = t6_mut(f);
                    t.eaten += 1;
                    if t.digest <= 0 {
                        t.digest = t6::ticks(cfg::CONCH_DIGEST_S);
                    }
                    self.log(Event::at("t6_pearl_eaten", x + 40.0, y + 40.0));
                }
            }
        }
        let t = t6_mut(&mut self.guppies[i]);
        if t.eaten >= cfg::CONCH_NEED && t.digest <= 0 && t.act == Act::None {
            t.eaten -= cfg::CONCH_NEED;
            t.act = Act::Produce;
            t.act_t = 0;
            t.fired = false;
        }
    }

    /// `_fire_events`: 9 ticks into the produce animation a Bubblefin
    /// blows a bubble 24 px in front of its centre, a BellConch spits a
    /// pearl cluster at its mouth. Once per animation.
    pub fn t6_fire_events(&mut self, i: usize) {
        let f = &self.guppies[i];
        let t = t6_of(f);
        if t.fired || t.act != Act::Produce || t.act_t < 9 {
            return;
        }
        let (kind, x, y, facing) = (t.kind, f.x, f.y, f.facing);
        let m = mouth_of(f);
        t6_mut(&mut self.guppies[i]).fired = true;
        match kind {
            Kind::Bubblefin => {
                let id = self.take_id();
                let side = if facing < 0.0 { -24.0 } else { 24.0 };
                self.t6_state().nuts.push(Nut {
                    id,
                    x: x + 40.0 + side,
                    y: y + 36.0,
                    age: 0,
                    claim: 0,
                });
                self.log(Event::at("t6_nutrient_made", x + 40.0, y + 40.0));
            }
            Kind::BellConch => {
                self.coins.push(Coin::new(
                    m.0 as i32 - 36,
                    m.1 as i32 - 20,
                    t6::CLUSTER_KIND,
                ));
                self.log(Event::at("t6_cluster", m.0, m.1));
            }
            Kind::Coralback => {}
        }
    }

    /// `Tank6.timed`: a medium or adult Bubblefin drops a silver or gold
    /// coin every 8 s (35 ticks while Meryl sings); an adult starts a
    /// bubble every 11 s once idle.
    pub fn t6_timed(&mut self, i: usize) {
        let song = self.song;
        let f = &mut self.guppies[i];
        let g = t6_of(f).g;
        if f.kind != FishKind::Bubblefin || g < 1 {
            return;
        }
        f.coin_timer += 1;
        // `_drop_thr`: the ported difficulties keep the interval.
        let thr = if song { 35 } else { f.coin_interval };
        if thr <= f.coin_timer {
            f.coin_timer = 0;
            let (x, y) = (f.widget_x + 5, f.widget_y + 10);
            self.coins.push(Coin::new(x, y, if g == 1 { 1 } else { 2 }));
        }
        let f = &mut self.guppies[i];
        let t = t6_mut(f);
        if g >= 2 {
            t.nut_cnt += 1 + t.boost_now;
            if t.nut_cnt >= t6::ticks(cfg::NUTRIENT_S) && t.act == Act::None {
                t.nut_cnt = 0;
                t.act = Act::Produce;
                t.act_t = 0;
                t.fired = false;
            }
        }
    }

    /// `_timed_drop` for a creature: Taro's aura (`Tank6Pets.extra_tick`,
    /// `pets_t6.rs`) for a Bubblefin (Coralbacks take theirs in
    /// `_update_pearls`), then `Tank6.timed`.
    pub fn t6_timed_drop(&mut self, i: usize) {
        if self.guppies[i].kind == FishKind::Bubblefin {
            let boost = self.t6_extra_tick(i);
            let f = &mut self.guppies[i];
            t6_mut(f).boost_now = boost;
            f.coin_timer += boost;
        }
        self.t6_timed(i);
    }

    /// `bub_growth`: medium at 4 food points, adult at 10. The first adult
    /// unlocks the food upgrades and the Coralback.
    pub fn t6_bub_growth(&mut self, i: usize) {
        let f = &mut self.guppies[i];
        let growth = f.growth;
        let t = t6_mut(f);
        let need = if t.g == 1 {
            cfg::BUB_ADULT
        } else {
            cfg::BUB_MID
        };
        if t.g >= 2 || growth < need {
            return;
        }
        t.g += 1;
        let g = t.g;
        f.pulse_timer = 10;
        let (x, y) = (f.x, f.y);
        self.log(Event::at("grew", x, y).with("stage", Val::I(i64::from(g + 1))));
        if g == 2 && !self.t6_state().first_adult {
            self.t6_state().first_adult = true;
            for s in [Slot::FoodQuality, Slot::FoodQuantity, Slot::Coralback] {
                self.shop.reveal(s, true);
            }
            self.t6_hint_once(101);
        }
    }

    /// `Tank6.animate`: turns, the clip for the current action or hunger,
    /// the eat flash starting a Bubblefin's eat clip, the produce event,
    /// then the frame.
    pub fn t6_animate(&mut self, i: usize) {
        {
            let f = &mut self.guppies[i];
            let (vx, hunger) = (f.vx, f.hunger);
            let facing = f.facing;
            let t = f.t6.as_deref_mut().expect("tank-6 creature");
            if t.clip != Clip::Turn {
                if facing < 0.0 && vx > 0.25 {
                    t.set_clip(Clip::Turn);
                    t.turn_dir = 1;
                } else if facing > 0.0 && vx < -0.25 {
                    t.set_clip(Clip::Turn);
                    t.turn_dir = -1;
                }
            }
            let want = t.wanted_clip(hunger);
            if want != t.clip {
                t.set_clip(want);
            }
            t.anim_t += 1;
            if f.eat_timer > 0 {
                f.eat_timer -= 1;
                let t = t6_mut(f);
                if t.kind == Kind::Bubblefin && t.act == Act::None && t.clip != Clip::Turn {
                    t.act = Act::Eat;
                    t.act_t = 0;
                }
            }
            let t = t6_mut(f);
            if t.act != Act::None {
                t.act_t += 1;
            }
        }
        self.t6_fire_events(i);
        let f = &mut self.guppies[i];
        let mut facing = f.facing;
        let t = f.t6.as_deref_mut().expect("tank-6 creature");
        let cl = &t6::geometry().of(t.kind).clips[t.clip as usize];
        let n = cl.frames.len();
        let mut idx = (f64::from(t.anim_t) * cl.fps * 28.0 / 1000.0) as usize;
        if cl.looped {
            idx %= n;
        } else if idx >= n {
            idx = n - 1;
            t.clip_done(&mut facing);
        }
        let mut fr = cl.frames[idx];
        if t.clip == Clip::Turn && t.turn_dir < 0 {
            fr = cl.frames[n - 1 - idx];
        }
        t.fi = fr;
        f.facing = facing;
        f.cel = fr % 10;
        if f.pulse_timer > 0 {
            f.pulse_timer -= 1;
        }
    }

    /// A Bubblefin's hunger (the guppy's `_hunger_slot82` path): starve,
    /// chase and eat food; a meal runs `bub_growth`. True while chasing.
    fn t6_bub_hunger(&mut self, i: usize, env: FishEnv) -> bool {
        if !env.has_aliens {
            // `_starve_step` (Taro's skip ticks, Brutal's extra point;
            // `pets_t6.rs`) in place of the guppy path's one point.
            let own = i32::from(self.guppies[i].link_11c == -1);
            let d = self.t6_starve_delta(i) + own;
            self.guppies[i].hunger += d;
        }
        let growth = self.guppies[i].growth;
        let mut new_dead = Vec::new();
        let chasing = {
            let mut w = World {
                foods: &mut self.foods,
                coins: &mut self.coins,
                rng: &mut self.rng,
                global: &mut self.global_rng,
                clock: self.clock,
                sample_last: &mut self.sample_last,
                sample_stamps: &mut self.sample_stamps,
                sounds: &mut self.sounds,
                events: &mut self.events,
                stage_ups: &mut Vec::new(),
                message: &mut self.message,
                hints: &mut self.hints,
                tutorial: self.tutorial,
                dead_fish: &mut new_dead,
                guppies: &[],
                eaten: &mut Vec::new(),
                larvae: &[],
                larvae_eaten: &mut Vec::new(),
                potions: &mut Vec::new(),
                star_hints: false,
                shots: &mut self.shots,
                artifacts: &mut self.artifacts,
                song: self.song,
                shelter: None,
                lure: None,
                fed: false,
                potion_kills: 0,
                babies: &mut Vec::new(),
                remaster: true,
            };
            let c = self.guppies[i].hunger_only(env, &mut w);
            self.fed |= w.fed;
            c
        };
        self.dead_fish.append(&mut new_dead);
        if self.guppies[i].growth != growth {
            self.t6_bub_growth(i);
        }
        chasing
    }

    /// One tank-6 creature's update (the remaster's `update_fish` with
    /// its tank-6 branches): hunger and seeking, the swim modes, the
    /// timed drop, damping and bounds, `Tank6.animate`, the move.
    pub(super) fn update_t6_fish(&mut self, i: usize) {
        let env = self.fish_env();
        let seq = self.guppies[i].seq;
        let (fade, up) = {
            let f = &mut self.guppies[i];
            if f.missile.is_some() {
                f.crosshair = (f.crosshair + 1) % 20;
            }
            f.prev = (f.x, f.y);
            // remaster: C25, the flash from the hunger this update starts with.
            let (mut fade, mut up) = (f.fade, f.fade_to_hungry);
            crate::fish::hunger_flash(&mut f.hunger_prev, f.hunger, &mut fade, &mut up);
            f.pre_update();
            (fade, up)
        };
        let seeking = if self.guppies[i].kind == FishKind::Bubblefin {
            self.t6_bub_hunger(i, env)
        } else {
            self.t6_hunger(i)
        };
        {
            let f = &mut self.guppies[i];
            if !seeking {
                f.swim_modes(&mut self.rng, &mut self.global_rng);
            }
            f.mode_timer += 1;
            f.reroll_timer += 1;
            if f.reroll_timer > 20 {
                f.reroll_timer = 0;
                if self.rng.next_range(10) == 0 {
                    f.mode = self.rng.next_range(9) as i32 + 1;
                }
            }
        }
        if !env.has_aliens {
            self.t6_timed_drop(i);
        }
        {
            let f = &mut self.guppies[i];
            f.damping_timers();
            f.drift_by_vx_bucket();
            if f.floor_y <= 320 {
                f.y -= 0.25;
            }
            f.clamp_and_bubbles(&mut self.rng, true);
            f.edge_steer();
        }
        self.t6_animate(i);
        let f = &mut self.guppies[i];
        f.x += f.vx / f.divisor;
        f.y += f.vy / f.divisor;
        f.widget_x = f.x as i32;
        f.widget_y = f.y as i32;
        (f.fade, f.fade_to_hungry) = (fade, up);
        // The creature's own death: out of the tank (its corpse is in).
        if let Some(j) = self.guppies.iter().position(|f| f.seq == seq)
            && self.guppies[j].dead
        {
            let f = self.guppies.remove(j);
            self.release_missile(f.missile);
        }
    }

    /// `Tank6.click_pearl`: the nearest grown pearl within 11 px (+`slop`)
    /// of a point 8 px above its slot takes the click; a ripe free one is
    /// harvested for $400 and its slot restarts.
    pub fn t6_click_pearl(&mut self, x: i32, y: i32, slop: i32) -> bool {
        let click = (f64::from(x), f64::from(y));
        let mut best: Option<(usize, usize)> = None;
        let mut best_d = 1e12;
        for (ci, c) in self.guppies.iter().enumerate() {
            if c.kind != FishKind::Coralback || c.dead {
                continue;
            }
            for s in 0..3 {
                if t6_of(c).pearls[s].s == 0 {
                    continue;
                }
                let p = pearl_point_of(c, s);
                let d = dist2((p.0, p.1 - 8.0), click).sqrt();
                if d <= 11.0 + f64::from(slop) && d < best_d {
                    best_d = d;
                    best = Some((ci, s));
                }
            }
        }
        let Some((ci, s)) = best else {
            return false;
        };
        let generation = t6_of(&self.guppies[ci]).pearls[s].generation;
        if t6::claim_pearl(&mut t6_mut(&mut self.guppies[ci]).pearls, s, generation, -1) {
            let p = pearl_point_of(&self.guppies[ci], s);
            self.money = (self.money + cfg::PEARL_VALUE).min(9_999_999);
            self.note_earned(cfg::PEARL_VALUE);
            self.t6_reset_pearl(ci, s);
            self.log(
                Event::at("t6_harvest", p.0, p.1 - 8.0)
                    .with("value", Val::I(i64::from(cfg::PEARL_VALUE))),
            );
        }
        true
    }

    /// `Tank6.dead_end`: no Bubblefin, no money for one (coins on their
    /// way count), no bubble afloat and no pearl ripe or growing.
    pub fn t6_dead_end(&self) -> bool {
        let others = !self.carnivores.is_empty()
            || !self.breeders.is_empty()
            || !self.ultravores.is_empty()
            || !self.beetlemunchers.is_empty()
            || !self.starcatchers.is_empty()
            || !self.guppycrunchers.is_empty();
        let mut any = others;
        for f in &self.guppies {
            if f.kind == FishKind::Bubblefin {
                return false;
            }
            any = true;
        }
        if !any {
            return true;
        }
        let bub = Shop::adventure(6, 1).price[Slot::Bubblefin as usize];
        if self.money + self.pending_coin_value() >= bub {
            return false;
        }
        if self.t6.as_ref().is_some_and(|s| !s.nuts.is_empty()) {
            return false;
        }
        for c in self
            .guppies
            .iter()
            .filter(|c| c.kind == FishKind::Coralback)
        {
            for pl in &t6_of(c).pearls {
                if pl.s == PEARL_RIPE || (pl.s == 1 && c.hunger >= cfg::PEARL_MIN_RESERVE) {
                    return false;
                }
            }
        }
        true
    }

    // ---- single-step hooks (cause C10) for the remaster's tank-6 tests.

    /// `Tank6.hunger` alone on creature `i`, with its death handled.
    pub fn t6_hunger_only(&mut self, i: usize) -> bool {
        let r = if self.guppies[i].kind == FishKind::Bubblefin {
            let env = self.fish_env();
            self.t6_bub_hunger(i, env)
        } else {
            self.t6_hunger(i)
        };
        self.t6_remove_dead();
        r
    }

    /// `Tank6.timed` alone.
    pub fn t6_timed_only(&mut self, i: usize) {
        self.t6_timed(i);
        self.stamp_new();
    }

    /// `Tank6.animate` alone.
    pub fn t6_animate_only(&mut self, i: usize) {
        self.t6_animate(i);
        self.stamp_new();
    }

    /// `_fire_events` alone.
    pub fn t6_fire_events_only(&mut self, i: usize) {
        self.t6_fire_events(i);
        self.stamp_new();
    }

    /// `Tank6.update_board` alone.
    pub fn t6_update_board_only(&mut self) {
        self.t6_update_board();
        self.stamp_new();
    }

    /// `_feed` alone on Bubblefin `i` (then its `bub_growth`).
    pub fn t6_feed_only(&mut self, i: usize, food: &Food) {
        let growth = self.guppies[i].growth;
        let mut w = World {
            foods: &mut Vec::new(),
            coins: &mut self.coins,
            rng: &mut self.rng,
            global: &mut self.global_rng,
            clock: self.clock,
            sample_last: &mut self.sample_last,
            sample_stamps: &mut self.sample_stamps,
            sounds: &mut self.sounds,
            events: &mut self.events,
            stage_ups: &mut Vec::new(),
            message: &mut self.message,
            hints: &mut self.hints,
            tutorial: self.tutorial,
            dead_fish: &mut Vec::new(),
            guppies: &[],
            eaten: &mut Vec::new(),
            larvae: &[],
            larvae_eaten: &mut Vec::new(),
            potions: &mut Vec::new(),
            star_hints: false,
            shots: &mut self.shots,
            artifacts: &mut self.artifacts,
            song: self.song,
            shelter: None,
            lure: None,
            fed: false,
            potion_kills: 0,
            babies: &mut Vec::new(),
            remaster: true,
        };
        self.guppies[i].feed_only(food, &mut w);
        if self.guppies[i].growth != growth {
            self.t6_bub_growth(i);
        }
    }

    /// Drop the creatures that died (their corpses are in already).
    pub fn t6_remove_dead(&mut self) {
        let dead: Vec<Option<u32>> = self
            .guppies
            .iter()
            .filter(|f| f.dead && f.t6.is_some())
            .map(|f| f.missile)
            .collect();
        self.guppies.retain(|f| !(f.dead && f.t6.is_some()));
        for m in dead {
            self.release_missile(m);
        }
    }
}
