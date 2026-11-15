//! remaster: the tank-6 pets, ids 24-28 (the remaster's `Tank6Pets`;
//! docs/remaster-port/tank6-jaw-pets.md §3). A child module of `board`.
//!
//! - **Momo** (24) carries up to two leftover pellets or nutrient bubbles
//!   to the hungriest fish or Coralback.
//! - **Iris** (25) marks the nearest alien: its next 4 player clicks do
//!   ×1.2 damage; every 9 s she may drop a diamond.
//! - **Taro** (26) pulses; fish within 120 px starve 20 % slower and
//!   produce 30 % faster.
//! - **Riff** (27) slows aliens within 150 px to 80 % and paralyses one he
//!   strikes for 2 s.
//! - **Puck** (28) walks the floor, throws stun traps and wears a dead
//!   alien's core as a shell that fights (bite, missile, sniper), feeds
//!   (mender) or collects coins (vacuum).
//!
//! They swim like fish (the remaster's `update_fish` with their own engage
//! and animation), so [`T6Pet`] carries a fish's movement fields.

use super::*;
use crate::fish::FishKind;
use crate::t6_assets;
use crate::t6_world::{Core, Held, Trap, V2, fish_center, ticks};
use crate::tank6::{Act, Nut};

pub const MOMO: i32 = 24;
pub const IRIS: i32 = 25;
pub const TARO: i32 = 26;
pub const RIFF: i32 = 27;
pub const PUCK: i32 = 28;
/// The pets' sheet keys (`KEYS`).
pub const KEYS: [(i32, &str); 5] = [
    (MOMO, "momo"),
    (IRIS, "iris"),
    (TARO, "taro"),
    (RIFF, "riff"),
    (PUCK, "puck"),
];

/// Tuning (`Tank6Pets.CFG`).
pub mod cfg {
    pub const MOMO_CAP: usize = 2;
    pub const MOMO_GIVE_S: f64 = 2.0;
    pub const MOMO_HUNGRY: i32 = 500;
    pub const IRIS_CD_S: f64 = 20.0;
    pub const IRIS_SHOTS: i32 = 4;
    pub const IRIS_MULT: f64 = 1.2;
    pub const IRIS_FLIGHT: i32 = 12;
    pub const IRIS_GEM_S: f64 = 9.0;
    pub const IRIS_GEM_PCT: u32 = 35;
    pub const TARO_RADIUS: f64 = 120.0;
    pub const TARO_EVERY: u32 = 5;
    pub const TARO_BOOST: f64 = 0.3;
    pub const RIFF_CD_S: f64 = 12.0;
    pub const RIFF_SLOW: f64 = 0.8;
    pub const RIFF_STUN_S: f64 = 2.0;
    pub const RIFF_WIND: i32 = 8;
    pub const RIFF_AURA: f64 = 150.0;
    pub const RIFF_REACH: f64 = 70.0;
    pub const CORE_LIFE_S: f64 = 25.0;
    pub const SHELL_S: f64 = 15.0;
    pub const BITE_DMG: i32 = 12;
    pub const MISSILE_DMG: i32 = 9;
    pub const SNIPER_DMG: i32 = 28;
    pub const MENDER_FOOD: i32 = 80;
    pub const VACUUM_R: f64 = 200.0;
    pub const TRAP_CD_S: f64 = 10.0;
    pub const TRAP_LIFE_S: f64 = 9.0;
    pub const TRAP_MAX: usize = 2;
    pub const TRAP_R: f64 = 45.0;
    pub const TRAP_STUN_S: f64 = 3.0;
    pub const TRAP_DMG: i32 = 15;
}

/// `is_new`: ids 24-28.
pub fn is_new(id: i32) -> bool {
    (MOMO..=PUCK).contains(&id)
}

/// The sheet key of pet `id`.
pub fn key(id: i32) -> &'static str {
    KEYS.iter().find(|k| k.0 == id).map_or("", |k| k.1)
}

/// A tank-6 pet (`kind` "t6pet"): a fish's movement fields plus its
/// ability state, in the remaster's names.
#[derive(Debug, Clone, PartialEq)]
pub struct T6Pet {
    pub id: u64,
    /// The pet id (24-28).
    pub pet: i32,
    pub x: f64,
    pub y: f64,
    pub ix: i32,
    pub iy: i32,
    pub vx: f64,
    pub vy: f64,
    pub face: f64,
    pub dir: i32,
    pub xmin: i32,
    pub xmax: i32,
    pub ymin: i32,
    pub ymax: i32,
    pub t1: i32,
    pub t2: i32,
    pub swim: i32,
    pub eat: i32,
    pub imp_v: i32,
    pub imp_h: i32,
    pub imp_c: i32,
    pub imp_val: f64,
    pub col: i32,
    pub rt: i32,
    pub div: f64,
    pub reserve: i32,
    pub thresh: i32,
    pub state: i32,
    pub drop_thr: i32,
    pub stage: i32,
    /// `move`, `turn`, `ability` or `secondary`.
    pub clip: &'static str,
    pub fi: i32,
    pub anim_t: i32,
    pub turn_dir: i32,
    /// The action playing (`""`, `take`, `give`, `cast`, `pulse`,
    /// `strike`, `pickup`, `throw`).
    pub act: &'static str,
    pub act_t: i32,
    pub cd: i32,
    pub held: Vec<Held>,
    /// The id of the alien (Iris, Riff) aimed at.
    pub target: u64,
    pub fired: bool,
    pub pulse_t: i32,
    pub carry: bool,
    pub c1ac: i32,
    pub morph_cd: i32,
    /// Iris's diamond roll clock.
    pub gem_t: i32,
    /// Puck: shell time left, its core's alien type, hit cooldown, trap
    /// cooldown (`None` until first counted: 5 s) and the carried core.
    pub shell_t: i32,
    pub shell: i32,
    pub hit_cd: i32,
    pub tcd: Option<i32>,
    pub carry_kind: i32,
    /// Made by Presto (the flagged pet a Presto pick replaces).
    pub presto: bool,
}

/// A tank-6 pet's widget size (`w`, `h`).
pub const SIZE: i32 = 80;

/// `_food_eater`: the fish kinds Momo hands pellets to and Puck's mender
/// shell feeds (guppies, Breeders, Bubblefins; [`Board::t6_eaters`]).
pub fn food_eater(kind: &str) -> bool {
    matches!(kind, "fish" | "breeder" | "t6bub")
}

impl T6Pet {
    /// The remaster's object kind for these pets.
    pub fn kind(&self) -> &'static str {
        "t6pet"
    }

    /// The 80-px body centre (`_center`).
    pub fn center(&self) -> V2 {
        V2::new(self.x + 40.0, self.y + 40.0)
    }
}

/// `steer`: every third tick, fixed steps toward (`tx`, `ty`), up to
/// `top`; Puck only steers sideways unless shelled.
pub fn steer(p: &mut T6Pet, tx: f64, ty: f64, top: f64) {
    if p.t1 <= 2 {
        return;
    }
    p.t1 = 0;
    let c = p.center();
    let (cx, cy) = (c.xf(), c.yf());
    let (mut vx, mut vy) = (p.vx, p.vy);
    if tx + 8.0 < cx {
        if -top < vx {
            vx -= 1.8;
        }
    } else if cx < tx - 8.0 {
        if vx < top {
            vx += 1.8;
        }
    } else if tx + 3.0 < cx {
        if -top < vx {
            vx -= 0.15;
        }
    } else if cx < tx - 3.0 && vx < top {
        vx += 0.15;
    }
    if p.pet != PUCK || p.shell_t > 0 {
        if ty + 6.0 < cy {
            if -top < vy {
                vy -= 1.5;
            }
        } else if cy < ty - 6.0 {
            if vy < top {
                vy += 1.5;
            }
        } else if ty < cy {
            if -top < vy {
                vy -= 0.3;
            }
        } else if cy < ty && vy < top {
            vy += 0.4;
        }
    }
    p.vx = vx;
    p.vy = vy;
    if p.swim < 5 {
        p.swim += 1;
    }
}

/// `shell_mode`: what a core of alien type `kind` does as Puck's shell.
pub fn shell_mode(kind: i32) -> &'static str {
    match kind {
        5 => "missile",
        6 => "sniper",
        7 => "mender",
        28 => "vacuum",
        _ => "bite",
    }
}

/// `clip_name`: the clip an action plays.
pub fn clip_name(clip: &str, act: &str) -> &'static str {
    if clip == "turn" {
        return "turn";
    }
    match act {
        "" => "move",
        "cast" | "pulse" | "strike" | "take" | "pickup" => "ability",
        "give" | "stash" | "throw" => "secondary",
        _ => "move",
    }
}

/// `_frames_of`: pet `pet`'s clip for a clip role (`ability`,
/// `secondary`, `idle` map to each pet's own sheet clip).
pub fn frames_of(pet: i32, clip: &str) -> Option<&'static t6_assets::PetClip> {
    let g = t6_assets::geo()?.pet(key(pet))?;
    let named = match (pet, clip) {
        (MOMO, "ability") => "take",
        (MOMO, "secondary") => "give",
        (IRIS, "ability") => "cast",
        (TARO, "ability") => "pulse",
        (RIFF, "ability") => "strike",
        (IRIS | TARO | RIFF, "secondary") => "recover",
        (PUCK, "ability") => "pickup",
        (PUCK, "secondary") => "stash",
        (PUCK, "idle") => "cashout",
        _ => clip,
    };
    g.clip(named)
        .or_else(|| if clip == "move" { g.clip("move") } else { None })
}

/// `Tank6Pets.animate`: a turn when the swim direction flips, then the
/// action's clip; a finished turn flips the facing.
pub fn animate(p: &mut T6Pet) {
    let vx = p.vx;
    if p.clip != "turn" {
        if p.face < 0.0 && vx > 0.25 {
            p.clip = "turn";
            p.turn_dir = 1;
            p.anim_t = 0;
        } else if p.face > 0.0 && vx < -0.25 {
            p.clip = "turn";
            p.turn_dir = -1;
            p.anim_t = 0;
        }
    }
    let want = clip_name(p.clip, p.act);
    if p.clip != want && p.clip != "turn" {
        p.clip = want;
        p.anim_t = 0;
    }
    p.anim_t += 1;
    let Some(cl) = frames_of(p.pet, p.clip) else {
        if p.rt > 0 {
            p.rt -= 1;
        }
        return;
    };
    let n = cl.frames.len().max(1) as i32;
    let mut idx = (f64::from(p.anim_t) * cl.fps * 0.028) as i32;
    if cl.looping {
        idx %= n;
    } else if idx >= n {
        idx = n - 1;
        if p.clip == "turn" {
            p.face = if p.turn_dir > 0 { 1.0 } else { -1.0 };
            p.turn_dir = 0;
            p.clip = "move";
            p.anim_t = 0;
        }
    }
    let mut fr = cl.frames.get(idx as usize).copied().unwrap_or(0);
    if p.clip == "turn" && p.turn_dir < 0 {
        fr = cl.frames[(n - 1 - idx) as usize];
    }
    p.fi = fr;
    p.col = fr % 10;
    if p.rt > 0 {
        p.rt -= 1;
    }
}

/// `socket`: an attachment point of the current frame (`index` picks one
/// of several), mirrored when facing right (not while turning); the
/// centre for an unknown socket.
pub fn socket(p: &T6Pet, name: &str, index: i32) -> V2 {
    let pt = t6_assets::geo()
        .and_then(|g| g.pet(key(p.pet)))
        .and_then(|g| g.sockets.get(p.fi.max(0) as usize))
        .and_then(|sk| sk.iter().find(|(k, _)| k == name))
        .map(|(_, s)| match s {
            t6_assets::Socket::One(pt) => *pt,
            t6_assets::Socket::Many(v) => {
                let i = if index >= 0 { index as usize } else { 0 };
                v.get(i).copied().unwrap_or((160.0, 160.0))
            }
        })
        .unwrap_or((160.0, 160.0));
    let lx = if p.face > 0.0 && p.clip != "turn" {
        320.0 - pt.0
    } else {
        pt.0
    };
    V2::new(
        p.x + 40.0 + (lx - 160.0) * 0.25,
        p.y + 40.0 + (pt.1 - 160.0) * 0.25,
    )
}

/// An alien a pet can aim at: one of `Board::aliens`, or Cyrax.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Foe {
    Alien(usize),
    Boss,
}

/// A fish that eats pellets (`_food_eater`: guppies, Breeders,
/// Bubblefins).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Eater {
    /// `guppies[i]`: a guppy or a Bubblefin.
    Guppy(usize),
    Breeder(usize),
    /// `guppies[i]`, a Coralback (fed nutrient bubbles).
    Creature(usize),
}

impl Board {
    /// The alien behind `f`.
    pub fn foe(&self, f: Foe) -> &Alien {
        match f {
            Foe::Alien(i) => &self.aliens[i],
            Foe::Boss => self.boss.as_ref().expect("the boss"),
        }
    }

    pub fn foe_mut(&mut self, f: Foe) -> &mut Alien {
        match f {
            Foe::Alien(i) => &mut self.aliens[i],
            Foe::Boss => self.boss.as_mut().expect("the boss"),
        }
    }

    /// `_foes`: the aliens, then Cyrax.
    pub fn t6_foes(&self) -> Vec<Foe> {
        let mut v: Vec<Foe> = (0..self.aliens.len()).map(Foe::Alien).collect();
        if self.boss.is_some() {
            v.push(Foe::Boss);
        }
        v
    }

    /// The object id a pet aims at alien `f` by (a tag if it has none).
    fn foe_id(&mut self, f: Foe) -> u64 {
        if self.foe(f).t6.id == 0 {
            let tag = self.t6w.tag();
            self.foe_mut(f).t6.id = tag;
        }
        self.foe(f).t6.id
    }

    /// An alien's 160-px centre.
    fn foe_center(&self, f: Foe) -> V2 {
        let a = self.foe(f);
        V2::new(a.x + 80.0, a.y + 80.0)
    }

    /// remaster: on tank 6 an alien takes the next object id; a Jaw gets
    /// its skill state (`new_alien`, `Tank6Jaw.init`).
    pub(super) fn t6_new_alien(&mut self, a: &mut Alien) {
        if self.tank == 6 {
            a.t6.id = self.take_id();
        }
        if a.kind == crate::abyss_jaw::KIND {
            a.t6.jaw = Some(Box::new(crate::abyss_jaw::JawState::new(self.brutal())));
        }
    }

    /// `Tank6Pets.make`: pet `id` at (`x`, `y`) (y clamped to 110..300;
    /// Puck on the floor at 358), with a fish's six draws; not added.
    pub fn t6_make_pet(&mut self, id: i32, x: i32, y: i32) -> T6Pet {
        let y = y.clamp(110, 300);
        self.stamp_new();
        self.next_seq += 1;
        let oid = self.next_seq;
        let r = &mut self.rng;
        let left = r.next_u31() & 1 == 0;
        let _div = r.next_range(3);
        let _reserve = r.next_range(200);
        let thresh = r.next_range(3) as i32 + 4;
        let state = r.next_range(10) as i32;
        let drop_thr = r.next_range(200) as i32 + 150;
        let mut p = T6Pet {
            id: oid,
            pet: id,
            x: f64::from(x),
            y: f64::from(y),
            ix: x,
            iy: y,
            vx: if left { -0.1 } else { 0.0 },
            vy: -0.5,
            face: if left { -1.0 } else { 1.0 },
            dir: 1,
            xmin: 10,
            xmax: 540,
            ymin: 95,
            ymax: 370,
            t1: 40,
            t2: 0,
            swim: 0,
            eat: 0,
            imp_v: 0,
            imp_h: 0,
            imp_c: 0,
            imp_val: 0.0,
            col: 0,
            rt: 0,
            div: 1.1,
            reserve: 9999,
            thresh,
            state,
            drop_thr,
            stage: 2,
            clip: "move",
            fi: 0,
            anim_t: 0,
            turn_dir: 0,
            act: "",
            act_t: 0,
            cd: ticks(3.0),
            held: Vec::new(),
            target: 0,
            fired: false,
            pulse_t: 0,
            carry: false,
            c1ac: 0,
            morph_cd: 0,
            gem_t: 0,
            shell_t: 0,
            shell: 0,
            hit_cd: 0,
            tcd: None,
            carry_kind: 0,
            presto: false,
        };
        if id == PUCK {
            (p.ymin, p.ymax) = (358, 358);
            (p.y, p.iy) = (358.0, 358);
            p.vy = 0.0;
        }
        p
    }

    /// `spawn_pet` for a tank-6 pet: the two position draws, then the pet
    /// (no shadow). Its index in `t6.pets`.
    pub fn t6_spawn_pet(&mut self, id: i32) -> usize {
        let x = self.rng.next_range(265) as i32 + 105;
        let y = self.rng.next_range(520) as i32 + 20;
        let p = self.t6_make_pet(id, x, y);
        self.t6w.pets.push(p);
        self.t6w.pets.len() - 1
    }

    /// `by_id`: the tank-6 pets with pet id `id`.
    pub fn t6_pets_by_id(&self, id: i32) -> Vec<usize> {
        (0..self.t6w.pets.len())
            .filter(|&k| self.t6w.pets[k].pet == id)
            .collect()
    }

    /// `release`: a pet swapped out (or lost) gives back what it carries:
    /// pellets drop at its middle, bubbles float again; Puck drops its core.
    pub fn t6_release(&mut self, k: usize) {
        let held = std::mem::take(&mut self.t6w.pets[k].held);
        let (px, py) = (self.t6w.pets[k].x, self.t6w.pets[k].y);
        for h in held {
            match h {
                Held::Nutrient => {
                    self.stamp_new();
                    self.next_seq += 1;
                    let id = self.next_seq;
                    self.t6_state().nuts.push(Nut {
                        id,
                        x: px + 40.0,
                        y: py + 40.0,
                        age: 0,
                        claim: 0,
                    });
                }
                Held::Food(mut fd) => {
                    fd.x = px + 20.0;
                    fd.y = py + 40.0;
                    fd.widget_x = fd.x as i32;
                    fd.widget_y = fd.y as i32;
                    fd.delay = 0;
                    self.foods.push(fd);
                }
            }
        }
        let p = &mut self.t6w.pets[k];
        if p.pet == PUCK && p.carry {
            p.carry = false;
        }
        p.target = 0;
    }

    /// `_lose_pet` for a tank-6 pet: it leaves, the loss is recorded.
    pub fn t6_lose_pet(&mut self, k: usize) {
        self.lose_pet(6, k, true);
    }

    /// The pellet eaters in the remaster's fish order.
    pub fn t6_eaters(&self) -> Vec<Eater> {
        // Coralbacks and BellConchs eat no pellets.
        let mut v: Vec<Eater> = (0..self.guppies.len())
            .filter(|&i| {
                let f = &self.guppies[i];
                !f.dead && !matches!(f.kind, FishKind::Coralback | FishKind::BellConch)
            })
            .map(Eater::Guppy)
            .collect();
        v.extend((0..self.breeders.len()).map(Eater::Breeder));
        v
    }

    /// An eater's (reserve, eat timer, centre, top-left).
    fn eater(&self, e: Eater) -> (i32, i32, V2, (f64, f64)) {
        let (r, eat, x, y) = match e {
            Eater::Guppy(i) | Eater::Creature(i) => {
                let f = &self.guppies[i];
                (f.hunger, f.eat_timer, f.x, f.y)
            }
            Eater::Breeder(i) => {
                let f = &self.breeders[i];
                (f.hunger, f.eat_timer, f.x, f.y)
            }
        };
        (r, eat, V2::new(x + 40.0, y + 40.0), (x, y))
    }

    fn eater_reserve_mut(&mut self, e: Eater) -> &mut i32 {
        match e {
            Eater::Guppy(i) | Eater::Creature(i) => &mut self.guppies[i].hunger,
            Eater::Breeder(i) => &mut self.breeders[i].hunger,
        }
    }

    /// `_hungriest`: the idle eater under 500 reserve with the lowest
    /// reserve (distance breaks near-ties).
    pub fn t6_hungriest(&self, from: V2) -> Option<Eater> {
        let mut best = 1e12;
        let mut t = None;
        for e in self.t6_eaters() {
            let (r, eat, c, _) = self.eater(e);
            if r < cfg::MOMO_HUNGRY && eat == 0 {
                let d = f64::from(r) * 400.0 + c.distance_squared_to(from) * 0.05;
                if d < best {
                    best = d;
                    t = Some(e);
                }
            }
        }
        t
    }

    /// `_leftover`: the pellet nearest pet `k` that Momo may take.
    pub fn t6_leftover(&self, k: usize) -> Option<usize> {
        let any_hungry = self.t6_eaters().into_iter().any(|e| self.eater(e).0 < 500);
        let pc = self.t6w.pets[k].center();
        let eaters: Vec<(i32, V2)> = self
            .guppies
            .iter()
            .chain(&self.breeders)
            .map(|f| (f.eat_timer, V2::new(f.x + 40.0, f.y + 40.0)))
            .collect();
        let suction = self.jaw_suction_active();
        let mut best = 1e12;
        let mut t = None;
        for (i, fd) in self.foods.iter().enumerate() {
            if fd.kind != 0 || fd.level > 2 || fd.delay != 0 || fd.carried {
                continue;
            }
            if any_hungry && fd.y < 300.0 {
                continue;
            }
            let fc = V2::new(fd.x + 20.0, fd.y + 20.0);
            let claimed = eaters
                .iter()
                .any(|&(eat, c)| eat != 0 && c.distance_to(fc) < 50.0);
            if claimed || suction {
                continue;
            }
            let d = fc.distance_squared_to(pc);
            if d < best {
                best = d;
                t = Some(i);
            }
        }
        t
    }

    /// `_hungry_coral`: the hungriest Coralback under 700 reserve.
    pub fn t6_hungry_coral(&self, from: V2) -> Option<usize> {
        let mut best = 1e12;
        let mut t = None;
        for (i, f) in self.guppies.iter().enumerate() {
            if f.kind == FishKind::Coralback && !f.dead && f.hunger < 700 {
                let d =
                    f64::from(f.hunger) * 400.0 + fish_center(f).distance_squared_to(from) * 0.05;
                if d < best {
                    best = d;
                    t = Some(i);
                }
            }
        }
        t
    }

    /// `_leftover_nutrient`: the free bubble nearest pet `k`; while a
    /// Coralback is hungry only bubbles older than 8 s.
    pub fn t6_leftover_nutrient(&self, k: usize) -> Option<usize> {
        let pc = self.t6w.pets[k].center();
        let any_hungry = self.t6_hungry_coral(pc).is_some();
        let mut best = 1e12;
        let mut t = None;
        let nuts = self.t6.as_ref().map_or(&[][..], |t| &t.nuts[..]);
        for (i, n) in nuts.iter().enumerate() {
            if n.claim != 0 {
                continue;
            }
            if any_hungry && n.age < ticks(8.0) {
                continue;
            }
            let d = V2::new(n.x, n.y).distance_squared_to(pc);
            if d < best {
                best = d;
                t = Some(i);
            }
        }
        t
    }

    /// `Tank6Pets.engage` for tank-6 pet `k`: its counters, then its
    /// ability. True while it is busy (no idle swimming).
    pub fn t6_pet_engage(&mut self, k: usize) -> bool {
        let p = &mut self.t6w.pets[k];
        if p.cd > 0 {
            p.cd -= 1;
        }
        if p.c1ac > 0 {
            p.c1ac -= 1;
        }
        if !p.act.is_empty() {
            p.act_t += 1;
        }
        if p.pet == PUCK && p.shell_t <= 0 {
            p.y = 358.0f64.min(p.y + 6.0);
            p.vy = 0.0;
        }
        match p.pet {
            MOMO => self.t6_momo(k),
            IRIS => {
                self.t6_iris(k);
                false
            }
            TARO => {
                self.t6_taro(k);
                false
            }
            RIFF => self.t6_riff(k),
            PUCK => self.t6_puck(k),
            _ => false,
        }
    }

    /// `_feed` of a carried pellet to eater `e`.
    fn t6_feed(&mut self, e: Eater, fd: &Food) {
        match e {
            // A Bubblefin's meal and its growth (`bub_growth`).
            Eater::Guppy(i) | Eater::Creature(i) if self.guppies[i].t6.is_some() => {
                self.t6_feed_only(i, fd);
            }
            Eater::Guppy(i) | Eater::Creature(i) => {
                let mut f = self.guppies.remove(i);
                self.with_pet_world(|w| f.feed_only(fd, w));
                self.guppies.insert(i, f);
            }
            Eater::Breeder(i) => {
                let mut f = self.breeders.remove(i);
                self.with_pet_world(|w| f.feed_only(fd, w));
                self.breeders.insert(i, f);
            }
        }
    }

    /// Run `f` with a fish [`World`] over this board (a pet feeding a fish).
    fn with_pet_world<R>(&mut self, run: impl FnOnce(&mut World<'_>) -> R) -> R {
        let mut stage_ups = Vec::new();
        let mut new_dead = Vec::new();
        let mut noses = Vec::new();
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
            stage_ups: &mut stage_ups,
            message: &mut self.message,
            hints: &mut self.hints,
            tutorial: self.tutorial,
            dead_fish: &mut new_dead,
            guppies: &[],
            eaten: &mut Vec::new(),
            larvae: &[],
            larvae_eaten: &mut Vec::new(),
            potions: &mut noses,
            star_hints: self.tank == 2 && self.level < 3,
            shots: &mut self.shots,
            artifacts: &mut self.artifacts,
            song: self.song,
            shelter: self.shelter,
            lure: None,
            fed: false,
            potion_kills: 0,
            babies: &mut Vec::new(),
            remaster: self.rules.remaster,
        };
        let out = run(&mut w);
        for s in stage_ups {
            self.on_stage_up(s);
        }
        self.fish_pets.append(&mut noses);
        self.dead_fish.extend(new_dead);
        out
    }

    /// `_momo`.
    fn t6_momo(&mut self, k: usize) -> bool {
        let p = &mut self.t6w.pets[k];
        if p.act == "give" || p.act == "take" {
            if p.act_t > 12 {
                p.act = "";
            }
            return false;
        }
        if !p.held.is_empty() && p.cd <= 0 {
            let n = self.t6w.pets[k].held.len();
            for h in 0..n {
                let pc = self.t6w.pets[k].center();
                let is_nut = matches!(self.t6w.pets[k].held[h], Held::Nutrient);
                let (tc, target) = if is_nut {
                    match self.t6_hungry_coral(pc) {
                        Some(i) => (fish_center(&self.guppies[i]), Some(Eater::Creature(i))),
                        None => continue,
                    }
                } else {
                    match self.t6_hungriest(pc) {
                        Some(e) => (self.eater(e).2, Some(e)),
                        None => continue,
                    }
                };
                let Some(t) = target else { continue };
                steer(&mut self.t6w.pets[k], tc.xf(), tc.yf(), 6.0);
                if self.t6w.pets[k].center().distance_to(tc) < 38.0 {
                    let item = self.t6w.pets[k].held.remove(h);
                    match item {
                        Held::Nutrient => {
                            if let Eater::Creature(i) = t {
                                let f = &mut self.guppies[i];
                                f.hunger = (f.hunger + 600).min(1100);
                                if let Some(t) = f.t6.as_deref_mut() {
                                    t.act = Act::Eat;
                                    t.act_t = 0;
                                }
                            }
                            self.log(Event::at("t6_nutrient_eat", tc.xf(), tc.yf()));
                        }
                        Held::Food(fd) => {
                            self.t6_feed(t, &fd);
                            let eat = match t {
                                Eater::Guppy(i) | Eater::Creature(i) => {
                                    &mut self.guppies[i].eat_timer
                                }
                                Eater::Breeder(i) => &mut self.breeders[i].eat_timer,
                            };
                            if *eat == 0 {
                                *eat = 8;
                            }
                        }
                    }
                    let p = &mut self.t6w.pets[k];
                    p.cd = ticks(cfg::MOMO_GIVE_S);
                    p.act = "give";
                    p.act_t = 0;
                    let (x, y) = (p.x + 40.0, p.y + 40.0);
                    self.log(Event::at("t6_momo_give", x, y));
                }
                return true;
            }
        }
        if self.t6w.pets[k].held.len() < cfg::MOMO_CAP {
            let food = self.t6_leftover(k);
            let nut = self.t6_leftover_nutrient(k);
            let pc = self.t6w.pets[k].center();
            let take_nut = match (food, nut) {
                (None, Some(_)) => true,
                (Some(fi), Some(ni)) => {
                    let n = &self.t6.as_ref().expect("a bubble").nuts[ni];
                    let fd = &self.foods[fi];
                    V2::new(n.x, n.y).distance_squared_to(pc)
                        < V2::new(fd.x + 20.0, fd.y + 20.0).distance_squared_to(pc)
                }
                _ => false,
            };
            if take_nut && let Some(ni) = nut {
                let n = &self.t6_state().nuts[ni];
                let nc = V2::new(n.x, n.y);
                steer(&mut self.t6w.pets[k], nc.xf(), nc.yf(), 6.0);
                if self.t6w.pets[k].center().distance_to(nc) < 34.0 {
                    self.t6_state().nuts.remove(ni);
                    let p = &mut self.t6w.pets[k];
                    p.held.push(Held::Nutrient);
                    p.act = "take";
                    p.act_t = 0;
                    self.log(Event::at("t6_momo_take", nc.xf(), nc.yf()));
                }
                return true;
            }
            if let Some(fi) = food {
                let fd = &self.foods[fi];
                let fc = V2::new(fd.x + 20.0, fd.y + 20.0);
                steer(&mut self.t6w.pets[k], fc.xf(), fc.yf(), 6.0);
                if self.t6w.pets[k].center().distance_to(fc) < 34.0 {
                    let fd = self.foods.remove(fi);
                    let p = &mut self.t6w.pets[k];
                    p.held.push(Held::Food(fd));
                    p.act = "take";
                    p.act_t = 0;
                    self.log(Event::at("t6_momo_take", fc.xf(), fc.yf()));
                }
                return true;
            }
        }
        false
    }

    /// `_nearest_alien`: the living, non-missile alien (or Cyrax) nearest
    /// `from`, optionally skipping marked or slowed ones.
    pub fn t6_nearest_alien(&self, from: V2, skip_marked: bool, skip_slowed: bool) -> Option<Foe> {
        let mut best = 1e12;
        let mut t = None;
        for f in self.t6_foes() {
            let a = self.foe(f);
            if a.health <= 0.0 || a.kind == 20 {
                continue;
            }
            if skip_marked && a.t6.iris > 0 {
                continue;
            }
            if skip_slowed && a.t6.slow_t > 0 {
                continue;
            }
            let d = self.foe_center(f).distance_squared_to(from);
            if d < best {
                best = d;
                t = Some(f);
            }
        }
        t
    }

    /// `_iris`.
    fn t6_iris(&mut self, k: usize) {
        self.t6_iris_gem(k);
        let p = &self.t6w.pets[k];
        if p.act == "cast" {
            if p.act_t >= cfg::IRIS_FLIGHT {
                let target = p.target;
                for f in self.t6_foes() {
                    let a = self.foe(f);
                    if target != 0 && a.t6.id == target && a.health > 0.0 {
                        let (x, y) = (a.x + 80.0, a.y + 80.0);
                        self.foe_mut(f).t6.iris = cfg::IRIS_SHOTS;
                        self.log(Event::at("t6_iris_mark", x, y).with("id", Val::I(target as i64)));
                    }
                }
                let p = &mut self.t6w.pets[k];
                p.target = 0;
                p.act = "";
            }
            return;
        }
        if p.cd > 0 {
            return;
        }
        let Some(t) = self.t6_nearest_alien(p.center(), true, false) else {
            return;
        };
        let id = self.foe_id(t);
        let a = self.foe(t);
        let (tx, ty) = (a.x + 80.0, a.y + 80.0);
        let p = &mut self.t6w.pets[k];
        p.target = id;
        p.act = "cast";
        p.act_t = 0;
        p.cd = ticks(cfg::IRIS_CD_S);
        let (x, y) = (p.x + 40.0, p.y + 40.0);
        self.log(
            Event::at("t6_iris_bead", x, y)
                .with("tx", Val::F(tx))
                .with("ty", Val::F(ty))
                .with("id", Val::I(id as i64)),
        );
    }

    /// `_iris_gem`: every 9 s a 35 % roll for a diamond (not in the
    /// Virtual Tank).
    fn t6_iris_gem(&mut self, k: usize) {
        let p = &mut self.t6w.pets[k];
        p.gem_t += 1;
        if p.gem_t < ticks(cfg::IRIS_GEM_S) {
            return;
        }
        p.gem_t = 0;
        if self.virtual_mode {
            return;
        }
        if self.rng.next_range(100) < cfg::IRIS_GEM_PCT {
            let p = &self.t6w.pets[k];
            let (ix, iy, x, y) = (p.ix, p.iy, p.x, p.y);
            self.stamp_new();
            self.coins
                .push(Coin::new(ix + 20, iy + 30, crate::coin::kind::DIAMOND));
            self.stamp_new();
            self.log(Event::at("t6_iris_gem", x + 40.0, y + 40.0));
        }
    }

    /// `_taro`: a pulse every 3 s, 11 ticks long.
    fn t6_taro(&mut self, k: usize) {
        let p = &mut self.t6w.pets[k];
        if p.act == "pulse" {
            if p.act_t > 10 {
                p.act = "";
            }
            return;
        }
        if p.cd <= 0 {
            p.act = "pulse";
            p.act_t = 0;
            p.cd = ticks(3.0);
            let (x, y) = (p.x + 40.0, p.y + 40.0);
            self.log(Event::at("t6_taro_pulse", x, y));
        }
    }

    /// `boosted`: a Taro is within 120 px of `center`.
    pub fn t6_boosted(&self, center: V2) -> bool {
        self.t6w
            .pets
            .iter()
            .any(|p| p.pet == TARO && p.center().distance_to(center) <= cfg::TARO_RADIUS)
    }

    /// `skips_starve`: on every 5th tick a fish within Taro's aura does
    /// not starve.
    pub fn t6_skips_starve_at(&self, center: V2) -> bool {
        self.tick.is_multiple_of(cfg::TARO_EVERY) && self.t6_boosted(center)
    }

    /// `extra_tick` for tank-6 creature `guppies[i]`: +0.3 production
    /// ticks per tick in Taro's aura (1 when the accumulator passes 1).
    pub fn t6_extra_tick(&mut self, i: usize) -> i32 {
        let c = fish_center(&self.guppies[i]);
        if !self.t6_boosted(c) {
            return 0;
        }
        let Some(t) = self.guppies[i].t6.as_deref_mut() else {
            return 0;
        };
        let acc = t.boost_acc.unwrap_or(0.0) + cfg::TARO_BOOST;
        t.boost_acc = Some(acc);
        if acc >= 1.0 {
            t.boost_acc = Some(acc - 1.0);
            return 1;
        }
        0
    }

    /// `_riff`: the slowing aura, then a strike: chase the nearest alien,
    /// strike within 70 px; 8 ticks later it is paralysed for 2 s if still
    /// within 112 px.
    fn t6_riff(&mut self, k: usize) -> bool {
        let c = self.t6w.pets[k].center();
        let foes = self.t6_foes();
        for &f in &foes {
            let ac = self.foe_center(f);
            let a = self.foe_mut(f);
            if a.health > 0.0 && a.kind != 20 && ac.distance_to(c) < cfg::RIFF_AURA {
                a.t6.slow_t = a.t6.slow_t.max(3);
            }
        }
        let p = &self.t6w.pets[k];
        if p.act == "strike" {
            if p.act_t >= cfg::RIFF_WIND && !p.fired {
                let target = p.target;
                self.t6w.pets[k].fired = true;
                for &f in &foes {
                    let ac = self.foe_center(f);
                    let a = self.foe(f);
                    if target != 0
                        && a.t6.id == target
                        && a.health > 0.0
                        && ac.distance_to(c) < cfg::RIFF_REACH * 1.6
                    {
                        let (x, y) = (a.x + 80.0, a.y + 80.0);
                        let a = self.foe_mut(f);
                        a.t6.par_t = a.t6.par_t.max(ticks(cfg::RIFF_STUN_S));
                        self.log(Event::at("t6_riff_slow", x, y).with("id", Val::I(target as i64)));
                    }
                }
            }
            let p = &mut self.t6w.pets[k];
            if p.act_t > 14 {
                p.act = "";
                p.target = 0;
            }
            return true;
        }
        let mut best = 1e12;
        let mut t = None;
        for &f in &foes {
            let a = self.foe(f);
            if a.health <= 0.0 || a.kind == 20 || a.t6.par_t > 0 {
                continue;
            }
            let d = self.foe_center(f).distance_squared_to(c);
            if d < best {
                best = d;
                t = Some(f);
            }
        }
        let Some(t) = t else {
            return false;
        };
        let tc = self.foe_center(t);
        if self.t6w.pets[k].cd > 0 {
            steer(&mut self.t6w.pets[k], tc.xf(), tc.yf(), 6.0);
            return true;
        }
        if tc.distance_to(c) > cfg::RIFF_REACH {
            steer(&mut self.t6w.pets[k], tc.xf(), tc.yf(), 7.0);
            return true;
        }
        let id = self.foe_id(t);
        let a = self.foe(t);
        let (tx, ty) = (a.x + 80.0, a.y + 80.0);
        let p = &mut self.t6w.pets[k];
        p.target = id;
        p.act = "strike";
        p.act_t = 0;
        p.fired = false;
        p.cd = ticks(cfg::RIFF_CD_S);
        let (x, y) = (p.x + 40.0, p.y + 40.0);
        self.log(
            Event::at("t6_riff_wave", x, y)
                .with("tx", Val::F(tx))
                .with("ty", Val::F(ty)),
        );
        true
    }

    /// A paralysed alien's turn (`update_alien` while `par_t` > 0): the
    /// stun and the slow wear off, nothing else; at 0 health it dies.
    /// False when it died.
    pub(super) fn t6_paralysed_turn(&mut self, i: usize) -> bool {
        let a = &mut self.aliens[i];
        if !a.t6.paralysed() {
            return true;
        }
        a.t6.tick_slow();
        if a.health <= 0.0 {
            self.kill_alien(i);
            return false;
        }
        true
    }

    /// `_hurt`: a pet's hit on an alien (not a corpse, not while it
    /// flashes, not a healing Psychosquid).
    pub fn t6_hurt(&mut self, f: Foe, dmg: f64, from: V2) {
        let a = self.foe_mut(f);
        if a.health <= 0.0 || a.cooldown > 0 || (a.kind == 7 && a.invulnerable) {
            return;
        }
        a.health -= dmg;
        let (tx, ty) = (a.x + 80.0, a.y + 80.0);
        self.log(
            Event::at("t6_puck_zap", from.xf(), from.yf())
                .with("tx", Val::F(tx))
                .with("ty", Val::F(ty)),
        );
    }

    /// `on_alien_death`: with a Puck in the tank a dying alien (not a mini
    /// or Cyrax) leaves one core at its centre.
    pub fn t6_on_alien_death(&mut self, a: &Alien) {
        if !self.rules.remaster
            || a.kind == 20
            || a.kind == 21
            || self.t6_pets_by_id(PUCK).is_empty()
        {
            return;
        }
        let aid = a.t6.id;
        if self.t6w.cores.is_none() {
            self.t6w.cores = Some(Vec::new());
            self.t6w.core_ids.clear();
        }
        if self.t6w.core_ids.contains(&aid) {
            return;
        }
        self.t6w.core_ids.push(aid);
        self.stamp_new();
        self.next_seq += 1;
        let id = self.next_seq;
        let (x, y) = (a.x + 80.0, a.y + 80.0);
        if let Some(c) = &mut self.t6w.cores {
            c.push(Core {
                id,
                alien: aid,
                kind: a.kind,
                x,
                y,
                age: 0,
                claim: 0,
            });
        }
        self.log(Event::at("t6_core_drop", x, y));
    }

    /// `update_cores`: cores sink to y 366 and go after 25 s; traps go
    /// after 9 s, and one an alien touches paralyses it 3 s for 15 damage.
    pub fn t6_update_cores(&mut self) {
        let life = ticks(cfg::CORE_LIFE_S);
        let pucks: Vec<u64> = self
            .t6w
            .pets
            .iter()
            .filter(|p| p.pet == PUCK)
            .map(|p| p.id)
            .collect();
        if let Some(cores) = &mut self.t6w.cores {
            cores.retain_mut(|c| {
                c.age += 1;
                if c.y < 366.0 {
                    c.y = 366.0f64.min(c.y + 1.8);
                }
                if c.age > life {
                    return false;
                }
                if c.claim != 0 && !pucks.contains(&c.claim) {
                    c.claim = 0;
                }
                true
            });
        }
        let Some(traps) = self.t6w.traps.clone() else {
            return;
        };
        let mut kept: Vec<Trap> = Vec::new();
        for mut tr in traps {
            tr.age += 1;
            if tr.age > ticks(cfg::TRAP_LIFE_S) {
                continue;
            }
            let mut snapped = false;
            for f in self.t6_foes() {
                let a = self.foe(f);
                if a.health <= 0.0 || a.kind == 20 || a.warp != 0 || a.t6.par_t > 0 {
                    continue;
                }
                let d = V2::new(a.x + 80.0 - tr.x, a.y + 80.0 - tr.y).length();
                if d < cfg::TRAP_R {
                    let a = self.foe_mut(f);
                    a.t6.par_t = a.t6.par_t.max(ticks(cfg::TRAP_STUN_S));
                    self.t6_hurt(f, f64::from(cfg::TRAP_DMG), V2::new(tr.x, tr.y));
                    self.log(Event::at("t6_trap_snap", tr.x, tr.y));
                    snapped = true;
                    break;
                }
            }
            if !snapped {
                kept.push(tr);
            }
        }
        self.t6w.traps = Some(kept);
    }

    /// `_puck`.
    fn t6_puck(&mut self, k: usize) -> bool {
        if self.t6w.pets[k].shell_t > 0 {
            return self.t6_wear(k);
        }
        let p = &mut self.t6w.pets[k];
        if p.act == "pickup" {
            if p.act_t >= 9 {
                p.act = "";
                p.carry = false;
                p.shell = p.carry_kind;
                p.shell_t = ticks(cfg::SHELL_S);
                p.hit_cd = 0;
                p.ymin = 100;
                p.ymax = 300;
                let (x, y, kind) = (p.x + 40.0, p.y + 40.0, p.shell);
                self.log(Event::at("t6_puck_shell", x, y).with("kind", Val::I(i64::from(kind))));
            }
            return false;
        }
        if p.act == "throw" {
            if p.act_t >= 8 {
                p.act = "";
            }
            return false;
        }
        if p.shell != 0 {
            p.shell = 0;
            p.ymin = 358;
            p.ymax = 358;
        }
        let tcd = p.tcd.unwrap_or(ticks(5.0)) - 1;
        p.tcd = Some(tcd);
        let traps_out = self.t6w.traps.as_ref().map_or(0, Vec::len);
        if tcd <= 0 && traps_out < cfg::TRAP_MAX {
            let pc = self.t6w.pets[k].center();
            let t = self.t6_nearest_alien(pc, false, false);
            if let Some(t) = t
                && self.foe(t).warp == 0
            {
                let a = self.foe(t);
                let ahead = V2::new(a.x + 80.0 + a.vx * 18.0, a.y + 80.0 + a.vy * 18.0);
                let ax = ahead.xf().clamp(40.0, 560.0);
                let ay = ahead.yf().clamp(100.0, 300.0);
                self.stamp_new();
                self.next_seq += 1;
                let id = self.next_seq;
                self.t6w.traps.get_or_insert_with(Vec::new).push(Trap {
                    id,
                    x: ax,
                    y: ay,
                    age: 0,
                });
                let p = &mut self.t6w.pets[k];
                p.tcd = Some(ticks(cfg::TRAP_CD_S));
                p.act = "throw";
                p.act_t = 0;
                let (fx, fy) = (p.x + 40.0, p.y + 20.0);
                self.log(
                    Event::at("t6_trap_set", ax, ay)
                        .with("fx", Val::F(fx))
                        .with("fy", Val::F(fy)),
                );
                return false;
            }
            self.t6w.pets[k].tcd = Some(0);
        }
        let Some(cores) = &self.t6w.cores else {
            return false;
        };
        let p = &self.t6w.pets[k];
        let mut best = 1e12;
        let mut t = None;
        for (i, c) in cores.iter().enumerate() {
            if c.claim != 0 && c.claim != p.id {
                continue;
            }
            let d = (c.x - (p.x + 40.0)).abs();
            if d < best {
                best = d;
                t = Some(i);
            }
        }
        let Some(ci) = t else {
            return false;
        };
        let pid = p.id;
        let cores = self.t6w.cores.as_mut().expect("cores");
        cores[ci].claim = pid;
        let (cx, cy, ckind) = (cores[ci].x, cores[ci].y, cores[ci].kind);
        steer(&mut self.t6w.pets[k], cx, 358.0 + 40.0, 6.0);
        let p = &self.t6w.pets[k];
        if (cx - (p.x + 40.0)).abs() < 22.0 && cy >= 330.0 {
            self.t6w.cores.as_mut().expect("cores").remove(ci);
            let p = &mut self.t6w.pets[k];
            p.act = "pickup";
            p.act_t = 0;
            p.carry = true;
            p.carry_kind = ckind;
            self.log(Event::at("t6_puck_pick", cx, cy));
        }
        true
    }

    /// `_wear`: the shell's effect. Combat shells pause while nothing is
    /// there to fight.
    fn t6_wear(&mut self, k: usize) -> bool {
        let c = self.t6w.pets[k].center();
        let mode = shell_mode(self.t6w.pets[k].shell);
        let foes: Vec<Foe> = self
            .t6_foes()
            .into_iter()
            .filter(|&f| self.foe(f).health > 0.0 && self.foe(f).warp == 0)
            .collect();
        if foes.is_empty() && matches!(mode, "bite" | "missile" | "sniper") {
            return false;
        }
        let p = &mut self.t6w.pets[k];
        p.shell_t -= 1;
        if p.hit_cd > 0 {
            p.hit_cd -= 1;
        }
        let tick = self.tick;
        match mode {
            "bite" => {
                let mut best = 1e12;
                let mut t = None;
                for &f in &foes {
                    let d = self.foe_center(f).distance_squared_to(c);
                    if d < best {
                        best = d;
                        t = Some(f);
                    }
                }
                if let Some(t) = t {
                    let tc = self.foe_center(t);
                    steer(&mut self.t6w.pets[k], tc.xf(), tc.yf(), 7.0);
                    if tc.distance_to(c) < 80.0 && self.t6w.pets[k].hit_cd <= 0 {
                        self.t6_hurt(t, f64::from(cfg::BITE_DMG), c);
                        self.t6w.pets[k].hit_cd = ticks(0.7);
                    }
                }
            }
            "missile" => {
                if self.t6w.pets[k].hit_cd <= 0 && !foes.is_empty() {
                    let mut t = foes[0];
                    let mut best = 1e12;
                    for &f in &foes {
                        let d = self.foe_center(f).distance_squared_to(c);
                        if d < best {
                            best = d;
                            t = f;
                        }
                    }
                    self.t6_hurt(t, f64::from(cfg::MISSILE_DMG), c);
                    self.t6w.pets[k].hit_cd = ticks(1.0);
                }
            }
            "sniper" => {
                if self.t6w.pets[k].hit_cd <= 0 && !foes.is_empty() {
                    let mut t = foes[0];
                    for &f in &foes {
                        if self.foe(f).health > self.foe(t).health {
                            t = f;
                        }
                    }
                    self.t6_hurt(t, f64::from(cfg::SNIPER_DMG), c);
                    self.t6w.pets[k].hit_cd = ticks(2.5);
                }
            }
            "mender" => {
                if self.t6w.pets[k].hit_cd <= 0 {
                    for e in self.t6_eaters() {
                        let (r, _, _, (x, y)) = self.eater(e);
                        if r < 900 {
                            *self.eater_reserve_mut(e) += cfg::MENDER_FOOD;
                            self.log(Event::at("t6_puck_heal", x + 40.0, y + 40.0));
                        }
                    }
                    self.t6w.pets[k].hit_cd = ticks(2.0);
                }
            }
            _ => {
                let mut near = None;
                let mut nd = 1e12;
                for (i, coin) in self.coins.iter().enumerate() {
                    if coin.collected {
                        continue;
                    }
                    let dd = V2::new(coin.x, coin.y).distance_squared_to(c);
                    if dd < nd {
                        nd = dd;
                        near = Some(i);
                    }
                }
                if let Some(i) = near {
                    let (nx, ny) = (self.coins[i].x, self.coins[i].y);
                    steer(&mut self.t6w.pets[k], nx, ny, 7.0);
                    if self.t6w.pets[k].hit_cd <= 0 && nd.sqrt() < cfg::VACUUM_R {
                        let coin = &mut self.coins[i];
                        coin.collect();
                        let (kind, x, y) = (coin.kind, coin.x, coin.y);
                        self.collect_coin_sound(kind, x, y);
                        self.t6w.pets[k].hit_cd = 3;
                    }
                }
            }
        }
        if matches!(mode, "missile" | "sniper" | "mender") {
            let tx = if tick % 400 < 200 { 300.0 } else { 200.0 };
            steer(&mut self.t6w.pets[k], tx, 200.0, 2.0);
        }
        let p = &self.t6w.pets[k];
        if p.shell_t <= 0 {
            let (x, y) = (p.x + 40.0, p.y + 40.0);
            self.log(Event::at("t6_puck_unshell", x, y));
        }
        true
    }

    /// `presto_morph` of tank-6 pet `k` (a Presto in its form) into pet
    /// `id`: refused while it recharges ("recharging"); what it carries is
    /// released; a tank-6 form replaces it in place with its velocity and
    /// a 360-tick recharge, any other form is added as Presto's pick.
    pub fn t6_presto_morph(&mut self, k: usize, id: i32) -> bool {
        if id == crate::presto::PRESTO {
            return false;
        }
        let p = &self.t6w.pets[k];
        if p.c1ac >= 1 {
            let (x, y) = (p.x, p.y);
            self.log(Event::at("recharging", x, y));
            return false;
        }
        self.t6_release(k);
        let p = &self.t6w.pets[k];
        let (ix, iy, vx, vy) = (p.ix, p.iy, p.vx, p.vy);
        if is_new(id) {
            let mut np = self.t6_make_pet(id, ix, iy);
            np.vx = vx;
            np.vy = vy;
            np.presto = true;
            np.c1ac = crate::presto::RECHARGE;
            let (x, y) = (np.x, np.y);
            self.t6w.pets[k] = np;
            self.log(Event::at("presto", x, y));
        } else {
            self.t6w.pets.remove(k);
            self.add_pet_at(id, Some((ix, iy)), true);
        }
        true
    }

    /// `_starve_step` for tank-6 creature `guppies[i]`: one reserve
    /// point, none on Taro's skip ticks, one more every second tick on
    /// the hardest difficulty.
    pub fn t6_creature_starve_step(&mut self, i: usize) {
        let d = self.t6_starve_delta(i);
        self.guppies[i].hunger += d;
    }

    /// What `_starve_step` adds to `guppies[i]` (−2..0).
    pub fn t6_starve_delta(&self, i: usize) -> i32 {
        let skip = self.t6_skips_starve_at(fish_center(&self.guppies[i]));
        let extra = self.brutal() && self.tick.is_multiple_of(2);
        -i32::from(!skip) - i32::from(extra)
    }

    /// `update_fish` for tank-6 pet `k` (the remaster's `update_pet`):
    /// engage, else swim idly; the fish's counters, edges and drift; the
    /// animation; the move.
    pub fn t6_update_pet(&mut self, k: usize) {
        let seeking = self.t6_pet_engage(k);
        if !seeking {
            self.t6_idle_movement(k);
        }
        let p = &mut self.t6w.pets[k];
        p.t1 += 1;
        p.t2 += 1;
        if p.t2 > 20 {
            p.t2 = 0;
            if self.rng.next_range(10) == 0 {
                let s = self.rng.next_range(9) as i32 + 1;
                self.t6w.pets[k].state = s;
            }
        }
        let p = &mut self.t6w.pets[k];
        if p.imp_v != 0 {
            p.vy *= 0.9;
            p.imp_v -= 1;
        }
        if p.imp_h != 0 {
            let t = p.imp_val;
            p.imp_h -= 1;
            p.imp_val = 0.9 * t;
            p.x += 0.9 * t;
        }
        if p.imp_c > 0 {
            p.imp_c -= 1;
        }
        let (div, vx) = (p.div, p.vx);
        if vx == 0.0 {
            p.y += 1.0 / div;
        }
        if vx == 1.0 {
            p.y += 0.75 / div;
        }
        if vx == 2.0 {
            p.y += 0.5 / div;
        }
        if vx == 3.0 {
            p.y += 0.25 / div;
        }
        if p.ymax < 321 {
            p.y -= 0.25;
        }
        if f64::from(p.xmax) < p.x {
            p.x = f64::from(p.xmax);
        }
        if p.x < f64::from(p.xmin) {
            p.x = f64::from(p.xmin);
        }
        if f64::from(p.ymax) < p.y {
            p.y = f64::from(p.ymax);
        }
        if (p.imp_v < 1 || p.vy <= 0.0) && p.y < f64::from(p.ymin) {
            p.y = f64::from(p.ymin);
        }
        if f64::from(p.xmax - 5) < p.x && 0.1 < p.vx {
            p.vx -= 0.1;
        }
        if p.x < 15.0 && p.vx < -0.1 {
            p.vx += 0.1;
        }
        animate(p);
        p.x += p.vx / p.div;
        p.y += p.vy / p.div;
        p.ix = p.x as i32;
        p.iy = p.y as i32;
    }

    /// `_idle_movement` for tank-6 pet `k` (a fish's swim modes).
    fn t6_idle_movement(&mut self, k: usize) {
        let p = &mut self.t6w.pets[k];
        let state = p.state;
        let div = p.div;
        if state == 123 {
            p.swim = p.vx.abs() as i32;
            p.t2 = 0;
            if p.t1 > 30 {
                if 2.0 < p.vx.abs() {
                    p.vx *= 0.95;
                }
                if 2.0 < p.vy.abs() {
                    p.vy *= 0.95;
                }
            }
            if p.t1 > 50 {
                p.state = self.rng.next_range(9) as i32 + 1;
                let p = &mut self.t6w.pets[k];
                p.t1 = 0;
                let (lo, hi) = (p.xmin + 20, p.xmax - 20);
                let out = f64::from(hi) < p.x || p.x < f64::from(lo);
                if out || self.rng.next_range(3) == 0 {
                    let p = &mut self.t6w.pets[k];
                    p.vx *= -1.0;
                }
            }
            return;
        }
        if state > 4 {
            if p.imp_v == 0 {
                p.vy = if p.y >= 115.0 { -0.5 } else { -0.1 };
            }
            if p.t1 >= 40 {
                p.t1 = 0;
                if p.dir == 1 {
                    p.vx += if p.vx >= 0.0 { 1.0 } else { 2.0 };
                    p.swim = p.vx.abs() as i32;
                    if 250.0 < p.x {
                        p.dir = -1;
                        p.vx -= 2.0;
                    }
                } else if p.dir == -1 {
                    p.vx -= if p.vx > 0.0 { 2.0 } else { 1.0 };
                    p.swim = p.vx.abs() as i32;
                    if p.x < 175.0 {
                        p.dir = 1;
                        p.vx += 2.0;
                    }
                }
            }
            return;
        }
        match state {
            0 => {
                if p.imp_v == 0 {
                    p.vy = 0.5;
                }
                if p.t1 >= 40 {
                    p.t1 = 0;
                    if p.vx > 0.0 {
                        if 0.5 < p.vx {
                            p.vx -= 0.5;
                        }
                    } else if p.vx < -0.5 {
                        p.vx += 0.5;
                    }
                    p.swim = p.vx.abs() as i32;
                }
                p.y -= 0.25 / div;
            }
            1 | 2 => {
                if p.imp_v == 0 {
                    p.vy = -0.5;
                }
                if p.t1 >= 40 {
                    p.t1 = 0;
                    let t = if state == 1 { 1.0 } else { -1.0 };
                    if t < p.vx {
                        p.vx -= 1.0;
                    } else if t > p.vx {
                        p.vx += 1.0;
                    }
                    p.swim = p.vx.abs() as i32;
                }
                p.y -= 0.5 / div;
            }
            _ => {
                if p.t1 >= 40 {
                    p.t1 = 0;
                    let target = if state == 3 { -1.0 } else { 1.0 };
                    if target < p.vx {
                        p.vx -= 1.0;
                    } else if target > p.vx {
                        p.vx += 1.0;
                    }
                    if 3.0 < p.vy {
                        p.vy -= 1.0;
                    } else if 3.0 > p.vy {
                        p.vy += 1.0;
                    }
                    let sw = p.swim;
                    if sw <= 4 {
                        if 4.0 > p.vy {
                            p.swim = sw + 1;
                        }
                    } else {
                        p.swim = sw - 1;
                    }
                }
            }
        }
        if state > 2 && state < 5 && 240.0 < p.y {
            p.state = 0;
        }
    }
}
