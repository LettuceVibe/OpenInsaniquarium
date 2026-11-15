//! t_40b_waves_missiles: the wave countdown, spawning, re-rolls and missiles.
//!
//! The remaster's `_step_wave` / `_spawn_wave` / `_reroll_selector` are one part of
//! our `Board::update` (`update_waves`), so these tests step whole board ticks.
//! Each of our ticks makes the ambient-bubble draw before the waves, which the
//! remaster's isolated step does not. Remaster names → ours: alien_type →
//! `wave_kind`, wave_timer → `wave_countdown`, wave_xy → `wave_a`, `wave_b`,
//! wave_count → `waves`, weapon → `laser`; missile cnt → `launch`, flag →
//! `bounced`, frame → `cel`, rot → `spin`, div → `divisor`, mkind → `kind`.

use super::{alien, bare, fish, hold, level, types};
use crate::reg::{Reg, Skip, ev_tuples, ev_types, events_json};
use insaniquarium_sim::alien::Alien;
use insaniquarium_sim::bilaterus::{BilOut, Bilaterus};
use insaniquarium_sim::board::Board;
use insaniquarium_sim::event::Val;
use insaniquarium_sim::missile::{Missile, MissileStep};
use insaniquarium_sim::sound::Sound;
use serde_json::{Map, Value, json};
use sexy_core::rand::MtRand;

/// remaster `_alien_list`: `[kind, ix, iy]`, a bilaterus as its first head.
fn alien_list(b: &Board) -> Vec<Value> {
    let mut v: Vec<Value> = b
        .aliens
        .iter()
        .map(|a| json!([a.kind, a.widget_x, a.widget_y]))
        .collect();
    for bil in &b.bilaterus {
        if let Some(h) = &bil.head_a {
            v.push(json!([8, h.x as i32, h.y as i32]));
        }
    }
    if let Some(a) = &b.boss {
        v.push(json!([21, a.widget_x, a.widget_y]));
    }
    v
}

fn wave_xy(b: &Board) -> [i32; 4] {
    [b.wave_a.0, b.wave_a.1, b.wave_b.0, b.wave_b.1]
}

/// One board tick; returns the remaster events our sounds stand for (warning =
/// AWOOGA, sonar = Blip's ping, explode = a missile's blast).
fn tick(b: &mut Board) -> Vec<&'static str> {
    tick_with(b, Board::update)
}

/// The remaster's `_step_wave(b)` alone (`Board::step_wave`), with its events.
fn wave_tick(b: &mut Board) -> Vec<&'static str> {
    tick_with(b, Board::step_wave)
}

fn tick_with(b: &mut Board, f: fn(&mut Board)) -> Vec<&'static str> {
    let n = b.sounds.len();
    f(b);
    b.sounds[n..]
        .iter()
        .filter_map(|p| match p.sound {
            Sound::Awooga => Some("warning"),
            Sound::Sonar => Some("sonar"),
            Sound::Explode => Some("explode"),
            _ => None,
        })
        .collect()
}

/// Close whatever dialog a wave raised (the one-time alien hints).
fn dismiss(b: &mut Board) {
    b.dialog = None;
    b.paused = false;
}

/// A missile linked to guppy `j` (kind 0 or 1), its launch counter at 0.
fn missile_at(b: &mut Board, x: i32, y: i32, j: usize, kind: i32) -> usize {
    let id = b.next_missile_id;
    b.next_missile_id += 1;
    // As the board makes it under the remaster's rules (row from its stream).
    let mut m = if kind == 0 {
        Missile::new_missile(x, y, id, &mut b.rng)
    } else {
        Missile::new_missile_k1(x, y, id, &mut b.rng)
    }
    .remastered();
    m.launch = 0;
    b.missiles.push(m);
    b.guppies[j].missile = Some(id);
    b.missiles.len() - 1
}

/// A lone missile of `kind` at (x, y), launch counter at 0.
fn lone(kind: i32, x: i32, y: i32) -> Missile {
    let mut g = MtRand::new(3);
    let mut m = if kind == 0 {
        Missile::new_missile(x, y, 1, &mut g)
    } else {
        Missile::new_missile_k1(x, y, 1, &mut g)
    }
    .remastered();
    m.launch = 0;
    m
}

/// The batted-ball scenario: bare(6), a guppy at (fx, fy) the ball chases, the
/// ball at (mx, my) clicked at (cx, cy).
fn batted(fx: i32, fy: i32, mx: i32, my: i32, cx: i32, cy: i32) -> Board {
    batted_at(fx, fy, mx, my, cx, cy, false)
}

/// [`batted`], with a type-1 alien at (300, 100) made before the ball, as the
/// remaster's tests make it.
fn batted_at(fx: i32, fy: i32, mx: i32, my: i32, cx: i32, cy: i32, with_alien: bool) -> Board {
    let mut b = bare(6, 1, 1);
    fish(&mut b, fx, fy, 0);
    if with_alien {
        alien(&mut b, 1, 300, 100, false);
    }
    b.guppies[0].hunger = 1_000_000;
    let i = missile_at(&mut b, mx, my, 0, 1);
    // The remaster's `click_missile`: the fish keeps its link.
    b.missiles[i].click_bat(cx, cy);
    hold(&mut b);
    b
}

/// The tanks' first-wave schedule: 8 waves, aliens cleared after each.
/// Only the wave step runs (the remaster test calls its wave step alone).
fn schedule(tank: i32, stage: i32) -> Value {
    let mut b = level(40 + tank as u32 * 10 + stage as u32, tank, stage);
    let first_sel = b.wave_kind;
    for f in b.guppies.iter_mut() {
        f.hunger = 1_000_000;
    }
    if first_sel == 0 {
        for _ in 0..50 {
            b.step_wave();
        }
        return json!({"selector": 0, "timer": b.wave_countdown, "waves": []});
    }
    let (mut waves, mut sels, mut first_tick) = (Vec::new(), Vec::new(), -1);
    for w in 0..8 {
        let mut n = 0;
        while types(&b).is_empty() && n < 9000 {
            b.step_wave();
            n += 1;
        }
        if w == 0 {
            first_tick = n;
        }
        waves.push(json!(types(&b)));
        sels.push(b.wave_kind);
        b.aliens.clear();
        b.bilaterus.clear();
        b.has_aliens = false;
        b.wave_countdown = 276;
    }
    json!({"selector": first_sel, "first_wave_tick": first_tick, "waves": waves,
           "next_selectors": sels})
}

pub fn register(r: &mut Reg) {
    // --- countdown ---
    r.run(1251, || {
        let mut b = bare(1, 1, 1);
        hold(&mut b);
        for _ in 0..10 {
            b.step_wave();
        }
        json!(b.wave_countdown)
    });
    r.run(1252, || {
        let mut b = bare(1, 1, 1);
        hold(&mut b);
        b.wave_kind = 1;
        let mut t = Vec::new();
        b.step_wave();
        t.push(b.wave_countdown);
        alien(&mut b, 1, 100, 100, false);
        b.step_wave();
        t.push(b.wave_countdown);
        b.aliens.clear();
        let mut out = BilOut::default();
        let bil = Bilaterus::new(100, 100, &mut b.rng, &mut out);
        b.bilaterus.push(bil);
        b.step_wave();
        t.push(b.wave_countdown);
        b.bilaterus.clear();
        b.boss = Some(Alien::new(100, 100, 1, &mut b.rng));
        b.step_wave();
        t.push(b.wave_countdown);
        json!(t)
    });
    r.partial(1253, || {
        let mut b = bare(5, 1, 1);
        hold(&mut b);
        b.wave_kind = 1;
        let mut marks = Map::new();
        let mut shake_at = Value::Null;
        for i in 0..3000 {
            let (na, sh) = (b.aliens.len(), b.shake);
            let mut ev: Vec<&str> = wave_tick(&mut b);
            if b.aliens.len() > na {
                ev.push("alien");
            }
            if !ev.is_empty() {
                marks.insert((i + 1).to_string(), json!(ev));
            }
            if b.shake != sh {
                shake_at = json!([i + 1, b.shake]);
            }
        }
        marks.insert("shake_at".into(), shake_at);
        json!({
            "marks": marks, "wave_xy": wave_xy(&b), "aliens": alien_list(&b),
            "wave_count": b.waves, "timer": b.wave_countdown, "selector": b.wave_kind,
        })
    });
    r.run(1254, || {
        let v: Vec<[i32; 4]> = (1..=8)
            .map(|s| {
                let mut b = bare(s, 1, 1);
                hold(&mut b);
                b.wave_kind = 1;
                b.wave_countdown = 276;
                b.update();
                wave_xy(&b)
            })
            .collect();
        json!(v)
    });
    r.skip(1255, Skip::RemasterOnly, "wide (1120 px) tank");
    r.run(1256, || {
        let mut b = bare(5, 1, 1);
        hold(&mut b);
        b.add_pet(13);
        b.wave_kind = 1;
        b.wave_countdown = 277;
        let mut ev: Vec<&str> = Vec::new();
        let mut seq = Vec::new();
        for i in 0..60 {
            ev.extend(tick(&mut b));
            if matches!(i, 1 | 50 | 51 | 52) {
                seq.push(json!([b.wave_countdown, wave_xy(&b), ev]));
            }
        }
        json!(seq)
    });
    for (n, sel) in [(1257, 11), (1260, 9)] {
        r.run(n, move || {
            let mut b = bare(5, 4, 4);
            hold(&mut b);
            b.add_pet(13);
            b.wave_kind = sel;
            b.wave_countdown = 226;
            (b.wave_a, b.wave_b) = ((100, 150), (300, 200));
            b.update();
            json!(wave_xy(&b))
        });
    }
    r.skip_range(
        1258,
        1259,
        Skip::RemasterOnly,
        "tank-6 wave selectors 29/30",
    );
    r.run(1261, || {
        let mut b = bare(5, 5, 1);
        hold(&mut b);
        b.add_pet(13);
        b.wave_kind = 21;
        b.wave_countdown = 226;
        (b.wave_a, b.wave_b) = ((100, 150), (300, 200));
        let ev = tick(&mut b);
        json!({"xy": wave_xy(&b), "events": ev})
    });
    r.run(1262, || {
        let mut o = Map::new();
        for tank in [1, 5] {
            let mut b = bare(5, tank, 1);
            hold(&mut b);
            b.wave_kind = 1;
            b.wave_countdown = 31;
            b.step_wave();
            o.insert(tank.to_string(), json!(b.shake));
        }
        Value::Object(o)
    });
    r.skip(1263, Skip::RemasterOnly, "brutal difficulty");
    r.skip(
        1264,
        Skip::NoEquivalent,
        "remaster has_blip helper; Blip's effect covered by 1256-1260",
    );
    r.skip(
        1265,
        Skip::NoEquivalent,
        "remaster _pet_punch event helper (pet punches are module t_30)",
    );

    // --- spawning: countdown 1 → the wave arrives this tick ---
    for (n, sel) in (1266..).zip(1..=12) {
        r.partial(n, move || {
            let mut b = bare(8, 4, 2);
            hold(&mut b);
            b.wave_kind = sel;
            b.wave_countdown = 1;
            (b.wave_a, b.wave_b) = ((100, 150), (300, 200));
            b.update();
            json!({"aliens": alien_list(&b), "weapon": b.laser, "selector_after": b.wave_kind, "events": ev_tuples(&b.events)})
        });
    }
    r.partial(1278, || {
        let mut b = bare(8, 5, 2);
        hold(&mut b);
        b.wave_kind = 21;
        b.wave_countdown = 1;
        (b.wave_a, b.wave_b) = ((100, 150), (300, 200));
        b.update();
        json!({"aliens": alien_list(&b), "weapon": b.laser, "selector_after": b.wave_kind, "events": ev_tuples(&b.events)})
    });
    r.skip_range(
        1279,
        1287,
        Skip::RemasterOnly,
        "tank-6 wave selectors 22-30",
    );
    r.partial(1288, || {
        let mut b = level(8, 5, 1);
        let start = json!([
            b.wave_countdown,
            b.wave_kind,
            b.egg_count,
            b.pets.len() + b.fish_pets.len()
        ]);
        let mut marks = Map::new();
        let mut n = 0;
        while b.boss.is_none() && n < 1000 {
            dismiss(&mut b);
            let mut ev = tick(&mut b);
            n += 1;
            if b.boss.is_some() {
                ev.push("alien");
            }
            if !ev.is_empty() {
                marks.insert(n.to_string(), json!(ev));
            }
        }
        json!({
            "start": start, "arrives_at": n, "marks": marks,
            "boss_hp": b.boss.as_ref().map(|a| a.health), "weapon": b.laser,
            "selector": b.wave_kind, "shake": b.shake,
        })
    });
    let mut n = 1289;
    for tank in 1..=4 {
        for stage in 1..=5 {
            r.run(n, move || schedule(tank, stage));
            n += 1;
        }
    }
    r.skip_range(1309, 1313, Skip::RemasterOnly, "tank 6");
    // Re-rolls: the remaster calls its selector roll alone (`Board::reroll_wave_kind`).
    for (n, (tank, stage, sel)) in (1314..).zip([
        (1, 1, 1),
        (1, 5, 3),
        (2, 5, 4),
        (2, 5, 5),
        (2, 5, 9),
        (3, 2, 4),
        (3, 2, 5),
        (3, 5, 6),
        (4, 3, 4),
        (4, 4, 8),
        (4, 5, 8),
    ]) {
        r.run(n, move || {
            let mut b = bare(77, tank, stage);
            hold(&mut b);
            b.wave_kind = sel;
            let mut seq = Vec::new();
            for _ in 0..20 {
                b.reroll_wave_kind();
                seq.push(b.wave_kind);
            }
            json!(seq)
        });
    }
    r.skip(
        1325,
        Skip::NoEquivalent,
        "tank 5 has no selector re-roll (the boss wave ends the waves, see 1278)",
    );
    r.skip_range(1326, 1330, Skip::RemasterOnly, "tank 6");

    // --- missiles: creation ---
    for (n, kind) in (1331..).zip(0..3) {
        r.partial(n, move || {
            let mut b = bare(3, 1, 1);
            fish(&mut b, 400, 300, 0);
            // The remaster draws the row from the board stream (C37).
            let i = b.create_missile_only(100, 120, (0, 0), kind);
            let m = &b.missiles[i];
            json!({
                "cnt": m.launch, "div": m.divisor, "row": m.row, "x": m.x, "y": m.y,
                "w": m.size(), "h": m.size(), "life": m.shot_duration, "id": m.seq,
                "missiles": b.missiles.len(), "events": events_json(&b.events),
            })
        });
    }
    r.skip_range(
        1334,
        1336,
        Skip::NoEquivalent,
        "remaster _drop_missile/_remove_missile/t_release helpers; covered by 1100, 1248, 1355",
    );

    // --- missiles: clicking ---
    r.partial(1337, || {
        let mut b = bare(3, 1, 1);
        fish(&mut b, 400, 300, 0);
        let i = b.create_missile_only(100, 100, (0, 0), 0);
        let mut res = vec![b.click_missile_only(i, 140, 140)];
        b.missiles[i].launch = 1;
        res.push(b.click_missile_only(i, 140, 140));
        b.missiles[i].launch = 0;
        b.events.clear();
        res.push(b.click_missile_only(i, 140, 140));
        json!({"results": res, "events": events_json(&b.events), "missiles": b.missiles.len(),
            "fish_free": b.guppies[0].missile.is_none()})
    });
    for (n, (x, y)) in (1338..).zip([
        (111, 140),
        (110, 140),
        (169, 140),
        (170, 140),
        (140, 111),
        (140, 110),
        (140, 169),
        (140, 170),
    ]) {
        r.run(n, move || json!(lone(0, 100, 100).clicked(x, y)));
    }
    for (n, (x, y)) in (1346..).zip([
        (120, 140),
        (160, 140),
        (140, 120),
        (140, 160),
        (138, 143),
        (142, 137),
        (112, 168),
    ]) {
        r.partial(n, move || {
            let mut b = bare(3, 1, 1);
            fish(&mut b, 400, 300, 0);
            let i = b.create_missile_only(100, 100, (0, 0), 1);
            b.missiles[i].launch = 0;
            b.events.clear();
            b.click_missile_only(i, x, y);
            let m = &b.missiles[i];
            json!({"vx": m.vx, "vy": m.vy, "events": ev_types(&b.events),
                "still_there": b.missiles.len()})
        });
    }
    r.partial(1353, || {
        let mut b = bare(3, 1, 1);
        fish(&mut b, 400, 300, 0);
        let i = b.create_missile_only(100, 100, (0, 0), 1);
        b.events.clear();
        let r = b.click_missile_only(i, 140, 140);
        let early = json!([r, b.missiles[i].bounced, ev_types(&b.events)]);
        b.missiles[i].launch = 0;
        let edges: Vec<bool> = [
            (110, 140),
            (111, 140),
            (169, 140),
            (170, 140),
            (140, 110),
            (140, 170),
        ]
        .iter()
        .map(|&(x, y)| {
            b.missiles[i].bounced = false;
            b.click_missile_only(i, x, y)
        })
        .collect();
        json!({"early": early, "edges": edges})
    });
    r.run(1354, || {
        let mut m = Missile::new_ball(100, 100, 0, &mut MtRand::new(3)).remastered();
        m.launch = 0;
        json!(m.clicked(125, 125) || m.click_bat(125, 125))
    });

    // --- missiles: flight (direct missile steps against a still guppy) ---
    for (n, kind) in [(1355, 0), (1356, 1)] {
        r.partial(n, move || {
            let mut b = bare(6, 1, 1);
            fish(&mut b, 300, 250, 0);
            let i = b.create_missile_only(100, 100, (0, 0), kind);
            b.events.clear();
            let mut snap = Vec::new();
            let mut ticks = 0;
            while !b.missiles.is_empty() && ticks < 2000 {
                b.update_missiles_only();
                ticks += 1;
                if matches!(ticks, 1 | 10 | 40)
                    && let Some(m) = b.missiles.get(i)
                {
                    snap.push(json!({
                        "x": m.x, "y": m.y, "vx": m.vx, "vy": m.vy, "flag": m.bounced,
                        "cnt": m.launch, "frame": m.cel, "age": m.shot_progress,
                    }));
                }
            }
            json!({"ticks": ticks, "snap": snap, "events": events_json(&b.events),
                "dead_fish": b.dead_fish.len()})
        });
    }
    r.run(1357, || {
        let mut o = Map::new();
        for (fx, fy) in [(500, 350), (20, 100)] {
            let mut m = Missile::new_missile(260, 220, 1, &mut MtRand::new(6)).remastered();
            let mut seq = Vec::new();
            for i in 0..12 {
                m.update_missile(Some((fx, fy)));
                if matches!(i, 0 | 4 | 11) {
                    seq.push(json!([m.vx, m.vy, m.x, m.y]));
                }
            }
            o.insert(format!("{fx},{fy}"), json!(seq));
        }
        Value::Object(o)
    });
    r.run(1358, || {
        let mut o = Map::new();
        for dx in [-100, -30, 10, 30, 50, 70, 100] {
            let mut m = Missile::new_missile(260 + dx, 260 + dx, 1, &mut MtRand::new(6)).remastered();
            (m.vx, m.vy) = (0.0, 0.0);
            m.update_missile(Some((300, 300)));
            o.insert(dx.to_string(), json!([m.vx, m.vy]));
        }
        Value::Object(o)
    });
    r.partial(1359, || {
        let mut b = bare(6, 1, 1);
        fish(&mut b, 500, 350, 0);
        fish(&mut b, 100, 100, 0);
        missile_at(&mut b, 100, 100, 0, 0);
        b.missiles[0].launch = 15;
        b.update_missiles_only();
        let alive = b.guppies.iter().filter(|f| !f.dead).count();
        json!({"fish": alive, "missiles": b.missiles.len(), "events": ev_types(&b.events)})
    });
    // The blast box: our hit test on the missile's own target.
    for (n, c) in (1360..).zip([69, 70, 11, 10]) {
        r.run(n, move || {
            let mut m = lone(0, 200 + c - 40, 200 + c - 40);
            (m.vx, m.vy) = (0.0, 0.0);
            json!(matches!(
                m.update_missile(Some((200, 200))),
                MissileStep::HitFish
            ))
        });
    }
    // An Ultravore as the target, on the board (its 160-px box).
    for (n, c) in (1364..).zip([139, 140, 9, 8]) {
        r.run(n, move || {
            let mut b = bare(6, 4, 1);
            hold(&mut b);
            let mut u = insaniquarium_sim::Fish::new_ultravore(200, 200, &mut b.rng);
            u.hunger = 1_000_000;
            b.ultravores.push(u);
            // The remaster sweeps a missile over a bystander ultravore: the
            // missile homes on a far guppy.
            fish(&mut b, 500, 100, 0);
            let id = b.next_missile_id;
            b.next_missile_id += 1;
            let mut m = lone(0, 200 + c - 40, 200 + c - 40);
            m.id = id;
            (m.vx, m.vy) = (0.0, 0.0);
            b.missiles.push(m);
            b.guppies[0].missile = Some(id);
            b.update_missiles_only();
            json!(b.ultravores.first().is_none_or(|u| u.dead))
        });
    }
    r.skip(
        1368,
        Skip::NoEquivalent,
        "remaster _missile_sweep helper; covered by 1359-1367",
    );
    r.skip(1369, Skip::RemasterOnly, "qa_immortal_fish debug flag");
    r.partial(1370, || {
        let mut b = bare(6, 5, 1);
        b.add_pet(2);
        let p = &mut b.fish_pets[0];
        (p.x, p.y, p.widget_x, p.widget_y) = (300.0, 250.0, 300, 250);
        b.create_missile_only(290, 240, (4, 0), 0);
        b.events.clear();
        b.update_missiles_only();
        json!({"pets": b.fish_pets.len() + b.pets.len(), "pets_lost": b.pets_lost,
            "events": ev_types(&b.events)})
    });
    r.skip(
        1371,
        Skip::NoEquivalent,
        "remaster missile-core orphan check in isolation; orphaned missiles covered by 1100",
    );
    r.skip(1372, Skip::RemasterOnly, "expiring missiles (age/life)");
    r.run(1373, || {
        let v: Vec<[i32; 2]> = [(900, 900), (-300, -300)]
            .iter()
            .map(|&(x, y)| {
                let mut m = lone(0, x, y);
                m.bounced = true;
                m.update_missile(Some((300, 250)));
                [m.widget_x, m.widget_y]
            })
            .collect();
        json!(v)
    });
    r.partial(1374, || {
        let mut b = bare(6, 1, 1);
        fish(&mut b, 20, 330, 0);
        alien(&mut b, 1, 300, 100, false);
        let i = b.create_missile_only(100, 150, (0, 0), 1);
        b.missiles[i].launch = 0;
        b.click_missile_only(i, 120, 190);
        b.events.clear();
        let (mut n, mut vel) = (0, Value::Null);
        while !b.missiles.is_empty() && n < 500 {
            // A batted ball keeps its velocity: the last one it flew with.
            vel = json!([b.missiles[0].vx, b.missiles[0].vy]);
            b.update_missiles_only();
            n += 1;
        }
        // Where it went: its "explode" record carries its last position.
        let at = b
            .events
            .iter()
            .find(|e| e.kind == "explode")
            .map(|e| {
                let f = |k: &str| e.fields.iter().find(|(n, _)| *n == k).map(|(_, v)| *v);
                match (f("x"), f("y")) {
                    (Some(Val::F(x)), Some(Val::F(y))) => json!([x, y]),
                    _ => Value::Null,
                }
            });
        let a = b.aliens.first();
        json!({"hp": a.map(|a| a.health), "inv": a.map(|a| a.cooldown), "ticks": n,
            "vel": vel, "at": at, "events": ev_types(&b.events),
            "fish_free": b.guppies.first().is_none_or(|f| f.missile.is_none())})
    });
    r.partial(1375, || {
        let mut b = batted_at(20, 330, 100, 150, 120, 190, true);
        let i = 0;
        b.aliens[i].health = 30.0;
        b.aliens[i].eat_delay = 1_000_000;
        for _ in 0..100 {
            if b.missiles.is_empty() {
                break;
            }
            b.update_missiles_only();
        }
        json!({"aliens": b.aliens.len(), "coins": super::coins(&b), "events": ev_types(&b.events)})
    });
    r.run(1376, || {
        let mut o = Map::new();
        for (px, py) in [(120, 140), (160, 140), (140, 120), (140, 160)] {
            let mut b = batted(20, 330, 300, 200, 300 + px - 100, 200 + py - 100);
            let (mut n, mut at, mut ev) = (0, (0.0, 0.0), Vec::new());
            while !b.missiles.is_empty() && n < 2000 {
                at = (b.missiles[0].x, b.missiles[0].y);
                ev.extend(tick(&mut b));
                n += 1;
            }
            let free = b.guppies[0].missile.is_none();
            o.insert(format!("{px},{py}"), json!([n, at.0, at.1, ev, free]));
        }
        Value::Object(o)
    });
    r.partial(1377, || {
        let mut b = batted(300, 200, 100, 150, 120, 190);
        let alive = |b: &Board| b.guppies.iter().any(|f| !f.dead);
        let mut n = 0;
        while alive(&b) && n < 500 {
            b.update_missiles_only();
            n += 1;
        }
        let gone_at = n;
        while !b.missiles.is_empty() && n < 500 {
            b.update_missiles_only();
            n += 1;
        }
        json!({"fish_dies_at": gone_at, "missile_gone_at": n, "events": ev_types(&b.events)})
    });

    // --- pet missile (Stanley's ball, kind 2) against a still alien ---
    r.partial(1378, || {
        let mut b = bare(6, 1, 1);
        let j = alien(&mut b, 3, 300, 100, false);
        b.create_missile_only(60, 320, (6, j), 2);
        b.events.clear();
        let (mut hit, mut n, mut at_hit) = (-1, 0, Value::Null);
        let mut last = b.missiles[0].clone();
        while !b.missiles.is_empty() && n < 3000 {
            // The ball's last step, replayed on a copy when the board drops
            // it (its final position is not kept on the board).
            let target = b.aliens.get(j).map(|a| (a.widget_x, a.widget_y));
            let aliens = !b.aliens.is_empty();
            let before = b.missiles[0].clone();
            b.update_missiles_only();
            n += 1;
            match b.missiles.first() {
                Some(m) => last = m.clone(),
                None => {
                    last = before;
                    last.update(target, aliens);
                }
            }
            if hit < 0 && last.bounced {
                hit = n;
                at_hit = json!([last.x, last.y, last.vx, last.vy, last.divisor]);
            }
        }
        let still_aimed = b.missiles.iter().any(|m| m.kind == 2 && m.target == Some(j) && !m.bounced);
        json!({
            "hit_tick": hit, "at_hit": at_hit, "gone_tick": n, "end": [last.x, last.y],
            "hp": b.aliens[j].health, "rot": last.spin, "frame": last.cel,
            "alien_missile_null": !still_aimed, "events": ev_types(&b.events),
        })
    });
    r.run(1379, || {
        let mut ox = Map::new();
        let mut oy = Map::new();
        for off in [-100, -30, 0, 40, 70, 100, 150, 250] {
            let mut m = Missile::new_ball(300 + off - 25, 600, 0, &mut MtRand::new(6)).remastered();
            m.update(Some((300, 100)), true);
            ox.insert(off.to_string(), json!([m.vx, m.vy]));
            let mut m = Missile::new_ball(900, 100 + off - 25, 0, &mut MtRand::new(6)).remastered();
            m.update(Some((300, 100)), true);
            oy.insert(off.to_string(), json!([m.vx, m.vy]));
        }
        json!({"x": ox, "y": oy})
    });
    r.partial(1380, || {
        let mut b = bare(6, 1, 1);
        hold(&mut b);
        let i = alien(&mut b, 1, 300, 100, false);
        b.aliens[i].health = 15.0;
        let m = Missile::new_ball(350, 150, i, &mut b.rng).remastered();
        b.missiles.push(m);
        b.update_missiles_only();
        b.update_missiles_only();
        json!({"aliens": b.aliens.len(), "coins": super::coins(&b), "missiles": b.missiles.len(),
            "events": ev_types(&b.events)})
    });
    r.partial(1381, || {
        let mut b = bare(6, 1, 1);
        hold(&mut b);
        let m = Missile::new_ball(60, 320, 0, &mut b.rng).remastered();
        b.missiles.push(m);
        b.update_missiles_only();
        json!({"missiles": b.missiles.len(), "events": ev_types(&b.events)})
    });
    r.skip(
        1382,
        Skip::NoEquivalent,
        "remaster _animate_missile; our missile cel is set inside the flight step (1355)",
    );
    r.partial(1383, || {
        let mut m = lone(1, 300, 200);
        m.bounced = true;
        m.cel = 0;
        let seq: Vec<i32> = (0..12)
            .map(|_| {
                m.update_missile_k1(Some((5000, 5000)), false);
                m.cel
            })
            .collect();
        json!({"1": seq})
    });
    r.run(1384, || {
        let mut o = Map::new();
        for (vx, bounced) in [(-1.0, false), (1.0, false), (-1.0, true), (1.0, true)] {
            let mut m = Missile::new_ball(300, 200, 0, &mut MtRand::new(6));
            (m.vx, m.vy, m.bounced, m.spin, m.cel) = (vx, 0.0, bounced, 0, 0);
            let tx = if vx < 0.0 { -2000 } else { 2000 };
            let seq: Vec<i32> = (0..12)
                .map(|_| {
                    m.update(Some((tx, 200)), true);
                    m.cel
                })
                .collect();
            let vxs = if vx < 0.0 { "-1.0" } else { "1.0" };
            o.insert(format!("vx{vxs}_bounced_{bounced}"), json!(seq));
        }
        Value::Object(o)
    });
}
