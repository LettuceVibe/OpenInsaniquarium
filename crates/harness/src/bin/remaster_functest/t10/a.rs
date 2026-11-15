//! t_10a_rng_board: RNG, board creation, hints, level start, guppy creation.

use super::*;
use crate::reg::{Reg, Skip};
use insaniquarium_sim::bonus_round::BonusRound;
use insaniquarium_sim::message;
use insaniquarium_sim::profile::Profile;
use serde_json::{Map, Value, json};

/// Buy `slot` for free (revealed, paid for): the remaster's `spawn_bought_*`,
/// which also works for slots that are not on this level's bar, and on a
/// board that is over (it skips `_buy`'s won/over check).
pub fn buy(b: &mut Board, slot: Slot) {
    b.shop.revealed[slot as usize] = true;
    b.money += b.shop.price[slot as usize];
    let dialog = b.dialog.take();
    b.purchase(slot);
    b.dialog = dialog;
}

/// Let one creature of a list starve: pin its hunger at 1, then update until
/// the list shrinks. Returns the message line afterwards.
fn starve(b: &mut Board, len: fn(&Board) -> usize, set: fn(&mut Board)) -> String {
    b.dialog = None;
    b.paused = false;
    b.message.text.clear();
    let n = len(b);
    set(b);
    for _ in 0..3000 {
        b.update();
        if len(b) < n {
            break;
        }
    }
    b.message.text.clone()
}

/// The remaster's `_die_hint` three times in a row, through real deaths.
fn death_hints(kind: &str, tank: i32, stage: i32) -> Value {
    let mut b = quiet(1, tank, stage);
    let mut out = Vec::new();
    for _ in 0..3 {
        let text = match kind {
            "oscar" => {
                b.add_carnivore();
                starve(
                    &mut b,
                    |b| b.carnivores.len(),
                    |b| b.carnivores.last_mut().unwrap().hunger = 1,
                )
            }
            "penta" => {
                buy(&mut b, Slot::Starcatcher);
                starve(
                    &mut b,
                    |b| b.starcatchers.len(),
                    |b| b.starcatchers.last_mut().unwrap().hunger = 1,
                )
            }
            "grubber" => {
                buy(&mut b, Slot::Guppycruncher);
                starve(
                    &mut b,
                    |b| b.guppycrunchers.len(),
                    |b| b.guppycrunchers.last_mut().unwrap().hunger = 1,
                )
            }
            _ => {
                board_guppy(&mut b, 300, 200, 1, 1);
                starve(&mut b, |b| b.guppies.len(), |_| {})
            }
        };
        out.push(text);
    }
    json!(out)
}

fn hint_state(m: &Message) -> Value {
    json!([m.text, m.timer, m.flash])
}

fn shown(h: &[bool; HINTS]) -> Vec<usize> {
    (0..HINTS).filter(|&i| h[i]).collect()
}

fn level_start(tank: i32, stage: i32) -> Value {
    let b = level(11, tank, stage);
    let mut fish = Vec::new();
    for (kind, list) in [("breeder", &b.breeders), ("fish", &b.guppies)] {
        for f in list {
            // The last entry is the remaster's tank-6 growth field `g` (-1: none).
            fish.push(json!([
                kind,
                f.widget_x,
                f.widget_y,
                f.growth,
                f.stage,
                f.announces,
                -1
            ]));
        }
    }
    let mut pets: Vec<i32> = b
        .pets
        .iter()
        .map(|p| p.id)
        .chain(b.fish_pets.iter().map(|f| pet_id(f.kind)))
        .collect();
    pets.sort();
    json!({"fish": fish, "money": b.money, "alien_type": b.wave_kind, "wave_timer": b.wave_countdown,
        "egg_pieces": b.egg_count, "unlocked": unlocked(&b), "pets": pets, "hint": b.message.text,
        "draws": draws(11, &b.rng), "next_id": b.next_id()})
}

pub fn register(r: &mut Reg) {
    // ---- rng
    for (n, seed) in [
        (5, 0u64),
        (6, 1),
        (7, 4357),
        (8, 12345),
        (9, 4294967295),
        (10, 4294967296 + 5),
    ] {
        r.run(n, move || {
            let mut m = rng(seed);
            json!((0..6).map(|_| m.next_u31()).collect::<Vec<_>>())
        });
    }
    r.run(11, || {
        let (mut a, mut b) = (rng(0), rng(4357));
        json!((0..50).all(|_| a.next_u31() == b.next_u31()))
    });
    r.run(12, || {
        let mut m = rng(2024);
        let (mut acc, mut marks) = (0u64, Vec::new());
        for i in 0..1500 {
            let v = m.next_u31();
            acc = (acc * 31 + u64::from(v)) & 0xFFFF_FFFF;
            if [623, 624, 1247, 1248, 1499].contains(&i) {
                marks.push(v);
            }
        }
        json!({"marks": marks, "acc": acc, "draws": draws(2024, &m)})
    });
    for (n, k) in [(13, 1u32), (14, 2), (15, 3), (16, 10), (17, 100), (18, 520)] {
        r.run(n, move || {
            let mut m = rng(99);
            json!((0..8).map(|_| m.next_range(k)).collect::<Vec<_>>())
        });
    }
    r.run(19, || {
        let mut m = rng(5);
        for _ in 0..10 {
            m.next_u31();
        }
        let (mt, idx) = m.state();
        let (mt, idx) = (*mt, idx);
        let a: Vec<u32> = (0..3).map(|_| m.next_u31()).collect();
        let mut r2 = MtRand::from_state(mt, idx);
        let b: Vec<u32> = (0..3).map(|_| r2.next_u31()).collect();
        assert_eq!(a, b);
        json!({"index": idx, "draws": draws(5, &MtRand::from_state(mt, idx)), "words": mt.len(), "next": a})
    });
    r.run(20, || {
        let mut m = rng(5);
        let first = m.next_u31();
        m.next_u31();
        m.seed(5);
        assert_eq!(draws(5, &m), 0);
        let again = m.next_u31();
        assert_eq!(again, first);
        json!(first)
    });
    r.run(21, || {
        let src = rng(42);
        let (mt, idx) = src.state();
        let mut m = MtRand::from_state(*mt, idx);
        json!([m.next_u31(), m.next_u31()])
    });

    // ---- tankrng, difficulty
    r.skip_range(
        22,
        27,
        Skip::RemasterOnly,
        "TankRng belongs to the remaster's legacy TankCore sim",
    );
    r.skip_range(
        28,
        34,
        Skip::RemasterOnly,
        "difficulty levels are a remaster option (Deluxe has one difficulty)",
    );
    // Hunger drain per tick (difficulty 0 = the only Deluxe setting).
    r.run(35, || {
        let mut t = Tank::new(7);
        let mut out = Vec::new();
        for clock in [9, 10] {
            t.clock = clock; // the step makes it 10 (even), then 11 (odd)
            let mut f = t.guppy(0, 200, 0, 500);
            t.step(&mut f);
            out.push(500 - f.hunger);
        }
        json!({"even_tick": out[0], "odd_tick": out[1]})
    });
    r.skip(
        36,
        Skip::RemasterOnly,
        "difficulty 3 (brutal) is a remaster option",
    );

    // ---- board
    for (n, tank) in [(37, 1), (38, 2), (39, 3), (40, 4), (41, 5)] {
        // Board creation is `Board::Board` (ctor fields) + `SetupShop`; money is set by the level start.
        r.partial(n, move || {
            let ctor = Board::new(rng(1), rng(1));
            let b = level(1, tank, 1);
            // remaster `new_board`: the table plus the guppy unlock (C05).
            let mut shop = insaniquarium_sim::shop::Shop::adventure(tank, 1);
            shop.unlock_at_creation();
            let unl = shop.unlocked_slots();
            // No time-trial clock (`tt_ticks_left`), no wide view
            // (`world_w`, `wallet_x`) and no Godot dictionary size (`keys`)
            // here. `alien_type`/`wave_timer` are the ctor's (the level's
            // table is applied by `start_level`), `hint_t` the new level's.
            let mut p = Profile::default();
            (p.tank, p.level) = (tank, 1);
            json!({"tank": b.tank, "stage": b.level, "money": b.money, "food_cost": ctor.food_price,
                "food_quality": ctor.food_level, "food_capacity": ctor.max_food, "weapon": ctor.laser,
                "egg_pieces": ctor.egg_count, "unlocked": unl, "next_id": ctor.next_id(),
                "earned": ctor.remaster_state.earned, "last_click_ms": ctor.remaster_state.last_click_ms,
                "alien_type": ctor.wave_kind, "wave_timer": ctor.wave_countdown, "hint_t": b.message.timer,
                "mode": if b.virtual_mode { "virtual" } else { "adventure" }, "bonus": p.is_bonus_round()})
        });
    }
    r.skip(42, Skip::RemasterOnly, "tank 6");
    r.partial(43, || {
        let b = BonusRound::new(2, rng(1));
        let mut p = Profile::default();
        (p.tank, p.level) = (2, 6);
        // Our bonus round has no money: `money` is left out.
        json!({"bonus_shells": b.shells, "bonus_ticks": b.tick, "bonus": p.is_bonus_round()})
    });
    r.skip_range(44, 47, Skip::NotInPort, "game modes: Time Trial and Challenge timers are not in the port (Virtual Tank is a separate board)");
    r.skip_range(
        48,
        58,
        Skip::RemasterOnly,
        "widescreen boards and rescaling",
    );
    for (n, tank) in [(59, 1), (60, 2), (61, 3), (62, 4), (63, 5)] {
        r.partial(n, move || {
            let mut b = empty(5, tank, 1);
            b.add_pet(1);
            let p = b.pets.last().unwrap();
            json!({"home_640": [p.x, p.y]})
        });
    }
    r.skip(64, Skip::RemasterOnly, "tank 6");
    r.skip_range(
        65,
        71,
        Skip::AppLevel,
        "Breeder sprite sheet/row selection is drawing code",
    );

    // ---- hints
    r.partial(72, || {
        let mut o = Map::new();
        for (t, s) in [(1, 1), (1, 2), (2, 1), (2, 2)] {
            o.insert(format!("{t}-{s}"), json!(level(1, t, s).tutorial));
        }
        Value::Object(o)
    });
    r.run(73, || {
        let (mut m, mut h) = (
            Message {
                timer: 0,
                ..Message::default()
            },
            [false; HINTS],
        );
        message::show(&mut m, &mut h, "first", false, 5);
        let a = hint_state(&m);
        m.timer = 0;
        message::show(&mut m, &mut h, "second", true, 5);
        assert_eq!((m.text.as_str(), m.timer), ("first", 0));
        message::show(&mut m, &mut h, "other", true, 6);
        json!([a, hint_state(&m), shown(&h)])
    });
    r.run(74, || {
        let (mut m, mut h) = (
            Message {
                timer: 0,
                ..Message::default()
            },
            [false; HINTS],
        );
        message::show(&mut m, &mut h, "x", false, 3);
        let shown: Map<String, Value> = shown(&h)
            .into_iter()
            .map(|i| (i.to_string(), json!(true)))
            .collect();
        json!({"hint_text": m.text, "hint_t": m.timer, "hint_blink": m.flash, "hints_shown": shown})
    });
    r.run(75, || {
        let (mut m, mut h) = (Message::default(), [false; HINTS]);
        message::show(&mut m, &mut h, "plain", false, -1);
        let a = hint_state(&m);
        message::show(&mut m, &mut h, "blink", true, -1);
        let c = hint_state(&m);
        message::show(&mut m, &mut h, "plain", false, -1);
        assert!(shown(&h).is_empty());
        json!([a, c])
    });
    r.skip(76, Skip::NoEquivalent, "remaster hint-chain helper; our chains are per call site (message::show_chain), covered by T0393-T0395, T0441, T0282");
    r.run(77, || death_hints("oscar", 1, 3));
    r.run(78, || death_hints("oscar", 1, 4));
    r.run(79, || death_hints("grubber", 3, 1));
    r.run(80, || death_hints("grubber", 3, 2));
    r.run(81, || death_hints("penta", 2, 2));
    r.run(82, || death_hints("penta", 2, 3));
    r.skip_range(83, 84, Skip::NotInPort, "Time Trial / Challenge modes");
    r.run(85, || death_hints("fish", 1, 3));

    // ---- level start
    let mut n = 86;
    for tank in 1..=6 {
        for stage in 1..=5 {
            if tank == 5 && stage > 1 {
                continue;
            }
            if tank == 6 {
                r.skip(n, Skip::RemasterOnly, "tank 6");
            } else {
                // No object ids (`next_id`) or tank-6 state in our board.
                r.partial(n, move || level_start(tank, stage));
            }
            n += 1;
        }
    }
    assert_eq!(n, 112);
    r.skip_range(112, 115, Skip::NoEquivalent, "our bonus round is its own BonusRound screen (no money, fish or alien); its start is T0043, its play T0516-T0523");
    for (i, seed) in (1..=8).enumerate() {
        r.run(116 + i as u32, move || {
            json!(
                [[2, 5], [3, 2], [3, 5]]
                    .iter()
                    .map(|&[t, s]| level(seed, t, s).wave_kind)
                    .collect::<Vec<_>>()
            )
        });
    }
    r.skip_range(124, 125, Skip::NotInPort, "Time Trial / Challenge modes");
    r.skip(
        126,
        Skip::NoEquivalent,
        "the Virtual Tank is its own board (virtual_board.rs), not a tank-2 level",
    );
    r.partial(127, || {
        let b = level_pets(11, 2, 3, &[0, 1, 3, 10]);
        // Ids are creation order: the pets first, then the fish.
        let mut id = 0;
        let mut pets = Vec::new();
        for p in &b.pets {
            id += 1;
            pets.push(json!(["pet", p.id, p.widget_x, p.widget_y, id]));
        }
        for f in &b.fish_pets {
            id += 1;
            pets.push(json!(["fpet", pet_id(f.kind), f.widget_x, f.widget_y, id]));
        }
        let fish: Vec<Value> = b
            .guppies
            .iter()
            .map(|f| {
                id += 1;
                json!([f.widget_x, f.widget_y, id])
            })
            .collect();
        let seymour = b
            .fish_pets
            .iter()
            .filter(|f| f.kind == FishKind::Seymour)
            .count();
        json!({"pets": pets, "fish": fish, "seymour": seymour})
    });
    r.run(128, || {
        let fa: Vec<bool> = level(4, 1, 1).guppies.iter().map(|f| f.announces).collect();
        let fb: Vec<bool> = level(4, 1, 2).guppies.iter().map(|f| f.announces).collect();
        json!([fa, fb])
    });

    // ---- guppy creation
    for (i, seed) in (1..=5u64).enumerate() {
        r.run(129 + i as u32, move || {
            // The remaster's `new_fish` on a new board (`Board::new_fish`).
            let mut b = empty(seed, 1, 2);
            let f = b.new_fish(123, 234);
            assert_eq!(draws(seed, &b.rng), 6);
            assert_eq!(b.next_id(), 2);
            json!({"x": f.x, "y": f.y, "ix": f.widget_x, "iy": f.widget_y, "w": f.size(), "h": f.size(),
                "vx": f.vx, "vy": f.vy, "face": f.facing, "dir": f.patrol_dir, "div": f.divisor,
                "reserve": f.hunger, "thresh": f.growth_needed, "state": f.mode, "drop_thr": f.coin_interval,
                "ymin": f.ceil_y, "ymax": f.floor_y, "xmin": f.min_x, "xmax": f.max_x, "t1": f.mode_timer,
                "stage": f.stage, "progress": f.growth, "id": f.seq, "flag228": f.announces})
        });
    }
    r.skip(
        134,
        Skip::NoEquivalent,
        "object ids: our lists have none (insertion order only)",
    );
    r.skip(135, Skip::NoEquivalent, "float→int truncation helper; Rust `as i32` truncates, used by every widget position (T0143-T0153)");
}
