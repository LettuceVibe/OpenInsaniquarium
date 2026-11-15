//! remaster: the tank-6 board state the Abyss Jaw and the tank-6 pets work
//! on (docs/remaster-port/tank6-jaw-pets.md §1).
//!
//! [`T6World`] lives on [`crate::Board`] (`Board::t6w`) and is empty on every
//! board that is not playing tank-6 content. It holds:
//!
//! - the tank-6 pets (ids 24-28, [`crate::pets_t6`]) with their cores and
//!   stun traps;
//! - the tags of aliens made off tank 6.
//!
//! The tank-6 creatures (Bubblefin, Coralback, BellConch) are
//! `Board::guppies` with their `Fish::t6`, their nutrient bubbles and the
//! tank-6 hints are `Board::t6` (`tank6.rs`, `tank6_board.rs`).
//!
//! [`V2`] is Godot's `Vector2`: 32-bit components, arithmetic in `f32`.
//! The remaster computes every position it puts in a `Vector2` that way,
//! and the Jaw's aim, dash and suction pull come out of it.

use crate::food::Food;

/// Godot's `Vector2` (single precision).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct V2 {
    pub x: f32,
    pub y: f32,
}

// The method names follow Godot's `Vector2`.
#[allow(clippy::should_implement_trait)]
impl V2 {
    pub const ZERO: V2 = V2 { x: 0.0, y: 0.0 };
    /// `Vector2(x, y)` from GDScript floats (rounded to `f32`).
    pub fn new(x: f64, y: f64) -> V2 {
        V2 {
            x: x as f32,
            y: y as f32,
        }
    }
    pub fn xf(self) -> f64 {
        f64::from(self.x)
    }
    pub fn yf(self) -> f64 {
        f64::from(self.y)
    }
    pub fn add(self, o: V2) -> V2 {
        V2 {
            x: self.x + o.x,
            y: self.y + o.y,
        }
    }
    pub fn sub(self, o: V2) -> V2 {
        V2 {
            x: self.x - o.x,
            y: self.y - o.y,
        }
    }
    pub fn scale(self, k: f64) -> V2 {
        let k = k as f32;
        V2 {
            x: self.x * k,
            y: self.y * k,
        }
    }
    pub fn length(self) -> f64 {
        f64::from((self.x * self.x + self.y * self.y).sqrt())
    }
    pub fn distance_to(self, o: V2) -> f64 {
        self.sub(o).length()
    }
    pub fn distance_squared_to(self, o: V2) -> f64 {
        let d = self.sub(o);
        f64::from(d.x * d.x + d.y * d.y)
    }
    pub fn normalized(self) -> V2 {
        let l = self.x * self.x + self.y * self.y;
        if l == 0.0 {
            return self;
        }
        let l = l.sqrt();
        V2 {
            x: self.x / l,
            y: self.y / l,
        }
    }
    pub fn dot(self, o: V2) -> f64 {
        f64::from(self.x * o.x + self.y * o.y)
    }
    pub fn angle(self) -> f64 {
        f64::from(self.y.atan2(self.x))
    }
    pub fn from_angle(a: f64) -> V2 {
        let a = a as f32;
        V2 {
            x: a.cos(),
            y: a.sin(),
        }
    }
    pub fn lerp(self, to: V2, w: f64) -> V2 {
        let w = w as f32;
        V2 {
            x: self.x + w * (to.x - self.x),
            y: self.y + w * (to.y - self.y),
        }
    }
}

/// The remaster's `T(seconds)`: ticks of 28 ms, rounded.
pub fn ticks(seconds: f64) -> i32 {
    (seconds * 1000.0 / 28.0).round() as i32
}

/// remaster: an alien's tank-6 counters (`Alien::t6`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AlienT6 {
    /// The remaster's object id (`id`). Aliens made on a tank-6 board take
    /// the board's next id; elsewhere 0 until a tank-6 pet first aims at
    /// the alien ([`T6World::tag`]).
    pub id: u64,
    /// The Abyss Jaw's state (`a["j"]`); `None` for every other alien.
    pub jaw: Option<Box<crate::abyss_jaw::JawState>>,
    /// Riff's aura: ticks of 80 % speed left (`slow_t`).
    pub slow_t: i32,
    /// Riff's strike / Puck's trap: ticks of paralysis left (`par_t`).
    pub par_t: i32,
    /// Iris's mark: player clicks left at ×1.2 damage (`iris`).
    pub iris: i32,
}

impl AlienT6 {
    /// `Tank6Pets.alien_speed`.
    pub fn speed(&self) -> f64 {
        if self.slow_t > 0 { 0.8 } else { 1.0 }
    }
    /// `Tank6Pets.tick_alien`.
    pub fn tick_slow(&mut self) {
        if self.slow_t > 0 {
            self.slow_t -= 1;
        }
    }
    /// `Tank6Pets.paralysed`: true (and one tick used up) while paralysed.
    pub fn paralysed(&mut self) -> bool {
        if self.par_t <= 0 {
            return false;
        }
        self.par_t -= 1;
        true
    }
    /// `Tank6Pets.shot_multiplier`: the damage factor of a hit; a player
    /// click uses up one mark.
    pub fn shot_multiplier(&mut self, from_click: bool) -> f64 {
        if !from_click || self.iris <= 0 {
            return 1.0;
        }
        self.iris -= 1;
        1.2
    }
}

/// A tank-6 creature's 80-px body centre (`Tank6Jaw._fish_center`); the
/// creatures are `Board::guppies` with `Fish::t6` (`tank6_board.rs`).
pub fn fish_center(f: &crate::fish::Fish) -> V2 {
    V2::new(f.x + 40.0, f.y + 40.0)
}

/// The tank-6 kind of a fish, `None` for any other fish.
pub fn creature_kind(f: &crate::fish::Fish) -> Option<crate::tank6::Kind> {
    f.t6.as_ref().map(|t| t.kind)
}

/// A dead alien's core waiting for Puck (`t6.cores`).
#[derive(Debug, Clone, PartialEq)]
pub struct Core {
    pub id: u64,
    pub alien: u64,
    pub kind: i32,
    pub x: f64,
    pub y: f64,
    pub age: i32,
    pub claim: u64,
}

/// A stun trap thrown by Puck (`t6.traps`).
#[derive(Debug, Clone, PartialEq)]
pub struct Trap {
    pub id: u64,
    pub x: f64,
    pub y: f64,
    pub age: i32,
}

/// What Momo carries (`held`).
#[derive(Debug, Clone, PartialEq)]
pub enum Held {
    Food(Food),
    Nutrient,
}

/// The board's tank-6 state (`board["t6"]` and the tank-6 pets).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct T6World {
    /// The tank-6 pets (ids 24-28).
    pub pets: Vec<crate::pets_t6::T6Pet>,
    /// Puck's cores (`None` until the first one drops) and the aliens
    /// that already left one.
    pub cores: Option<Vec<Core>>,
    pub core_ids: Vec<u64>,
    /// Puck's traps (`None` until the first one is thrown).
    pub traps: Option<Vec<Trap>>,
    /// Tags for aliens without an object id (see [`AlienT6::id`]).
    pub next_tag: u64,
}

impl T6World {
    /// An id for an alien made without one: above any object id, so it
    /// never collides, and without using up the board's `next_id`.
    pub fn tag(&mut self) -> u64 {
        self.next_tag += 1;
        (1 << 40) + self.next_tag
    }
}
