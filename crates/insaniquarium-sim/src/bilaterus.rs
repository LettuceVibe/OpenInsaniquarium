//! The Bilaterus (`Sexy::Bilaterus`, type 0x17, list `board+0xf4`): wave
//! kind 8 on tank 4. Spec: `docs/remaster-port/tank4.md` §4 (`remaster`:
//! read from the Godot remaster's decompiled GDScript, not the original).
//!
//! A chain of two heads and six bones, each 80 × 80. Only the leading head
//! (`head_a`) takes damage; it chases fish while every part (but the
//! following head) eats what it touches. Every 1000 ticks the heads swap
//! roles. Killing both heads kills it.

use sexy_core::rand::MtRand;

const X_MIN: f64 = 10.0;
const X_MAX: f64 = 540.0;
const Y_MIN: f64 = 95.0;
const Y_MAX: f64 = 370.0;

/// One head or bone.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    /// Wander target velocity (leading head).
    pub tvx: f64,
    pub tvy: f64,
    /// Last non-zero vx (its sign picks the sprite column).
    pub face: f64,
    /// Speed divisor (0.8).
    pub divisor: f64,
    /// Wander direction 0..=9 (0..3 set a target velocity).
    pub dir: i32,
    /// Wander re-roll timer (every 21 ticks).
    pub t70: i32,
    pub hp: f64,
    /// Hit cooldown after a laser hit (drawn as the "hit" row).
    pub hit_cd: i32,
    /// No eating until 0 (100 from the spawn).
    pub contact_cd: i32,
    /// Sampled velocity / position of the part ahead (followers).
    pub sx: f64,
    pub sy: f64,
    pub tx: f64,
    pub ty: f64,
    /// Resample counter (every 12 ticks).
    pub samp: i32,
    /// Swap bookkeeping (`left`).
    pub left: bool,
    pub widget_x: i32,
    pub widget_y: i32,
}

impl Part {
    /// `_bil_part`: one draw (`r & 1 == 0` → facing left).
    fn new(x: i32, y: i32, rng: &mut MtRand) -> Self {
        let mut p = Part {
            x: f64::from(x),
            y: f64::from(y),
            vx: 0.0,
            vy: -0.5,
            tvx: 0.0,
            tvy: 0.0,
            face: 1.0,
            divisor: 0.8,
            dir: 0,
            t70: 0,
            hp: 100.0,
            hit_cd: 0,
            contact_cd: 100,
            sx: 0.0,
            sy: 0.0,
            tx: 0.0,
            ty: 0.0,
            samp: 12,
            left: false,
            widget_x: x,
            widget_y: y,
        };
        if rng.next_u31() & 1 == 0 {
            p.vx = -0.1;
            p.face = -1.0;
        }
        p
    }

    fn approach_down_first(v: &mut f64, target: f64, step: f64) {
        if target < *v {
            *v -= step;
        }
        if *v < target {
            *v += step;
        }
    }

    fn approach(v: &mut f64, target: f64, step: f64) {
        if *v < target {
            *v += step;
        }
        if target < *v {
            *v -= step;
        }
    }

    /// `_bil_integrate`.
    fn integrate(&mut self) {
        self.x += self.vx / self.divisor;
        self.y += self.vy / self.divisor;
        self.widget_x = self.x as i32;
        self.widget_y = self.y as i32;
    }

    /// The heads' bounds (with velocity changes).
    fn bound_head(&mut self) {
        if self.x < X_MIN {
            self.x = X_MIN;
            self.tvx = 1.5;
            self.vx = 0.0;
        }
        if X_MAX < self.x {
            self.x = X_MAX;
            self.tvx = -1.5;
            self.vx = 0.0;
        }
        if Y_MAX < self.y {
            self.y = Y_MAX;
            self.vy = 0.0;
        }
        if self.y < Y_MIN {
            self.y = Y_MIN;
            self.vy = 0.0;
        }
    }

    fn leash(&mut self, dx: f64) {
        if self.x < self.tx - dx {
            self.x = self.tx - dx;
        }
        if self.tx + dx < self.x {
            self.x = self.tx + dx;
        }
        if self.y < self.ty - 20.0 {
            self.y = self.ty - 20.0;
        }
        if self.ty + 20.0 < self.y {
            self.y = self.ty + 20.0;
        }
    }

    /// Centre for contact and targeting.
    fn centre(&self) -> (i32, i32) {
        (self.widget_x + 40, self.widget_y + 40)
    }
}

/// What a Bilaterus sees of a fish: its widget box and whether it is
/// sheltered (by Wadsworth) or an Ultravore. `gone` is set when eaten.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Prey {
    pub widget_x: i32,
    pub widget_y: i32,
    pub size: i32,
    pub ultravore: bool,
    pub sheltered: bool,
    pub gone: bool,
}

/// remaster: one record of the remaster's event queue a Bilaterus tick
/// makes, in order (the board turns them into `event::Event`s).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BilEvent {
    /// `_bil_swap` / the spawn's "rattle".
    Rattle,
    /// `_bil_contact` ate prey `i` ("eaten" at the fish).
    Ate(usize),
    /// `_bil_head_dies`: "explosion" at the head's position.
    Explosion(f64, f64),
}

impl BilEvent {
    /// The remaster record; `prey_at` is where the eaten prey was (`None`
    /// for a pet, whose record `_lose_pet` makes).
    pub fn record(self, prey_at: Option<(f64, f64)>) -> Option<crate::event::Event> {
        use crate::event::Event;
        match self {
            BilEvent::Rattle => Some(Event::new("rattle")),
            BilEvent::Explosion(x, y) => Some(Event::at("explosion", x, y)),
            BilEvent::Ate(_) => prey_at.map(|(x, y)| Event::at("eaten", x, y)),
        }
    }
}

/// What a Bilaterus tick asks the board to do.
#[derive(Debug, Default, PartialEq)]
pub struct BilOut {
    /// remaster: the event records of this tick, in order.
    pub events: Vec<BilEvent>,
    /// RATTLE sounds (spawn, swaps).
    pub rattles: u32,
    /// Fish eaten this tick (indices into the prey list), in order.
    pub ate: Vec<usize>,
    /// The first head died: an explosion at this widget position.
    pub explosion: Option<(i32, i32)>,
    /// Both heads are dead: a $200 coin (kind 4) at this position; remove
    /// the Bilaterus.
    pub died: Option<(i32, i32)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Bilaterus {
    /// 15 frozen ticks after the warp-in.
    pub delay: i32,
    /// Ticks since the last swap (swaps past 999).
    pub swap_t: i32,
    /// The first head is dead.
    pub one_head: bool,
    /// The leading head (only it takes damage).
    pub head_a: Option<Part>,
    /// The following head.
    pub head_b: Option<Part>,
    /// Bone 0 is next to `head_a`.
    pub bones: [Part; 6],
}

impl Bilaterus {
    /// `create_bilaterus` (tank4.md §4.1): 11 draws.
    pub fn new(x: i32, y: i32, rng: &mut MtRand, out: &mut BilOut) -> Self {
        let mut a = Part::new(x, y, rng);
        a.dir = rng.next_range(10) as i32;
        let mut b = Part::new(x, y, rng);
        b.dir = rng.next_range(10) as i32;
        let bones = std::array::from_fn(|_| {
            let mut p = Part::new(x, y, rng);
            p.hp = 0.0;
            p
        });
        let mut bil = Bilaterus {
            delay: 15,
            swap_t: 0,
            one_head: false,
            head_a: Some(a),
            head_b: Some(b),
            bones,
        };
        if rng.next_u31() & 1 == 0 {
            bil.swap(out);
        } else {
            out.rattles += 1;
            out.events.push(BilEvent::Rattle);
        }
        bil
    }

    /// `_bil_swap` + `_bil_head_aim` (tank4.md §4.3). No RNG.
    fn swap(&mut self, out: &mut BilOut) {
        out.rattles += 1;
        out.events.push(BilEvent::Rattle);
        std::mem::swap(&mut self.head_a, &mut self.head_b);
        let (Some(a), Some(b)) = (&mut self.head_a, &mut self.head_b) else {
            return;
        };
        a.face = -a.face;
        b.face = -b.face;
        a.vx = 0.0;
        b.vx = 0.0;
        let tail_x = self.bones[5].x;
        a.left = a.x - tail_x < 0.0;
        b.left = b.x - tail_x < 0.0;
        self.bones.reverse();
        Self::aim(a, &self.bones[5]);
        for i in 0..5 {
            let (pvx, pvy, px, py) = if i == 0 {
                (a.vx, a.vy, a.x, a.y)
            } else {
                let p = &self.bones[i - 1];
                (p.vx, p.vy, p.x, p.y)
            };
            let bn = &mut self.bones[i];
            (bn.sx, bn.sy, bn.tx, bn.ty) = (pvx, pvy, px, py);
            bn.face = -bn.face;
            bn.vx = 0.0;
        }
        Self::aim(b, &self.bones[5]);
    }

    fn aim(h: &mut Part, tail: &Part) {
        h.vx = if h.left { -1.5 } else { 1.5 };
        (h.sx, h.sy, h.tx, h.ty) = (tail.vx, tail.vy, tail.x, tail.y);
        h.left = h.x - tail.x < 0.0;
    }

    /// `update_bilaterus` (tank4.md §4.2).
    pub fn update(&mut self, prey: &mut [Prey], rng: &mut MtRand, out: &mut BilOut) {
        if self.delay != 0 {
            self.delay -= 1;
            return;
        }
        self.swap_t += 1;
        if !self.one_head && self.swap_t > 999 {
            self.swap(out);
            self.swap_t = 0;
        }
        if let Some(mut a) = self.head_a.take() {
            Self::lead(&mut a, prey, rng, out);
            self.head_a = Some(a);
        }
        if let Some(a) = &self.head_a {
            let head = (a.vx, a.vy, a.x, a.y);
            for i in 0..6 {
                let prev = if i == 0 {
                    head
                } else {
                    let p = &self.bones[i - 1];
                    (p.vx, p.vy, p.x, p.y)
                };
                Self::bone(&mut self.bones[i], i, prev, prey, out);
            }
        }
        if let Some(b) = &mut self.head_b {
            let t = &self.bones[5];
            Self::follow(b, (t.vx, t.vy, t.x, t.y));
        }
        if self.head_a.as_ref().is_some_and(|a| a.hp <= 0.0) {
            self.head_dies(out);
        }
    }

    /// The leading head (`_bil_head`, role true).
    fn lead(h: &mut Part, prey: &mut [Prey], rng: &mut MtRand, out: &mut BilOut) {
        let mut hunted = false;
        if prey.iter().any(|p| !p.gone) {
            // Target (`_bil_target`): nearest unsheltered fish by centre.
            let (cx, cy) = h.centre();
            let mut best = 100_000_000;
            let mut target = None;
            for (i, p) in prey.iter().enumerate() {
                if p.gone || p.sheltered {
                    continue;
                }
                let dx = cx - p.size / 2 - p.widget_x;
                let dy = cy - p.size / 2 - p.widget_y;
                let d = dy.wrapping_mul(dy).wrapping_add(dx.wrapping_mul(dx));
                if d < best {
                    best = d;
                    target = Some(i);
                }
            }
            if let Some(t) = target {
                hunted = true;
                // +40 even for a 160-wide Ultravore (tank4.md §4.2.1).
                let tx = f64::from(prey[t].widget_x + 40);
                let ty = f64::from(prey[t].widget_y + 40);
                let cx = h.x + 40.0;
                if cx <= tx {
                    if cx < tx && h.vx < 1.8 {
                        h.vx += 0.1;
                    }
                } else if -1.8 < h.vx {
                    h.vx -= 0.1;
                }
                let cy = h.y + 40.0;
                if cy <= ty {
                    if cy < ty && h.vy < 1.8 {
                        h.vy += 0.1;
                    }
                } else if -1.8 < h.vy {
                    h.vy -= 0.1;
                }
                if h.contact_cd < 1 {
                    Self::contact(h, prey, out);
                }
            }
        }
        if !hunted {
            match h.dir {
                0 => h.tvx = -1.5,
                1 => h.tvx = 1.5,
                2 => h.tvy = -1.5,
                3 => h.tvy = 1.5,
                _ => {}
            }
            // C35: the wander steps down first, then up (`_bil_head`).
            Part::approach_down_first(&mut h.vx, h.tvx, 0.1);
            Part::approach_down_first(&mut h.vy, h.tvy, 0.1);
            h.t70 += 1;
            if h.t70 > 20 {
                h.t70 = 0;
                if rng.next_range(5) == 0 {
                    h.dir = (rng.next_u31() & 3) as i32;
                }
            }
        }
        Self::finish_head(h);
    }

    /// The following head (`_bil_head`, role false): trails bone 5.
    fn follow(h: &mut Part, (tvx, tvy, tx, ty): (f64, f64, f64, f64)) {
        h.samp += 1;
        if h.samp > 11 {
            h.samp = 0;
            (h.sx, h.sy) = (tvx, tvy);
        }
        (h.tx, h.ty) = (tx, ty);
        Part::approach(&mut h.vx, h.sx, 0.02);
        Part::approach(&mut h.vy, h.sy, 0.02);
        h.leash(40.0);
        Self::finish_head(h);
    }

    fn finish_head(h: &mut Part) {
        h.bound_head();
        h.integrate();
        if h.hit_cd > 0 {
            h.hit_cd -= 1;
        }
        if h.contact_cd > 0 {
            h.contact_cd -= 1;
        }
        #[allow(clippy::float_cmp)]
        if h.vx != 0.0 {
            h.face = h.vx;
        }
    }

    /// A bone (`_bil_bone`): trails the part ahead, eats what it touches.
    fn bone(
        b: &mut Part,
        i: usize,
        (pvx, pvy, px, py): (f64, f64, f64, f64),
        prey: &mut [Prey],
        out: &mut BilOut,
    ) {
        b.samp += 1;
        if b.samp > 11 {
            b.samp = 0;
            (b.sx, b.sy) = (pvx, pvy);
        }
        (b.tx, b.ty) = (px, py);
        Part::approach(&mut b.vx, b.sx, 0.02);
        Part::approach(&mut b.vy, b.sy, 0.02);
        b.leash(if i == 0 { 40.0 } else { 30.0 });
        b.x = b.x.clamp(X_MIN, X_MAX);
        b.y = b.y.clamp(Y_MIN, Y_MAX);
        b.integrate();
        if b.contact_cd > 0 {
            b.contact_cd -= 1;
        }
        if b.contact_cd < 1 {
            Self::contact(b, prey, out);
        }
    }

    /// `_bil_contact`: the first fish whose centre is within 30 (70 for an
    /// Ultravore) on both axes is eaten. No shelter check.
    fn contact(p: &Part, prey: &mut [Prey], out: &mut BilOut) {
        let (cx, cy) = p.centre();
        for (i, f) in prey.iter_mut().enumerate() {
            if f.gone {
                continue;
            }
            let lim = if f.ultravore { 70 } else { 30 };
            let dx = cx - f.size / 2 - f.widget_x;
            let dy = cy - f.size / 2 - f.widget_y;
            if -lim < dx && dx < lim && -lim < dy && dy < lim {
                f.gone = true;
                out.ate.push(i);
                out.events.push(BilEvent::Ate(i));
                return;
            }
        }
    }

    /// `_bil_head_dies` (tank4.md §4.6).
    fn head_dies(&mut self, out: &mut BilOut) {
        if !self.one_head {
            self.swap(out);
            self.head_b = None;
            self.one_head = true;
            // remaster: the explosion is at the surviving (new leading) head.
            if let Some(a) = &self.head_a {
                out.explosion = Some((a.widget_x, a.widget_y));
                out.events.push(BilEvent::Explosion(a.x, a.y));
            }
            return;
        }
        if let Some(a) = self.head_a.take() {
            out.died = Some((a.widget_x + 25, a.widget_y + 25));
            out.events.push(BilEvent::Explosion(a.x, a.y));
        }
    }

    /// Is (`x`, `y`) strictly inside the leading head?
    pub fn head_contains(&self, x: i32, y: i32) -> bool {
        self.head_a.as_ref().is_some_and(|h| {
            let (fx, fy) = (f64::from(x), f64::from(y));
            h.x < fx && fx < h.x + 80.0 && h.y < fy && fy < h.y + 80.0
        })
    }

    /// `bilaterus_hit` (tank4.md §4.5): a laser click on the leading head.
    /// Returns true on a hit (knockback, `laser × 2 + 2` damage, hit
    /// cooldown 10); `out` reports a head death.
    pub fn hit(&mut self, x: i32, y: i32, laser: i32, out: &mut BilOut) -> bool {
        let Some(h) = &mut self.head_a else {
            return false;
        };
        let (fx, fy) = (f64::from(x), f64::from(y));
        if !(h.x < fx && fx < h.x + 80.0 && h.y < fy && fy < h.y + 80.0) || h.hit_cd >= 1 {
            return false;
        }
        let d = h.divisor;
        let (e1, e2) = (h.x + 30.0, h.x + 50.0);
        let (t, b) = (h.y + 30.0, h.y + 50.0);
        if fx < e1 && fy < t {
            (h.vx, h.vy) = (3.5 * d, 3.5 * d);
        } else if fx < e1 && fy < b {
            h.vx = 4.0 * d;
        } else if fx < e1 {
            (h.vx, h.vy) = (3.5 * d, -3.5 * d);
        } else if fx < e2 && fy < t {
            h.vy = 4.0 * d;
        } else if fx > e2 && fy > b {
            (h.vx, h.vy) = (-3.5 * d, -3.5 * d);
        } else if fx > e2 && fy < t {
            (h.vx, h.vy) = (-3.5 * d, 3.5 * d);
        } else if fx > e2 {
            h.vx = -4.0 * d;
        } else if fy > b {
            h.vy = -4.0 * d;
        }
        h.hp -= f64::from(laser * 2 + 2);
        h.hit_cd = 10;
        if h.hp <= 0.0 {
            self.head_dies(out);
        }
        true
    }

    /// Gash's bite (tank4.md §4.5): 3 HP off the leading head, no
    /// knockback or cooldown.
    pub fn bite(&mut self, out: &mut BilOut) {
        let Some(h) = &mut self.head_a else { return };
        h.hp -= 3.0;
        if h.hp <= 0.0 {
            self.head_dies(out);
        }
    }

    /// remaster: C10, `_bil_contact` on the leading head alone (no move):
    /// the first prey it touches is eaten.
    pub fn lead_contact(&self, prey: &mut [Prey], out: &mut BilOut) {
        if let Some(h) = &self.head_a {
            Self::contact(h, prey, out);
        }
    }

    /// The leading head's widget position.
    pub fn head(&self) -> Option<(i32, i32)> {
        self.head_a.as_ref().map(|h| (h.widget_x, h.widget_y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prey_at(x: i32, y: i32) -> Prey {
        Prey {
            widget_x: x,
            widget_y: y,
            size: 80,
            ultravore: false,
            sheltered: false,
            gone: false,
        }
    }

    #[test]
    fn spawn_makes_eleven_draws() {
        let mut a = MtRand::new(7);
        let mut b = MtRand::new(7);
        let mut out = BilOut::default();
        let bil = Bilaterus::new(200, 200, &mut a, &mut out);
        for _ in 0..11 {
            b.next_u31();
        }
        assert_eq!(a.next_u31(), b.next_u31());
        assert_eq!(out.rattles, 1);
        assert!(bil.head_a.is_some() && bil.head_b.is_some());
    }

    #[test]
    fn hunts_and_eats_a_fish_then_dies_to_lasers() {
        let mut rng = MtRand::new(3);
        let mut out = BilOut::default();
        let mut bil = Bilaterus::new(100, 200, &mut rng, &mut out);
        let mut prey = vec![prey_at(300, 200)];
        let mut ate = false;
        for _ in 0..2000 {
            let mut out = BilOut::default();
            bil.update(&mut prey, &mut rng, &mut out);
            if !out.ate.is_empty() {
                ate = true;
                break;
            }
        }
        assert!(ate, "the Bilaterus reaches and eats the fish");
        // Laser it to death: both heads.
        let mut died = None;
        for _ in 0..200 {
            let Some((hx, hy)) = bil.head() else { break };
            let mut out = BilOut::default();
            bil.hit(hx + 40, hy + 40, 2, &mut out);
            if out.died.is_some() {
                died = out.died;
                break;
            }
            for p in bil.head_a.iter_mut() {
                p.hit_cd = 0;
            }
        }
        assert!(died.is_some() && bil.one_head && bil.head_a.is_none());
    }
}
