//! t_30 areas pets/click, pets/abilities, pets/fighters, pets/helpers and
//! pets/aliens: the fish-shaped pets, stepped on a bare board.

use super::*;
use crate::reg::Skip;
use insaniquarium_sim::board::ClickResult;
use insaniquarium_sim::fish::DeadFish;
use insaniquarium_sim::food::Food;

/// A click on the tank that a pet took (Amp's or Walter's widget swallows it); any
/// other click falls through to the tank and drops food.
/// The remaster's "reserve 0" fish: our guppies die at hunger 0, so the nearest live
/// starving value, held before each tick (guppies update before the pets).
const STARVING: i32 = 2;

fn pet_click(b: &mut Board, x: i32, y: i32) -> bool {
    b.click(x, y) == ClickResult::Ignored
}

/// Clicks are applied outside a step: clear the sound list first to read its events.
fn click_events(b: &mut Board, x: i32, y: i32) -> (bool, Vec<&'static str>) {
    b.sounds.clear();
    b.punch_marks.clear();
    let r = pet_click(b, x, y);
    (r, events(b))
}

fn glove(f: &Fish) -> (i32, i32) {
    f.glove
        .map_or((0, 0), |g| (if g.right { 1 } else { -1 }, g.life))
}

fn click(r: &mut Reg) {
    r.run(938, || {
        let mut b = lab(14, 1);
        let i = pet_at(&mut b, 16, 200, 200);
        add_fish(&mut b, 400, 200);
        let res = pet_click(&mut b, 210, 210);
        let f = &b.fish_pets[i];
        json!([
            res,
            f.clicks,
            f.coin_timer,
            f.coin_interval,
            b.guppies.len()
        ])
    });
    r.run(939, || {
        let mut b = lab(14, 1);
        let i = pet_at(&mut b, 16, 200, 200);
        let log = watch(&mut b, 2750, |_| {});
        let f = &b.fish_pets[i];
        json!([log, f.coin_timer, f.coin_interval])
    });
    r.run(940, || {
        let mut b = lab(14, 1);
        let i = pet_at(&mut b, 16, 200, 200);
        b.fish_pets[i].coin_timer = 3000;
        for k in 0..3 {
            add_fish(&mut b, 300 + 50 * k, 150 + 20 * k);
        }
        let big = Fish::new_carnivore(100, 100, &mut b.rng);
        b.carnivores.push(big);
        let (_, e1) = click_events(&mut b, 210, 210);
        let c1 = b.fish_pets[i].clicks;
        let r2 = pet_click(&mut b, 359, 279);
        let c2 = b.fish_pets[i].clicks;
        let (r3, e3) = click_events(&mut b, 210, 210);
        let coins: Vec<Value> = b
            .coins
            .iter()
            .map(|c| json!([c.kind, c.widget_x, c.widget_y]))
            .collect();
        let f = &b.fish_pets[i];
        json!({"clicks": [[c1, e1], r2, c2, r3], "coins": coins, "dead": b.dead_fish.len(),
            "fish": b.guppies.len() + b.carnivores.len(), "events": e3, "confirm": f.clicks,
            "drop_cnt": f.coin_timer, "drop_thr": f.coin_interval})
    });
    r.run(941, || {
        let mut b = lab(14, 1);
        let i = pet_at(&mut b, 16, 200, 200);
        b.fish_pets[i].coin_timer = 3000;
        b.fish_pets[i].clicks = 2;
        for k in 0..50 {
            add_fish(&mut b, 20 + 10 * k, 120);
        }
        pet_click(&mut b, 300, 240);
        let g = b.guppies.first();
        json!({"coins": b.coins.len(), "dead": b.dead_fish.len(), "fish": b.guppies.len(),
            "new_guppy": g.map(|g| json!([g.widget_x, g.widget_y, g.vy, g.vy_damp_timer]))})
    });
    r.skip(
        942,
        Skip::RemasterOnly,
        "the remaster's immortal-fish QA cheat",
    );
    r.run(943, || {
        let mut b = lab(14, 1);
        let i = pet_at(&mut b, 16, 200, 200);
        b.fish_pets[i].coin_timer = 3000;
        let v = pet_at(&mut b, 6, 400, 300);
        pet_at(&mut b, 0, 100, 0);
        let (vx, vy) = (b.fish_pets[v].widget_x + 10, b.fish_pets[v].widget_y + 10);
        let res: Vec<bool> = [(199, 210), (360, 210), (210, 280), (vx, vy), (110, 380)]
            .into_iter()
            .map(|(x, y)| pet_click(&mut b, x, y))
            .collect();
        json!([res, b.fish_pets[i].clicks])
    });
    r.run(944, || {
        let mut b = lab(15, 1);
        let i = pet_at(&mut b, 23, 300, 200);
        let (mut log, mut punches) = (Vec::new(), 0);
        for _ in 0..5 {
            let (wx, wy) = (b.fish_pets[i].widget_x, b.fish_pets[i].widget_y);
            let (res, evs) = click_events(&mut b, wx + 5, wy + 5);
            punches += evs.iter().filter(|e| **e == "punch").count();
            let f = &b.fish_pets[i];
            let (dir, life) = glove(f);
            log.push(json!([res, f.punches, f.eat_timer, f.tired, f.tired == 0, dir, life]));
            let mut n = 0;
            while n < 300 {
                let f = &b.fish_pets[i];
                if f.eat_timer == 0 && f.glove.is_none() && f.turn_timer == 0 {
                    break;
                }
                punches += step(&mut b).iter().filter(|e| **e == "punch").count();
                n += 1;
            }
            log.push(json!(n));
        }
        let (wx, wy) = (b.fish_pets[i].widget_x, b.fish_pets[i].widget_y);
        pet_click(&mut b, wx + 5, wy + 5);
        let mut n2 = 0;
        while b.fish_pets[i].tired != 0 && n2 < 1000 {
            step(&mut b);
            n2 += 1;
        }
        json!({"log": log, "punch_events": punches, "ticks_to_wake": n2, "cool": b.fish_pets[i].tired})
    });
    r.run(945, || {
        let mut o = Vec::new();
        for vx in [-1.0, 1.0] {
            let mut b = lab(15, 1);
            let i = pet_at(&mut b, 23, 300, 200);
            b.fish_pets[i].vx = vx;
            b.fish_pets[i].facing = vx;
            pet_click(&mut b, 310, 210);
            let g = b.fish_pets[i].glove;
            o.push(g.map_or(json!(null), |g| {
                json!([if g.right { 1 } else { -1 }, g.widget_x, g.widget_y])
            }));
        }
        json!(o)
    });
    r.run(946, || {
        let mut b = lab(15, 5);
        let i = pet_at(&mut b, 23, 300, 200);
        let res = pet_click(&mut b, 310, 210);
        let f = &b.fish_pets[i];
        json!([res, f.punches, f.eat_timer, f.glove.is_some()])
    });
}

/// The first new pellet's fields (remaster keys category/launch/nutrition), read when
/// it appears: our guppies swim and eat, the remaster's stay put.
fn food_obs(f: &Food) -> Value {
    // `blocked`: the remaster's ticks until edible.
    json!({"category": f.kind, "launch": f.motion, "nutrition": f.level, "vx": f.vx, "vy": f.vy,
        "blocked": f.delay})
}

/// Steps until a pellet appears (at most n ticks), holding guppy 0's hunger at `h`.
fn first_food(b: &mut Board, n: u32, h: i32) -> (Vec<Value>, Option<Value>) {
    let mut log = Vec::new();
    let mut food = None;
    for _ in 0..n {
        let nf = b.foods.len();
        log.extend(watch(b, 1, |b| b.guppies[0].hunger = h));
        if food.is_none() && b.foods.len() > nf {
            food = Some(food_obs(&b.foods[nf]));
        }
    }
    (log, food)
}

fn abilities(r: &mut Reg) {
    r.run(947, || {
        let mut b = lab(16, 1);
        let i = pet_at(&mut b, 3, 300, 200);
        let log = watch(&mut b, 1000, |_| {});
        let f = &b.fish_pets[i];
        json!({"log": log, "drop_thr": f.coin_interval, "drop_cnt": f.coin_timer})
    });
    r.run(948, || {
        let mut o = serde_json::Map::new();
        for n in [0, 4, 5, 9, 10, 30] {
            let mut b = lab(16, 1);
            let i = pet_at(&mut b, 3, 300, 200);
            for _ in 0..n {
                add_fish(&mut b, 100, 100);
            }
            let f = &mut b.fish_pets[i];
            f.coin_timer = f.coin_interval - 1;
            // The remaster runs the ability alone: Prego hasn't moved, so
            // the offset is from his spot before the tick.
            let (wx, wy) = (f.widget_x, f.widget_y);
            step(&mut b);
            let f = &b.fish_pets[i];
            let baby = b.guppies.get(n).map(|g| (g.widget_x - wx, g.widget_y - wy));
            let (dx, dy) = baby.unwrap_or((0, 0));
            o.insert(
                n.to_string(),
                json!([f.coin_interval, f.coin_timer, dx, dy]),
            );
        }
        Value::Object(o)
    });
    r.partial(949, || {
        let mut b = lab(17, 1);
        pet_at(&mut b, 4, 300, 200);
        add_fish(&mut b, 100, 300);
        // Only the pets update (t30::step), so Zorf sees this hunger.
        let (log, food) = first_food(&mut b, 230, 100);
        let mut o = json!({"log": log});
        if let Some(f) = food {
            for k in ["nutrition", "vx", "vy", "blocked"] {
                o[k] = f[k].clone();
            }
        }
        o
    });
    r.run(950, || {
        let mut b = lab(17, 1);
        let i = pet_at(&mut b, 4, 300, 200);
        add_fish(&mut b, 100, 300);
        // Only the pets update (t30::step), so Zorf sees these hungers.
        watch(&mut b, 200, |b| b.guppies[0].hunger = 300);
        let log2 = watch(&mut b, 1, |b| b.guppies[0].hunger = 299);
        json!([b.fish_pets[i].coin_timer, log2])
    });
    r.partial(951, || {
        let mut o = Vec::new();
        for vx in [-0.5, 0.0, 0.5] {
            let mut b = lab(17, 1);
            let i = pet_at(&mut b, 4, 300, 200);
            let g = add_fish(&mut b, 100, 300);
            // The remaster's starving fish (reserve 0); ours would die at 0.
            b.guppies[g].hunger = STARVING;
            b.fish_pets[i].vx = vx;
            b.fish_pets[i].coin_timer = 64;
            step(&mut b);
            let f = b.foods.first();
            o.push(json!([
                f.map(|f| f.motion),
                f.map(|f| f.vx),
                b.fish_pets[i].coin_timer
            ]));
        }
        let mut kinds = serde_json::Map::new();
        for kind in ["fish", "breeder", "t6bub", "oscar", "ultra"] {
            let mut b = lab(17, 1);
            let i = pet_at(&mut b, 4, 300, 200);
            // remaster: a tank-6 Bubblefin.
            let bubblefin = (kind == "t6bub")
                .then(|| b.t6_make(insaniquarium_sim::tank6::Kind::Bubblefin, 100, 300, false));
            let rng = &mut b.rng;
            let (list, f) = match kind {
                "t6bub" => (&mut b.guppies, bubblefin.unwrap()),
                "fish" => (&mut b.guppies, Fish::new(100, 300, rng)),
                "breeder" => (&mut b.breeders, Fish::new_breeder(100, 300, rng)),
                "oscar" => (&mut b.carnivores, Fish::new_carnivore(100, 300, rng)),
                _ => (&mut b.ultravores, Fish::new_ultravore(100, 300, rng)),
            };
            list.push(f);
            list[0].hunger = STARVING;
            b.fish_pets[i].coin_timer = 64;
            step(&mut b);
            kinds.insert(kind.into(), json!(b.foods.len()));
        }
        json!([o, kinds])
    });
    r.run(952, || {
        let mut b = lab(18, 1);
        pet_at(&mut b, 6, 300, 200);
        json!(watch(&mut b, 500, |_| {}))
    });
    r.run(953, || {
        let mut b = lab(19, 1);
        let i = pet_at(&mut b, 8, 300, 200);
        let mut log = watch(&mut b, 1300, |_| {});
        // The remaster's watch updates only the pet, so its note keeps its
        // spawn y; ours rise. Compare the spawn y with the pet's y at the end.
        let note = b.notes.last().map(|c| (c.kind, c.widget_y));
        log.extend(watch(&mut b, 100, |_| {}));
        let (kind, dy) = note.map_or((-1, 0), |(k, y)| (k, y - b.fish_pets[i].widget_y));
        json!({"log": log, "note_kind": kind, "note_dy": dy})
    });
    r.run(954, || {
        let mut b = lab(20, 1);
        let i = pet_at(&mut b, 11, 300, 200);
        let thr = b.fish_pets[i].coin_interval;
        let log = watch(&mut b, 1400, |_| {});
        json!({"thr": thr, "log": log})
    });
    r.partial(955, || {
        let mut b = lab(21, 1);
        let i = pet_at(&mut b, 21, 300, 200);
        let thr = b.fish_pets[i].coin_interval;
        let mut log = Vec::new();
        let mut food = json!(null);
        for _ in 0..thr + 5 {
            let nf = b.foods.len();
            log.extend(watch(&mut b, 1, |_| {}));
            if food.is_null() && b.foods.len() > nf {
                food = food_obs(&b.foods[nf]);
                food["special"] = json!(b.foods[nf].special);
            }
        }
        json!({"thr": thr, "log": log, "food": food})
    });
    r.partial(956, || {
        let mut b = lab(22, 1);
        pet_at(&mut b, 13, 300, 200);
        b.shop.unlock_at_creation();
        let log = watch(&mut b, 260, |_| {});
        // The remaster's `unlocked` set (C21): every slot, bay or not.
        let unlocked = b.shop.unlocked_slots();
        json!({"log": log, "unlocked": unlocked, "done": b.blip_done})
    });
    r.run(957, || {
        let mut b = lab(22, 5);
        pet_at(&mut b, 13, 300, 200);
        b.level_ticks = 300;
        let l1 = watch(&mut b, 5, |_| {});
        let mut b2 = lab(22, 1);
        b2.shop.unlock_at_creation();
        let j = pet_at(&mut b2, 13, 300, 200);
        // The remaster's `c230` flag: set by a Presto change.
        b2.fish_pets[j].changed = true;
        b2.level_ticks = 300;
        let l2 = watch(&mut b2, 25, |_| {});
        let n = b2.shop.unlocked_slots().len();
        json!([l1, l2, b2.fish_pets[j].puff, n])
    });
    for (k, id) in [10, 19, 12, 2, 18, 15, 9].into_iter().enumerate() {
        r.run(958 + k as u32, move || {
            let mut b = lab(23, 1);
            let i = pet_at(&mut b, id, 300, 200);
            let log = watch(&mut b, 400, |_| {});
            json!([log, b.fish_pets[i].coin_timer, b.money])
        });
    }
    for (k, id) in [3, 4, 6, 8, 11, 16, 21, 13].into_iter().enumerate() {
        r.run(965 + k as u32, move || {
            let mut b = lab(24, 5);
            let i = pet_at(&mut b, id, 300, 200);
            let g = add_fish(&mut b, 100, 300);
            b.guppies[g].hunger = STARVING;
            b.tick = 500;
            let f = &mut b.fish_pets[i];
            f.coin_timer = f.coin_interval - 2;
            let log = watch(&mut b, 6, |_| {});
            json!([log, b.fish_pets[i].coin_timer])
        });
    }
    r.run(973, || {
        let mut b = lab(25, 1);
        let i = pet_at(&mut b, 20, 300, 200);
        let mut log = Vec::new();
        for _ in 0..3 {
            let (wx, wy) = (b.fish_pets[i].widget_x, b.fish_pets[i].widget_y);
            let f = Food::new_pellet(wx + 20, wy + 30, 0, &mut b.rng);
            b.foods.push(f);
            let mut n = 0;
            while !b.foods.is_empty() && n < 400 {
                step(&mut b);
                n += 1;
            }
            let f = &b.fish_pets[i];
            log.push(json!([n, f.count_240, f.timer_23c, ncoins(&b)]));
        }
        json!({"log": log, "coin_kind": b.coins.first().map(|c| c.kind)})
    });
    r.run(974, || {
        let mut b = lab(26, 1);
        let i = pet_at(&mut b, 22, 300, 200);
        alien(&mut b, 100, 100, 3);
        let (mut morph, mut shot) = (Vec::new(), -1);
        for k in 0..120 {
            step(&mut b);
            if k < 12 {
                morph.push(b.fish_pets[i].grow);
            }
            if shot < 0 && !b.missiles.is_empty() {
                shot = k + 1;
            }
        }
        b.aliens.clear();
        b.has_aliens = false;
        for _ in 0..4 {
            step(&mut b);
        }
        json!({"morph": morph, "shot_tick": shot, "missiles": b.missiles.len(),
            "mkind": b.missiles.first().map_or(-1, |m| m.kind), "morph_after": b.fish_pets[i].grow})
    });
}

fn fighters(r: &mut Reg) {
    for (ka, att) in [2, 7, 17].into_iter().enumerate() {
        for (kt, kind) in [1, 2, 3, 4, 5, 6, 7, 20].into_iter().enumerate() {
            r.run(975 + 8 * ka as u32 + kt as u32, move || {
                let mut b = lab(30, 1);
                alien(&mut b, 300, 280, kind);
                pet_at(&mut b, att, 340, 320);
                let hp0 = b.aliens[0].health;
                // The remaster reads the alien's HP after its removal too: once it is
                // gone, the HP before the step less that step's hits.
                let per_hit = match (att, kind) {
                    (17, 4 | 5) => 0.5,
                    (17, _) => 3.0,
                    (2, 4 | 5) => 0.25,
                    (2, _) => 1.0,
                    (_, 5) => 0.25,
                    (_, 4 | 6) => 0.5,
                    _ => 2.0,
                };
                let mut last = hp0;
                let mut tick = |b: &mut Board, evs: &mut Vec<&'static str>| {
                    let e = step(b);
                    last = b.aliens.first().map_or_else(
                        || last - per_hit * b.punch_marks.len() as f64,
                        |a| a.health,
                    );
                    evs.extend(e);
                    last
                };
                let mut evs = Vec::new();
                let d1 = hp0 - tick(&mut b, &mut evs);
                let mut hp5 = hp0 - d1;
                for _ in 0..4 {
                    hp5 = tick(&mut b, &mut evs);
                }
                let punches = evs.iter().filter(|e| **e == "itchy").count();
                evs.truncate(3);
                json!({"hp0": hp0, "dmg1": d1, "dmg5": hp0 - hp5, "alive": !b.aliens.is_empty(),
                    "coins": ncoins(&b), "punches": punches, "events": evs})
            });
        }
    }
    r.skip(
        999,
        Skip::NoEquivalent,
        "Itchy's seek helper; his charge and stabs are covered by T0975-T0982, T1024",
    );
    r.skip(
        1000,
        Skip::NoEquivalent,
        "Itchy's target helper; covered by T0975-T0982, T1024",
    );
    // Fish pets on tanks 1-4 take no final-boss input here: the boss is set for the record.
    r.run(1001, || {
        let mut o = Vec::new();
        for att in [2, 17] {
            let mut b = lab(30, 1);
            let a = alien(&mut b, 300, 280, 1);
            pet_at(&mut b, att, 340, 320);
            b.boss = Some(Alien::new(0, 0, 21, &mut b.rng));
            let evs = step(&mut b);
            let hp = b.aliens.get(a).map_or(0.0, |a| a.health);
            o.push(json!([hp, evs.iter().filter(|e| **e == "itchy").count()]));
        }
        json!(o)
    });
    r.run(1002, || {
        let mut b = lab(32, 1);
        alien(&mut b, 300, 280, 1);
        pet_at(&mut b, 17, 340, 320);
        b.aliens[0].health = 3.0;
        let evs = step(&mut b);
        let c = b.coins.first().map(|c| json!([c.widget_x, c.widget_y]));
        json!([b.aliens.is_empty(), c, evs, b.dead_aliens.len()])
    });
    r.partial(1003, || {
        use insaniquarium_sim::bilaterus::{BilOut, Bilaterus};
        let mut b = lab(33, 1);
        let mut out = BilOut::default();
        let bil = Bilaterus::new(240, 240, &mut b.rng, &mut out);
        b.bilaterus.push(bil);
        b.has_aliens = true;
        pet_at(&mut b, 17, 240, 240);
        let head_hp = |b: &Board| b.bilaterus.first().and_then(|k| k.head_a.as_ref()).map(|h| h.hp);
        let hp0 = head_hp(&b);
        let mut evs = step(&mut b);
        let hp1 = head_hp(&b);
        if let Some(h) = b.bilaterus.first_mut().and_then(|k| k.head_a.as_mut()) {
            h.hp = 2.0;
        }
        evs.extend(step(&mut b));
        let one = b.bilaterus.first().is_some_and(|k| k.one_head);
        let hp2 = head_hp(&b);
        if let Some(h) = b.bilaterus.first_mut().and_then(|k| k.head_a.as_mut()) {
            h.hp = 1.0;
        }
        evs.extend(step(&mut b));
        let c = b.coins.first().map(|c| json!([c.kind, c.widget_x, c.widget_y]));
        json!({"hp": [hp0, hp1, hp2], "one_head": one, "bil": b.bilaterus.len(), "coins": c, "events": evs})
    });
    r.skip(
        1004,
        Skip::NoEquivalent,
        "Gash's lunge flag (remaster c1c8) has no field here; head bites covered by T1003",
    );
    r.partial(1005, || {
        let mut b = lab(34, 1);
        let i = pet_at(&mut b, 17, 300, 200);
        add_fish(&mut b, 150, 250);
        let (mut hunt, mut eaten, mut evs) = (-1i64, -1i64, Vec::new());
        for _ in 0..4000 {
            // Our guppy lives: keep it fed so only Gash can take it.
            if let Some(g) = b.guppies.first_mut() {
                g.hunger = 500;
            }
            evs.extend(step(&mut b));
            let f = &b.fish_pets[i];
            if hunt < 0 && f.coin_timer > f.coin_interval {
                hunt = i64::from(b.tick);
            }
            if b.guppies.is_empty() {
                eaten = i64::from(b.tick);
                break;
            }
        }
        let tail = evs[evs.len().saturating_sub(3)..].to_vec();
        json!({"hunt": hunt, "eaten": eaten, "drop_cnt": b.fish_pets[i].coin_timer, "events": tail,
            "dead_fish": b.dead_fish.len()})
    });
    r.skip(
        1006,
        Skip::RemasterOnly,
        "mixes in the immortal-fish QA cheat and the lunge flag; Gash eating is covered by T1005",
    );
    r.run(1007, || {
        let mut b = lab(34, 1);
        let i = pet_at(&mut b, 17, 300, 200);
        add_fish(&mut b, 300, 200);
        b.fish_pets[i].coin_timer = 1570;
        step(&mut b);
        json!([b.guppies.is_empty(), b.guppies.len()])
    });
    r.skip(
        1008,
        Skip::NoEquivalent,
        "Gash's seek helper; his chase is covered by T1005, T1039",
    );
    r.skip(
        1009,
        Skip::NoEquivalent,
        "Gumbo's seek helper; covered by T1034",
    );
}

fn shelter_row(b: &Board, i: usize) -> Value {
    let f = &b.fish_pets[i];
    json!([i32::from(b.shelter.is_some()), f.blink, f.coin_timer])
}

fn helpers(r: &mut Reg) {
    r.run(1010, || {
        let mut b = lab(40, 1);
        let i = pet_at(&mut b, 9, 300, 200);
        let mut log = Vec::new();
        let run = |b: &mut Board, n| (0..n).for_each(|_| drop(step(b)));
        run(&mut b, 3);
        log.push(shelter_row(&b, i));
        alien(&mut b, 100, 100, 1);
        run(&mut b, 1);
        log.push(shelter_row(&b, i));
        run(&mut b, 10);
        log.push(shelter_row(&b, i));
        b.aliens.clear();
        b.has_aliens = false;
        run(&mut b, 1);
        log.push(shelter_row(&b, i));
        run(&mut b, 40);
        log.push(shelter_row(&b, i));
        json!(log)
    });
    r.skip(
        1011,
        Skip::NoEquivalent,
        "Wadsworth's refresh helper; his shelter timing is covered by T1010",
    );
    r.run(1012, || {
        let mut b = lab(40, 1);
        let i = pet_at(&mut b, 9, 300, 200);
        let g = add_fish(&mut b, 100, 100);
        let id = b.next_missile_id;
        b.next_missile_id += 1;
        let m = insaniquarium_sim::missile::Missile::new_missile(10, 10, id, &mut b.global_rng);
        b.missiles.push(m);
        b.guppies[g].missile = Some(id);
        step(&mut b);
        shelter_row(&b, i)
    });
    r.run(1013, || {
        let mut b = lab(41, 1);
        pet_at(&mut b, 18, 300, 200);
        let mut g = Fish::new(300, 200, &mut b.rng);
        g.stage = 2;
        b.dead_fish.push(DeadFish::from_fish(&g));
        let mut evs = step(&mut b);
        let touched = b.dead_fish.first().map_or(-1, |d| d.turn);
        let mut n = 0;
        // The remaster then runs `update_dead_fish` on the corpse alone.
        while b.guppies.is_empty() && n < 50 {
            b.sounds.clear();
            b.punch_marks.clear();
            b.update_dead_fish_only();
            evs.extend(events(&b));
            n += 1;
        }
        json!({"revive_after_touch": touched, "ticks": n,
            "stage": b.guppies.first().map_or(-1, |g| g.stage), "dead": b.dead_fish.len(), "events": evs})
    });
    r.run(1014, || {
        let mut o = Vec::new();
        for with_alien in [false, true] {
            let mut b = lab(41, 1);
            let i = pet_at(&mut b, 18, 100, 150);
            let g = Fish::new(400, 300, &mut b.rng);
            let mut d = DeadFish::from_fish(&g);
            (d.vx, d.vy) = (0.0, 0.0);
            b.dead_fish.push(d);
            if with_alien {
                alien(&mut b, 0, 0, 1);
            }
            let mut n = 0;
            let turn = |b: &Board| b.dead_fish.first().map_or(-1, |d| d.turn);
            while turn(&b) == 100 && n < 600 {
                step(&mut b);
                n += 1;
            }
            let f = &b.fish_pets[i];
            o.push(json!([n, turn(&b), f.widget_x, f.widget_y]));
        }
        json!(o)
    });
    r.skip(
        1015,
        Skip::NoEquivalent,
        "Angie's seek helper; her swim to a corpse is covered by T1014",
    );
    r.run(1016, || {
        let mut b = lab(41, 1);
        pet_at(&mut b, 18, 300, 200);
        let g = Fish::new(300, 200, &mut b.rng);
        let mut d = DeadFish::from_fish(&g);
        d.life = 95;
        b.dead_fish.push(d);
        step(&mut b);
        let turn = |b: &Board| b.dead_fish.first().map_or(-1, |d| d.turn);
        let rev0 = turn(&b);
        if let Some(d) = b.dead_fish.first_mut() {
            d.life = 96;
            d.kind = 6;
            (d.x, d.y) = (210.0, 110.0);
            (d.widget_x, d.widget_y) = (210, 110);
        }
        step(&mut b);
        let rev = turn(&b);
        json!([rev0 != 100, rev0, rev != 100, rev])
    });
    // A tossed coin is replaced by a new one: a marker on the original tells them apart.
    r.run(1017, || {
        let mut o = serde_json::Map::new();
        for k in [1, 2, 3, 4, 5, 6, 7, 8, 14, 15, 16, 17, 18, 20] {
            let mut b = lab(42, 1);
            pet_at(&mut b, 15, 300, 330);
            add_coin(&mut b, 304, 334, k);
            for c in b.coins.iter_mut().chain(&mut b.pearls).chain(&mut b.notes) {
                c.multiplier = 7;
            }
            step(&mut b);
            let cs = all_coins(&b);
            let row = cs.first().map_or(json!([false, -1, 0.0, false, 0]), |c| {
                let same = c.multiplier == 7;
                // The remaster gives only a tossed coin a `vy`.
                json!([!same, c.kind, if same { 0.0 } else { c.vy }, same, cs.len()])
            });
            o.insert(k.to_string(), row);
        }
        Value::Object(o)
    });
    r.partial(1018, || {
        let mut b = lab(42, 1);
        pet_at(&mut b, 15, 300, 330);
        let mut f = Food::new_pellet(320, 350, 0, &mut b.rng);
        f.level = 3;
        b.foods.push(f);
        step(&mut b);
        let r = b.fish_pets[0].engaged;
        let first = b.foods.first().map(|f| f.seq);
        let food = b.foods.first().map(|f| json!({"ix": f.widget_x, "iy": f.widget_y,
            "launch": if f.tossed { 1 } else { f.motion }, "nutrition": f.level, "vx": f.vx, "vy": f.vy, "category": f.kind, "blocked": f.delay}));
        // Nimbus again, on the tossed pellet: no target now.
        step(&mut b);
        let again = b.fish_pets[0].engaged;
        let same = b.foods.first().map(|f| f.seq) == first;
        json!({"r": r, "food": food, "again": again, "same_after_2nd": same})
    });
    r.run(1019, || {
        let mut b = lab(42, 1);
        pet_at(&mut b, 15, 300, 330);
        let p = Food::new_potion(100, 350, &mut b.rng);
        b.foods.push(p);
        step(&mut b);
        let untouched = !b.foods.iter().any(|f| f.tossed);
        let f = Food::new_pellet(320, 350, 0, &mut b.rng);
        b.foods.push(f);
        add_coin(&mut b, 310, 340, 1);
        step(&mut b);
        json!([untouched, b.coins.first().map(|c| c.kind), b.foods.len()])
    });
    r.skip(
        1020,
        Skip::NoEquivalent,
        "Nimbus's seek helper; his toss is covered by T1017-T1019, T1037",
    );
    r.skip(
        1021,
        Skip::NoEquivalent,
        "Nimbus's seek helper; covered by T1017-T1019, T1037",
    );
}

fn vs_aliens(r: &mut Reg) {
    // Partial: the remaster's swim mode and glow counter ("swim", "c248") have no
    // matching field.
    for id in 0..24 {
        r.partial(1022 + id as u32, move || {
            let mut b = lab(50, 1);
            let i = pet_at(&mut b, id, 300, 300);
            let walker = is_walker(id);
            if walker {
                b.pets[i].vx = 0.0;
            } else {
                b.fish_pets[i].vx = 0.0;
            }
            alien(&mut b, 200, 200, 3);
            add_coin(&mut b, 100, 300, 1);
            let g = add_fish(&mut b, 500, 150);
            let c0 = if walker { 0 } else { b.fish_pets[i].coin_timer };
            let mut kinds = serde_json::Map::new();
            for _ in 0..60 {
                if let Some(f) = b.guppies.get_mut(g) {
                    f.hunger = STARVING;
                }
                for e in step(&mut b) {
                    let n = kinds.get(e).and_then(Value::as_i64).unwrap_or(0);
                    kinds.insert(e.into(), json!(n + 1));
                }
            }
            let (wx, wy, moved, extra) = if walker {
                let p = &b.pets[i];
                (p.widget_x, p.widget_y, 0, json!({"c1b4": p.shell}))
            } else {
                let f = &b.fish_pets[i];
                let mut extra = match f.kind {
                    FishKind::Wadsworth => json!({"shelter_on": f.blink}),
                    FishKind::Stanley => json!({"morph": f.grow}),
                    _ => json!({}),
                };
                // The remaster's `c248` and swim speed level.
                extra["c248"] = json!(f.puff);
                extra["swim"] = json!(f.anim_frame);
                (f.widget_x, f.widget_y, f.coin_timer - c0, extra)
            };
            let cs = all_coins(&b);
            let mut o = json!({"alien_hp": b.aliens.first().map(|a| a.health), "pos": [wx, wy], "timer_moved": moved,
                "coin": [cs.first().map(|c| c.kind), cs.len()], "money": b.money,
                "shelter": i32::from(b.shelter.is_some()), "fish": b.guppies.len(), "food": b.foods.len(),
                "missiles": b.missiles.len(), "events": kinds});
            if extra.as_object().is_some_and(|m| !m.is_empty()) {
                o["extra"] = extra;
            }
            o
        });
    }
}

pub fn register(r: &mut Reg) {
    click(r);
    abilities(r);
    fighters(r);
    helpers(r);
    vs_aliens(r);
}
