//! Remaster module t_50c_pets: the tank-6 pets 24-28 (Momo, Iris, Taro,
//! Riff, Puck), T1856-T1922.
//!
//! The pets run through `Board::t6_pet_engage` (the remaster's
//! `Tank6Pets.engage`) or `Board::t6_update_pet` (`update_pet`, the fish
//! update a tank-6 pet gets). Boards and creatures come from `h6.rs`.

use super::h6::*;
use crate::reg::Reg;
use insaniquarium_sim::alien::Alien;
use insaniquarium_sim::board::Board;
use insaniquarium_sim::coin::Coin;
use insaniquarium_sim::pets_t6::{self as p6, IRIS, MOMO, PUCK, RIFF, T6Pet, TARO, cfg};
use insaniquarium_sim::t6_world::{AlienT6, Held, Trap, V2, fish_center};
use insaniquarium_sim::tank6::Kind;
use serde_json::{Map, Value, json};
use sexy_core::rand::MtRand;

const IDS: [i32; 5] = [MOMO, IRIS, TARO, RIFF, PUCK];

fn engage_n(b: &mut Board, k: usize, n: i32) {
    for _ in 0..n {
        b.tick += 1;
        b.t6_pet_engage(k);
    }
}

fn held_json(p: &T6Pet) -> Value {
    json!(
        p.held
            .iter()
            .map(|h| match h {
                Held::Nutrient => json!({"nutrient": true}),
                Held::Food(f) => json!({"kind": "food", "id": f.seq}),
            })
            .collect::<Vec<_>>()
    )
}

fn trap_json(t: &Trap) -> Value {
    json!({"id": t.id, "x": t.x, "y": t.y, "age": t.age})
}

/// `on_alien_death` of a made-up alien record (`{"id", "type", "x", "y"}`).
fn death(b: &mut Board, id: u64, kind: i32, x: f64, y: f64) {
    let mut a = Alien::new(0, 0, kind, &mut MtRand::new(1));
    a.x = x;
    a.y = y;
    a.t6.id = id;
    b.t6_on_alien_death(&a);
}

/// `_core_for`: a core of alien type `kind` centred at x; its index.
fn core_for(b: &mut Board, kind: i32, x: f64) -> usize {
    death(b, 9000 + kind as u64, kind, x - 80.0, 150.0);
    b.t6w.cores.as_ref().map_or(0, |c| c.len() - 1)
}

fn core_mut(b: &mut Board, i: usize) -> &mut insaniquarium_sim::t6_world::Core {
    &mut b.t6w.cores.as_mut().expect("cores")[i]
}

/// `_shelled`: Puck at x=200 picks up a core of `kind` and puts it on.
fn shelled(b: &mut Board, kind: i32) -> usize {
    let k = pet(b, PUCK, 200, 358, -1.0);
    b.t6w.pets[k].tcd = Some(100_000);
    let c = core_for(b, kind, 245.0);
    core_mut(b, c).y = 366.0;
    for _ in 0..10 {
        b.t6_pet_engage(k);
    }
    b.t6w.pets[k].tcd = Some(100_000);
    k
}

fn add_coin(b: &mut Board, x: i32, y: i32, kind: i32) -> usize {
    b.coins.push(Coin::new(x, y, kind));
    b.stamp_new();
    b.coins.len() - 1
}

fn aid(b: &Board, i: usize) -> u64 {
    b.aliens[i].t6.id
}

pub fn register(r: &mut Reg) {
    assets();
    basics(r);
    momo(r);
    iris(r);
    taro(r);
    riff(r);
    puck(r);
    anim(r);
}

fn basics(r: &mut Reg) {
    r.run(1856, || {
        let c = json!({
            "momo_cap": cfg::MOMO_CAP, "momo_give_s": cfg::MOMO_GIVE_S, "momo_hungry": cfg::MOMO_HUNGRY,
            "iris_cd_s": cfg::IRIS_CD_S, "iris_shots": cfg::IRIS_SHOTS, "iris_mult": cfg::IRIS_MULT,
            "iris_flight": cfg::IRIS_FLIGHT, "iris_gem_s": cfg::IRIS_GEM_S, "iris_gem_pct": cfg::IRIS_GEM_PCT,
            "taro_radius": cfg::TARO_RADIUS, "taro_every": cfg::TARO_EVERY, "taro_boost": cfg::TARO_BOOST,
            "riff_cd_s": cfg::RIFF_CD_S, "riff_slow": cfg::RIFF_SLOW, "riff_stun_s": cfg::RIFF_STUN_S,
            "riff_wind": cfg::RIFF_WIND, "riff_aura": cfg::RIFF_AURA, "riff_reach": cfg::RIFF_REACH,
            "core_life_s": cfg::CORE_LIFE_S, "shell_s": cfg::SHELL_S, "bite_dmg": cfg::BITE_DMG,
            "missile_dmg": cfg::MISSILE_DMG, "sniper_dmg": cfg::SNIPER_DMG, "mender_food": cfg::MENDER_FOOD,
            "vacuum_r": cfg::VACUUM_R, "trap_cd_s": cfg::TRAP_CD_S, "trap_life_s": cfg::TRAP_LIFE_S,
            "trap_max": cfg::TRAP_MAX, "trap_r": cfg::TRAP_R, "trap_stun_s": cfg::TRAP_STUN_S,
            "trap_dmg": cfg::TRAP_DMG,
        });
        let keys: Map<String, Value> = p6::KEYS
            .iter()
            .map(|(id, k)| (id.to_string(), json!(k)))
            .collect();
        json!({"cfg": c, "keys": keys})
    });
    r.run(1857, || {
        json!(
            [0, 23, 24, 25, 26, 27, 28, 29]
                .iter()
                .map(|&id| json!([id, p6::is_new(id)]))
                .collect::<Vec<_>>()
        )
    });
    for (n, id) in (1858..).zip(IDS) {
        r.run(n, move || {
            let mut b = board(1, 13);
            let p = b.t6_make_pet(id, 200, 50);
            json!({"kind": p.kind(), "pet": p.pet, "x": p.x, "y": p.y, "iy": p.iy, "w": p6::SIZE,
                "h": p6::SIZE, "reserve": p.reserve, "stage": p.stage, "clip": p.clip, "act": p.act,
                "cd": p.cd, "held": held_json(&p), "target": p.target, "carry": p.carry, "div": p.div,
                "c1ac": p.c1ac, "morph_cd": p.morph_cd, "ymin": p.ymin, "ymax": p.ymax, "vy": p.vy})
        });
    }
    r.run(1863, || {
        let mut b = board(1, 13);
        let mut out = Vec::new();
        for id in IDS {
            b.add_pet(id);
            let p = b.t6w.pets.last().expect("the new pet");
            out.push(json!([p.pet, p.x, p.y]));
        }
        json!(out)
    });
    r.run(1864, || {
        let mut b = board(1, 7);
        let k = pet(&mut b, MOMO, 200, 200, -1.0);
        let p = &mut b.t6w.pets[k];
        let mut out = Vec::new();
        for (dx, dy) in [(-100, -100), (100, 100), (-5, -3), (5, 3), (0, 0)] {
            let (tx, ty) = (240.0 + f64::from(dx), 240.0 + f64::from(dy));
            p.vx = 0.0;
            p.vy = 0.0;
            p.t1 = 3;
            p6::steer(p, tx, ty, 6.0);
            let one = json!([p.vx, p.vy]);
            for _ in 0..10 {
                p.t1 = 3;
                p6::steer(p, tx, ty, 6.0);
            }
            out.push(json!([[dx, dy], one, [p.vx, p.vy]]));
        }
        p.vx = 0.0;
        p.vy = 0.0;
        for _ in 0..3 {
            p.t1 = 3;
            p6::steer(p, 400.0, 400.0, 2.0);
        }
        out.push(json!(["top2", [p.vx, p.vy], p.swim]));
        json!(out)
    });
    r.run(1865, || {
        let mut b = board(1, 7);
        let k = pet(&mut b, PUCK, 200, 358, -1.0);
        let p = &mut b.t6w.pets[k];
        p6::steer(p, 0.0, 0.0, 6.0);
        let floor_v = json!([p.vx, p.vy]);
        p.shell_t = 10;
        p.t1 = 3;
        p6::steer(p, 0.0, 0.0, 6.0);
        json!([floor_v, [p.vx, p.vy]])
    });
    r.run(1866, || {
        let mut b = board(1, 7);
        let k = pet(&mut b, TARO, 200, 200, -1.0);
        {
            let p = &mut b.t6w.pets[k];
            p.cd = 50;
            p.c1ac = 3;
            p.act = "pulse";
            p.act_t = 0;
        }
        b.t6_pet_engage(k);
        let q = pet(&mut b, PUCK, 100, 300, -1.0);
        b.t6w.pets[q].y = 340.0;
        b.t6w.pets[q].vy = 3.0;
        b.t6_pet_engage(q);
        let y1 = b.t6w.pets[q].y;
        for _ in 0..5 {
            b.t6_pet_engage(q);
        }
        let p = &b.t6w.pets[k];
        json!([p.cd, p.c1ac, p.act_t, y1, b.t6w.pets[q].y])
    });
}

fn momo(r: &mut Reg) {
    r.run(1867, || {
        let mut b = board(1, 7);
        let k = pet(&mut b, MOMO, 200, 200, -1.0);
        food(&mut b, 250.0, 250.0);
        food(&mut b, 230.0, 235.0);
        food(&mut b, 245.0, 240.0);
        b.t6_pet_engage(k);
        b.t6_pet_engage(k);
        engage_n(&mut b, k, 12);
        engage_n(&mut b, k, 1);
        engage_n(&mut b, k, 20);
        json!({"held": b.t6w.pets[k].held.len(), "food": b.foods.len(), "ev": ev(&b),
            "take": ev_first(&b, "t6_momo_take")})
    });
    r.run(1868, || {
        let mut b = board(1, 7);
        let k = pet(&mut b, MOMO, 200, 200, -1.0);
        food(&mut b, 400.0, 300.0);
        b.t6_pet_engage(k);
        json!([b.t6w.pets[k].vx, b.t6w.pets[k].vy])
    });
    r.run(1869, || {
        json!(
            ["fish", "breeder", "t6bub", "t6coral", "t6conch", "oscar"]
                .iter()
                .map(|k| json!([k, p6::food_eater(k)]))
                .collect::<Vec<_>>()
        )
    });
    r.run(1870, || {
        let mut b = board(1, 7);
        let k = pet(&mut b, MOMO, 200, 200, -1.0);
        b.t6w.pets[k].cd = 0;
        let ok = bub(&mut b, 210, 210, 0);
        b.guppies[ok].hunger = 500;
        let hungry = bub(&mut b, 205, 195, 0);
        b.guppies[hungry].hunger = 300;
        let busy = bub(&mut b, 200, 200, 0);
        b.guppies[busy].hunger = 10;
        b.guppies[busy].eat_timer = 3;
        let fd = b.new_food(0, 0, 0);
        b.t6w.pets[k].held.push(Held::Food(fd));
        b.t6_pet_engage(k);
        json!({"reserve": b.guppies[hungry].hunger, "cd": b.t6w.pets[k].cd, "ev": ev(&b)})
    });
    r.run(1871, || {
        let mut b = board(1, 7);
        let k = pet(&mut b, MOMO, 200, 200, -1.0);
        b.t6w.pets[k].cd = 0;
        let f = bub(&mut b, 205, 195, 0);
        b.guppies[f].hunger = 600;
        let fd = b.new_food(0, 0, 0);
        b.t6w.pets[k].held.push(Held::Food(fd));
        b.t6_pet_engage(k);
        b.guppies[f].hunger = 100;
        b.t6w.pets[k].cd = 5;
        engage_n(&mut b, k, 5);
        json!(b.guppies[f].hunger)
    });
    r.run(1872, || {
        let mut b = board(1, 7);
        let k = pet(&mut b, MOMO, 200, 200, -1.0);
        nut(&mut b, 245.0, 245.0, 0);
        nut(&mut b, 240.0, 240.0, 0);
        b.t6_state().nuts[1].claim = 77;
        b.t6_pet_engage(k);
        let c = fish(&mut b, Kind::Coralback, 210, 205, -1.0);
        b.guppies[c].hunger = 650;
        b.t6w.pets[k].cd = 0;
        b.t6w.pets[k].act = "";
        b.t6_pet_engage(k);
        json!({"reserve": b.guppies[c].hunger, "ev": ev(&b)})
    });
    r.run(1873, || {
        let mut b = board(1, 7);
        let k = pet(&mut b, MOMO, 200, 200, -1.0);
        let c = fish(&mut b, Kind::Coralback, 400, 150, -1.0);
        b.guppies[c].hunger = 699;
        nut(&mut b, 245.0, 245.0, 285);
        let a = b.t6_leftover_nutrient(k).is_none();
        b.t6_state().nuts[0].age = 286;
        let b2 = b.t6_leftover_nutrient(k) == Some(0);
        b.t6_state().nuts[0].age = 0;
        b.guppies[c].hunger = 700;
        let c2 = b.t6_leftover_nutrient(k) == Some(0);
        json!([a, b2, c2])
    });
    r.run(1874, || {
        let mut b = board(1, 7);
        let k = pet(&mut b, MOMO, 200, 200, -1.0);
        food(&mut b, 260.0, 240.0);
        nut(&mut b, 230.0, 240.0, 0);
        b.t6_pet_engage(k);
        b.t6w.pets[k].act = "";
        b.t6_pet_engage(k);
        json!(b.t6w.pets[k].held.len())
    });
    r.run(1875, || {
        let mut b = board(1, 7);
        let k = pet(&mut b, MOMO, 200, 200, -1.0);
        let fd = b.new_food(0, 0, 0);
        b.t6w.pets[k].held = vec![Held::Food(fd), Held::Nutrient];
        b.t6w.pets[k].target = 5;
        b.t6_release(k);
        let n = &b.t6.as_ref().expect("bubbles").nuts[0];
        let f = &b.foods[0];
        json!({"nut": {"id": n.id, "x": n.x, "y": n.y, "age": n.age, "claim": n.claim},
            "food": [f.x, f.y]})
    });
    r.run(1876, || {
        let mut b = board(1, 7);
        let k = pet(&mut b, MOMO, 200, 200, -1.0);
        let fd = b.new_food(0, 0, 0);
        b.t6w.pets[k].held = vec![Held::Food(fd)];
        b.t6_presto_morph(k, TARO);
        let p = &b.t6w.pets[k];
        json!({"pet": p.pet, "kind": p.kind(), "x": p.x, "y": p.y})
    });
}

fn iris(r: &mut Reg) {
    r.run(1877, || {
        let mut b = board(1, 3);
        b.virtual_mode = true;
        let k = pet(&mut b, IRIS, 200, 200, -1.0);
        alien(&mut b, 250, 150, 3, -1.0);
        alien(&mut b, 450, 100, 3, -1.0);
        alien(&mut b, 190, 190, 20, -1.0);
        engage_n(&mut b, k, 106);
        engage_n(&mut b, k, 1);
        engage_n(&mut b, k, 11);
        engage_n(&mut b, k, 1);
        b.t6w.pets[k].cd = 0;
        engage_n(&mut b, k, 13);
        b.t6w.pets[k].cd = 0;
        engage_n(&mut b, k, 3);
        json!({"ev": ev(&b), "bead": ev_first(&b, "t6_iris_bead"), "mark": ev_first(&b, "t6_iris_mark")})
    });
    r.run(1878, || {
        let mut b = board(1, 3);
        b.virtual_mode = true;
        let k = pet(&mut b, IRIS, 200, 200, -1.0);
        let a = alien(&mut b, 250, 150, 3, -1.0);
        b.t6w.pets[k].cd = 0;
        engage_n(&mut b, k, 1);
        b.aliens[a].health = 0.0;
        engage_n(&mut b, k, 12);
        ev(&b)
    });
    r.run(1879, || {
        let mut b = board(1, 3);
        b.virtual_mode = true;
        let boss = b.new_alien(300, 100, 21);
        b.boss = Some(boss);
        let k = pet(&mut b, IRIS, 200, 200, -1.0);
        b.t6w.pets[k].cd = 0;
        engage_n(&mut b, k, 13);
        json!(b.boss.as_ref().map(|a| a.t6.iris))
    });
    r.run(1880, || {
        let mut b = board(1, 7);
        let a1 = alien(&mut b, 200, 150, 3, -1.0);
        let a2 = alien(&mut b, 300, 150, 3, -1.0);
        let a3 = alien(&mut b, 420, 150, 3, -1.0);
        b.aliens[a1].t6.iris = 2;
        b.aliens[a2].t6.slow_t = 5;
        let from = V2::new(280.0, 230.0);
        let is = |b: &Board, m: bool, s: bool, want: usize| {
            matches!(b.t6_nearest_alien(from, m, s), Some(p6::Foe::Alien(i)) if aid(b, i) == aid(b, want))
        };
        json!([
            is(&b, false, false, a1),
            is(&b, true, false, a2),
            is(&b, false, true, a1),
            is(&b, true, true, a3)
        ])
    });
    r.run(1881, || {
        let mut a = AlienT6 {
            iris: 4,
            ..Default::default()
        };
        let mut out = vec![a.shot_multiplier(false)];
        for _ in 0..5 {
            out.push(a.shot_multiplier(true));
        }
        json!(out)
    });
    r.run(1882, || {
        let mut b = board(1, 3);
        let i = alien(&mut b, 200, 150, 3, -1.0);
        b.aliens[i].t6.iris = 1;
        let hp0 = b.aliens[i].health;
        let laser = b.laser;
        b.aliens[i].hit(280, 230, laser, &mut b.rng);
        let d1 = hp0 - b.aliens[i].health;
        b.aliens[i].cooldown = 0;
        b.aliens[i].hit(280, 230, laser, &mut b.rng);
        let d2 = hp0 - b.aliens[i].health - d1;
        json!([d1, d2, b.aliens[i].t6.iris])
    });
    r.run(1883, || {
        let mut b = board(1, 21);
        let k = pet(&mut b, IRIS, 200, 200, -1.0);
        let mut at = Vec::new();
        for t in 0..321 * 30 {
            let n = b.coins.len();
            b.t6_pet_engage(k);
            if b.coins.len() > n {
                at.push((t + 1) / 321);
            }
        }
        let coin = b.coins.first().map_or(Value::Null, |c| json!([c.x, c.y]));
        json!({"paid_rolls": at, "coin": coin, "ev": ev_n(&b, "t6_iris_gem")})
    });
}

fn taro(r: &mut Reg) {
    r.run(1884, || {
        let mut b = board(1, 7);
        let k = pet(&mut b, TARO, 200, 200, -1.0);
        let (mut at, mut ends) = (Vec::new(), Vec::new());
        let mut was = "";
        for t in 0..340 {
            b.t6_pet_engage(k);
            let act = b.t6w.pets[k].act;
            if act == "pulse" && was.is_empty() {
                at.push(t + 1);
            }
            if act.is_empty() && was == "pulse" {
                ends.push(t + 1);
            }
            was = act;
        }
        json!({"at": at, "ends": ends, "ev": ev_first(&b, "t6_taro_pulse")})
    });
    r.run(1885, || {
        let mut b = board(1, 7);
        pet(&mut b, TARO, 200, 200, -1.0);
        let near = bub(&mut b, 200, 320, 0);
        let far = bub(&mut b, 200, 321, 0);
        b.guppies[near].hunger = 1000;
        b.guppies[far].hunger = 1000;
        let nc = fish_center(&b.guppies[near]);
        let mut skips = Vec::new();
        for t in 0..10 {
            b.tick = t;
            skips.push(b.t6_skips_starve_at(nc));
        }
        for t in 0..100 {
            b.tick = t;
            b.t6_creature_starve_step(near);
            b.t6_creature_starve_step(far);
        }
        json!({"skips": skips, "reserve": [b.guppies[near].hunger, b.guppies[far].hunger]})
    });
    r.run(1886, || {
        let mut b = board(1, 7);
        pet(&mut b, TARO, 200, 200, -1.0);
        let near = bub(&mut b, 220, 220, 2);
        let far = bub(&mut b, 500, 100, 2);
        let mut seq = Vec::new();
        for _ in 0..10 {
            seq.push(b.t6_extra_tick(near));
            b.t6_extra_tick(far);
        }
        json!(seq)
    });
    r.run(1887, || {
        let mut b = board(1, 7);
        pet(&mut b, TARO, 200, 200, -1.0);
        let c = fish(&mut b, Kind::Coralback, 220, 220, -1.0);
        b.guppies[c].hunger = 900;
        {
            let pl = &mut b.guppies[c].t6.as_deref_mut().expect("a Coralback").pearls;
            (pl[0].s, pl[0].p, pl[0].need) = (1, 0, 5000);
            pl[1].p = -9999;
            pl[2].p = -9999;
        }
        for _ in 0..100 {
            b.t6_update_board_only();
        }
        let p = b.guppies[c].t6.as_deref().expect("a Coralback").pearls[0].p;
        let f = bub(&mut b, 210, 230, 2);
        for _ in 0..100 {
            b.t6_timed_drop(f);
        }
        let g = &b.guppies[f];
        json!([
            p,
            g.coin_timer,
            g.t6.as_deref().expect("a Bubblefin").nut_cnt
        ])
    });
}

fn riff(r: &mut Reg) {
    r.run(1888, || {
        let mut b = board(1, 7);
        let k = pet(&mut b, RIFF, 200, 200, -1.0);
        let near = alien(&mut b, 160 + 149, 160, 3, -1.0);
        let far = alien(&mut b, 160 + 150, 160, 3, -1.0);
        b.aliens[far].y = 161.0;
        alien(&mut b, 170, 170, 20, -1.0);
        b.t6_pet_engage(k);
        let mut left = Vec::new();
        for _ in 0..4 {
            let a = &mut b.aliens[near].t6;
            a.tick_slow();
            left.push(json!([a.slow_t, a.speed()]));
        }
        json!(left)
    });
    r.run(1889, || {
        let mut b = board(1, 7);
        let k = pet(&mut b, RIFF, 200, 200, -1.0);
        let a = alien(&mut b, 190, 160, 3, -1.0);
        b.t6_pet_engage(k);
        b.t6w.pets[k].cd = 0;
        b.t6_pet_engage(k);
        engage_n(&mut b, k, 7);
        engage_n(&mut b, k, 1);
        engage_n(&mut b, k, 7);
        while b.aliens[a].t6.paralysed() {}
        json!({"ev": ev(&b), "wave": ev_first(&b, "t6_riff_wave"), "slow": ev_first(&b, "t6_riff_slow")})
    });
    r.run(1890, || {
        let mut b = board(1, 7);
        let k = pet(&mut b, RIFF, 200, 200, -1.0);
        let a = alien(&mut b, 190, 160, 3, -1.0);
        b.t6w.pets[k].cd = 0;
        b.t6_pet_engage(k);
        b.aliens[a].x = 300.0;
        engage_n(&mut b, k, 10);
        ev(&b)
    });
    r.run(1891, || {
        let mut b = board(1, 7);
        let k = pet(&mut b, RIFF, 200, 200, -1.0);
        b.t6w.pets[k].cd = 0;
        let idle = b.t6_pet_engage(k);
        alien(&mut b, 190, 160, 20, -1.0);
        let dead = alien(&mut b, 190, 160, 3, -1.0);
        b.aliens[dead].health = 0.0;
        let par = alien(&mut b, 190, 160, 3, -1.0);
        b.aliens[par].t6.par_t = 50;
        let still = b.t6_pet_engage(k);
        alien(&mut b, 400, 100, 3, -1.0);
        let chase = b.t6_pet_engage(k);
        let p = &b.t6w.pets[k];
        json!([idle, still, chase, p.vx, p.vy])
    });
    data(r, 1892, || {
        let mut b = board(1, 9);
        let k = pet(&mut b, RIFF, 60, 250, -1.0);
        let a = alien(&mut b, 380, 120, 3, -1.0);
        let mut strike_at = -1;
        for t in 0..800 {
            b.tick += 1;
            b.t6_update_pet(k);
            if b.aliens[a].t6.par_t > 0 {
                strike_at = t + 1;
                break;
            }
        }
        let p = &b.t6w.pets[k];
        json!({"strike_at": strike_at, "pos": [p.x, p.y], "clip": p.clip, "fi": p.fi})
    });
    r.run(1893, || {
        let mut b = board(1, 7);
        let a = alien(&mut b, 200, 150, 3, -1.0);
        b.aliens[a].vx = 2.0;
        b.aliens[a].t6.par_t = 2;
        b.aliens[a].t6.slow_t = 9;
        b.update_alien_only(a);
        b.update_alien_only(a);
        b.update_alien_only(a);
        json!([b.aliens[a].x, b.aliens[a].t6.par_t])
    });
}

fn puck(r: &mut Reg) {
    r.run(1894, || {
        let o: Map<String, Value> = [1, 2, 3, 4, 5, 6, 7, 22, 23, 24, 28]
            .iter()
            .map(|k| (k.to_string(), json!(p6::shell_mode(*k))))
            .collect();
        Value::Object(o)
    });
    r.run(1895, || {
        let mut b = board(1, 7);
        death(&mut b, 50, 3, 100.0, 150.0);
        pet(&mut b, PUCK, 200, 358, -1.0);
        death(&mut b, 50, 3, 100.0, 150.0);
        death(&mut b, 50, 3, 100.0, 150.0);
        death(&mut b, 51, 20, 100.0, 150.0);
        death(&mut b, 52, 21, 100.0, 150.0);
        let c = &b.t6w.cores.as_ref().expect("cores")[0];
        json!({"core": {"id": c.id, "alien": c.alien, "kind": c.kind, "x": c.x, "y": c.y,
            "age": c.age, "claim": c.claim}, "ev": ev(&b)})
    });
    r.run(1896, || {
        let mut b = board(1, 4);
        pet(&mut b, PUCK, 200, 358, -1.0);
        let a = alien(&mut b, 300, 150, 5, -1.0);
        b.kill_alien_only(a);
        ev(&b)
    });
    r.run(1897, || {
        let mut b = board(1, 7);
        let k = pet(&mut b, PUCK, 500, 358, -1.0);
        let c = core_for(&mut b, 3, 100.0);
        core_mut(&mut b, c).claim = b.t6w.pets[k].id;
        b.t6_update_cores();
        b.t6w.pets.clear();
        b.t6_update_cores();
        let (mut landed, mut gone) = (-1, -1);
        for t in 0..900 {
            b.t6_update_cores();
            let cores = b.t6w.cores.as_ref().expect("cores");
            if landed < 0 && cores.first().is_some_and(|c| c.y >= 366.0) {
                landed = t + 3;
            }
            if gone < 0 && cores.is_empty() {
                gone = t + 3;
            }
        }
        json!({"landed": landed, "gone": gone})
    });
    r.run(1898, || {
        let mut b = board(1, 7);
        let k = pet(&mut b, PUCK, 200, 358, -1.0);
        b.t6w.pets[k].tcd = Some(100_000);
        let c = core_for(&mut b, 3, 400.0);
        b.t6_pet_engage(k);
        b.t6w.pets[k].x = 345.0;
        b.t6_pet_engage(k);
        core_mut(&mut b, c).y = 330.0;
        b.t6_pet_engage(k);
        engage_n(&mut b, k, 8);
        engage_n(&mut b, k, 1);
        json!({"ev": ev(&b), "shell_ev": ev_first(&b, "t6_puck_shell")})
    });
    r.run(1899, || {
        let mut b = board(1, 7);
        let p1 = pet(&mut b, PUCK, 100, 358, -1.0);
        let p2 = pet(&mut b, PUCK, 300, 358, -1.0);
        b.t6w.pets[p1].tcd = Some(100_000);
        b.t6w.pets[p2].tcd = Some(100_000);
        core_for(&mut b, 3, 400.0);
        let r1 = b.t6_pet_engage(p1);
        let r2 = b.t6_pet_engage(p2);
        json!([r1, r2])
    });
    r.run(1900, || {
        let mut b = board(1, 7);
        let k = pet(&mut b, PUCK, 200, 358, -1.0);
        let a = alien(&mut b, 300, 100, 3, -1.0);
        b.aliens[a].vx = 2.0;
        b.aliens[a].vy = 1.0;
        let mut at = Vec::new();
        for t in 0..1300 {
            let n = b.t6w.traps.as_ref().map_or(0, Vec::len);
            b.t6_pet_engage(k);
            if b.t6w.traps.as_ref().map_or(0, Vec::len) > n {
                at.push(t + 1);
            }
        }
        let tr = &b.t6w.traps.as_ref().expect("traps")[0];
        json!({"at": at, "trap": trap_json(tr), "tcd": b.t6w.pets[k].tcd,
            "ev": ev_first(&b, "t6_trap_set")})
    });
    r.run(1901, || {
        let mut b = board(1, 7);
        let k = pet(&mut b, PUCK, 200, 358, -1.0);
        let a = alien(&mut b, 480, 280, 3, -1.0);
        b.aliens[a].vx = 5.0;
        b.aliens[a].vy = 5.0;
        b.aliens[a].warp = 3;
        b.t6w.pets[k].tcd = Some(1);
        b.t6_pet_engage(k);
        b.aliens[a].warp = 0;
        b.t6_pet_engage(k);
        b.t6w
            .traps
            .as_ref()
            .and_then(|t| t.first())
            .map_or(Value::Null, trap_json)
    });
    r.run(1902, || {
        let mut b = board(1, 7);
        alien(&mut b, 200, 150, 3, -1.0);
        b.t6w.traps = Some(vec![
            Trap {
                id: 900,
                x: 280.0 + 44.0,
                y: 230.0,
                age: 0,
            },
            Trap {
                id: 901,
                x: 500.0,
                y: 120.0,
                age: 0,
            },
        ]);
        b.t6_update_cores();
        let mut gone = -1;
        for t in 0..400 {
            b.t6_update_cores();
            if gone < 0 && b.t6w.traps.as_ref().is_some_and(Vec::is_empty) {
                gone = t + 2;
            }
        }
        json!({"ev": ev(&b), "zap": ev_first(&b, "t6_puck_zap"), "gone": gone})
    });
    r.run(1903, || {
        let mut b = board(1, 7);
        let par = alien(&mut b, 200, 150, 3, -1.0);
        b.aliens[par].t6.par_t = 5;
        let arriving = alien(&mut b, 200, 150, 3, -1.0);
        b.aliens[arriving].warp = 4;
        let dead = alien(&mut b, 200, 150, 3, -1.0);
        b.aliens[dead].health = 0.0;
        alien(&mut b, 200, 150, 20, -1.0);
        b.t6w.traps = Some(vec![Trap {
            id: 900,
            x: 280.0,
            y: 230.0,
            age: 0,
        }]);
        b.t6_update_cores();
        b.aliens.clear();
        let inv = alien(&mut b, 200, 150, 3, -1.0);
        b.aliens[inv].cooldown = 5;
        b.t6_update_cores();
        let healer = alien(&mut b, 0, 100, 7, -1.0);
        b.aliens[healer].invulnerable = true;
        b.t6_hurt(p6::Foe::Alien(healer), 10.0, V2::ZERO);
        ev(&b)
    });
    for (n, kind) in [(1904, 3), (1905, 5), (1906, 6), (1907, 7), (1908, 28)] {
        r.run(n, move || {
            let mut b = board(1, 7);
            let k = shelled(&mut b, kind);
            b.events.clear();
            let a1 = alien(&mut b, 160, 290, 3, -1.0);
            let a2 = alien(&mut b, 400, 100, 6, -1.0);
            let f = bub(&mut b, 300, 200, 1);
            b.guppies[f].hunger = 500;
            let full = bub(&mut b, 100, 200, 1);
            b.guppies[full].hunger = 900;
            for i in 0..4 {
                add_coin(&mut b, 230 + i * 10, 380, 1);
            }
            add_coin(&mut b, 600, 100, 1);
            let (h1, h2) = (b.aliens[a1].health, b.aliens[a2].health);
            for _ in 0..100 {
                b.tick += 1;
                b.t6_pet_engage(k);
            }
            let collected = b.coins.iter().filter(|c| c.collected).count();
            let p = &b.t6w.pets[k];
            json!({"dmg_near": h1 - b.aliens[a1].health, "dmg_healthy": h2 - b.aliens[a2].health,
                "fed": b.guppies[f].hunger - 500, "fed_full": b.guppies[full].hunger - 900,
                "coins": collected, "shell_t": p.shell_t, "v": [p.vx, p.vy],
                "zaps": ev_n(&b, "t6_puck_zap"), "heals": ev_n(&b, "t6_puck_heal")})
        });
    }
    r.run(1909, || {
        let mut b = board(1, 7);
        let k = shelled(&mut b, 3);
        b.t6_pet_engage(k);
        let arriving = alien(&mut b, 160, 290, 3, -1.0);
        b.aliens[arriving].warp = 5;
        b.t6_pet_engage(k);
        b.aliens[arriving].warp = 0;
        b.t6w.pets[k].shell_t = 1;
        b.t6w.pets[k].y = 300.0;
        b.events.clear();
        b.t6_pet_engage(k);
        b.t6_pet_engage(k);
        ev(&b)
    });
    data(r, 1910, || {
        let mut b = board(1, 9);
        let k = pet(&mut b, PUCK, 80, 358, -1.0);
        b.t6w.pets[k].tcd = Some(100_000);
        let c = core_for(&mut b, 6, 420.0);
        core_mut(&mut b, c).y = 366.0;
        let (mut pick, mut shell) = (-1, -1);
        for t in 0..600 {
            b.tick += 1;
            b.t6_update_pet(k);
            let p = &b.t6w.pets[k];
            if pick < 0 && p.carry {
                pick = t + 1;
            }
            if p.shell_t > 0 {
                shell = t + 1;
                break;
            }
        }
        let p = &b.t6w.pets[k];
        json!({"pick": pick, "shell": shell, "x": p.x, "y": p.y, "kind": p.shell})
    });
}

fn anim(r: &mut Reg) {
    r.run(1911, || {
        let o: Map<String, Value> = [
            "", "cast", "pulse", "strike", "take", "pickup", "give", "stash", "throw", "other",
        ]
        .iter()
        .map(|a| (a.to_string(), json!(p6::clip_name("move", a))))
        .collect();
        Value::Object(o)
    });
    for (n, id) in (1912..).zip(IDS) {
        data(r, n, move || {
            let mut o = Map::new();
            for clip in ["move", "turn", "ability", "secondary", "rest", "idle"] {
                if let Some(c) = p6::frames_of(id, clip) {
                    o.insert(
                        clip.into(),
                        json!([c.frames.first(), c.frames.len(), c.fps, c.looping]),
                    );
                }
            }
            Value::Object(o)
        });
    }
    for (n, id) in (1917..).zip(IDS) {
        data(r, n, move || {
            let mut b = board(1, 7);
            let k = pet(&mut b, id, 200, 200, -1.0);
            let p = &mut b.t6w.pets[k];
            p.rt = 2;
            let mut swim = Vec::new();
            for _ in 0..20 {
                p6::animate(p);
                swim.push(p.fi);
            }
            p.vx = 0.3;
            let mut turn = Vec::new();
            let mut n = 0;
            p6::animate(p);
            while p.clip == "turn" && n < 100 {
                turn.push(p.fi);
                p6::animate(p);
                n += 1;
            }
            p.vx = -0.3;
            p6::animate(p);
            let mut guard = 0;
            while p.clip == "turn" && guard < 200 {
                p6::animate(p);
                guard += 1;
            }
            p.vx = 0.0;
            p.act = match id {
                MOMO => "take",
                IRIS => "cast",
                TARO => "pulse",
                RIFF => "strike",
                _ => "pickup",
            };
            let mut abil = Vec::new();
            for _ in 0..30 {
                p6::animate(p);
                abil.push(p.fi);
            }
            json!({"swim": swim, "turn": turn, "ability": abil})
        });
    }
    data(r, 1922, || {
        let mut b = board(1, 7);
        let m = pet(&mut b, MOMO, 200, 200, -1.0);
        let mut o = Map::new();
        let p = &mut b.t6w.pets[m];
        o.insert("food0".into(), v2(p6::socket(p, "food", 0)));
        o.insert("food1".into(), v2(p6::socket(p, "food", 1)));
        o.insert("front".into(), v2(p6::socket(p, "front", -1)));
        o.insert("missing".into(), v2(p6::socket(p, "nope", -1)));
        p.face = 1.0;
        o.insert("front_r".into(), v2(p6::socket(p, "front", -1)));
        let q = pet(&mut b, PUCK, 100, 358, -1.0);
        let p = &mut b.t6w.pets[q];
        o.insert("core".into(), v2(p6::socket(p, "core", -1)));
        p.fi = 22;
        o.insert("core_fi22".into(), v2(p6::socket(p, "core", -1)));
        Value::Object(o)
    });
}
