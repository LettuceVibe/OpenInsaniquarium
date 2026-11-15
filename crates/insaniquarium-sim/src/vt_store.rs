//! The Virtual Tank's daily store stock ("The Fish Emporium"): 8 slots
//! rebuilt from `(store seed + day)` every time the store opens, so the
//! stock is stable for a day and changes at local midnight.
//!
//! Spec: `docs/remaster-port/virtual-tank.md` §4 (`remaster`: a port of
//! `shell/virtual_store.gd` `build` and its helpers, draw for draw; the
//! RNG is `NativeRand` = [`MtRand`]'s 31-bit output). The original's own
//! generator and seed formula are not reversed (§8.12), so the stock
//! won't match the original's for the same profile and day.

use sexy_core::rand::MtRand;

use crate::virtual_tank::{BACKDROP_PRICE, Species, Upgrades};

/// Store slots: 0..=2 the left column (Guppy, Carnivore, primary), 3..=6
/// the top row, 7 the right plate (backdrop).
pub const SLOTS: usize = 8;

/// Upgrades, in the order the primary slot offers them (`VM UPGRADES`).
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

    pub fn name(self) -> &'static str {
        match self {
            Upgrade::Bubbulator => "Bubbulator",
            Upgrade::AlienAttractor => "Alien Attractor",
            Upgrade::FoodUpgrade => "Food Upgrade",
        }
    }
}

/// A fish for sale (`VS _new_fish` + `offer`).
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
    /// Named special id (0..4), −1 otherwise.
    pub sid: i32,
    /// The special's name, else empty.
    pub name: String,
    /// Explicit colours (0xRRGGBB) of a named special.
    pub colors: Vec<u32>,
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
        }
    }

    /// `VS category`: 9 none, 0..6 one feature, 7 several, 8 named.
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

    /// `VS price`.
    pub fn price(&self) -> i32 {
        match self.category() {
            0 | 3 | 6 => 30_000,
            1 | 2 | 4 | 5 => 25_000,
            7 => 40_000,
            8 => 50_000,
            _ => {
                let base = match self.species {
                    Species::Guppy if self.variant => 500 + if self.rare { 2000 } else { 0 },
                    Species::Guppy => 25,
                    Species::Carnivore if self.variant => 1000 + if self.rare { 4000 } else { 0 },
                    Species::Carnivore => 100,
                    Species::Ultravore => 10_000,
                    Species::Beetlemuncher => 3500,
                    Species::Starcatcher => 2500,
                    Species::Guppycruncher => 2500,
                    Species::Breeder => 5000,
                    Species::SylvesterFish => 15_000,
                    Species::BallFish => 20_000,
                    Species::BiFish => 10_000,
                };
                (base / 5 * 5).max(10)
            }
        }
    }

    fn reset_features(&mut self) {
        self.f0 = 0;
        self.fc = false;
        self.f104 = false;
        self.ff5 = false;
        self.f110 = false;
        self.ff6 = false;
    }

    /// `VS _valid`.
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

    /// `VM offer_name`.
    pub fn name(&self) -> String {
        match &self.kind {
            OfferKind::Upgrade(u) => u.name().to_string(),
            OfferKind::Backdrop(b) => format!(
                "Backdrop: {}",
                crate::virtual_tank::BACKDROP_NAMES[(*b).clamp(0, 5) as usize]
            ),
            OfferKind::Fish(f) if !f.name.is_empty() => f.name.clone(),
            OfferKind::Fish(f) => f.species.name().to_string(),
        }
    }
}

/// The day's stock (`VS build`'s left + top + backdrop, in slot order).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Stock {
    pub slots: Vec<Offer>,
    /// How many numbers the build drew from its generator (`VS
    /// last_draws`).
    pub draws: u32,
}

/// `VS schedule(i)`: the feature category of the day's second top slot.
pub fn schedule(i: i64) -> i32 {
    let i = i.rem_euclid(100);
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

/// `VS _eligible(cap, cls)`.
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

/// `VS WEIGHTS`.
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

/// `VS EFFECT_WEIGHTS`.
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

/// `NativeRand.next()`.
fn next(r: &mut MtRand) -> u32 {
    r.next_u31()
}

/// `VS _variant`: 2 draws.
fn variant(r: &mut MtRand, f: &mut FishOffer) {
    f.rare = next(r).is_multiple_of(30);
    f.seed = (next(r) % 1000) as i32;
    f.variant = true;
}

/// `VS make_fish(r, mode, excl, cap)`.
fn make_fish(r: &mut MtRand, mode: i32, excl: Option<Species>, cap: i32) -> FishOffer {
    if mode != 0 && next(r) % 100 < 76 {
        let s = if next(r) & 1 == 0 {
            Species::Guppy
        } else {
            Species::Carnivore
        };
        let mut f = FishOffer::plain(s);
        if next(r) % 100 < 76 {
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
        if s == Species::BiFish {
            next(r);
        }
        return FishOffer::plain(s);
    }
    make_fish(r, mode, None, 9)
}

/// `VS special_fish`: the five named specials.
pub fn special_fish(r: &mut MtRand, id: i32) -> FishOffer {
    let (name, s) = match id {
        0 => ("Rocky", Species::Guppy),
        1 => ("Ludwig", Species::Carnivore),
        2 => ("Cookie", Species::Beetlemuncher),
        3 => ("Johnny V.", Species::Carnivore),
        _ => ("Kilgore", Species::Ultravore),
    };
    let mut f = FishOffer::plain(s);
    f.sid = id;
    f.name = name.to_string();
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
            f.f0 = 3;
            f.variant = true;
            f.seed = (next(r) % 1000) as i32;
        }
        _ => {
            f.f104 = true;
            f.f110 = true;
        }
    }
    f
}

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

fn loc_345(r: &mut MtRand, f: &mut FishOffer) {
    f.f0 = [3, 4, 5][(next(r) % 3) as usize];
}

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

/// `VS add_features`.
fn add_features(r: &mut MtRand, f: &mut FishOffer, day: i64, mut forced: bool) {
    let mut it = 0;
    while it < 100 {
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
        if it > 49 {
            forced = false;
        }
        it += 1;
    }
}

/// `VS build(day, seed, upgrades, owned_backdrops, owned_special)`.
pub fn build(
    day: i64,
    store_seed: u32,
    upgrades: &Upgrades,
    owned_backdrops: &[i32],
    owned_special: &[i32],
) -> Stock {
    let seed = ((i64::from(store_seed) + day) & 0x7FFF_FFFF) as u32;
    let r = &mut MtRand::new(seed);
    let mut left = vec![
        Offer::fish(FishOffer::plain(Species::Guppy)),
        Offer::fish(FishOffer::plain(Species::Carnivore)),
    ];
    let mut g = FishOffer::plain(Species::Guppy);
    let mut o = FishOffer::plain(Species::Carnivore);
    variant(r, &mut g);
    variant(r, &mut o);
    let mut top = vec![Offer::fish(g), Offer::fish(o)];
    let first = make_fish(r, 0, None, 9);
    let sel = schedule(day);
    let cand: Vec<i32> = [0, 1, 3, 4]
        .into_iter()
        .filter(|id| !owned_special.contains(id))
        .collect();
    let second = if sel == 8 && !cand.is_empty() {
        let k = (next(r) % cand.len() as u32) as usize;
        special_fish(r, cand[k])
    } else {
        let mut s = make_fish(r, 1, Some(first.species), sel);
        add_features(r, &mut s, day, true);
        s
    };
    top.push(Offer::fish(first));
    top.push(Offer::fish(second));
    let primary = [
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
        if !owned_special.contains(&2) {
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
    let secondary = if cands.is_empty() {
        let mut sf = make_fish(r, 1, None, 9);
        if next(r) & 1 == 0 {
            add_features(r, &mut sf, day, false);
        }
        Offer::fish(sf)
    } else {
        Offer {
            kind: OfferKind::Backdrop(cands[day.rem_euclid(cands.len() as i64) as usize]),
            price: BACKDROP_PRICE,
        }
    };
    left.push(primary);
    let mut slots = left;
    slots.extend(top);
    slots.push(secondary);
    // Count the draws by replaying a fresh generator up to this one.
    let mut f = MtRand::new(seed);
    let mut draws = 0;
    while f != *r {
        next(&mut f);
        draws += 1;
    }
    Stock { slots, draws }
}

/// "Thanks for shopping at the Fish Emporium!" and how long it shows.
pub const THANKS: &str = "Thanks for shopping at\nthe Fish Emporium!";
pub const THANKS_TICKS: i32 = 108;
/// Ticks of hovering a slot before the shopkeeper speaks.
pub const HOVER_TICKS: i32 = 15;

/// `ST BY_CATEGORY`.
const BY_CATEGORY: [&str; 9] = [
    "You've never seen\na fish like this!",
    "This fish is a\nvoracious eater.",
    "This fish goes\nfrom 0 to 60\nin 1.3 seconds!",
    "This fish is\na musical genius!",
    "This fish is\n\"forwardly challenged\"\nbut it's great otherwise!",
    "This fish has\ndeveloped a taste\nfor exotic food!",
    "This fish has a\nvery special diet.",
    "This fish is extremely \nrare.  We hardly ever\nget them in stock.",
    "This fish is extremely \nrare.  We hardly ever\nget them in stock.",
];

/// The shopkeeper's line for a slot (`ST item`/`fish`, spec §4.7).
pub fn speech(offer: &Offer, sold: bool) -> String {
    if sold {
        return "Sorry, this is sold out.\nCheck back tomorrow!".into();
    }
    let f = match &offer.kind {
        OfferKind::Backdrop(_) => {
            return "Keep your fish happy\nwith this beautiful\nnew backdrop!".into();
        }
        OfferKind::Upgrade(Upgrade::Bubbulator) => {
            return "Want to keep more fish\nin your tank?  Buy\nThe Bubbulator!".into();
        }
        OfferKind::Upgrade(Upgrade::AlienAttractor) => {
            return "Need more excitement\nin your tank?  Buy\nthe alien attractor!\nTrust me.  It's safe!"
                .into();
        }
        OfferKind::Upgrade(Upgrade::FoodUpgrade) => {
            return "Your fish will\ngrow faster with\nthis food upgrade!".into();
        }
        OfferKind::Fish(f) => f,
    };
    if !f.name.is_empty() {
        if f.sid == 2 {
            return "This is Cookie.\nCookie will feed\nyour more exotic fish.".into();
        }
        return if f.name.ends_with('.') {
            format!("This is {}", f.name)
        } else {
            format!("This is {}.", f.name)
        };
    }
    let cat = f.category();
    if cat < 9 {
        return BY_CATEGORY[cat as usize].into();
    }
    match f.species {
        Species::Guppy if !f.variant => {
            "These adorable little\nfish are a mainstay\nof any aquarium!"
        }
        Species::Guppy if f.rare => "This one's pretty\ncool, isn't it?",
        Species::Guppy => {
            "Choose from a dazzling\narray of colors.  C'mon!\nyou know you want one!"
        }
        Species::Carnivore if f.variant && f.rare => "This one's pretty\ncool, isn't it?",
        Species::Carnivore => "Specially trained not\nto eat store-bought\nguppies.  I promise!",
        Species::Ultravore => "Many regard this\nto be the\nSUV of fish!",
        Species::Starcatcher => "Isn't this little guy\njust the cutest?\nAnswer: Yes.",
        Species::Guppycruncher => "It won't eat\nyour guppies, but\nwatch your fingers!",
        Species::Breeder => {
            "Take care of this fish,\nand she'll give you a\nbaby fish at\nno extra charge!"
        }
        Species::SylvesterFish => "Don't worry.  This\n\"fish\" has been\ndomesticated.",
        Species::BallFish => "Some people think\nthis fish looks\nlike a ball.",
        Species::BiFish => "This \"fish\" may look\ndead, but he is actually\nquite lively!",
        _ => "All of our fish come\nwith a free plastic bag!\nTake one home today!",
    }
    .into()
}

/// `ST what`.
fn what(o: &Offer) -> &'static str {
    match o.kind {
        OfferKind::Fish(_) => "this fish",
        OfferKind::Backdrop(_) => "this backdrop",
        OfferKind::Upgrade(Upgrade::Bubbulator) => "the Bubbulator",
        OfferKind::Upgrade(Upgrade::AlienAttractor) => "the Alien Attractor",
        OfferKind::Upgrade(Upgrade::FoodUpgrade) => "this upgrade",
    }
}

/// "Not Enough Shells" (`ST not_enough`).
pub fn not_enough(o: &Offer) -> String {
    format!(
        "Sorry, but you need more Shells to purchase {}.\n\nKeep playing to earn more!",
        what(o)
    )
}

/// The "Name Your Fish" dialog's prompt line (`VV _name_new_fish`).
pub const NAME_PROMPT: &str = "Please choose a name for your fish.";

/// "Confirm Purchase" (`ST confirm`). Fish have no question: buying one
/// opens "Name Your Fish" instead (remaster: C47, T2704).
pub fn confirm(o: &Offer) -> String {
    match &o.kind {
        OfferKind::Backdrop(_) => "Would you like to\nbuy this backdrop?".into(),
        OfferKind::Upgrade(Upgrade::Bubbulator) => "Would you like to\nbuy The Bubbulator?".into(),
        OfferKind::Upgrade(Upgrade::AlienAttractor) => {
            "Would you like to\nbuy the Alien Attractor?".into()
        }
        OfferKind::Upgrade(Upgrade::FoodUpgrade) => {
            "Would you like to\nupgrade your fish food?".into()
        }
        OfferKind::Fish(_) => String::new(),
    }
}

/// "Fishtank is Full" (`ST tank_full`).
pub fn tank_full(bubbulator_owned: bool) -> &'static str {
    if bubbulator_owned {
        "You'll need to free up some room in your tank before you can buy another fish."
    } else {
        "You'll need to free up some room in your tank before you can buy another fish.  You can either buy a bubbulator or sell a fish back to us."
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedule_matches_the_remaster() {
        let got: Vec<i32> = (0..20).map(schedule).collect();
        assert_eq!(
            got,
            [7, 3, 5, 1, 5, 3, 5, 2, 5, 0, 8, 3, 5, 1, 5, 3, 5, 6, 5, 4]
        );
        assert_eq!(schedule(120), schedule(20));
    }

    #[test]
    fn stock_is_fixed_for_a_seed_and_day() {
        let up = Upgrades::default();
        let a = build(20_406, 1_234_567, &up, &[0], &[]);
        let b = build(20_406, 1_234_567, &up, &[0], &[]);
        assert_eq!(a, b);
        assert_eq!(a.slots.len(), SLOTS);
        // Fixed slots: plain Guppy 25 and Carnivore 100, the first missing
        // upgrade, colour variants on top, a backdrop on the right.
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
        // Another day (or seed) differs somewhere.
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
        // Cookie replaces the upgrades; no backdrop left → a fish.
        let OfferKind::Fish(c) = &s.slots[2].kind else {
            panic!()
        };
        assert_eq!(
            (c.sid, c.name.as_str(), s.slots[2].price),
            (2, "Cookie", 50_000)
        );
        assert!(matches!(s.slots[7].kind, OfferKind::Fish(_)));
        let s = build(55, 99, &all, &[0, 1, 2, 3, 4, 5], &[2]);
        let OfferKind::Fish(f) = &s.slots[2].kind else {
            panic!()
        };
        assert_ne!(f.sid, 2);
        // A schedule-8 day (i % 100 == 10) offers a named special.
        let s = build(10, 3, &Upgrades::default(), &[0], &[]);
        let OfferKind::Fish(f) = &s.slots[6].kind else {
            panic!()
        };
        assert!([0, 1, 3, 4].contains(&f.sid), "{f:?}");
        assert_eq!(s.slots[6].price, 50_000);
        // Every generated offer is valid and priced from the table.
        for day in 0..300 {
            for o in build(day, 4242, &Upgrades::default(), &[0], &[]).slots {
                if let OfferKind::Fish(f) = &o.kind {
                    assert!(f.valid(), "day {day}: {f:?}");
                    assert_eq!(o.price, f.price());
                    assert!(o.price >= 10);
                }
            }
        }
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
