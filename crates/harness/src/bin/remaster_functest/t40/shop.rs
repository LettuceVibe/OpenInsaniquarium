//! t_40c_shop: shop bars, price tables, buying every item of every level, egg
//! pieces and winning, game over.
//!
//! Remaster shop actions 0-11 are our `shop::Slot` ids (12-14 are tank 6 only).
//! unlocked → `shop.unlocked`, food_quality → `food_level`, food_capacity →
//! `max_food`, weapon → `laser`, egg_pieces → `egg_count`, won → `level_complete`,
//! over → the game-over dialog, hint → `message` (shown while its timer runs).
//! "Available" is asked of our sim by trying the purchase on a copy of the board
//! with plenty of money.

use super::{alien, bare, fish, level};
use crate::reg::{Reg, Skip, ev_types, events_json};
use insaniquarium_sim::Coin;
use insaniquarium_sim::alien::Alien;
use insaniquarium_sim::board::{Board, ClickResult, Dialog, Input};
use insaniquarium_sim::coin::kind::DIAMOND;
use insaniquarium_sim::guppycruncher::Guppycruncher;
use insaniquarium_sim::starcatcher::Starcatcher;
use insaniquarium_sim::missile::Missile;
use insaniquarium_sim::shop::{SLOTS, Shop, Slot};
use insaniquarium_sim::sound::Sound;
use serde_json::{Map, Value, json};

const ALL: [Slot; SLOTS] = [
    Slot::Guppy,
    Slot::Breeder,
    Slot::FoodQuality,
    Slot::FoodQuantity,
    Slot::Carnivore,
    Slot::StarPotion,
    Slot::Starcatcher,
    Slot::Guppycruncher,
    Slot::Beetlemuncher,
    Slot::Ultravore,
    Slot::Weapon,
    Slot::EggPiece,
];

fn price(b: &Board, s: usize) -> i32 {
    if b.shop.revealed[s] && b.shop.position[s].is_some() {
        b.shop.price[s]
    } else {
        -1
    }
}

fn prices(b: &Board) -> Value {
    let mut o = Map::new();
    for s in 0..SLOTS {
        let p = price(b, s);
        if p >= 0 {
            o.insert(s.to_string(), json!(p));
        }
    }
    Value::Object(o)
}

/// Would our sim sell `s` now, money aside?
fn available(b: &Board, s: usize) -> bool {
    let mut c = b.clone();
    c.money = 9_999_999;
    matches!(c.purchase(ALL[s]), ClickResult::Bought(_))
}

fn avail(b: &Board) -> Vec<usize> {
    (0..SLOTS).filter(|&s| available(b, s)).collect()
}

fn unlocked(b: &Board) -> Vec<usize> {
    b.shop.unlocked_slots()
}

fn unlock_all(b: &mut Board) {
    for s in ALL {
        b.shop.reveal(s, false);
    }
}

fn hint(b: &Board) -> String {
    if b.message.timer > 0 {
        b.message.text.clone()
    } else {
        String::new()
    }
}

fn over(b: &Board) -> bool {
    b.dialog == Some(Dialog::GameOver)
}

/// remaster `SCALARS`, under the remaster's names.
fn scalars(b: &Board) -> [(&'static str, Value); 7] {
    [
        ("food_quality", json!(b.food_level)),
        ("food_capacity", json!(b.max_food)),
        ("weapon", json!(b.laser)),
        ("potion_armed", json!(b.potion_armed)),
        ("egg_pieces", json!(b.egg_count)),
        ("won", json!(b.level_complete)),
        ("over", json!(over(b))),
    ]
}

/// Every fish-like object, as the remaster's spawn record (kind names are the
/// remaster's: fish, breeder, oscar, ultra, penta, grubber, gekko).
fn creatures(b: &Board) -> Vec<Value> {
    let fish = |k: &str, f: &insaniquarium_sim::Fish| {
        json!({"kind": k, "stage": f.stage, "w": f.size(), "y": f.y, "vy": f.vy,
               "x": f.widget_x, "imp_v": f.vy_damp_timer})
    };
    let mut v: Vec<Value> = Vec::new();
    v.extend(b.guppies.iter().map(|f| fish("fish", f)));
    v.extend(b.breeders.iter().map(|f| fish("breeder", f)));
    v.extend(b.carnivores.iter().map(|f| fish("oscar", f)));
    v.extend(b.ultravores.iter().map(|f| fish("ultra", f)));
    v.extend(b.beetlemunchers.iter().map(|f| fish("gekko", f)));
    v.extend(
        b.starcatchers
            .iter()
            // No impulse timer on this creature (the remaster's record has
            // no `imp_v`).
            .map(|s| json!({"kind": "penta", "stage": s.stage, "w": Starcatcher::SIZE, "y": s.y, "vy": s.vy,
                "x": s.widget_x, "imp_v": null})),
    );
    v.extend(b.guppycrunchers.iter().map(|g| {
        json!({"kind": "grubber", "stage": g.stage, "w": Guppycruncher::SIZE, "y": g.y, "vy": g.vy,
            "x": g.widget_x, "imp_v": null})
    }));
    v
}

/// remaster `_buy_obs`: buy `s` and describe what changed.
fn buy_obs(b: &mut Board, s: usize) -> Value {
    let before = scalars(b);
    let had = creatures(b);
    let unl0 = unlocked(b);
    let money0 = b.money;
    let p = price(b, s);
    b.events.clear();
    let ok = matches!(b.purchase(ALL[s]), ClickResult::Bought(_));
    let mut changed = Map::new();
    for ((k, v0), (_, v)) in before.iter().zip(scalars(b)) {
        if *v0 != v {
            changed.insert((*k).into(), v);
        }
    }
    let spawned: Vec<Value> = creatures(b)
        .into_iter()
        .filter(|c| !had.contains(c))
        .collect();
    let newly: Vec<usize> = unlocked(b)
        .into_iter()
        .filter(|u| !unl0.contains(u))
        .collect();
    json!({
        "ok": ok, "price": p, "paid": money0 - b.money, "changed": changed,
        "spawned": spawned, "newly_unlocked": newly, "hint": hint(b),
        "events": events_json(&b.events),
    })
}

/// The remaster events a purchase stands for: "buy", then its sounds.
fn buy_events(b: &mut Board, s: usize) -> Vec<&'static str> {
    let n = b.sounds.len();
    let mut ev = Vec::new();
    if matches!(b.purchase(ALL[s]), ClickResult::Bought(_)) {
        ev.push("buy");
    }
    ev.extend(b.sounds[n..].iter().filter_map(|p| match p.sound {
        Sound::Grow => Some("snd_grow"),
        Sound::SplashBig => Some("splashbig"),
        _ => None,
    }));
    ev
}

/// The items level `tank`-`stage` sells (slot order), as the catalogue numbers
/// its buying tests.
fn sold(tank: i32, stage: i32) -> Vec<usize> {
    let shop = Shop::adventure(tank, stage);
    (0..SLOTS).filter(|&s| shop.position[s].is_some()).collect()
}

pub fn register(r: &mut Reg) {
    // --- layout and price tables ---
    for (n, tank) in (1385..).zip(1..=5) {
        r.run(n, move || {
            let mut o = Map::new();
            for stage in 1..=5 {
                let shop = Shop::adventure(tank, stage);
                for s in 0..SLOTS {
                    if let Some(p) = shop.position[s] {
                        o.insert(s.to_string(), json!(p));
                    }
                }
            }
            Value::Object(o)
        });
    }
    r.skip(1390, Skip::RemasterOnly, "tank 6");
    r.skip(1391, Skip::RemasterOnly, "difficulty levels");
    r.partial(1392, || {
        let mut o = Map::new();
        for tank in 1..=4 {
            let v: Vec<i32> = (1..=5)
                .map(|st| Shop::adventure(tank, st).price[Slot::EggPiece as usize])
                .collect();
            o.insert(tank.to_string(), json!(v));
        }
        // `_egg_scaled` at difficulty 0 (Original).
        let samples: Map<String, Value> = [150, 500, 750, 1000, 3000, 99999, 0, -5]
            .into_iter()
            .map(|p| (p.to_string(), json!(insaniquarium_sim::difficulty::Difficulty::Original.egg_price(p))))
            .collect();
        json!({"egg_price_by_tank_stage": o, "samples": samples})
    });
    r.skip_range(1393, 1395, Skip::RemasterOnly, "difficulty levels");
    let mut n = 1396;
    for tank in 1..=5 {
        for stage in 1..=5 {
            r.run(n, move || {
                let mut b = level(31, tank, stage);
                let start = json!({
                    "start_unlocked": unlocked(&b), "start_prices": prices(&b),
                    "start_available": avail(&b),
                });
                unlock_all(&mut b);
                let mut o = start;
                o["all_prices"] = prices(&b);
                o["all_available"] = json!(avail(&b));
                o["money"] = json!(b.money);
                o["egg_pieces"] = json!(b.egg_count);
                o
            });
            n += 1;
        }
    }
    r.skip_range(1421, 1425, Skip::RemasterOnly, "tank 6");
    r.run(1426, || {
        let mut b = level(31, 1, 3);
        let c = Slot::Carnivore as usize;
        let (p0, a0) = (price(&b, c), available(&b, c));
        b.shop.reveal(Slot::Carnivore, false);
        json!([p0, a0, price(&b, c), available(&b, c)])
    });
    r.skip(1427, Skip::NotInPort, "Time Trial mode");
    r.skip(
        1428,
        Skip::NoEquivalent,
        "our Virtual Tank sells from its own store (vt_store), not the adventure shop",
    );
    r.skip_range(1429, 1433, Skip::NotInPort, "Challenge mode");
    r.run(1434, || {
        let mut o = Map::new();
        type Set = fn(&mut Board, bool);
        let cases: [(&str, Slot, i32, Set); 5] = [
            ("food_quality", Slot::FoodQuality, 2, |b, at| {
                b.food_level = if at { 2 } else { 1 }
            }),
            ("food_capacity", Slot::FoodQuantity, 1, |b, at| {
                b.max_food = if at { 9 } else { 8 }
            }),
            ("weapon", Slot::Weapon, 1, |b, at| {
                b.laser = if at { 12 } else { 11 }
            }),
            ("potion_armed", Slot::StarPotion, 2, |b, at| {
                b.potion_armed = at
            }),
            ("egg_pieces", Slot::EggPiece, 1, |b, at| {
                b.egg_count = if at { 4 } else { 3 }
            }),
        ];
        for (name, slot, tank, set) in cases {
            let mut b = level(31, tank, 3);
            unlock_all(&mut b);
            set(&mut b, false);
            let below = available(&b, slot as usize);
            set(&mut b, true);
            let at = available(&b, slot as usize);
            o.insert(name.into(), json!([below, at, price(&b, slot as usize)]));
        }
        Value::Object(o)
    });

    // --- buying every item of every level ---
    let mut n = 1435;
    for tank in 1..=5 {
        for stage in 1..=5 {
            let items = sold(tank, stage);
            for &s in &items {
                r.partial(n, move || {
                    let mut b = level(31, tank, stage);
                    b.shop.reveal(ALL[s], false);
                    b.money = 500_000;
                    buy_obs(&mut b, s)
                });
                n += 1;
            }
            r.partial(n, move || {
                let mut b = level(31, tank, stage);
                unlock_all(&mut b);
                b.money = 500_000;
                b.events.clear();
                // Remaster actions 12-15 have no item here at all.
                let refused: Vec<usize> = (0..16)
                    .filter(|a| !items.contains(a))
                    .filter(|&a| {
                        a >= SLOTS || !matches!(b.purchase(ALL[a]), ClickResult::Bought(_))
                    })
                    .collect();
                json!({"refused": refused, "events": b.events.len()})
            });
            n += 1;
        }
    }
    r.skip_range(n, 1625, Skip::RemasterOnly, "tank 6");
    for (n, (s, tank, stage)) in (1626..).zip([
        (0, 1, 3),
        (1, 4, 2),
        (2, 1, 3),
        (3, 1, 3),
        (4, 1, 3),
        (5, 2, 2),
        (6, 2, 2),
        (7, 3, 2),
        (8, 3, 2),
        (9, 4, 2),
        (10, 1, 3),
        (11, 1, 3),
    ]) {
        r.run(n, move || {
            let mut b = level(31, tank, stage);
            unlock_all(&mut b);
            let p = price(&b, s);
            b.money = p - 1;
            let nsounds = b.sounds.len();
            let ok1 = matches!(b.purchase(ALL[s]), ClickResult::Bought(_));
            let short = json!([ok1, b.sounds.len() - nsounds]);
            b.money = p;
            let ok2 = matches!(b.purchase(ALL[s]), ClickResult::Bought(_));
            json!({"price": p, "short": short, "exact": [ok2, b.money]})
        });
    }
    r.skip_range(1638, 1640, Skip::RemasterOnly, "tank-6 items 12-14");

    // --- buying: special cases ---
    r.run(1641, || {
        let mut b = level(31, 1, 1);
        b.money = 99;
        let ok = matches!(b.purchase(Slot::Guppy), ClickResult::Bought(_));
        let h1 = json!([ok, b.message.text, b.message.timer]);
        let mut b2 = level(31, 1, 2);
        b2.money = 99;
        b2.purchase(Slot::Guppy);
        json!({"tutorial": h1, "other_level_hint": b2.message.text})
    });
    r.run(1642, || {
        let mut b = level(31, 1, 3);
        b.money = 50;
        let mut c = Coin::new(100, 100, DIAMOND);
        c.collect();
        b.coins.push(c);
        let ok = matches!(b.purchase(Slot::Guppy), ClickResult::Bought(_));
        json!({"ok": ok, "money": b.money, "pending": b.pending_coin_value(), "fish": b.guppies.len()})
    });
    // Through the player's input path (Input::Buy), as a click on the bar.
    r.run(1643, || {
        let mut o = Map::new();
        for flag in ["won", "over"] {
            let mut b = level(31, 1, 3);
            unlock_all(&mut b);
            b.money = 500_000;
            if flag == "won" {
                b.level_complete = true;
            } else {
                b.dialog = Some(Dialog::GameOver);
            }
            let r: Vec<bool> = [0, 2, 3, 4, 10, 11]
                .iter()
                .map(|&s| {
                    let m = b.money;
                    b.apply_inputs(&[Input::Buy(ALL[s])]);
                    b.money != m
                })
                .collect();
            o.insert(flag.into(), json!(r));
        }
        Value::Object(o)
    });
    r.run(1644, || {
        let mut b = level(31, 1, 3);
        unlock_all(&mut b);
        b.money = 500_000;
        let v: Vec<Value> = (0..4)
            .map(|_| {
                let ok = matches!(b.purchase(Slot::FoodQuality), ClickResult::Bought(_));
                json!([ok, b.food_level, b.money])
            })
            .collect();
        json!(v)
    });
    r.run(1645, || {
        let mut b = level(31, 1, 3);
        unlock_all(&mut b);
        b.money = 500_000;
        b.purchase(Slot::FoodQuantity);
        let first = json!([b.max_food, b.message.text]);
        b.message.text.clear();
        let mut n = 1;
        while matches!(b.purchase(Slot::FoodQuantity), ClickResult::Bought(_)) && n < 50 {
            n += 1;
        }
        json!({"first": first, "upgrades": n, "capacity": b.max_food,
               "spent": 500_000 - b.money, "later_hint": b.message.text})
    });
    r.run(1646, || {
        let mut b = level(31, 1, 3);
        unlock_all(&mut b);
        b.money = 500_000;
        let mut hints = Vec::new();
        let mut n = 0;
        while matches!(b.purchase(Slot::Weapon), ClickResult::Bought(_)) && n < 50 {
            n += 1;
            hints.push(json!([b.laser, b.message.text]));
            b.message.text.clear();
        }
        json!({"upgrades": n, "spent": 500_000 - b.money,
               "last": hints.last(), "first": hints.first()})
    });
    r.run(1647, || {
        let mut o = Map::new();
        for st in [2, 4] {
            let mut b = level(31, 2, st);
            unlock_all(&mut b);
            b.money = 5000;
            let buy =
                |b: &mut Board| matches!(b.purchase(Slot::StarPotion), ClickResult::Bought(_));
            let r1 = buy(&mut b);
            let h = json!([b.message.text, b.message.timer, b.potion_hint_shown]);
            let r2 = buy(&mut b);
            b.potion_armed = false;
            b.message.text.clear();
            let r3 = buy(&mut b);
            o.insert(
                st.to_string(),
                json!({"results": [r1, r2, r3], "first_hint": h,
                       "second_hint": b.message.text, "money": b.money}),
            );
        }
        Value::Object(o)
    });
    r.partial(1648, || {
        let mut o = Map::new();
        for (s, tank, stage) in [
            (0, 1, 3),
            (2, 1, 3),
            (3, 1, 3),
            (10, 1, 3),
            (11, 1, 3),
            (4, 1, 3),
            (1, 4, 2),
            (5, 2, 2),
            (6, 2, 2),
            (7, 3, 2),
            (8, 3, 2),
            (9, 4, 2),
        ] {
            let mut b = level(31, tank, stage);
            unlock_all(&mut b);
            b.money = 500_000;
            o.insert(s.to_string(), json!(buy_events(&mut b, s)));
        }
        Value::Object(o)
    });
    r.run(1649, || {
        let v: Vec<Value> = (1..=5)
            .map(|s| {
                let mut b = bare(s, 1, 1);
                b.add_random_guppy();
                let f = &b.guppies[0];
                json!([
                    f.widget_x,
                    f.widget_y,
                    f.vy,
                    f.vy_damp_timer,
                    f.stage,
                    "fish",
                    f.facing,
                    f.divisor
                ])
            })
            .collect();
        json!(v)
    });
    r.skip(1650, Skip::RemasterOnly, "wide (1120 px) tank");
    r.skip(1651, Skip::NotInPort, "Challenge mode");
    for (n, tank) in (1652..).zip(1..=4) {
        r.run(n, move || {
            let mut b = level(31, tank, 1);
            b.shop.reveal(Slot::EggPiece, false);
            let p = price(&b, Slot::EggPiece as usize);
            b.money = p * 3 + 7;
            let steps: Vec<Value> = (0..4)
                .map(|_| {
                    let won = b.level_complete;
                    let ok = matches!(b.purchase(Slot::EggPiece), ClickResult::Bought(_));
                    let ev: Vec<&str> = match (ok, !won && b.level_complete) {
                        (true, true) => vec!["won", "buy"],
                        (true, false) => vec!["buy"],
                        _ => vec![],
                    };
                    json!([
                        ok,
                        b.egg_count,
                        b.level_complete,
                        b.money,
                        ev,
                        b.message.text
                    ])
                })
                .collect();
            json!({"price": p, "steps": steps})
        });
    }
    r.skip(1656, Skip::RemasterOnly, "tank 6");
    r.partial(1657, || {
        let mut b = level(31, 5, 1);
        let e = Slot::EggPiece as usize;
        let locked = json!([
            price(&b, e),
            matches!(b.purchase(Slot::EggPiece), ClickResult::Bought(_))
        ]);
        // Kill Cyrax with one laser click.
        let mut boss = Alien::new(200, 150, 21, &mut b.rng);
        (boss.warp, boss.cooldown, boss.health) = (0, 0, 1.0);
        b.boss = Some(boss);
        b.click(280, 230);
        b.events.clear();
        let p = price(&b, e);
        let ok = matches!(b.purchase(Slot::EggPiece), ClickResult::Bought(_));
        json!({"locked": locked, "price": p, "ok": ok, "egg_pieces": b.egg_count,
               "won": b.level_complete, "money": b.money, "events": ev_types(&b.events)})
    });
    // Winning = buying the last egg piece (here free), which banks the coins in
    // flight (Board::purchase).
    r.partial(1658, || {
        let win = |money: i32, coins: &[(i32, bool)]| {
            let mut b = bare(1, 1, 1);
            b.money = money;
            for &(k, collected) in coins {
                let mut c = Coin::new(100, 100, k);
                if collected {
                    c.collect();
                }
                b.coins.push(c);
            }
            // remaster `_complete_level`.
            b.complete_level();
            b
        };
        let b = win(1000, &[(DIAMOND, true), (1, true), (6, false)]);
        let b2 = win(9_999_995, &[(DIAMOND, true)]);
        json!({"money": b.money, "won": b.level_complete, "capped": b2.money,
               "events": ev_types(&b.events)})
    });
    r.partial(1659, || {
        let mut b = level(31, 1, 1);
        b.shop.reveal(Slot::EggPiece, false);
        b.money = 5000;
        b.purchase(Slot::EggPiece);
        let first = json!([b.message.text, b.message.timer]);
        b.message.text.clear();
        b.message.timer = 0;
        b.purchase(Slot::EggPiece);
        let shown: Vec<usize> = (0..b.hints.len()).filter(|&i| b.hints[i]).collect();
        json!({"first": first, "second": b.message.text, "shown": shown})
    });

    // --- game over ---
    r.skip(
        1660,
        Skip::NoEquivalent,
        "remaster has_fish helper; the no-fish game over is covered by 1661-1662",
    );
    r.partial(1661, || {
        let mut b = bare(3, 1, 3);
        fish(&mut b, 240, 190, 0);
        alien(&mut b, 1, 200, 150, false);
        b.update();
        b.update();
        json!({"over": over(&b), "tick": b.tick, "events": ev_types(&b.events)})
    });
    r.partial(1662, || {
        let mut b = bare(3, 2, 4);
        fish(&mut b, 300, 250, 0);
        let id = b.next_missile_id;
        b.next_missile_id += 1;
        let m = Missile::new_missile(290, 240, id, &mut b.global_rng);
        b.missiles.push(m);
        b.guppies[0].missile = Some(id);
        b.events.clear();
        let mut n = 0;
        while !over(&b) && n < 50 {
            b.update();
            n += 1;
        }
        json!({"ticks": n, "over": over(&b), "events": ev_types(&b.events)})
    });
    r.partial(1663, || {
        let mut b = bare(3, 1, 1);
        b.virtual_mode = true;
        for _ in 0..5 {
            b.update();
        }
        json!({"over": over(&b), "tick": b.tick})
    });
    r.partial(1664, || {
        let mut b = bare(3, 5, 1);
        b.update();
        let before = over(&b);
        b.boss = Some(Alien::new(200, 150, 21, &mut b.rng));
        b.update();
        json!({"no_boss_yet": before, "boss_no_pets": over(&b), "events": ev_types(&b.events)})
    });
    r.skip_range(
        1665,
        1666,
        Skip::NoEquivalent,
        "remaster event queue (take_events); our sim reports sounds, not events",
    );
}
