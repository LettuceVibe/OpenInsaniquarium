//! t_20a_penta_grubber: Starcatcher (T0554–T0587) and Guppycruncher
//! (T0588–T0615).

use super::{brd, corpse, obj, unlocked};
use crate::reg::{Reg, Skip, ev_types};
use insaniquarium_sim::Board;
use insaniquarium_sim::board::FishList;
use insaniquarium_sim::coin::Coin;
use insaniquarium_sim::fish::Fish;
use insaniquarium_sim::guppycruncher::{GrubOut, Guppycruncher};
use insaniquarium_sim::shop::Slot;
use insaniquarium_sim::starcatcher::Starcatcher;
use serde_json::{Value, json};

/// Starcatcher and Guppycruncher widgets are 80 × 80 (starcatcher.md and
/// guppycruncher.md, `+0x38`/`+0x3c`).
const WIDGET: i32 = 80;

fn penta_obs(s: &Starcatcher) -> Value {
    json!({"kind": "penta", "x": s.x, "y": s.y, "ix": s.widget_x, "iy": s.widget_y, "w": WIDGET, "h": WIDGET,
        "vx": s.vx, "vy": s.vy, "div": s.divisor, "reserve": s.hunger, "state": s.mode, "t1": s.chase_timer,
        "bub": s.splash})
}

fn grub_obs(g: &Guppycruncher) -> Value {
    json!({"kind": "grubber", "x": g.x, "y": g.y, "ix": g.widget_x, "iy": g.widget_y, "w": WIDGET, "h": WIDGET,
        "vx": g.vx, "vy": g.vy, "div": g.divisor, "reserve": g.hunger, "state": g.mode, "t1": g.chase_timer,
        "bub": g.splash, "larva_thr": g.drop_interval})
}

/// The remaster's `_penta(b, x, y, reserve)`: a Starcatcher from its ctor
/// (`Starcatcher::new`, the level-start one), placed at rest, not
/// splashing, swim mode 0.
fn penta(b: &mut Board, x: f64, y: f64, reserve: i32) -> usize {
    let mut s = Starcatcher::new(x as i32, &mut b.rng);
    (s.x, s.y, s.widget_x, s.widget_y) = (x, y, x as i32, y as i32);
    (s.hunger, s.splash, s.mode) = (reserve, 0, 0);
    b.starcatchers.push(s);
    b.starcatchers.len() - 1
}

/// The remaster's `_grub(b, x, y, reserve)`, as [`penta`]; swim mode 4.
fn grub(b: &mut Board, x: f64, y: f64, reserve: i32) -> usize {
    let mut g = Guppycruncher::new(x as i32, &mut b.rng);
    (g.x, g.y, g.widget_x, g.widget_y) = (x, y, x as i32, y as i32);
    (g.hunger, g.splash, g.mode) = (reserve, 0, 4);
    b.guppycrunchers.push(g);
    b.guppycrunchers.len() - 1
}

/// What one Starcatcher update did.
#[derive(Default)]
struct PentaTick {
    ate: bool,
}

/// Starcatcher `i`'s update with the board's handling of it (the
/// remaster's `update_fish` on it): the board's one-fish hook. A star eaten
/// goes unbanked and a kind-5 coin appears; a starved one leaves its corpse.
fn penta_tick(b: &mut Board, i: usize) -> PentaTick {
    let kind5 = |b: &Board| b.coins.iter().filter(|c| c.kind == 5).count();
    let k5 = kind5(b);
    b.update_one_fish(FishList::Starcatcher, i, false);
    PentaTick { ate: kind5(b) > k5 }
}

/// What one Guppycruncher update did.
#[derive(Default)]
struct GrubTick {
    ate: bool,
}

/// Guppycruncher `i`'s update with the board's handling (the board's
/// one-fish hook): a guppy eaten leaves the tank, a Beetle is a kind-20
/// coin, a starved one leaves its corpse.
fn grub_tick(b: &mut Board, i: usize) -> GrubTick {
    let guppies = b.guppies.len();
    b.update_one_fish(FishList::Guppycruncher, i, false);
    GrubTick {
        ate: b.guppies.len() < guppies,
    }
}

/// Guppycruncher `i`'s bite alone (`Guppycruncher::contact`); a guppy
/// eaten leaves the tank (the remaster's `_grubber_contact`).
fn grub_contact(b: &mut Board, i: usize) {
    let mut out = GrubOut::default();
    b.guppycrunchers[i].contact(&b.guppies, &mut out);
    if let Some(g) = out.ate {
        b.guppies.remove(g);
    }
}

fn coins(b: &Board) -> Value {
    json!(
        b.coins
            .iter()
            .map(|c| json!([c.kind, c.widget_x, c.widget_y]))
            .collect::<Vec<_>>()
    )
}

/// A guppy of `stage` at (x, y) (the remaster's `H.guppy`).
fn guppy(b: &mut Board, x: i32, y: i32, stage: i32) {
    b.add_guppy_at(x, y);
    b.guppies.last_mut().unwrap().stage = stage;
}

fn wander_penta(state: i32) -> Value {
    let mut b = brd(1, 2, 2);
    let i = penta(&mut b, 300.0, 359.0, 1000);
    b.starcatchers[i].mode = state;
    penta_tick(&mut b, i);
    let v1 = b.starcatchers[i].vx;
    for _ in 0..15 {
        b.starcatchers[i].reroll_timer = 0;
        penta_tick(&mut b, i);
    }
    let s = &b.starcatchers[i];
    json!({"tvx": s.target_vx, "vx_1": v1, "vx_16": s.vx, "x": s.x, "col": s.cel})
}

fn wander_grub(state: i32) -> Value {
    let mut b = brd(1, 3, 1);
    let i = grub(&mut b, 300.0, 355.0, 1200);
    b.guppycrunchers[i].mode = state;
    grub_tick(&mut b, i);
    let v1 = b.guppycrunchers[i].vx;
    for _ in 0..15 {
        b.guppycrunchers[i].reroll_timer = 0;
        grub_tick(&mut b, i);
    }
    let g = &b.guppycrunchers[i];
    json!({"tvx": g.target_vx, "vx_1": v1, "vx_16": g.vx, "x": g.x, "col": g.cel})
}

pub fn register(r: &mut Reg) {
    // ---- Starcatcher
    r.partial(554, || {
        let mut b = brd(7, 2, 2);
        b.shop.reveal(Slot::Starcatcher, false);
        b.money = 1000;
        b.purchase(Slot::Starcatcher);
        json!({"money": b.money, "fish": penta_obs(&b.starcatchers[0]), "unlocked": unlocked(&b),
               "events": ev_types(&b.events)})
    });
    r.run(555, || {
        let mut b1 = brd(7, 2, 1);
        b1.shop.reveal(Slot::Starcatcher, false);
        b1.money = 5000;
        let r1 = b1.purchase(Slot::Starcatcher);
        let mut b2 = brd(7, 2, 2);
        b2.shop.reveal(Slot::Starcatcher, false);
        b2.money = 749;
        let r2 = b2.purchase(Slot::Starcatcher);
        let bought = |r| matches!(r, insaniquarium_sim::board::ClickResult::Bought(_));
        json!({"stage1": bought(r1), "poor": bought(r2), "money": [b1.money, b2.money]})
    });
    for (n, seed) in [(556, 1), (557, 2), (558, 3)] {
        r.run(n, move || {
            let mut b = brd(seed, 2, 2);
            penta_obs(&Starcatcher::new(300, &mut b.rng))
        });
    }
    // `_is_star`: which coin kinds a hungry Starcatcher bites when touching one.
    r.run(559, || {
        let bites = |kind: i32, collected: bool| {
            let mut b = brd(1, 2, 2);
            let i = penta(&mut b, 200.0, 359.0, 500);
            let mut c = Coin::new(190, 345, kind);
            c.collected = collected;
            b.coins.push(c);
            penta_tick(&mut b, i).ate
        };
        let stars: Vec<i32> = (1..21).filter(|&k| bites(k, false)).collect();
        json!({"stars": stars, "collected_star": bites(3, true)})
    });
    // `_penta_target`: the star it goes for, seen as the first star it eats.
    // Our target pick is private to the chase: the target is the star whose
    // lone 60-tick chase gives the same path as the chase among all coins.
    r.run(560, || {
        let all = [(300, 340, 1), (100, 200, 3), (380, 300, 10), (500, 100, 18)];
        let path = |cs: &[(i32, i32, i32)]| {
            let mut b = brd(1, 2, 2);
            let i = penta(&mut b, 300.0, 359.0, 500);
            for &(x, y, k) in cs {
                b.coins.push(Coin::new(x, y, k));
            }
            let mut xs = Vec::new();
            for _ in 0..60 {
                penta_tick(&mut b, i);
                xs.push(b.starcatchers[i].x);
            }
            xs
        };
        let mixed = path(&all);
        let hit = all.iter().find(|c| path(&[**c]) == mixed);
        json!({"target_kind": hit.map(|c| c.2), "target_x": hit.map(|c| c.0)})
    });
    for (n, res) in [(561, 200), (562, 600)] {
        r.run(n, move || {
            let mut out = Vec::new();
            for off in [60, 40, 36, 30, 10] {
                let mut b = brd(1, 2, 2);
                b.coins.push(Coin::new(300, 100, 3));
                // +1: the update's own hunger tick runs before the chase.
                let i = penta(&mut b, f64::from(300 + off - 40), 359.0, res + 1);
                b.starcatchers[i].chase_timer = 5;
                penta_tick(&mut b, i);
                out.push((off, json!(b.starcatchers[i].vx)));
            }
            obj(out)
        });
    }
    r.skip(563, Skip::NoEquivalent, "_penta_seek's return value and timer are internal; steering is T0561/T0562, the chase T0587");
    for (n, kind) in [(564, 3), (565, 10), (566, 18)] {
        r.run(n, move || {
            let mut b = brd(1, 2, 2);
            let i = penta(&mut b, 200.0, 359.0, 100);
            b.coins.push(Coin::new(190, 345, kind));
            penta_tick(&mut b, i);
            json!({"reserve": b.starcatchers[i].hunger, "coins": coins(&b), "value": b.coins[0].value()})
        });
    }
    r.run(567, || {
        let mut b = brd(1, 2, 2);
        let i = penta(&mut b, 200.0, 359.0, 701);
        b.coins.push(Coin::new(190, 345, 3));
        b.starcatchers[i].chase_timer = 0;
        penta_tick(&mut b, i);
        json!(b.starcatchers[i].hunger)
    });
    r.run(568, || {
        let mut out = Vec::new();
        for res in [901, 900] {
            let mut b = brd(1, 2, 2);
            let i = penta(&mut b, 200.0, 359.0, res);
            b.coins.push(Coin::new(190, 345, 3));
            penta_tick(&mut b, i);
            out.push((
                res,
                json!({"reserve": b.starcatchers[i].hunger, "coins": coins(&b)}),
            ));
        }
        obj(out)
    });
    for st in 0..10 {
        r.run(569 + st as u32, move || wander_penta(st));
    }
    r.run(579, || {
        let mut b = brd(5, 2, 2);
        let mut s = Starcatcher::bought(&mut b.rng);
        s.shadow_y = b.rng.next_range(5) as i32 + 410;
        b.starcatchers.push(s);
        let mut landed = -1;
        for i in 0..200 {
            penta_tick(&mut b, 0);
            if landed < 0 && b.starcatchers[0].y >= 359.0 {
                landed = i + 1;
            }
        }
        let s = &b.starcatchers[0];
        json!({"landed_tick": landed, "y": s.y, "x": s.x, "reserve": s.hunger, "bub": s.splash})
    });
    r.run(580, || {
        let mut b = brd(1, 2, 2);
        let i = penta(&mut b, 700.0, 359.0, 1000);
        penta_tick(&mut b, i);
        let hi = b.starcatchers[i].x;
        let s = &mut b.starcatchers[i];
        (s.x, s.y, s.widget_x, s.widget_y) = (-50.0, 30.0, -50, 30);
        penta_tick(&mut b, i);
        json!({"x_hi": hi, "x_lo": b.starcatchers[i].x, "y": b.starcatchers[i].y})
    });
    // The level-start ctor (`_make_penta(b, 300, false)`).
    r.run(581, || {
        let mut b = brd(9, 2, 3);
        let s = Starcatcher::new(300, &mut b.rng);
        let r0 = s.hunger;
        b.starcatchers.push(s);
        let mut n = 0;
        while !b.starcatchers.is_empty() && n < 2000 {
            penta_tick(&mut b, 0);
            n += 1;
        }
        json!({"dead": b.dead_fish.iter().map(|d| corpse(d, WIDGET)).collect::<Vec<_>>(),
               "reserve0": r0, "ticks": n, "events": ev_types(&b.events)})
    });
    r.run(582, || {
        let mut b = brd(1, 2, 2);
        let i = penta(&mut b, 300.0, 359.0, 950);
        b.aliens.push(insaniquarium_sim::alien::Alien::new(
            300, 150, 1, &mut b.rng,
        ));
        for _ in 0..10 {
            penta_tick(&mut b, i);
        }
        json!(b.starcatchers[i].hunger)
    });
    // Starving: the board's own update (it shows the 2-2 messages).
    for (n, level) in [(583, 2), (584, 3)] {
        r.run(n, move || {
            let mut b = brd(1, 2, level);
            penta(&mut b, 300.0, 359.0, 1);
            b.update();
            let hint = if b.message.text.is_empty() {
                0
            } else {
                b.message.timer
            };
            json!({"dead": b.dead_fish.iter().map(|d| corpse(d, WIDGET)).collect::<Vec<_>>(),
                "hint": b.message.text, "hint_t": hint})
        });
    }
    r.skip_range(
        585,
        586,
        Skip::NotInPort,
        "Time Trial / Challenge game modes (the board has Adventure only)",
    );
    r.run(587, || {
        let mut b = brd(4, 2, 2);
        let i = penta(&mut b, 100.0, 359.0, 800);
        b.coins.push(Coin::new(400, 345, 3));
        let mut eaten = -1;
        for t in 0..300 {
            if penta_tick(&mut b, i).ate && eaten < 0 {
                eaten = t + 1;
            }
        }
        let s = &b.starcatchers[i];
        json!({"eaten_tick": eaten, "x": s.x, "reserve": s.hunger, "coins": coins(&b), "face": s.facing})
    });

    // ---- Guppycruncher
    for (n, level) in [(588, 1), (589, 2)] {
        r.partial(n, move || {
            let mut b = brd(7, 3, level);
            b.shop.reveal(Slot::Guppycruncher, false);
            b.money = 800;
            b.purchase(Slot::Guppycruncher);
            json!({"money": b.money, "fish": grub_obs(&b.guppycrunchers[0]), "unlocked": unlocked(&b),
                   "events": ev_types(&b.events)})
        });
    }
    r.run(590, || {
        let mut b = brd(2, 3, 1);
        grub_obs(&Guppycruncher::new(250, &mut b.rng))
    });
    r.skip(
        591,
        Skip::NoEquivalent,
        "the prey choice is internal to Guppycruncher::update; the hunt is T0615",
    );
    for (n, res) in [(592, 200), (593, 600)] {
        r.run(n, move || {
            let mut out = Vec::new();
            for off in [60, 40, 36, 30, 10] {
                let mut b = brd(1, 3, 1);
                let i = grub(&mut b, f64::from(300 + off - 40), 355.0, res + 1);
                guppy(&mut b, 300, 100, 0);
                b.guppycrunchers[i].chase_timer = 5;
                grub_tick(&mut b, i);
                out.push((off, json!(b.guppycrunchers[i].vx)));
            }
            obj(out)
        });
    }
    // The leap: the seek alone (`Guppycruncher::seek`), as the remaster's
    // `_grubber_seek`.
    r.partial(594, || {
        let mut out = Vec::new();
        for (name, x, y, gy) in [
            ("overhead", 300.0, 355.0, 250),
            ("too_high", 300.0, 355.0, 200),
            ("airborne", 300.0, 300.0, 250),
            ("off_to_side", 150.0, 355.0, 250),
        ] {
            let mut b = brd(1, 3, 1);
            let i = grub(&mut b, x, y, 500);
            guppy(&mut b, 300, gy, 0);
            b.guppycrunchers[i].chase_timer = 0;
            let g = &mut b.guppycrunchers[i];
            g.seek(&b.guppies, &mut GrubOut::default());
            out.push((name, json!({"vy": g.vy, "eat_anim": g.eat_anim})));
        }
        obj(out)
    });
    // The bite alone (`Guppycruncher::contact`, the remaster's
    // `_grubber_contact`); the guppy eaten leaves the tank.
    for (n, r0) in [(595, 100), (596, 500)] {
        r.run(n, move || {
            let mut b = brd(1, 3, 1);
            let i = grub(&mut b, 300.0, 250.0, r0);
            guppy(&mut b, 300, 250, 0);
            grub_contact(&mut b, i);
            let mut kinds = vec!["grubber"; b.guppycrunchers.len()];
            kinds.extend(b.guppies.iter().map(|_| "fish"));
            json!({"reserve": b.guppycrunchers[i].hunger, "fish": kinds,
                "eat_anim": b.guppycrunchers[i].eat_anim})
        });
    }
    r.run(597, || {
        let mut b = brd(1, 3, 1);
        let i = grub(&mut b, 300.0, 250.0, 100);
        guppy(&mut b, 300, 250, 1);
        grub_contact(&mut b, i);
        guppy(&mut b, 300, 150, 0);
        grub_contact(&mut b, i);
        let g = &b.guppycrunchers[i];
        json!({"reserve": g.hunger, "eat_anim": g.eat_anim,
            "fish": b.guppycrunchers.len() + b.guppies.len()})
    });
    r.skip(598, Skip::RemasterOnly, "the immortal-fish QA cheat");
    // Events are presentation; the Beetle coin, its speed and value.
    r.partial(599, || {
        let mut b = brd(3, 3, 1);
        let i = grub(&mut b, 300.0, 355.0, 1000);
        let g = &mut b.guppycrunchers[i];
        g.drop_counter = g.drop_interval - 2;
        grub_tick(&mut b, i);
        assert!(b.coins.is_empty());
        grub_tick(&mut b, i);
        let (g, c) = (&b.guppycrunchers[i], &b.coins[0]);
        json!({"coin": [c.kind, c.widget_x - g.widget_x, c.widget_y - g.widget_y], "vy": c.vy,
            "value": c.value(), "larva_thr": g.drop_interval, "events": ev_types(&b.events)})
    });
    r.run(600, || {
        let mut b = brd(3, 3, 1);
        let i = grub(&mut b, 300.0, 355.0, 1000);
        b.aliens.push(insaniquarium_sim::alien::Alien::new(
            300, 150, 1, &mut b.rng,
        ));
        let g = &mut b.guppycrunchers[i];
        g.drop_counter = g.drop_interval - 1;
        for _ in 0..5 {
            grub_tick(&mut b, i);
        }
        let g = &b.guppycrunchers[i];
        json!({"larva_cnt": g.drop_counter, "reserve": g.hunger})
    });
    for st in 0..10 {
        r.run(601 + st as u32, move || wander_grub(st));
    }
    r.run(611, || {
        let mut b = brd(1, 3, 1);
        let i = grub(&mut b, 700.0, 400.0, 1200);
        grub_tick(&mut b, i);
        let (hi, fl) = (b.guppycrunchers[i].x, b.guppycrunchers[i].y);
        let g = &mut b.guppycrunchers[i];
        (g.x, g.y, g.widget_x, g.widget_y) = (-50.0, 30.0, -50, 30);
        grub_tick(&mut b, i);
        json!({"x_hi": hi, "floor": fl, "x_lo": b.guppycrunchers[i].x, "y": b.guppycrunchers[i].y})
    });
    // The level-start ctor (`_make_grubber(b, 300, false)`).
    r.run(612, || {
        let mut b = brd(6, 3, 2);
        let g = Guppycruncher::new(300, &mut b.rng);
        let (r0, thr) = (g.hunger, g.drop_interval);
        b.guppycrunchers.push(g);
        let mut n = 0;
        while !b.guppycrunchers.is_empty() && n < 2000 {
            grub_tick(&mut b, 0);
            n += 1;
        }
        let last = crate::reg::events_json(&b.events).last().map(|e| e["type"].clone());
        json!({"reserve0": r0, "ticks": n, "larva_thr": thr, "beetles": b.coins.len(),
            "last_event": last})
    });
    // Starving: the board's own update. A Guppycruncher alone doesn't count
    // as a fish for the board's game-over check, so a grown guppy (which it
    // ignores) keeps the board running.
    for (n, level) in [(613, 1), (614, 2)] {
        r.partial(n, move || {
            let mut b = brd(1, 3, level);
            grub(&mut b, 300.0, 355.0, 1);
            guppy(&mut b, 100, 150, 2);
            b.update();
            let hint = if b.message.text.is_empty() { "" } else { b.message.text.as_str() };
            json!({"dead": b.dead_fish.iter().map(|d| corpse(d, WIDGET)).collect::<Vec<_>>(), "hint": hint,
                   "events": ev_types(&b.events)})
        });
    }
    r.partial(615, || {
        let mut b = brd(4, 3, 1);
        let i = grub(&mut b, 100.0, 355.0, 800);
        guppy(&mut b, 330, 280, 0);
        let (mut eaten, mut jumped) = (-1, -1);
        for t in 0..400 {
            let ate = grub_tick(&mut b, i).ate;
            if jumped < 0 && b.guppycrunchers[i].vy < -5.0 {
                jumped = t + 1;
            }
            if ate {
                eaten = t + 1;
                break;
            }
        }
        let g = &b.guppycrunchers[i];
        json!({"jump_tick": jumped, "eaten_tick": eaten, "reserve": g.hunger, "x": g.x, "y": g.y})
    });
    let _ = Fish::new;
}
