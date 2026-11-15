//! remaster: tank 6, the remaster-only sixth tank (shown to players as
//! "Tank 5"): Bubblefin, Coralback and BellConch, nutrient bubbles, pearls
//! and pearl clusters. Spec: `docs/remaster-port/tank6.md`.
//!
//! Tank 6 exists only under `Rules::remaster`. Its creatures are `Fish`
//! with [`crate::fish::FishKind::Bubblefin`] / `Coralback` / `BellConch`
//! in the board's guppy list (the remaster keeps every creature in its one
//! fish list), each carrying a [`T6Fish`] for the tank-6 state. The board
//! side (update, hunger, pearls, clicks, dead end) is in `tank6_board.rs`.
//!
//! The creatures' mouth and pearl positions per animation frame come from
//! the remaster's `data/tank6_geometry.json`, which is remaster content:
//! the app or harness loads it at runtime and hands it over with
//! [`install_geometry`]. Without it a fallback with the same clip timing,
//! the mouth at the cell centre and no pearl offsets is used.

use std::sync::OnceLock;

/// `Tank6.T`: seconds to 28 ms ticks, rounded.
pub fn ticks(seconds: f64) -> i32 {
    (seconds * 1000.0 / 28.0).round() as i32
}

/// The remaster's tuning table (`Tank6.CFG`).
pub mod cfg {
    pub const BUB_RESERVE: i32 = 600;
    pub const CORAL_RESERVE: i32 = 800;
    pub const CONCH_RESERVE: i32 = 1500;
    /// Food points to medium / adult.
    pub const BUB_MID: i32 = 4;
    pub const BUB_ADULT: i32 = 10;
    pub const COIN_S: f64 = 8.0;
    pub const NUTRIENT_S: f64 = 11.0;
    pub const NUTRIENT_LIFE_S: f64 = 15.0;
    pub const NUTRIENT_FEED: i32 = 600;
    pub const RESERVE_CAP_CORAL: i32 = 1100;
    pub const PEARL_LO_S: f64 = 20.0;
    pub const PEARL_HI_S: f64 = 30.0;
    pub const PEARL_VALUE: i32 = 400;
    pub const PEARL_MIN_RESERVE: i32 = 250;
    pub const CONCH_PEARL_FEED: i32 = 450;
    pub const CONCH_CAP: i32 = 1600;
    pub const CONCH_DIGEST_S: f64 = 10.0;
    pub const CONCH_NEED: i32 = 3;
    pub const CLUSTER_VALUE: i32 = 2500;
    pub const SEEK_BELOW: i32 = 700;
}

/// Nutrient bubbles drift toward this height.
pub const NUTRIENT_CEIL: f64 = 175.0;
/// A Coralback's top bound.
pub const CORAL_YMIN: i32 = 125;
/// A ripe pearl's state.
pub const PEARL_RIPE: i32 = 2;
/// The pearl cluster's coin kind ($2500).
pub const CLUSTER_KIND: i32 = 21;
/// Corpse classes (`DEAD_CLASS`): Bubblefin, Coralback, BellConch.
pub const DEAD_CLASS: [i32; 3] = [20, 21, 22];

/// The first wave's selector per stage (`Tank6Waves.FIRST`).
pub const FIRST: [i32; 5] = [3, SEL_JAW, SEL_JAW, SEL_JAW_BALROG, SEL_JAW_BALROG];
pub const FIRST_WAVE_TICKS: [i32; 5] = [5400, 5400, 5900, 7000, 8000];
pub const START_MONEY: [i32; 5] = [200, 200, 300, 400, 500];
/// The Abyss Jaw's alien type.
pub const JAW: i32 = 28;
pub const SEL_JAW: i32 = 28;
pub const SEL_JAW_BALROG: i32 = 29;
pub const SEL_JAW_DESTRUCTOR: i32 = 30;

/// The tank-6 creature kinds, in the remaster's `KINDS` order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Bubblefin,
    Coralback,
    BellConch,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Bubblefin, Kind::Coralback, Kind::BellConch];

    /// The remaster's `kind` name.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Bubblefin => "t6bub",
            Kind::Coralback => "t6coral",
            Kind::BellConch => "t6conch",
        }
    }

    /// The sprite sheet / geometry entry (`sheet_of`).
    pub fn sheet(self) -> &'static str {
        match self {
            Kind::Bubblefin => "bubblefin",
            Kind::Coralback => "coralback",
            Kind::BellConch => "bellconch",
        }
    }

    pub fn dead_class(self) -> i32 {
        DEAD_CLASS[self as usize]
    }
}

/// An animation clip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clip {
    Swim,
    Turn,
    Eat,
    Produce,
    Hungry,
    Dead,
}

impl Clip {
    pub const ALL: [Clip; 6] = [
        Clip::Swim,
        Clip::Turn,
        Clip::Eat,
        Clip::Produce,
        Clip::Hungry,
        Clip::Dead,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Clip::Swim => "swim",
            Clip::Turn => "turn",
            Clip::Eat => "eat",
            Clip::Produce => "produce",
            Clip::Hungry => "hungry",
            Clip::Dead => "dead",
        }
    }
}

/// The one-shot action a creature is playing (`act`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Act {
    #[default]
    None,
    Eat,
    Produce,
    /// Any other value (only a test writes one).
    Other,
}

impl Act {
    pub fn name(self) -> &'static str {
        match self {
            Act::None => "",
            Act::Eat => "eat",
            Act::Produce => "produce",
            Act::Other => "x",
        }
    }

    fn clip(self) -> Clip {
        match self {
            Act::Produce => Clip::Produce,
            _ => Clip::Eat,
        }
    }
}

/// One clip's frames, speed and looping.
#[derive(Debug, Clone, PartialEq)]
pub struct ClipGeo {
    pub frames: Vec<i32>,
    pub fps: f64,
    pub looped: bool,
}

/// One creature sheet's geometry: 320-px sprite cells drawn `draw_w` wide.
#[derive(Debug, Clone, PartialEq)]
pub struct CreatureGeo {
    pub draw_w: f64,
    /// In [`Clip::ALL`] order.
    pub clips: Vec<ClipGeo>,
    /// Mouth point per frame, in cell pixels.
    pub mouth: Vec<[f64; 2]>,
    /// The three pearl slots per frame (Coralback only; empty otherwise).
    pub pearl_slots: Vec<Vec<[f64; 2]>>,
    /// Draw scale per growth stage (Bubblefin only; empty otherwise).
    pub scales: Vec<f64>,
}

/// The creature geometry (`Tank6.geo()["creatures"]`), in [`Kind::ALL`]
/// order.
#[derive(Debug, Clone, PartialEq)]
pub struct Geometry {
    pub creatures: Vec<CreatureGeo>,
}

impl Geometry {
    /// Without the remaster's table: the remaster's clip timing, an 80-px
    /// cell, mouths at the cell centre, pearls on it, no Bubblefin scaling.
    pub fn fallback() -> Self {
        let clip = |first: i32, n: i32, fps: f64, looped: bool| ClipGeo {
            frames: (first..first + n).collect(),
            fps,
            looped,
        };
        let one = CreatureGeo {
            draw_w: 80.0,
            clips: vec![
                clip(0, 10, 8.0, true),
                clip(10, 10, 10.0, false),
                clip(20, 5, 10.0, false),
                clip(25, 5, 8.0, false),
                clip(30, 5, 6.0, true),
                clip(35, 5, 7.0, false),
            ],
            mouth: vec![[160.0, 160.0]; 40],
            pearl_slots: vec![vec![[160.0, 160.0]; 3]; 40],
            scales: vec![1.0; 3],
        };
        Geometry {
            creatures: vec![one.clone(), one.clone(), one],
        }
    }

    pub fn of(&self, k: Kind) -> &CreatureGeo {
        &self.creatures[k as usize]
    }
}

static GEOMETRY: OnceLock<Geometry> = OnceLock::new();
static FALLBACK: OnceLock<Geometry> = OnceLock::new();

/// Use `g` (loaded from the remaster's project) from now on. Only the first
/// call counts. False if a table was installed already.
pub fn install_geometry(g: Geometry) -> bool {
    GEOMETRY.set(g).is_ok()
}

/// The installed geometry, or [`Geometry::fallback`].
pub fn geometry() -> &'static Geometry {
    GEOMETRY
        .get()
        .unwrap_or_else(|| FALLBACK.get_or_init(Geometry::fallback))
}

/// True when the remaster's table was installed.
pub fn has_geometry() -> bool {
    GEOMETRY.get().is_some()
}

static TEXTS: OnceLock<Vec<(i32, String)>> = OnceLock::new();

/// The tank-6 hint lines by hint id (100 and up), from the remaster's
/// project (this repository doesn't carry them). Only the first call counts.
pub fn install_texts(texts: Vec<(i32, String)>) -> bool {
    TEXTS.set(texts).is_ok()
}

/// Hint `id`'s line; empty when the texts were not installed.
pub fn hint_text(id: i32) -> &'static str {
    TEXTS
        .get()
        .and_then(|t| t.iter().find(|(i, _)| *i == id))
        .map_or("", |(_, s)| s.as_str())
}

/// One of a Coralback's three pearl slots.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Pearl {
    /// 0 empty (waiting `-p` ticks), 1 growing, 2 ripe.
    pub s: i32,
    pub p: i32,
    /// Growth ticks needed.
    pub need: i32,
    /// Generation: bumped every time the slot restarts.
    pub generation: i32,
    /// The id of the BellConch biting it (−1: a click), 0 none.
    pub claim: i64,
    pub claim_t: i32,
}

/// A pearl slot of a Coralback (`{"cid", "slot", "generation"}`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PearlRef {
    pub cid: u64,
    pub slot: usize,
    pub generation: i32,
}

/// A tank-6 creature's own state (the remaster's extra fields).
#[derive(Debug, Clone, PartialEq)]
pub struct T6Fish {
    pub kind: Kind,
    /// Growth stage `g`: 0 baby, 1 medium, 2 adult.
    pub g: i32,
    pub clip: Clip,
    /// Frame index into the sheet.
    pub fi: i32,
    pub anim_t: i32,
    /// +1 turning to face right, −1 to face left, 0 not turning.
    pub turn_dir: i32,
    pub act: Act,
    pub act_t: i32,
    /// The produce animation's event already happened.
    pub fired: bool,
    /// Ticks toward the next nutrient bubble.
    pub nut_cnt: i32,
    /// This tick's extra pet boost (`boost_now`).
    pub boost_now: i32,
    pub pearls: [Pearl; 3],
    /// BellConch: pearls eaten toward a cluster.
    pub eaten: i32,
    pub digest: i32,
    pub target: Option<PearlRef>,
    pub bite_slot: Option<PearlRef>,
    /// Taro's production bonus accumulator (`boost_acc`); `None` until
    /// the creature is first in Taro's aura (`pets_t6.rs`).
    pub boost_acc: Option<f64>,
}

impl T6Fish {
    pub fn new(kind: Kind) -> Self {
        T6Fish {
            kind,
            g: if kind == Kind::Bubblefin { 0 } else { 2 },
            clip: Clip::Swim,
            fi: 0,
            anim_t: 0,
            turn_dir: 0,
            act: Act::None,
            act_t: 0,
            fired: false,
            nut_cnt: 0,
            boost_now: 0,
            pearls: [Pearl::default(); 3],
            eaten: 0,
            digest: 0,
            target: None,
            bite_slot: None,
            boost_acc: None,
        }
    }

    /// `_set_clip`.
    pub fn set_clip(&mut self, c: Clip) {
        self.clip = c;
        self.anim_t = 0;
    }

    /// `_clip_done`: a one-shot clip ended. `facing` is the creature's.
    pub fn clip_done(&mut self, facing: &mut f64) {
        match self.clip {
            Clip::Turn => {
                *facing = if self.turn_dir > 0 { 1.0 } else { -1.0 };
                self.turn_dir = 0;
                self.set_clip(Clip::Swim);
            }
            Clip::Eat | Clip::Produce => {
                self.act = Act::None;
                self.act_t = 0;
                self.set_clip(Clip::Swim);
            }
            _ => {}
        }
    }

    /// The clip `animate` wants now (`want`).
    pub fn wanted_clip(&self, hunger: i32) -> Clip {
        if self.clip == Clip::Turn {
            Clip::Turn
        } else if self.act != Act::None {
            self.act.clip()
        } else if hunger < 300 {
            Clip::Hungry
        } else {
            Clip::Swim
        }
    }

    /// `body_scale`: a Bubblefin is drawn smaller while it grows.
    pub fn body_scale(&self) -> f64 {
        if self.kind == Kind::Bubblefin {
            let s = &geometry().of(Kind::Bubblefin).scales;
            s.get(self.g.clamp(0, 2) as usize).copied().unwrap_or(1.0)
        } else {
            1.0
        }
    }

    /// `draw_width`.
    pub fn draw_width(&self) -> f64 {
        geometry().of(self.kind).draw_w * self.body_scale()
    }
}

/// `pearl_level`: a pearl's drawn growth, 0-2 growing, 3 ripe.
pub fn pearl_level(pl: &Pearl) -> i32 {
    if pl.s == PEARL_RIPE {
        return 3;
    }
    2.min((3.0 * f64::from(pl.p) / f64::from(pl.need.max(1))) as i32)
}

/// `claim_pearl`: `by` takes slot `slot` if it is ripe, of generation
/// `generation` and unclaimed.
pub fn claim_pearl(pearls: &mut [Pearl; 3], slot: usize, generation: i32, by: i64) -> bool {
    let pl = &mut pearls[slot];
    if pl.s != PEARL_RIPE || pl.generation != generation || pl.claim != 0 {
        return false;
    }
    pl.claim = by;
    pl.claim_t = 0;
    true
}

/// `_reset_pearl`: the slot restarts empty with a new generation, waiting
/// 0-6 s (`wait` is one draw below `ticks(6)`, from `next`).
pub fn reset_pearl(pl: &mut Pearl, next: impl FnOnce(u32) -> u32) {
    let wait = next(ticks(6.0) as u32) as i32;
    pl.s = 0;
    pl.p = -wait;
    pl.generation += 1;
    pl.claim = 0;
}

/// A nutrient bubble.
#[derive(Debug, Clone, PartialEq)]
pub struct Nut {
    pub id: u64,
    pub x: f64,
    pub y: f64,
    pub age: i32,
    /// The Coralback heading for it (0: none).
    pub claim: u64,
}

/// The board's tank-6 state (`board["t6"]`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct T6Board {
    pub nuts: Vec<Nut>,
    /// The view's pop effects (`pops`); the sim never adds any.
    pub pops: Vec<(f64, f64)>,
    pub first_adult: bool,
    pub conch_hint: bool,
    /// The tank-6 hint ids shown on this board (100 and up; the board's
    /// one-time hint bytes stop at 0x35).
    pub hints_shown: Vec<i32>,
}

/// A creature's box (`w`, `h`): an 80-px square, (`x`, `y`) its corner.
pub const CELL: f64 = 80.0;

/// Where a 320-px sprite-cell point lands in the tank for a creature of
/// `kind` at (`x`, `y`) facing `facing`, playing `clip` (`cell_point`):
/// mirrored when facing right, except while turning.
pub fn cell_point(t: &T6Fish, x: f64, y: f64, facing: f64, local: [f64; 2]) -> (f64, f64) {
    let dw = t.draw_width();
    let mut lx = local[0];
    if facing > 0.0 && t.clip != Clip::Turn {
        lx = 320.0 - lx;
    }
    let (cx, cy) = (x + CELL * 0.5, y + CELL * 0.5);
    (
        cx - dw * 0.5 + lx * dw / 320.0,
        cy - dw * 0.5 + local[1] * dw / 320.0,
    )
}

/// The mouth of a creature (`mouth`).
pub fn mouth(t: &T6Fish, x: f64, y: f64, facing: f64) -> (f64, f64) {
    let g = geometry().of(t.kind);
    let m = g
        .mouth
        .get(t.fi.max(0) as usize)
        .copied()
        .unwrap_or([160.0, 160.0]);
    cell_point(t, x, y, facing, m)
}

/// Pearl slot `slot` of a Coralback (`pearl_point`).
pub fn pearl_point(t: &T6Fish, x: f64, y: f64, facing: f64, slot: usize) -> (f64, f64) {
    let g = geometry().of(Kind::Coralback);
    let p = g
        .pearl_slots
        .get(t.fi.max(0) as usize)
        .and_then(|s| s.get(slot))
        .copied()
        .unwrap_or([160.0, 160.0]);
    cell_point(t, x, y, facing, p)
}

/// `Tank6Waves.reroll`: the next wave's selector on stage `stage`
/// (`next` draws from the board's RNG); other stages keep `sel`.
pub fn reroll(stage: i32, sel: i32, mut next: impl FnMut() -> u32) -> i32 {
    match stage {
        1 => 3,
        2 => SEL_JAW,
        3 => {
            if next() & 1 != 0 {
                SEL_JAW
            } else {
                4
            }
        }
        4 => {
            if next() & 1 != 0 {
                SEL_JAW_BALROG
            } else {
                11
            }
        }
        5 => match next() % 5 {
            0 | 1 => SEL_JAW_BALROG,
            2 | 3 => SEL_JAW_DESTRUCTOR,
            _ => 8,
        },
        _ => sel,
    }
}

/// `Tank6Waves.spawn`: the enemies a pair selector brings, as (type, at A
/// or B); `None` for a selector the caller handles itself.
pub fn wave_pair(sel: i32) -> Option<[(i32, bool); 2]> {
    match sel {
        SEL_JAW_BALROG => Some([(JAW, false), (3, true)]),
        SEL_JAW_DESTRUCTOR => Some([(JAW, false), (5, true)]),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seconds_round_to_ticks() {
        assert_eq!(ticks(1.0), 36);
        assert_eq!(ticks(8.0), 286);
        assert_eq!(ticks(11.0), 393);
        assert_eq!(ticks(15.0), 536);
    }

    #[test]
    fn pearl_levels() {
        let pl = |p| Pearl {
            s: 1,
            p,
            need: 800,
            ..Pearl::default()
        };
        assert_eq!(pearl_level(&pl(266)), 0);
        assert_eq!(pearl_level(&pl(267)), 1);
        assert_eq!(pearl_level(&pl(2000)), 2);
    }

    #[test]
    fn clip_done_turns_and_ends_actions() {
        let mut t = T6Fish::new(Kind::Bubblefin);
        let mut face = 1.0;
        t.clip = Clip::Turn;
        t.turn_dir = -1;
        t.clip_done(&mut face);
        assert_eq!((t.clip, face, t.turn_dir), (Clip::Swim, -1.0, 0));
    }
}
