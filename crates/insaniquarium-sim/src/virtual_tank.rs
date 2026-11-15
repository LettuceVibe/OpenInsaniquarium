//! The Virtual Tank's persistent model: the tank record (upgrades,
//! settings, backdrops, store seed) and one [`VtFish`] per owned fish with
//! its name, mood, meals today, growth and shell-drop counters; the days
//! and mood rules, shell drops, buying and selling, and the save text.
//!
//! Spec: `docs/remaster-port/virtual-tank.md` §2 (persistence, days and
//! mood), §3.4 (shell drops), §4.6 (buying/selling). Every rule here is
//! `remaster` (read from `shell/virtual_model.gd`) unless noted. The sim
//! never reads a clock: the app passes the current local day number in
//! ([`day_number`]).

use sexy_core::rand::MtRand;

use crate::vt_bio;
use crate::vt_store::{FishOffer, Offer, OfferKind, Upgrade};

/// Fish allowed without / with the Bubbulator (`VM 7–8`).
pub const CAPACITY: usize = 10;
pub const CAPACITY_BUBBULATOR: usize = 20;
/// Credited meals per day (`VM FEEDS_PER_DAY`).
pub const FEEDS_PER_DAY: i32 = 3;
pub const MOOD_MAX: i32 = 6;
/// Shell-drop interval: base `4320 + r % 200`, minus 540 per mood point,
/// never below 360 (`VM 14–16`, `drop_interval`).
pub const DROP_BASE_MIN: i32 = 4320;
pub const DROP_MOOD_STEP: i32 = 540;
pub const DROP_INTERVAL_FLOOR: i32 = 360;
/// Backdrop price and resale (`VM 10–11`).
pub const BACKDROP_PRICE: i32 = 15_000;
pub const BACKDROP_RESALE: i32 = 10_000;
/// Feeder guppies at once (`VV _drop_special`: fewer than 4).
pub const MAX_FEEDERS: usize = 4;
/// Free pellets at once (`food_capacity 6`, `VV 1074`).
pub const MAX_PELLETS: usize = 6;
/// Shells start here on a new remaster profile; the Rust profile starts
/// at 0 (spec §8.17). Not applied: shells belong to the Adventure profile.
pub const REMASTER_START_SHELLS: i32 = 200;

/// Pets on display without / with the bonus store's "7 Pet Virtual Tank
/// Limit" (`VV PET_TANK_LIMIT`, `_pet_limit`; spec §5.6).
pub const PET_LIMIT: usize = 3;
pub const PET_LIMIT_BONUS: usize = 7;
/// Longest fish name, in characters (the name line edits' `max_length`).
pub const NAME_MAX: usize = 32;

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
    let t = typed.trim();
    (!t.is_empty()).then(|| t.chars().take(NAME_MAX).collect())
}

/// Mood labels 0..5 (`VM 22`); mood 6 picks from [`MOOD_TOP`].
pub const MOOD_LABELS: [&str; 6] = [
    "Horribly Depressed",
    "Feeling Neglected",
    "Quite Hungry",
    "Contented",
    "Happy",
    "Chipper",
];
pub const MOOD_TOP: [&str; 5] = [
    "Super Pumped",
    "Lovin' It!",
    "High on Life",
    "Totally Stoked",
    "Fish-tastic!",
];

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

    /// The feed-bar option this species eats (`VM CLASS_OPTION`, spec
    /// §3.2): −1 = click pellets. Options 4–7 (the virtual-only species'
    /// foods) are reported as the remaster does, but the feed bar only
    /// offers the ported ones ([`VirtualTank::feed_bar_options`]); those
    /// species eat pellets here.
    pub fn food_option(self) -> i32 {
        match self {
            Species::Carnivore | Species::Guppycruncher | Species::BiFish => 0,
            Species::Starcatcher => 1,
            Species::Beetlemuncher => 2,
            Species::Ultravore => 3,
            Species::SylvesterFish => 4,
            Species::BallFish => 7,
            _ => -1,
        }
    }

    /// Grows through stages 0..2 by meals: only guppies (`VM feed`).
    /// remaster: C44 — Breeders used to grow here too.
    pub fn grows(self) -> bool {
        matches!(self, Species::Guppy)
    }

    /// Half the board body's size: the record's centre is its body's
    /// top-left plus this (`VV 1155`; the Ultravore's body is 160 px).
    pub fn half_size(self) -> i32 {
        if self == Species::Ultravore { 80 } else { 40 }
    }
}

/// A special diet (`f0`) → its feed-bar option (`VM SPECIAL_DIET_OPTION`).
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

/// `VM mood_label`.
pub fn mood_label(mood: i32, variant: i32) -> &'static str {
    let m = mood.clamp(0, MOOD_MAX);
    if m == MOOD_MAX {
        MOOD_TOP[variant.rem_euclid(MOOD_TOP.len() as i32) as usize]
    } else {
        MOOD_LABELS[m as usize]
    }
}

/// `VM drop_interval`: ticks between shell drops for a baseline and mood.
/// The mood is capped at 6 but not raised to 0: a negative mood makes the
/// interval longer (remaster: C44, T2491).
pub fn drop_interval(baseline: i32, mood: i32) -> i32 {
    let b = baseline.clamp(DROP_BASE_MIN, DROP_BASE_MIN + 199);
    (b - mood.min(MOOD_MAX) * DROP_MOOD_STEP).max(DROP_INTERVAL_FLOOR)
}

impl VtFish {
    /// `VM reconcile`: on a new day, lose a mood point per whole day missed
    /// since the last day of three meals (the day after it is free), and
    /// reset today's meals.
    pub fn reconcile(&mut self, day: i64) {
        if day > self.last_reconciled_day {
            let missed = (day - self.care_day_anchor - 1).max(0);
            self.mood = (i64::from(self.mood) - missed).max(0) as i32;
            self.feeds_today = 0;
            self.last_reconciled_day = day;
        }
    }

    /// `VM feed`: credit one meal. `None` when it has had its three today
    /// (the food is still eaten); else `Some(shells)` paid for it (the
    /// Starcatcher's 5 every third meal).
    pub fn feed(&mut self, day: i64, nutrition: i32) -> Option<i32> {
        self.reconcile(day);
        if self.feeds_today >= FEEDS_PER_DAY {
            return None;
        }
        self.feeds_today += 1;
        if self.feeds_today == FEEDS_PER_DAY {
            self.mood = (self.mood + 1).min(MOOD_MAX);
            self.care_day_anchor = day;
        }
        if self.species.grows() && self.stage < 2 {
            // remaster: nutrition is only ever 0 or 1, so the Food Upgrade
            // never speeds growth (spec §8.5); kept.
            self.growth_progress += if nutrition >= 2 { 2 } else { 1 };
            if self.growth_progress >= self.growth_threshold {
                self.stage += 1;
                self.growth_progress = 0;
            }
        }
        self.total_feeds += 1;
        let mut reward = 0;
        if self.species == Species::Starcatcher {
            self.penta_feeds += 1;
            if self.penta_feeds >= 3 {
                self.penta_feeds = 0;
                reward = 5;
            }
        }
        Some(reward)
    }

    /// `VM shell_value`: shells per timed drop (0 = no drop).
    pub fn shell_value(&self) -> i32 {
        let s = self.stage;
        match self.species {
            Species::Carnivore => 5,
            Species::Ultravore => 20,
            Species::BiFish => 2,
            Species::Beetlemuncher => 10,
            Species::SylvesterFish => {
                if s == 1 {
                    10
                } else {
                    20
                }
            }
            Species::BallFish => match s {
                1 => 2,
                s if s >= 2 => 5,
                _ => 1,
            },
            Species::Guppy => [0, 2, 5, 10, 20][s.clamp(0, 4) as usize],
            // The Guppycruncher's drop is a larva worth 7 (tick_drops), not
            // a shell (remaster: C44, T2520).
            Species::Guppycruncher | Species::Starcatcher | Species::Breeder => 0,
        }
    }

    /// "Likes A, B, and C." (`VM` interests line; the exe's format).
    pub fn likes(&self) -> String {
        let i = |k: usize| {
            vt_bio::INTERESTS
                .get(self.interests[k].max(0) as usize)
                .copied()
                .unwrap_or("")
        };
        format!("Likes {}, {}, and {}.", i(0), i(1), i(2))
    }

    pub fn hometown(&self) -> &'static str {
        vt_bio::HOMETOWNS
            .get(self.hometown.max(0) as usize)
            .copied()
            .unwrap_or("Virtual Tank")
    }

    pub fn mood_label(&self) -> &'static str {
        mood_label(self.mood, self.mood_variant)
    }

    /// `VM food_option`: a special diet overrides the species' option.
    pub fn food_option(&self) -> i32 {
        diet_option(self.f0).unwrap_or_else(|| self.species.food_option())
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
        }
    }

    /// `VM capacity`.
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

    /// `VM reconcile_all`.
    pub fn reconcile_all(&mut self, day: i64) {
        for f in &mut self.fish {
            f.reconcile(day);
        }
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

    /// `VM new_fish`: a record for a bought fish. `rng` rolls the bio
    /// (cosmetic; the remaster uses a separate random stream for it).
    pub fn new_fish(&mut self, o: &FishOffer, price: i32, day: i64, rng: &mut MtRand) -> VtFish {
        let n = self.next_id;
        self.next_id += 1;
        let name = if o.name.is_empty() {
            o.species.name().to_string()
        } else {
            o.name.clone()
        };
        let hometown = (rng.next_u31() % (vt_bio::HOMETOWNS.len() as u32 - 1) + 1) as i32;
        let mut interests = [0; 3];
        let mut k = 0;
        while k < 3 {
            let v = (rng.next_u31() % vt_bio::INTERESTS.len() as u32) as i32;
            if !interests[..k].contains(&v) {
                interests[k] = v;
                k += 1;
            }
        }
        let mood_variant = (rng.next_u31() % 1000) as i32;
        let (cx, cy) = (80 + (n as i32 * 83) % 480, 105 + (n as i32 * 67) % 250);
        VtFish {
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
            care_day_anchor: day,
            stage: 0,
            growth_progress: 0,
            growth_threshold: 12 + (n as i32 * 5) % 9,
            drop_counter: 0,
            drop_baseline: 0,
            penta_feeds: 0,
            x: cx - 40,
            y: cy - 40,
            hidden: false,
            hometown,
            interests,
            mood_variant,
            special: o.category() != 9,
            vx: if n % 2 == 1 { -0.35 } else { 0.35 },
            vy: 0.12,
            frame: 0,
            ticks: 0,
        }
    }

    /// `VM buy`: pay for `offer` and apply it. Fish are appended (the new
    /// record's id is returned); an upgrade turns its setting on; a
    /// backdrop is added and selected.
    pub fn buy(
        &mut self,
        offer: &Offer,
        shells: &mut i32,
        day: i64,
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
                let f = self.new_fish(o, offer.price, day, rng);
                id = Some(f.id);
                self.fish.push(f);
            }
        }
        *shells -= offer.price;
        Ok(id)
    }

    /// `VM sell`: remove the fish and refund its full price (at least 1;
    /// the "one day money back guarantee" isn't enforced).
    pub fn sell(&mut self, id: u32, shells: &mut i32) -> bool {
        let Some(i) = self.fish.iter().position(|f| f.id == id) else {
            return false;
        };
        let f = self.fish.remove(i);
        *shells = (*shells + f.purchase_price.max(1)).min(9_999_999);
        true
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
            self.selected_backdrop = self.owned_backdrops[0];
        }
        *shells += BACKDROP_RESALE;
        true
    }

    /// The shell-drop half of `VM step` (`move = false`), once per tick
    /// while the tank is shown: each fish's counter, and a drop when it
    /// reaches the interval for its mood. One draw for each new baseline.
    pub fn tick_drops(&mut self, rng: &mut impl DropRng) -> Vec<DropEvent> {
        let mut out = Vec::new();
        if !self.settings.allow_shell_drops {
            return out;
        }
        for f in &mut self.fish {
            if f.drop_baseline == 0 {
                f.drop_baseline = DROP_BASE_MIN + rng.below(200) as i32;
            }
            f.drop_counter += 1;
            if f.drop_counter >= drop_interval(f.drop_baseline, f.mood) {
                f.drop_counter = 0;
                f.drop_baseline = DROP_BASE_MIN + rng.below(200) as i32;
                // Offsets are from the body's centre, as the remaster's
                // records hold it (remaster: C46).
                let (cx, cy) = f.centre();
                if f.species == Species::Guppycruncher {
                    out.push(DropEvent {
                        x: cx + 4,
                        y: cy - 10,
                        shells: 7,
                        larva: true,
                    });
                } else {
                    let v = f.shell_value();
                    if v > 0 {
                        let (dx, dy) = if f.species == Species::Ultravore {
                            (40, 90)
                        } else {
                            (5, 10)
                        };
                        out.push(DropEvent {
                            x: cx + dx,
                            y: cy + dy,
                            shells: v,
                            larva: false,
                        });
                    }
                }
            }
        }
        out
    }

    /// The feed-bar options for the fish in the tank, distinct and sorted
    /// (`VM feed_options`), 0..=7.
    pub fn feed_options(&self) -> Vec<i32> {
        let mut v: Vec<i32> = self
            .fish
            .iter()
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
            String::from("# OpenInsaniquarium Virtual Tank (written by the game).\nversion=1\n");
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
        ints[k] = v.clamp(0, vt_bio::INTERESTS.len() as i32 - 1);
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
        hometown: num("hometown", 1).clamp(0, vt_bio::HOMETOWNS.len() as i32 - 1),
        interests: ints,
        mood_variant: num("mood_variant", 0),
        special: flag("special"),
        vx: fnum("vx", if id % 2 == 1 { -0.35 } else { 0.35 }),
        vy: fnum("vy", 0.12),
        frame: num("frame", 0),
        ticks: num("ticks", 0),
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
        assert_eq!((f.mood, f.feeds_today), (3, 0));
        assert_eq!(f.feed(100, 0), Some(0));
        assert_eq!(f.feed(100, 0), Some(0));
        assert_eq!(f.mood, 3);
        assert_eq!(f.feed(100, 0), Some(0));
        assert_eq!((f.mood, f.care_day_anchor), (4, 100));
        assert_eq!(f.feed(100, 0), None, "fourth meal refused");
        assert_eq!(f.total_feeds, 3);
        // The next day resets the count; mood doesn't drop the day after care.
        assert_eq!(f.feed(101, 0), Some(0));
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
        // Away for a stretch then back once: one reconcile, k days.
        let (mut t2, id2) = tank_with(Species::Guppy);
        let g = t2.fish_mut(id2).unwrap();
        g.reconcile(103);
        assert_eq!(g.mood, 1, "3 − (103 − 100 − 1)");
        assert_eq!(mood_label(6, 7), "High on Life");
        assert_eq!(mood_label(3, 0), "Contented");
        assert_eq!(mood_label(-2, 0), "Horribly Depressed");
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
        assert_eq!(f.shell_value(), 2);
        let (mut t, id) = tank_with(Species::Starcatcher);
        let s = t.fish_mut(id).unwrap();
        assert_eq!(s.feed(100, 0), Some(0));
        assert_eq!(s.feed(100, 0), Some(0));
        assert_eq!(s.feed(100, 0), Some(5));
        assert_eq!(s.stage, 0, "only guppies grow");
    }

    #[test]
    fn shell_drop_interval_shrinks_with_mood() {
        assert_eq!(drop_interval(4320, 0), 4320);
        assert_eq!(drop_interval(4519, 0), 4519);
        assert_eq!(drop_interval(4400, 3), 4400 - 1620);
        assert_eq!(drop_interval(4320, 6), 1080);
        assert_eq!(drop_interval(9999, 6), 4519 - 3240, "baseline clamped");
        assert_eq!(drop_interval(0, 9), 1080, "mood capped at 6");
        assert_eq!(drop_interval(4320, -1), 4860, "negative mood not raised");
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
        assert!(t.sell(1, &mut shells));
        assert_eq!(shells, before + 100, "full refund");
        assert!(!t.sell(1, &mut shells));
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
        assert!(!t.sell_backdrop(0, &mut shells));
        // Sold slots last for the day.
        t.mark_sold(7, 3);
        assert!(t.sold(7, 3) && !t.sold(8, 3) && !t.sold(7, 2));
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
    fn godot_rng_matches_godot() {
        // The remaster's T2548: seeds 1..3, first `randi() % 200`.
        let first: Vec<u32> = (1..=3).map(|s| GodotRng::new(s).randi() % 200).collect();
        assert_eq!(first, [97, 50, 44]);
    }
}
