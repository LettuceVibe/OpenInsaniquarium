//! Remaster module t_60a_tankcore: the remaster's legacy TankCore prototype sim, compared
//! with our Board where both model the same game rule.
//!
//! Mapping notes:
//! - TankCore levels "t-l" are our `Board::start_level(.., t, l, ..)`.
//! - TankCore wave selectors 1..12 are our wave kinds (`Board::wave_kind`), 0 = no waves.
//! - TankCore laser level L does `3 * (L + 1)` damage; ours does `3 * Board::laser` and starts
//!   at 2, so TankCore L = our `laser - 1`. Food tier = our `food_level + 1`.
//! - TankCore's "guppy" shop item is the slot-0 fish: the Guppy, or the Breeder on tank 4.
//! - TankCore coins are placed by their centre; ours by the 72x72 widget's top-left.
//! - Times: our tick is 28 ms (docs/re/framework/timing.md); TankCore tests step 1/60 s.

use crate::reg::{Reg, Skip};
use insaniquarium_sim::alien::Alien;
use insaniquarium_sim::bilaterus::{BilOut, Bilaterus};
use insaniquarium_sim::board::{Board, ClickResult, Dialog, Input};
use insaniquarium_sim::coin::Coin;
use insaniquarium_sim::profile::Profile;
use insaniquarium_sim::shop::Slot;
use insaniquarium_sim::sound::Sound;
use serde_json::{Map, Value, json};
use sexy_core::rand::MtRand;

/// One logic tick in seconds (docs/re/framework/timing.md: 28 ms).
const TICK_S: f64 = 0.028;

const LEVELS: [(i32, i32); 20] = [
    (1, 1),
    (1, 2),
    (1, 3),
    (1, 4),
    (1, 5),
    (2, 1),
    (2, 2),
    (2, 3),
    (2, 4),
    (2, 5),
    (3, 1),
    (3, 2),
    (3, 3),
    (3, 4),
    (3, 5),
    (4, 1),
    (4, 2),
    (4, 3),
    (4, 4),
    (4, 5),
];

/// Levels whose opening wave kind is drawn from the RNG (`start_level`).
fn random_opening(t: i32, l: i32) -> bool {
    matches!((t, l), (2, 5) | (3, 2) | (3, 5))
}

/// Levels whose next wave kind is re-rolled from the RNG after each wave.
fn random_reroll(t: i32, l: i32) -> bool {
    matches!(
        (t, l),
        (1, 5) | (2, 5) | (3, 2) | (3, 5) | (4, 3) | (4, 4) | (4, 5)
    )
}

fn board(tank: i32, level: i32, seed: u32) -> Board {
    let mut b = Board::start_level_with(crate::reg::RULES, 
        MtRand::new(seed),
        MtRand::new(seed ^ 0x5eed),
        tank,
        level,
        &[],
    );
    b.rules = crate::reg::RULES;
    b
}

/// Make every slot this level sells clickable (TankCore has no reveal step).
fn reveal_all(b: &mut Board) {
    for s in Slot::ALL {
        b.shop.reveal(s, false);
    }
}

fn used(b: &Board, s: Slot) -> bool {
    b.shop.position[s as usize].is_some()
}

fn price(b: &Board, s: Slot) -> i32 {
    b.shop.price[s as usize]
}

/// The slot-0 fish: Guppy, or the Breeder on tank 4.
fn fish_slot(b: &Board) -> Option<Slot> {
    [Slot::Guppy, Slot::Breeder]
        .into_iter()
        .find(|&s| used(b, s))
}

fn fish_count(b: &Board) -> usize {
    b.guppies.len() + b.breeders.len()
}

fn alien_name(kind: i32) -> &'static str {
    match kind {
        1 => "sylvester",
        2 => "sylvester_strong",
        3 => "balrog",
        4 => "gus",
        5 => "destructor",
        6 => "ulysses",
        7 => "psychosquid",
        8 => "bilaterus",
        _ => "?",
    }
}

fn alien_kind(name: &str) -> i32 {
    (1..=8).find(|&k| alien_name(k) == name).unwrap_or(0)
}

const COIN_KINDS: [&str; 7] = ["silver", "gold", "star", "diamond", "pearl", "bag", "chest"];

/// TankCore coin name -> our coin kind (`coin::kind`; bag = the $500 coin 6, chest = 7).
fn coin_kind(name: &str) -> i32 {
    match name {
        "silver" => 1,
        "gold" => 2,
        "star" => 3,
        "diamond" => 4,
        "pearl" => 15,
        "bag" => 6,
        _ => 7,
    }
}

fn coin_name(kind: i32) -> &'static str {
    COIN_KINDS
        .into_iter()
        .find(|n| coin_kind(n) == kind)
        .unwrap_or("?")
}

/// Our pet ids (profile.rs: `tank * 5 + level - 6`) -> remaster pet names.
fn pet_name(id: i32) -> Value {
    const NAMES: [&str; 20] = [
        "stinky",
        "niko",
        "itchy",
        "prego",
        "zorf",
        "clyde",
        "vert",
        "rufus",
        "meryl",
        "wadsworth",
        "seymour",
        "shrapnel",
        "gumbo",
        "blip",
        "rhubarb",
        "nimbus",
        "amp",
        "gash",
        "angie",
        "presto",
    ];
    usize::try_from(id)
        .ok()
        .and_then(|i| NAMES.get(i))
        .map_or(Value::Null, |n| json!(n))
}

fn reward(t: i32, l: i32) -> Value {
    pet_name(Profile::default().finish_level(t, l))
}

fn result_kind(r: ClickResult) -> &'static str {
    match r {
        ClickResult::CoinCollected => "coin",
        ClickResult::FoodDropped => "food",
        _ => "none",
    }
}

/// TankCore event name of a shop purchase (`buy`, `buzz`, or nothing when not sold).
fn buy_event(r: ClickResult) -> Option<&'static str> {
    match r {
        ClickResult::Bought(_) => Some("buy"),
        ClickResult::CantAfford => Some("buzz"),
        _ => None,
    }
}

fn buzzed(b: &mut Board) -> bool {
    let hit = b.sounds.iter().any(|p| p.sound == Sound::Buzzer);
    b.sounds.clear();
    hit
}

/// Keep every fish fed so a long run is not cut short by starvation.
fn feed_all(b: &mut Board) {
    for f in b
        .guppies
        .iter_mut()
        .chain(b.breeders.iter_mut())
        .chain(b.carnivores.iter_mut())
    {
        f.hunger = 1000;
    }
}

/// Step until no collected coin or pearl is still flying to the counter.
fn bank(b: &mut Board) {
    for _ in 0..400 {
        if !b.coins.iter().chain(b.pearls.iter()).any(|c| c.collected) {
            break;
        }
        b.step(&[]);
    }
}

/// Spawn one wave of `kind` through the board's own countdown; the alien kinds that came in.
fn spawn_wave(b: &mut Board, kind: i32) -> Vec<&'static str> {
    b.aliens.clear();
    b.bilaterus.clear();
    b.has_aliens = false;
    b.wave_kind = kind;
    b.wave_countdown = 1;
    b.step(&[]);
    let mut v: Vec<&'static str> = b.aliens.iter().map(|a| alien_name(a.kind)).collect();
    v.extend(b.bilaterus.iter().map(|_| "bilaterus"));
    v
}

fn wave_group(kind: i32) -> Vec<&'static str> {
    spawn_wave(&mut board(1, 2, 1), kind)
}

/// Seconds to TankCore frames (1/60 s steps), counting the frame in which `ticks` is reached.
fn frames(ticks: i32) -> i64 {
    (f64::from(ticks) * TICK_S * 60.0 - 1e-9).ceil() as i64
}

/// Board with its opening fish removed; for tests that need no running updates.
fn empty(tank: i32, level: i32, seed: u32) -> Board {
    let mut b = board(tank, level, seed);
    b.guppies.clear();
    b.breeders.clear();
    b
}

pub fn register(r: &mut Reg) {
    rules(r);
    fish(r);
    aliens(r);
    waves(r);
    player(r);
    shop(r);
    step(r);
    whole(r);
}

fn rules(r: &mut Reg) {
    r.partial(2000, || {
        let b = board(1, 1, 1);
        let mut coins = Map::new();
        for n in COIN_KINDS {
            coins.insert(n.into(), json!(Coin::new(0, 0, coin_kind(n)).value()));
        }
        json!({"startMoney": b.money, "startGuppies": b.guppies.len(), "babyCost": price(&b, Slot::Guppy),
            "foodCost": b.food_price, "coinValues": coins, "ticksPerSecond": 1.0 / TICK_S})
    });
    for (i, &(t, l)) in LEVELS.iter().enumerate() {
        r.partial(2001 + i as u32, move || {
            let b = board(t, l, 7);
            let egg = price(&b, Slot::EggPiece);
            let mut wave = Map::new();
            if !random_opening(t, l) {
                wave.insert("selector".into(), if b.wave_kind == 0 { Value::Null } else { json!(b.wave_kind) });
            }
            if b.wave_kind != 0 {
                wave.insert("at".into(), json!(f64::from(b.wave_countdown) * TICK_S));
            }
            json!({"money": b.money, "tiers": [b.food_level + 1, b.max_food, b.laser - 1], "wave": wave,
                "stage": {"eggs": [egg, egg, egg], "level": format!("{t}-{l}"), "tank": t, "reward": reward(t, l)}})
        });
    }
    r.skip(
        2021,
        Skip::NoEquivalent,
        "TankCore stage-table lookup helper; level data covered by 2001-2020",
    );
    r.skip(2022, Skip::NoEquivalent, "TankCore stage-table copy helper");
    r.run(2023, || {
        let b = board(1, 1, 1);
        json!({"foodCount": b.max_food, "foodTier": b.food_level + 1, "laser": b.laser - 1})
    });
    r.skip(2024, Skip::NoEquivalent, "TankCore carries upgrades into the next level; our levels always start fresh (2001-2020 tiers)");
    r.skip_range(
        2025,
        2032,
        Skip::RemasterOnly,
        "opening alien picked with TankRng (not MT); ours draws (r&1)|k in start_level",
    );
    r.skip(2033, Skip::NoEquivalent, "TankCore hypot helper");
    r.skip(
        2034,
        Skip::NoEquivalent,
        "TankCore random-range helper (TankRng)",
    );
}

fn fish(r: &mut Reg) {
    r.skip_range(
        2035,
        2041,
        Skip::RemasterOnly,
        "TankCore guppy construction/coin timer in seconds with TankRng",
    );
    r.skip(2042, Skip::RemasterOnly, "TankCore carnivore construction");
    r.skip(2043, Skip::NoEquivalent, "TankCore living-fish list helper");
    r.skip_range(
        2044,
        2057,
        Skip::RemasterOnly,
        "TankCore 3-state hunger mood; ours is Fish::looks_hungry (hunger < 301)",
    );
    // Feeding: one pellet of quality n (our food level n-1) eaten by a guppy at hunger 100.
    for n in 1..=3 {
        r.partial(2057 + n as u32, move || {
            let mut b = empty(1, 1, 1);
            b.add_guppy_at(100, 200);
            b.guppies[0].hunger = 100;
            b.food_level = n - 1;
            let (x, y) = (b.guppies[0].x as i32 + 30, b.guppies[0].y as i32 + 30);
            let mut prev = b.guppies[0].hunger;
            b.step(&[Input::DropFood { x, y }]);
            let mut after = Value::Null;
            for _ in 0..400 {
                let Some(g) = b.guppies.first() else { break };
                if g.hunger > prev {
                    after = json!(g.hunger);
                    break;
                }
                prev = g.hunger;
                b.step(&[]);
            }
            json!({"after_one": after})
        });
    }
    r.skip(
        2061,
        Skip::NoEquivalent,
        "TankCore food-quality clamp in its _feed helper",
    );
    r.skip_range(
        2062,
        2068,
        Skip::RemasterOnly,
        "TankCore growth thresholds force-fed through _feed with TankRng appetite",
    );
    r.skip(2069, Skip::NoEquivalent, "TankCore _feed on a carnivore");
    r.skip_range(
        2070,
        2071,
        Skip::RemasterOnly,
        "TankCore continuous steering/wander",
    );
    for (i, k) in COIN_KINDS.into_iter().enumerate() {
        r.partial(2072 + i as u32, move || {
            let c = Coin::new(285, 87, coin_kind(k));
            json!({"kind": coin_name(c.kind), "value": c.value()})
        });
    }
    r.skip_range(
        2079,
        2085,
        Skip::RemasterOnly,
        "TankCore per-second hunger, food chase and starving physics",
    );
    // A fed guppy of each coin stage: the first coin it drops.
    for st in 1..=4 {
        r.partial(2085 + st as u32, move || {
            let mut b = empty(1, 1, 8);
            b.add_guppy_at(300, 200);
            b.guppies[0].stage = st;
            for _ in 0..3000 {
                feed_all(&mut b);
                b.step(&[]);
                if let Some(c) = b.coins.first() {
                    return json!({"kind": coin_name(c.kind), "value": c.value()});
                }
            }
            json!({"kind": null})
        });
    }
    r.partial(2090, || {
        let mut b = empty(1, 1, 1);
        b.add_guppy_at(300, 200);
        // 400 TankCore steps of 0.1 s = 40 s.
        for _ in 0..(40.0 / TICK_S) as i32 {
            feed_all(&mut b);
            b.step(&[]);
        }
        json!({"coins": b.coins.len()})
    });
    r.skip_range(
        2091,
        2092,
        Skip::RemasterOnly,
        "TankCore carnivore hunt physics",
    );
    r.partial(2093, || {
        let mut b = empty(1, 3, 4);
        b.add_carnivore();
        for _ in 0..3000 {
            feed_all(&mut b);
            b.step(&[]);
            if let Some(c) = b.coins.first() {
                return json!({"kind": coin_name(c.kind), "value": c.value()});
            }
        }
        json!({"kind": null})
    });
    r.skip_range(
        2094,
        2095,
        Skip::RemasterOnly,
        "TankCore carnivore starve timer / tank bounds in its own units",
    );
}

fn aliens(r: &mut Reg) {
    r.run(2096, || {
        let mut m = Map::new();
        for k in 1..=12 {
            m.insert(k.to_string(), json!(wave_group(k)));
        }
        Value::Object(m)
    });
    let kinds = [
        "sylvester",
        "sylvester_strong",
        "balrog",
        "gus",
        "destructor",
        "ulysses",
        "psychosquid",
        "bilaterus",
    ];
    for (i, k) in kinds.into_iter().enumerate() {
        r.partial(2097 + i as u32, move || {
            let mut rng = MtRand::new(3);
            if k == "bilaterus" {
                let bil = Bilaterus::new(20, 120, &mut rng, &mut BilOut::default());
                let hp = |p: &Option<insaniquarium_sim::bilaterus::Part>| {
                    p.as_ref().map_or(0.0, |p| p.hp)
                };
                return json!({"alien": {"kind": k, "heads": [hp(&bil.head_a), hp(&bil.head_b)]}});
            }
            let a = Alien::new(20, 120, alien_kind(k), &mut rng);
            if k == "gus" {
                // TankCore gives Gus infinite health; ours is a number only food damages.
                return json!({"alien": {"kind": k}});
            }
            json!({"alien": {"kind": k, "hp": a.health, "maxHp": a.max_health}})
        });
    }
    r.skip(
        2105,
        Skip::RemasterOnly,
        "TankCore entry side drawn with TankRng",
    );
    r.skip_range(2106, 2107, Skip::RemasterOnly, "TankCore knockback physics");
    r.partial(2108, || {
        let mut b = board(2, 3, 1);
        let mut rng = MtRand::new(1);
        b.aliens.push(Alien::new(220, 120, 4, &mut rng));
        b.has_aliens = true;
        let hp = b.aliens[0].health;
        b.click(300, 210);
        json!({"event": {"immune": b.aliens[0].health == hp}})
    });
    r.skip_range(
        2109,
        2110,
        Skip::RemasterOnly,
        "TankCore psychosquid heal / bilaterus head hit zones (geometry)",
    );
    r.skip(
        2111,
        Skip::RemasterOnly,
        "TankCore wave clock in seconds after a kill",
    );
    r.skip(
        2112,
        Skip::RemasterOnly,
        "TankCore Gus coin burst positions",
    );
    r.skip_range(
        2113,
        2126,
        Skip::RemasterOnly,
        "TankCore alien chase/patrol/phase physics",
    );
    r.skip(
        2127,
        Skip::NoEquivalent,
        "TankCore alien health/ranged lookup; health covered by 2097-2104",
    );
}

fn waves(r: &mut Reg) {
    // First wave of each level: our board runs its own countdown (fish kept fed, hint
    // dialogs dismissed). Times are left out: the remaster samples them in 0.1 s steps.
    for (i, &(t, l)) in LEVELS[1..].iter().enumerate() {
        if random_opening(t, l) {
            r.skip(
                2128 + i as u32,
                Skip::RemasterOnly,
                "opening and next group drawn with TankRng",
            );
            continue;
        }
        r.partial(2128 + i as u32, move || {
            let mut b = board(t, l, 7);
            b.money = 1000;
            let sel = b.wave_kind;
            for _ in 0..8000 {
                feed_all(&mut b);
                let inp: &[Input] = if b.dialog.is_some() {
                    &[Input::DismissDialog]
                } else {
                    &[]
                };
                b.step(inp);
                if b.aliens_in() {
                    break;
                }
            }
            let mut kinds: Vec<&str> = b.aliens.iter().map(|a| alien_name(a.kind)).collect();
            kinds.extend(b.bilaterus.iter().map(|_| "bilaterus"));
            let mut o = json!({"selector": sel, "aliens": kinds});
            if !random_reroll(t, l) {
                o["next_selector"] = json!(b.wave_kind);
            }
            o
        });
    }
    r.skip(
        2147,
        Skip::NoEquivalent,
        "1-1 has no waves: wave kind 0, checked by 2001",
    );
    r.skip(
        2148,
        Skip::RemasterOnly,
        "TankCore scripted (non-native) wave lists",
    );
    for k in 1..=12 {
        r.run(2148 + k as u32, move || json!(wave_group(k)));
    }
    // Tank 4 wave size by completed waves (`Board::waves`).
    r.run(2161, || {
        let mut o = Map::new();
        for l in [1, 2, 4] {
            let k0 = board(4, l, 1).wave_kind;
            let size = |k: i32, idx: i32| {
                let mut b = board(4, l, 1);
                b.waves = idx;
                spawn_wave(&mut b, k).len()
            };
            let sizes: Vec<usize> = [0, 3, 4, 5, 6, 10, 12, 18].map(|i| size(k0, i)).to_vec();
            let twelve: Vec<usize> = [0, 6, 12, 18].map(|i| size(12, i)).to_vec();
            o.insert(
                format!("4-{l}"),
                json!({"sizes_at_wave_0_3_4_5_6_10_12_18": sizes, "group12_at_0_6_12_18": twelve}),
            );
        }
        Value::Object(o)
    });
    r.skip(
        2162,
        Skip::NoEquivalent,
        "TankCore selector fallback (null/unknown selector) has no wave-kind counterpart",
    );
    // Sequences over 16 waves: only the levels without a random re-roll compare.
    let seq_levels = [
        (1, 2),
        (1, 5),
        (2, 1),
        (2, 5),
        (3, 2),
        (3, 4),
        (3, 5),
        (4, 1),
        (4, 2),
        (4, 3),
        (4, 4),
        (4, 5),
    ];
    for (i, (t, l)) in seq_levels.into_iter().enumerate() {
        let n = 2163 + i as u32;
        if random_reroll(t, l) || random_opening(t, l) {
            r.skip(
                n,
                Skip::RemasterOnly,
                "wave re-rolls drawn with TankRng (not MT)",
            );
            continue;
        }
        r.run(n, move || {
            let mut b = board(t, l, 21);
            let mut seq = vec![b.wave_kind];
            for _ in 0..16 {
                feed_all(&mut b);
                let k = b.wave_kind;
                spawn_wave(&mut b, k);
                seq.push(b.wave_kind);
            }
            json!(seq)
        });
    }
    r.skip(
        2175,
        Skip::RemasterOnly,
        "4-5 re-roll histogram with TankRng (ours never re-rolls to group 12)",
    );
    r.skip(
        2176,
        Skip::RemasterOnly,
        "TankCore wave scheduling in seconds",
    );
}

fn player(r: &mut Reg) {
    // Click a coin centred at (100, 100) from (120, 110), then let it bank.
    for (i, k) in COIN_KINDS.into_iter().enumerate() {
        r.partial(2177 + i as u32, move || {
            let mut b = board(1, 1, 1);
            let c = Coin::new(64, 64, coin_kind(k));
            if k == "pearl" {
                b.pearls.push(c)
            } else {
                b.coins.push(c)
            }
            let res = b.click(120, 110);
            let v = b
                .coins
                .iter()
                .chain(b.pearls.iter())
                .find(|c| c.collected)
                .map(|c| c.value());
            bank(&mut b);
            json!({"result": {"kind": result_kind(res), "value": v}, "money": b.money})
        });
    }
    r.partial(2184, || {
        let mut b = board(1, 1, 1);
        b.coins.push(Coin::new(64, 64, 1));
        b.coins.push(Coin::new(84, 64, 2));
        let res = b.click(114, 100);
        let v = b.coins.iter().find(|c| c.collected).map(|c| c.value());
        bank(&mut b);
        json!({"result": {"kind": result_kind(res), "value": v}, "money": b.money})
    });
    r.partial(2185, || {
        let mut b = board(1, 1, 1);
        b.coins.push(Coin::new(64, 64, 1));
        let res = b.click(130, 100);
        bank(&mut b);
        json!({"result": {"kind": result_kind(res)}, "money": b.money})
    });
    r.partial(2186, || {
        let mut b = board(1, 1, 1);
        let mut c = Coin::new(14, 24, 7);
        c.collect();
        b.coins.push(c);
        bank(&mut b);
        json!({"money": b.money})
    });
    // Laser damage per level on aliens with 1000 health, clicked inside their body.
    for lvl in 1..=6 {
        r.partial(2186 + lvl as u32, move || {
            let mut b = board(1, 5, 1);
            b.laser = lvl + 1;
            let mut rng = MtRand::new(1);
            let mut dmg = Map::new();
            for k in ["balrog", "psychosquid", "destructor", "ulysses"] {
                b.aliens.clear();
                let mut a = Alien::new(220, 120, alien_kind(k), &mut rng);
                a.health = 1000.0;
                // Kinds 5/6 walk the floor (y 280), so aim at the body, 10 px above centre.
                let (cx, cy) = (a.x as i32 + 80, a.y as i32 + 70);
                b.aliens.push(a);
                b.has_aliens = true;
                b.click(cx, cy);
                dmg.insert(
                    k.into(),
                    json!(1000.0 - b.aliens.first().map_or(f64::NAN, |a| a.health)),
                );
            }
            b.aliens.clear();
            let mut bil = Bilaterus::new(260, 160, &mut rng, &mut BilOut::default());
            if let Some(h) = &mut bil.head_a {
                h.hp = 1000.0;
            }
            let (hx, hy) = bil
                .head_a
                .as_ref()
                .map_or((0, 0), |h| (h.x as i32 + 40, h.y as i32 + 40));
            b.bilaterus = vec![bil];
            b.click(hx, hy);
            let left = b
                .bilaterus
                .first()
                .and_then(|bl| bl.head_a.as_ref())
                .map_or(f64::NAN, |h| h.hp);
            dmg.insert("bilaterus".into(), json!(1000.0 - left));
            json!({"damage": dmg})
        });
    }
    r.skip(
        2193,
        Skip::NoEquivalent,
        "TankCore global 0.18 s laser cooldown; ours is a per-alien 10-tick hit cooldown",
    );
    r.skip(
        2194,
        Skip::RemasterOnly,
        "TankCore 46 px alien hit radius (ours: the 160 px widget box)",
    );
    r.run(2195, || {
        let mut b = board(1, 2, 1);
        let mut rng = MtRand::new(1);
        b.aliens.push(Alien::new(220, 120, 1, &mut rng));
        b.has_aliens = true;
        b.coins.push(Coin::new(269, 169, 2));
        let res = b.click(300, 200);
        let v = b.coins.iter().find(|c| c.collected).map(|c| c.value());
        json!({"kind": result_kind(res), "value": v})
    });
    r.partial(2196, || {
        let mut b = board(1, 2, 1);
        let mut rng = MtRand::new(1);
        let mut a = Alien::new(220, 120, 1, &mut rng);
        a.health = 6.0;
        b.aliens.push(a);
        b.has_aliens = true;
        b.click(300, 200);
        json!({"aliens": b.aliens.len(), "killed": 1 - b.aliens.len()})
    });
    r.partial(2197, || {
        let mut b = empty(1, 1, 1);
        b.max_food = 5;
        for (x, y) in [(-50, 0), (9999, 999), (320, 240)] {
            b.click(x, y);
        }
        json!({"money": b.money})
    });
    for n in 1..=5 {
        r.run(2197 + n as u32, move || {
            let mut b = empty(1, 1, 1);
            b.max_food = n;
            let mut buzzes = 0;
            for i in 0..8 {
                b.click(100 + 40 * i, 100);
                buzzes += i32::from(buzzed(&mut b));
            }
            json!({"pellets": b.foods.len(), "money": b.money, "buzzes": buzzes})
        });
    }
    r.run(2203, || {
        let mut b = empty(1, 1, 1);
        b.money = 4;
        let mut ev = vec![];
        for _ in 0..2 {
            b.click(300, 200);
            if buzzed(&mut b) {
                ev.push("buzz");
            }
        }
        json!({"money": b.money, "food": b.foods.len(), "events": ev})
    });
    r.run(2204, || {
        let mut b = empty(1, 1, 1);
        b.max_food = 3;
        let mut o = vec![];
        for t in 1..=3 {
            b.food_level = t - 1;
            b.click(100 * t, 100);
            o.push(b.foods.last().map_or(-1, |f| f.level + 1));
        }
        json!(o)
    });
    r.skip(
        2205,
        Skip::AppLevel,
        "after a win/loss our Game leaves the board screen; the Board itself has no won/over gate",
    );
    r.skip(2206, Skip::NoEquivalent, "TankCore event queue");
}

/// Buy `slot` until refused (at most 50 times); the price paid each time.
fn buy_chain(b: &mut Board, slot: Slot) -> Vec<i32> {
    let mut v = vec![];
    for _ in 0..50 {
        let p = price(b, slot);
        if !matches!(b.purchase(slot), ClickResult::Bought(_)) {
            break;
        }
        v.push(p);
    }
    v
}

fn shop(r: &mut Reg) {
    for (i, &(t, l)) in LEVELS.iter().enumerate() {
        r.run(2207 + i as u32, move || {
            let b = board(t, l, 1);
            let next = |s: Slot| if used(&b, s) { price(&b, s) } else { -1 };
            // Egg cost per piece already bought, by buying them.
            let mut e = b.clone();
            e.money = 1_000_000;
            reveal_all(&mut e);
            let mut eggs = vec![];
            for _ in 0..4 {
                eggs.push(if e.level_complete { -1 } else { price(&e, Slot::EggPiece) });
                if !e.level_complete {
                    e.purchase(Slot::EggPiece);
                }
            }
            json!({"guppy": fish_slot(&b).map_or(-1, |s| price(&b, s)), "carnivore_sold": used(&b, Slot::Carnivore),
                "carnivore": price(&b, Slot::Carnivore), "food_quality": next(Slot::FoodQuality),
                "food_count": next(Slot::FoodQuantity), "laser": next(Slot::Weapon), "eggs": eggs})
        });
    }
    r.skip(
        2227,
        Skip::NoEquivalent,
        "TankCore _spend helper; covered by 2228, 2233, 2236",
    );
    r.run(2228, || {
        let mut b = board(1, 1, 4);
        reveal_all(&mut b);
        let ev: Vec<&str> = (0..3)
            .filter_map(|_| buy_event(b.purchase(Slot::Guppy)))
            .collect();
        json!({"money": b.money, "fish": fish_count(&b), "events": ev})
    });
    r.run(2229, || {
        let mut b = empty(1, 1, 1);
        reveal_all(&mut b);
        b.money = 10000;
        for _ in 0..40 {
            b.add_guppy_at(100, 200);
        }
        let mut ev = vec![];
        let full = b.purchase(Slot::Guppy);
        ev.extend(buy_event(full));
        b.guppies[0].dead = true;
        let after = b.purchase(Slot::Guppy);
        ev.extend(buy_event(after));
        let ok = |r: ClickResult| matches!(r, ClickResult::Bought(_));
        json!({"results": [ok(full), ok(after)], "money": b.money, "fish": b.guppies.len(), "events": ev})
    });
    r.run(2230, || {
        let mut b = board(4, 1, 4);
        reveal_all(&mut b);
        let ok = fish_slot(&b).is_some_and(|s| matches!(b.purchase(s), ClickResult::Bought(_)));
        json!({"ok": ok, "money": b.money, "fish": fish_count(&b)})
    });
    r.run(2231, || {
        let mut b = board(1, 3, 4);
        reveal_all(&mut b);
        b.money = 100000;
        let q = buy_chain(&mut b, Slot::FoodQuality);
        let c = buy_chain(&mut b, Slot::FoodQuantity);
        let l = buy_chain(&mut b, Slot::Weapon);
        let buys = q.len() + c.len() + l.len();
        json!({"quality": q, "count": c, "laser": l, "money": b.money, "buys": buys})
    });
    r.run(2232, || {
        let up = |l: i32| {
            let mut b = board(1, l, 4);
            reveal_all(&mut b);
            b.money = 100000;
            let res = [Slot::FoodQuality, Slot::FoodQuantity, Slot::Weapon].map(|s| b.purchase(s));
            (b.money, res)
        };
        let (m1, a) = up(1);
        let (m2, b) = up(2);
        let ok = |r: &[ClickResult; 3]| r.map(|x| matches!(x, ClickResult::Bought(_)));
        let ev1 = a.iter().filter_map(|&x| buy_event(x)).count();
        let ev2: Vec<&str> = b.iter().filter_map(|&x| buy_event(x)).collect();
        json!({"1-1": ok(&a), "1-2": ok(&b), "money": [m1, m2], "events": [ev1, ev2]})
    });
    r.run(2233, || {
        let mut b = board(1, 3, 4);
        reveal_all(&mut b);
        b.money = 199;
        let ev: Vec<&str> = [Slot::FoodQuality, Slot::FoodQuantity, Slot::Weapon]
            .into_iter()
            .filter_map(|s| buy_event(b.purchase(s)))
            .collect();
        json!({"events": ev})
    });
    r.run(2234, || {
        let mut o = Map::new();
        for (t, l) in [(1, 1), (1, 2), (1, 3), (2, 1), (4, 1)] {
            let mut b = board(t, l, 4);
            reveal_all(&mut b);
            b.money = 10500;
            let n0 = b.carnivores.len();
            let r1 = b.purchase(Slot::Carnivore);
            let r2 = b.purchase(Slot::Carnivore);
            let ok = |r: ClickResult| matches!(r, ClickResult::Bought(_));
            let ev: Vec<&str> = [r1, r2].into_iter().filter_map(buy_event).collect();
            o.insert(
                format!("{t}-{l}"),
                json!([ok(r1), ok(r2), b.money, b.carnivores.len() - n0, ev]),
            );
        }
        Value::Object(o)
    });
    // Once the last piece is bought the level is complete (our Game shows the hatch
    // screen), so a fourth piece is not on sale.
    r.partial(2235, || {
        let mut b = board(1, 1, 4);
        reveal_all(&mut b);
        b.money = 460;
        let mut steps = vec![];
        for _ in 0..4 {
            let done = b.level_complete;
            let cost = if done { -1 } else { price(&b, Slot::EggPiece) };
            let ok = !done && matches!(b.purchase(Slot::EggPiece), ClickResult::Bought(_));
            steps.push(json!([
                cost,
                ok,
                b.money,
                b.egg_count - 1,
                b.level_complete
            ]));
        }
        json!({"steps": steps})
    });
    r.run(2236, || {
        let mut b = board(1, 1, 4);
        reveal_all(&mut b);
        b.money = 149;
        let ev: Vec<&str> = buy_event(b.purchase(Slot::EggPiece)).into_iter().collect();
        json!({"eggs": b.egg_count - 1, "money": b.money, "events": ev})
    });
    r.partial(2237, || {
        let mut b = board(1, 3, 4);
        reveal_all(&mut b);
        b.money = 50000;
        for _ in 0..3 {
            b.purchase(Slot::EggPiece);
        }
        let rw = if b.level_complete {
            reward(1, 3)
        } else {
            Value::Null
        };
        json!({"money": b.money, "reward": rw})
    });
    for (i, (t, l)) in [(1, 1), (1, 2), (1, 3), (2, 1)].into_iter().enumerate() {
        r.run(2238 + i as u32, move || {
            let b = board(t, l, 1);
            // "special" is the bar's fourth button (position 3: carnivore / potion / cruncher).
            let special = b.shop.position.contains(&Some(3));
            json!({"guppy": used(&b, Slot::Guppy), "quality": used(&b, Slot::FoodQuality),
                "count": used(&b, Slot::FoodQuantity), "special": special, "laser": used(&b, Slot::Weapon),
                "egg": used(&b, Slot::EggPiece)})
        });
    }
}

fn step(r: &mut Reg) {
    r.skip(
        2242,
        Skip::NoEquivalent,
        "TankCore variable time step; our sim runs fixed 28 ms ticks",
    );
    // A gold coin centred at (300, 100) on 1-1: frames (1/60 s) until it rests and until it is gone.
    r.partial(2243, || {
        let mut b = board(1, 1, 1);
        b.coins.push(Coin::new(264, 64, 2));
        let (mut landed, mut gone) = (-1, -1);
        let mut last_y = b.coins[0].y;
        for t in 1..3000 {
            feed_all(&mut b);
            b.step(&[]);
            let Some(c) = b.coins.first() else {
                gone = t;
                break;
            };
            if landed < 0 && c.y == last_y {
                landed = t - 1;
            }
            last_y = c.y;
        }
        json!({"landed_frame": frames(landed), "gone_frame": frames(gone)})
    });
    // A pellet dropped at (300, 100) on 1-3 with only a carnivore in (it does not eat pellets).
    r.partial(2244, || {
        let mut b = empty(1, 3, 1);
        b.add_carnivore();
        b.step(&[Input::DropFood { x: 290, y: 90 }]);
        let (mut landed, mut gone) = (-1, -1);
        let mut last_y = b.foods.first().map_or(0.0, |f| f.y);
        for t in 2..3000 {
            feed_all(&mut b);
            b.step(&[]);
            let Some(f) = b.foods.first() else {
                gone = t;
                break;
            };
            if landed < 0 && f.y == last_y {
                landed = t - 1;
            }
            last_y = f.y;
        }
        json!({"landed_frame": frames(landed), "gone_frame": frames(gone)})
    });
    r.skip(2245, Skip::AppLevel, "laser beam drawing time");
    // No fish and some money: is the level lost within 400 frames (6.67 s)?
    for (i, (l, money)) in [((1, 1), 99), ((1, 1), 100), ((4, 1), 199), ((4, 1), 200)]
        .into_iter()
        .enumerate()
    {
        r.partial(2246 + i as u32, move || {
            let mut b = empty(l.0, l.1, 1);
            b.money = money;
            for _ in 0..(400.0 / 60.0 / TICK_S) as i32 {
                b.step(&[]);
            }
            json!({"over": b.dialog == Some(Dialog::GameOver)})
        });
    }
    r.skip(
        2250,
        Skip::NoEquivalent,
        "TankCore 3 s no-fish grace; our board ends at once (2246-2249)",
    );
    r.skip(
        2251,
        Skip::NoEquivalent,
        "TankCore grace counter; our sinking dead fish are a separate list (dead_fish)",
    );
    r.skip(
        2252,
        Skip::NoEquivalent,
        "TankCore game-over freeze; ours pauses under the GameOver dialog",
    );
}

fn whole(r: &mut Reg) {
    r.skip_range(
        2253,
        2259,
        Skip::RemasterOnly,
        "TankCore recorded reference scenarios (its own snapshots/digests)",
    );
    r.skip_range(
        2260,
        2269,
        Skip::RemasterOnly,
        "TankCore scripted 200 s autoplay with TankRng",
    );
    // Untouched 1-1 for 3000 frames (50 s).
    r.partial(2270, || {
        let mut b = board(1, 1, 7);
        let n0 = b.guppies.len();
        for _ in 0..(50.0 / TICK_S) as i32 {
            b.step(&[]);
        }
        json!({"end": {"over": b.dialog == Some(Dialog::GameOver), "money": b.money,
            "stats": {"fishLost": n0 - b.guppies.iter().filter(|g| !g.dead).count()}}})
    });
}
