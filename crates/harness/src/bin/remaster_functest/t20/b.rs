//! t_20b_carnivores: Beetlemuncher (T0616–T0621), Breeder (T0622–T0641),
//! Ultravore (T0642–T0649), Carnivore (T0650–T0664) and the shared
//! carnivore-family hunger and steering (T0665–T0682).
//!
//! The remaster's tests call the hunters' internal helpers (`_oscar_seek`,
//! `_gekko_eat_test`, ...) on a creature outside the tank. Here each case is
//! one or more full `Fish::update` ticks through [`fish_tick`]. Where an
//! eat test starts from a reserve that would make our hunter not hungry after
//! the update's own hunger tick, the comment says how it is set.

use super::{Prey, Tick, brd, corpse, fish_call, fish_tick, obj, place_fish, unlocked};
use crate::reg::{Reg, Skip, ev_types, events_json};
use insaniquarium_sim::Board;
use insaniquarium_sim::alien::Alien;
use insaniquarium_sim::board::ClickResult;
use insaniquarium_sim::fish::{Fish, FishKind};
use insaniquarium_sim::food::Food;
use insaniquarium_sim::coin::{Coin, kind};
use insaniquarium_sim::shop::Slot;
use serde_json::{Value, json};
use sexy_core::rand::MtRand;

/// The four hunter kinds.
#[derive(Clone, Copy, PartialEq, Eq)]
enum K {
    Oscar,
    Gekko,
    Ultra,
    Breeder,
}

impl K {
    /// The list the hunter's update reads as prey (Beetlemunchers read the
    /// coin list for their Beetles, which [`fish_tick`] always passes).
    fn prey(self) -> Prey {
        match self {
            K::Oscar => Prey::Guppies,
            K::Ultra => Prey::Carnivores,
            K::Gekko | K::Breeder => Prey::None,
        }
    }
}

/// The remaster's kind names.
fn kind_name(f: &Fish) -> &'static str {
    match f.kind {
        FishKind::Carnivore => "oscar",
        FishKind::Beetlemuncher => "gekko",
        FishKind::Ultravore => "ultra",
        FishKind::Breeder => "breeder",
        FishKind::Guppy => "fish",
        _ => "pet",
    }
}

/// The remaster's `FF` fields our `Fish` has (`flag228` has no counterpart).
/// The interval is `birth_thr` for a Breeder, `drop_thr` otherwise.
fn fish_obs(f: &Fish) -> Value {
    let size = f.size();
    let mut v = json!({"kind": kind_name(f), "stage": f.stage, "x": f.x, "y": f.y, "ix": f.widget_x,
        "iy": f.widget_y, "w": size, "h": size, "vx": f.vx, "vy": f.vy, "div": f.divisor,
        "reserve": f.hunger, "state": f.mode, "thresh": f.growth_needed, "imp_v": f.vy_damp_timer,
        "ymin": f.ceil_y, "ymax": f.floor_y, "xmin": f.min_x, "xmax": f.max_x, "face": f.facing,
        "progress": f.growth, "flag228": f.announces});
    let key = if f.is_breeder() {
        "birth_thr"
    } else {
        "drop_thr"
    };
    v[key] = json!(f.coin_interval);
    v
}

/// The remaster's `_mk(b, kind, x, y, reserve)`: a hunter placed at rest,
/// swim state 1. Its Beetlemuncher comes from the bought-spawn path
/// (`spawn_bought_gekko`): the x and y draws, the ctor (7 draws), then the
/// dive's vy and damping draws, all overwritten here.
fn mk(b: &mut Board, k: K, x: f64, y: f64, reserve: i32) -> Fish {
    let (ix, iy) = (x as i32, y as i32);
    let mut f = match k {
        K::Oscar => Fish::new_carnivore(ix, iy, &mut b.rng),
        K::Ultra => Fish::new_ultravore(ix, iy, &mut b.rng),
        K::Breeder => Fish::new_breeder(ix, iy, &mut b.rng),
        K::Gekko => {
            b.rng.next_u31();
            b.rng.next_u31();
            let f = Fish::new_beetlemuncher(ix, iy, &mut b.rng);
            b.rng.next_u31();
            b.rng.next_u31();
            f
        }
    };
    place_fish(&mut f, x, y);
    f.hunger = reserve;
    f.mode = 1;
    f
}

/// The remaster's `_prey`: a baby guppy, a Beetle (a kind-20 coin) or a
/// carnivore.
fn add_prey(b: &mut Board, k: K, x: i32, y: i32) {
    match k {
        K::Gekko => b.coins.push(Coin::new_bug(x, y)),
        K::Ultra => {
            let c = Fish::new_carnivore(x, y, &mut b.rng);
            b.carnivores.push(c);
        }
        _ => guppy(b, x, y, 0),
    }
}

fn guppy(b: &mut Board, x: i32, y: i32, stage: i32) {
    b.add_guppy_at(x, y);
    b.guppies.last_mut().unwrap().stage = stage;
}

/// The remaster's `H.alien(b)`: a Sylvester at (300, 150).
fn alien(b: &mut Board) {
    let a = Alien::new(300, 150, 1, &mut b.rng);
    b.aliens.push(a);
}

/// A pellet at (x, y) (the remaster's `H.food`).
fn food(b: &mut Board, x: i32, y: i32, level: i32) {
    let f = Food::new_pellet(x, y, level, &mut b.rng);
    b.foods.push(f);
}

fn tick(b: &mut Board, f: &mut Fish, k: K) -> Tick {
    fish_tick(b, f, k.prey())
}

/// The hunter's bite alone (`Fish::contact_only`, the remaster's
/// `_oscar_eat_test` / `_gekko_eat_test` / `_ultra_contact`).
fn contact(b: &mut Board, f: &mut Fish, k: K) -> Tick {
    fish_call(b, f, k.prey(), |f, _, w| f.contact_only(w))
}

/// The hunger step alone (`Fish::hunger_only`, the remaster's
/// `_oscar_hunger`): true while hunting.
fn hunger(b: &mut Board, f: &mut Fish, k: K) -> (bool, Tick) {
    let mut got = false;
    let t = fish_call(b, f, k.prey(), |f, env, w| got = f.hunger_only(env, w));
    (got, t)
}

/// Which of `cands` the hunter goes for. Our target choice is internal, so
/// the target is the candidate whose lone 40-tick chase gives the same path
/// as the chase with every candidate (and the ignored `decoys`) in.
/// `add(b, x, y, tag)` adds one prey; candidates are added with tag −1.
fn target_of(
    setup: impl Fn(&mut Board) -> Fish,
    k: K,
    decoys: &[(i32, i32, i32)],
    cands: &[(i32, i32)],
    add: impl Fn(&mut Board, i32, i32, i32),
) -> Value {
    let path = |decoys: &[(i32, i32, i32)], prey: &[(i32, i32)]| {
        let mut b = Board::new(MtRand::new(1), MtRand::new(1));
        b.rules = crate::reg::RULES;
        let mut f = setup(&mut b);
        for &(x, y, s) in decoys {
            add(&mut b, x, y, s);
        }
        for &(x, y) in prey {
            add(&mut b, x, y, -1);
        }
        let mut xs = Vec::new();
        for _ in 0..40 {
            tick(&mut b, &mut f, k);
            xs.push((f.x, f.y));
        }
        xs
    };
    let all = path(decoys, cands);
    match cands.iter().find(|&&c| path(&[], &[c]) == all) {
        Some(&(x, y)) => json!([x, y]),
        None => Value::Null,
    }
}

/// Run until `gone(b)` (the prey left its list) or 400 ticks.
fn run_until_eaten(b: &mut Board, f: &mut Fish, k: K, gone: impl Fn(&Board) -> bool) -> Value {
    let mut eaten = -1;
    for i in 0..400 {
        tick(b, f, k);
        if gone(b) {
            eaten = i + 1;
            break;
        }
    }
    json!({"eaten_tick": eaten, "reserve": f.hunger, "x": f.x, "y": f.y})
}

fn bought(r: ClickResult) -> bool {
    matches!(r, ClickResult::Bought(_))
}

fn corpses(t: &Tick, size: i32) -> Value {
    json!(t.dead.iter().map(|d| corpse(d, size)).collect::<Vec<_>>())
}

/// A Beetle coin (`tag` 1: already collected), or a silver coin (`tag` 2).
fn beetle(b: &mut Board, x: i32, y: i32, tag: i32) {
    let mut c = if tag == 2 {
        Coin::new(x, y, 1)
    } else {
        Coin::new_bug(x, y)
    };
    c.collected = tag == 1;
    b.coins.push(c);
}

/// The Beetles left in the tank.
fn beetles(b: &Board) -> usize {
    b.coins.iter().filter(|c| c.kind == kind::BUG).count()
}

/// The steering tables: speed after one steering tick (`mode_timer` 3) by
/// offset of the hunter's mouth from its prey, the other axis kept far away.
fn steering(k: K, res: i32) -> Value {
    let ax = if k == K::Ultra { 80.0 } else { 40.0 };
    let ay = match k {
        K::Oscar => 50.0,
        K::Gekko => 45.0,
        _ => 90.0,
    };
    let mut xs = Vec::new();
    for off in [70, 47, 43, 41, 40, 39, 37, 35, 33, 10] {
        let mut b = brd(1, 4, 2);
        let mut f = mk(&mut b, k, 300.0 + f64::from(off) - ax, 100.0, res);
        add_prey(&mut b, k, 300, 320);
        f.mode_timer = 3;
        tick(&mut b, &mut f, k);
        xs.push((off.to_string(), json!(f.vx)));
    }
    let mut ys = Vec::new();
    for off in [70, 45, 42, 40, 38, 36, 34, 10] {
        let mut b = brd(1, 4, 2);
        let mut f = mk(&mut b, k, 20.0, 200.0 + f64::from(off) - ay, res);
        add_prey(&mut b, k, 420, 200);
        f.mode_timer = 3;
        tick(&mut b, &mut f, k);
        ys.push((off.to_string(), json!(f.vy)));
    }
    json!({"x": obj(xs), "y": obj(ys)})
}

pub fn register(r: &mut Reg) {
    // ---- Beetlemuncher
    r.skip(
        616,
        Skip::NotInPort,
        "buying a Beetlemuncher (shop slot 8): Board::purchase ignores the slot",
    );
    // Our purchase ignores slot 8 everywhere, so this matches for that reason.
    r.run(617, || {
        let mut b = brd(7, 3, 1);
        b.shop.reveal(Slot::Beetlemuncher, false);
        b.money = 5000;
        let ok = bought(b.purchase(Slot::Beetlemuncher));
        json!({"ok": ok, "money": b.money, "fish": b.beetlemunchers.len()})
    });
    // Decoys: a silver coin and a collected Beetle.
    r.run(618, || {
        let t = target_of(
            |b| mk(b, K::Gekko, 300.0, 200.0, 400),
            K::Gekko,
            &[(300, 200, 2), (310, 210, 1)],
            &[(100, 300), (380, 150)],
            beetle,
        );
        json!({"target": t})
    });
    // The bite alone, as the remaster's `_gekko_eat_test`.
    r.run(619, || {
        let mut out = Vec::new();
        for (name, res, dx) in [
            ("eat_from_100", 100, 0),
            ("eat_from_500", 500, 0),
            ("near_miss", 100, -30),
        ] {
            let mut b = brd(1, 3, 2);
            let mut f = mk(&mut b, K::Gekko, 300.0, 200.0, res);
            add_prey(&mut b, K::Gekko, 300 + dx, 200);
            contact(&mut b, &mut f, K::Gekko);
            let v = json!({"reserve": f.hunger, "eat": f.eat_timer, "beetles": beetles(&b),
                "events": ev_types(&b.events)});
            out.push((name, v));
        }
        obj(out)
    });
    r.run(620, || {
        let mut b = brd(3, 3, 2);
        let mut f = mk(&mut b, K::Gekko, 300.0, 200.0, 900);
        f.coin_timer = f.coin_interval - 2;
        tick(&mut b, &mut f, K::Gekko);
        tick(&mut b, &mut f, K::Gekko);
        let c = b.coins.first();
        json!({"drop_thr": f.coin_interval, "value": c.map(|c| c.value()),
            "coin_kind": c.map(|c| c.kind)})
    });
    r.partial(621, || {
        let mut b = brd(4, 3, 2);
        let mut f = mk(&mut b, K::Gekko, 100.0, 150.0, 450);
        add_prey(&mut b, K::Gekko, 350, 300);
        let mut o = run_until_eaten(&mut b, &mut f, K::Gekko, |b| beetles(b) == 0);
        o["events"] = ev_types(&b.events);
        o
    });

    // ---- Breeder
    for (n, seed) in [(622, 1), (623, 2), (624, 3)] {
        r.partial(n, move || {
            let mut b = brd(seed, 4, 1);
            fish_obs(&Fish::new_breeder(200, 150, &mut b.rng))
        });
    }
    // The remaster's `alien_type` is our wave kind.
    r.run(625, || {
        let mut b = Board::start_level_with(crate::reg::RULES, MtRand::new(5), MtRand::new(5), 4, 1, &[]);
        b.rules = crate::reg::RULES;
        json!({"fish": b.breeders.first().map(fish_obs), "unlocked": unlocked(&b),
            "alien_type": b.wave_kind})
    });
    r.skip(
        626,
        Skip::NoEquivalent,
        "add_breeder is a remaster helper; level-start and bought Breeders are T0625, T0627",
    );
    r.partial(627, || {
        let mut b = brd(7, 4, 1);
        b.shop.reveal(Slot::Breeder, false);
        b.money = 200;
        b.purchase(Slot::Breeder);
        json!({"fish": b.breeders.first().map(fish_obs), "events": ev_types(&b.events)})
    });
    // Our pellet levels 2 and up feed the same (quality 3 = a level-3 pellet).
    for (n, level) in [(628, 0), (629, 1), (630, 2), (631, 3)] {
        r.partial(n, move || {
            let mut b = brd(2, 4, 1);
            let mut f = mk(&mut b, K::Breeder, 200.0, 200.0, 100);
            f.growth_needed = 99;
            food(&mut b, 220, 220, level);
            tick(&mut b, &mut f, K::Breeder);
            json!({"reserve": f.hunger, "progress": f.growth, "eat": f.eat_timer, "events": ev_types(&b.events)})
        });
    }
    r.run(632, || {
        let mut b = brd(8, 4, 1);
        b.shop.lock_all();
        let mut f = mk(&mut b, K::Breeder, 200.0, 200.0, 100);
        let th0 = f.growth_needed;
        let mut log = Vec::new();
        let mut meals = 0;
        while f.stage < 2 && meals < 40 {
            f.hunger = 100;
            food(&mut b, f.widget_x + 20, f.widget_y + 20, 0);
            let s0 = f.stage;
            tick(&mut b, &mut f, K::Breeder);
            meals += 1;
            if f.stage != s0 {
                log.push(
                    json!({"meal": meals, "stage": f.stage, "next_thresh": f.growth_needed,
                    "drop_cnt": f.coin_timer, "birth_thr": f.coin_interval, "rt": f.pulse_timer}),
                );
            }
        }
        json!({"thresh0": th0, "log": log})
    });
    // The growth check alone (`Fish::breeder_growth_only`).
    r.run(633, || {
        let mut b = brd(8, 4, 1);
        let mut f = mk(&mut b, K::Breeder, 200.0, 200.0, 100);
        f.stage = 2;
        f.growth = 500;
        fish_call(&mut b, &mut f, Prey::None, |f, _, w| f.breeder_growth_only(w));
        json!({"stage": f.stage, "progress": f.growth, "events": ev_types(&b.events)})
    });
    r.run(634, || {
        let mut b = brd(8, 4, 1);
        let mut f = mk(&mut b, K::Breeder, 200.0, 200.0, 1000);
        f.coin_timer = f.coin_interval - 1;
        tick(&mut b, &mut f, K::Breeder);
        json!({"fish": 1 + b.guppies.len(), "drop_cnt": f.coin_timer})
    });
    for (n, stage) in [(635, 1), (636, 2)] {
        r.partial(n, move || {
            let mut b = brd(8, 4, 1);
            let mut f = mk(&mut b, K::Breeder, 200.0, 200.0, 1000);
            f.stage = stage;
            f.coin_timer = f.coin_interval - 1;
            tick(&mut b, &mut f, K::Breeder);
            let baby = b.guppies.last().map(|g| json!([g.widget_x, g.widget_y]));
            json!({"baby": baby, "events": ev_types(&b.events)})
        });
    }
    r.run(637, || {
        let mut b = brd(8, 4, 1);
        let mut f = mk(&mut b, K::Breeder, 200.0, 200.0, 1000);
        f.stage = 1;
        f.coin_timer = f.coin_interval - 1;
        alien(&mut b);
        for _ in 0..5 {
            tick(&mut b, &mut f, K::Breeder);
        }
        json!({"fish": 1 + b.guppies.len(), "reserve": f.hunger})
    });
    // The remaster grows it with `_breeder_growth` before tick 1; ours grows
    // when it eats a pellet inside tick 1, which leaves the same state after
    // tick 1, so the feeding tick is counted as tick 1.
    r.run(638, || {
        let mut b = brd(12, 4, 1);
        let mut f = mk(&mut b, K::Breeder, 200.0, 200.0, 100);
        f.growth = f.growth_needed - 1;
        food(&mut b, 220, 220, 0);
        let mut births = Vec::new();
        for i in 0..3000 {
            if i > 0 {
                f.hunger = 1000;
            }
            if tick(&mut b, &mut f, K::Breeder).babies > 0 {
                births.push(i + 1);
            }
            if births.len() == 2 {
                break;
            }
        }
        json!({"birth_thr": f.coin_interval, "births": births})
    });
    for (n, stage) in [(639, 0), (640, 1), (641, 2)] {
        r.partial(n, move || {
            let mut b = brd(1, 4, 1);
            let mut f = mk(&mut b, K::Breeder, 200.0, 200.0, 1);
            f.stage = stage;
            let t = tick(&mut b, &mut f, K::Breeder);
            let kind = events_json(&b.events).first().map(|e| e["kind"].clone());
            json!({"dead": corpses(&t, f.size()), "events": ev_types(&b.events), "event_kind": kind})
        });
    }

    // ---- Ultravore
    r.partial(642, || {
        let mut b = brd(7, 4, 2);
        b.shop.reveal(Slot::Ultravore, false);
        b.money = 10000;
        b.purchase(Slot::Ultravore);
        json!({"fish": b.ultravores.first().map(fish_obs), "unlocked": unlocked(&b), "events": ev_types(&b.events)})
    });
    r.run(643, || {
        let mut b = brd(7, 4, 1);
        b.shop.reveal(Slot::Ultravore, false);
        b.money = 20000;
        let ok = bought(b.purchase(Slot::Ultravore));
        json!({"ok": ok, "money": b.money})
    });
    r.partial(644, || {
        let mut b = brd(3, 4, 2);
        fish_obs(&Fish::new_ultravore(200, 150, &mut b.rng))
    });
    // The guppy decoy (tag 0) goes in the guppy list, which ultravores do
    // not read.
    r.run(645, || {
        let t = target_of(
            |b| mk(b, K::Ultra, 200.0, 150.0, 400),
            K::Ultra,
            &[(240, 200, 0)],
            &[(20, 300), (330, 220)],
            |b, x, y, tag| {
                if tag == 0 {
                    guppy(b, x, y, 0);
                } else {
                    add_prey(b, K::Ultra, x, y);
                }
            },
        );
        json!({"target": t})
    });
    // The contact alone, as the remaster's `_ultra_contact`.
    r.run(646, || {
        let mut out = Vec::new();
        for (name, res, dy) in [
            ("eat_from_100", 100, 50),
            ("eat_from_500", 500, 50),
            ("near_miss", 100, -5),
        ] {
            let mut b = brd(1, 4, 2);
            let mut f = mk(&mut b, K::Ultra, 200.0, 150.0, res);
            add_prey(&mut b, K::Ultra, 240, 150 + dy);
            contact(&mut b, &mut f, K::Ultra);
            let mut kinds = vec!["ultra"];
            kinds.extend(b.carnivores.iter().map(kind_name));
            let v = json!({"reserve": f.hunger, "eat": f.eat_timer, "fish": kinds,
                "events": ev_types(&b.events)});
            out.push((name, v));
        }
        obj(out)
    });
    r.skip(
        647,
        Skip::RemasterOnly,
        "the immortal-fish cheat (qa_immortal_fish)",
    );
    r.run(648, || {
        let mut b = brd(3, 4, 2);
        let mut f = mk(&mut b, K::Ultra, 200.0, 150.0, 1000);
        f.coin_timer = f.coin_interval - 1;
        tick(&mut b, &mut f, K::Ultra);
        json!({"drop_thr": f.coin_interval, "value": b.coins.first().map(|c| c.value())})
    });
    r.run(649, || {
        let mut b = brd(4, 4, 2);
        let mut f = mk(&mut b, K::Ultra, 50.0, 100.0, 450);
        add_prey(&mut b, K::Ultra, 400, 250);
        run_until_eaten(&mut b, &mut f, K::Ultra, |b| b.carnivores.is_empty())
    });

    // ---- Carnivore
    r.partial(650, || {
        let mut b = brd(3, 1, 3);
        fish_obs(&Fish::new_carnivore(200, 150, &mut b.rng))
    });
    for (n, tank, level) in [(651, 1, 3), (652, 4, 1), (653, 4, 2)] {
        r.partial(n, move || {
            let mut b = brd(7, tank, level);
            b.shop.lock_all();
            b.shop.reveal(Slot::Carnivore, false);
            b.money = 1500;
            b.purchase(Slot::Carnivore);
            json!({"fish": b.carnivores.first().map(fish_obs), "unlocked": unlocked(&b),
                   "events": ev_types(&b.events)})
        });
    }
    r.run(654, || {
        let mut b1 = brd(7, 1, 2);
        b1.shop.reveal(Slot::Carnivore, false);
        b1.money = 5000;
        let mut b2 = brd(7, 1, 3);
        b2.shop.reveal(Slot::Carnivore, false);
        b2.money = 999;
        let res = [
            bought(b1.purchase(Slot::Carnivore)),
            bought(b2.purchase(Slot::Carnivore)),
        ];
        json!({"results": res, "fish": b1.carnivores.len() + b2.carnivores.len()})
    });
    // Targets as in T0645 (the grown guppy is a decoy); the alert timer
    // (`timer_f8`, the remaster's cf8) after one update with each set.
    r.run(655, || {
        let add = |b: &mut Board, x: i32, y: i32, s: i32| guppy(b, x, y, s.max(0));
        let setup = |b: &mut Board| mk(b, K::Oscar, 300.0, 200.0, 400);
        let alert = |gs: &[(i32, i32, i32)]| {
            let mut b = brd(1, 1, 3);
            let mut f = setup(&mut b);
            for &(x, y, s) in gs {
                add(&mut b, x, y, s);
            }
            tick(&mut b, &mut f, K::Oscar);
            f.timer_f8
        };
        let big = (300, 210, 1);
        let target = target_of(setup, K::Oscar, &[big], &[(50, 300), (420, 180)], add);
        let close = target_of(
            setup,
            K::Oscar,
            &[big],
            &[(50, 300), (420, 180), (330, 220)],
            add,
        );
        let cf = [
            alert(&[big]),
            alert(&[big, (50, 300, 0), (420, 180, 0)]),
            alert(&[big, (50, 300, 0), (420, 180, 0), (330, 220, 0)]),
        ];
        json!({"target": target, "close_target": close, "cf8": cf})
    });
    // T0656 (Virtual Tank feeder fish) is in t82/tank.rs.
    // The bite alone, as the remaster's `_oscar_eat_test`.
    for (n, res) in [(657, 100), (658, 500)] {
        r.run(n, move || {
            let mut b = brd(1, 1, 3);
            let mut f = mk(&mut b, K::Oscar, 300.0, 200.0, res);
            guppy(&mut b, 300, 205, 0);
            contact(&mut b, &mut f, K::Oscar);
            json!({"reserve": f.hunger, "eat": f.eat_timer, "events": ev_types(&b.events)})
        });
    }
    r.run(659, || {
        let mut b = brd(1, 1, 3);
        let mut f = mk(&mut b, K::Oscar, 300.0, 200.0, 100);
        guppy(&mut b, 300, 205, 1);
        contact(&mut b, &mut f, K::Oscar);
        guppy(&mut b, 300, 180, 0);
        contact(&mut b, &mut f, K::Oscar);
        json!({"eat": f.eat_timer, "fish": 1 + b.guppies.len()})
    });
    r.skip(
        660,
        Skip::RemasterOnly,
        "the immortal-fish cheat (qa_immortal_fish)",
    );
    r.skip(
        661,
        Skip::NoEquivalent,
        "_oscar_feed is internal (our eat runs only from a bite); +900 and the 1300 cap are T0657, T0658",
    );
    r.run(662, || {
        let mut b = brd(3, 1, 3);
        let mut f = mk(&mut b, K::Oscar, 300.0, 200.0, 1000);
        alien(&mut b);
        f.coin_timer = f.coin_interval - 1;
        tick(&mut b, &mut f, K::Oscar);
        let with_alien = b.coins.len();
        b.aliens.clear();
        tick(&mut b, &mut f, K::Oscar);
        let value = if with_alien == 0 {
            b.coins.first().map(|c| c.value())
        } else {
            None
        };
        json!({"drop_thr": f.coin_interval, "value": value})
    });
    r.partial(663, || {
        let mut b = brd(4, 1, 3);
        let mut f = mk(&mut b, K::Oscar, 60.0, 120.0, 450);
        guppy(&mut b, 400, 300, 0);
        let mut o = run_until_eaten(&mut b, &mut f, K::Oscar, |b| b.guppies.is_empty());
        o["events"] = ev_types(&b.events);
        o
    });
    // `Board::add_carnivore` is BuyCarnivore's spawn (the remaster's
    // `spawn_bought_oscar`); the fish is then updated on its own.
    r.run(664, || {
        let mut b = brd(9, 1, 4);
        b.add_carnivore();
        let mut f = b.carnivores.remove(0);
        let r0 = f.hunger;
        let mut n = 0;
        while !f.dead && n < 2000 {
            tick(&mut b, &mut f, K::Oscar);
            n += 1;
        }
        json!({"reserve0": r0, "ticks": n, "drop_thr": f.coin_interval, "diamonds": b.coins.len()})
    });

    // ---- Carnivore-family hunger and steering
    for (base, k) in [(665, K::Oscar), (671, K::Gekko), (677, K::Ultra)] {
        // The hunger step alone (`_oscar_hunger`).
        r.run(base, move || {
            let mut out = Vec::new();
            for r0 in [501, 500] {
                let mut b = brd(1, 4, 2);
                let mut f = mk(&mut b, k, 100.0, 150.0, r0);
                add_prey(&mut b, k, 400, 300);
                f.mode_timer = 10;
                let (hunting, _) = hunger(&mut b, &mut f, k);
                let v = json!({"hunting": hunting, "reserve": f.hunger, "vx": f.vx, "vy": f.vy});
                out.push((r0.to_string(), v));
            }
            obj(out)
        });
        r.skip(
            base + 1,
            Skip::NoEquivalent,
            "_oscar_seek's no-target return is internal; not hunting without prey is T0665, T0671, T0677",
        );
        r.run(base + 2, move || {
            let mut b = brd(1, 4, 2);
            let mut f = mk(&mut b, k, 100.0, 150.0, 2);
            let mut dead = Tick::default();
            let mut returns = Vec::new();
            for _ in 0..2 {
                let (got, t) = hunger(&mut b, &mut f, k);
                returns.push(got);
                dead.dead.extend(t.dead);
            }
            let kind = events_json(&b.events).first().map(|e| e["kind"].clone());
            json!({"dead": corpses(&dead, f.size()), "events": ev_types(&b.events), "kind": kind,
                "returns": returns})
        });
        r.run(base + 3, move || {
            let mut b = brd(1, 4, 2);
            let mut f = mk(&mut b, k, 100.0, 150.0, 700);
            alien(&mut b);
            for _ in 0..10 {
                tick(&mut b, &mut f, k);
            }
            json!(f.hunger)
        });
        r.run(base + 4, move || steering(k, 200));
        r.run(base + 5, move || steering(k, 450));
    }
}
