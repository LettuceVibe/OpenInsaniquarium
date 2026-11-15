//! t_10b_fish: fish update, hunger, death and revival.

use super::a::buy;
use super::*;
use crate::reg::{Reg, Skip, ev_types, events_json};
use insaniquarium_sim::alien::Alien;
use insaniquarium_sim::guppycruncher::Guppycruncher;
use insaniquarium_sim::board::FishList;
use insaniquarium_sim::starcatcher::Starcatcher;
use serde_json::{Value, json};

/// A pellet right on `f`'s mouth (the remaster's `pellet(b, x + 20, y + 20)`), edible now.
pub fn mouth_pellet(t: &mut Tank, f: &Fish, level: i32) {
    let (dx, dy) = if f.is_breeder() { (20, 15) } else { (20, 20) };
    let mut p = Food::new_pellet(f.widget_x + dx, f.widget_y + dy, level, &mut t.rng);
    p.delay = 0;
    t.foods.push(p);
}

fn kind_name(f: &Fish) -> &'static str {
    match f.kind {
        FishKind::Guppy => "fish",
        FishKind::Carnivore => "oscar",
        FishKind::Ultravore => "ultra",
        FishKind::Beetlemuncher => "gekko",
        FishKind::Breeder => "breeder",
        _ => "fpet",
    }
}

/// The remaster's `_make_dead_fish` input: a creature at (200.5, 150.5), vx −1,
/// vy 0.5, divisor 1.8, facing left.
fn corpse_of(kind: &str, stage: i32) -> DeadFish {
    let mut r = rng(7);
    let set = |f: &mut Fish| {
        (f.x, f.y, f.widget_x, f.widget_y) = (200.5, 150.5, 200, 150);
        (f.vx, f.vy, f.divisor, f.facing) = (-1.0, 0.5, 1.8, -1.0);
        f.stage = stage;
    };
    match kind {
        "penta" => {
            let mut s = Starcatcher::bought(&mut r);
            (s.x, s.y, s.vx, s.vy, s.divisor) = (200.5, 150.5, -1.0, 0.5, 1.8);
            DeadFish::starcatcher(&s, crate::reg::RULES.remaster)
        }
        "grubber" => {
            let mut g = Guppycruncher::bought(&mut r);
            (g.x, g.y, g.vx, g.vy, g.divisor) = (200.5, 150.5, -1.0, 0.5, 1.8);
            DeadFish::guppycruncher(&g, crate::reg::RULES.remaster)
        }
        _ => {
            let mut f = match kind {
                "oscar" => Fish::new_carnivore(200, 150, &mut r),
                "ultra" => Fish::new_ultravore(200, 150, &mut r),
                "gekko" => Fish::new_beetlemuncher(200, 150, &mut r),
                "breeder" => Fish::new_breeder(200, 150, &mut r),
                _ => Fish::new(200, 150, &mut r),
            };
            set(&mut f);
            DeadFish::from_fish(&f)
        }
    }
}

fn blank_corpse(kind: i32, x: f64, y: f64, vx: f64, vy: f64, div: f64, life: i32) -> DeadFish {
    let mut f = Fish::new(0, 0, &mut rng(1));
    (f.x, f.y, f.vx, f.vy, f.divisor) = (x, y, vx, vy, div);
    let mut d = DeadFish::from_fish(&f);
    (d.kind, d.x, d.y, d.vx, d.vy, d.life) = (kind, x, y, vx, vy, life);
    d
}

/// The newest `Fish` on the (otherwise empty) board, if any.
fn newest(b: &Board) -> Option<Fish> {
    b.guppies
        .last()
        .or(b.carnivores.last())
        .or(b.ultravores.last())
        .or(b.breeders.last())
        .or(b.beetlemunchers.last())
        .cloned()
}

/// The remaster's `_revive_fish` of a class-`cls` corpse at (222.5, 333.5) facing
/// left: the board's dead-fish pass alone (`update_dead_fish_only`) on a corpse
/// whose revive countdown ends this update.
fn revive(cls: i32) -> Value {
    let mut b = quiet(17, 3, 2);
    let mut d = blank_corpse(cls, 222.5, 333.5, 0.0, 0.0, 2.0, 125);
    (d.widget_x, d.widget_y, d.facing_right, d.turn) = (222, 333, false, 1);
    b.dead_fish.push(d);
    let n0 = all_fish(&b);
    b.update_dead_fish_only();
    let entries = all_fish(&b) - n0;
    let draws = draws(17, &b.rng);
    let events = events_json(&b.events);
    if let Some(s) = b.starcatchers.last() {
        return json!({"kind": "penta", "ix": s.widget_x, "iy": s.widget_y, "vx": s.vx, "face": s.facing,
            "stage": s.stage, "reserve": s.hunger, "w": insaniquarium_sim::starcatcher::Starcatcher::SIZE,
            "tank_entries": entries, "draws": draws, "events": events});
    }
    if let Some(g) = b.guppycrunchers.last() {
        return json!({"kind": "grubber", "ix": g.widget_x, "iy": g.widget_y, "vx": g.vx, "face": g.facing,
            "stage": g.stage, "reserve": g.hunger, "w": insaniquarium_sim::guppycruncher::Guppycruncher::SIZE,
            "tank_entries": entries, "draws": draws, "events": events});
    }
    match newest(&b) {
        Some(f) => {
            let mut v = json!({"kind": kind_name(&f), "stage": f.stage, "ix": f.widget_x, "iy": f.widget_y,
            "vx": f.vx, "face": f.facing, "reserve": f.hunger, "ymin": f.ceil_y, "ymax": f.floor_y,
            "progress": f.growth, "w": f.size(), "tank_entries": entries, "draws": draws, "events": events});
            // A Breeder's interval is its birth threshold, not a drop interval.
            if !f.is_breeder() {
                v["drop_thr"] = json!(f.coin_interval);
            }
            v
        }
        None => json!({"kind": "none", "tank_entries": entries}),
    }
}

/// A bought creature updated alone for 120 ticks (`spawn_bought_*` + `update_fish`).
fn bought(slot: Slot) -> Value {
    let mut b = quiet(21, 3, 2);
    buy(&mut b, slot);
    let mut t = Tank::new(21);
    t.rng = b.rng.clone();
    let mut trace = Vec::new();
    match slot {
        Slot::Starcatcher | Slot::Guppycruncher => {
            let mut star = b.starcatchers.last().cloned();
            let mut grub = b.guppycrunchers.last().cloned();
            let r0 = star
                .as_ref()
                .map_or_else(|| grub.as_ref().unwrap().hunger, |s| s.hunger);
            let mut alive = true;
            for i in 0..120 {
                if alive {
                    if let Some(s) = &mut star {
                        alive = !s.update_remaster(false, &[], &mut t.rng).died;
                    } else if let Some(g) = &mut grub {
                        alive = !g.update_remaster(false, &[], &mut t.rng).died;
                    }
                }
                if i % 40 == 39 {
                    let (x, y, vx, vy) = match (&star, &grub) {
                        (Some(s), _) => (s.x, s.y, s.vx, s.vy),
                        (_, Some(g)) => (g.x, g.y, g.vx, g.vy),
                        _ => unreachable!(),
                    };
                    trace.push(json!([x, y, vx, vy]));
                }
            }
            let (kind, reserve) = match (&star, &grub) {
                (Some(s), _) => ("penta", s.hunger),
                (_, Some(g)) => ("grubber", g.hunger),
                _ => unreachable!(),
            };
            json!({"kind": kind, "start_reserve": r0, "reserve": reserve, "trace": trace, "alive": alive, "coins": t.coins.len()})
        }
        _ => {
            let mut f = match slot {
                Slot::Carnivore => b.carnivores.last(),
                Slot::Ultravore => b.ultravores.last(),
                Slot::Beetlemuncher => b.beetlemunchers.last(),
                _ => b.breeders.last(),
            }
            .cloned()
            .unwrap();
            let r0 = f.hunger;
            for i in 0..120 {
                if !f.dead {
                    t.step(&mut f);
                }
                if i % 40 == 39 {
                    trace.push(json!([f.x, f.y, f.vx, f.vy]));
                }
            }
            json!({"kind": kind_name(&f), "start_reserve": r0, "reserve": f.hunger, "trace": trace, "alive": !f.dead, "coins": t.coins.len()})
        }
    }
}

/// Pet `id` updated alone for 150 ticks in a quiet tank with one (still) guppy.
fn pet_swim(id: i32) -> Value {
    let mut b = quiet(31, 2, 2);
    // The remaster's `add_fish` has no shadow draw.
    let g = guppy(&mut b.rng, 300, 250, 1, 5000);
    b.guppies.push(g);
    b.add_pet(id);
    let i = b.fish_pets.len() - 1;
    // The remaster runs the pet's fish update (`update_fish` on a fish pet): our
    // fish-pet update alone, on the board (C12).
    let mut trace = Vec::new();
    for t in 0..150 {
        b.advance_clock();
        b.update_fish_pet_only(i);
        if t % 50 == 49 {
            let p = &b.fish_pets[i];
            trace.push(json!([p.x, p.y, p.vx, p.vy, p.cel]));
        }
    }
    let coins: Vec<i32> = b.coins.iter().map(|c| c.kind).collect();
    // Every pet in `fish_pets` is the remaster's kind "fpet".
    json!({"trace": trace, "coins": coins, "food": b.foods.len(), "fish": all_fish(&b),
           "kind": "fpet", "events": ev_types(&b.events), "drop_cnt": b.fish_pets[i].coin_timer})
}

pub fn register(r: &mut Reg) {
    // ---- hunger flash (our colour fade, `fade`/`fade_to_hungry`)
    // The flash is worked out at the start of the update from the hunger
    // then, as the remaster's `_pre_update` reads it: start at 307.
    r.run(136, || {
        let mut t = Tank::new(7);
        let mut f = t.guppy(300, 200, 0, 307);
        let mut out = Vec::new();
        for _ in 0..12 {
            t.step(&mut f);
            out.push(f.fade);
        }
        json!(out)
    });
    // The meal's update, then the 7 updates that see the jump (the remaster
    // test's `_hunger_flash` calls after the reserve went from 100 to 800).
    r.run(137, || {
        let mut t = Tank::new(7);
        let mut f = t.guppy(200, 200, 0, 101);
        mouth_pellet(&mut t, &f, 2);
        t.step(&mut f);
        let mut out = Vec::new();
        for _ in 0..7 {
            t.step(&mut f);
            out.push(f.fade);
        }
        assert!(t.foods.is_empty());
        json!(out)
    });
    r.run(138, || {
        // Every pellet gives at least +500, so a meal that leaves the fish below
        // 301 needs a tutorial guppy (it survives negative hunger): -450 → 250.
        let mut t = Tank::new(7);
        t.tutorial = true;
        let mut f = t.guppy(200, 200, 0, -449);
        f.announces = true;
        mouth_pellet(&mut t, &f, 0);
        t.step(&mut f);
        assert!(t.foods.is_empty() && f.hunger < 301);
        json!(f.fade)
    });
    r.run(139, || {
        let mut t = Tank::new(7);
        let mut f = t.guppy(300, 200, 0, 5000);
        (f.timer_108, f.timer_10c, f.timer_f8) = (2, 1, 3);
        let mut out = Vec::new();
        for _ in 0..4 {
            t.step(&mut f);
            out.push(json!([f.timer_108, f.timer_10c, f.timer_f8]));
        }
        json!(out)
    });

    // ---- fish update
    for (i, seed) in (1..=3u64).enumerate() {
        r.run(140 + i as u32, move || {
            let mut t = Tank::new(seed);
            let mut f = Fish::new(300, 200, &mut t.rng);
            f.announces = false;
            f.hunger = 5000;
            let mut trace = Vec::new();
            for i in 0..400 {
                t.step(&mut f);
                if i % 80 == 79 {
                    trace.push(json!([f.x, f.y, f.vx, f.vy, f.mode, f.cel]));
                }
            }
            json!({"trace": trace, "draws": t.draws()})
        });
    }
    for (i, vx) in [0.0, 1.0, 2.0, 3.0, -1.0].into_iter().enumerate() {
        r.run(143 + i as u32, move || {
            let mut t = Tank::new(7);
            let mut f = t.guppy(300, 200, 0, 5000);
            (f.mode, f.mode_timer, f.vx) = (7, 0, vx);
            t.step(&mut f);
            json!({"x": f.x, "y": f.y, "vy": f.vy, "ix": f.widget_x, "iy": f.widget_y, "px": f.prev.0, "py": f.prev.1})
        });
    }
    r.run(148, || {
        let mut b = quiet(3, 1, 2);
        buy(&mut b, Slot::Guppy);
        let mut f = b.guppies.last().cloned().unwrap();
        f.hunger = 5000;
        let start = json!([f.x, f.y, f.vy, f.vy_damp_timer]);
        let mut t = Tank::new(3);
        t.rng = b.rng.clone();
        let mut trace = Vec::new();
        for i in 0..60 {
            t.step(&mut f);
            if i % 10 == 9 {
                trace.push(json!([f.y, f.vy, f.vy_damp_timer]));
            }
        }
        json!({"start": start, "trace": trace})
    });
    r.skip(149, Skip::NoEquivalent, "the knock's third counter (imp_c) has no counterpart; our push_timer/push knock is Walter's glove (pet-walter.md), not under test here");
    for (i, (x, y)) in [(900, 200), (-50, 200), (300, 500), (300, 20)]
        .into_iter()
        .enumerate()
    {
        r.run(150 + i as u32, move || {
            let mut t = Tank::new(7);
            let mut f = t.guppy(x, y, 0, 5000);
            (f.mode, f.mode_timer) = (7, 0);
            t.step(&mut f);
            json!([f.x, f.y, f.widget_x, f.widget_y])
        });
    }
    r.run(154, || {
        let mut t = Tank::new(7);
        let mut f = t.guppy(538, 200, 0, 5000);
        (f.mode, f.mode_timer, f.vx) = (7, 0, 2.0);
        t.step(&mut f);
        let mut g = t.guppy(12, 200, 0, 5000);
        (g.mode, g.mode_timer, g.vx, g.facing) = (7, 0, -2.0, -1.0);
        t.step(&mut g);
        json!({"right": f.vx, "left": g.vx})
    });
    r.run(155, || {
        let mut t = Tank::new(7);
        let mut f = t.guppy(300, 200, 0, 5000);
        (f.mode, f.mode_timer) = (7, 0);
        let mut g = t.guppy(300, 200, 0, 5000);
        (g.mode, g.mode_timer, g.floor_y) = (7, 0, 300);
        t.step(&mut f);
        t.step(&mut g);
        json!([f.y, g.y])
    });
    r.run(156, || {
        let mut t = Tank::new(7);
        let mut f = t.guppy(100, 200, 2, 5000);
        f.coin_timer = 199;
        t.env.has_aliens = true;
        t.step(&mut f);
        assert_eq!((f.hunger, f.coin_timer, t.coins.len()), (5000, 199, 0));
        t.env.has_aliens = false;
        t.step(&mut f);
        json!({"reserve": f.hunger, "coins": t.coins.len(), "drop_cnt": f.coin_timer})
    });
    r.skip(157, Skip::NoEquivalent, "FishEnv::has_aliens is filled from Board::aliens_in (alien or Bilaterus list); no separate helper");
    for (n, slot) in [
        (158, Slot::Carnivore),
        (159, Slot::Ultravore),
        (161, Slot::Breeder),
        (162, Slot::Starcatcher),
        (163, Slot::Guppycruncher),
    ] {
        r.run(n, move || bought(slot));
    }
    r.skip(
        160,
        Skip::NotInPort,
        "buying a beetlemuncher: Board::purchase ignores shop slot 8 (TODO(spec) in board.rs)",
    );
    r.skip_range(164, 166, Skip::RemasterOnly, "tank-6 fish");
    for (i, id) in [
        2, 3, 4, 6, 8, 9, 10, 11, 12, 13, 15, 16, 17, 18, 19, 20, 21, 22, 23,
    ]
    .into_iter()
    .enumerate()
    {
        r.run(167 + i as u32, move || pet_swim(id));
    }
    r.skip_range(186, 190, Skip::RemasterOnly, "tank-6 pets 24-28");
    r.skip(
        191,
        Skip::NoEquivalent,
        "pet abilities in tank 5 run through final_battle.rs; covered by T0106, T0552",
    );

    // ---- fish animation, lure, idle movement
    r.skip_range(192, 252, Skip::NoEquivalent, "remaster animation helpers (_animate, _animate_pet, _pet_swim20, _glow_step, _pet_turn_start); ours run inside Fish::update (crate-private) and show in the cel traces of T0140-T0142, T0167-T0185");
    r.skip_range(
        253,
        255,
        Skip::NoEquivalent,
        "Gumbo-lure helper; ours is Fish::steer_to_lantern inside Fish::update (pet-gumbo.md)",
    );
    r.skip_range(256, 279, Skip::NoEquivalent, "the remaster's _idle_movement with a hand-integrated position; our swim modes run inside Fish::update, covered by T0140-T0147");

    // ---- hunger and starvation
    r.partial(280, || {
        let mut t = Tank::new(7);
        let mut f = t.guppy(300, 200, 1, 2);
        // The hunger step alone (the remaster's `_hunger_slot82`).
        t.with_world(&[], |w, env| f.hunger_only(env, w));
        assert!(!f.dead);
        t.with_world(&[], |w, env| f.hunger_only(env, w));
        json!({"reserve": f.hunger, "corpses": t.dead.len(), "corpse_class": t.dead.first().map_or(-1, |d| d.kind),
            "events": events_json(&t.events)})
    });
    r.run(281, || {
        let mut t = Tank::new(7);
        t.tutorial = true;
        let mut f = t.guppy(300, 200, 0, 0);
        f.announces = true;
        let mut out = Vec::new();
        for start in [0, -199, -399, -498, -499] {
            f.hunger = start;
            t.message.text.clear();
            t.step(&mut f);
            out.push(json!([
                f.hunger,
                t.message.text,
                t.message.flash,
                t.message.timer,
                if f.dead { 0 } else { 1 }
            ]));
        }
        json!(out)
    });
    r.run(282, || {
        let mut t = Tank::new(7);
        t.tutorial = true;
        let mut msgs = Vec::new();
        for _ in 0..4 {
            let mut f = t.guppy(300, 200, 0, 0);
            f.announces = true;
            t.message.text.clear();
            t.step(&mut f);
            msgs.push(t.message.text.clone());
        }
        let shown: Vec<usize> = (0..HINTS).filter(|&i| t.hints[i]).collect();
        json!({"msgs": msgs, "shown": shown})
    });
    r.skip(283, Skip::RemasterOnly, "QA fish-immortality debug switch");
    r.run(284, || {
        let mut t = Tank::new(7);
        t.tutorial = true;
        let mut f = t.guppy(300, 200, 0, -1000);
        f.announces = true;
        f.dead = true;
        t.step(&mut f);
        json!(f.hunger)
    });
    // The hunger step alone (`Fish::hunger_only`, the remaster's `_hunger_slot82`).
    r.run(285, || {
        let mut t = Tank::new(7);
        let mut p = Food::new_pellet(100, 100, 0, &mut t.rng);
        p.delay = 0;
        t.foods.push(p);
        let mut f = t.guppy(300, 200, 0, 501);
        let at500 = t.with_world(&[], |w, env| f.hunger_only(env, w));
        let at499 = t.with_world(&[], |w, env| f.hunger_only(env, w));
        json!({"500": at500, "499": at499, "vx": f.vx, "vy": f.vy})
    });
    for (n, kind) in [(286, 1), (287, 4)] {
        r.run(n, move || {
            let mut t = Tank::new(7);
            let mut p = Food::new_pellet(100, 100, 0, &mut t.rng);
            p.delay = 0;
            t.foods.push(p);
            let a = Alien::new(400, 100, kind, &mut t.rng);
            t.env.has_aliens = true;
            t.env.gus_first = a.kind == 4;
            let mut f = t.guppy(300, 200, 0, 100);
            // The hunger step alone (the remaster's `_hunger_slot82`).
            let seeking = t.with_world(&[], |w, env| f.hunger_only(env, w));
            assert_eq!(f.hunger, 100);
            json!({"vx": f.vx, "seeking": seeking})
        });
    }
    r.skip(288, Skip::NoEquivalent, "Bilaterus-only waves set FishEnv::has_aliens like any wave (Board::aliens_in); covered by T0286");
    r.run(289, || {
        let mut t = Tank::new(7);
        let mut p = Food::new_pellet(100, 100, 0, &mut t.rng);
        p.delay = 0;
        t.foods.push(p);
        let mut f = Fish::new_breeder(300, 200, &mut t.rng);
        // The hunger step alone (the remaster's `_breeder_hunger`).
        f.hunger = 501;
        let at500 = t.with_world(&[], |w, env| f.hunger_only(env, w));
        let at499 = t.with_world(&[], |w, env| f.hunger_only(env, w));
        f.hunger = 1;
        let dying = t.with_world(&[], |w, env| f.hunger_only(env, w));
        assert!(!dying && f.dead);
        json!({"corpse_class": t.dead.first().map_or(-1, |d| d.kind), "events": ev_types(&t.events),
            "seek_500": at500, "seek_499": at499})
    });
    r.skip(
        290,
        Skip::NoEquivalent,
        "Breeder hunger helper; same FishEnv path as guppies (T0156, T0287)",
    );

    // ---- death
    r.run(291, || {
        // On a new board, so the guppy (id 1) and its corpse (id 2) are
        // numbered: one fish update starves it (hunger 1).
        let mut b = quiet(7, 1, 2);
        let i = board_guppy(&mut b, 300, 200, 2, 1);
        (b.guppies[i].vx, b.guppies[i].vy) = (1.5, 0.5);
        b.stamp_new();
        b.update_one_fish(FishList::Guppy, i, false);
        b.stamp_new();
        let d = &b.dead_fish[0];
        json!({"corpse": {"cls": d.kind, "x": d.x, "y": d.y, "ix": d.widget_x, "iy": d.widget_y, "vx": d.vx,
            "vy": d.vy, "div": d.divisor, "age": d.life, "revive": d.turn, "w": d.size(), "h": d.size(),
            "face": if d.facing_right { 1.0 } else { -1.0 }, "kind": "dead", "id": d.seq},
            "fish": b.guppies.len(), "events": events_json(&b.events)})
    });
    r.skip(292, Skip::NoEquivalent, "missile-on-fish link is cleared by the board's missile code; covered by the Stanley/alien missile tests (t_40b)");
    let cases = [
        ("fish", 0),
        ("fish", 1),
        ("fish", 2),
        ("fish", 3),
        ("fish", 4),
        ("oscar", 5),
        ("ultra", 6),
        ("gekko", 7),
        ("penta", 0),
        ("grubber", 0),
        ("breeder", 0),
        ("breeder", 1),
        ("breeder", 2),
    ];
    for (i, (kind, stage)) in cases.into_iter().enumerate() {
        r.run(293 + i as u32, move || {
            let d = corpse_of(kind, stage);
            json!({"cls": d.kind, "vx": d.vx, "vy": d.vy, "age": d.life, "revive": d.turn, "w": d.size(), "h": d.size()})
        });
    }
    r.skip_range(306, 308, Skip::RemasterOnly, "tank-6 fish");
    r.skip(
        309,
        Skip::NoEquivalent,
        "fish-type pets leave no corpse in our port (they are not starved); guppy corpses: T0293",
    );
    r.run(310, || {
        let mut out = Vec::new();
        for (y, vy) in [(200.0, 0.0), (114.0, 0.0), (200.0, -3.0), (200.0, -3.5)] {
            let mut f = Fish::new(200, y as i32, &mut rng(7));
            (f.x, f.y, f.vx, f.vy, f.divisor, f.stage) = (200.0, y, 0.0, vy, 2.0, 0);
            out.push(DeadFish::from_fish(&f).vy);
        }
        json!(out)
    });
    for (i, cls) in [0, 5, 6, 8, 9, 10].into_iter().enumerate() {
        r.run(311 + i as u32, move || {
            let mut d = blank_corpse(cls, 300.0, 200.0, 1.0, -2.0, 2.0, 125);
            let (mut ticks, mut min_y) = (0, 1000.0f64);
            loop {
                let keep = d.update_with(crate::reg::RULES.remaster);
                ticks += 1;
                min_y = min_y.min(d.y);
                if !keep || ticks >= 2000 {
                    break;
                }
            }
            json!({"ticks_until_gone": ticks, "highest_y": min_y, "rest_y": d.y, "rest_x": d.x, "vx": d.vx, "vy": d.vy})
        });
    }
    r.run(317, || {
        let mut out = Vec::new();
        for (x, vx, y) in [
            (535.0, 3.0, 300.0),
            (12.0, -3.0, 300.0),
            (300.0, -0.02, 300.0),
            (300.0, 0.02, 300.0),
            (300.0, 0.0, 80.0),
        ] {
            let mut d = blank_corpse(0, x, y, vx, 0.0, 1.0, 125);
            for _ in 0..5 {
                d.update_with(crate::reg::RULES.remaster);
            }
            out.push(json!([
                d.x, d.y, d.vx, d.vy, d.widget_x, d.widget_y, d.life
            ]));
        }
        json!(out)
    });
    // Angie's touch sets the corpse's revive countdown (`turn`) to 10.
    r.partial(318, || {
        let mut b = quiet(7, 1, 2);
        board_guppy(&mut b, 500, 100, 0, 5000);
        let mut f = Fish::new(300, 200, &mut rng(7));
        pinned(&mut f, 2, 0);
        let mut d = DeadFish::from_fish(&f);
        d.turn = 10;
        b.dead_fish.push(d);
        let n = b.guppies.len();
        let mut ticks = 0;
        while !b.dead_fish.is_empty() && ticks < 50 {
            b.update();
            ticks += 1;
        }
        let g = if b.guppies.len() > n { b.guppies.last() } else { None };
        json!({"ticks": ticks, "kind": g.map_or("none", kind_name), "stage": g.map_or(-1, |f| f.stage),
            "pos": g.map(|f| [f.widget_x, f.widget_y]), "events": events_json(&b.events)})
    });
    r.run(319, || {
        let mut d = blank_corpse(0, 300.0, 380.0, 0.0, 0.0, 1.0, 0);
        let mut list = vec![];
        if d.update_with(crate::reg::RULES.remaster) {
            list.push(d);
        }
        json!(list.len())
    });
    for cls in 0..=12 {
        r.partial(320 + cls as u32, move || revive(cls));
    }
    r.skip_range(333, 335, Skip::RemasterOnly, "tank-6 fish");
}
