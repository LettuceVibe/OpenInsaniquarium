//! The Virtual Tank's store stock (Deluxe's Fish Emporium,
//! `Sexy::StoreScreen`): 8 slots built from the profile's store seed and
//! the stock day. The stock day is fixed for a run of the game (the app
//! passes it in), so the stock and the sold flags stay the same until the
//! next launch on a later day.
//!
//! Spec: `docs/re/screens/virtual-tank-store.md` (all `static`): "Stock
//! day and seed", "Generator", "Specials", "Speech lines", "Buying". The
//! store's own MTRand (the store stream) is the generator here; the fish
//! constructors' app-stream draws belong to the fish package and are not
//! made (spec "Open questions").
//!
//! The store's texts are the original's and are not in this repository:
//! this module names them by their address in `Insaniquarium.exe`
//! ([`text`]), and the app reads them from the player's install.

use sexy_core::rand::MtRand;

use crate::virtual_tank::{BACKDROP_PRICE, Species, Upgrades};

/// Store slots: 0..=2 the left column (Guppy, Carnivore, featured), 3..=6
/// the top row, 7 the right plate (backdrop).
pub const SLOTS: usize = 8;

/// Addresses of the store's strings in the reference `Insaniquarium.exe`
/// (spec "Speech lines", "Buying", "Specials"). The app looks them up
/// (`vt_text.rs`); nothing here carries the text.
pub mod text {
    /// Speech: sold, Bubbulator, backdrop, Alien Attractor, Food Upgrade.
    pub const SOLD_OUT: u32 = 0x005a_1f70;
    pub const BUBBULATOR: u32 = 0x005a_1f34;
    pub const BACKDROP: u32 = 0x005a_1efc;
    pub const ALIEN_ATTRACTOR: u32 = 0x005a_1ea8;
    pub const FOOD_UPGRADE: u32 = 0x005a_1e74;
    /// Special 2's own line.
    pub const SPECIAL_2: u32 = 0x005a_1e3c;
    /// "%s" formats for a named fish: the name ends in '.' / doesn't.
    pub const NAMED_DOT: u32 = 0x005a_1e30;
    pub const NAMED: u32 = 0x005a_1e24;
    /// By category 0..=8 (7 and 8 share one).
    pub const BY_CATEGORY: [u32; 9] = [
        0x005a_1e00,
        0x005a_1de0,
        0x005a_1db4,
        0x005a_1d94,
        0x005a_1d54,
        0x005a_1d20,
        0x005a_1cfc,
        0x005a_1cb8,
        0x005a_1cb8,
    ];
    pub const RARE: u32 = 0x005a_1c90;
    pub const GUPPY_VARIANT: u32 = 0x005a_1c48;
    pub const GUPPY: u32 = 0x005a_1c0c;
    pub const OSCAR: u32 = 0x005a_1bcc;
    pub const ULTRA: u32 = 0x005a_1aec;
    pub const PENTA: u32 = 0x005a_1b98;
    pub const GRUBBER: u32 = 0x005a_1b64;
    pub const BREEDER: u32 = 0x005a_1b18;
    pub const SYLVESTER: u32 = 0x005a_1a88;
    pub const BALLFISH: u32 = 0x005a_1abc;
    pub const BIFISH: u32 = 0x005a_1a4c;
    pub const OTHER_FISH: u32 = 0x005a_1a08;
    /// The thank-you line.
    pub const THANKS: u32 = 0x005a_577c;
    /// Dialog 0xe "not enough shells": header, body format, and the nouns
    /// (fish, Bubbulator, backdrop, Alien Attractor, Food Upgrade).
    pub const NOT_ENOUGH_TITLE: u32 = 0x005a_27ec;
    pub const NOT_ENOUGH: u32 = 0x005a_5970;
    pub const NOUN_FISH: u32 = 0x005a_5a08;
    pub const NOUN_BUBBULATOR: u32 = 0x005a_59f8;
    pub const NOUN_BACKDROP: u32 = 0x005a_59e8;
    pub const NOUN_ALIEN_ATTRACTOR: u32 = 0x005a_59d4;
    pub const NOUN_FOOD_UPGRADE: u32 = 0x005a_59c4;
    /// Dialog 0xe "tank full": header, body without / with the Bubbulator.
    pub const TANK_FULL_TITLE: u32 = 0x005a_58c8;
    pub const TANK_FULL: u32 = 0x005a_58e0;
    pub const TANK_FULL_BUBBULATOR: u32 = 0x005a_5878;
    /// Dialog 0x23 confirm: header, and the bodies (Bubbulator, backdrop,
    /// Alien Attractor, Food Upgrade).
    pub const CONFIRM_TITLE: u32 = 0x005a_92f4;
    pub const CONFIRM_BUBBULATOR: u32 = 0x005a_5828;
    pub const CONFIRM_BACKDROP: u32 = 0x005a_57a8;
    pub const CONFIRM_ALIEN_ATTRACTOR: u32 = 0x005a_57fc;
    pub const CONFIRM_FOOD_UPGRADE: u32 = 0x005a_57d0;
    /// FishNamingDialog: header, prompt, the money-back note.
    pub const NAME_TITLE: u32 = 0x005a_73f8;
    pub const NAME_PROMPT: u32 = 0x005a_5850;
    pub const NAME_NOTE: u32 = 0x005a_7408;
    /// Dialog 0xe for a blank name.
    pub const INVALID_NAME_TITLE: u32 = 0x005a_90dc;
    pub const INVALID_NAME: u32 = 0x005a_90ec;
    /// The preset names of specials 0..=4 (`MakeSpecial`).
    pub const SPECIAL_NAMES: [u32; 5] = [
        0x005a_5774,
        0x005a_576c,
        0x005a_5764,
        0x005a_5758,
        0x005a_5750,
    ];

    /// The naming eggs' names (only their hashes are used here; the app's
    /// test checks them against the install).
    pub const EGG_MUSICAL_NAME: u32 = 0x005a_8c2c;
    pub const EGG_SPECIAL5_NAME: u32 = 0x0059_dbc0;

    /// Every address above, for the app's lookup table.
    pub const ALL: &[u32] = &[
        SOLD_OUT,
        BUBBULATOR,
        BACKDROP,
        ALIEN_ATTRACTOR,
        FOOD_UPGRADE,
        SPECIAL_2,
        NAMED_DOT,
        NAMED,
        0x005a_1e00,
        0x005a_1de0,
        0x005a_1db4,
        0x005a_1d94,
        0x005a_1d54,
        0x005a_1d20,
        0x005a_1cfc,
        0x005a_1cb8,
        RARE,
        GUPPY_VARIANT,
        GUPPY,
        OSCAR,
        ULTRA,
        PENTA,
        GRUBBER,
        BREEDER,
        SYLVESTER,
        BALLFISH,
        BIFISH,
        OTHER_FISH,
        THANKS,
        NOT_ENOUGH_TITLE,
        NOT_ENOUGH,
        NOUN_FISH,
        NOUN_BUBBULATOR,
        NOUN_BACKDROP,
        NOUN_ALIEN_ATTRACTOR,
        NOUN_FOOD_UPGRADE,
        TANK_FULL_TITLE,
        TANK_FULL,
        TANK_FULL_BUBBULATOR,
        CONFIRM_TITLE,
        CONFIRM_BUBBULATOR,
        CONFIRM_BACKDROP,
        CONFIRM_ALIEN_ATTRACTOR,
        CONFIRM_FOOD_UPGRADE,
        NAME_TITLE,
        NAME_PROMPT,
        NAME_NOTE,
        INVALID_NAME_TITLE,
        INVALID_NAME,
        0x005a_5774,
        0x005a_576c,
        0x005a_5764,
        0x005a_5758,
        0x005a_5750,
        EGG_MUSICAL_NAME,
        EGG_SPECIAL5_NAME,
    ];
}

/// The featured slot's upgrades, in the order it offers them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Upgrade {
    Bubbulator,
    AlienAttractor,
    FoodUpgrade,
}

impl Upgrade {
    pub fn price(self) -> i32 {
        match self {
            Upgrade::Bubbulator => 20_000,
            Upgrade::AlienAttractor => 50_000,
            Upgrade::FoodUpgrade => 20_000,
        }
    }
}

/// A fish for sale.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FishOffer {
    pub species: Species,
    pub variant: bool,
    pub rare: bool,
    pub seed: i32,
    pub fc: bool,
    pub f104: bool,
    pub ff6: bool,
    pub f110: bool,
    pub ff5: bool,
    pub f0: i32,
    /// Special id (0..=5), −1 otherwise.
    pub sid: i32,
    /// The fish's name (`+0xb0`): empty for a random fish; a special's
    /// preset name once the screen has filled it in from the install
    /// ([`crate::virtual_screen::VirtualScreen::special_names`]).
    pub name: String,
    /// Explicit colours (0xRRGGBB) `+0x1d8`, `+0x1e8`, `+0x1f8` of a
    /// special.
    pub colors: Vec<u32>,
    /// BiFish draw form `+0x230` (0 or 1, `MakeFish`): which BILATERUS row
    /// its store icon uses. 0 for every other fish.
    pub draw_form: i32,
}

impl FishOffer {
    pub fn plain(species: Species) -> Self {
        FishOffer {
            species,
            variant: false,
            rare: false,
            seed: 0,
            fc: false,
            f104: false,
            ff6: false,
            f110: false,
            ff5: false,
            f0: 0,
            sid: -1,
            name: String::new(),
            colors: Vec::new(),
            draw_form: 0,
        }
    }

    /// `Category` (`0x00501060`): 8 special, else the one set feature
    /// 0..=6, 7 for several, 9 for none.
    pub fn category(&self) -> i32 {
        if self.sid >= 0 {
            return 8;
        }
        let mut c = 9;
        let mut n = 0;
        for (on, cat) in [
            (self.fc, 0),
            (self.f104, 1),
            (self.ff6, 2),
            (self.f110, 3),
            (self.ff5, 4),
            (matches!(self.f0, 3..=5), 5),
            (matches!(self.f0, 1000 | 1005 | 1006), 6),
        ] {
            if on {
                c = cat;
                n += 1;
            }
        }
        if n > 1 { 7 } else { c }
    }

    /// `Price` (`0x00519730`).
    pub fn price(&self) -> i32 {
        match self.category() {
            0 | 3 | 6 => 30_000,
            1 | 2 | 4 | 5 => 25_000,
            7 => 40_000,
            8 => 50_000,
            _ => {
                let base = match self.species {
                    Species::Guppy if self.variant => {
                        if self.rare {
                            2500
                        } else {
                            500
                        }
                    }
                    Species::Guppy => 25,
                    Species::Carnivore if self.variant => {
                        if self.rare {
                            5000
                        } else {
                            1000
                        }
                    }
                    Species::Carnivore => 100,
                    Species::Ultravore | Species::BiFish => 10_000,
                    Species::Beetlemuncher => 3500,
                    Species::Starcatcher | Species::Guppycruncher => 2500,
                    Species::Breeder => 5000,
                    Species::SylvesterFish => 15_000,
                    Species::BallFish => 20_000,
                };
                let p = base / 5 * 5;
                if p <= 0 { 10 } else { p }
            }
        }
    }

    /// Feature reset (`0x00519700`).
    fn reset_features(&mut self) {
        self.f0 = 0;
        self.fc = false;
        self.f104 = false;
        self.ff5 = false;
        self.f110 = false;
        self.ff6 = false;
    }

    /// `Valid` (`0x00519650`).
    fn valid(&self) -> bool {
        let s = self.species;
        !(self.f104 && !eligible(1, s)
            || self.ff5 && !eligible(4, s)
            || matches!(self.f0, 3..=5) && !eligible(5, s)
            || matches!(self.f0, 1000 | 1005 | 1006) && !eligible(6, s))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum OfferKind {
    Fish(FishOffer),
    Upgrade(Upgrade),
    /// A backdrop by VT id (0..5).
    Backdrop(i32),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Offer {
    pub kind: OfferKind,
    pub price: i32,
}

impl Offer {
    fn fish(f: FishOffer) -> Self {
        Offer {
            price: f.price(),
            kind: OfferKind::Fish(f),
        }
    }
}

/// The day's stock, in slot order.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Stock {
    pub slots: Vec<Offer>,
    /// How many numbers the build drew from the store stream.
    pub draws: u32,
}

impl Stock {
    /// Gives each special offer its preset name, `names[sid]` (Deluxe's
    /// strings, read from the exe by the app: `text::SPECIAL_NAMES`).
    pub fn name_specials(&mut self, names: &[String; 5]) {
        for o in &mut self.slots {
            if let OfferKind::Fish(f) = &mut o.kind
                && let Some(n) = usize::try_from(f.sid).ok().and_then(|i| names.get(i))
            {
                f.name = n.clone();
            }
        }
    }
}

/// The forced feature schedule (`Schedule(forced)`'s 100-entry table,
/// indexed by the stock day mod 100).
pub fn schedule(i: i64) -> i32 {
    let i = i % 100;
    // A negative day gives a negative remainder (signed 64-bit `%`); the
    // table has no such entry, so fold it as the unsigned index would.
    let i = if i < 0 { i + 100 } else { i };
    if i % 10 == 0 {
        return if (i / 10) % 2 == 1 { 8 } else { 7 };
    }
    if i % 2 == 0 {
        return 5;
    }
    match i % 10 {
        1 | 5 => return 3,
        3 => return 1,
        _ => {}
    }
    match i % 20 {
        7 => 2,
        9 => 0,
        17 => 6,
        19 => 4,
        _ => 5,
    }
}

/// `Eligible(cap, type)` (`0x005195e0`).
fn eligible(cap: i32, s: Species) -> bool {
    use Species::*;
    match cap {
        1 => !matches!(s, BallFish | Starcatcher),
        4 => !matches!(s, Starcatcher | Guppycruncher | BallFish),
        5 => s != BallFish,
        6 => !matches!(s, Starcatcher | Guppycruncher),
        _ => true,
    }
}

/// `MakeFish`'s cumulative type weights.
const WEIGHTS: [(u32, Species); 8] = [
    (26, Species::Starcatcher),
    (25, Species::Guppycruncher),
    (25, Species::Beetlemuncher),
    (10, Species::Breeder),
    (5, Species::Ultravore),
    (3, Species::BiFish),
    (3, Species::BallFish),
    (3, Species::SylvesterFish),
];

/// `Schedule(0)`'s cumulative feature weights.
const EFFECT_WEIGHTS: [(u32, i32); 8] = [
    (48, 5),
    (20, 1),
    (10, 3),
    (5, 2),
    (5, 0),
    (5, 6),
    (5, 4),
    (2, 7),
];

/// `store.rng.Next()`.
fn next(r: &mut MtRand) -> u32 {
    r.next_u31()
}

/// `Variant(fish, allowRare)` (`0x00519890`): 2 draws (the store always
/// allows rare).
fn variant(r: &mut MtRand, f: &mut FishOffer) {
    f.rare = next(r).is_multiple_of(30);
    f.seed = (next(r) % 1000) as i32;
    f.variant = true;
}

/// `MakeFish(mode, excl, cap)` (`0x0051b260`).
fn make_fish(r: &mut MtRand, mode: i32, excl: Option<Species>, cap: i32) -> FishOffer {
    if mode != 0 && next(r) % 100 <= 75 {
        let s = if next(r) & 1 == 0 {
            Species::Guppy
        } else {
            Species::Carnivore
        };
        let mut f = FishOffer::plain(s);
        if next(r) % 100 <= 75 {
            variant(r, &mut f);
        }
        return f;
    }
    for _ in 0..100 {
        let roll = next(r) % 100;
        let mut acc = 0;
        let mut idx = 0;
        while idx < 8 {
            acc += WEIGHTS[idx].0;
            if roll < acc {
                break;
            }
            idx += 1;
        }
        if idx == 8 {
            idx = 0;
        }
        let s = WEIGHTS[idx].1;
        if Some(s) == excl || !eligible(cap, s) {
            continue;
        }
        let mut f = FishOffer::plain(s);
        if s == Species::BiFish {
            f.draw_form = (next(r) & 1) as i32;
        }
        return f;
    }
    make_fish(r, mode, None, 9)
}

/// `MakeSpecial(id)` (`0x0052b800`) for ids 0..=4. The preset name is the
/// install's (`text::SPECIAL_NAMES`), filled in by the screen.
pub fn special_fish(r: &mut MtRand, id: i32) -> FishOffer {
    let s = match id {
        0 => Species::Guppy,
        1 | 3 => Species::Carnivore,
        2 => Species::Beetlemuncher,
        _ => Species::Ultravore,
    };
    let mut f = FishOffer::plain(s);
    f.sid = id;
    match id {
        0 => {
            f.f104 = true;
            f.f0 = 1006;
            f.variant = true;
            f.colors = vec![0x2288FF, 0xFFFFFF];
        }
        1 => {
            f.f110 = true;
            f.variant = true;
            f.colors = vec![0x000000, 0x8DF5BE, 0x009FFA];
        }
        2 => f.f0 = 6,
        3 => {
            // `vfunc+0x168(N()%1000, rare = 1)`: a rare variant.
            f.f0 = 3;
            f.variant = true;
            f.rare = true;
            f.seed = (next(r) % 1000) as i32;
        }
        _ => {
            f.f104 = true;
            f.f110 = true;
        }
    }
    f
}

/// `Schedule(forced)` (`0x00519a00`).
fn effect_type(r: &mut MtRand, day: i64, forced: bool) -> i32 {
    if forced {
        return schedule(day);
    }
    let roll = next(r) % 100;
    let mut acc = 0;
    for (w, e) in EFFECT_WEIGHTS {
        acc += w;
        if roll < acc {
            return e;
        }
    }
    5
}

/// The food-345 helper (`0x005199a0`).
fn loc_345(r: &mut MtRand, f: &mut FishOffer) {
    f.f0 = [3, 4, 5][(next(r) % 3) as usize];
}

/// `Food1000` (`0x005198f0`): Ultra re-rolls on 1005; Oscar, Grubber and
/// BiFish re-roll on 1000; Sylvester ends on 1000.
fn loc_1000(r: &mut MtRand, f: &mut FishOffer) {
    use Species::*;
    let s = f.species;
    loop {
        loop {
            f.f0 = [1000, 1005, 1006][(next(r) % 3) as usize];
            if s != Ultravore {
                break;
            }
            if f.f0 != 1005 {
                return;
            }
        }
        if !matches!(s, Carnivore | Guppycruncher | BiFish) {
            break;
        }
        if f.f0 != 1000 {
            return;
        }
    }
    if s == SylvesterFish {
        f.f0 = 1000;
    }
}

/// `Combo` (`0x00519be0`), with its own 100-try validity loop.
fn combo(r: &mut MtRand, f: &mut FishOffer) {
    for _ in 0..100 {
        match next(r) % 7 {
            0 => (f.fc, f.f104) = (true, true),
            1 => (f.fc, f.f110) = (true, true),
            2 => (f.f104, f.f110) = (true, true),
            3 => (f.ff5, f.ff6) = (true, true),
            4 => (f.f104, f.ff6) = (true, true),
            5 => (f.fc, f.f104, f.f110) = (true, true, true),
            _ => {
                match next(r) % 5 {
                    0 => f.fc = true,
                    1 => f.f104 = true,
                    2 => f.ff6 = true,
                    3 => f.f110 = true,
                    _ => f.ff5 = true,
                }
                if next(r) & 1 == 0 {
                    loc_1000(r, f);
                } else {
                    loc_345(r, f);
                }
            }
        }
        if f.valid() {
            return;
        }
        f.reset_features();
    }
}

/// `AddFeatures(fish, forced)` (`0x00519d30`): from the 51st try on the
/// schedule is drawn, not forced.
fn add_features(r: &mut MtRand, f: &mut FishOffer, day: i64, mut forced: bool) {
    for t in 0..100 {
        if t >= 50 {
            forced = false;
        }
        match effect_type(r, day, forced) {
            0 => f.fc = true,
            1 => f.f104 = true,
            2 => f.ff6 = true,
            3 => f.f110 = true,
            4 => f.ff5 = true,
            5 => loc_345(r, f),
            6 => loc_1000(r, f),
            _ => combo(r, f),
        }
        if f.valid() {
            return;
        }
        f.reset_features();
    }
}

/// The store stream's seed for a stock day (`Generate`):
/// `(u32)(low32(day) + store seed)`, no mask.
pub fn stock_seed(day: i64, store_seed: u32) -> u32 {
    (day as u32).wrapping_add(store_seed)
}

/// `Generate(0)` (`0x0052fea0`): the slot generators in order (slots 0/1,
/// 3/4, 5/6, then 2 and 7). `tank_specials` are the special ids of the
/// fish now in the tank (`Special()`'s exclusions; a sold special comes
/// back).
pub fn build(
    day: i64,
    store_seed: u32,
    upgrades: &Upgrades,
    owned_backdrops: &[i32],
    tank_specials: &[i32],
) -> Stock {
    let seed = stock_seed(day, store_seed);
    let r = &mut MtRand::new(seed);
    // 1. Slots 0 and 1: a plain guppy and Oscar.
    let left = [
        Offer::fish(FishOffer::plain(Species::Guppy)),
        Offer::fish(FishOffer::plain(Species::Carnivore)),
    ];
    // 2. Slots 3 and 4: variants.
    let mut g = FishOffer::plain(Species::Guppy);
    let mut o = FishOffer::plain(Species::Carnivore);
    variant(r, &mut g);
    variant(r, &mut o);
    // 3. Slots 5 and 6.
    let first = make_fish(r, 0, None, 9);
    let sel = schedule(day);
    let mut second = None;
    if sel == 8 {
        // `Special()` (`0x0052fb80`): ids 0..=5 less {2, 5} and the tank's.
        let cand: Vec<i32> = [0, 1, 3, 4]
            .into_iter()
            .filter(|id| !tank_specials.contains(id))
            .collect();
        if !cand.is_empty() {
            let k = (next(r) % cand.len() as u32) as usize;
            second = Some(special_fish(r, cand[k]));
        }
    }
    let second = second.unwrap_or_else(|| {
        let mut s = make_fish(r, 1, Some(first.species), sel);
        add_features(r, &mut s, day, true);
        s
    });
    // 4. Slot 2 (featured) and slot 7 (backdrop).
    let featured = [
        Upgrade::Bubbulator,
        Upgrade::AlienAttractor,
        Upgrade::FoodUpgrade,
    ]
    .into_iter()
    .find(|u| !upgrades.owns(*u))
    .map(|u| Offer {
        kind: OfferKind::Upgrade(u),
        price: u.price(),
    })
    .unwrap_or_else(|| {
        if !tank_specials.contains(&2) {
            Offer::fish(special_fish(r, 2))
        } else {
            let mut pf = make_fish(r, 0, None, 9);
            if next(r) & 1 == 0 {
                add_features(r, &mut pf, day, false);
            }
            Offer::fish(pf)
        }
    });
    let mut cands = Vec::new();
    for id in 0..6 {
        // The rare backdrop's draw happens only while it's unowned.
        if !owned_backdrops.contains(&id) && (id != 5 || next(r).is_multiple_of(5)) {
            cands.push(id);
        }
    }
    let backdrop = if cands.is_empty() {
        let mut sf = make_fish(r, 1, None, 9);
        if next(r) & 1 == 0 {
            add_features(r, &mut sf, day, false);
        }
        Offer::fish(sf)
    } else {
        // Picked by the day (signed 64-bit remainder), not by a draw.
        let n = cands.len() as i64;
        let k = day % n;
        Offer {
            kind: OfferKind::Backdrop(cands[(if k < 0 { k + n } else { k }) as usize]),
            price: BACKDROP_PRICE,
        }
    };
    let slots = vec![
        left[0].clone(),
        left[1].clone(),
        featured,
        Offer::fish(g),
        Offer::fish(o),
        Offer::fish(first),
        Offer::fish(second),
        backdrop,
    ];
    // Count the draws by replaying a fresh generator up to this one.
    let mut f = MtRand::new(seed);
    let mut draws = 0;
    while f != *r {
        next(&mut f);
        draws += 1;
    }
    Stock { slots, draws }
}

/// How long the thank-you shows (`Buy`: `thanks = 108`), at most: a hover
/// cancels it and mouse moves cut it by [`THANKS_MOVE_CUT`].
pub const THANKS_TICKS: i32 = 108;
pub const THANKS_MOVE_CUT: i32 = 3;
/// The speech shows once the hover is more than this many ticks old.
pub const HOVER_TICKS: i32 = 15;
/// Longest name the naming dialog takes, in pixels of
/// `FONT_JUNGLEFEVER15OUTLINE` (the app measures; `+0xf4`).
pub const NAME_MAX_PX: i32 = 170;

/// What Meryl says: a string of the install, or a `%s` format of it with
/// a fish's name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreText {
    At(u32),
    Format(u32, String),
}

/// `Line(button)` (`0x0051b9e0`) and `FishLine` (`0x0051b790`).
pub fn speech(offer: &Offer, sold: bool) -> StoreText {
    use text::*;
    if sold {
        return StoreText::At(SOLD_OUT);
    }
    let f = match &offer.kind {
        OfferKind::Backdrop(_) => return StoreText::At(BACKDROP),
        OfferKind::Upgrade(Upgrade::Bubbulator) => return StoreText::At(BUBBULATOR),
        OfferKind::Upgrade(Upgrade::AlienAttractor) => return StoreText::At(ALIEN_ATTRACTOR),
        OfferKind::Upgrade(Upgrade::FoodUpgrade) => return StoreText::At(FOOD_UPGRADE),
        OfferKind::Fish(f) => f,
    };
    if !f.name.is_empty() {
        if f.sid == 2 {
            return StoreText::At(SPECIAL_2);
        }
        let fmt = if f.name.ends_with('.') {
            NAMED_DOT
        } else {
            NAMED
        };
        return StoreText::Format(fmt, f.name.clone());
    }
    let cat = f.category();
    if cat < 9 {
        return StoreText::At(BY_CATEGORY[cat as usize]);
    }
    StoreText::At(match f.species {
        Species::Guppy if !f.variant => GUPPY,
        Species::Guppy if f.rare => RARE,
        Species::Guppy => GUPPY_VARIANT,
        Species::Carnivore if f.variant && f.rare => RARE,
        Species::Carnivore => OSCAR,
        Species::Ultravore => ULTRA,
        Species::Starcatcher => PENTA,
        Species::Guppycruncher => GRUBBER,
        Species::Breeder => BREEDER,
        Species::SylvesterFish => SYLVESTER,
        Species::BallFish => BALLFISH,
        Species::BiFish => BIFISH,
        Species::Beetlemuncher => OTHER_FISH,
    })
}

/// Dialog 0xe "not enough shells": the body format and its noun.
pub fn not_enough(o: &Offer) -> (u32, u32) {
    use text::*;
    let noun = match o.kind {
        OfferKind::Fish(_) => NOUN_FISH,
        OfferKind::Backdrop(_) => NOUN_BACKDROP,
        OfferKind::Upgrade(Upgrade::Bubbulator) => NOUN_BUBBULATOR,
        OfferKind::Upgrade(Upgrade::AlienAttractor) => NOUN_ALIEN_ATTRACTOR,
        OfferKind::Upgrade(Upgrade::FoodUpgrade) => NOUN_FOOD_UPGRADE,
    };
    (NOT_ENOUGH, noun)
}

/// The confirm dialog's body for kinds 2–5 (a fish opens the naming
/// dialog instead).
pub fn confirm(o: &Offer) -> Option<u32> {
    use text::*;
    match o.kind {
        OfferKind::Backdrop(_) => Some(CONFIRM_BACKDROP),
        OfferKind::Upgrade(Upgrade::Bubbulator) => Some(CONFIRM_BUBBULATOR),
        OfferKind::Upgrade(Upgrade::AlienAttractor) => Some(CONFIRM_ALIEN_ATTRACTOR),
        OfferKind::Upgrade(Upgrade::FoodUpgrade) => Some(CONFIRM_FOOD_UPGRADE),
        OfferKind::Fish(_) => None,
    }
}

/// The tank-full dialog's body.
pub fn tank_full(bubbulator_owned: bool) -> u32 {
    if bubbulator_owned {
        text::TANK_FULL_BUBBULATOR
    } else {
        text::TANK_FULL
    }
}

/// The naming easter eggs (`0x0054cc70`), compared without case.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameEgg {
    None,
    /// The 12-character name (`0x5a8c2c`): the fish becomes musical.
    Musical,
    /// The 5-character name (`0x59dbc0`): a plain guppy becomes special 5.
    Special5,
}

/// FNV-1a 64 of the lowercased names, so the names stay out of the repo.
const EGG_MUSICAL: u64 = 0x5687_5333_91b9_4893;
const EGG_SPECIAL5: u64 = 0xc979_890d_962e_0856;

fn fnv1a(bytes: impl Iterator<Item = u8>) -> u64 {
    bytes.fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Which egg a (trimmed) name is.
pub fn name_egg(name: &str) -> NameEgg {
    let h = fnv1a(name.bytes().map(|b| b.to_ascii_lowercase()));
    match h {
        EGG_MUSICAL if name.len() == 12 => NameEgg::Musical,
        EGG_SPECIAL5 if name.len() == 5 => NameEgg::Special5,
        _ => NameEgg::None,
    }
}

/// Apply the naming eggs to a bought fish's offer: `tank_has_5` = a
/// special 5 already lives in the tank.
pub fn apply_name_egg(f: &mut FishOffer, name: &str, tank_has_5: bool) {
    apply_egg(f, name_egg(name), tank_has_5);
}

/// The eggs' effects (`0x0054cc70`).
pub fn apply_egg(f: &mut FishOffer, egg: NameEgg, tank_has_5: bool) {
    match egg {
        NameEgg::Musical => f.f110 = true,
        NameEgg::Special5
            if f.species == Species::Guppy && !f.variant && f.sid < 0 && !tank_has_5 =>
        {
            f.sid = 5;
            f.variant = true;
            f.colors = vec![0xFFFFFF, 0xFF0000, 0xFFFFFF];
            f.f110 = true;
        }
        _ => {}
    }
}

/// Meryl's blink (`IMAGE_MERYLBLINK`, anim "once": frames 0,1,2,1,0 with
/// delays 3,2,3,1,1, then none): the cel for anim time `t`, if any.
pub fn blink_cel(t: i32) -> Option<i32> {
    match t {
        0..=2 => Some(0),
        3..=4 => Some(1),
        5..=7 => Some(2),
        8 => Some(1),
        9 => Some(0),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedule_table() {
        let got: Vec<i32> = (0..20).map(schedule).collect();
        assert_eq!(
            got,
            [7, 3, 5, 1, 5, 3, 5, 2, 5, 0, 8, 3, 5, 1, 5, 3, 5, 6, 5, 4]
        );
        assert_eq!(schedule(120), schedule(20));
    }

    #[test]
    fn seed_is_day_plus_store_seed_unmasked() {
        assert_eq!(stock_seed(20_406, 1_234_567), 1_254_973);
        // No 31-bit mask: the sum wraps at 32 bits.
        assert_eq!(stock_seed(10, 0x7FFF_FFFF), 0x8000_0009);
        assert_eq!(stock_seed(-1, 5), 4);
        let up = Upgrades::default();
        let a = build(10, 0x7FFF_FFFF, &up, &[0], &[]);
        let mut r = MtRand::new(0x8000_0009);
        let mut g = FishOffer::plain(Species::Guppy);
        variant(&mut r, &mut g);
        assert_eq!(a.slots[3].kind, OfferKind::Fish(g));
    }

    #[test]
    fn stock_is_fixed_for_a_seed_and_day() {
        let up = Upgrades::default();
        let a = build(20_406, 1_234_567, &up, &[0], &[]);
        let b = build(20_406, 1_234_567, &up, &[0], &[]);
        assert_eq!(a, b);
        assert_eq!(a.slots.len(), SLOTS);
        assert_eq!(a.slots[0], Offer::fish(FishOffer::plain(Species::Guppy)));
        assert_eq!(a.slots[0].price, 25);
        assert_eq!(a.slots[1].price, 100);
        assert_eq!(a.slots[2].kind, OfferKind::Upgrade(Upgrade::Bubbulator));
        for (i, s) in [(3, Species::Guppy), (4, Species::Carnivore)] {
            let OfferKind::Fish(f) = &a.slots[i].kind else {
                panic!()
            };
            assert!(f.variant && f.species == s);
        }
        assert!(matches!(a.slots[7].kind, OfferKind::Backdrop(1..=5)));
        let days: std::collections::HashSet<Stock> = (20_400..20_420)
            .map(|d| build(d, 1_234_567, &up, &[0], &[]))
            .collect();
        assert!(days.len() > 15);
        assert_ne!(build(20_406, 7, &up, &[0], &[]), a);
    }

    #[test]
    fn stock_follows_ownership() {
        let all = Upgrades {
            bubbulator: true,
            alien_attractor: true,
            food_upgrade: true,
        };
        let s = build(55, 99, &all, &[0, 1, 2, 3, 4, 5], &[]);
        // Special 2 replaces the upgrades; no backdrop left → a fish.
        let OfferKind::Fish(c) = &s.slots[2].kind else {
            panic!()
        };
        assert_eq!((c.sid, c.f0, s.slots[2].price), (2, 6, 50_000));
        assert!(matches!(s.slots[7].kind, OfferKind::Fish(_)));
        let s = build(55, 99, &all, &[0, 1, 2, 3, 4, 5], &[2]);
        let OfferKind::Fish(f) = &s.slots[2].kind else {
            panic!()
        };
        assert_ne!(f.sid, 2);
        // A schedule-8 day (i % 100 == 10) offers a special.
        let s = build(10, 3, &Upgrades::default(), &[0], &[]);
        let OfferKind::Fish(f) = &s.slots[6].kind else {
            panic!()
        };
        assert!([0, 1, 3, 4].contains(&f.sid), "{f:?}");
        assert_eq!(s.slots[6].price, 50_000);
        for day in 0..300 {
            for o in build(day, 4242, &Upgrades::default(), &[0], &[]).slots {
                if let OfferKind::Fish(f) = &o.kind {
                    assert!(f.valid(), "day {day}: {f:?}");
                    assert_eq!(o.price, f.price());
                    assert!(o.price >= 10);
                    assert!(f.species == Species::BiFish || f.draw_form == 0);
                }
            }
        }
    }

    #[test]
    fn special_3_is_a_rare_variant() {
        let f = special_fish(&mut MtRand::new(1), 3);
        assert!(f.variant && f.rare && f.f0 == 3 && f.species == Species::Carnivore);
        assert!(f.name.is_empty(), "the preset name comes from the install");
    }

    #[test]
    fn bifish_keeps_its_draw_form() {
        // Some stock somewhere has a BiFish of each form.
        let mut forms = [false; 2];
        for day in 0..3000 {
            for o in build(day, 77, &Upgrades::default(), &[0], &[]).slots {
                if let OfferKind::Fish(f) = &o.kind
                    && f.species == Species::BiFish
                {
                    forms[f.draw_form as usize] = true;
                }
            }
        }
        assert_eq!(forms, [true, true]);
    }

    #[test]
    fn speech_lines_by_address() {
        let g = Offer::fish(FishOffer::plain(Species::Guppy));
        assert_eq!(speech(&g, true), StoreText::At(text::SOLD_OUT));
        assert_eq!(speech(&g, false), StoreText::At(text::GUPPY));
        let mut s = special_fish(&mut MtRand::new(1), 3);
        s.name = "Ab C.".into();
        assert_eq!(
            speech(&Offer::fish(s.clone()), false),
            StoreText::Format(text::NAMED_DOT, "Ab C.".into())
        );
        s.name = "Abc".into();
        assert_eq!(
            speech(&Offer::fish(s), false),
            StoreText::Format(text::NAMED, "Abc".into())
        );
        let mut c = special_fish(&mut MtRand::new(1), 2);
        assert_eq!(
            speech(&Offer::fish(c.clone()), false),
            StoreText::At(text::BY_CATEGORY[8])
        );
        c.name = "x".into();
        assert_eq!(speech(&Offer::fish(c), false), StoreText::At(text::SPECIAL_2));
        let up = Offer {
            kind: OfferKind::Upgrade(Upgrade::FoodUpgrade),
            price: 1,
        };
        assert_eq!(speech(&up, false), StoreText::At(text::FOOD_UPGRADE));
        assert_eq!(not_enough(&up), (text::NOT_ENOUGH, text::NOUN_FOOD_UPGRADE));
        assert_eq!(confirm(&up), Some(text::CONFIRM_FOOD_UPGRADE));
        assert_eq!(confirm(&g), None);
    }

    #[test]
    fn name_eggs() {
        assert_eq!(name_egg("Bob"), NameEgg::None);
        assert_eq!(name_egg(""), NameEgg::None);
        // Only hashes are committed; the case-insensitive match is checked
        // against the hash of the lowercased name.
        assert_eq!(
            fnv1a("ABC".bytes().map(|b| b.to_ascii_lowercase())),
            fnv1a("abc".bytes())
        );
        let mut f = FishOffer::plain(Species::Guppy);
        apply_name_egg(&mut f, "Bob", false);
        assert_eq!(f, FishOffer::plain(Species::Guppy));
        // The musical egg on any fish; special 5 only on a plain guppy
        // while the tank has none.
        let mut o = FishOffer::plain(Species::Carnivore);
        apply_egg(&mut o, NameEgg::Musical, false);
        assert!(o.f110 && o.sid == -1);
        apply_egg(&mut o, NameEgg::Special5, false);
        assert_eq!(o.sid, -1);
        apply_egg(&mut f, NameEgg::Special5, true);
        assert_eq!(f.sid, -1);
        apply_egg(&mut f, NameEgg::Special5, false);
        assert_eq!(
            (f.sid, f.variant, f.f110, f.colors.clone()),
            (5, true, true, vec![0xFFFFFF, 0xFF0000, 0xFFFFFF])
        );
        let mut v = FishOffer::plain(Species::Guppy);
        v.variant = true;
        apply_egg(&mut v, NameEgg::Special5, false);
        assert_eq!(v.sid, -1, "not on a variant");
    }

    #[test]
    fn blink_plays_once() {
        let cels: Vec<Option<i32>> = (0..12).map(blink_cel).collect();
        assert_eq!(
            cels,
            [
                Some(0),
                Some(0),
                Some(0),
                Some(1),
                Some(1),
                Some(2),
                Some(2),
                Some(2),
                Some(1),
                Some(0),
                None,
                None
            ]
        );
    }

    #[test]
    fn prices() {
        let mut g = FishOffer::plain(Species::Guppy);
        assert_eq!(g.price(), 25);
        g.variant = true;
        assert_eq!(g.price(), 500);
        g.rare = true;
        assert_eq!(g.price(), 2500);
        g.f104 = true;
        assert_eq!(g.price(), 25_000);
        g.f110 = true;
        assert_eq!(g.price(), 40_000);
        assert_eq!(FishOffer::plain(Species::Ultravore).price(), 10_000);
    }
}
