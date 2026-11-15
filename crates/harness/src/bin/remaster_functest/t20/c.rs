//! t_20c_bilaterus_boss: the Bilaterus (T0683–T0733) and the final boss's
//! counters, summons and death (T0734–T0756).
//!
//! The Bilaterus runs through its public `Bilaterus::update` / `hit` with
//! the board glue of `Board::update_bilateruses` ([`bil_tick`]). Cyrax's
//! counters are private to the tank-5 board tick, so those tests run
//! `Board::update` on a tank-5 board with Cyrax in and one pet (his counters
//! only run while a pet is left).

use super::{brd, unlocked};
use crate::reg::{Reg, Skip, ev_tuples, ev_types};
use insaniquarium_sim::Board;
use insaniquarium_sim::alien::Alien;
use insaniquarium_sim::bilaterus::{BilEvent, BilOut, Bilaterus, Part, Prey};
use insaniquarium_sim::board::Dialog;
use insaniquarium_sim::coin::{Coin, kind};
use insaniquarium_sim::fish::{Fish, FishKind};
use serde_json::{Value, json};
use sexy_core::rand::MtRand;

/// Alien kinds of Cyrax and his minis (`board/final_battle.rs` `BOSS`,
/// `MINI`; that module is private).
const BOSS: i32 = 21;
const MINI: i32 = 20;

fn still(p: &mut Part, x: f64, y: f64) {
    (p.x, p.y, p.widget_x, p.widget_y) = (x, y, x as i32, y as i32);
    (p.vx, p.vy, p.face, p.sx, p.sy, p.dir) = (0.0, 0.0, 1.0, 0.0, 0.0, 9);
}

fn place(p: &mut Part, x: f64, y: f64) {
    (p.x, p.y, p.widget_x, p.widget_y) = (x, y, x as i32, y as i32);
}

/// The remaster's `_bil(b, x, y)`: a Bilaterus past its spawn delay, every
/// part at (x, y) at rest, facing right, wander direction 9. The bones are
/// tagged 0..5 in `t70` (a field bones never use) so reversals show.
fn bil(b: &mut Board, x: i32, y: i32) -> Bilaterus {
    let mut bc = Bilaterus::new(x, y, &mut b.rng, &mut BilOut::default());
    bc.delay = 0;
    let (fx, fy) = (f64::from(x), f64::from(y));
    for h in [&mut bc.head_a, &mut bc.head_b].into_iter().flatten() {
        still(h, fx, fy);
    }
    for (i, bn) in bc.bones.iter_mut().enumerate() {
        still(bn, fx, fy);
        bn.t70 = i as i32;
    }
    bc
}

fn bone_tags(bc: &Bilaterus) -> Value {
    json!(bc.bones.iter().map(|b| b.t70).collect::<Vec<_>>())
}

fn lead(bc: &mut Bilaterus) -> &mut Part {
    bc.head_a.as_mut().unwrap()
}

/// The board's fish as Bilaterus prey, in `Board::update_bilateruses`
/// order (remaster rules: one list in insertion order), with each prey's
/// (list, index): 0 guppies, 1 carnivores, 2 Ultravores, 3 Breeders.
fn fish_prey(b: &mut Board) -> (Vec<Prey>, Vec<(usize, usize)>) {
    b.stamp_new();
    let shelter = b.shelter.is_some();
    let lists = [&b.guppies, &b.carnivores, &b.ultravores, &b.breeders];
    let mut refs: Vec<(usize, usize)> = (0..4)
        .flat_map(|l| (0..lists[l].len()).map(move |j| (l, j)))
        .collect();
    refs.sort_by_key(|&(l, j)| lists[l][j].seq);
    let prey = refs
        .iter()
        .map(|&(l, j)| &lists[l][j])
        .map(|f| Prey {
            widget_x: f.widget_x,
            widget_y: f.widget_y,
            size: f.size(),
            ultravore: f.is_ultravore(),
            sheltered: shelter && f.kind == FishKind::Guppy && f.stage < 2,
            gone: f.dead,
        })
        .collect();
    (prey, refs)
}

/// One `Bilaterus::update` on `b`'s fish, then the board's handling: eaten
/// fish removed, a dead Bilaterus's $200 diamond (vy −1) dropped. The
/// board's eat sound / gore draws are left out (the remaster's
/// `update_bilaterus` makes none of its own either).
fn bil_tick(b: &mut Board, bc: &mut Bilaterus) -> BilOut {
    let (mut prey, refs) = fish_prey(b);
    let mut out = BilOut::default();
    bc.update(&mut prey, &mut b.rng, &mut out);
    // The board's event records (as `Board::update_bilateruses`).
    let lists = [&b.guppies, &b.carnivores, &b.ultravores, &b.breeders];
    let evs: Vec<_> = out
        .events
        .iter()
        .filter_map(|e| {
            let at = match *e {
                BilEvent::Ate(i) => Some((lists[refs[i].0][refs[i].1].x, lists[refs[i].0][refs[i].1].y)),
                _ => None,
            };
            e.record(at)
        })
        .collect();
    if b.rules.remaster {
        b.events.extend(evs);
    }
    let mut victims: Vec<(usize, usize)> = out.ate.iter().map(|&i| refs[i]).collect();
    victims.sort_unstable_by(|a, b| b.cmp(a));
    for (l, j) in victims {
        match l {
            0 => b.guppies.remove(j),
            1 => b.carnivores.remove(j),
            2 => b.ultravores.remove(j),
            _ => b.breeders.remove(j),
        };
    }
    if let Some((x, y)) = out.died {
        let mut c = Coin::new(x, y, kind::DIAMOND);
        c.vy = -1.0;
        b.coins.push(c);
    }
    out
}

fn guppy(b: &mut Board, x: i32, y: i32, stage: i32) {
    b.add_guppy_at(x, y);
    b.guppies.last_mut().unwrap().stage = stage;
}

fn kinds(b: &Board) -> Value {
    let name = |f: &Fish| if f.is_ultravore() { "ultra" } else { "fish" };
    json!(
        b.guppies
            .iter()
            .chain(&b.ultravores)
            .map(name)
            .collect::<Vec<_>>()
    )
}

fn head_obs(p: &Part) -> Value {
    json!({"vx": p.vx, "vy": p.vy, "face": p.face, "dir": p.dir, "hp": p.hp})
}

/// A prey record at a widget position (80 wide, open water).
fn prey_at(x: i32, y: i32, sheltered: bool) -> Prey {
    Prey {
        widget_x: x,
        widget_y: y,
        size: 80,
        ultravore: false,
        sheltered,
        gone: false,
    }
}

/// Which of `cands` the lead head goes for: the one whose lone 30-tick
/// chase gives the same head path as the chase among all of them (our
/// target choice is internal). `sheltered[i]` marks candidate i sheltered.
fn bil_target(cands: &[(i32, i32)], sheltered: &[bool]) -> Value {
    let path = |which: &[usize]| {
        let mut b = brd(1, 4, 2);
        let mut bc = bil(&mut b, 300, 200);
        let mut prey: Vec<Prey> = which
            .iter()
            .map(|&i| prey_at(cands[i].0, cands[i].1, sheltered[i]))
            .collect();
        let mut xs = Vec::new();
        for _ in 0..30 {
            bc.update(&mut prey, &mut b.rng, &mut BilOut::default());
            let h = bc.head_a.as_ref().unwrap();
            xs.push((h.x, h.y));
        }
        xs
    };
    let all: Vec<usize> = (0..cands.len()).collect();
    let mixed = path(&all);
    match (0..cands.len()).find(|&i| !sheltered[i] && path(&[i]) == mixed) {
        Some(i) => json!([cands[i].0, cands[i].1]),
        None => Value::Null,
    }
}

/// A tank-5 board with Cyrax (past his warp-in) at (250, 120) and Stinky,
/// so his counters run (`_boss_board`).
fn boss_board(seed: u32) -> Board {
    let mut b = boss_only(seed);
    b.add_pet_at(0, Some((100, 300)), false);
    b
}

/// The remaster's `_boss_board` itself: Cyrax at (250, 120), no pets (for
/// the tests that run his counters alone).
fn boss_only(seed: u32) -> Board {
    let mut b = brd(seed, 5, 1);
    let mut boss = Alien::new(250, 120, BOSS, &mut b.rng);
    boss.warp = 0;
    b.boss = Some(boss);
    b
}

/// `[type, ix, iy]` per alien (the remaster's `_alien_list`).
fn alien_list(b: &Board) -> Vec<[i32; 3]> {
    b.aliens.iter().map(|a| [a.kind, a.widget_x, a.widget_y]).collect()
}

/// The Bilaterus on a tank-5 board for the board-level pet tests: one
/// board update; the lead head's vx then says which way it went.
fn tank5_bil(with_boss: bool, pet_at: (i32, i32), contact: bool) -> Board {
    let mut b = brd(1, 5, 1);
    let mut bc = bil(&mut b, 300, 200);
    if contact {
        lead(&mut bc).contact_cd = 0;
    }
    b.bilaterus.push(bc);
    b.add_pet_at(2, Some(pet_at), false);
    if with_boss {
        let mut boss = Alien::new(0, 100, BOSS, &mut b.rng);
        boss.warp = 0;
        b.boss = Some(boss);
    }
    b.has_aliens = b.aliens_in();
    b
}

pub fn register(r: &mut Reg) {
    r.skip(
        683,
        Skip::NoEquivalent,
        "_bil_part is internal; a spawned Bilaterus's parts are T0684–T0687",
    );
    // Swapped at spawn: the spawn's swap aims the new lead at ±1.5.
    for (n, seed) in [(684, 1), (685, 2), (686, 3), (687, 4)] {
        r.partial(n, move || {
            let mut b = brd(seed, 4, 2);
            let k = b.spawn_bilaterus_only(300, 200);
            let bc = &b.bilaterus[k];
            let (a, h) = (bc.head_a.as_ref().unwrap(), bc.head_b.as_ref().unwrap());
            json!({"swapped_at_spawn": a.vx.abs() == 1.5, "head_a": head_obs(a), "head_b": head_obs(h),
                "kind": "bil", "next_id": b.next_id()})
        });
    }
    r.skip(
        688,
        Skip::RemasterOnly,
        "difficulty settings (Bilaterus hp by difficulty)",
    );
    r.run(689, || {
        let mut b = brd(1, 4, 2);
        let bc = Bilaterus::new(300, 200, &mut b.rng, &mut BilOut::default());
        json!([bc.head_a.unwrap().hp, bc.head_b.unwrap().hp])
    });
    r.skip_range(
        690,
        692,
        Skip::RemasterOnly,
        "difficulty settings (Bilaterus hp by difficulty)",
    );
    r.run(693, || {
        let mut b = brd(1, 4, 2);
        let mut bc = Bilaterus::new(300, 200, &mut b.rng, &mut BilOut::default());
        guppy(&mut b, 100, 300, 0);
        for _ in 0..16 {
            bil_tick(&mut b, &mut bc);
        }
        let h = lead(&mut bc);
        json!({"x": h.x, "y": h.y, "vx": h.vx, "vy": h.vy})
    });
    // Heads tagged by hp (A 100, B 99: nothing hits them here).
    r.run(694, || {
        let mut b = brd(1, 4, 2);
        let mut bc = bil(&mut b, 300, 200);
        bc.head_b.as_mut().unwrap().hp = 99.0;
        let mut rattles = 0;
        for _ in 0..2000 {
            rattles += bil_tick(&mut b, &mut bc).rattles;
        }
        let a = if lead(&mut bc).hp == 100.0 { "A" } else { "B" };
        json!({"rattles": rattles, "lead": a, "bones": bone_tags(&bc)})
    });
    r.skip(
        695,
        Skip::NoEquivalent,
        "_bil_swap is internal; the swap's effects are T0694, T0729",
    );
    r.skip(
        696,
        Skip::NoEquivalent,
        "_bil_head_aim is internal; covered by the swaps in T0694, T0729",
    );
    r.run(697, || {
        let cands = [(100, 100), (350, 220)];
        // The far fish is grown (never sheltered), the near one small.
        json!({"open": bil_target(&cands, &[false, false]),
            "sheltered": bil_target(&cands, &[false, true])})
    });
    // Through the tank-5 board: the lead head steps toward its target.
    r.run(698, || {
        let went = |boss: bool| {
            let mut b = tank5_bil(boss, (320, 210), false);
            guppy(&mut b, 100, 100, 2);
            b.update();
            if b.bilaterus[0].head_a.as_ref().unwrap().vx < 0.0 {
                "fish"
            } else {
                "fpet"
            }
        };
        json!({"no_boss": went(false), "boss": went(true)})
    });
    // The lead head bites only while hunting with its bite delay run out.
    r.run(699, || {
        let mut b = brd(1, 4, 2);
        let mut bc = bil(&mut b, 300, 200);
        lead(&mut bc).contact_cd = 0;
        guppy(&mut b, 350, 200, 0);
        bil_tick(&mut b, &mut bc);
        let u = Fish::new_ultravore(310, 160, &mut b.rng);
        b.ultravores.push(u);
        // Stamped before the guppy: the remaster appends it first.
        b.stamp_new();
        guppy(&mut b, 320, 215, 0);
        bil_tick(&mut b, &mut bc);
        let after1 = kinds(&b);
        bil_tick(&mut b, &mut bc);
        json!({"after_first_bite": after1, "left": b.guppies.len() + b.ultravores.len()})
    });
    r.skip(
        700,
        Skip::RemasterOnly,
        "the immortal-fish cheat (qa_immortal_fish)",
    );
    // The lead head's bite alone (`Board::bilaterus_contact_only`).
    r.run(701, || {
        let mut b = tank5_bil(false, (310, 190), true);
        b.bilaterus_contact_only(0);
        let mut boss = Alien::new(0, 100, BOSS, &mut b.rng);
        boss.warp = 0;
        b.boss = Some(boss);
        b.bilaterus_contact_only(0);
        json!({"pets_lost": b.pets_lost, "events": ev_types(&b.events)})
    });
    r.skip(
        702,
        Skip::RemasterOnly,
        "f32 / 24-bit float emulation is a remaster helper",
    );
    r.skip(
        703,
        Skip::NoEquivalent,
        "_bil_integrate is internal (every update also steers first); movement is T0704–T0709",
    );
    r.run(704, || {
        let mut b = brd(1, 4, 2);
        let mut bc = bil(&mut b, 100, 120);
        guppy(&mut b, 500, 350, 0);
        bil_tick(&mut b, &mut bc);
        let v1 = [lead(&mut bc).vx, lead(&mut bc).vy];
        for _ in 0..40 {
            bil_tick(&mut b, &mut bc);
        }
        let h = lead(&mut bc);
        json!({"v1": v1, "v41": [h.vx, h.vy], "x": h.x, "y": h.y, "face": h.face,
            "contact_cd": h.contact_cd})
    });
    for (n, dir) in (705..=709).zip(0..) {
        r.run(n, move || {
            let mut b = brd(1, 4, 2);
            let mut bc = bil(&mut b, 300, 200);
            lead(&mut bc).dir = dir;
            for _ in 0..20 {
                bil_tick(&mut b, &mut bc);
            }
            let h = lead(&mut bc);
            json!({"tvx": h.tvx, "tvy": h.tvy, "vx": h.vx, "vy": h.vy, "x": h.x, "y": h.y,
                "t70": h.t70})
        });
    }
    r.run(710, || {
        let mut out = Vec::new();
        for (name, x, y) in [
            ("left", -20.0, 200.0),
            ("right", 700.0, 200.0),
            ("top", 300.0, 0.0),
            ("bottom", 300.0, 500.0),
        ] {
            let mut b = brd(1, 4, 2);
            let mut bc = bil(&mut b, 300, 200);
            place(lead(&mut bc), x, y);
            bil_tick(&mut b, &mut bc);
            let h = lead(&mut bc);
            out.push((name, json!([h.x, h.y, h.tvx, h.vx, h.vy])));
        }
        super::obj(out)
    });
    r.skip(
        711,
        Skip::NoEquivalent,
        "the trailing head's step is internal (bones move first in an update); covered by T0733",
    );
    r.skip(
        712,
        Skip::NoEquivalent,
        "_bil_bone is internal (the head moves first in an update); covered by T0733",
    );
    r.run(713, || {
        let mut b = brd(1, 4, 2);
        let mut bc = bil(&mut b, 300, 200);
        bc.head_a = None;
        bc.bones[0].vx = 1.0;
        bil_tick(&mut b, &mut bc);
        let laser = b.laser;
        let hit = bc.hit(340, 240, laser, &mut BilOut::default());
        json!({"bone_x": bc.bones[0].x, "hit": hit, "swap_t": bc.swap_t})
    });
    r.partial(714, || {
        let mut b = brd(1, 4, 2);
        let mut bc = bil(&mut b, 300, 200);
        guppy(&mut b, 300, 200, 2);
        bc.bones[3].contact_cd = 2;
        bil_tick(&mut b, &mut bc);
        bil_tick(&mut b, &mut bc);
        json!({"contact_cd": bc.bones[3].contact_cd, "events": ev_types(&b.events)})
    });
    r.partial(715, || {
        let mut b = brd(3, 4, 2);
        let mut made = BilOut::default();
        let mut bc = Bilaterus::new(300, 200, &mut b.rng, &mut made);
        b.events.extend(made.events.iter().filter_map(|e| e.record(None)));
        guppy(&mut b, 300, 200, 2);
        let mut eaten = -1;
        for i in 0..400 {
            bil_tick(&mut b, &mut bc);
            if b.guppies.is_empty() {
                eaten = i + 1;
                break;
            }
        }
        let head = bc.head().map(|(x, y)| json!([x, y]));
        json!({"eaten_tick": eaten, "head": head, "events": ev_types(&b.events)})
    });
    let zones = [(10, 10), (40, 10), (70, 10), (10, 40), (40, 40), (70, 40)]
        .into_iter()
        .chain([(10, 70), (40, 70), (70, 70)]);
    for (n, (zx, zy)) in (716..=724).zip(zones) {
        r.run(n, move || {
            let mut b = brd(1, 4, 2);
            let mut bc = bil(&mut b, 300, 200);
            bc.hit(300 + zx, 200 + zy, b.laser, &mut BilOut::default());
            let h = lead(&mut bc);
            json!({"vx": h.vx, "vy": h.vy, "hp": h.hp})
        });
    }
    r.run(725, || {
        let mut b = brd(1, 4, 2);
        let mut bc = bil(&mut b, 300, 200);
        place(bc.head_b.as_mut().unwrap(), 100.0, 100.0);
        let pts = [(300, 240), (380, 240), (340, 200), (340, 280)]
            .into_iter()
            .chain([(290, 240), (140, 140), (301, 201), (379, 279)]);
        let mut res = Vec::new();
        for (x, y) in pts {
            res.push(bc.hit(x, y, b.laser, &mut BilOut::default()));
            lead(&mut bc).hit_cd = 0;
        }
        json!(res)
    });
    r.run(726, || {
        let mut b = brd(1, 4, 2);
        let mut bc = bil(&mut b, 300, 200);
        let laser = b.laser;
        let mut hits = vec![
            bc.hit(340, 240, laser, &mut BilOut::default()),
            bc.hit(340, 240, laser, &mut BilOut::default()),
        ];
        let mut ticks = 0;
        while lead(&mut bc).hit_cd > 0 && ticks < 50 {
            bil_tick(&mut b, &mut bc);
            ticks += 1;
        }
        let (x, y) = bc.head().unwrap();
        hits.push(bc.hit(x + 40, y + 40, laser, &mut BilOut::default()));
        json!({"hits": hits, "cooldown_ticks": ticks, "hp": lead(&mut bc).hp})
    });
    r.run(727, || {
        let mut out = Vec::new();
        for w in [2, 3, 5, 8, 10, 12] {
            let mut b = brd(1, 4, 2);
            b.laser = w;
            let mut bc = bil(&mut b, 300, 200);
            bc.hit(340, 240, w, &mut BilOut::default());
            out.push((w, json!(100.0 - lead(&mut bc).hp)));
        }
        super::obj(out)
    });
    r.partial(728, || {
        let mut b = brd(1, 4, 2);
        let bc = bil(&mut b, 300, 200);
        b.bilaterus.push(bc);
        b.has_aliens = b.aliens_in();
        b.click(340, 240);
        json!({"hp": b.bilaterus[0].head_a.as_ref().map(|h| h.hp), "events": ev_types(&b.events)})
    });
    // Heads tagged as in T0694 would hide `lead_hp`; the bones keep their
    // tags.
    r.partial(729, || {
        let mut b = brd(1, 4, 2);
        let mut bc = bil(&mut b, 300, 200);
        lead(&mut bc).hp = 6.0;
        // The board's `bilaterus_hit` (its event records).
        b.bilaterus.push(bc);
        b.bilaterus_hit(0, 340, 240);
        let evs = ev_types(&b.events);
        let mut bc = b.bilaterus.remove(0);
        let (bones, lead_hp, div) = (bone_tags(&bc), lead(&mut bc).hp, lead(&mut bc).divisor);
        json!({"bones": bones, "lead_hp": lead_hp, "div": div, "events": evs})
    });
    r.partial(730, || {
        let mut b = brd(1, 4, 2);
        let mut bc = bil(&mut b, 300, 200);
        lead(&mut bc).hp = 1.0;
        bc.head_b.as_mut().unwrap().hp = 1.0;
        // The board's `bilaterus_hit` (its diamond and event records).
        b.bilaterus.push(bc);
        b.bilaterus_hit(0, 340, 240);
        let h = lead(&mut b.bilaterus[0]);
        let (x, y) = (h.x as i32 + 40, h.y as i32 + 40);
        b.bilaterus_hit(0, x, y);
        let coins: Vec<Value> = b
            .coins
            .iter()
            .map(|c| json!([c.kind, c.widget_x, c.widget_y]))
            .collect();
        let value = b.coins.first().map(|c| c.value());
        json!({"coins": coins, "value": value, "events": ev_types(&b.events)})
    });
    r.skip(
        731,
        Skip::RemasterOnly,
        "Brutal difficulty (the last head's second wind)",
    );
    r.partial(732, || {
        let mut b = brd(1, 4, 2);
        let mut bc = bil(&mut b, 300, 200);
        lead(&mut bc).hp = 0.0;
        bil_tick(&mut b, &mut bc);
        if let Some(h) = bc.head_a.as_mut() {
            h.hp = -5.0;
        }
        bil_tick(&mut b, &mut bc);
        json!({"coin_kind": b.coins.first().map(|c| c.kind), "events": ev_types(&b.events)})
    });
    // The remaster's `digest` (its hash of the part positions) has no
    // counterpart; the two heads' positions are compared.
    r.partial(733, || {
        let mut b = brd(11, 4, 2);
        let mut bc = Bilaterus::new(300, 200, &mut b.rng, &mut BilOut::default());
        guppy(&mut b, 60, 120, 0);
        guppy(&mut b, 500, 330, 1);
        guppy(&mut b, 280, 360, 2);
        let mut eat_ticks = Vec::new();
        for i in 0..600 {
            if !bil_tick(&mut b, &mut bc).ate.is_empty() {
                eat_ticks.push(i + 1);
            }
        }
        let pos = |p: &Option<Part>| p.as_ref().map(|p| json!([p.x, p.y]));
        json!({"eat_ticks": eat_ticks, "fish_left": b.guppies.len(), "head": pos(&bc.head_a),
            "tail_head": pos(&bc.head_b)})
    });

    // ---- Final boss
    // His counters alone (`Board::boss_counters_only`, `_boss_counters`).
    r.run(734, || {
        let mut b = boss_only(3);
        let mut ticks = Vec::new();
        for i in 0..160 {
            let n0 = b.aliens.len();
            b.boss_counters_only();
            if b.aliens.len() > n0 {
                ticks.push(i + 1);
            }
        }
        let mini_hp = b.aliens.first().map(|a| a.health);
        json!({"ticks": ticks, "minis": alien_list(&b), "mini_hp": mini_hp,
            "reinforce_counter": b.boss_summon})
    });
    r.skip(
        735,
        Skip::RemasterOnly,
        "Brutal difficulty (mini every 38 ticks)",
    );
    // The remaster runs `_boss_counters` alone (`Board::boss_counters_only`).
    // Its 4th draw's Abyss Jaw (seeds 4, 5) is tank 6's, not ported.
    for (n, seed) in (736..=743).zip(1..) {
        r.run(n, move || {
            let mut b = boss_only(seed);
            let mut at = -1;
            for i in 0..300 {
                b.aliens.clear();
                b.events.clear();
                b.boss_counters_only();
                let summoned = b.aliens.iter().any(|a| a.kind != MINI) || !b.bilaterus.is_empty();
                if at < 0 && summoned {
                    at = i + 1;
                }
            }
            json!({"tick": at, "bilaterus": b.bilaterus.len(), "aliens": alien_list(&b),
                "events": ev_tuples(&b.events)})
        });
    }
    r.run(744, || {
        let mut b = boss_board(3);
        for _ in 0..74 {
            b.update();
        }
        let clear = b.boss_summon;
        for _ in 0..30 {
            b.update();
        }
        json!({"clear": clear, "with_mini": b.boss_summon, "aliens": b.aliens.len()})
    });
    r.skip(
        745,
        Skip::RemasterOnly,
        "Brutal difficulty (minis don't hold back reinforcements)",
    );
    r.skip_range(
        746,
        753,
        Skip::NoEquivalent,
        "_spawn_selector is internal (Board::summon is private, reached only from Cyrax's random draw); covered by T0736–T0743",
    );
    r.partial(754, || {
        let mut b = boss_board(4);
        let m = Alien::new(100, 100, MINI, &mut b.rng);
        b.aliens.push(m);
        let a = Alien::new(200, 100, 3, &mut b.rng);
        b.aliens.push(a);
        let bc = Bilaterus::new(300, 200, &mut b.rng, &mut BilOut::default());
        b.bilaterus.push(bc);
        b.boss.as_mut().unwrap().health = 5.0;
        b.has_aliens = true;
        b.events.clear();
        b.click(300, 180);
        json!({"dead_alien_type": b.dead_aliens.first().map(|d| d.kind), "unlocked": unlocked(&b),
               "events": ev_types(&b.events)})
    });
    r.skip(
        755,
        Skip::RemasterOnly,
        "boss death without a boss body is the remaster's cheat path",
    );
    // Our final tank has pets 0–17 (no tank-6 pets); the music has no
    // state function here.
    r.partial(756, || {
        let mut b = Board::start_level_with(crate::reg::RULES, MtRand::new(21), MtRand::new(21), 5, 1, &[]);
        b.rules = crate::reg::RULES;
        let (mut boss_tick, mut mini_tick) = (-1, -1);
        for i in 0..800 {
            b.update();
            if boss_tick < 0 && b.boss.is_some() {
                boss_tick = i + 1;
            }
            if mini_tick < 0 && !b.aliens.is_empty() {
                mini_tick = i + 1;
            }
        }
        json!({"boss_tick": boss_tick, "first_mini_tick": mini_tick, "aliens": b.aliens.len(),
            "bilaterus": b.bilaterus.len(), "pets": b.pets.len() + b.fish_pets.len(),
            "pets_lost": b.pets_lost, "over": matches!(b.dialog, Some(Dialog::GameOver))})
    });
}
