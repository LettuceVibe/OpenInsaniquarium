//! t_30 areas pets/spawn, pets/walkers and the five walking pets (Stinky, Niko,
//! Clyde, Rufus, Rhubarb).

use super::*;
use crate::reg::Skip;

/// The spawn observation (remaster `SPAWN_KEYS` that have a counterpart here).
/// Left out: `glow` (Deluxe `+0x258`, not modelled) and the remaster's
/// `abil2`/`angie_cd`, which nothing reads.
fn spawn_obs(b: &mut Board) -> Value {
    let mut o = if let Some(p) = b.pets.first() {
        let (w, h) = p.widget_size();
        json!({"kind": "pet", "pet": p.id, "x": p.x, "y": p.y, "ix": p.widget_x, "iy": p.widget_y,
            "div": p.divisor, "state": p.mode, "c1b8": p.unk_1b8, "c194": p.counter,
            "vx": p.vx, "vy": p.vy, "face": p.facing, "w": w, "h": h})
    } else {
        let f = &b.fish_pets[0];
        let mut o = json!({"kind": "fpet", "pet": fish_pet_id(f), "x": f.x, "y": f.y,
            "ix": f.widget_x, "iy": f.widget_y, "w": f.widget_w(), "div": f.divisor, "state": f.mode,
            "drop_thr": f.coin_interval, "drop_cnt": f.coin_timer, "ymax": f.floor_y, "ymin": f.ceil_y,
            "xmin": f.min_x, "xmax": f.max_x, "vx": f.vx, "vy": f.vy, "face": f.facing,
            "reserve": f.hunger, "stage": f.stage, "h": f.widget_h(), "c248": f.puff,
            "morph_cd": f.recharge});
        let extra = match f.kind {
            FishKind::Amp => json!({"confirm": f.clicks}),
            FishKind::Walter => {
                json!({"punches": f.punches, "cool": f.tired, "awake": f.tired == 0})
            }
            FishKind::Brinkley => json!({"food_count": f.count_240, "eat_cd": f.timer_23c}),
            FishKind::Stanley => json!({"morph": f.grow, "shot_cd": f.timer_23c}),
            FishKind::Gash => json!({"c1c8": f.eat_timer}),
            FishKind::Wadsworth => json!({"shelter_on": f.blink}),
            _ => json!({}),
        };
        for (k, v) in extra.as_object().unwrap() {
            o[k] = v.clone();
        }
        o
    };
    // The remaster's Seymour count (coin slowing): Seymours in the tank,
    // plus those Presto changed away from (C30).
    let seymours = b.fish_pets.iter().filter(|f| f.kind == FishKind::Seymour).count();
    o["seymour"] = json!(seymours as u32 + b.seymour_left);
    o["next_id"] = json!(b.next_id());
    o["rand_after"] = json!(b.rng.next_u31() % 1000);
    o
}

fn spawn(r: &mut Reg) {
    for id in 0..24 {
        r.partial(856 + id as u32, move || {
            let mut b = lab(7, 1);
            b.add_pet(id);
            spawn_obs(&mut b)
        });
    }
    r.skip_range(
        880,
        884,
        Skip::RemasterOnly,
        "pets 24-28 are the remaster's tank-6 pets",
    );
    // Niko's home spot per tank; only the classic 640 width exists here.
    for tank in 1..=5 {
        r.partial(884 + tank as u32, move || {
            let mut b = lab(3, tank);
            b.add_pet(1);
            let p = &b.pets[0];
            json!({"640": [p.x, p.y, p.widget_x, p.widget_y, p.x, p.y]})
        });
    }
    r.skip(890, Skip::RemasterOnly, "tank 6");
    r.run(891, || {
        let mut o = serde_json::Map::new();
        for id in [0, 1, 5, 7, 14] {
            let mut b = lab(5, 1);
            b.add_pet_at(id, Some((123, 222)), false);
            let p = &b.pets[0];
            o.insert(
                id.to_string(),
                json!([p.x, p.y, p.widget_y, p.divisor, p.mode, p.unk_1b8]),
            );
        }
        Value::Object(o)
    });
    r.skip(892, Skip::RemasterOnly, "widescreen (1120) tank");
    r.skip(
        893,
        Skip::NoEquivalent,
        "our board keeps no Seymour count (coins check for any Seymour); see T0958, T1032",
    );
}

fn clamp_test(id: i32) -> Value {
    let mut b = lab(2, 1);
    let i = pet_at(&mut b, id, 300, 300);
    place(&mut b.pets[i], 5000.0, 5000.0);
    pet_tick(&mut b, i);
    let hi = json!([b.pets[i].x, b.pets[i].y]);
    let p = &mut b.pets[i];
    place(p, -500.0, -500.0);
    (p.vx, p.vy) = (0.0, 0.0);
    pet_tick(&mut b, i);
    json!({"640": [hi, [b.pets[i].x, b.pets[i].y]]})
}

fn idle_test(id: i32) -> Value {
    let mut b = lab(2, 1);
    let i = pet_at(&mut b, id, 300, 300);
    let mut cols = Vec::new();
    for _ in 0..60 {
        pet_tick(&mut b, i);
        b.pets[i].mode = 0;
        cols.push(b.pets[i].cel);
    }
    let p = &b.pets[i];
    json!({"cols": cols, "phase": p.anim, "pos": pos(p.x, p.y, p.vx, p.vy)})
}

fn wander_test(id: i32) -> Value {
    let mut o = serde_json::Map::new();
    for st in 0..9 {
        let mut b = lab(2, 1);
        let i = pet_at(&mut b, id, 300, 300);
        b.pets[i].mode = st;
        for _ in 0..20 {
            pet_tick(&mut b, i);
        }
        let p = &b.pets[i];
        o.insert(st.to_string(), json!([p.target_vx, p.vx, p.x, p.y]));
    }
    Value::Object(o)
}

fn walkers(r: &mut Reg) {
    for (k, id) in [0, 1, 5, 7, 14].into_iter().enumerate() {
        let n = 894 + 3 * k as u32;
        r.partial(n, move || clamp_test(id));
        r.run(n + 1, move || idle_test(id));
        r.run(n + 2, move || wander_test(id));
    }
    r.run(909, || {
        let mut b = lab(2, 1);
        let i = pet_at(&mut b, 7, 300, 300);
        let p = &mut b.pets[i];
        place(p, 545.0, 365.0);
        (p.mode, p.vx) = (8, 2.5);
        pet_tick(&mut b, i);
        let s1 = b.pets[i].mode;
        let p = &mut b.pets[i];
        place(p, 12.0, 365.0);
        (p.mode, p.vx) = (7, -2.5);
        pet_tick(&mut b, i);
        json!([s1, b.pets[i].mode])
    });
    r.run(910, || {
        let mut o = serde_json::Map::new();
        for id in [0, 7] {
            let mut b = lab(9, 1);
            let i = pet_at(&mut b, id, 300, 300);
            let mut last = b.pets[i].mode;
            let mut changes = Vec::new();
            for t in 1..=2000 {
                pet_tick(&mut b, i);
                if b.pets[i].mode != last {
                    last = b.pets[i].mode;
                    changes.push(json!([t, last]));
                }
            }
            o.insert(id.to_string(), json!(changes));
        }
        Value::Object(o)
    });
}

fn stinky(r: &mut Reg) {
    r.partial(911, || {
        let mut b = lab(4, 1);
        let i = pet_at(&mut b, 0, 100, 0);
        add_coin(&mut b, 300, 370, 1);
        let mut n = 0;
        let mut evs = Vec::new();
        while !b.coins.is_empty() && n < 800 {
            let out = pet_tick(&mut b, i);
            if out.picked.is_some() {
                evs.push(json!({"type": "coin"}));
            }
            n += 1;
        }
        let p = &b.pets[i];
        // No "earned" counter or coin-event details here.
        json!({"ticks": n, "money": b.money, "x": p.x, "vx": p.vx, "events": evs})
    });
    r.run(912, || {
        let mut b = lab(4, 1);
        let i = pet_at(&mut b, 0, 400, 0);
        add_coin(&mut b, 150, 372, 2);
        let (mut n, mut cols) = (0, Vec::new());
        while !b.coins.is_empty() && n < 800 {
            pet_tick(&mut b, i);
            if n < 30 {
                cols.push(b.pets[i].cel);
            }
            n += 1;
        }
        let p = &b.pets[i];
        json!({"ticks": n, "money": b.money, "x": p.x, "face": p.facing, "cols": cols})
    });
    // One full update per decision: while chasing, the steering is the only vx change.
    r.run(913, || {
        let mut o = serde_json::Map::new();
        for d in [60, 49, 44, 38, 36, 34, 28, 20, -100] {
            let mut b = lab(4, 1);
            let i = pet_at(&mut b, 0, 300, 0);
            add_coin(&mut b, 340 - d, 100, 1);
            let mut row = Vec::new();
            for v0 in [0.0, 0.2, -0.2, 2.5, -2.5] {
                // The update also moves him: put him back for each decision.
                place(&mut b.pets[i], 300.0, 370.0);
                b.pets[i].vx = v0;
                b.pets[i].counter = 40;
                pet_tick(&mut b, i);
                row.push(b.pets[i].vx);
            }
            o.insert(d.to_string(), json!(row));
        }
        Value::Object(o)
    });
    r.skip(
        914,
        Skip::NoEquivalent,
        "the chase helper's return value; steering covered by T0913, T0911",
    );
    r.run(915, || {
        let mut o = serde_json::Map::new();
        for k in [
            1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 20, 21,
        ] {
            let mut b = lab(4, 1);
            let i = pet_at(&mut b, 0, 200, 0);
            add_coin(&mut b, 204, 374, k);
            let out = pet_tick(&mut b, i);
            let evs: Vec<&str> = out.picked.map(|_| "coin").into_iter().collect();
            o.insert(k.to_string(), json!([b.money - 200, ncoins(&b), evs]));
        }
        Value::Object(o)
    });
    r.skip(
        916,
        Skip::NoEquivalent,
        "the coin-target helper; nearest-coin pickup covered by T0911, T0912",
    );
    r.run(917, || {
        let mut b = lab(4, 1);
        let i = pet_at(&mut b, 0, 300, 0);
        add_coin(&mut b, 304, 374, 1);
        alien(&mut b, 100, 100, 1);
        let mut hide = Vec::new();
        for _ in 0..12 {
            pet_tick(&mut b, i);
            hide.push(b.pets[i].shell);
        }
        b.aliens.clear();
        b.has_aliens = false;
        let mut after = Vec::new();
        for _ in 0..3 {
            pet_tick(&mut b, i);
            after.push(json!([b.pets[i].shell, ncoins(&b), b.money]));
        }
        json!({"hide": hide, "col": b.pets[i].cel, "after": after})
    });
    // Tank 5 only exists as the board's final battle, so this one steps the board.
    r.run(918, || {
        let mut b = lab(4, 5);
        let i = pet_at(&mut b, 0, 200, 0);
        add_coin(&mut b, 204, 374, 1);
        for _ in 0..30 {
            step(&mut b);
        }
        let p = &b.pets[i];
        json!([b.money, p.x, p.vx])
    });
    r.run(919, || {
        let mut b = lab(4, 1);
        let i = pet_at(&mut b, 0, 200, 0);
        b.pets[i].slow = true;
        b.pets[i].mode = 2;
        add_coin(&mut b, 204, 374, 1);
        for _ in 0..10 {
            pet_tick(&mut b, i);
        }
        let p = &b.pets[i];
        json!([ncoins(&b), b.money, p.target_vx, p.vx, p.x])
    });
}

/// Niko's own updates for n ticks: his sounds and new pearls as `[tick, ...]`.
fn niko_watch(b: &mut Board, i: usize, n: u32) -> Vec<Value> {
    let mut log = Vec::new();
    // The pet's update on the board (`update_pet`), so the pearl's draws
    // come with it.
    for t in 1..=n {
        let np = b.pearls.len();
        b.advance_clock();
        b.update_pet_only(i);
        for e in events(b) {
            log.push(json!([t, "event", e]));
        }
        for c in b.pearls.iter().skip(np) {
            log.push(json!([t, "coin", c.kind, c.widget_x, c.widget_y]));
        }
    }
    log
}

fn niko(r: &mut Reg) {
    r.run(920, || {
        let mut b = lab(6, 1);
        b.add_pet(1);
        let log = niko_watch(&mut b, 0, 3000);
        let p = &b.pets[0];
        json!({"log": log, "pearls": b.pearls.len(), "timer": p.shell, "pos": [p.x, p.y]})
    });
    r.run(921, || {
        let mut b = lab(6, 2);
        b.add_pet(1);
        for _ in 0..1233 {
            pet_tick(&mut b, 0);
        }
        let f0 = b.pets[0].pearl_taken;
        let (x, y) = (b.pearls[0].widget_x + 10, b.pearls[0].widget_y + 10);
        b.click(x, y);
        let f1 = b.pets[0].pearl_taken;
        b.pets[0].shell = 1232;
        pet_tick(&mut b, 0);
        json!([f0, f1, b.pets[0].pearl_taken, b.pearls.len()])
    });
    r.run(922, || {
        let mut b = lab(6, 5);
        b.add_pet(1);
        let log = watch(&mut b, 1500, |_| {});
        let p = &b.pets[0];
        json!([log, p.shell, p.x, p.y])
    });
    r.run(923, || {
        let mut b = lab(6, 1);
        b.add_pet(1);
        alien(&mut b, 300, 100, 1);
        b.pets[0].shell = 1220;
        json!(niko_watch(&mut b, 0, 20))
    });
}

fn clyde(r: &mut Reg) {
    r.run(924, || {
        let mut b = lab(8, 1);
        let i = pet_at(&mut b, 5, 100, 300);
        add_coin(&mut b, 400, 150, 2);
        let (mut n, mut trace) = (0, Vec::new());
        while !b.coins.is_empty() && n < 1500 {
            pet_tick(&mut b, i);
            n += 1;
            if n % 25 == 0 {
                trace.push(json!([b.pets[i].widget_x, b.pets[i].widget_y]));
            }
        }
        let p = &b.pets[i];
        json!({"ticks": n, "money": b.money, "trace": trace, "end": pos(p.x, p.y, p.vx, p.vy)})
    });
    r.run(925, || {
        let mut o = serde_json::Map::new();
        for y0 in [150, 300] {
            let mut b = lab(8, 1);
            let i = pet_at(&mut b, 5, 300, y0);
            let mut ys = Vec::new();
            for k in 0..120 {
                pet_tick(&mut b, i);
                b.pets[i].mode = 0;
                if k % 10 == 9 {
                    ys.push(b.pets[i].y);
                }
            }
            o.insert(y0.to_string(), json!(ys));
        }
        Value::Object(o)
    });
    r.run(926, || {
        let mut b = lab(8, 1);
        let i = pet_at(&mut b, 5, 200, 200);
        alien(&mut b, 400, 100, 1);
        add_coin(&mut b, 204, 204, 4);
        pet_tick(&mut b, i);
        json!([b.money, ncoins(&b)])
    });
    r.run(927, || {
        let mut b = lab(8, 5);
        let i = pet_at(&mut b, 5, 200, 200);
        add_coin(&mut b, 204, 204, 4);
        for _ in 0..5 {
            step(&mut b);
        }
        let mut b2 = lab(8, 1);
        let j = pet_at(&mut b2, 5, 200, 200);
        b2.pets[j].slow = true;
        add_coin(&mut b2, 204, 204, 4);
        for _ in 0..5 {
            pet_tick(&mut b2, j);
        }
        let (p, q) = (&b.pets[i], &b2.pets[j]);
        json!([
            b.money,
            b2.money,
            pos(p.x, p.y, p.vx, p.vy),
            pos(q.x, q.y, q.vx, q.vy)
        ])
    });
    r.run(928, || {
        let mut b = lab(8, 1);
        let i = pet_at(&mut b, 5, 200, 200);
        add_coin(&mut b, 204, 204, 15);
        add_coin(&mut b, 204, 204, 16);
        for _ in 0..5 {
            pet_tick(&mut b, i);
        }
        json!([b.money, ncoins(&b)])
    });
}

fn rufus(r: &mut Reg) {
    // Hits are counted per tick (the remaster logs one "itchy" event per hit; our
    // board throttles the PUNCH sound to one per 10 ticks).
    r.run(929, || {
        let mut b = lab(12, 1);
        let i = pet_at(&mut b, 7, 30, 0);
        let a = alien(&mut b, 350, 280, 3);
        let (mut first, mut hits, mut trace) = (-1, 0, Vec::new());
        for k in 0..150 {
            let out = pet_tick(&mut b, i);
            hits += i32::from(!out.hits.is_empty());
            if first < 0 && b.aliens[a].health < b.aliens[a].max_health {
                first = k + 1;
            }
            if k % 15 == 0 {
                let p = &b.pets[i];
                trace.push(json!([p.x, p.vx, p.cel]));
            }
        }
        let p = &b.pets[i];
        json!({"first_hit_tick": first, "hp": b.aliens[a].health, "x": p.x, "vx": p.vx,
            "tvx": p.target_vx, "punch_events": hits, "trace": trace})
    });
    r.run(930, || {
        let mut b = lab(12, 1);
        let i = pet_at(&mut b, 7, 300, 0);
        let a = alien(&mut b, 260, 100, 1);
        for _ in 0..40 {
            pet_tick(&mut b, i);
        }
        json!([b.aliens[a].health, b.pets[i].x, b.pets[i].vx])
    });
    r.skip(
        931,
        Skip::NoEquivalent,
        "our aliens have no 'healing' flag; Rufus's target choice is covered by T0929",
    );
    // Rufus's update takes no final-boss input in our sim: the boss is set for the
    // record but cannot change the outcome.
    r.run(932, || {
        let mut b = lab(12, 1);
        let i = pet_at(&mut b, 7, 340, 0);
        let a = alien(&mut b, 300, 280, 1);
        b.boss = Some(Alien::new(0, 0, 21, &mut b.rng));
        let mut hits = 0;
        for _ in 0..5 {
            b.advance_clock();
            b.update_pet_only(i);
            hits += b.punch_marks.len();
        }
        json!([b.aliens[a].health, hits, b.pets[i].cel])
    });
}

fn rhubarb(r: &mut Reg) {
    r.run(933, || {
        let mut b = lab(13, 1);
        let i = pet_at(&mut b, 14, 200, 0);
        let f = add_fish(&mut b, 200, 300);
        b.guppies[f].vy = 0.0;
        let mut log = Vec::new();
        for t in 1..=60 {
            let out = pet_tick(&mut b, i);
            if out.click {
                log.push(json!([t, "button"]));
            }
            if b.guppies[f].vy_damp_timer == 50 {
                log.push(json!([t, "kick", b.guppies[f].vy, b.pets[i].shell]));
                b.guppies[f].vy_damp_timer = 0;
            }
        }
        let p = &b.pets[i];
        json!({"log": log, "snap": p.shell, "col": p.cel, "x": p.x})
    });
    r.run(934, || {
        let mut b = lab(13, 1);
        let i = pet_at(&mut b, 14, 50, 0);
        add_fish(&mut b, 450, 320);
        let mut trace = Vec::new();
        for k in 0..60 {
            pet_tick(&mut b, i);
            b.pets[i].mode = 0;
            if k % 10 == 9 {
                let p = &b.pets[i];
                trace.push(json!([p.x, p.vx, p.cel]));
            }
        }
        json!(trace)
    });
    r.skip(
        935,
        Skip::NoEquivalent,
        "the snap-target helper; the height limits are covered by T0936",
    );
    r.run(936, || {
        let mut o = Vec::new();
        for with_alien in [false, true] {
            let mut b = lab(13, 1);
            let i = pet_at(&mut b, 14, 200, 0);
            let f = add_fish(&mut b, 200, 265);
            if with_alien {
                alien(&mut b, 500, 100, 1);
            }
            pet_tick(&mut b, i);
            let s265 = b.pets[i].shell;
            b.guppies[f].y = 275.0;
            b.guppies[f].widget_y = 275;
            pet_tick(&mut b, i);
            o.push(json!([s265, b.pets[i].shell]));
        }
        json!(o)
    });
    r.run(937, || {
        let mut b = lab(13, 5);
        let i = pet_at(&mut b, 14, 200, 0);
        b.pets[i].mode = 8;
        add_fish(&mut b, 200, 300);
        for _ in 0..15 {
            step(&mut b);
        }
        let p = &b.pets[i];
        json!([p.x, p.vx, p.shell])
    });
}

pub fn register(r: &mut Reg) {
    spawn(r);
    walkers(r);
    stinky(r);
    niko(r);
    clyde(r);
    rufus(r);
    rhubarb(r);
}
