//! t_80c_events: board events → sounds, game over, win, bonus rounds, shop buttons.

use super::*;
use crate::reg::Skip;
use insaniquarium_sim::board::{Dialog, Input};
use insaniquarium_sim::bonus_round::BonusRound;

/// A wave of `kind` brought in on `tank`-`level`: the sounds of the tick it arrives.
fn arrival(tank: i32, level: i32, kind: i32) -> Value {
    let mut b = board(tank, level);
    if tank != 5 {
        b.wave_kind = kind;
    }
    b.wave_countdown = 2;
    for _ in 0..20 {
        b.step(&[]);
        if !b.aliens.is_empty() || !b.bilaterus.is_empty() || b.boss.is_some() {
            return json!({"sounds": sounds(&b)});
        }
    }
    json!({"sounds": null})
}

/// The remaster's bonus-round run: 160 idle ticks, then every 7th tick a click on the
/// first open shell below y 120 (at most 12), until the round is won.
fn bonus_run(tank: i32) -> Value {
    let mut b = BonusRound::new(tank, MtRand::new(SEED));
    b.rules = crate::reg::RULES;
    // The remaster's view runs on its 853-px wide tank (C42).
    b.extra = 213;
    for _ in 0..160 {
        b.step();
    }
    let mut out = json!({"coins_at_tick_160": b.coins.len()});
    let mut clicked = 0;
    let mut kinds = Map::new();
    let mut end = -1i64;
    for _ in 0..1400 {
        b.step();
        if b.tick.is_multiple_of(7)
            && clicked < 12
            && let Some(c) = b.coins.iter().find(|c| !c.collected && c.iy > 120)
        {
            let (x, y) = (c.ix + 16, c.iy + 16);
            let open: Vec<usize> = (0..b.coins.len())
                .filter(|&i| !b.coins[i].collected)
                .collect();
            b.click(x, y);
            for i in open {
                if b.coins[i].collected {
                    let k = b.coins[i].kind.to_string();
                    let n = kinds.get(&k).and_then(Value::as_i64).unwrap_or(0);
                    kinds.insert(k, json!(n + 1));
                    clicked += 1;
                }
            }
        }
        if b.won {
            end = i64::from(b.tick);
            break;
        }
    }
    out["clicked_kinds"] = Value::Object(kinds);
    out["shells"] = json!(b.shells);
    out["end_tick"] = json!(end);
    out
}

/// Shop button `slot` pressed on `tank`-5 with every slot open and $300000.
fn shop_button(tank: i32, slot: Slot) -> Value {
    let mut b = board(tank, 5);
    unlock_all(&mut b, 300_000);
    b.step(&[]);
    let i = slot as usize;
    let before = kinds(&b);
    let mut out = json!({"price_label": format!("${}", b.shop.price[i])});
    b.sounds.clear();
    b.purchase(slot);
    out["spent"] = json!(300_000 - b.money);
    out["sounds"] = json!(sounds(&b));
    let after = kinds(&b);
    let mut gained = Map::new();
    for (k, v) in after.as_object().unwrap() {
        let d = v.as_i64().unwrap() - before.get(k).and_then(Value::as_i64).unwrap_or(0);
        if d != 0 {
            gained.insert(k.clone(), json!(d));
        }
    }
    out["new_fish"] = Value::Object(gained);
    out["state"] = json!({"food_quality": b.food_level, "food_capacity": b.max_food, "weapon": b.laser,
        "egg_pieces": b.egg_count, "potion_armed": b.potion_armed});
    out["hint"] = json!(hint(&b));
    out
}

pub fn register(r: &mut Reg) {
    r.skip_range(3199, 3244, Skip::NoEquivalent, "the remaster view's event-record → sound table; our sim plays samples at the call site (T3107 drop, T3112 coin, T3114 laser, T3120 punch, T3254 win, T3255+ arrivals, T3284+ buy)");
    r.skip_range(3245, 3251, Skip::RemasterOnly, "tank-6 events");
    r.skip_range(
        3252,
        3253,
        Skip::NoEquivalent,
        "view effect/sound for injected eaten/Gus events",
    );
    r.partial(3254, || {
        let mut b = board(1, 3);
        b.money = 100_000;
        b.egg_count = 3;
        b.shop.reveal(Slot::EggPiece, false);
        b.purchase(Slot::EggPiece);
        // The remaster injects the win event alone; leave out the
        // purchase's own sound.
        let now: Vec<&str> = sounds(&b).into_iter().filter(|s| *s != "buy").collect();
        json!({"now": now})
    });
    let kinds = [1, 2, 3, 4, 5, 6, 7, 8, 20, 21, 22, 23, 24, 28, 99];
    for (i, k) in kinds.into_iter().enumerate() {
        let n = 3255 + i as u32;
        match k {
            1..=7 => r.partial(n, move || arrival(2, 3, k)),
            // The remaster test feeds the view only the "alien" record; the
            // RATTLE comes from `create_bilaterus`'s own "rattle" record, so
            // it isn't part of the arrival's sounds.
            8 => r.partial(n, || {
                let mut v = arrival(4, 2, 8);
                if let Some(a) = v["sounds"].as_array_mut() {
                    a.retain(|s| s != "rattle");
                }
                v
            }),
            21 => r.partial(n, || arrival(5, 1, 21)),
            20 => r.skip(
                n,
                Skip::NoEquivalent,
                "minis arrive only from Cyrax (final battle)",
            ),
            22..=24 | 28 => r.skip(n, Skip::RemasterOnly, "tank-6 alien"),
            _ => r.skip(n, Skip::GodotOnly, "unknown alien id in a synthetic event"),
        }
    }
    r.partial(3270, || {
        let mut b = board(2, 3);
        for f in &mut b.guppies {
            f.hunger = 1;
            f.state_ac = -1;
        }
        let mut snds = Vec::new();
        for _ in 0..2 {
            b.step(&[]);
            snds.extend(sounds(&b));
        }
        json!({"over": b.dialog == Some(Dialog::GameOver), "dead_fish": b.dead_fish.len(), "sounds": snds})
    });
    r.skip_range(
        3271,
        3275,
        Skip::RemasterOnly,
        "loss summary text in the game-over dialog",
    );
    r.partial(3276, || {
        let mut b = board(5, 1);
        b.wave_countdown = 2;
        for _ in 0..3 {
            b.step(&[]);
        }
        let lost: Vec<i32> = pet_ids(&b);
        b.pets_lost.extend(lost);
        b.pets.clear();
        b.fish_pets.clear();
        b.step(&[]);
        let over = b.dialog == Some(Dialog::GameOver);
        json!({"over": over, "dialog": over})
    });
    r.skip(3277, Skip::RemasterOnly, "tank 6");
    r.partial(3278, || {
        let mut b = board(1, 3);
        unlock_all(&mut b, 10_000);
        b.step(&[]);
        let mut prices = Vec::new();
        let mut last = Vec::new();
        for _ in 0..3 {
            prices.push(format!("${}", b.shop.price[Slot::EggPiece as usize]));
            b.step(&[Input::Buy(Slot::EggPiece)]);
            last = sounds(&b);
        }
        json!({"egg_pieces": b.egg_count, "money": b.money, "price_labels": prices, "sounds_last": last})
    });
    for (i, tank) in [1, 2, 3, 4].into_iter().enumerate() {
        r.partial(3279 + i as u32, move || bonus_run(tank));
    }
    r.skip(3283, Skip::RemasterOnly, "tank 6 bonus round");
    use Slot::*;
    let shop: [(u32, i32, &[Slot]); 4] = [
        (
            3284,
            1,
            &[
                Guppy,
                FoodQuality,
                FoodQuantity,
                Carnivore,
                Weapon,
                EggPiece,
            ],
        ),
        (
            3290,
            2,
            &[
                Guppy,
                FoodQuality,
                FoodQuantity,
                StarPotion,
                Starcatcher,
                Weapon,
                EggPiece,
            ],
        ),
        (
            3297,
            3,
            &[
                Guppy,
                FoodQuality,
                FoodQuantity,
                Guppycruncher,
                Beetlemuncher,
                Weapon,
                EggPiece,
            ],
        ),
        (
            3304,
            4,
            &[
                Breeder,
                FoodQuality,
                FoodQuantity,
                Carnivore,
                Ultravore,
                Weapon,
                EggPiece,
            ],
        ),
    ];
    for (n0, tank, list) in shop {
        for (j, &s) in list.iter().enumerate() {
            r.partial(n0 + j as u32, move || shop_button(tank, s));
        }
    }
    r.skip_range(3311, 3317, Skip::RemasterOnly, "tank 6 shop");
    // The remaster's view pause (not a dialog): our focus pause.
    r.run(3318, || {
        let mut b = board(1, 3);
        b.apply_inputs(&[Input::SetPaused(true), Input::Buy(Guppy)]);
        json!({"money": b.money, "fish": b.guppies.len()})
    });
    r.run(3319, || {
        let mut b = board(2, 3);
        b.money = 99;
        b.sounds.clear();
        b.purchase(Guppy);
        json!({"money": b.money, "fish": b.guppies.len(), "sounds": sounds(&b)})
    });
    // Eleven rounds of pressing food quality, food quantity and laser.
    r.partial(3320, || {
        let mut b = board(1, 5);
        unlock_all(&mut b, 300_000);
        for _ in 0..11 {
            b.step(&[]);
            for s in [FoodQuality, FoodQuantity, Weapon] {
                b.purchase(s);
            }
        }
        json!({"final": {"food_quality": b.food_level, "food_capacity": b.max_food, "weapon": b.laser},
            "spent": 300_000 - b.money, "hint": hint(&b)})
    });
}
