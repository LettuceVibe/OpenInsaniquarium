//! remaster: the Abyss Jaw, alien type 28 (the remaster's `Tank6Jaw`;
//! docs/remaster-port/tank6-jaw-pets.md §2). A child module of `board`.
//!
//! The Jaw is an [`Alien`] of kind 28 whose `t6.jaw` holds its skill
//! machine: it swims after the nearest tank-6 creature and, every 7-10 s,
//! uses one of three skills: a homing bite, a suction stream the player
//! can choke with food, or a charged beam the player can shorten by
//! clicking its mouth. In the final-boss fight it hunts the pets instead.
//! Alien fields → remaster: `last_vx` face, `warp` delay, `eat_delay`
//! grace, `cooldown` inv, `divisor` div, `health`/`max_health` hp/hp0.

use super::*;
use crate::fish::Fish;
use crate::t6_assets;
use crate::t6_world::{V2, fish_center, ticks};

pub const KIND: i32 = 28;
pub const BEAM_LEN: f64 = 1400.0;
pub const BEAM_CUT: f64 = 260.0;
pub const BEAM_MIN: f64 = 140.0;
pub const CORE_NEED_SECOND: i32 = 5;
pub const CORE_HIT_COOLDOWN: i32 = 5;
pub const CORE_RADIUS: f64 = 20.0;
pub const CORE_FORWARD: f64 = 16.0;
pub const BEAM_FIRE_S: f64 = 0.65;
pub const MAX_AIM: f64 = 0.6;
pub const FUNNEL_LEN: f64 = 190.0;
pub const FUNNEL_SLOPE: f64 = 0.75;
pub const FOOD_RADIUS: f64 = 300.0;
/// Clip speeds (frames per second); `charge` follows the charge instead.
pub const FPS: [(&str, f64); 9] = [
    ("swim", 8.0),
    ("turn", 10.0),
    ("bite", 10.0),
    ("suction", 8.0),
    ("choke", 8.0),
    ("stun", 6.0),
    ("fire", 12.0),
    ("recover", 6.0),
    ("defeat", 8.0),
];
/// The clips that loop.
pub const LOOPS: [&str; 3] = ["swim", "suction", "stun"];

/// Hint ids and the hashes of their remaster lines (`t6_assets::text`).
const HINT_SUCTION: (i32, u64) = (104, 0xf7de_0e5b_30e2_81a3);
const HINT_CHOKE: (i32, u64) = (107, 0x88cc_4861_f2c6_09b9);
const HINT_GORGED: (i32, u64) = (110, 0x5e46_643c_7a4c_783d);
const HINT_CHARGE: u64 = 0x2484_3c66_5570_40da;

/// The Jaw's state (`a["j"]`), in the remaster's field names.
#[derive(Debug, Clone, PartialEq)]
pub struct JawState {
    /// `swim`, `bite_warn`, `bite_dash`, `suction`, `choke`, `stun`,
    /// `charge`, `charge2`, `fire`, `recover`, `defeat`.
    pub st: &'static str,
    /// Ticks in the state.
    pub t: i32,
    /// Ticks until the next skill.
    pub cd: i32,
    /// The last skill (`""`, `bite`, `suction`, `charge`).
    pub last: &'static str,
    pub n_skill: i32,
    pub clip: &'static str,
    pub fi: i32,
    pub anim_t: i32,
    pub turn_dir: i32,
    /// The bite's prey (an object id; 0 none).
    pub target: u64,
    pub dash: V2,
    pub swallowed: i32,
    /// Pellets that make it choke.
    pub need: i32,
    pub core_hits: i32,
    pub core_need: i32,
    pub beam_len: f64,
    pub core_cd: i32,
    pub aim: V2,
    pub locked: bool,
    pub shots_left: i32,
    pub beam_t: i32,
    /// Ids the current beam already hit.
    pub beam_hit: Vec<u64>,
    pub beam_w: f64,
    pub suction_t: i32,
    /// Beams fired.
    pub pulse: i32,
    /// Ticks until the next contact bite.
    pub munch: i32,
    pub kills: i32,
    pub stun_t: i32,
    pub defeat_t: i32,
    /// The speed factor this tick (Riff's aura).
    pub slow: f64,
    pub charge_len: i32,
}

impl JawState {
    /// `Tank6Jaw.init`.
    pub fn new(brutal: bool) -> Self {
        JawState {
            st: "swim",
            t: 0,
            cd: ticks(7.0),
            last: "",
            n_skill: 0,
            clip: "swim",
            fi: 0,
            anim_t: 0,
            turn_dir: 0,
            target: 0,
            dash: V2::ZERO,
            swallowed: 0,
            need: if brutal { 9 } else { 6 },
            core_hits: 0,
            core_need: 9999,
            beam_len: BEAM_LEN,
            core_cd: 0,
            aim: V2::new(-1.0, 0.0),
            locked: false,
            shots_left: 0,
            beam_t: 0,
            beam_hit: Vec::new(),
            beam_w: if brutal { 85.0 } else { 65.0 },
            suction_t: 0,
            pulse: 0,
            munch: 0,
            kills: 0,
            stun_t: 0,
            defeat_t: 0,
            slow: 1.0,
            charge_len: 1,
        }
    }

    /// `charging`.
    pub fn charging(&self) -> bool {
        self.st == "charge" || self.st == "charge2"
    }

    /// `set_clip`: a new clip restarts its clock.
    pub fn set_clip(&mut self, clip: &'static str) {
        if self.clip != clip {
            self.clip = clip;
            self.anim_t = 0;
        }
    }

    /// `_set_state`.
    pub fn set_state(&mut self, st: &'static str, clip: &'static str) {
        self.st = st;
        self.t = 0;
        self.set_clip(clip);
    }
}

/// `Tank6Jaw.facing`.
pub fn facing(a: &Alien) -> f64 {
    if a.last_vx > 0.0 { 1.0 } else { -1.0 }
}

/// `is_jaw`.
pub fn is_jaw(a: &Alien) -> bool {
    a.kind == KIND
}

fn st(a: &Alien) -> &JawState {
    a.t6.jaw.as_deref().expect("an Abyss Jaw")
}

fn jm(a: &mut Alien) -> &mut JawState {
    a.t6.jaw.as_deref_mut().expect("an Abyss Jaw")
}

/// The frame count of a Jaw clip (1 without the geometry).
pub fn frames(clip: &str) -> i32 {
    t6_assets::geo()
        .and_then(|g| g.jaw_strip(clip))
        .map_or(1, |s| s.frames.max(1))
}

/// `mouth`: the mouth of the current frame, mirrored when facing right
/// (not while turning). The body centre without the geometry.
pub fn mouth(a: &Alien) -> V2 {
    let j = st(a);
    let Some(strip) = t6_assets::geo().and_then(|g| g.jaw_strip(j.clip)) else {
        return V2::new(a.x + 80.0, a.y + 80.0);
    };
    let fi = j.fi.clamp(0, (strip.frames - 1).max(0)) as usize;
    let Some(&(mx, my)) = strip.mouth.get(fi) else {
        return V2::new(a.x + 80.0, a.y + 80.0);
    };
    let lx = if a.last_vx > 0.0 && j.clip != "turn" {
        640.0 - mx
    } else {
        mx
    };
    V2::new(a.x + lx * 0.25, a.y + my * 0.25)
}

/// `core_pos`: the glowing core, 16 px ahead of the mouth.
pub fn core_pos(a: &Alien) -> V2 {
    mouth(a).add(V2::new(CORE_FORWARD * facing(a), 0.0))
}

/// `beam_origin`.
pub fn beam_origin(a: &Alien) -> V2 {
    core_pos(a)
}

/// `in_funnel`: the suction stream, a cone 190 px ahead of the mouth.
pub fn in_funnel(a: &Alien, p: V2) -> bool {
    let m = mouth(a);
    let dx = (p.xf() - m.xf()) * facing(a);
    if !(-6.0..=FUNNEL_LEN).contains(&dx) {
        return false;
    }
    (p.yf() - m.yf()).abs() <= 24.0 + dx.max(0.0) * FUNNEL_SLOPE
}

/// A creature's cell point (`Tank6.cell_point`, the creature's 320-px
/// frame cell scaled to its drawn width).
fn cell_point(f: &Fish, t: &crate::tank6::T6Fish, dw: f64, local: (f64, f64)) -> V2 {
    let lx = if f.facing > 0.0 && t.clip != crate::tank6::Clip::Turn {
        320.0 - local.0
    } else {
        local.0
    };
    let (cx, cy) = (f.x + 40.0, f.y + 40.0);
    V2::new(
        cx - dw * 0.5 + lx * dw / 320.0,
        cy - dw * 0.5 + local.1 * dw / 320.0,
    )
}

/// `creature_ellipse` of a tank-6 creature: its frame's body box (centre,
/// half width, half height).
pub fn creature_ellipse(f: &Fish) -> (V2, f64, f64) {
    let Some(t) = f.t6.as_deref() else {
        return pet_ellipse(fish_center(f));
    };
    let Some(g) = t6_assets::geo().and_then(|g| g.creature(t.kind.sheet())) else {
        return pet_ellipse(fish_center(f));
    };
    let scale = if t.kind == crate::tank6::Kind::Bubblefin {
        g.scales.get(t.g.max(0) as usize).copied().unwrap_or(1.0)
    } else {
        1.0
    };
    let dw = g.draw_w * scale;
    let Some(bb) = g.bounds.get(t.fi.max(0) as usize) else {
        return pet_ellipse(fish_center(f));
    };
    let cx = (bb[0] + bb[2]) * 0.5;
    let c = cell_point(f, t, dw, (cx, (bb[1] + bb[3]) * 0.5));
    (
        c,
        (bb[2] - bb[0]) * 0.5 * dw / 320.0,
        (bb[3] - bb[1]) * 0.5 * dw / 320.0,
    )
}

/// `creature_ellipse` of a pet: a fixed 28×22 ellipse at its centre.
pub fn pet_ellipse(center: V2) -> (V2, f64, f64) {
    (center, 28.0, 22.0)
}

/// `beam_hits`: the beam lane (width `beam_w`, `beam_len` long, from the
/// core along the aim) touches the body ellipse.
pub fn beam_hits(a: &Alien, e: (V2, f64, f64)) -> bool {
    let j = st(a);
    let o = beam_origin(a);
    let d = j.aim;
    let rel = e.0.sub(o);
    let along = rel.dot(d);
    if along < -10.0 || along > j.beam_len + 14.0 {
        return false;
    }
    let nrm = V2 { x: -d.y, y: d.x };
    let perp = rel.dot(nrm).abs();
    let support = ((e.1 * nrm.xf()).powi(2) + (e.2 * nrm.yf()).powi(2)).sqrt();
    perp < j.beam_w * 0.5 + support
}

/// What the Jaw hunts: in the final-boss fight the pets, else the tank-6
/// creatures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prey {
    /// A tank-6 creature, `Board::guppies[i]`.
    Creature(usize),
    /// `Board::pets[i]`.
    Walker(usize),
    /// `Board::fish_pets[i]`.
    FishPet(usize),
    /// `Board::t6.pets[i]`.
    T6Pet(usize),
}

/// One entry of `_creatures`: where it is, its id and centre.
#[derive(Debug, Clone, Copy)]
pub struct PreyView {
    pub at: Prey,
    pub id: u64,
    pub center: V2,
}

/// `wrapf(v, lo, hi)`.
pub fn wrapf(v: f64, lo: f64, hi: f64) -> f64 {
    let r = hi - lo;
    if r == 0.0 {
        return lo;
    }
    v - r * ((v - lo) / r).floor()
}

impl Board {
    /// The difficulty is SEGS Brutal (`NativeTank._brutal`).
    pub fn brutal(&self) -> bool {
        self.difficulty == crate::difficulty::Difficulty::Brutal
    }

    /// `hint_once` for the Jaw's hint ids: shown once per level, in the
    /// same list as the creatures' ([`Board::t6_hint_once`]); the line is
    /// found by its hash among the installed texts.
    pub fn t6_hint_once_hashed(&mut self, id: i32, hash: u64) {
        let st = self.t6_state();
        if st.hints_shown.contains(&id) {
            return;
        }
        st.hints_shown.push(id);
        self.message.warning = false;
        self.message.text = t6_assets::text(hash).to_string();
        self.message.flash = false;
        self.message.timer = 185;
        self.message.id = id;
    }

    /// `hint_now` (no blink): a 100-tick line.
    pub fn t6_hint_now(&mut self, hash: u64) {
        let text = t6_assets::text(hash);
        message::show(&mut self.message, &mut self.hints, text, false, -1);
    }

    /// `_creatures`: the Jaw's prey in the remaster's list order.
    pub fn jaw_prey(&self) -> Vec<PreyView> {
        if self.boss.is_some() {
            // `board["pets"]`, in insertion order (object id).
            let mut v: Vec<PreyView> = Vec::new();
            for (i, p) in self.pets.iter().enumerate() {
                v.push(PreyView {
                    at: Prey::Walker(i),
                    id: p.seq,
                    center: V2::new(p.x + 40.0, p.y + 40.0),
                });
            }
            for (i, f) in self.fish_pets.iter().enumerate() {
                v.push(PreyView {
                    at: Prey::FishPet(i),
                    id: f.seq,
                    center: V2::new(f.x + 40.0, f.y + 40.0),
                });
            }
            for (i, p) in self.t6w.pets.iter().enumerate() {
                v.push(PreyView {
                    at: Prey::T6Pet(i),
                    id: p.id,
                    center: p.center(),
                });
            }
            v.sort_by_key(|p| p.id);
            return v;
        }
        self.guppies
            .iter()
            .enumerate()
            .filter(|(_, f)| f.t6.is_some() && !f.dead)
            .map(|(i, f)| PreyView {
                at: Prey::Creature(i),
                id: f.seq,
                center: fish_center(f),
            })
            .collect()
    }

    /// `_nearest`: the first prey closest to `from`.
    pub fn jaw_nearest(&self, from: V2) -> Option<PreyView> {
        let mut best = 1e12;
        let mut t = None;
        for p in self.jaw_prey() {
            let d = p.center.distance_squared_to(from);
            if d < best {
                best = d;
                t = Some(p);
            }
        }
        t
    }

    /// `_target`: a bite target by id, looked up among the fish only (so a
    /// pet is never found).
    pub fn jaw_target(&self, id: u64) -> Option<PreyView> {
        if id == 0 {
            return None;
        }
        self.guppies
            .iter()
            .position(|f| f.seq == id && f.t6.is_some() && !f.dead)
            .map(|i| PreyView {
                at: Prey::Creature(i),
                id,
                center: fish_center(&self.guppies[i]),
            })
    }

    /// The current place of prey `id` (lists shift as prey is removed).
    fn prey_by_id(&self, id: u64) -> Option<PreyView> {
        self.jaw_prey().into_iter().find(|p| p.id == id)
    }

    fn prey_vel_mut(&mut self, at: Prey) -> (&mut f64, &mut f64) {
        match at {
            Prey::Creature(i) => {
                let f = &mut self.guppies[i];
                (&mut f.vx, &mut f.vy)
            }
            Prey::Walker(i) => {
                let p = &mut self.pets[i];
                (&mut p.vx, &mut p.vy)
            }
            Prey::FishPet(i) => {
                let f = &mut self.fish_pets[i];
                (&mut f.vx, &mut f.vy)
            }
            Prey::T6Pet(i) => {
                let p = &mut self.t6w.pets[i];
                (&mut p.vx, &mut p.vy)
            }
        }
    }

    /// The beam's ellipse of prey `p`.
    fn prey_ellipse(&self, p: &PreyView) -> (V2, f64, f64) {
        match p.at {
            Prey::Creature(i) => creature_ellipse(&self.guppies[i]),
            _ => pet_ellipse(p.center),
        }
    }

    /// `_lose_pet` for any pet the Jaw takes.
    fn jaw_lose_pet(&mut self, at: Prey) {
        match at {
            Prey::Walker(i) => self.lose_pet(0, i, true),
            Prey::FishPet(i) => self.lose_pet(4, i, true),
            Prey::T6Pet(i) => self.t6_lose_pet(i),
            Prey::Creature(_) => {}
        }
    }

    /// `Tank6Jaw._eat`: a creature is swallowed whole (no corpse), a pet
    /// is lost.
    fn jaw_eat(&mut self, at: Prey) {
        match at {
            Prey::Creature(i) => {
                // `_drop_missile`, then the creature leaves the tank.
                let f = self.guppies.remove(i);
                self.release_missile(f.missile);
                self.log(Event::at("eaten", f.x, f.y));
            }
            _ => self.jaw_lose_pet(at),
        }
    }

    /// `_kill_fish` on a tank-6 creature (the beam): it dies where it is
    /// (its corpse, `DEAD_CLASS` 20-22) and leaves the tank.
    pub fn t6_kill_creature(&mut self, i: usize) {
        self.t6_kill(i);
        self.t6_remove_dead();
    }

    /// `Tank6Jaw.update` for alien `i`; false once it died (and left the
    /// alien list).
    pub fn update_jaw(&mut self, i: usize) -> bool {
        self.stamp_new();
        let a = &mut self.aliens[i];
        if a.t6.paralysed() {
            a.t6.tick_slow();
            if a.health <= 0.0 && st(a).st != "defeat" {
                return self.jaw_defeat(i);
            }
            return true;
        }
        if a.cooldown > 0 {
            a.cooldown -= 1;
        }
        if a.eat_delay > 0 {
            a.eat_delay -= 1;
        }
        if a.warp != 0 {
            a.warp -= 1;
            jaw_integrate(a, 0.0);
            return true;
        }
        let brutal = self.brutal();
        let a = &mut self.aliens[i];
        if brutal && a.health > 0.0 && a.health < a.max_health && self.tick.is_multiple_of(28) {
            a.health = a.max_health.min(a.health + 1.0);
        }
        let speed = a.t6.speed();
        let j = jm(a);
        if j.core_cd > 0 {
            j.core_cd -= 1;
        }
        j.t += 1;
        j.slow = speed;
        a.t6.tick_slow();
        match st(a).st {
            "swim" => self.jaw_swim(i),
            "bite_warn" => self.jaw_bite_warn(i),
            "bite_dash" => self.jaw_bite_dash(i),
            "suction" => self.jaw_suction(i),
            "choke" => self.jaw_choke(i),
            "stun" => self.jaw_stun(i),
            "charge" | "charge2" => self.jaw_charge(i),
            "fire" => self.jaw_fire_tick(i),
            "recover" => self.jaw_recover(i),
            _ => {}
        }
        jaw_clamp(&mut self.aliens[i]);
        self.jaw_contact(i);
        jaw_animate(&mut self.aliens[i]);
        let a = &self.aliens[i];
        if a.health <= 0.0 && st(a).st != "defeat" {
            return self.jaw_defeat(i);
        }
        true
    }

    /// `_contact`: touching prey while swimming (not choking, stunned,
    /// charging, firing or still in its grace) eats it; then 14 ticks pass
    /// before the next.
    fn jaw_contact(&mut self, i: usize) {
        let a = &mut self.aliens[i];
        let j = jm(a);
        if j.munch > 0 {
            j.munch -= 1;
            return;
        }
        if matches!(
            j.st,
            "choke" | "stun" | "charge" | "charge2" | "fire" | "defeat"
        ) || a.eat_delay > 0
        {
            return;
        }
        let (acx, acy) = (a.x + 80.0, a.y + 80.0);
        for p in self.jaw_prey() {
            let c = p.center;
            if (c.xf() - acx).abs() < 45.0 && (c.yf() - acy).abs() < 65.0 {
                self.jaw_eat(p.at);
                jm(&mut self.aliens[i]).munch = ticks(0.4);
                return;
            }
        }
    }

    /// `_defeat`: the beam stops, "t6_jaw_dead", then the alien's death.
    fn jaw_defeat(&mut self, i: usize) -> bool {
        let a = &mut self.aliens[i];
        let j = jm(a);
        j.beam_t = 0;
        j.shots_left = 0;
        j.target = 0;
        j.locked = false;
        j.st = "defeat";
        let (x, y) = (a.x + 80.0, a.y + 80.0);
        self.log(Event::at("t6_jaw_dead", x, y));
        self.kill_alien(i);
        false
    }

    fn jaw_swim(&mut self, i: usize) {
        let a = &self.aliens[i];
        let t = self.jaw_nearest(V2::new(a.x + 80.0, a.y + 80.0));
        let a = &mut self.aliens[i];
        if let Some(t) = t {
            let c = t.center;
            let dx = c.xf() - (a.x + 80.0) - 60.0 * facing(a);
            let dy = c.yf() - (a.y + 80.0);
            a.vx += (dx * 0.004).clamp(-0.08, 0.08);
            a.vy += (dy * 0.004).clamp(-0.06, 0.06);
        }
        a.vx *= 0.96;
        a.vy *= 0.96;
        jaw_integrate(a, 2.0);
        jaw_clamp(a);
        let (vx, face) = (a.vx, a.last_vx);
        let j = jm(a);
        if vx > 0.35 && face < 0.0 && j.clip != "turn" {
            j.turn_dir = 1;
            j.set_clip("turn");
        } else if vx < -0.35 && face > 0.0 && j.clip != "turn" {
            j.turn_dir = -1;
            j.set_clip("turn");
        }
        if j.cd > 0 {
            j.cd -= 1;
            return;
        }
        if j.clip == "turn" {
            return;
        }
        self.jaw_start_skill(i);
    }

    /// `_start_skill`: stage 2 of tank 6 scripts suction then the beam;
    /// otherwise a draw from a bite/suction/charge/charge bag without the
    /// last skill. With nothing to hunt it looks again in 2 s.
    pub fn jaw_start_skill(&mut self, i: usize) {
        if self.jaw_prey().is_empty() {
            jm(&mut self.aliens[i]).cd = ticks(2.0);
            return;
        }
        let scripted = self.level == 2 && self.tank == 6;
        let j = st(&self.aliens[i]);
        let choice = if scripted && j.n_skill == 0 {
            "suction"
        } else if scripted && j.n_skill == 1 {
            "charge"
        } else {
            let mut bag = vec!["bite", "suction", "charge", "charge"];
            if let Some(k) = bag.iter().position(|&s| s == j.last) {
                bag.remove(k);
            }
            bag[self.rng.next_range(bag.len() as u32) as usize]
        };
        let j = jm(&mut self.aliens[i]);
        j.n_skill += 1;
        j.last = choice;
        match choice {
            "bite" => self.jaw_begin_bite(i),
            "suction" => self.jaw_begin_suction(i),
            _ => self.jaw_begin_charge(i),
        }
    }

    /// `_begin_bite`: lock onto the prey nearest the mouth, then a 20-tick
    /// warning.
    pub fn jaw_begin_bite(&mut self, i: usize) {
        let t = self.jaw_nearest(mouth(&self.aliens[i]));
        let a = &mut self.aliens[i];
        let j = jm(a);
        j.target = t.map_or(0, |t| t.id);
        j.set_state("bite_warn", "bite");
        let (x, y) = (a.x + 80.0, a.y + 80.0);
        self.log(Event::at("t6_jaw_bite_warn", x, y));
    }

    fn jaw_bite_warn(&mut self, i: usize) {
        let Some(tg) = self.jaw_target(st(&self.aliens[i]).target) else {
            self.jaw_to_recover(i);
            return;
        };
        let a = &mut self.aliens[i];
        jaw_face_toward(a, tg.center.xf());
        jaw_integrate(a, 0.0);
        if st(a).t >= ticks(0.55) {
            let d = tg.center.sub(mouth(a));
            let j = jm(a);
            j.dash = d.normalized().scale(11.0);
            j.kills = 0;
            j.set_state("bite_dash", "bite");
        }
    }

    fn jaw_bite_dash(&mut self, i: usize) {
        let speed = if self.brutal() { 14.0 } else { 11.0 };
        let mut tg = self.jaw_target(st(&self.aliens[i]).target);
        if tg.is_none() {
            tg = self.jaw_nearest(mouth(&self.aliens[i]));
            jm(&mut self.aliens[i]).target = tg.map_or(0, |t| t.id);
        }
        let a = &mut self.aliens[i];
        if let Some(t) = tg {
            let want = t.center.sub(mouth(a)).normalized().scale(speed);
            let j = jm(a);
            j.dash = j.dash.lerp(want, 0.18);
        }
        let (dash, slow) = (st(a).dash, st(a).slow);
        a.x += dash.xf() * slow;
        a.y += dash.yf() * slow;
        jaw_clamp(a);
        if let Some(t) = tg
            && mouth(&self.aliens[i]).distance_to(t.center) < 40.0
        {
            if let Some(p) = self.prey_by_id(t.id) {
                self.jaw_eat(p.at);
            }
            let j = jm(&mut self.aliens[i]);
            j.kills += 1;
            j.target = 0;
            if j.kills >= 3 {
                self.jaw_to_recover(i);
                return;
            }
        }
        if st(&self.aliens[i]).t >= ticks(1.1) || tg.is_none() {
            jm(&mut self.aliens[i]).target = 0;
            self.jaw_to_recover(i);
        }
    }

    /// `_cooldown`: 7-10 s.
    pub fn jaw_cooldown(&mut self) -> i32 {
        ticks(7.0) + self.rng.next_range(ticks(3.0).max(1) as u32) as i32
    }

    /// `_to_recover`.
    pub fn jaw_to_recover(&mut self, i: usize) {
        let cd = self.jaw_cooldown();
        let j = jm(&mut self.aliens[i]);
        j.set_state("recover", "recover");
        j.cd = cd;
    }

    /// `_begin_suction`.
    pub fn jaw_begin_suction(&mut self, i: usize) {
        let len = ticks(if self.brutal() { 3.8 } else { 4.5 });
        let a = &mut self.aliens[i];
        let j = jm(a);
        j.swallowed = 0;
        j.suction_t = len;
        j.set_state("suction", "suction");
        let (x, y) = (a.x + 80.0, a.y + 80.0);
        self.log(Event::at("t6_jaw_suction", x, y));
        if self.level <= 2 && self.tank == 6 {
            self.t6_hint_once_hashed(HINT_SUCTION.0, HINT_SUCTION.1);
        }
    }

    fn jaw_suction(&mut self, i: usize) {
        let strong = if self.brutal() { 1.4 } else { 1.0 };
        jaw_integrate(&mut self.aliens[i], 0.0);
        let m = mouth(&self.aliens[i]);
        let mut k = 0;
        while k < self.foods.len() {
            let fd = &self.foods[k];
            if fd.level == 3 || fd.kind != 0 {
                k += 1;
                continue;
            }
            let p = V2::new(fd.x + 20.0, fd.y + 20.0);
            if p.distance_to(m) > FOOD_RADIUS && !in_funnel(&self.aliens[i], p) {
                k += 1;
                continue;
            }
            let fd = &mut self.foods[k];
            fd.delay = 0;
            let d = m.sub(p);
            let step = d.length().min(6.5 * strong);
            let mv = d.normalized().scale(step);
            fd.x += mv.xf();
            fd.y += mv.yf();
            fd.widget_x = fd.x as i32;
            fd.widget_y = fd.y as i32;
            if d.length() <= 20.0 {
                self.foods.remove(k);
                let j = jm(&mut self.aliens[i]);
                j.swallowed += 1;
                let n = j.swallowed;
                self.log(
                    Event::at("t6_jaw_swallow", m.xf(), m.yf()).with("n", Val::I(i64::from(n))),
                );
                continue;
            }
            k += 1;
        }
        for p in self.jaw_prey() {
            if !in_funnel(&self.aliens[i], p.center) {
                continue;
            }
            let Some(now) = self.prey_by_id(p.id) else {
                continue;
            };
            let d2 = m.sub(p.center);
            let n = d2.normalized();
            let (vx, vy) = self.prey_vel_mut(now.at);
            *vx = (*vx + n.xf() * 0.32 * strong).clamp(-5.0, 5.0);
            *vy = (*vy + n.yf() * 0.32 * strong).clamp(-4.0, 4.0);
            if d2.length() < 22.0 {
                self.jaw_eat(now.at);
            }
        }
        let j = jm(&mut self.aliens[i]);
        if j.swallowed >= j.need {
            j.set_state("choke", "choke");
            self.log(Event::at("t6_jaw_choke", m.xf(), m.yf()));
            if self.level <= 2 && self.tank == 6 {
                self.t6_hint_once_hashed(HINT_CHOKE.0, HINT_CHOKE.1);
            }
            return;
        }
        j.suction_t -= 1;
        if j.suction_t <= 0 {
            self.jaw_gorged(i);
        }
    }

    /// `_gorged`: an unchoked suction heals 3 % per pellet, then the beam.
    pub fn jaw_gorged(&mut self, i: usize) {
        let a = &mut self.aliens[i];
        let j = jm(a);
        let n = j.swallowed;
        j.swallowed = 0;
        a.health = a
            .max_health
            .min(a.health + a.max_health * 0.03 * f64::from(n));
        let (x, y) = (a.x + 80.0, a.y + 80.0);
        self.log(Event::at("t6_jaw_gorged", x, y).with("n", Val::I(i64::from(n))));
        if self.level <= 2 && self.tank == 6 {
            self.t6_hint_once_hashed(HINT_GORGED.0, HINT_GORGED.1);
        }
        self.jaw_begin_charge(i);
    }

    fn jaw_choke(&mut self, i: usize) {
        let stun = ticks(if self.brutal() { 1.3 } else { 2.0 });
        let a = &mut self.aliens[i];
        jaw_integrate(a, 0.0);
        if st(a).t >= ticks(0.8) {
            let j = jm(a);
            j.stun_t = stun;
            j.set_state("stun", "stun");
            let (x, y) = (a.x + 80.0, a.y + 40.0);
            self.log(Event::at("t6_jaw_stun", x, y));
        }
    }

    fn jaw_stun(&mut self, i: usize) {
        let a = &mut self.aliens[i];
        jaw_integrate(a, 0.0);
        let j = jm(a);
        j.stun_t -= 1;
        if j.stun_t <= 0 {
            j.swallowed = 0;
            j.core_hits = 0;
            let cd = self.jaw_cooldown();
            let j = jm(&mut self.aliens[i]);
            j.cd = cd;
            j.set_state("recover", "recover");
        }
    }

    /// `_begin_charge`: face the prey nearest the mouth, then charge (2.5
    /// s; 1.9 s and two beams on Brutal).
    pub fn jaw_begin_charge(&mut self, i: usize) {
        let brutal = self.brutal();
        let tg = self.jaw_nearest(mouth(&self.aliens[i]));
        let a = &mut self.aliens[i];
        if let Some(t) = tg {
            let m = mouth(a);
            if (t.center.xf() - m.xf()) * facing(a) < 0.0 {
                a.last_vx = if t.center.xf() > m.xf() { 1.0 } else { -1.0 };
            }
        }
        let j = jm(a);
        j.shots_left = if brutal { 2 } else { 1 };
        j.core_hits = 0;
        self.jaw_start_charge(i, ticks(if brutal { 1.9 } else { 2.5 }), "charge");
    }

    fn jaw_start_charge(&mut self, i: usize, length: i32, state: &'static str) {
        let a = &mut self.aliens[i];
        let j = jm(a);
        j.charge_len = length;
        j.locked = false;
        j.core_hits = 0;
        j.core_need = 9999;
        j.beam_len = BEAM_LEN;
        j.set_state(state, "charge");
        self.jaw_aim(i);
        let a = &self.aliens[i];
        let (x, y) = (a.x + 80.0, a.y + 80.0);
        self.log(Event::at("t6_jaw_charge", x, y));
        self.t6_hint_now(HINT_CHARGE);
    }

    /// `_aim`: toward the prey nearest the core, at most 0.6 rad off the
    /// facing.
    pub fn jaw_aim(&mut self, i: usize) {
        let a = &self.aliens[i];
        let m = core_pos(a);
        let t = self.jaw_nearest(m);
        let mut dir = V2::new(facing(a), 0.0);
        if let Some(t) = t {
            let d = t.center.sub(m);
            if d.length() > 1.0 {
                let ang = d.angle();
                let base = dir.angle();
                let diff = wrapf(ang - base, -std::f64::consts::PI, std::f64::consts::PI);
                dir = V2::from_angle(base + diff.clamp(-MAX_AIM, MAX_AIM));
            }
        }
        jm(&mut self.aliens[i]).aim = dir;
    }

    fn jaw_charge(&mut self, i: usize) {
        let a = &mut self.aliens[i];
        jaw_integrate(a, 0.0);
        let j = st(a);
        let lock_at = j.charge_len - ticks(0.7);
        if !j.locked {
            if j.t < lock_at {
                self.jaw_aim(i);
            } else {
                let a = &mut self.aliens[i];
                jm(a).locked = true;
                let (x, y) = (a.x + 80.0, a.y + 80.0);
                self.log(Event::at("t6_jaw_lock", x, y));
            }
        }
        let j = st(&self.aliens[i]);
        if j.core_hits >= j.core_need {
            self.jaw_core_break(i);
            return;
        }
        if j.t >= j.charge_len {
            self.jaw_fire(i);
        }
    }

    fn jaw_core_break(&mut self, i: usize) {
        let stun = ticks(if self.brutal() { 1.3 } else { 2.0 });
        let a = &mut self.aliens[i];
        let cp = core_pos(a);
        let j = jm(a);
        j.shots_left = 0;
        j.beam_t = 0;
        j.locked = false;
        j.core_hits = 0;
        j.stun_t = stun;
        j.set_state("stun", "stun");
        let (x, y) = (a.x + 80.0, a.y + 40.0);
        self.log(Event::at("t6_jaw_core_break", cp.xf(), cp.yf()));
        self.log(Event::at("t6_jaw_stun", x, y));
    }

    fn jaw_fire(&mut self, i: usize) {
        let a = &mut self.aliens[i];
        let j = jm(a);
        j.st = "fire";
        j.t = 0;
        j.beam_t = ticks(BEAM_FIRE_S);
        j.beam_hit.clear();
        j.pulse += 1;
        j.set_clip("fire");
        j.shots_left -= 1;
        let (x, y) = (a.x + 80.0, a.y + 80.0);
        self.log(Event::at("t6_jaw_fire", x, y));
    }

    fn jaw_fire_tick(&mut self, i: usize) {
        jaw_integrate(&mut self.aliens[i], 0.0);
        self.jaw_beam_damage(i);
        let j = jm(&mut self.aliens[i]);
        j.beam_t -= 1;
        if j.beam_t <= 0 {
            j.beam_t = 0;
            if j.shots_left > 0 {
                self.jaw_start_charge(i, ticks(1.3), "charge2");
            } else {
                let cd = self.jaw_cooldown();
                let j = jm(&mut self.aliens[i]);
                j.cd = cd;
                j.set_state("recover", "recover");
            }
        }
    }

    /// `_beam_damage`: everything the beam crosses dies, once per beam
    /// (a pet is lost).
    pub fn jaw_beam_damage(&mut self, i: usize) {
        for p in self.jaw_prey() {
            if st(&self.aliens[i]).beam_hit.contains(&p.id) {
                continue;
            }
            let Some(now) = self.prey_by_id(p.id) else {
                continue;
            };
            if beam_hits(&self.aliens[i], self.prey_ellipse(&now)) {
                jm(&mut self.aliens[i]).beam_hit.push(p.id);
                match now.at {
                    Prey::Creature(k) => self.t6_kill_creature(k),
                    at => self.jaw_lose_pet(at),
                }
            }
        }
    }

    fn jaw_recover(&mut self, i: usize) {
        let len = ticks(if self.brutal() { 1.8 } else { 2.5 });
        let a = &mut self.aliens[i];
        a.vx *= 0.9;
        a.vy *= 0.9;
        jaw_integrate(a, 1.0);
        jaw_clamp(a);
        let j = jm(a);
        if j.t >= len {
            j.set_state("swim", "swim");
        }
    }

    /// `core_click`: a click on the glowing mouth while it charges cuts
    /// the beam by 260 px (min 140), one hit per 5 ticks. True when the
    /// click was on the core (counted or not).
    pub fn jaw_core_click(&mut self, i: usize, x: i32, y: i32) -> bool {
        let a = &mut self.aliens[i];
        if !is_jaw(a) || a.t6.jaw.is_none() || !st(a).charging() {
            return false;
        }
        let click = V2::new(f64::from(x), f64::from(y));
        if click.distance_to(core_pos(a)) > CORE_RADIUS && click.distance_to(mouth(a)) > CORE_RADIUS
        {
            return false;
        }
        let j = jm(a);
        if j.core_cd > 0 {
            return true;
        }
        j.core_cd = CORE_HIT_COOLDOWN;
        j.core_hits += 1;
        j.beam_len = BEAM_MIN.max(j.beam_len - BEAM_CUT);
        let n = j.core_hits;
        self.log(
            Event::at("t6_core_hit", f64::from(x), f64::from(y)).with("n", Val::I(i64::from(n))),
        );
        true
    }

    /// `Tank6Jaw.suction_active`: a Jaw is sucking (clicks drop food).
    pub fn jaw_suction_active(&self) -> bool {
        self.aliens
            .iter()
            .any(|a| is_jaw(a) && a.t6.jaw.as_ref().is_some_and(|j| j.st == "suction"))
    }
}

/// `_integrate`: the speed cap (0 stops it), the slow factor and the 1.5
/// divisor.
pub fn jaw_integrate(a: &mut Alien, cap: f64) {
    let sl = a.t6.jaw.as_ref().map_or(1.0, |j| j.slow);
    if cap <= 0.0 {
        a.vx = 0.0;
        a.vy = 0.0;
    } else {
        a.vx = a.vx.clamp(-cap, cap);
        a.vy = a.vy.clamp(-cap, cap);
    }
    a.x += a.vx * sl / a.divisor;
    a.y += a.vy * sl / a.divisor;
}

/// `_clamp_pos`: x −10..490, y 85..290.
pub fn jaw_clamp(a: &mut Alien) {
    a.x = a.x.clamp(-10.0, 490.0);
    a.y = a.y.clamp(85.0, 290.0);
    a.widget_x = a.x as i32;
    a.widget_y = a.y as i32;
}

/// `_face_toward`: a 0.12 nudge toward `wx` beyond a 6-px dead zone.
pub fn jaw_face_toward(a: &mut Alien, wx: f64) {
    let cx = a.x + 80.0;
    if (wx - cx).abs() > 6.0 {
        a.vx += if wx > cx { 0.12 } else { -0.12 };
    }
}

/// `_has_target_ahead`: prey more than 40 px in front of the mouth.
pub fn jaw_has_target_ahead(a: &Alien, centers: &[V2]) -> bool {
    let m = mouth(a);
    centers.iter().any(|c| (c.xf() - m.xf()) * facing(a) > 40.0)
}

/// `_animate`: the charge clip follows the charge; the others play at
/// their speed, looping or holding the last frame; a finished turn flips
/// the facing.
pub fn jaw_animate(a: &mut Alien) {
    let j = jm(a);
    let clip = j.clip;
    let n = frames(clip);
    j.anim_t += 1;
    let mut idx;
    if clip == "charge" {
        idx = ((f64::from(n) * f64::from(j.t) / f64::from(j.charge_len.max(1))) as i32)
            .clamp(0, n - 1);
    } else {
        let fps = FPS.iter().find(|(k, _)| *k == clip).map_or(8.0, |f| f.1);
        idx = (f64::from(j.anim_t) * fps * 0.028) as i32;
        if LOOPS.contains(&clip) {
            idx %= n;
        } else if idx >= n {
            idx = n - 1;
            if clip == "turn" {
                let right = j.turn_dir > 0;
                j.turn_dir = 0;
                j.set_clip("swim");
                a.last_vx = if right { 1.0 } else { -1.0 };
                return;
            }
        }
    }
    if clip == "turn" && j.turn_dir < 0 {
        idx = n - 1 - idx;
    }
    j.fi = idx;
}
