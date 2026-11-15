//! t_10c_food: pellets, dropping food, eating, star potion, growth, shop
//! reveals, timed coin drops.

use super::a::buy;
use super::b::mouth_pellet;
use super::*;
use crate::reg::{Reg, Skip, ev_types, events_json};
use insaniquarium_sim::board::ClickResult;
use insaniquarium_sim::food::FoodStep;
use serde_json::{Map, Value, json};

/// Update a pellet until it is gone (max `cap` ticks); returns the tick count.
fn run_food(f: &mut Food, cap: u32) -> u32 {
    let mut n = 0;
    while n < cap {
        n += 1;
        if f.update() != FoodStep::Keep {
            break;
        }
    }
    n
}

/// A click that drops food at (x, y) (our click puts the pellet's corner 10 px up-left).
fn drop_at(b: &mut Board, x: i32, y: i32) -> bool {
    b.click(x + 10, y + 10) == ClickResult::FoodDropped
}

/// The guppy at `i` eats a pellet of `level` on the next board tick.
fn feed_board(b: &mut Board, i: usize, level: i32) {
    let f = &b.guppies[i];
    let mut p = Food::new_pellet(f.widget_x + 20, f.widget_y + 20, level, &mut b.rng);
    p.delay = 0;
    b.foods.push(p);
    b.update();
}

/// Eat one pellet of `level` with hunger `hunger` at the moment of eating (our
/// update drains 1 first) and the eater's stage; returns the fish and tank.
fn eat(stage: i32, hunger: i32, level: i32, tutorial: bool) -> (Fish, Tank) {
    let mut t = Tank::new(4);
    t.tutorial = tutorial;
    let mut f = t.guppy(200, 200, stage, hunger + 1);
    f.announces = tutorial;
    mouth_pellet(&mut t, &f, level);
    t.step(&mut f);
    (f, t)
}

fn bite(breeder: bool, off: (i32, i32)) -> &'static str {
    let mut t = Tank::new(4);
    let mut f = if breeder {
        let mut f = Fish::new_breeder(200, 200, &mut t.rng);
        f.hunger = 100;
        f
    } else {
        t.guppy(200, 200, 0, 100)
    };
    let dy = if breeder { 235 } else { 240 };
    let mut p = Food::new_pellet(240 - off.0, dy - off.1, 0, &mut t.rng);
    p.delay = 0;
    t.foods.push(p);
    t.step(&mut f);
    if t.foods.is_empty() {
        "eat"
    } else if f.eat_timer > 8 {
        "open"
    } else {
        "none"
    }
}

/// Slots newly shown on a board when its first guppy grows to `to_stage`.
fn growth_reveals(tank: i32, stage: i32, to_stage: i32) -> Vec<usize> {
    let mut b = quiet(1, tank, stage);
    b.shop.lock_all();
    let i = board_guppy(&mut b, 200, 200, to_stage - 1, 100);
    b.guppies[i].growth = 4;
    feed_board(&mut b, i, 0);
    assert_eq!(b.guppies[i].stage, to_stage);
    unlocked(&b)
}

/// The shop unlocks a new tank-`tank` stage-`stage` board makes for the
/// growth stages a fish reached (`stage_ups`, the remaster's
/// `growth_unlock`), from `new_board`'s `{0: true}`.
fn stage_up_unlocks(tank: i32, stage: i32, stage_ups: &[i32]) -> Vec<usize> {
    let mut b = quiet(4, tank, stage);
    b.shop.lock_all();
    b.shop.unlock_at_creation();
    for &s in stage_ups {
        b.stage_up_only(s);
    }
    unlocked(&b)
}

pub fn register(r: &mut Reg) {
    // ---- food pellets
    for (i, launch) in [0, 1, 2, 3].into_iter().enumerate() {
        // The ctor alone on a new board (`Board::new_food`, the remaster's
        // `new_food`). `special`/`landed` are Nimbus's tossed/risen flags,
        // `remove_cd` the fade countdown.
        r.run(336 + i as u32, move || {
            let mut b = empty(4, 1, 2);
            let f = b.new_food(120, 80, launch);
            assert_eq!(draws(4, &b.rng), 1);
            json!({"x": f.x, "y": f.y, "ix": f.widget_x, "iy": f.widget_y, "vx": f.vx, "vy": f.vy, "launch": f.motion,
                "category": f.kind, "nutrition": f.level, "blocked": f.delay, "anim_len": f.anim_speed, "consumed": f.carried,
                "id": f.seq, "w": Food::SIZE, "h": Food::SIZE, "special": i32::from(f.tossed), "landed": f.risen,
                "remove_cd": f.fade})
        });
    }
    r.run(340, || {
        let mut f = Food::new_pellet(200, 100, 0, &mut rng(4));
        let (mut n, mut landed) = (0, -1);
        loop {
            n += 1;
            let s = f.update_with(crate::reg::RULES.remaster);
            if landed < 0 && f.fade > 0 {
                landed = n;
            }
            if s != FoodStep::Keep || n > 1000 {
                break;
            }
        }
        json!({"landed_tick": landed, "gone_tick": n, "rest_y": f.y, "iy": f.widget_y, "py": f.prev.1})
    });
    // The pellet object alone (`Food::new`: edible after 20 ticks).
    r.run(341, || {
        let mut f = Food::new(200, 100, 0, &mut rng(4));
        let (mut wraps, mut blocked) = (Vec::new(), Vec::new());
        for i in 0..85 {
            f.update_with(crate::reg::RULES.remaster);
            if i < 22 {
                blocked.push(f.delay);
            }
            if f.anim == 0 {
                wraps.push(i + 1);
            }
        }
        json!({"anim_len": f.anim_speed, "anim_wraps_at": wraps, "blocked": blocked})
    });
    // The potion's burst draws are the board's (its food pass), so the
    // draws come from a board run; the pellet alone gives its last y.
    r.run(342, || {
        let mut b = empty(4, 1, 2);
        b.potion_armed = true;
        assert!(b.spawn_food(200, 380, 0));
        assert_eq!(b.foods[0].level, 3);
        let d0 = draws(4, &b.rng);
        let mut ticks = 0;
        while !b.foods.is_empty() && ticks < 100 {
            b.update_foods_only();
            ticks += 1;
        }
        let sparks = draws(4, &b.rng) - d0;
        let mut f = Food::new_pellet(200, 380, 3, &mut rng(4));
        let n = run_food(&mut f, 100);
        assert_eq!(n, ticks);
        json!({"ticks": ticks, "y": f.y, "rng_draws_for_sparkles": sparks})
    });
    r.run(343, || {
        let mut f = Food::new_potion(200, 395, &mut rng(4));
        f.delay = 0;
        let n = run_food(&mut f, 100);
        json!({"ticks": n, "y": f.y})
    });
    r.skip(344, Skip::NoEquivalent, "the remaster's special/consumed pellet flags; ours are Nimbus's tossed/risen (T0479-T0483 cover the rise) and the carried potion");
    for (i, launch) in [1, 2].into_iter().enumerate() {
        r.run(345 + i as u32, move || {
            let mut f = Food::new_thrown(300, 200, launch, &mut rng(4));
            let (mut trace, mut n) = (Vec::new(), 0);
            while n < 1000 {
                n += 1;
                let s = f.update();
                if n % 20 == 0 && n <= 100 {
                    trace.push(json!([f.x, f.y, f.vx, f.vy]));
                }
                if s != FoodStep::Keep {
                    break;
                }
            }
            json!({"trace": trace, "gone_tick": n, "final_x": f.x})
        });
    }
    r.run(347, || {
        let mut m = rng(4);
        let (mut l, mut rr) = (
            Food::new_thrown(25, 200, 1, &mut m),
            Food::new_thrown(548, 200, 2, &mut m),
        );
        for _ in 0..10 {
            l.update();
            rr.update();
        }
        json!([l.x, rr.x, l.widget_x, rr.widget_x])
    });

    // ---- dropping food (`Board::spawn_food`: the drop without the price)
    for (i, cap) in [1, 2, 3, 5, 10].into_iter().enumerate() {
        r.run(348 + i as u32, move || {
            let mut b = quiet(4, 1, 2);
            b.max_food = cap;
            let ok = (0..cap + 2)
                .filter(|&i| b.spawn_food(100 + i * 10, 100, 0))
                .count();
            assert_eq!(b.foods.len(), ok);
            json!({"accepted": ok, "hint": b.message.text, "money": b.money, "drop_events": b.events.len()})
        });
    }
    for (i, q) in [0, 1, 2].into_iter().enumerate() {
        r.run(353 + i as u32, move || {
            let mut b = quiet(4, 1, 2);
            b.food_level = q;
            b.spawn_food(150, 120, 7);
            let f = &b.foods[0];
            json!({"nutrition": f.level, "pos": [f.widget_x, f.widget_y], "blocked": f.delay,
                "event": events_json(&b.events)[0]})
        });
    }
    r.run(356, || {
        let mut b = quiet(4, 1, 2);
        b.max_food = 3;
        b.potion_armed = true;
        drop_at(&mut b, 150, 120);
        drop_at(&mut b, 170, 120);
        assert!(!b.potion_armed);
        json!([b.foods[0].level, b.foods[1].level])
    });
    r.run(357, || {
        let mut b = quiet(4, 1, 2);
        drop_at(&mut b, 150, 120);
        b.potion_armed = true;
        let ok = drop_at(&mut b, 170, 120);
        json!({"accepted": ok, "potion_armed": b.potion_armed})
    });
    r.run(358, || {
        let mut b = quiet(4, 1, 2);
        let thrown = Food::new_thrown(300, 200, 1, &mut b.rng);
        b.foods.push(thrown);
        let mut potion = Food::new_potion(300, 200, &mut b.rng);
        potion.delay = 0;
        b.foods.push(potion);
        let first = drop_at(&mut b, 150, 120);
        let second = drop_at(&mut b, 170, 120);
        json!({"first": first, "second": second, "in_water": b.foods.len()})
    });
    for (n, stage) in [(359, 1), (360, 2)] {
        r.run(n, move || {
            let mut b = quiet(4, 1, stage);
            b.spawn_food(150, 120, 0);
            b.spawn_food(170, 120, 0);
            let first = b.message.text.clone();
            b.message.text.clear();
            b.spawn_food(170, 120, 0);
            json!({"first_refusal": first, "second_refusal": b.message.text, "money": b.money})
        });
    }
    r.skip(
        361,
        Skip::NoEquivalent,
        "the Virtual Tank is its own board (virtual_board.rs), not a 1-1 mode",
    );
    r.run(362, || {
        let mut b = quiet(4, 1, 1);
        b.message.timer = 10;
        drop_at(&mut b, 150, 120);
        drop_at(&mut b, 170, 120);
        let during = b.message.text.clone();
        b.message.timer = 0;
        drop_at(&mut b, 170, 120);
        json!([during, b.message.text])
    });

    // ---- food seeking
    r.run(363, || {
        let p = |delay: i32, carried: bool, kind: i32| {
            let mut f = Food::new_pellet(0, 0, 0, &mut rng(1));
            (f.delay, f.carried, f.kind) = (delay, carried, kind);
            f
        };
        let mut o = Map::new();
        o.insert("normal".into(), json!(p(0, false, 0).edible_by(0, 100)));
        o.insert("blocked".into(), json!(p(3, false, 0).edible_by(0, 100)));
        o.insert("consumed".into(), json!(p(0, true, 0).edible_by(0, 100)));
        o.insert("category1".into(), json!(p(0, false, 1).edible_by(0, 100)));
        for st in [0, 2, 3] {
            for res in [107, 108] {
                o.insert(
                    format!("special_stage{st}_reserve{res}"),
                    json!(p(0, false, 2).edible_by(st, res)),
                );
            }
        }
        Value::Object(o)
    });
    r.skip(
        364,
        Skip::NoEquivalent,
        "target choice is Fish::find_food (crate-private); its effect shows in T0285",
    );
    r.skip(365, Skip::NoEquivalent, "mouth offset helper (Fish::seek_y, crate-private); exercised by the bite tests T0372, T0374");
    r.skip_range(366, 370, Skip::NoEquivalent, "steering helper _seek_food called directly; ours (Fish::steer_to) runs inside Fish::update, covered by T0285-T0287, T0376");

    // ---- eating
    // The bite check alone (`Fish::eat_test_only`, the remaster's `_eat_test`).
    r.partial(371, || {
        let mut t = Tank::new(4);
        let mut f = t.guppy(200, 200, 0, 100);
        mouth_pellet(&mut t, &f, 0);
        t.with_world(&[], |w, _| f.eat_test_only(w));
        assert!(t.foods.is_empty());
        json!({"reserve": f.hunger, "progress": f.growth, "eat_anim": f.eat_timer, "events": events_json(&t.events)})
    });
    let offsets = [
        (5, 10),
        (6, 10),
        (34, 10),
        (35, 10),
        (20, 0),
        (20, 1),
        (20, 34),
        (20, 35),
        (-10, 10),
        (-9, 10),
        (49, 10),
        (50, 10),
        (20, -5),
        (20, -4),
        (20, 39),
        (20, 40),
    ];
    r.run(372, move || {
        Value::Object(
            offsets
                .iter()
                .map(|&o| (format!("{},{}", o.0, o.1), json!(bite(false, o))))
                .collect(),
        )
    });
    r.run(373, || {
        let mut t = Tank::new(4);
        let mut f = t.guppy(200, 200, 0, 100);
        mouth_pellet(&mut t, &f, 0);
        t.foods[0].delay = 4;
        t.step(&mut f);
        json!({"food": t.foods.len(), "eat_anim": f.eat_timer})
    });
    let boffsets = [
        (0, 10),
        (1, 10),
        (39, 10),
        (40, 10),
        (20, 0),
        (20, 1),
        (20, 34),
        (20, 35),
        (-15, 10),
        (-14, 10),
        (54, 10),
        (55, 10),
        (20, -5),
        (20, -4),
        (20, 39),
        (20, 40),
    ];
    r.run(374, move || {
        Value::Object(
            boffsets
                .iter()
                .map(|&o| (format!("{},{}", o.0, o.1), json!(bite(true, o))))
                .collect(),
        )
    });
    // The Breeder's bite check alone (the remaster's `_breeder_eat_test`).
    r.run(375, || {
        let mut t = Tank::new(4);
        let mut f = Fish::new_breeder(200, 200, &mut t.rng);
        f.hunger = 100;
        mouth_pellet(&mut t, &f, 0);
        t.with_world(&[], |w, _| f.eat_test_only(w));
        let normal = json!({"reserve": f.hunger, "eat_anim": f.eat_timer, "progress": f.growth, "food": t.foods.len()});
        f.eat_timer = 0;
        let mut p = Food::new_potion(f.widget_x + 20, f.widget_y + 15, &mut t.rng);
        p.delay = 0;
        t.foods.push(p);
        t.with_world(&[], |w, _| f.eat_test_only(w));
        let special = json!({"eat_anim": f.eat_timer, "food": t.foods.len()});
        t.foods.clear();
        f.eat_timer = 0;
        mouth_pellet(&mut t, &f, 0);
        t.foods[0].delay = 3;
        t.with_world(&[], |w, _| f.eat_test_only(w));
        json!({"normal": normal, "special": special, "delayed": {"eat_anim": f.eat_timer, "food": t.foods.len()}})
    });
    r.partial(376, || {
        let mut t = Tank::new(4);
        let mut f = Fish::new_breeder(200, 200, &mut t.rng);
        (f.hunger, f.vx, f.vy, f.mode_timer) = (101, 0.0, 0.0, 3);
        mouth_pellet(&mut t, &f, 0);
        // The hunger step alone (the remaster calls `_seek_food`).
        let seeking = t.with_world(&[], |w, env| f.hunger_only(env, w));
        assert!(t.foods.is_empty());
        json!({"reserve": f.hunger, "vx": f.vx, "vy": f.vy, "seeking": seeking})
    });
    r.skip_range(377, 379, Skip::NoEquivalent, "the remaster feeds fish with hunger 700/1300 directly; ours only eat while hungry (< 500). Gains and caps: T0371, T0380, T0396-T0398");
    r.run(380, || {
        json!([-300, 0, 300].map(|h| eat(0, h, 0, true).0.hunger))
    });
    r.partial(381, || {
        let mut t = Tank::new(4);
        let mut f = Fish::new_breeder(200, 200, &mut t.rng);
        (f.hunger, f.growth_needed) = (101, 99);
        mouth_pellet(&mut t, &f, 3);
        t.step(&mut f);
        json!({"breeder": [f.hunger, f.growth]})
    });
    for (i, stage) in [0, 1, 2, 3].into_iter().enumerate() {
        // One meal alone (`Fish::feed_only`, the remaster's `_feed`); the
        // remaster's second guppy (400, 200) is the `+ 1` in `fish`.
        r.run(382 + i as u32, move || {
            let mut t = Tank::new(4);
            let mut f = t.guppy(200, 200, stage, 100);
            let other = t.guppy(400, 200, 0, 600);
            let mut p = Food::new_potion(0, 0, &mut rng(4));
            p.delay = 0;
            t.with_world(std::slice::from_ref(&other), |w, _| f.feed_only(&p, w));
            // A guppy-made nose carries `+0x240` (the remaster's `transformed`).
            let pets: Vec<Value> = t
                .potions
                .iter()
                .map(|n| json!(["fpet", pet_id(n.kind), n.x, n.y, n.count_240 > 0]))
                .collect();
            json!({"still_a_fish": !f.dead, "dead_flag": f.dead, "pets": pets, "reserve": f.hunger,
                "fish": 1 + usize::from(!f.dead)})
        });
    }
    r.run(386, || {
        let mut b = quiet(4, 1, 2);
        let i = board_guppy(&mut b, 200, 200, 0, 100);
        let f = &b.guppies[i];
        let mut p = Food::new_potion(f.widget_x + 20, f.widget_y + 20, &mut b.rng);
        p.delay = 0;
        b.foods.push(p);
        // The replacement as soon as it exists (the remaster checks right after the meal).
        for _ in 0..3 {
            b.update();
            if b.guppies.iter().any(|g| !g.dead && g.y < 100.0) {
                break;
            }
        }
        let n = b.guppies.iter().find(|g| !g.dead);
        json!({"new_fish": n.map(|g| json!(["fish", g.stage, g.y, g.vy_damp_timer > 0])), "money": b.money})
    });

    // ---- star potion
    for (i, stage) in [0, 1, 2, 3, 4].into_iter().enumerate() {
        r.run(387 + i as u32, move || {
            let mut t = Tank::new(4);
            let mut f = t.guppy(200, 200, stage, 500);
            f.growth = 1;
            // One meal alone (`Fish::feed_only`, the remaster's `_feed`).
            let potion = Food::new_pellet(0, 0, 3, &mut rng(4));
            let d0 = t.draws();
            t.with_world(&[], |w, _| f.feed_only(&potion, w));
            json!({"alive": !f.dead, "stage": f.stage, "progress": f.growth, "hint": t.message.text,
                "events": ev_types(&t.events), "draws": t.draws() - d0, "reserve": f.hunger,
                "potion_kills": t.potion_kills})
        });
    }
    r.skip(392, Skip::NoEquivalent, "potion helper called directly at hunger 1400; ours eat only below 500 (T0389-T0391 show the +1100 / 1400 cap)");
    for (n, stage) in [(393, 1), (394, 2), (395, 3)] {
        r.run(n, move || {
            let mut t = Tank::new(4);
            t.star_hints = stage < 3; // tank 2, levels 1-2
            let mut out = Vec::new();
            for _ in 0..5 {
                let mut f = t.guppy(200, 200, 0, 500);
                mouth_pellet(&mut t, &f, 3);
                t.message.text.clear();
                t.step(&mut f);
                out.push(t.message.text.clone());
            }
            json!(out)
        });
    }

    // ---- growth
    for (i, q) in [0, 1, 2].into_iter().enumerate() {
        // One meal at a time (`Fish::feed_only`, the remaster's `_feed`).
        r.run(396 + i as u32, move || {
            let mut t = Tank::new(4);
            let mut f = t.guppy(200, 200, 0, 100);
            let (mut at, mut n) = (Map::new(), 0);
            let pellet = Food::new_pellet(0, 0, q, &mut rng(4));
            while f.stage != 4 && n < 500 {
                let before = f.stage;
                t.with_world(&[], |w, _| f.feed_only(&pellet, w));
                n += 1;
                if f.stage != before {
                    at.insert(f.stage.to_string(), json!([n, f.growth, f.pulse_timer]));
                }
            }
            json!({"pellets_at_stage": at, "unlocked": stage_up_unlocks(3, 3, &t.stage_ups)})
        });
    }
    r.run(399, || {
        let (mut t, mut f) = (Tank::new(4), Fish::new(200, 200, &mut rng(4)));
        pinned(&mut f, 3, 101);
        f.growth = 74;
        mouth_pellet(&mut t, &f, 0);
        t.step(&mut f);
        let grew = t.events.iter().filter(|e| e.kind == "grew").count();
        json!({"stage": f.stage, "grew_events": grew})
    });
    for (i, (tank, stage, size)) in [(1, 1, 1), (1, 1, 2), (1, 2, 1), (1, 2, 2), (2, 1, 2)]
        .into_iter()
        .enumerate()
    {
        r.run(400 + i as u32, move || {
            let mut b = quiet(4, tank, stage);
            // The remaster calls the growth check twice with no tick
            // between: its `hint_t` is the one the first growth left.
            let mut shown_t = 0;
            for k in 0..2 {
                let g = board_guppy(&mut b, 200, 200, size - 1, 100);
                b.guppies[g].growth = 4;
                if k == 1 {
                    let shown = b.message.text.clone();
                    b.message.text.clear();
                    feed_board(&mut b, g, 0);
                    assert!(b.message.text.is_empty());
                    return json!({"hint": shown, "hint_t": shown_t});
                }
                feed_board(&mut b, g, 0);
                shown_t = b.message.timer;
            }
            unreachable!()
        });
    }
    r.run(405, || {
        let mut b = quiet(4, 1, 1);
        b.message.timer = 50;
        let g = board_guppy(&mut b, 200, 200, 0, 100);
        b.guppies[g].growth = 4;
        feed_board(&mut b, g, 0);
        let during = b.message.text.clone();
        b.message.timer = 0;
        let g = board_guppy(&mut b, 200, 200, 0, 100);
        b.guppies[g].growth = 4;
        feed_board(&mut b, g, 0);
        json!([during, b.message.text])
    });
    // One meal at a time (`Fish::feed_only`, the remaster's `_feed`).
    // Our Breeder's growth reveals no slot (tank 4 shows the Breeder from
    // the start), so the remaster's `unlocked` is left out.
    r.partial(406, || {
        let mut t = Tank::new(4);
        let mut f = Fish::new_breeder(200, 200, &mut t.rng);
        f.growth_needed = 4;
        let (mut out, mut n) = (Vec::new(), 0);
        let pellet = Food::new_pellet(0, 0, 0, &mut rng(4));
        while f.stage < 2 && n < 50 {
            let before = f.stage;
            t.with_world(&[], |w, _| f.feed_only(&pellet, w));
            n += 1;
            if f.stage != before {
                out.push(json!({"pellets": n, "stage": f.stage, "drop_cnt": f.coin_timer, "thresh": f.growth_needed,
                    "birth_thr": f.coin_interval, "progress": f.growth}));
            }
        }
        // The board's side of the growth (a tank-4 board, nothing unlocked).
        let mut b = empty(4, 4, 1);
        b.shop.lock_all();
        for s in std::mem::take(&mut t.stage_ups) {
            b.stage_up_only(s);
        }
        json!({"steps": out, "unlocked": unlocked(&b)})
    });
    r.skip(407, Skip::RemasterOnly, "tank-6 Bubblefin");

    // ---- shop reveals
    r.run(408, || {
        let mut b = empty(7, 1, 2);
        b.shop.reveal(Slot::Guppycruncher, false);
        b.shop.reveal(Slot::Guppycruncher, false);
        json!(unlocked(&b))
    });
    for (n, tank) in [(409, 1), (410, 2), (411, 3), (412, 4)] {
        r.run(n, move || {
            let o: Map<String, Value> = (1..=5)
                .map(|s| (s.to_string(), json!({"medium": growth_reveals(tank, s, 1), "large": growth_reveals(tank, s, 2)})))
                .collect();
            Value::Object(o)
        });
    }
    r.skip(413, Skip::RemasterOnly, "tank 6");
    for (n, action) in [
        (414, 0),
        (415, 1),
        (416, 2),
        (417, 3),
        (418, 4),
        (419, 5),
        (420, 6),
        (421, 7),
        (423, 9),
        (424, 10),
    ] {
        // Levels 6-1/6-2 are tank 6 (remaster only).
        r.partial(n, move || {
            let slot = Slot::ALL[action];
            let mut o = Map::new();
            for (t, s) in [
                (1, 1),
                (1, 2),
                (1, 3),
                (2, 1),
                (2, 2),
                (3, 1),
                (3, 2),
                (4, 1),
                (4, 2),
            ] {
                let mut b = quiet(1, t, s);
                board_guppy(&mut b, 300, 200, 0, 5000);
                b.shop.lock_all();
                buy(&mut b, slot);
                let got: Vec<usize> = unlocked(&b).into_iter().filter(|&i| i != action).collect();
                o.insert(format!("{t}-{s}"), json!(got));
            }
            Value::Object(o)
        });
    }
    r.skip(
        422,
        Skip::NotInPort,
        "buying a beetlemuncher: Board::purchase ignores shop slot 8 (TODO(spec) in board.rs)",
    );
    r.skip_range(
        425,
        426,
        Skip::RemasterOnly,
        "tank-6 shop items (13 Coralback)",
    );

    // ---- timed coin drops
    for (i, (kind, stage)) in [
        ("fish", 0),
        ("fish", 1),
        ("fish", 2),
        ("fish", 3),
        ("fish", 4),
        ("oscar", 5),
        ("ultra", 6),
        ("gekko", 7),
    ]
    .into_iter()
    .enumerate()
    {
        // `boost_now` is a tank-6 pet field.
        r.partial(427 + i as u32, move || {
            let mut t = Tank::new(4);
            let mut f = match kind {
                "oscar" => Fish::new_carnivore(100, 200, &mut t.rng),
                "ultra" => Fish::new_ultravore(100, 200, &mut t.rng),
                "gekko" => Fish::new_beetlemuncher(100, 200, &mut t.rng),
                _ => Fish::new(100, 200, &mut t.rng),
            };
            let k = f.kind;
            pinned(&mut f, stage, 600);
            f.kind = k;
            f.coin_timer = 198;
            t.step(&mut f);
            assert!(t.coins.is_empty());
            let (wx, wy) = (f.widget_x, f.widget_y);
            t.step(&mut f);
            let coins: Vec<Value> = t
                .coins
                .iter()
                .map(|c| json!([c.kind, c.widget_x - wx, c.widget_y - wy]))
                .collect();
            json!({"coins": coins, "drop_cnt": f.coin_timer})
        });
    }
    r.skip(435, Skip::RemasterOnly, "difficulty levels");
    r.run(436, || {
        let mut t = Tank::new(4);
        let mut f = t.guppy(100, 200, 1, 600);
        let mut n = 0;
        while t.coins.is_empty() && n < 1000 {
            t.step(&mut f);
            n += 1;
        }
        json!(n)
    });
    r.skip_range(437, 439, Skip::RemasterOnly, "difficulty levels");
    r.run(440, || {
        let mut t = Tank::new(4);
        t.song = true;
        let mut f = t.guppy(100, 200, 2, 600);
        let mut at = Vec::new();
        for i in 0..110 {
            t.step(&mut f);
            if t.coins.len() > at.len() {
                at.push(i + 1);
            }
        }
        json!(at)
    });
    r.run(441, || {
        let mut t = Tank::new(4);
        t.tutorial = true;
        let mut f = t.guppy(100, 200, 1, 600);
        let mut out = Vec::new();
        for _ in 0..4 {
            f.coin_timer = 199;
            t.message.text.clear();
            t.step(&mut f);
            out.push(json!([t.message.text, t.message.flash]));
        }
        json!(out)
    });
    r.partial(442, || {
        let mut t = Tank::new(4);
        let mut f = Fish::new_breeder(300, 200, &mut t.rng);
        f.hunger = 5000;
        (f.coin_interval, f.coin_timer) = (1000, 999);
        t.step(&mut f);
        let baby = json!([1 + t.babies.len(), f.coin_timer]);
        f.stage = 1;
        let (wx, wy) = (f.widget_x, f.widget_y);
        t.step(&mut f);
        let born = t
            .babies
            .first()
            .map(|g| json!(["fish", g.widget_x - wx, g.widget_y - wy]));
        json!({"baby_breeder": baby, "born": born, "drop_cnt": f.coin_timer, "events": ev_types(&t.events)})
    });
    r.skip(
        443,
        Skip::NoEquivalent,
        "Vert's coin timer is pet-internal (pet-vert.md); his swim and coins: T0170",
    );
    r.skip_range(444, 445, Skip::RemasterOnly, "tank-6 fish and pets");
}
