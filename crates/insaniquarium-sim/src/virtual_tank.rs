//! The Virtual Tank's persistent model: the tank record (upgrades,
//! settings, backdrops, store seed) and one [`VtFish`] per owned fish with
//! its name, mood, meals today, growth and shell-drop counters; the days
//! and mood rules, shell drops, buying and selling, and the save text.
//!
//! Spec: `docs/re/sim/virtual-tank-sim.md` (Deluxe 1.1, `static`): the
//! per-fish record, birth init, the day reconcile, meal credit, growth,
//! shell drops, sell value and mood labels. The VT follows Deluxe whatever
//! the Options "Remastered" toggle says. Where the Deluxe spec leaves
//! something open the port's earlier (remaster-derived,
//! `docs/remaster-port/virtual-tank.md`) behaviour is kept and marked. The
//! sim never reads a clock: the app passes the local day number
//! ([`day_number`]) and the Unix time in.

use sexy_core::rand::MtRand;

use crate::vt_bio;
use crate::vt_store::{FishOffer, Offer, OfferKind, Upgrade};

/// Fish allowed without / with the Bubbulator (`0x0053a890`: 10, or 20
/// with `profile+0x90`).
pub const CAPACITY: usize = 10;
pub const CAPACITY_BUBBULATOR: usize = 20;
/// Credited meals per day (`0x004d6f90`).
pub const FEEDS_PER_DAY: i32 = 3;
pub const MOOD_MAX: i32 = 6;
/// Shell-drop interval: `Rand() % 200 + 4320` per fish (`0x004d71d0`),
/// minus 540 per mood point while above 360, never below 360
/// (`0x004d7100`).
pub const DROP_BASE_MIN: i32 = 4320;
pub const DROP_MOOD_STEP: i32 = 540;
pub const DROP_INTERVAL_FLOOR: i32 = 360;
/// A hungry fish (hunger < 0) holds its drop timer this far short.
pub const DROP_HUNGRY_HOLD: i32 = 90;
/// Backdrop price and resale (store spec; `0x00519470`).
pub const BACKDROP_PRICE: i32 = 15_000;
pub const BACKDROP_RESALE: i32 = 10_000;
/// Click pellets at once: `clamp(guppies + breeders, 5, 9)` (`0x0053a4f0`,
/// global `0x005df58c`); see [`max_pellets`].
pub const PELLETS_MIN: usize = 5;
pub const PELLETS_MAX: usize = 9;
/// The port's old fixed limits (remaster), kept for callers that predate
/// the census rules: the most pellets ([`PELLETS_MAX`]) and a feeder cap
/// only used for pets' babies (Prego), which Deluxe doesn't limit.
pub const MAX_PELLETS: usize = PELLETS_MAX;
pub const MAX_FEEDERS: usize = 4;
/// Seconds a full refund lasts after purchase (`0x004d68d0`).
pub const REFUND_SECONDS: i64 = 86_400;
/// Away longer than this (or the clock went back) and the transient
/// objects are cleared on load (`0x005437b0`).
pub const AWAY_CLEAR_SECONDS: i64 = 120;
/// Board ticks between the all-fish day reconciles (`board+0x444 & 0x7ff`).
pub const RECONCILE_TICKS: u32 = 2048;
/// Hunger the record holds before its body first sets it.
pub const HUNGER_UNSET: i32 = i32::MIN;
/// A breeder's birth interval in the VT (`0x004f4030`).
pub const BREED_INTERVAL: i32 = 2160;
/// The Gekko special's food spawn interval (`+0x124 == 2`).
pub const GEKKO_FOOD_INTERVAL: i32 = 540;
/// Hometowns and interests rolled at birth (`0x004d66a0`): hometown
/// `% 374 + 1`, interests `% 331`.
pub const HOMETOWN_ROLL: u32 = 374;
pub const INTEREST_ROLL: u32 = 331;

/// Birth init (`0x004d6720`) on a record whose `born_time` is set: the
/// day fields (last reconciled = `day`, care anchor = `day − 1`), mood 3,
/// then the global-stream draws: mood-label variant `% 1000`, date
/// variant `% 12`, hometown `% 374 + 1`, three distinct interests `% 331`
/// (each redrawn while it repeats an earlier one).
pub fn birth_init(f: &mut VtFish, day: i64, rng: &mut MtRand) {
    f.last_reconciled_day = day;
    f.care_day_anchor = day - 1;
    f.mood = 3;
    f.mood_variant = (rng.next_u31() % 1000) as i32;
    f.date_variant = (rng.next_u31() % 12) as i32;
    f.hometown = (rng.next_u31() % HOMETOWN_ROLL + 1) as i32;
    let mut k = 0;
    while k < 3 {
        let v = (rng.next_u31() % INTEREST_ROLL) as i32;
        if !f.interests[..k].contains(&v) {
            f.interests[k] = v;
            k += 1;
        }
    }
}

/// Click pellets allowed with `n` guppies and breeders shown
/// (`0x0053a4f0`): 5..9.
pub fn max_pellets(n: usize) -> usize {
    n.clamp(PELLETS_MIN, PELLETS_MAX)
}

/// Shells for a coin kind in the VT (`0x004d53a0`); 0 for a kind that has
/// none (kind 0, which a stage-0 plain guppy would make: `static`, treated
/// as no drop).
pub fn shells_of_kind(kind: i32) -> i32 {
    match kind {
        1 | 8 | 0x12 => 1,
        2 | 9 => 2,
        3 | 10 => 3,
        4 | 5 | 11 | 12 => 5,
        6 | 13 => 10,
        7 | 14 => 20,
        0x11 => 5,
        0xf => 10,
        _ => 0,
    }
}
/// Shells start here on a new remaster profile; the Rust profile starts
/// at 0 (spec §8.17). Not applied: shells belong to the Adventure profile.
pub const REMASTER_START_SHELLS: i32 = 200;

/// Pets on display without / with the bonus store's "7 Pet Virtual Tank
/// Limit" (`VV PET_TANK_LIMIT`, `_pet_limit`; spec §5.6).
pub const PET_LIMIT: usize = 3;
pub const PET_LIMIT_BONUS: usize = 7;
/// Longest fish name, in characters (Deluxe's FishNamingDialog edit box
/// `+0xf0`; `docs/re/screens/virtual-tank-store.md` "Buying"). It also
/// stops at [`crate::vt_store::NAME_MAX_PX`], which the app measures.
pub const NAME_MAX: usize = 12;

/// A character the naming edit box takes (`0x5302e0`: `isprint` or space).
pub fn is_name_char(c: char) -> bool {
    (' '..='~').contains(&c)
}

/// Shells never go above this (`AddShells`, `0x501200`).
pub const SHELLS_MAX: i32 = 9_999_999;

/// The pet display limit for a profile with `bonus_purchases` bonus-store
/// purchases: the 6th item is the 7-pet limit (`PR BONUS_STORE`,
/// `bonus-screen.md`).
pub fn pet_limit(bonus_purchases: i32) -> usize {
    if bonus_purchases >= 6 {
        PET_LIMIT_BONUS
    } else {
        PET_LIMIT
    }
}

/// A typed fish name as it is kept (`VV _name_new_fish`, `_begin_rename`):
/// trimmed of surrounding whitespace; `None` when nothing is left (the
/// name doesn't change).
pub fn clean_name(typed: &str) -> Option<String> {
    // Deluxe trims only these (`0x54d040`).
    let t = typed.trim_matches([' ', '\t', '\r', '\n']);
    (!t.is_empty()).then(|| t.chars().take(NAME_MAX).collect())
}

/// Which mood label a fish shows (`0x004d65f0`). The texts are the
/// original's and are not in this repository: the app reads them from the
/// install (`vt_text.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MoodLabel {
    /// Mood 0..5: one label each.
    State(i32),
    /// Mood 6: one of five, by the record's `mood_variant % 5`.
    Top(i32),
    /// Any other mood value (unreachable: the port keeps mood in 0..6).
    Other,
}

/// The number of mood-6 labels.
pub const MOOD_TOP_COUNT: i32 = 5;

/// Backdrop names by VT id (`VM BACKDROP_NAMES`; id 6 is remaster-only and
/// not ported).
pub const BACKDROP_NAMES: [&str; 6] = [
    "Aquarium 1",
    "Aquarium 2",
    "Aquarium 3",
    "Aquarium 4",
    "Aquarium 5",
    "Aquarium 6",
];

/// Virtual Tank species, by the original's class id (spec §3.9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Species {
    Guppy,
    Carnivore,
    Ultravore,
    /// `Sexy::Gekko`.
    Beetlemuncher,
    /// `Sexy::Penta`.
    Starcatcher,
    /// `Sexy::Grubber`.
    Guppycruncher,
    Breeder,
    /// Virtual-only species with no art or AI anywhere yet (spec §3.9,
    /// phase 6): placeholder guppy bodies.
    SylvesterFish,
    BallFish,
    BiFish,
}

impl Species {
    pub const ALL: [Species; 10] = [
        Species::Guppy,
        Species::Carnivore,
        Species::Ultravore,
        Species::Beetlemuncher,
        Species::Starcatcher,
        Species::Guppycruncher,
        Species::Breeder,
        Species::SylvesterFish,
        Species::BallFish,
        Species::BiFish,
    ];

    /// The original's class id (`VS` consts).
    pub fn class_id(self) -> i32 {
        match self {
            Species::Guppy => 0,
            Species::Carnivore => 5,
            Species::Ultravore => 6,
            Species::Beetlemuncher => 7,
            Species::Starcatcher => 8,
            Species::Guppycruncher => 9,
            Species::Breeder => 10,
            Species::SylvesterFish => 34,
            Species::BallFish => 35,
            Species::BiFish => 36,
        }
    }

    pub fn from_class(id: i32) -> Option<Species> {
        Species::ALL.into_iter().find(|s| s.class_id() == id)
    }

    /// The remaster's species key (used in the save text).
    pub fn key(self) -> &'static str {
        match self {
            Species::Guppy => "guppy",
            Species::Carnivore => "oscar",
            Species::Ultravore => "ultra",
            Species::Beetlemuncher => "gekko",
            Species::Starcatcher => "penta",
            Species::Guppycruncher => "grubber",
            Species::Breeder => "breeder",
            Species::SylvesterFish => "sylvester_fish",
            Species::BallFish => "ballfish",
            Species::BiFish => "bifish",
        }
    }

    pub fn from_key(k: &str) -> Option<Species> {
        Species::ALL.into_iter().find(|s| s.key() == k)
    }

    /// Default name (`VM FISH_NAMES`). remaster: the remaster names the
    /// Guppycruncher and Beetlemuncher "Grubber" and "Gekko" (their class
    /// names), not the Adventure shop's names; followed (spec §3.9).
    pub fn name(self) -> &'static str {
        match self {
            Species::Guppy => "Guppy",
            Species::Carnivore => "Carnivore",
            Species::Ultravore => "Ultravore",
            Species::Beetlemuncher => "Gekko",
            Species::Starcatcher => "Starcatcher",
            Species::Guppycruncher => "Grubber",
            Species::Breeder => "Breeder",
            Species::SylvesterFish => "Sylvester Fish",
            Species::BallFish => "Ball Fish",
            Species::BiFish => "Bi-Fish",
        }
    }

    /// The food category this species eats at stage 0 (`0x004d7210`
    /// with diet 0): −1 = click pellets. See [`Self::food_option_at`].
    pub fn food_option(self) -> i32 {
        self.food_option_at(0)
    }

    /// The food category by class and stage (vtable slot 70, diet 0):
    /// guppies and breeders need nothing (pellets, −1); Oscar, Grubber and
    /// BiFish 0 (feeder guppy); Penta 1 (star); Gekko 2 (larva); Ultra 3
    /// (feeder Oscar); SylvesterFish 3 at stage 1, else 4 (feeder Ultra);
    /// BallFish 7 at stage 0, 5 at stage 1, else 6.
    pub fn food_option_at(self, stage: i32) -> i32 {
        match self {
            Species::Carnivore | Species::Guppycruncher | Species::BiFish => 0,
            Species::Starcatcher => 1,
            Species::Beetlemuncher => 2,
            Species::Ultravore => 3,
            Species::SylvesterFish => {
                if stage == 1 {
                    3
                } else {
                    4
                }
            }
            Species::BallFish => match stage {
                0 => 7,
                1 => 5,
                _ => 6,
            },
            _ => -1,
        }
    }

    /// Grows through stages 0..2 by credited meals: guppies
    /// (`0x004f1ba0`), and breeders. `guess`: the Deluxe spec only covers
    /// the guppy's Eat, but a VT breeder must reach stage 2 to have babies
    /// (`0x004f4030`), so breeders grow by the same rule (no crown).
    pub fn grows(self) -> bool {
        matches!(self, Species::Guppy | Species::Breeder)
    }

    /// Half the board body's size: the record's centre is its body's
    /// top-left plus this (`VV 1155`; the Ultravore's body is 160 px).
    pub fn half_size(self) -> i32 {
        if self == Species::Ultravore { 80 } else { 40 }
    }
}

/// A special diet (`f0`, `+0xf0`) → its food category (`0x004d7210`):
/// 1000 → 0, 1005 → 3, 1006 → 4, 3 → 6, 4 → 7, 5 → 5; others (0, 6, …) use
/// the class rule.
pub fn diet_option(f0: i32) -> Option<i32> {
    match f0 {
        1000 => Some(0),
        1005 => Some(3),
        1006 => Some(4),
        5 => Some(5),
        3 => Some(6),
        4 => Some(7),
        _ => None,
    }
}

/// One owned fish (`VM new_fish`, spec §2.2). `x`, `y` are its board
/// body's top-left (the remaster stores the centre).
#[derive(Debug, Clone, PartialEq)]
pub struct VtFish {
    pub id: u32,
    /// Purchase day.
    pub born: i64,
    pub species: Species,
    pub name: String,
    pub purchase_price: i32,
    /// Colour variant (`trait`), rare variant, palette seed, explicit
    /// colours (0xRRGGBB, the named specials).
    pub variant: bool,
    pub rare: bool,
    pub seed: i32,
    pub colors: Vec<u32>,
    /// Named special id 0..4, −1 otherwise.
    pub sid: i32,
    /// Features (spec §4.4). Only stored and priced for now.
    pub f0: i32,
    pub fc: bool,
    pub f104: bool,
    pub ff5: bool,
    pub ff6: bool,
    pub f110: bool,
    pub feeds_today: i32,
    pub total_feeds: i32,
    pub mood: i32,
    pub last_reconciled_day: i64,
    /// The last day it got its third meal.
    pub care_day_anchor: i64,
    pub stage: i32,
    pub growth_progress: i32,
    pub growth_threshold: i32,
    pub drop_counter: i32,
    pub drop_baseline: i32,
    pub penta_feeds: i32,
    pub x: i32,
    pub y: i32,
    pub hidden: bool,
    pub hometown: i32,
    pub interests: [i32; 3],
    pub mood_variant: i32,
    /// remaster: the offer was a featured fish (`special`: category ≠ 9,
    /// `VM new_fish`), kept with the record.
    pub special: bool,
    /// remaster: the record's motion fields (`VM new_fish`): `vx` starts
    /// ±0.35 by id (odd ids left), `vy` 0.12; while the tank is shown the
    /// screen sets `vx` to the body's facing (±1) and `frame` to its
    /// animation column each tick (`VV _nb_step`). `ticks` only counts in
    /// the remaster's record-level `step`, which isn't used (motion is the
    /// board's here), so it stays 0.
    pub vx: f64,
    pub vy: f64,
    pub frame: i32,
    pub ticks: i32,
    /// Purchase (or birth) time, Unix seconds (`+0xd0`).
    pub born_time: i64,
    /// Purchase-date variant, `Rand() % 12` (`+0xd8`).
    pub date_variant: i32,
    /// Money-back flag (`+0x111`): a full refund while set and within 24 h.
    pub money_back: bool,
    /// Gold-capable (`+0x22a`): richer guppy drops, half refund.
    pub gold: bool,
    /// The body's hunger (`+0x9c`), kept with the record and saved;
    /// [`HUNGER_UNSET`] until the body first sets it.
    pub hunger: i32,
    /// VT babies made (`+0x1dc`, breeders).
    pub babies: i32,
    /// The breeder this VT baby came from, if any.
    pub parent: Option<u32>,
}

/// What a credited meal did ([`VtFish::feed`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Meal {
    /// The fish grew a stage (sound GROW).
    pub grew: bool,
    /// The fish was crowned (stage 4, sound CROWNED).
    pub crowned: bool,
}

/// Bought upgrades (`upgrades`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Upgrades {
    pub bubbulator: bool,
    pub alien_attractor: bool,
    pub food_upgrade: bool,
}

impl Upgrades {
    pub fn owns(&self, u: Upgrade) -> bool {
        match u {
            Upgrade::Bubbulator => self.bubbulator,
            Upgrade::AlienAttractor => self.alien_attractor,
            Upgrade::FoodUpgrade => self.food_upgrade,
        }
    }
}

/// Tank Setup's settings (`settings`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VtSettings {
    pub show_names: bool,
    pub show_bubbulator: bool,
    pub alien_attractor: bool,
    pub allow_shell_drops: bool,
    /// Stored and shown only (nothing reads it, spec §2.2).
    pub always_show_hungry: bool,
    pub screensaver: bool,
}

impl Default for VtSettings {
    fn default() -> Self {
        VtSettings {
            show_names: true,
            show_bubbulator: false,
            alien_attractor: false,
            allow_shell_drops: true,
            always_show_hungry: false,
            screensaver: false,
        }
    }
}

/// The whole persistent Virtual Tank (`Profiles.progress()["virtual"]`).
#[derive(Debug, Clone, PartialEq)]
pub struct VirtualTank {
    pub upgrades: Upgrades,
    pub settings: VtSettings,
    pub fish: Vec<VtFish>,
    /// Displayed pet ids (profile pet order), in the order they were put
    /// in (spec §5.6).
    pub pets: Vec<i32>,
    pub owned_backdrops: Vec<i32>,
    pub selected_backdrop: i32,
    pub bubbulator_counter: i32,
    pub alien_countdown: i32,
    pub next_id: u32,
    /// Per-profile store seed (`storeSeed`, 31 bits).
    pub store_seed: u32,
    /// Store slots sold on `sold_day`.
    pub sold_day: i64,
    pub sold_slots: Vec<usize>,
    /// remaster: one counter per displayed pet, by pet id, in the order
    /// the pets went in (`petCounters`): 0 when put in, gone when taken
    /// out (`VM toggle_pet`). Nothing else reads them yet.
    pub pet_counters: Vec<(i32, i32)>,
    /// remaster: the Alien Attractor's runtime (`runtime.activeAlien`,
    /// `runtime.alienEffect`): the alien type it called (none until it
    /// fires) and the 35-tick arrival glow. The countdown that sets them is
    /// not built (spec phase 4), so they hold their new-tank values.
    pub active_alien: Option<i32>,
    pub alien_effect: i32,
    /// Unix time of the last save (the Board::Save timestamp); 0 = never.
    pub saved_at: i64,
    /// Transient objects as they were at the save: kept only if the tank
    /// is entered again within [`AWAY_CLEAR_SECONDS`] (`0x005437b0`).
    pub transients: Transients,
}

/// The transient objects carried across a short absence (`0x005437b0`
/// keeps them unless away > 120 s): loose shells and larvæ, and the feeder
/// guppies and Oscars. Pellets and feed-strip foods are not carried (they
/// sink away in seconds; port deviation, noted in the spec).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Transients {
    /// `(x, y, shells, coin kind, larva)`.
    pub drops: Vec<(f64, f64, i32, i32, bool)>,
    /// Feeder guppies' and feeder Oscars' body top-left.
    pub feeders: Vec<(i32, i32)>,
    pub feeder_carnivores: Vec<(i32, i32)>,
}

/// What a purchase can fail on (`VM buy`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuyError {
    NotEnoughShells,
    TankFull,
    AlreadyOwned,
}

impl BuyError {
    /// The refusal's text (`VM buy`'s `reason`; the screen floats it over
    /// the store, `VV _finish_buy`).
    pub fn reason(self) -> &'static str {
        match self {
            BuyError::NotEnoughShells => "Not enough shells.",
            BuyError::TankFull => "Your tank is full.",
            BuyError::AlreadyOwned => "Already owned.",
        }
    }
}

/// A shell drop asked for by [`VirtualTank::tick_drops`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DropEvent {
    pub x: i32,
    pub y: i32,
    pub shells: i32,
    /// A Guppycruncher's rising larva instead of a falling shell.
    pub larva: bool,
    /// The coin kind (`0x004d53a0`; 0 for a larva).
    pub kind: i32,
    /// The Gekko special (id 2) asks for a food spawn instead of a shell
    /// (every 540 ticks); `x`, `y`, `shells` are unused.
    pub food: bool,
    /// The record that dropped it.
    pub id: u32,
    /// A breeder's birth timer fired: a VT baby or a feeder baby
    /// ([`VirtualTank::breeder_baby`]); `x`, `y` are the birth spot.
    pub breed: bool,
}

/// A draw `0..n` for the shell-drop baselines: the port's [`MtRand`], or
/// [`GodotRng`] where a remaster test seeds Godot's generator.
pub trait DropRng {
    fn below(&mut self, n: u32) -> u32;
}

impl DropRng for MtRand {
    fn below(&mut self, n: u32) -> u32 {
        self.next_range(n)
    }
}

/// Godot 4's `RandomNumberGenerator` (PCG32, `RandomPCG`), which the
/// remaster's Virtual Tank draws from (remaster: C45): `seed`, `randi` and
/// `randf`. The remaster seeds its VT stream with `randomize()`
/// (unseeded), so no seed reproduces a remaster session; the screen's
/// `vt_rng` (shell-drop baselines, feed-bar x) is one of these, seeded from
/// the screen's [`MtRand`], and seeded remaster tests set it (T2548, T3494).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GodotRng {
    state: u64,
    inc: u64,
}

impl GodotRng {
    /// `PCG_DEFAULT_INC_64`, the stream Godot's `RandomPCG` uses.
    const INC: u64 = 1_442_695_040_888_963_407;
    const MUL: u64 = 6_364_136_223_846_793_005;

    /// `rng.seed = seed` (`pcg32_srandom_r(seed, INC)`).
    pub fn new(seed: u64) -> Self {
        let mut r = GodotRng {
            state: 0,
            inc: (Self::INC << 1) | 1,
        };
        r.randi();
        r.state = r.state.wrapping_add(seed);
        r.randi();
        r
    }

    /// `randi()`: the next 32-bit output (`pcg32_random_r`).
    pub fn randi(&mut self) -> u32 {
        let old = self.state;
        self.state = old.wrapping_mul(Self::MUL).wrapping_add(self.inc);
        let x = (((old >> 18) ^ old) >> 27) as u32;
        x.rotate_right((old >> 59) as u32)
    }

    /// `randf()`: Godot 4's `RandomPCG::randf`, in `[0, 1]`. One draw picks
    /// the exponent (its leading zeros), a second the mantissa (top and
    /// bottom bits forced to 1), as an `f32`.
    pub fn randf(&mut self) -> f32 {
        let proto = self.randi();
        if proto == 0 {
            return 0.0;
        }
        let m = (self.randi() | 0x8000_0001) as f32;
        m * 2f32.powi(-32 - proto.leading_zeros() as i32)
    }
}

impl DropRng for GodotRng {
    fn below(&mut self, n: u32) -> u32 {
        self.randi() % n
    }
}

/// Whole days since the Unix epoch in local time (`VM day_number`):
/// `unix` seconds, `utc_offset` seconds east of UTC. The app reads both
/// from the system clock; the sim only ever sees the result.
pub fn day_number(unix: i64, utc_offset: i64) -> i64 {
    (unix + utc_offset).div_euclid(86_400)
}

/// The civil date (year, month 1..12, day 1..31) of a day number
/// (Howard Hinnant's `civil_from_days`).
pub fn civil_date(day: i64) -> (i64, u32, u32) {
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// "Mon DD YYYY" (`VM purchase_date`).
pub fn purchase_date(day: i64) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let (y, m, d) = civil_date(day);
    format!("{} {:02} {}", MONTHS[(m - 1) as usize], d, y)
}

/// The mood label for a mood and the record's label variant
/// (`0x004d65f0`): moods 0..5 one each, 6 one of five by `variant % 5`,
/// anything else [`MoodLabel::Other`].
pub fn mood_label(mood: i32, variant: i32) -> MoodLabel {
    match mood {
        0..=5 => MoodLabel::State(mood),
        MOOD_MAX => MoodLabel::Top(variant.rem_euclid(MOOD_TOP_COUNT)),
        _ => MoodLabel::Other,
    }
}

/// The effective drop interval for a fish's interval and mood
/// (`0x004d7100`): above 360 it shrinks by 540 per mood point, not below
/// 360. The mood isn't clamped (the record keeps it in 0..6).
pub fn drop_interval(baseline: i32, mood: i32) -> i32 {
    if baseline > DROP_INTERVAL_FLOOR {
        (baseline - mood * DROP_MOOD_STEP).max(DROP_INTERVAL_FLOOR)
    } else {
        baseline
    }
}

impl VtFish {
    /// The day reconcile without the money-back check
    /// ([`Self::reconcile_at`]): on a day other than the last reconciled
    /// one, `miss = day − anchor − 1` (a negative miss moves the anchor to
    /// today and costs nothing), mood −= miss (not below 0), meals reset.
    /// The anchor only moves on a third meal, so successive reconciles
    /// compound (`0x004d6780`).
    pub fn reconcile(&mut self, day: i64) {
        if day != self.last_reconciled_day {
            let mut miss = day - self.care_day_anchor - 1;
            if miss < 0 {
                self.care_day_anchor = day;
                miss = 0;
            }
            self.mood = (i64::from(self.mood) - miss).max(0) as i32;
            self.feeds_today = 0;
            self.last_reconciled_day = day;
        }
    }

    /// `0x004d6780(day, now)`: the money-back flag clears 24 h after the
    /// purchase (or when the clock went back before it), then
    /// [`Self::reconcile`].
    pub fn reconcile_at(&mut self, day: i64, now: i64) {
        if self.money_back && (now - self.born_time >= REFUND_SECONDS || now < self.born_time) {
            self.money_back = false;
        }
        self.reconcile(day);
    }

    /// Meal credit (`0x004d6f90`): reconcile, then count the meal if fewer
    /// than three today; the third raises mood (max 6) and moves the care
    /// anchor to today.
    pub fn meal_credit(&mut self, day: i64) -> bool {
        self.reconcile(day);
        if self.feeds_today >= FEEDS_PER_DAY {
            return false;
        }
        self.feeds_today += 1;
        if self.feeds_today == FEEDS_PER_DAY {
            self.mood = (self.mood + 1).min(MOOD_MAX);
            self.care_day_anchor = day;
        }
        self.total_feeds += 1;
        true
    }

    /// Does an eat earn a meal credit? Guppies with special id 0 don't
    /// (`0x004f1ba0`: `+0x124 != 0`); every other VT fish does.
    pub fn credits_meals(&self) -> bool {
        !(self.species == Species::Guppy && self.sid == 0)
    }

    /// A meal eaten on `day` with the board's food level (0, or 2 with the
    /// Food Upgrade). `None` when no credit was given (three already today,
    /// or [`Self::credits_meals`] is false); growth only moves on a credit
    /// (guppies: +1, +2 at food level 2; grow at the threshold while below
    /// stage 2; crowned at 8× the threshold from stage 2,
    /// `docs/re/sim/virtual-tank-sim.md#growth`).
    pub fn feed(&mut self, day: i64, food_level: i32) -> Option<Meal> {
        if !self.credits_meals() || !self.meal_credit(day) {
            return None;
        }
        let mut meal = Meal::default();
        if self.species.grows() {
            self.growth_progress += if food_level == 2 { 2 } else { 1 };
            if self.growth_progress >= self.growth_threshold {
                if self.stage < 2 {
                    self.stage += 1;
                    self.growth_progress = 0;
                    meal.grew = true;
                }
                if self.species == Species::Guppy
                    && self.growth_progress >= 8 * self.growth_threshold
                    && self.stage >= 2
                    && self.stage != 4
                {
                    self.stage = 4;
                    meal.crowned = true;
                }
            }
        }
        Some(meal)
    }

    /// A Starcatcher ate a star (`0x004d8e70`): every third one, counted
    /// whether or not the meal was credited, asks for a 5-shell drop
    /// (subject to the drops setting, [`VirtualTank::star_eaten`]).
    pub fn star_eaten(&mut self) -> bool {
        self.penta_feeds += 1;
        if self.penta_feeds >= 3 {
            self.penta_feeds = 0;
            true
        } else {
            false
        }
    }

    /// The coin kind of a timed drop (`0x004d53a0` / slot 81), `None` for
    /// no drop. Guppies: plain kind = stage (stage 0: none), gold-capable
    /// 1→4, 2→6, 4→7, other→2; special 0 always 7, special 5 7 from stage
    /// 2. Oscar 4, Ultra 7, SylvesterFish 6 at stage 1 else 7, BallFish 2
    /// at stage 1, 4 at stage 2, else 1, BiFish 2, Gekko 6. Starcatchers
    /// (their drop is per star), Grubbers (a larva), Breeders: none.
    pub fn drop_kind(&self) -> Option<i32> {
        let s = self.stage;
        let k = match self.species {
            Species::Guppy => {
                if self.sid == 0 || (self.sid == 5 && s >= 2) {
                    7
                } else if self.gold {
                    match s {
                        1 => 4,
                        2 => 6,
                        4 => 7,
                        _ => 2,
                    }
                } else {
                    s
                }
            }
            Species::Carnivore => 4,
            Species::Ultravore => 7,
            Species::SylvesterFish => {
                if s == 1 {
                    6
                } else {
                    7
                }
            }
            Species::BallFish => match s {
                1 => 2,
                2 => 4,
                _ => 1,
            },
            Species::BiFish => 2,
            Species::Beetlemuncher => 6,
            Species::Guppycruncher | Species::Starcatcher | Species::Breeder => return None,
        };
        (shells_of_kind(k) > 0).then_some(k)
    }

    /// Shells per timed drop (0 = no drop): [`shells_of_kind`] of
    /// [`Self::drop_kind`].
    pub fn shell_value(&self) -> i32 {
        self.drop_kind().map_or(0, shells_of_kind)
    }

    /// Resale value (`0x004d68d0` and the class overrides, store spec
    /// §Selling): −1 = full refund while the money-back flag is set and
    /// within 24 h of purchase (a gold-capable guppy gets half instead),
    /// else half the price; a positive value then takes the class's stage
    /// multiplier: guppies ×2/×3/×5 at stages 1/2/4 (the Fish override
    /// `0x4df130` with `+0x229`, taken as set on every guppy: Oscar and
    /// Gekko clear it, Ultra and BiFish are unknown so get none), Breeder
    /// and BallFish ×2 at stage 1, ×3 at stage 2, SylvesterFish ×3 at
    /// stage 2 (`virtual-tank-store.md` "Selling (fish and backdrops)").
    /// The clock-behind case is the reconcile's (`0x4d6780` clears the
    /// money-back flag); `Resale` itself only compares `now − d0 ≤ 86400`.
    pub fn resale(&self, now: i64) -> i32 {
        let full = self.money_back && now - self.born_time <= REFUND_SECONDS;
        let mut v = if full { -1 } else { self.purchase_price / 2 };
        if self.species == Species::Guppy && self.gold && v == -1 {
            v = self.purchase_price / 2;
        }
        if v > 0 {
            v *= match (self.species, self.stage) {
                (Species::Guppy, 1) => 2,
                (Species::Guppy, 2) => 3,
                (Species::Guppy, 4) => 5,
                (Species::Breeder | Species::BallFish, 1) => 2,
                (Species::Breeder | Species::BallFish, 2) => 3,
                (Species::SylvesterFish, 2) => 3,
                _ => 1,
            };
        }
        v
    }

    /// The shells selling it pays (`0x0052a090`): the resale value, or the
    /// full price when that is −1 (or 0).
    pub fn sell_value(&self, now: i64) -> i32 {
        let r = self.resale(now);
        if r > 0 { r } else { self.purchase_price.max(0) }
    }

    /// The fish's hungry look on the board (`0x004d6f30`): hunger ≤ 300, no
    /// colour fade running, and fewer than three meals today unless
    /// "always show hungry" is on.
    pub fn hungry_look(&self, fading: bool, always_show_hungry: bool) -> bool {
        self.hunger != HUNGER_UNSET
            && self.hunger <= 300
            && !fading
            && (self.feeds_today < FEEDS_PER_DAY || always_show_hungry)
    }

    pub fn mood_label(&self) -> MoodLabel {
        mood_label(self.mood, self.mood_variant)
    }

    /// The food category this fish needs (`0x004d7210`): a special diet
    /// overrides the class-and-stage rule; −1 = click pellets.
    pub fn food_option(&self) -> i32 {
        diet_option(self.f0).unwrap_or_else(|| self.species.food_option_at(self.stage))
    }

    /// The remaster's record position: the body's centre (`VV 1155`).
    pub fn centre(&self) -> (i32, i32) {
        let h = self.species.half_size();
        (self.x + h, self.y + h)
    }
}

impl VirtualTank {
    /// `VM new_state` with the store seed the app picked.
    pub fn new(store_seed: u32) -> Self {
        VirtualTank {
            upgrades: Upgrades::default(),
            settings: VtSettings::default(),
            fish: Vec::new(),
            pets: Vec::new(),
            owned_backdrops: vec![0],
            selected_backdrop: 0,
            bubbulator_counter: 0,
            alien_countdown: 3000,
            next_id: 1,
            store_seed: store_seed & 0x7FFF_FFFF,
            sold_day: i64::MIN,
            sold_slots: Vec::new(),
            pet_counters: Vec::new(),
            active_alien: None,
            alien_effect: 0,
            saved_at: 0,
            transients: Transients::default(),
        }
    }

    /// The board's food level (global `0x005e89dc`): 2 once the Food
    /// Upgrade is bought, else 0.
    pub fn food_level(&self) -> i32 {
        if self.upgrades.food_upgrade { 2 } else { 0 }
    }

    /// Fish allowed (`0x0053a890`).
    pub fn capacity(&self) -> usize {
        if self.upgrades.bubbulator {
            CAPACITY_BUBBULATOR
        } else {
            CAPACITY
        }
    }

    pub fn fish(&self, id: u32) -> Option<&VtFish> {
        self.fish.iter().find(|f| f.id == id)
    }

    pub fn fish_mut(&mut self, id: u32) -> Option<&mut VtFish> {
        self.fish.iter_mut().find(|f| f.id == id)
    }

    /// The day reconcile of every fish, hidden ones included
    /// (`0x0053a450`), without the money-back check.
    pub fn reconcile_all(&mut self, day: i64) {
        for f in &mut self.fish {
            f.reconcile(day);
        }
    }

    /// [`Self::reconcile_all`] with the money-back check
    /// ([`VtFish::reconcile_at`]).
    pub fn reconcile_all_at(&mut self, day: i64, now: i64) {
        for f in &mut self.fish {
            f.reconcile_at(day, now);
        }
    }

    /// The food census (`0x0053a3c0` / `0x004d7210`): how many shown fish
    /// need each of the 8 food categories.
    pub fn food_census(&self) -> [i32; 8] {
        let mut c = [0; 8];
        for f in self.fish.iter().filter(|f| !f.hidden) {
            if let Ok(k) = usize::try_from(f.food_option())
                && k < 8
            {
                c[k] += 1;
            }
        }
        c
    }

    /// The VT baby of breeder `id`, if it has one in the tank.
    pub fn baby_of(&self, id: u32) -> Option<&VtFish> {
        self.fish.iter().find(|f| f.parent == Some(id))
    }

    /// Named specials owned (by `sid`), for the store generator.
    pub fn owned_specials(&self) -> Vec<i32> {
        self.fish
            .iter()
            .filter(|f| f.sid >= 0)
            .map(|f| f.sid)
            .collect()
    }

    /// Was store slot `slot` sold today (`VV _sold`)?
    pub fn sold(&self, day: i64, slot: usize) -> bool {
        self.sold_day == day && self.sold_slots.contains(&slot)
    }

    pub fn mark_sold(&mut self, day: i64, slot: usize) {
        if self.sold_day != day {
            self.sold_day = day;
            self.sold_slots.clear();
        }
        if !self.sold_slots.contains(&slot) {
            self.sold_slots.push(slot);
        }
    }

    /// [`Self::new_fish_at`] for a purchase at the start of `day` (callers
    /// without a clock: tests, previews).
    pub fn new_fish(&mut self, o: &FishOffer, price: i32, day: i64, rng: &mut MtRand) -> VtFish {
        self.new_fish_at(o, price, day, day * 86_400, rng)
    }

    /// A record for a bought fish (`0x00531990`, then birth init
    /// `0x004d6720`), bought at Unix time `now` on `day`. `rng` is the
    /// global stream (`Sexy::Rand`); the draws, in order: the VT ctor's
    /// growth threshold `% 9 + 12` (guppies and breeders) and drop
    /// interval `% 200 + 4320`; then birth init's mood-label variant
    /// `% 1000`, date variant `% 12`, hometown `% 374 + 1` and three
    /// distinct interests `% 331`. The ctor's draws are `static` (the
    /// order within the ctor follows `fish-guppy.md` R4/R6; other classes
    /// are assumed to draw the interval only).
    pub fn new_fish_at(
        &mut self,
        o: &FishOffer,
        price: i32,
        day: i64,
        now: i64,
        rng: &mut MtRand,
    ) -> VtFish {
        let n = self.next_id;
        self.next_id += 1;
        let name = if o.name.is_empty() {
            o.species.name().to_string()
        } else {
            o.name.clone()
        };
        let growth_threshold = if o.species.grows() {
            (rng.next_u31() % 9 + 12) as i32
        } else {
            12 + (n as i32 * 5) % 9
        };
        let drop_baseline = DROP_BASE_MIN + (rng.next_u31() % 200) as i32;
        let (cx, cy) = (80 + (n as i32 * 83) % 480, 105 + (n as i32 * 67) % 250);
        let mut f = VtFish {
            id: n,
            born: day,
            species: o.species,
            name,
            purchase_price: price,
            variant: o.variant,
            rare: o.rare,
            seed: o.seed,
            colors: o.colors.clone(),
            sid: o.sid,
            f0: o.f0,
            fc: o.fc,
            f104: o.f104,
            ff5: o.ff5,
            ff6: o.ff6,
            f110: o.f110,
            feeds_today: 0,
            total_feeds: 0,
            mood: 3,
            last_reconciled_day: day,
            care_day_anchor: day - 1,
            stage: 0,
            growth_progress: 0,
            growth_threshold,
            drop_counter: 0,
            drop_baseline,
            penta_feeds: 0,
            x: cx - 40,
            y: cy - 40,
            hidden: false,
            hometown: 0,
            interests: [0; 3],
            mood_variant: 0,
            special: o.category() != 9,
            vx: if n % 2 == 1 { -0.35 } else { 0.35 },
            vy: 0.12,
            frame: 0,
            ticks: 0,
            born_time: now,
            date_variant: 0,
            money_back: true,
            gold: false,
            hunger: HUNGER_UNSET,
            babies: 0,
            parent: None,
        };
        birth_init(&mut f, day, rng);
        f
    }

    /// [`Self::buy_at`] at the start of `day`.
    pub fn buy(
        &mut self,
        offer: &Offer,
        shells: &mut i32,
        day: i64,
        rng: &mut MtRand,
    ) -> Result<Option<u32>, BuyError> {
        self.buy_at(offer, shells, day, day * 86_400, rng)
    }

    /// Pay for `offer` and apply it (`0x0052bd70`): shells −= price
    /// (floored at 0); a fish is created and appended (its id returned); the
    /// Bubbulator turns its display on and restarts its cycle; the
    /// Attractor turns on; the Food Upgrade sets food level 2; a backdrop
    /// is owned and selected. `rng` is the global stream.
    pub fn buy_at(
        &mut self,
        offer: &Offer,
        shells: &mut i32,
        day: i64,
        now: i64,
        rng: &mut MtRand,
    ) -> Result<Option<u32>, BuyError> {
        if *shells < offer.price {
            return Err(BuyError::NotEnoughShells);
        }
        let mut id = None;
        match &offer.kind {
            OfferKind::Upgrade(u) => {
                if self.upgrades.owns(*u) {
                    return Err(BuyError::AlreadyOwned);
                }
                match u {
                    Upgrade::Bubbulator => {
                        self.upgrades.bubbulator = true;
                        self.settings.show_bubbulator = true;
                        self.bubbulator_counter = 0;
                    }
                    Upgrade::AlienAttractor => {
                        self.upgrades.alien_attractor = true;
                        self.settings.alien_attractor = true;
                    }
                    Upgrade::FoodUpgrade => self.upgrades.food_upgrade = true,
                }
            }
            OfferKind::Backdrop(b) => {
                if self.owned_backdrops.contains(b) {
                    return Err(BuyError::AlreadyOwned);
                }
                self.owned_backdrops.push(*b);
                self.owned_backdrops.sort_unstable();
                self.selected_backdrop = *b;
            }
            OfferKind::Fish(o) => {
                if self.fish.len() >= self.capacity() {
                    return Err(BuyError::TankFull);
                }
                let f = self.new_fish_at(o, offer.price, day, now, rng);
                id = Some(f.id);
                self.fish.push(f);
            }
        }
        *shells = (*shells - offer.price).max(0);
        Ok(id)
    }

    /// Sell fish `id` at Unix time `now` (`0x0052a090`): pay
    /// [`VtFish::sell_value`] (the shell total capped at 9,999,999) and
    /// remove it; its VT baby, if any, stays as an ordinary fish.
    pub fn sell(&mut self, id: u32, shells: &mut i32, now: i64) -> bool {
        let Some(i) = self.fish.iter().position(|f| f.id == id) else {
            return false;
        };
        let f = self.fish.remove(i);
        *shells = (*shells + f.sell_value(now)).clamp(0, SHELLS_MAX);
        for b in &mut self.fish {
            if b.parent == Some(id) {
                b.parent = None;
            }
        }
        true
    }

    /// A breeder's VT baby (`0x004f3f00`): when breeder `parent` is at
    /// stage 2, has no VT baby yet (`+0x1dc <= 0`) and the tank has room,
    /// a guppy record copied from the parent (`0x004f21e0`: colours,
    /// features, price), with birth init, the parent's name plus `suffix`
    /// (the exe's 4-char string, given by the app), born now, hometown 0
    /// and gold-capable, at the parent's body + (5, 10). The parent's baby
    /// count goes up. `None` when the rules say no (then the breeder makes
    /// a feeder baby if feeders are short). `rng` is the global stream.
    pub fn breeder_baby(
        &mut self,
        parent: u32,
        day: i64,
        now: i64,
        suffix: &str,
        rng: &mut MtRand,
    ) -> Option<u32> {
        let p = self.fish(parent)?.clone();
        if p.species != Species::Breeder
            || p.stage < 2
            || p.babies > 0
            || self.fish.len() >= self.capacity()
        {
            return None;
        }
        let n = self.next_id;
        self.next_id += 1;
        let threshold = (rng.next_u31() % 9 + 12) as i32;
        let interval = DROP_BASE_MIN + (rng.next_u31() % 200) as i32;
        let mut name: String = p.name.clone();
        name.push_str(suffix);
        let mut b = VtFish {
            id: n,
            born: day,
            species: Species::Guppy,
            name: name.chars().take(NAME_MAX).collect(),
            feeds_today: 0,
            total_feeds: 0,
            mood: 3,
            stage: 0,
            growth_progress: 0,
            growth_threshold: threshold,
            drop_counter: 0,
            drop_baseline: interval,
            penta_feeds: 0,
            x: p.x + 5,
            y: p.y + 10,
            hidden: false,
            hometown: 0,
            sid: -1,
            special: false,
            frame: 0,
            ticks: 0,
            born_time: now,
            money_back: true,
            gold: true,
            hunger: HUNGER_UNSET,
            babies: 0,
            parent: Some(parent),
            ..p
        };
        birth_init(&mut b, day, rng);
        b.hometown = 0;
        self.fish.push(b);
        if let Some(p) = self.fish_mut(parent) {
            p.babies += 1;
        }
        Some(n)
    }

    /// A Starcatcher ate a star: every third one drops 5 shells (coin kind
    /// 5) at its body + (5, −12), if shell drops are allowed (`0x004d8e70`
    /// behind `0x004d70b0`).
    pub fn star_eaten(&mut self, id: u32) -> Option<DropEvent> {
        let allow = self.settings.allow_shell_drops;
        let f = self.fish_mut(id)?;
        if !f.star_eaten() || !allow {
            return None;
        }
        Some(DropEvent {
            x: f.x + 5,
            y: f.y - 12,
            shells: shells_of_kind(5),
            larva: false,
            kind: 5,
            food: false,
            id,
            breed: false,
        })
    }

    /// `VM toggle_pet`: take pet `id` out of the tank if it is displayed,
    /// else put it in when fewer than `limit` are. Whether anything changed.
    pub fn toggle_pet(&mut self, id: i32, limit: usize) -> bool {
        if let Some(i) = self.pets.iter().position(|&p| p == id) {
            self.pets.remove(i);
            self.pet_counters.retain(|&(p, _)| p != id);
            return true;
        }
        if self.pets.len() >= limit {
            return false;
        }
        self.pets.push(id);
        // remaster: a fresh counter (`petCounters[key] = 0`).
        self.pet_counters.retain(|&(p, _)| p != id);
        self.pet_counters.push((id, 0));
        true
    }

    /// Tank Setup's Prev / Next (`VV _build_setup`): the owned backdrop
    /// before / after the selected one, wrapping. (An unowned selection
    /// counts as index −1, as the remaster's `find`.)
    pub fn cycle_backdrop(&mut self, step: i32) {
        let n = self.owned_backdrops.len() as i32;
        if n == 0 {
            return;
        }
        let idx = self
            .owned_backdrops
            .iter()
            .position(|&b| b == self.selected_backdrop)
            .map_or(-1, |i| i as i32);
        self.selected_backdrop = self.owned_backdrops[(idx + step).rem_euclid(n) as usize];
    }

    /// `VM sell_backdrop`: ids < 6, owned, and not the last one.
    pub fn sell_backdrop(&mut self, id: i32, shells: &mut i32) -> bool {
        if !(0..6).contains(&id)
            || !self.owned_backdrops.contains(&id)
            || self.owned_backdrops.len() <= 1
        {
            return false;
        }
        self.owned_backdrops.retain(|&b| b != id);
        if self.selected_backdrop == id {
            // Deluxe (`0x00519470`): the next owned backdrop going
            // forward, wrapping over 0..5.
            self.selected_backdrop = (1..=6)
                .map(|k| (id + k) % 6)
                .find(|b| self.owned_backdrops.contains(b))
                .unwrap_or(self.owned_backdrops[0]);
        }
        *shells = (*shells + BACKDROP_RESALE).clamp(0, SHELLS_MAX);
        true
    }

    /// The shell drops, once per board tick for every shown fish (hidden
    /// fish are off the board and don't drop): its timer and the drop
    /// check (`0x004d7100`). A fish without an interval (an old save) draws
    /// one from `rng` (`% 200 + 4320`, the ctor's draw). Breeders run their
    /// 2160-tick birth timer instead (an event with `breed`, only while
    /// drops are allowed, `0x004d70b0`); the Gekko special (id 2) its
    /// 540-tick food timer (`food`); Starcatchers drop per star
    /// ([`Self::star_eaten`]).
    pub fn tick_drops(&mut self, rng: &mut impl DropRng) -> Vec<DropEvent> {
        let allow = self.settings.allow_shell_drops;
        let mut out = Vec::new();
        for f in self.fish.iter_mut().filter(|f| !f.hidden) {
            let ev = |x: i32, y: i32, shells: i32, kind: i32| DropEvent {
                x,
                y,
                shells,
                larva: false,
                kind,
                food: false,
                id: f.id,
                breed: false,
            };
            match f.species {
                Species::Starcatcher => continue,
                Species::Breeder => {
                    f.drop_counter += 1;
                    if f.drop_counter >= BREED_INTERVAL {
                        f.drop_counter = 0;
                        if allow {
                            out.push(DropEvent {
                                breed: true,
                                ..ev(f.x + 5, f.y + 10, 0, 0)
                            });
                        }
                    }
                    continue;
                }
                Species::Beetlemuncher if f.sid == 2 => {
                    f.drop_counter += 1;
                    if f.drop_counter >= GEKKO_FOOD_INTERVAL {
                        f.drop_counter = 0;
                        out.push(DropEvent {
                            food: true,
                            ..ev(f.x, f.y, 0, 0)
                        });
                    }
                    continue;
                }
                _ => {}
            }
            if f.drop_baseline <= 0 {
                f.drop_baseline = DROP_BASE_MIN + rng.below(200) as i32;
            }
            f.drop_counter += 1;
            let eff = drop_interval(f.drop_baseline, f.mood);
            if !allow {
                // Drops off: the timer keeps resetting.
                if f.drop_counter > eff {
                    f.drop_counter = 0;
                }
                continue;
            }
            if f.hunger != HUNGER_UNSET && f.hunger < 0 {
                // Hungry: held 90 ticks short until fed.
                if f.drop_counter > eff {
                    f.drop_counter = eff - DROP_HUNGRY_HOLD;
                }
                continue;
            }
            if f.drop_counter < eff {
                continue;
            }
            f.drop_counter = 0;
            if f.species == Species::Guppycruncher {
                // A larva at (wx + 4, wy − 10), worth 7 (`objects/larva.md`).
                out.push(DropEvent {
                    larva: true,
                    ..ev(f.x + 4, f.y - 10, 7, 0)
                });
            } else if let Some(k) = f.drop_kind() {
                let (dx, dy) = if f.species == Species::Ultravore {
                    (40, 90)
                } else {
                    (5, 10)
                };
                out.push(ev(f.x + dx, f.y + dy, shells_of_kind(k), k));
            }
        }
        out
    }

    /// The food categories the shown fish need, distinct and sorted
    /// (the categories with census > 0, [`Self::food_census`]), 0..=7.
    pub fn feed_options(&self) -> Vec<i32> {
        let mut v: Vec<i32> = self
            .fish
            .iter()
            .filter(|f| !f.hidden)
            .map(VtFish::food_option)
            .filter(|&o| o >= 0)
            .collect();
        v.sort_unstable();
        v.dedup();
        v
    }

    /// The options the feed bar offers: [`Self::feed_options`] without
    /// 4–7, whose foods aren't built (spec §3.2, phase 6).
    pub fn feed_bar_options(&self) -> Vec<i32> {
        let mut v = self.feed_options();
        v.retain(|&o| o <= 3);
        v
    }

    /// The save text: `key=value` lines, one `fish.<id>.<field>` per fish
    /// field.
    pub fn to_text(&self) -> String {
        let b = |v: bool| v as u8;
        let mut s =
            String::from("# OpenInsaniquarium Virtual Tank (written by the game).\nversion=2\n");
        let mut kv = |k: &str, v: String| {
            s.push_str(k);
            s.push('=');
            s.push_str(&v);
            s.push('\n');
        };
        kv("store_seed", self.store_seed.to_string());
        kv("next_id", self.next_id.to_string());
        kv(
            "upgrades.bubbulator",
            b(self.upgrades.bubbulator).to_string(),
        );
        kv(
            "upgrades.alien_attractor",
            b(self.upgrades.alien_attractor).to_string(),
        );
        kv(
            "upgrades.food_upgrade",
            b(self.upgrades.food_upgrade).to_string(),
        );
        let st = &self.settings;
        kv("settings.show_names", b(st.show_names).to_string());
        kv(
            "settings.show_bubbulator",
            b(st.show_bubbulator).to_string(),
        );
        kv(
            "settings.alien_attractor",
            b(st.alien_attractor).to_string(),
        );
        kv(
            "settings.allow_shell_drops",
            b(st.allow_shell_drops).to_string(),
        );
        kv(
            "settings.always_show_hungry",
            b(st.always_show_hungry).to_string(),
        );
        kv("settings.screensaver", b(st.screensaver).to_string());
        kv("pets", join(&self.pets));
        kv("owned_backdrops", join(&self.owned_backdrops));
        kv("selected_backdrop", self.selected_backdrop.to_string());
        kv("bubbulator_counter", self.bubbulator_counter.to_string());
        kv("alien_countdown", self.alien_countdown.to_string());
        kv(
            "pet_counters",
            self.pet_counters
                .iter()
                .map(|(p, c)| format!("{p}:{c}"))
                .collect::<Vec<_>>()
                .join(","),
        );
        if let Some(a) = self.active_alien {
            kv("active_alien", a.to_string());
        }
        kv("alien_effect", self.alien_effect.to_string());
        kv("saved_at", self.saved_at.to_string());
        let tr = &self.transients;
        if !tr.drops.is_empty() {
            kv(
                "transients.drops",
                tr.drops
                    .iter()
                    .map(|(x, y, v, k, l)| format!("{x}:{y}:{v}:{k}:{}", b(*l)))
                    .collect::<Vec<_>>()
                    .join(","),
            );
        }
        let pts = |v: &[(i32, i32)]| {
            v.iter()
                .map(|(x, y)| format!("{x}:{y}"))
                .collect::<Vec<_>>()
                .join(",")
        };
        if !tr.feeders.is_empty() {
            kv("transients.feeders", pts(&tr.feeders));
        }
        if !tr.feeder_carnivores.is_empty() {
            kv("transients.feeder_carnivores", pts(&tr.feeder_carnivores));
        }
        if self.sold_day != i64::MIN {
            kv("sold_day", self.sold_day.to_string());
            kv("sold_slots", join(&self.sold_slots));
        }
        for f in &self.fish {
            let p = format!("fish.{}.", f.id);
            let mut fk = |k: &str, v: String| kv(&format!("{p}{k}"), v);
            fk("species", f.species.key().to_string());
            // Names are one line; '=' is fine (the value is the rest).
            fk("name", f.name.replace(['\n', '\r'], " "));
            fk("born", f.born.to_string());
            fk("price", f.purchase_price.to_string());
            fk("variant", b(f.variant).to_string());
            fk("rare", b(f.rare).to_string());
            fk("seed", f.seed.to_string());
            fk(
                "colors",
                f.colors
                    .iter()
                    .map(|c| format!("{c:06x}"))
                    .collect::<Vec<_>>()
                    .join(","),
            );
            fk("sid", f.sid.to_string());
            fk("f0", f.f0.to_string());
            fk("fc", b(f.fc).to_string());
            fk("f104", b(f.f104).to_string());
            fk("ff5", b(f.ff5).to_string());
            fk("ff6", b(f.ff6).to_string());
            fk("f110", b(f.f110).to_string());
            fk("feeds_today", f.feeds_today.to_string());
            fk("total_feeds", f.total_feeds.to_string());
            fk("mood", f.mood.to_string());
            fk("last_reconciled_day", f.last_reconciled_day.to_string());
            fk("care_day_anchor", f.care_day_anchor.to_string());
            fk("stage", f.stage.to_string());
            fk("growth_progress", f.growth_progress.to_string());
            fk("growth_threshold", f.growth_threshold.to_string());
            fk("drop_counter", f.drop_counter.to_string());
            fk("drop_baseline", f.drop_baseline.to_string());
            fk("penta_feeds", f.penta_feeds.to_string());
            fk("x", f.x.to_string());
            fk("y", f.y.to_string());
            fk("hidden", b(f.hidden).to_string());
            fk("hometown", f.hometown.to_string());
            fk("interests", join(&f.interests));
            fk("mood_variant", f.mood_variant.to_string());
            fk("special", b(f.special).to_string());
            fk("vx", f.vx.to_string());
            fk("vy", f.vy.to_string());
            fk("frame", f.frame.to_string());
            fk("ticks", f.ticks.to_string());
            fk("born_time", f.born_time.to_string());
            fk("date_variant", f.date_variant.to_string());
            fk("money_back", b(f.money_back).to_string());
            fk("gold", b(f.gold).to_string());
            if f.hunger != HUNGER_UNSET {
                fk("hunger", f.hunger.to_string());
            }
            fk("babies", f.babies.to_string());
            if let Some(p) = f.parent {
                fk("parent", p.to_string());
            }
        }
        s
    }

    /// Parse [`Self::to_text`]. Unknown keys and bad values are ignored
    /// (defaults kept); a fish without a known species is dropped.
    /// `store_seed` defaults to `default_seed` when the text has none.
    pub fn from_text(text: &str, default_seed: u32) -> Self {
        let mut t = VirtualTank::new(default_seed);
        let mut fish: std::collections::BTreeMap<u32, Vec<(String, String)>> = Default::default();
        for line in text.lines() {
            let line = line.trim_start();
            if line.starts_with('#') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let (k, v) = (k.trim(), v.trim_end());
            if let Some(rest) = k.strip_prefix("fish.") {
                if let Some((id, field)) = rest.split_once('.')
                    && let Ok(id) = id.parse::<u32>()
                {
                    fish.entry(id)
                        .or_default()
                        .push((field.to_string(), v.to_string()));
                }
                continue;
            }
            let v = v.trim();
            let flag = || match v {
                "1" | "true" => Some(true),
                "0" | "false" => Some(false),
                _ => None,
            };
            macro_rules! set {
                ($field:expr, $val:expr) => {
                    if let Some(x) = $val {
                        $field = x;
                    }
                };
            }
            match k {
                "store_seed" => set!(t.store_seed, v.parse::<u32>().ok().map(|s| s & 0x7FFF_FFFF)),
                "next_id" => set!(t.next_id, v.parse().ok()),
                "upgrades.bubbulator" => set!(t.upgrades.bubbulator, flag()),
                "upgrades.alien_attractor" => set!(t.upgrades.alien_attractor, flag()),
                "upgrades.food_upgrade" => set!(t.upgrades.food_upgrade, flag()),
                "settings.show_names" => set!(t.settings.show_names, flag()),
                "settings.show_bubbulator" => set!(t.settings.show_bubbulator, flag()),
                "settings.alien_attractor" => set!(t.settings.alien_attractor, flag()),
                "settings.allow_shell_drops" => set!(t.settings.allow_shell_drops, flag()),
                "settings.always_show_hungry" => set!(t.settings.always_show_hungry, flag()),
                "settings.screensaver" => set!(t.settings.screensaver, flag()),
                "pets" => t.pets = split(v),
                "owned_backdrops" => {
                    let mut b: Vec<i32> = split(v);
                    b.retain(|x| (0..6).contains(x));
                    b.sort_unstable();
                    b.dedup();
                    if !b.is_empty() {
                        t.owned_backdrops = b;
                    }
                }
                "selected_backdrop" => set!(t.selected_backdrop, v.parse().ok()),
                "bubbulator_counter" => set!(t.bubbulator_counter, v.parse().ok()),
                "alien_countdown" => set!(t.alien_countdown, v.parse().ok()),
                "pet_counters" => {
                    t.pet_counters = v
                        .split(',')
                        .filter_map(|e| {
                            let (p, c) = e.split_once(':')?;
                            Some((p.trim().parse().ok()?, c.trim().parse().ok()?))
                        })
                        .collect()
                }
                "active_alien" => t.active_alien = v.parse().ok(),
                "alien_effect" => set!(t.alien_effect, v.parse().ok()),
                "sold_day" => set!(t.sold_day, v.parse().ok()),
                "sold_slots" => t.sold_slots = split(v),
                "saved_at" => set!(t.saved_at, v.parse().ok()),
                "transients.drops" => {
                    t.transients.drops = v
                        .split(',')
                        .filter_map(|e| {
                            let p: Vec<&str> = e.split(':').map(str::trim).collect();
                            let [x, y, sh, k, l] = p[..] else { return None };
                            let (x, y): (f64, f64) = (x.parse().ok()?, y.parse().ok()?);
                            (x.is_finite() && y.is_finite()).then_some(())?;
                            Some((x, y, sh.parse().ok()?, k.parse().ok()?, l == "1"))
                        })
                        .collect()
                }
                "transients.feeders" => t.transients.feeders = points(v),
                "transients.feeder_carnivores" => t.transients.feeder_carnivores = points(v),
                _ => {}
            }
        }
        if !t.owned_backdrops.contains(&t.selected_backdrop) {
            t.selected_backdrop = t.owned_backdrops[0];
        }
        for (id, fields) in fish {
            if let Some(f) = parse_fish(id, &fields) {
                t.next_id = t.next_id.max(id + 1);
                t.fish.push(f);
            }
        }
        t
    }
}

fn join<T: ToString>(v: &[T]) -> String {
    v.iter().map(T::to_string).collect::<Vec<_>>().join(",")
}

fn split<T: std::str::FromStr>(v: &str) -> Vec<T> {
    v.split(',').filter_map(|x| x.trim().parse().ok()).collect()
}

fn points(v: &str) -> Vec<(i32, i32)> {
    v.split(',')
        .filter_map(|e| {
            let (x, y) = e.split_once(':')?;
            Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
        })
        .collect()
}

fn parse_fish(id: u32, fields: &[(String, String)]) -> Option<VtFish> {
    let get = |k: &str| {
        fields
            .iter()
            .rev()
            .find(|(f, _)| f == k)
            .map(|(_, v)| v.as_str())
    };
    let species = Species::from_key(get("species")?.trim())?;
    let num = |k: &str, d: i32| get(k).and_then(|v| v.trim().parse().ok()).unwrap_or(d);
    let day = |k: &str| {
        get(k)
            .and_then(|v| v.trim().parse::<i64>().ok())
            .unwrap_or(0)
    };
    let flag = |k: &str| matches!(get(k).map(str::trim), Some("1" | "true"));
    let fnum = |k: &str, d: f64| {
        get(k)
            .and_then(|v| v.trim().parse::<f64>().ok())
            .filter(|v| v.is_finite())
            .unwrap_or(d)
    };
    let interests: Vec<i32> = get("interests").map(split).unwrap_or_default();
    let mut ints = [0; 3];
    for (k, v) in interests.into_iter().take(3).enumerate() {
        ints[k] = v.clamp(0, vt_bio::INTEREST_COUNT as i32 - 1);
    }
    Some(VtFish {
        id,
        born: day("born"),
        species,
        name: get("name")
            .map(|n| n.trim().chars().take(32).collect())
            .filter(|n: &String| !n.is_empty())
            .unwrap_or_else(|| species.name().to_string()),
        purchase_price: num("price", 0),
        variant: flag("variant"),
        rare: flag("rare"),
        seed: num("seed", 0),
        colors: get("colors")
            .map(|v| {
                v.split(',')
                    .filter_map(|c| u32::from_str_radix(c.trim(), 16).ok())
                    .collect()
            })
            .unwrap_or_default(),
        sid: num("sid", -1),
        f0: num("f0", 0),
        fc: flag("fc"),
        f104: flag("f104"),
        ff5: flag("ff5"),
        ff6: flag("ff6"),
        f110: flag("f110"),
        feeds_today: num("feeds_today", 0).clamp(0, FEEDS_PER_DAY),
        total_feeds: num("total_feeds", 0),
        mood: num("mood", 3).clamp(0, MOOD_MAX),
        last_reconciled_day: day("last_reconciled_day"),
        care_day_anchor: day("care_day_anchor"),
        stage: num("stage", 0).clamp(0, 4),
        growth_progress: num("growth_progress", 0),
        growth_threshold: num("growth_threshold", 12 + (id as i32 * 5) % 9),
        drop_counter: num("drop_counter", 0).max(0),
        drop_baseline: num("drop_baseline", 0),
        penta_feeds: num("penta_feeds", 0),
        x: num("x", 100),
        y: num("y", 150),
        hidden: flag("hidden"),
        hometown: num("hometown", 1).clamp(0, vt_bio::HOMETOWN_COUNT as i32 - 1),
        interests: ints,
        mood_variant: num("mood_variant", 0),
        special: flag("special"),
        vx: fnum("vx", if id % 2 == 1 { -0.35 } else { 0.35 }),
        vy: fnum("vy", 0.12),
        frame: num("frame", 0),
        ticks: num("ticks", 0),
        // Saves before version 2 (the remaster-derived port) lack these:
        // the purchase time is the start of the purchase day, the
        // money-back flag set (the next reconcile clears it after 24 h).
        born_time: get("born_time")
            .and_then(|v| v.trim().parse::<i64>().ok())
            .unwrap_or_else(|| day("born") * 86_400),
        date_variant: num("date_variant", 0).rem_euclid(12),
        money_back: get("money_back").is_none_or(|v| matches!(v.trim(), "1" | "true")),
        gold: flag("gold"),
        hunger: get("hunger")
            .and_then(|v| v.trim().parse::<i32>().ok())
            .map_or(HUNGER_UNSET, |h| h.clamp(-1000, 10_000)),
        babies: num("babies", 0).max(0),
        parent: get("parent").and_then(|v| v.trim().parse().ok()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vt_store::FishOffer;

    fn offer(species: Species, price: i32) -> Offer {
        Offer {
            kind: OfferKind::Fish(FishOffer::plain(species)),
            price,
        }
    }

    fn tank_with(species: Species) -> (VirtualTank, u32) {
        let mut t = VirtualTank::new(42);
        let mut shells = 1_000_000;
        let id = t
            .buy(&offer(species, 25), &mut shells, 100, &mut MtRand::new(1))
            .unwrap()
            .unwrap();
        (t, id)
    }

    #[test]
    fn day_number_is_local_midnight() {
        // 2026-11-14 00:30 UTC is still the 13th at UTC−1.
        let unix = 1_794_616_200; // 2026-11-14T00:30:00Z
        let d = day_number(unix, 0);
        assert_eq!(purchase_date(d), "Nov 14 2026");
        assert_eq!(day_number(unix, -3600), d - 1);
        assert_eq!(day_number(unix, 3600), d);
        assert_eq!(day_number(unix - 1800, 0), d, "midnight starts the day");
        assert_eq!(day_number(unix - 1801, 0), d - 1);
        assert_eq!(civil_date(0), (1970, 1, 1));
    }

    #[test]
    fn three_meals_a_day_raise_mood_and_the_rest_are_refused() {
        let (mut t, id) = tank_with(Species::Guppy);
        let f = t.fish_mut(id).unwrap();
        assert_eq!((f.mood, f.feeds_today, f.care_day_anchor), (3, 0, 99));
        assert!(f.feed(100, 0).is_some());
        assert!(f.feed(100, 0).is_some());
        assert_eq!(f.mood, 3);
        assert!(f.feed(100, 0).is_some());
        assert_eq!((f.mood, f.care_day_anchor), (4, 100));
        assert_eq!(f.feed(100, 0), None, "fourth meal refused");
        assert_eq!(f.total_feeds, 3);
        // The next day resets the count; mood doesn't drop the day after care.
        assert!(f.feed(101, 0).is_some());
        assert_eq!((f.feeds_today, f.mood), (1, 4));
    }

    #[test]
    fn day_rollover_costs_mood_for_missed_days() {
        let (mut t, id) = tank_with(Species::Carnivore);
        let f = t.fish_mut(id).unwrap();
        for _ in 0..3 {
            f.feed(100, 0);
        }
        assert_eq!(f.mood, 4);
        // Day 101 is free; day 102 costs 1 (day − anchor − 1).
        f.reconcile(101);
        assert_eq!((f.mood, f.feeds_today), (4, 0));
        f.reconcile(102);
        assert_eq!(f.mood, 3);
        // Reconciling again on later days compounds (remaster rule).
        f.reconcile(103);
        assert_eq!(f.mood, 1);
        f.reconcile(110);
        assert_eq!(f.mood, 0, "never below 0");
        // Away for a stretch then back once: one reconcile, k days. A new
        // fish's anchor is the day before it was bought.
        let (mut t2, id2) = tank_with(Species::Guppy);
        let g = t2.fish_mut(id2).unwrap();
        g.reconcile(101);
        assert_eq!(g.mood, 2, "3 − (101 − 99 − 1): the anchor is the day before");
        let (mut t2, id2) = tank_with(Species::Guppy);
        let g = t2.fish_mut(id2).unwrap();
        g.reconcile(102);
        assert_eq!(g.mood, 1, "3 − (102 − 99 − 1)");
        assert_eq!(mood_label(6, 7), MoodLabel::Top(2));
        assert_eq!(mood_label(3, 0), MoodLabel::State(3));
        assert_eq!(mood_label(-2, 0), MoodLabel::Other);
        assert_eq!(mood_label(7, 0), MoodLabel::Other);
    }

    #[test]
    fn guppies_grow_by_meals_and_starcatchers_pay_every_third() {
        let (mut t, id) = tank_with(Species::Guppy);
        let f = t.fish_mut(id).unwrap();
        let need = f.growth_threshold;
        assert!((12..=20).contains(&need));
        assert_eq!(f.shell_value(), 0, "small guppies drop nothing");
        let mut day = 100;
        let mut meals = 0;
        while f.stage == 0 {
            if f.feed(day, 0).is_none() {
                day += 1;
            } else {
                meals += 1;
            }
        }
        assert_eq!(meals, need);
        assert_eq!(f.shell_value(), 1, "stage 1: coin kind 1");
        let (mut t, id) = tank_with(Species::Starcatcher);
        assert!(t.star_eaten(id).is_none());
        let s = t.fish_mut(id).unwrap();
        assert!(s.feed(100, 0).is_some());
        assert_eq!(s.stage, 0, "Starcatchers don't grow");
        assert!(t.star_eaten(id).is_none());
        let e = t.star_eaten(id).expect("every third star");
        assert_eq!((e.shells, e.kind), (5, 5));
        let f = t.fish(id).unwrap();
        assert_eq!((e.x, e.y), (f.x + 5, f.y - 12));
        // With drops off the count goes on but nothing drops.
        t.settings.allow_shell_drops = false;
        assert!((0..3).all(|_| t.star_eaten(id).is_none()));
    }

    #[test]
    fn shell_drop_interval_shrinks_with_mood() {
        assert_eq!(drop_interval(4320, 0), 4320);
        assert_eq!(drop_interval(4519, 0), 4519);
        assert_eq!(drop_interval(4400, 3), 4400 - 1620);
        assert_eq!(drop_interval(4320, 6), 1080);
        assert_eq!(drop_interval(4519, 6), 4519 - 3240);
        assert_eq!(drop_interval(360, 6), 360, "at 360 or below: unchanged");
        assert_eq!(drop_interval(4320, 9), 360, "never below 360");
        // A mood-6 carnivore drops 5 shells every 1080..1279 ticks.
        let (mut t, id) = tank_with(Species::Carnivore);
        t.fish_mut(id).unwrap().mood = 6;
        let mut rng = MtRand::new(9);
        let mut at = Vec::new();
        for tick in 1..=4000 {
            for e in t.tick_drops(&mut rng) {
                assert_eq!((e.shells, e.larva), (5, false));
                at.push(tick);
            }
        }
        assert!(at.len() >= 3, "{at:?}");
        for w in at.windows(2) {
            assert!((1080..=1279).contains(&(w[1] - w[0])), "{at:?}");
        }
        // Mood 0: one drop in 4000 ticks at most.
        t.fish_mut(id).unwrap().mood = 0;
        let n: usize = (0..4320).map(|_| t.tick_drops(&mut rng).len()).sum();
        assert!(n <= 1);
        // Drops off: nothing.
        t.settings.allow_shell_drops = false;
        assert!((0..5000).all(|_| t.tick_drops(&mut rng).is_empty()));
        // A Guppycruncher's drop is a 7-shell larva.
        let (mut g, gid) = tank_with(Species::Guppycruncher);
        g.fish_mut(gid).unwrap().mood = 6;
        let e = (0..2000)
            .find_map(|_| g.tick_drops(&mut rng).pop())
            .unwrap();
        assert_eq!((e.shells, e.larva), (7, true));
    }

    #[test]
    fn buying_and_selling() {
        let mut t = VirtualTank::new(5);
        let mut rng = MtRand::new(3);
        let mut shells = 120;
        assert_eq!(
            t.buy(&offer(Species::Carnivore, 100), &mut shells, 7, &mut rng),
            Ok(Some(1))
        );
        assert_eq!(shells, 20);
        assert_eq!(
            t.buy(&offer(Species::Carnivore, 100), &mut shells, 7, &mut rng),
            Err(BuyError::NotEnoughShells)
        );
        shells = 10_000;
        for _ in 1..CAPACITY {
            t.buy(&offer(Species::Guppy, 25), &mut shells, 7, &mut rng)
                .unwrap();
        }
        assert_eq!(t.fish.len(), CAPACITY);
        assert_eq!(
            t.buy(&offer(Species::Guppy, 25), &mut shells, 7, &mut rng),
            Err(BuyError::TankFull)
        );
        let before = shells;
        assert!(t.sell(1, &mut shells, 7 * 86_400 + 3600));
        assert_eq!(shells, before + 100, "full refund within 24 h");
        assert!(!t.sell(1, &mut shells, 0));
        let before = shells;
        assert!(t.sell(2, &mut shells, 8 * 86_400 + 1));
        assert_eq!(shells, before + 12, "half after 24 h");
        // The Bubbulator doubles the room and turns its setting on.
        shells = 30_000;
        let bub = Offer {
            kind: OfferKind::Upgrade(Upgrade::Bubbulator),
            price: 20_000,
        };
        assert_eq!(t.buy(&bub, &mut shells, 7, &mut rng), Ok(None));
        assert_eq!(t.capacity(), CAPACITY_BUBBULATOR);
        assert!(t.settings.show_bubbulator);
        shells = 20_000;
        assert_eq!(
            t.buy(&bub, &mut shells, 7, &mut rng),
            Err(BuyError::AlreadyOwned)
        );
        // A backdrop is owned and selected; selling the selected one picks
        // the first owned; the last one can't be sold.
        shells = 15_000;
        let bd = Offer {
            kind: OfferKind::Backdrop(3),
            price: BACKDROP_PRICE,
        };
        t.buy(&bd, &mut shells, 7, &mut rng).unwrap();
        assert_eq!(
            (t.owned_backdrops.clone(), t.selected_backdrop),
            (vec![0, 3], 3)
        );
        assert!(t.sell_backdrop(3, &mut shells));
        assert_eq!((t.selected_backdrop, shells), (0, BACKDROP_RESALE));
        // Selling the selected one picks the next owned going forward,
        // wrapping (Deluxe `0x00519470`).
        t.owned_backdrops = vec![0, 2, 4];
        t.selected_backdrop = 2;
        assert!(t.sell_backdrop(2, &mut shells));
        assert_eq!(t.selected_backdrop, 4);
        t.owned_backdrops = vec![1, 2, 5];
        t.selected_backdrop = 5;
        assert!(t.sell_backdrop(5, &mut shells));
        assert_eq!(t.selected_backdrop, 1);
        t.owned_backdrops = vec![0];
        t.selected_backdrop = 0;
        assert!(!t.sell_backdrop(0, &mut shells));
        // Sold slots last for the day.
        t.mark_sold(7, 3);
        assert!(t.sold(7, 3) && !t.sold(8, 3) && !t.sold(7, 2));
    }

    #[test]
    fn resale_full_refund_for_a_day_then_half_by_stage() {
        let mut t = VirtualTank::new(5);
        let mut rng = MtRand::new(3);
        let mut shells = 100_000;
        let id = t
            .buy(&offer(Species::Guppy, 25_000), &mut shells, 7, &mut rng)
            .unwrap()
            .unwrap();
        let f = t.fish_mut(id).unwrap();
        f.born_time = 50_000;
        assert_eq!(f.resale(50_000), -1);
        assert_eq!(f.sell_value(50_000 + REFUND_SECONDS), 25_000);
        // A day later: half, times the guppy's stage multiplier.
        let late = 50_001 + REFUND_SECONDS;
        for (stage, v) in [(0, 12_500), (1, 25_000), (2, 37_500), (4, 62_500)] {
            f.stage = stage;
            assert_eq!(f.sell_value(late), v, "stage {stage}");
        }
        // The guarantee gone (the reconcile clears it a day on, or with the
        // clock behind the purchase): half.
        f.stage = 0;
        f.money_back = false;
        assert_eq!(f.sell_value(50_000), 12_500);
        // A gold-capable guppy gets half instead of the full refund, then
        // its stage multiplier.
        (f.money_back, f.gold, f.stage) = (true, true, 2);
        assert_eq!(f.sell_value(50_000), 37_500);
        f.gold = false;
        let mut per_class = |s: Species, stage: i32| {
            let mut f = VirtualTank::new(1).new_fish(&FishOffer::plain(s), 1000, 0, &mut rng);
            f.stage = stage;
            f.sell_value(late)
        };
        assert_eq!(per_class(Species::Carnivore, 2), 500);
        assert_eq!(per_class(Species::Breeder, 1), 1000);
        assert_eq!(per_class(Species::BallFish, 2), 1500);
        assert_eq!(per_class(Species::SylvesterFish, 2), 1500);
        assert_eq!(per_class(Species::SylvesterFish, 1), 500);
        // A 1-shell fish refunds its price (the resale is 0).
        let f = VirtualTank::new(1).new_fish(&FishOffer::plain(Species::Guppy), 1, 0, &mut rng);
        assert_eq!(f.sell_value(late), 1);
    }

    #[test]
    fn names_are_12_printable_chars_trimmed() {
        assert!(is_name_char(' ') && is_name_char('~') && is_name_char('a'));
        assert!(!is_name_char('\t') && !is_name_char('é') && !is_name_char('\u{7f}'));
        assert_eq!(clean_name("  Bob \t"), Some("Bob".into()));
        assert_eq!(clean_name(" \r\n"), None);
        assert_eq!(NAME_MAX, 12);
    }

    #[test]
    fn save_text_round_trips() {
        let mut t = VirtualTank::new(123_456);
        let mut rng = MtRand::new(11);
        let mut shells = 1_000_000;
        for s in [Species::Guppy, Species::Ultravore, Species::Starcatcher] {
            t.buy(&offer(s, 2500), &mut shells, 20_000, &mut rng)
                .unwrap();
        }
        let mut special = FishOffer::plain(Species::Carnivore);
        special.name = "Ludwig = the 2nd".into();
        special.colors = vec![0, 0x8df6be, 0x009ffa];
        special.variant = true;
        special.sid = 1;
        special.f110 = true;
        special.f0 = 1005;
        t.buy(
            &Offer {
                kind: OfferKind::Fish(special),
                price: 50_000,
            },
            &mut shells,
            20_001,
            &mut rng,
        )
        .unwrap();
        t.fish[0].feed(20_000, 1);
        t.fish[0].hidden = true;
        t.fish[1].mood = 6;
        t.fish[2].drop_counter = 77;
        t.upgrades.food_upgrade = true;
        t.settings.show_names = false;
        t.owned_backdrops = vec![0, 2, 5];
        t.selected_backdrop = 2;
        t.mark_sold(20_001, 6);
        t.mark_sold(20_001, 0);
        let text = t.to_text();
        let back = VirtualTank::from_text(&text, 1);
        assert_eq!(back, t, "{text}");
        assert_eq!(back.fish[3].name, "Ludwig = the 2nd");
        // Garbage and unknown species are skipped; defaults hold.
        let junk = VirtualTank::from_text(
            "next_id=x\nfish.9.species=whale\nfish.4.species=guppy\nowned_backdrops=9\nnonsense",
            77,
        );
        assert_eq!(junk.fish.len(), 1);
        assert_eq!(junk.fish[0].name, "Guppy");
        assert_eq!((junk.next_id, junk.store_seed), (5, 77));
        assert_eq!(junk.owned_backdrops, vec![0]);
    }

    #[test]
    fn birth_init_draws_in_order() {
        let mut t = VirtualTank::new(1);
        let mut rng = MtRand::new(77);
        let f = t.new_fish_at(&FishOffer::plain(Species::Guppy), 25, 500, 43_210_000, &mut rng);
        let mut r = MtRand::new(77);
        let thr = (r.next_u31() % 9 + 12) as i32;
        let interval = 4320 + (r.next_u31() % 200) as i32;
        let mv = (r.next_u31() % 1000) as i32;
        let dv = (r.next_u31() % 12) as i32;
        let home = (r.next_u31() % 374 + 1) as i32;
        assert_eq!(
            (f.growth_threshold, f.drop_baseline, f.mood_variant, f.date_variant, f.hometown),
            (thr, interval, mv, dv, home)
        );
        assert_eq!((f.mood, f.last_reconciled_day, f.care_day_anchor), (3, 500, 499));
        assert!(f.money_back && !f.gold && f.born_time == 43_210_000);
        assert!(f.interests[0] != f.interests[1] && f.interests[1] != f.interests[2]);
        assert!(f.interests.iter().all(|&i| (0..331).contains(&i)));
        assert_eq!(vt_bio::HOMETOWN_COUNT as u32, HOMETOWN_ROLL + 1);
        assert_eq!(vt_bio::INTEREST_COUNT as u32, INTEREST_ROLL);
    }

    #[test]
    fn reconcile_clock_back_and_money_back() {
        let (mut t, id) = tank_with(Species::Guppy);
        let f = t.fish_mut(id).unwrap();
        // The clock went back a day: miss < 0 → the anchor moves, no cost.
        f.reconcile(98);
        assert_eq!((f.mood, f.care_day_anchor, f.last_reconciled_day), (3, 98, 98));
        // The money-back flag clears 24 h after the purchase.
        f.reconcile_at(98, f.born_time + 86_399);
        assert!(f.money_back);
        f.reconcile_at(98, f.born_time + 86_400);
        assert!(!f.money_back);
        let (mut t, id) = tank_with(Species::Guppy);
        let f = t.fish_mut(id).unwrap();
        f.reconcile_at(100, f.born_time - 1);
        assert!(!f.money_back, "clock before the purchase");
    }

    #[test]
    fn sell_values() {
        let (mut t, id) = tank_with(Species::Breeder);
        let born = t.fish(id).unwrap().born_time;
        let f = t.fish_mut(id).unwrap();
        f.purchase_price = 1000;
        assert_eq!(f.resale(born + 86_400), -1);
        assert_eq!(f.sell_value(born), 1000);
        assert_eq!(f.resale(born + 86_401), 500);
        f.stage = 1;
        assert_eq!(f.resale(born + 86_401), 1000);
        f.stage = 2;
        assert_eq!(f.resale(born + 86_401), 1500);
        f.money_back = false;
        assert_eq!(f.resale(born), 1500);
        let (mut t, id) = tank_with(Species::Guppy);
        let f = t.fish_mut(id).unwrap();
        f.purchase_price = 101;
        f.gold = true;
        assert_eq!(f.resale(f.born_time), 50, "gold-capable: half");
        let (mut t, id) = tank_with(Species::SylvesterFish);
        let f = t.fish_mut(id).unwrap();
        (f.purchase_price, f.stage, f.money_back) = (100, 2, false);
        assert_eq!(f.sell_value(0), 150);
        (f.purchase_price, f.stage) = (1, 0);
        assert_eq!(f.sell_value(0), 1, "resale 0: the price");
    }

    #[test]
    fn drop_kinds_by_species() {
        let (mut t, id) = tank_with(Species::Guppy);
        let f = t.fish_mut(id).unwrap();
        let kinds: Vec<_> = [0, 1, 2, 4].iter().map(|&s| { f.stage = s; f.drop_kind() }).collect();
        assert_eq!(kinds, [None, Some(1), Some(2), Some(4)]);
        f.gold = true;
        let kinds: Vec<_> = [0, 1, 2, 4].iter().map(|&s| { f.stage = s; f.drop_kind() }).collect();
        assert_eq!(kinds, [Some(2), Some(4), Some(6), Some(7)]);
        assert_eq!(kinds.iter().map(|k| shells_of_kind(k.unwrap())).collect::<Vec<_>>(), [2, 5, 10, 20]);
        f.gold = false;
        f.sid = 0;
        f.stage = 0;
        assert_eq!(f.drop_kind(), Some(7));
        f.sid = 5;
        assert_eq!(f.drop_kind(), None);
        f.stage = 2;
        assert_eq!(f.drop_kind(), Some(7));
        let v = |sp: Species, stage: i32| {
            let (mut t, id) = tank_with(sp);
            let f = t.fish_mut(id).unwrap();
            f.stage = stage;
            f.shell_value()
        };
        assert_eq!(v(Species::Carnivore, 0), 5);
        assert_eq!(v(Species::Ultravore, 0), 20);
        assert_eq!(v(Species::Beetlemuncher, 0), 10);
        assert_eq!(v(Species::BiFish, 0), 2);
        assert_eq!((v(Species::SylvesterFish, 1), v(Species::SylvesterFish, 0)), (10, 20));
        assert_eq!((v(Species::BallFish, 0), v(Species::BallFish, 1), v(Species::BallFish, 2)), (1, 2, 5));
        assert_eq!(v(Species::Starcatcher, 0), 0);
        assert_eq!(v(Species::Breeder, 2), 0);
    }

    #[test]
    fn hungry_fish_hold_and_drops_off_reset() {
        let (mut t, id) = tank_with(Species::Carnivore);
        let f = t.fish_mut(id).unwrap();
        (f.mood, f.drop_baseline, f.hunger) = (0, 4400, -1);
        let mut rng = MtRand::new(1);
        for _ in 0..4401 {
            assert!(t.tick_drops(&mut rng).is_empty());
        }
        assert_eq!(t.fish(id).unwrap().drop_counter, 4400 - 90, "held 90 short");
        t.fish_mut(id).unwrap().hunger = 0;
        let mut n = 0;
        while t.tick_drops(&mut rng).is_empty() {
            n += 1;
        }
        assert_eq!(n, 89, "fed: drops once the timer reaches the interval");
        // Drops off: the timer resets past the interval, nothing builds up.
        t.settings.allow_shell_drops = false;
        for _ in 0..4402 {
            assert!(t.tick_drops(&mut rng).is_empty());
        }
        assert!(t.fish(id).unwrap().drop_counter <= 4400);
        t.settings.allow_shell_drops = true;
        let e = (0..4401).find_map(|_| t.tick_drops(&mut rng).pop()).unwrap();
        let f = t.fish(id).unwrap();
        assert_eq!((e.x, e.y, e.shells, e.kind), (f.x + 5, f.y + 10, 5, 4));
        // Hidden fish don't drop.
        t.fish_mut(id).unwrap().hidden = true;
        let c = t.fish(id).unwrap().drop_counter;
        t.tick_drops(&mut rng);
        assert_eq!(t.fish(id).unwrap().drop_counter, c);
    }

    #[test]
    fn growth_food_upgrade_and_crown() {
        let (mut t, id) = tank_with(Species::Guppy);
        let f = t.fish_mut(id).unwrap();
        f.growth_threshold = 12;
        let mut day = 100;
        let mut meals = 0;
        let mut crowned_at = None;
        while crowned_at.is_none() && day < 400 {
            match f.feed(day, 2) {
                Some(m) => {
                    meals += 1;
                    if m.crowned {
                        crowned_at = Some(meals);
                    }
                }
                None => day += 1,
            }
        }
        // +2 a meal: 6 meals to stage 1, 6 to stage 2, then 48 to 8 × 12.
        assert_eq!(crowned_at, Some(6 + 6 + 48));
        assert_eq!(f.stage, 4);
        // A guppy special 0 never gets a meal credit.
        let (mut t, id) = tank_with(Species::Guppy);
        let f = t.fish_mut(id).unwrap();
        f.sid = 0;
        assert_eq!(f.feed(100, 0), None);
        assert_eq!(f.feeds_today, 0);
    }

    #[test]
    fn food_census_by_diet_and_stage() {
        let mut t = VirtualTank::new(1);
        let mut shells = 1_000_000;
        let mut rng = MtRand::new(1);
        for sp in [
            Species::Guppy,
            Species::Carnivore,
            Species::Starcatcher,
            Species::Beetlemuncher,
            Species::Ultravore,
            Species::BallFish,
            Species::SylvesterFish,
            Species::Breeder,
        ] {
            t.buy(&offer(sp, 1), &mut shells, 9, &mut rng).unwrap();
        }
        assert_eq!(t.food_census(), [1, 1, 1, 1, 1, 0, 0, 1]);
        t.fish[5].stage = 1; // BallFish → 5
        t.fish[6].stage = 1; // SylvesterFish → 3
        t.fish[1].f0 = 1006; // the Oscar on a special diet → 4
        t.fish[2].hidden = true; // hidden fish don't count
        assert_eq!(t.food_census(), [0, 0, 1, 2, 1, 1, 0, 0]);
        assert_eq!(t.feed_options(), vec![2, 3, 4, 5]);
        assert_eq!((max_pellets(0), max_pellets(7), max_pellets(30)), (5, 7, 9));
    }

    #[test]
    fn breeder_makes_one_vt_baby() {
        let (mut t, id) = tank_with(Species::Breeder);
        let mut rng = MtRand::new(4);
        assert_eq!(t.breeder_baby(id, 100, 900, " Jr", &mut rng), None, "stage 0");
        t.fish_mut(id).unwrap().stage = 2;
        t.fish_mut(id).unwrap().name = "Mom".into();
        let b = t.breeder_baby(id, 100, 900, " Jr", &mut rng).unwrap();
        let baby = t.fish(b).unwrap();
        assert_eq!((baby.species, baby.name.as_str(), baby.hometown), (Species::Guppy, "Mom Jr", 0));
        assert!(baby.gold && baby.money_back && baby.born_time == 900);
        assert_eq!((baby.stage, baby.mood, baby.parent), (0, 3, Some(id)));
        assert_eq!(t.fish(id).unwrap().babies, 1);
        assert_eq!(t.breeder_baby(id, 100, 900, " Jr", &mut rng), None, "one only");
        let mut shells = 0;
        assert!(t.sell(id, &mut shells, 900));
        assert_eq!(t.fish(b).unwrap().parent, None);
    }

    #[test]
    fn old_saves_migrate() {
        let text = "version=1\nfish.3.species=guppy\nfish.3.born=20000\nfish.3.mood=5\n";
        let t = VirtualTank::from_text(text, 1);
        let f = &t.fish[0];
        assert_eq!((f.born_time, f.money_back, f.gold), (20_000 * 86_400, true, false));
        assert_eq!((f.hunger, f.babies, f.parent, f.date_variant), (HUNGER_UNSET, 0, None, 0));
        assert_eq!((t.saved_at, t.transients.drops.len()), (0, 0));
        // And the new fields round-trip.
        let mut t = t;
        t.fish[0].hunger = -400;
        t.fish[0].parent = Some(9);
        t.saved_at = 1_700_000_000;
        t.transients.drops.push((10.5, 20.0, 5, 4, false));
        t.transients.feeders.push((100, 200));
        let back = VirtualTank::from_text(&t.to_text(), 1);
        assert_eq!(back, t);
    }

    #[test]
    fn godot_rng_matches_godot() {
        // The remaster's T2548: seeds 1..3, first `randi() % 200`.
        let first: Vec<u32> = (1..=3).map(|s| GodotRng::new(s).randi() % 200).collect();
        assert_eq!(first, [97, 50, 44]);
    }
}
