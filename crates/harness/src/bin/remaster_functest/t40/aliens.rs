//! t_40a_aliens: creation, contact, steering, update, shooting, death, laser hits.
//!
//! Remaster alien fields → ours: delay → `warp`, grace → `eat_delay`, inv →
//! `cooldown`, div → `divisor`, face → `last_vx`, phase → `mode`, hp → `health`,
//! col → `cel`, heal → `invulnerable`, once → `has_submerged`, atk → `fire_anim`,
//! shot / shot_thr → `fire_timer` / `fire_interval`, ptimer / pthr →
//! `state_timer` / `state_period` (kept by the psychosquid only), ix / iy →
//! `widget_x` / `widget_y`. The remaster's `_alien_contact` / `_alien_steer` /
//! `_alien_shoot` are parts of our one-tick `Alien::update` (or `Board::update`
//! for volleys), so those tests run whole ticks.

use super::{alien, bare, coins, fish, hold, new_alien, types};
use crate::reg::{Reg, Skip, ev_counts, ev_types, events_json};
use insaniquarium_sim::Fish;
use insaniquarium_sim::alien::{Alien, AlienOut, DeadAlien, FoodView};
use insaniquarium_sim::bilaterus::{BilOut, Bilaterus};
use insaniquarium_sim::board::Board;
use insaniquarium_sim::missile::Missile;
use serde_json::{Map, Value, json};
use sexy_core::rand::MtRand;

/// One `Alien::update` against `prey`; returns which fish it ate.
fn tick(a: &mut Alien, prey: &[&Fish], rng: &mut MtRand) -> AlienOut {
    let mut out = AlienOut::default();
    a.update(prey, rng, &mut out);
    out
}

/// One Gus update with `foods` and no fish.
fn gus_tick(a: &mut Alien, foods: &[FoodView], rng: &mut MtRand) -> AlienOut {
    let mut out = AlienOut::default();
    a.update_with_food(&[], &[], None, foods, rng, &mut out);
    out
}

/// A pellet (food kind 0) at (x, y) that can be eaten now.
fn pellet(x: i32, y: i32, level: i32) -> FoodView {
    FoodView {
        widget_x: x,
        widget_y: y,
        delay: 0,
        kind: 0,
        level,
    }
}

/// remaster `H.bare(1)` + a guppy at (fx, fy) + an alien of `kind` at (200, 150)
/// (or an Ultravore): does the first contact eat it?
fn bites(kind: i32, prey: impl FnOnce(&mut MtRand) -> Fish) -> bool {
    let mut rng = MtRand::new(1);
    let f = prey(&mut rng);
    let mut a = new_alien(&mut rng, kind, 200, 150, false);
    tick(&mut a, &[&f], &mut rng).ate.is_some()
}

/// The boss fight's pet stand-in (`Board::final_aliens`): a guppy-sized fish at
/// the pet's spot (marked as a pet for the mini's eat box).
fn stand_in(x: i32, y: i32) -> Fish {
    let mut f = Fish::new(0, 0, &mut MtRand::new(0));
    f.kind = insaniquarium_sim::fish::FishKind::Itchy;
    (f.widget_x, f.widget_y) = (x, y);
    (f.x, f.y) = (f64::from(x), f64::from(y));
    f
}

/// Put fish pet `j` at (x, y).
fn place_pet(b: &mut Board, j: usize, x: i32, y: i32) {
    let p = &mut b.fish_pets[j];
    (p.x, p.y) = (f64::from(x), f64::from(y));
    (p.widget_x, p.widget_y) = (x, y);
}

/// A tank-5 board with Cyrax at (bx, by) and Itchy (id 2) at (px, py).
fn boss_board(seed: u32, bx: i32, by: i32, px: i32, py: i32) -> Board {
    let mut b = bare(seed, 5, 1);
    let mut boss = Alien::new(bx, by, 21, &mut b.rng);
    boss.warp = 0;
    b.boss = Some(boss);
    b.add_pet(2);
    place_pet(&mut b, 0, px, py);
    b
}

/// The missiles in flight as `[ix, iy, target, kind]`; the target is the guppy's
/// remaster id (fish are made first, so guppy `j` is id `j + 1`), -1 for a pet.
fn missiles(b: &Board) -> Vec<Value> {
    b.missiles
        .iter()
        .map(|m| {
            let t = b
                .guppies
                .iter()
                .position(|f| f.missile == Some(m.id))
                .map_or(-1, |j| j as i64 + 1);
            json!([m.widget_x, m.widget_y, t, m.kind])
        })
        .collect()
}

/// remaster `t_40a` shooting scenario: bare(9), `nf` guppies on a diagonal, a
/// shooter of `kind` at (200, 150) facing `dir`.
fn shooter(kind: i32, nf: i32, dir: f64) -> Board {
    let mut b = bare(9, 1, 1);
    for i in 0..nf {
        fish(&mut b, 60 + 100 * i, 120 + 40 * i, 0);
    }
    for f in &mut b.guppies {
        f.hunger = 1_000_000;
    }
    let i = alien(&mut b, kind, 200, 150, false);
    let a = &mut b.aliens[i];
    a.vx = dir;
    a.last_vx = dir;
    hold(&mut b);
    b
}

/// Kill a lone alien of `kind` at (300, 150) with cel 4 (seed 13) by a laser click
/// at its centre; Gus (whose click feeds him instead) dies of HP 0 on his update.
fn killed(kind: i32) -> Board {
    let mut b = bare(13, 1, 1);
    let i = alien(&mut b, kind, 300, 150, false);
    hold(&mut b);
    let a = &mut b.aliens[i];
    a.cel = 4;
    if kind == 4 {
        // Gus can't be clicked to death: its death step alone.
        b.kill_alien_only(i);
    } else {
        a.health = 1.0;
        let h = a.size() / 2;
        let (x, y) = (a.widget_x + h, a.widget_y + h);
        b.click(x, y);
    }
    b
}

/// remaster `_alien_death` alone on a fresh alien of `kind` (seed 13).
fn killed_direct(kind: i32) -> Board {
    let mut b = bare(13, 1, 1);
    let i = alien(&mut b, kind, 300, 150, false);
    hold(&mut b);
    b.aliens[i].cel = 4;
    b.kill_alien_only(i);
    b
}

fn dead(b: &Board) -> Vec<Value> {
    b.dead_aliens
        .iter()
        .map(|d| json!([d.kind, d.x, d.y, d.cel, d.facing_right, d.life, d.fade]))
        .collect()
}

/// Laser damage of one shot at (cx, cy) on a fresh 1000-HP alien (seed 17).
fn damage(kind: i32, laser: i32, healing: bool) -> f64 {
    let mut rng = MtRand::new(17);
    let mut a = new_alien(&mut rng, kind, 200, 100, false);
    a.health = 1000.0;
    a.has_submerged = true;
    a.invulnerable = healing;
    let cy = if healing { 180 } else { a.widget_y + 80 };
    a.hit(280, cy, laser, &mut rng);
    1000.0 - a.health
}

/// The 3×3 knockback grid on a 1000-HP alien standing still.
fn knockback(kind: i32) -> Value {
    let mut o = Map::new();
    for ry in [30, 80, 130] {
        for rx in [30, 80, 130] {
            let mut rng = MtRand::new(17);
            let mut a = new_alien(&mut rng, kind, 200, 100, false);
            a.health = 1000.0;
            a.has_submerged = true;
            (a.vx, a.vy) = (0.0, 0.0);
            a.hit(200 + rx, a.widget_y + ry, 2, &mut rng);
            o.insert(format!("{rx},{ry}"), json!([a.vx, a.vy]));
        }
    }
    Value::Object(o)
}

fn hp_lost(a: &Alien) -> f64 {
    a.max_health - a.health
}

pub fn register(r: &mut Reg) {
    // --- creation ---
    // remaster: 1057 is the Abyss Jaw (docs/remaster-port/tank6-jaw-pets.md).
    for (n, kind) in (1046..1054).chain([1057]).zip([1, 2, 3, 4, 5, 6, 7, 20, 28]) {
        r.partial(n, move || {
            // `new_alien` on a new board (the ctor and the board's settings).
            let a = bare(7, 1, 1).new_alien(300, 150, kind);
            let mut o = json!({
                "w": a.size(), "h": a.size(), "div": a.divisor, "hp": a.health,
                "grace": a.eat_delay, "inv": a.cooldown, "delay": a.warp, "x": a.x, "y": a.y,
                "iy": a.widget_y, "vx": a.vx, "face": a.last_vx, "phase": a.mode,
                "shot_thr": a.fire_interval,
            });
            o["ptimer"] = json!(a.state_timer);
            o["pthr"] = json!(a.state_period);
            o["has_jaw_state"] = json!(a.t6.jaw.is_some());
            o
        });
    }
    r.skip_range(
        1054,
        1056,
        Skip::RemasterOnly,
        "tank-6 alien types 22/23/24",
    );
    r.skip(1058, Skip::RemasterOnly, "difficulty levels");
    r.partial(1059, || {
        let mut o = Map::new();
        for kind in [1, 2, 3, 4, 5, 6, 7, 20, 21] {
            let a = Alien::new(100, 100, kind, &mut MtRand::new(3));
            o.insert(kind.to_string(), json!(a.health));
        }
        Value::Object(o)
    });
    r.skip_range(1060, 1062, Skip::RemasterOnly, "difficulty levels");
    // Cyrax's summon and mini counters (`c1dc`, `c1e0`) live on our board.
    for n in [1063, 1064] {
        r.run(n, || {
            let mut b = bare(3, 5, 1);
            let a = Alien::new(100, 100, 21, &mut b.rng);
            b.boss = Some(a);
            json!({"hp": b.boss.as_ref().unwrap().health, "c1dc": b.boss_summon, "c1e0": b.boss_mini})
        });
    }
    r.skip_range(1065, 1069, Skip::RemasterOnly, "boss_relief retry assist");
    r.run(1070, || {
        let v: Vec<Value> = (1..=10)
            .map(|s| {
                let a = Alien::new(300, 150, 1, &mut MtRand::new(s));
                json!([a.vx, a.last_vx, a.mode])
            })
            .collect();
        json!(v)
    });
    r.run(1071, || {
        let v: Vec<f64> = (1..=10)
            .map(|s| Alien::new(300, 150, 20, &mut MtRand::new(s)).divisor)
            .collect();
        json!(v)
    });

    // --- targeting (remaster helper functions) ---
    r.run(1072, || {
        let mut rng = MtRand::new(1);
        let f = Fish::new(100, 200, &mut rng);
        let u = Fish::new_ultravore(50, 60, &mut rng);
        let c = |f: &Fish| [f.widget_x + f.size() / 2, f.widget_y + f.size() / 2];
        json!([c(&f), c(&u)])
    });
    r.skip_range(
        1073,
        1082,
        Skip::NoEquivalent,
        "target pickers (_sheltered/_alien_target/_missile_target) are inside \
         Alien::update and Board's volley; covered by 1143-1148 and 1165-1169",
    );

    // --- contact ---
    r.partial(1083, || {
        let mut b = bare(1, 1, 1);
        fish(&mut b, 240, 190, 0);
        alien(&mut b, 1, 200, 150, false);
        hold(&mut b);
        b.update_alien_only(0);
        json!({"fish": b.guppies.len(), "hp": b.aliens[0].health, "events": events_json(&b.events)})
    });
    for (n, (dx, dy)) in (1084..).zip([
        (44, 0),
        (45, 0),
        (-44, 0),
        (-45, 0),
        (0, 64),
        (0, 65),
        (0, -64),
        (0, -65),
    ]) {
        r.run(n, move || {
            json!(bites(1, |rng| Fish::new(240 - dx, 190 - dy, rng)))
        });
    }
    for (n, (dx, dy)) in (1092..).zip([(69, 0), (70, 0), (0, 84), (0, 85)]) {
        r.run(n, move || {
            json!(bites(1, |rng| Fish::new_ultravore(200 - dx, 150 - dy, rng)))
        });
    }
    r.skip(
        1096,
        Skip::NoEquivalent,
        "our Virtual Tank has no aliens at all",
    );
    r.skip(1097, Skip::RemasterOnly, "qa_immortal_fish debug flag");
    r.skip(1098, Skip::RemasterOnly, "tank-6 alien type 22");
    r.run(1099, || {
        let mut rng = MtRand::new(1);
        let mut prey = vec![Fish::new(240, 190, &mut rng), Fish::new(245, 195, &mut rng)];
        let mut a = new_alien(&mut rng, 1, 200, 150, false);
        let mut counts = Vec::new();
        for _ in 0..2 {
            let refs: Vec<&Fish> = prey.iter().collect();
            if let Some(i) = tick(&mut a, &refs, &mut rng).ate {
                prey.remove(i);
            }
            counts.push(prey.len());
        }
        json!(counts)
    });
    // The bite alone (`Board::alien_contact_only`, `_alien_contact`).
    r.run(1100, || {
        let mut b = bare(1, 1, 1);
        fish(&mut b, 240, 190, 0);
        b.create_missile_only(50, 50, (0, 0), 0);
        alien(&mut b, 1, 200, 150, false);
        b.alien_contact_only(0);
        json!({"missiles": b.missiles.len(), "events": ev_types(&b.events),
            "fish_missile_null": b.guppies.iter().all(|f| f.missile.is_none())})
    });
    // Gus eating food: our food level 0-3 is the remaster's nutrition.
    for (n, level) in (1101..).zip(0..4) {
        r.run(n, move || {
            let mut b = bare(5, 1, 1);
            alien(&mut b, 4, 200, 150, false);
            let f = insaniquarium_sim::food::Food::new_pellet(260, 210, level, &mut b.rng);
            b.foods.push(f);
            b.alien_contact_only(0);
            let a = &b.aliens[0];
            json!({"hp_lost": hp_lost(a), "inv": a.cooldown, "events": events_json(&b.events),
                "rand_next": b.rng.next_u31()})
        });
    }
    r.skip_range(1105, 1107, Skip::RemasterOnly, "tank-6 food categories 3-5");
    r.run(1108, || {
        let mut rng = MtRand::new(5);
        let mut a = new_alien(&mut rng, 4, 200, 150, false);
        let mut food = vec![pellet(260, 210, 0)];
        let mut n = Vec::new();
        let step = |a: &mut Alien, food: &mut Vec<FoodView>, rng: &mut MtRand| {
            if gus_tick(a, food, rng).ate_food.is_some() {
                food.clear();
            }
            food.len()
        };
        a.cooldown = 6;
        n.push(step(&mut a, &mut food, &mut rng));
        a.cooldown = 5;
        food[0].delay = 3;
        n.push(step(&mut a, &mut food, &mut rng));
        food[0].delay = 0;
        n.push(step(&mut a, &mut food, &mut rng));
        json!([n[0], n[1], n[2], a.health])
    });
    for (n, dx) in (1109..).zip([-25, -24, 64, 65]) {
        r.run(n, move || {
            let mut rng = MtRand::new(5);
            let mut a = new_alien(&mut rng, 4, 200, 150, false);
            let out = gus_tick(&mut a, &[pellet(280 - dx, 230, 0)], &mut rng);
            json!(out.ate_food.is_some())
        });
    }
    r.run(1113, || {
        let mut rng = MtRand::new(5);
        let mut a = new_alien(&mut rng, 4, 200, 150, false);
        a.eat_delay = 50;
        let f = Fish::new(240, 190, &mut rng);
        let n1 = if tick(&mut a, &[&f], &mut rng).ate.is_some() {
            0
        } else {
            1
        };
        a.eat_delay = 0;
        let n2 = if n1 == 0 || tick(&mut a, &[&f], &mut rng).ate.is_some() {
            0
        } else {
            1
        };
        json!([n1, n2])
    });
    r.run(1114, || {
        let mut b = boss_board(1, 0, 100, 240, 190);
        fish(&mut b, 240, 190, 0);
        alien(&mut b, 1, 200, 150, false);
        b.alien_contact_only(0);
        json!({
            "pets": b.fish_pets.len() + b.pets.len(),
            "pets_lost": b.pets_lost,
            "fish_left": b.guppies.len(),
            "events": ev_types(&b.events),
        })
    });
    r.run(1115, || {
        let mut b = bare(1, 1, 1);
        b.add_pet(2);
        place_pet(&mut b, 0, 240, 190);
        alien(&mut b, 1, 200, 150, false);
        hold(&mut b);
        b.update();
        json!({"pets": b.fish_pets.len() + b.pets.len(), "pets_lost": b.pets_lost})
    });
    for (n, (kind, dx, dy)) in (1116..).zip([
        (1, 44, 64),
        (1, 45, 0),
        (1, 0, 65),
        (20, 29, 29),
        (20, 30, 0),
        (20, 0, 30),
    ]) {
        r.run(n, move || {
            let mut rng = MtRand::new(1);
            let mut a = new_alien(&mut rng, kind, 200, 150, false);
            let h = a.size() / 2;
            let p = stand_in(200 + h - 40 - dx, 150 + h - 40 - dy);
            json!(tick(&mut a, &[&p], &mut rng).ate.is_some())
        });
    }
    r.skip(
        1122,
        Skip::NoEquivalent,
        "remaster _lose_pet helper; pet loss covered by 1114",
    );

    // --- steering ---
    for (n, (fx, fy)) in (1123..).zip([(400, 300), (20, 90), (240, 190)]) {
        r.run(n, move || {
            let mut rng = MtRand::new(1);
            let f = Fish::new(fx, fy, &mut rng);
            let mut a = new_alien(&mut rng, 1, 200, 150, false);
            (a.vx, a.vy) = (0.0, 0.0);
            let mut seq = Vec::new();
            for i in 0..25 {
                a.eat_delay = 5;
                tick(&mut a, &[&f], &mut rng);
                if matches!(i, 0 | 9 | 24) {
                    seq.push(json!([a.vx, a.vy]));
                }
            }
            json!(seq)
        });
    }
    r.run(1126, || {
        let mut rng = MtRand::new(1);
        let mut a = new_alien(&mut rng, 4, 200, 100, false);
        (a.vx, a.vy) = (0.0, 0.0);
        let mut down = Vec::new();
        for i in 0..15 {
            gus_tick(&mut a, &[pellet(500, 400, 0)], &mut rng);
            if i == 0 || i == 14 {
                down.push(json!([a.vx, a.vy]));
            }
        }
        for _ in 0..60 {
            gus_tick(&mut a, &[pellet(0, 50, 0)], &mut rng);
        }
        json!({"down": down, "up_after_60": [a.vx, a.vy]})
    });
    r.run(1127, || {
        let mut rng = MtRand::new(1);
        let f = Fish::new(205, 155, &mut rng);
        let mut o = Map::new();
        for kind in [1, 20] {
            let mut a = Alien::new(200, 150, kind, &mut rng);
            a.warp = 0;
            (a.vx, a.vy) = (0.0, 0.0);
            tick(&mut a, &[&f], &mut rng);
            o.insert(kind.to_string(), json!([a.vx, a.vy]));
        }
        Value::Object(o)
    });
    r.run(1128, || {
        let mut rng = MtRand::new(1);
        let f = Fish::new(240, 190, &mut rng);
        let mut a = new_alien(&mut rng, 1, 200, 150, false);
        a.eat_delay = 1;
        let n1 = if tick(&mut a, &[&f], &mut rng).ate.is_some() {
            0
        } else {
            1
        };
        a.eat_delay = 0;
        let n2 = if n1 == 0 || tick(&mut a, &[&f], &mut rng).ate.is_some() {
            0
        } else {
            1
        };
        json!([n1, n2])
    });
    r.skip_range(
        1129,
        1130,
        Skip::NoEquivalent,
        "remaster _alien_hunt dispatcher; hunting covered by 1143-1148, boss summons by 1163",
    );

    // --- update ---
    r.run(1131, || {
        let mut rng = MtRand::new(11);
        let mut a = new_alien(&mut rng, 1, 300, 150, true);
        let xs: Vec<f64> = (0..18)
            .map(|_| {
                tick(&mut a, &[], &mut rng);
                a.x
            })
            .collect();
        json!({"xs": xs, "delay": a.warp, "grace": a.eat_delay, "vx": a.vx})
    });
    for (n, kind) in (1132..).zip([1, 2, 3, 4, 5, 6, 7, 20]) {
        r.partial(n, move || {
            let mut b = bare(21, 1, 1);
            alien(&mut b, kind, 300, 150, true);
            hold(&mut b);
            let mut snap = Vec::new();
            for i in 0..400 {
                b.update_alien_only(0);
                let a = &b.aliens[0];
                if matches!(i, 49 | 149 | 399) {
                    snap.push(json!([a.x, a.y, a.vx, a.vy, a.cel, a.mode]));
                }
            }
            let a = &b.aliens[0];
            json!({"snap": snap, "heal": a.invulnerable, "div": a.divisor,
                "events": ev_counts(&b.events)})
        });
    }
    r.skip_range(
        1140,
        1142,
        Skip::RemasterOnly,
        "tank-6 alien types 22/23/24",
    );
    for (n, kind) in (1143..).zip([1, 2, 3, 4, 7, 20]) {
        r.partial(n, move || {
            let mut b = bare(21, 1, 1);
            fish(&mut b, 450, 250, 0);
            alien(&mut b, kind, 50, 100, true);
            hold(&mut b);
            let mut eaten = -1;
            for i in 0..1500 {
                b.update_alien_only(0);
                if b.guppies.is_empty() {
                    eaten = i + 1;
                    break;
                }
            }
            let a = &b.aliens[0];
            json!({"eaten_at": eaten, "x": a.x, "y": a.y, "hp": a.health,
                "events": ev_counts(&b.events)})
        });
    }
    r.skip_range(
        1149,
        1151,
        Skip::RemasterOnly,
        "tank-6 alien types 22/23/24",
    );
    r.run(1152, || {
        let mut o = Map::new();
        for kind in [1, 20] {
            let row: Vec<Value> = [(900, 900), (-300, -300)]
                .iter()
                .map(|&(x, y)| {
                    let mut rng = MtRand::new(2);
                    let mut a = new_alien(&mut rng, kind, x, y, false);
                    (a.vx, a.vy, a.tvx, a.tvy) = (0.0, 0.0, 0.0, 0.0);
                    a.mode = 5;
                    tick(&mut a, &[], &mut rng);
                    json!([a.widget_x, a.widget_y])
                })
                .collect();
            o.insert(kind.to_string(), json!(row));
        }
        Value::Object(o)
    });
    r.skip(1153, Skip::RemasterOnly, "wide (1120 px) tank");
    r.partial(1154, || {
        let mut b = bare(4, 1, 1);
        alien(&mut b, 7, 300, 150, false);
        hold(&mut b);
        let mut flips = Vec::new();
        for i in 0..1300 {
            let was = b.aliens[0].invulnerable;
            b.update_alien_only(0);
            let a = &b.aliens[0];
            if a.invulnerable != was {
                flips.push(json!([
                    i + 1,
                    a.invulnerable,
                    a.divisor,
                    a.state_timer,
                    a.has_submerged
                ]));
            }
        }
        json!({"flips": flips, "events": ev_counts(&b.events)})
    });
    r.skip_range(
        1155,
        1156,
        Skip::RemasterOnly,
        "tank-6 paralysis / slow pets",
    );
    r.partial(1157, || {
        let mut b = bare(4, 1, 1);
        let i = alien(&mut b, 3, 300, 150, false);
        b.aliens[i].health = 0.0;
        hold(&mut b);
        b.update_alien_only(i);
        json!({"aliens": b.aliens.len(), "coins": coins(&b), "dead": b.dead_aliens.len(),
            "events": ev_types(&b.events)})
    });
    r.skip_range(1158, 1161, Skip::RemasterOnly, "brutal difficulty");
    r.skip(1162, Skip::RemasterOnly, "tank-6 JAW (type 28)");
    r.partial(1163, || {
        let mut b = boss_board(4, 200, 150, 500, 350);
        let mut at = Vec::new();
        for i in 0..160 {
            let n = b.aliens.len();
            b.update_boss_only();
            if b.aliens.len() != n {
                at.push(i + 1);
            }
        }
        let boss = b.boss.as_ref().map(|a| json!([a.x, a.y, a.cel]));
        json!({"spawn_ticks": at, "types": types(&b), "boss": boss})
    });

    // --- shooting (the alien's shot step alone, as the remaster tests) ---
    for (n, nf) in (1164..).zip([0, 1, 2, 3, 5]) {
        r.partial(n, move || {
            let mut b = shooter(5, nf, 1.0);
            let a = &mut b.aliens[0];
            a.fire_timer = a.fire_interval;
            b.alien_shoot_only(0);
            let a = &b.aliens[0];
            json!({
                "missiles": missiles(&b), "shot": a.fire_timer, "shot_thr": a.fire_interval,
                "iy": a.widget_y, "atk": a.fire_anim, "events": ev_types(&b.events),
            })
        });
    }
    r.run(1169, || {
        let mut b = shooter(5, 3, -1.0);
        let a = &mut b.aliens[0];
        a.fire_timer = a.fire_interval;
        b.alien_shoot_only(0);
        let v: Vec<[i32; 2]> = b
            .missiles
            .iter()
            .map(|m| [m.widget_x, m.widget_y])
            .collect();
        json!(v)
    });
    r.run(1170, || {
        let mut b = shooter(5, 3, 1.0);
        let mut at = Vec::new();
        for i in 0..500 {
            b.alien_shoot_only(0);
            if !b.missiles.is_empty() {
                at.push(i + 1);
            }
            b.missiles.clear();
            for f in &mut b.guppies {
                f.missile = None;
            }
        }
        json!(at)
    });
    r.partial(1171, || {
        let mut b = shooter(6, 3, 1.0);
        let (mut windup, mut fire) = (-1, -1);
        for i in 0..120 {
            b.alien_shoot_only(0);
            if windup < 0 && b.aliens[0].fire_anim > 0 {
                windup = i + 1;
            }
            if fire < 0 && !b.missiles.is_empty() {
                fire = i + 1;
                break;
            }
        }
        let ms: Vec<[i32; 3]> = b.missiles.iter().map(|m| [m.widget_x, m.widget_y, m.kind]).collect();
        json!({
            "windup_tick": windup, "fire_tick": fire,
            "shot_thr": b.aliens[0].fire_interval, "atk": b.aliens[0].fire_anim,
            "missiles": ms, "events": ev_types(&b.events),
        })
    });
    r.run(1172, || {
        let mut b = shooter(6, 3, -1.0);
        let a = &mut b.aliens[0];
        a.fire_timer = a.fire_interval;
        b.alien_shoot_only(0);
        let v: Vec<[i32; 2]> = b
            .missiles
            .iter()
            .map(|m| [m.widget_x, m.widget_y])
            .collect();
        json!(v)
    });
    r.skip(
        1173,
        Skip::NoEquivalent,
        "remaster _alien_shoot counter in isolation; the wind-up is covered by 1171",
    );
    r.run(1174, || {
        let mut rng = MtRand::new(9);
        let mut d = new_alien(&mut rng, 5, 200, 150, false);
        d.fire_timer = 500;
        let mut volleys = 0;
        volleys += i32::from(tick(&mut d, &[], &mut rng).volley.is_some());
        let f = Fish::new(60, 120, &mut rng);
        let mut s = new_alien(&mut rng, 1, 200, 150, false);
        s.fire_timer = 500;
        s.eat_delay = 100;
        volleys += i32::from(tick(&mut s, &[&f], &mut rng).volley.is_some());
        json!({
            "destructor_no_fish_shot": d.fire_timer, "sylvester_shot": s.fire_timer,
            "missiles": volleys,
        })
    });
    r.run(1175, || {
        let mut b = boss_board(9, 0, 100, 500, 300);
        let i = alien(&mut b, 5, 200, 150, false);
        let a = &mut b.aliens[i];
        a.fire_timer = a.fire_interval;
        b.update();
        let pet = if b.pet_targets.is_empty() {
            Value::Null
        } else {
            json!("fpet")
        };
        json!({"missiles": b.missiles.len(), "target_is_pet": pet})
    });
    r.skip_range(1176, 1177, Skip::RemasterOnly, "brutal difficulty");
    r.skip_range(
        1178,
        1196,
        Skip::NoEquivalent,
        "remaster _alien_animate; our animation is private to Alien::update, its cels \
         are compared in 1132-1139",
    );

    // --- death ---
    for (n, kind) in (1197..).zip([1, 2, 3, 4, 5, 6, 7, 20]) {
        r.partial(n, move || {
            let mut b = killed_direct(kind);
            json!({"aliens_left": types(&b), "coins": coins(&b), "dead": dead(&b),
                "events": events_json(&b.events), "rand_next": b.rng.next_u31()})
        });
    }
    r.skip_range(
        1205,
        1207,
        Skip::RemasterOnly,
        "tank-6 alien types 22/23/24",
    );
    r.partial(1208, || {
        let mut b = boss_board(13, 0, 100, 500, 350);
        let i = alien(&mut b, 3, 300, 150, false);
        b.kill_alien_only(i);
        json!({"coins": b.coins.len(), "dead": b.dead_aliens.len(), "events": ev_types(&b.events)})
    });
    r.partial(1209, || {
        let mut b = killed(3);
        b.click(380, 230);
        json!({"coins": b.coins.len(), "dead": b.dead_aliens.len()})
    });
    r.skip(1210, Skip::RemasterOnly, "tank-6 alien type 23");
    r.partial(1211, || {
        let mut b = boss_board(13, 200, 150, 500, 350);
        b.fish_pets.clear();
        alien(&mut b, 1, 100, 100, false);
        alien(&mut b, 20, 100, 100, false);
        let mut out = BilOut::default();
        let bil = Bilaterus::new(300, 200, &mut b.rng, &mut out);
        b.bilaterus.push(bil);
        b.events.clear();
        b.boss_death_only();
        let unlocked = b.shop.unlocked_slots();
        json!({
            "types": types(&b), "unlocked": unlocked, "coins": b.coins.len(),
            "dead": b.dead_aliens.len(), "defeated": b.boss.is_none(),
            "events": ev_types(&b.events),
        })
    });
    r.skip_range(
        1212,
        1213,
        Skip::RemasterOnly,
        "tank-6 pets / alien type 24",
    );
    for (n, kind) in (1214..).zip([1, 5, 6]) {
        r.partial(n, move || {
            let mut b = killed_direct(kind);
            b.events.clear();
            let mut snap = Vec::new();
            let mut n = 0;
            while !b.dead_aliens.is_empty() && n < 500 {
                b.update_dead_aliens_only();
                n += 1;
                if let Some(d) = b.dead_aliens.first()
                    && matches!(n, 1 | 21 | 60 | 125)
                {
                    snap.push(json!([d.x, d.y, d.vy, d.fade, d.life]));
                }
            }
            json!({"ticks": n, "snap": snap, "events": ev_counts(&b.events),
                "rand_next": b.rng.next_u31()})
        });
    }
    r.run(1217, || {
        let v: Vec<Value> = [900, -200]
            .iter()
            .map(|&x| {
                let mut d = DeadAlien::new(x, 100, 0, 1, true);
                d.drift_with(true);
                // The remaster's `px`: the x before the update.
                json!([d.x, f64::from(x), d.vx])
            })
            .collect();
        json!(v)
    });

    // --- laser hits ---
    for (n, laser) in (1218..).zip(1..=12) {
        r.run(n, move || {
            // The hint comes from a click on a healing squid (Board::shoot).
            let mut b = bare(17, 1, 1);
            b.laser = laser;
            let i = alien(&mut b, 7, 200, 100, false);
            b.aliens[i].invulnerable = true;
            b.click(280, 180);
            let hint = if b.message.timer > 0 {
                json!(b.message.text)
            } else {
                Value::Null
            };
            json!({
                "1": damage(1, laser, false), "5": damage(5, laser, false),
                "6": damage(6, laser, false), "7": damage(7, laser, false),
                "healing_squid": damage(7, laser, true), "hint": hint,
            })
        });
    }
    r.run(1230, || {
        let mut rng = MtRand::new(17);
        let mut a = new_alien(&mut rng, 1, 200, 100, false);
        let mut o = Vec::new();
        for (x, y) in [
            (200, 150),
            (201, 101),
            (359, 259),
            (360, 150),
            (250, 100),
            (250, 260),
        ] {
            a.cooldown = 0;
            let hp = a.health;
            a.hit(x, y, 2, &mut rng);
            o.push(hp - a.health);
        }
        a.cooldown = 1;
        let r = a.hit(280, 180, 2, &mut rng).unwrap_or(false);
        json!({"damage_by_point": o, "invulnerable_hit": r})
    });
    for (n, kind) in (1231..).zip([1, 7, 5, 6]) {
        r.run(n, move || knockback(kind));
    }
    r.run(1235, || {
        let mut rng = MtRand::new(17);
        let mut a = new_alien(&mut rng, 5, 200, 100, false);
        a.vx = 0.25;
        a.fire_anim = 5;
        a.hit(230, a.widget_y + 30, 2, &mut rng);
        json!({"vx": a.vx, "hp_lost": hp_lost(&a)})
    });
    r.skip(
        1236,
        Skip::NoEquivalent,
        "remaster event payloads of hit_alien; clicks covered by 1245",
    );
    r.partial(1237, || {
        let mut b = bare(17, 1, 1);
        let i = alien(&mut b, 1, 200, 100, false);
        b.aliens[i].health = 6.0;
        b.click(280, 180);
        json!({"killed": b.aliens.is_empty(), "aliens": b.aliens.len(), "coins": coins(&b),
            "events": ev_types(&b.events)})
    });
    r.partial(1238, || {
        let mut o = Map::new();
        for kind in [1, 2, 3, 4, 5, 6, 20] {
            let mut rng = MtRand::new(17);
            let mut a = new_alien(&mut rng, kind, 200, 100, false);
            let mut n = 0;
            while n < 500 {
                a.cooldown = 0;
                n += 1;
                if a.hit(a.x as i32 + 20, a.y as i32 + 20, 2, &mut rng) == Some(true) {
                    break;
                }
            }
            o.insert(kind.to_string(), json!(n));
        }
        Value::Object(o)
    });
    r.run(1239, || {
        let mut b = bare(17, 1, 1);
        let i = alien(&mut b, 7, 200, 100, false);
        b.aliens[i].health = 103.0;
        b.click(280, 180);
        let a = &b.aliens[i];
        let s1 = json!([
            a.health,
            a.invulnerable,
            a.has_submerged,
            a.fire_anim,
            a.state_timer
        ]);
        b.aliens[i].cooldown = 0;
        b.click(280, 180);
        let s2 = json!([b.aliens[i].health, b.message.text, b.message.flash]);
        b.aliens[i].invulnerable = false;
        b.aliens[i].cooldown = 0;
        b.click(280, 180);
        let a = &b.aliens[i];
        json!({"after_trigger": s1, "shot_while_healing": s2, "later": [a.health, a.invulnerable]})
    });
    r.skip_range(1240, 1241, Skip::RemasterOnly, "tank-6 warden / pet 25");
    r.partial(1242, || {
        let mut b = boss_board(17, 200, 100, 500, 350);
        if let Some(boss) = &mut b.boss {
            boss.cooldown = 0;
        }
        b.laser = 10;
        b.click(280, 180);
        let boss = b.boss.as_ref().unwrap();
        json!({"hp": boss.health, "inv": boss.cooldown, "events": ev_types(&b.events)})
    });
    r.skip(
        1243,
        Skip::NoEquivalent,
        "remaster last_click_ms bookkeeping; clicks covered by 1244-1246",
    );
    r.partial(1244, || {
        let mut b = bare(19, 1, 1);
        let i = alien(&mut b, 1, 300, 0, false);
        b.events.clear();
        b.click(380, 40);
        let y40 = json!([b.events.len(), b.remaster_state.last_click_ms]);
        b.click(380, 41);
        json!({"hp_lost": hp_lost(&b.aliens[i]), "y40": y40, "y41": ev_types(&b.events)})
    });
    r.partial(1245, || {
        let mut b = bare(19, 1, 1);
        let i = alien(&mut b, 1, 300, 100, false);
        b.click(380, 180);
        let a = &b.aliens[i];
        json!({"hp_lost": hp_lost(a), "inv": a.cooldown, "events": ev_types(&b.events)})
    });
    r.partial(1246, || {
        let mut b = bare(19, 1, 1);
        alien(&mut b, 1, 300, 100, false);
        alien(&mut b, 3, 310, 110, false);
        b.click(380, 180);
        let both = [hp_lost(&b.aliens[0]), hp_lost(&b.aliens[1])];
        for a in &mut b.aliens {
            a.cooldown = 0;
        }
        b.aliens[0].health = 1.0;
        let hp2 = b.aliens[1].health;
        b.click(380, 180);
        let left = b.aliens.last().map_or(0.0, |a| hp2 - a.health);
        json!({"both": both, "after_kill": [b.aliens.len(), left], "events": ev_types(&b.events)})
    });
    r.partial(1247, || {
        let mut b = bare(19, 4, 2);
        let mut out = BilOut::default();
        let bil = Bilaterus::new(300, 200, &mut b.rng, &mut out);
        b.bilaterus.push(bil);
        b.has_aliens = true;
        let h = b.bilaterus[0].head_a.as_ref().unwrap();
        let (hp, x, y) = (h.hp, h.x as i32 + 40, h.y as i32 + 40);
        b.click(x, y);
        let now = b.bilaterus[0].head_a.as_ref().map_or(0.0, |h| h.hp);
        json!({"hp_lost": hp - now, "events": ev_types(&b.events)})
    });
    r.partial(1248, || {
        let mut b = bare(19, 1, 1);
        fish(&mut b, 500, 300, 0);
        let id = b.next_missile_id;
        b.next_missile_id += 1;
        let mut m = Missile::new_missile(100, 100, id, &mut b.global_rng);
        m.launch = 0;
        b.missiles.push(m);
        b.guppies[0].missile = Some(id);
        b.click(140, 140);
        json!({"fish_free": b.guppies[0].missile.is_none(), "events": ev_types(&b.events)})
    });
    r.skip(1249, Skip::RemasterOnly, "tank-6 JAW (type 28)");
    r.skip(
        1250,
        Skip::NoEquivalent,
        "remaster _count_events helper (event queue)",
    );
}
