//! t_50a_tank6: tank 6 (remaster-only) levels, Bubblefin / Coralback /
//! BellConch rules and the wave tables (T1667-T1795), against
//! `insaniquarium_sim::tank6` and the board's tank-6 code.
//!
//! The remaster helper `h_50_t6.gd` → here: `board` (an empty tank-6 board
//! with its state), `started` (the real level start), `fish` (a creature
//! from `Tank6.make`, standing still, added to the tank; its index), `nut`.
//! Remaster creature fields → ours: reserve → `hunger`, progress →
//! `growth`, t1 → `mode_timer`, swim → `anim_frame`, eat → `eat_timer`,
//! rt → `pulse_timer`, drop_cnt/drop_thr → `coin_timer`/`coin_interval`,
//! imp_v → `vy_damp_timer`, ix/iy → `widget_x/y`, face → `facing`, div →
//! `divisor`, ymin/ymax → `ceil_y`/`floor_y`, id → `seq`; the rest is
//! [`T6Fish`].
//!
//! The geometry (mouths, pearl slots, clips) and the hint lines come from
//! the remaster's project at run time (`t6_data.rs`); without it the sim's
//! fallback table is used and the geometry-dependent tests fail.

use super::t6_data;
use crate::reg::{Reg, Skip, ev_types, events_json};
use insaniquarium_sim::Fish;
use insaniquarium_sim::board::{Board, Dialog};
use insaniquarium_sim::coin::Coin;
use insaniquarium_sim::shop::{Shop, Slot};
use insaniquarium_sim::tank6::{
    self as t6, Act, Clip, Kind, Nut, Pearl, PearlRef, T6Board, T6Fish, cfg,
};
use serde_json::{Map, Value, json};
use sexy_core::rand::MtRand;

/// The remaster's project folder (`INSANIQUARIUM_REMASTER_PROJECT`, else
/// `Remastered/project` next to the functest).
pub fn project_dir() -> Option<std::path::PathBuf> {
    std::env::var_os("INSANIQUARIUM_REMASTER_PROJECT")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            let f = crate::reg::functest_root();
            Some(f.parent()?.parent()?.join("project"))
        })
}

/// `H.board`: `new_board(seed, 6, stage)` with the tank-6 state.
fn board(stage: i32, seed: u32) -> Board {
    let mut b = Board::new(MtRand::new(seed), MtRand::new(seed ^ 0x5eed));
    b.rules = crate::reg::RULES;
    b.tank = 6;
    b.level = stage;
    b.money = 200;
    b.shop = Shop::adventure(6, stage);
    b.shop.unlock_at_creation();
    b.t6 = Some(Default::default());
    // `new_board`'s hint_t is 0 (our ctor's 185 is Deluxe's level-name
    // line, which the level start replaces).
    b.message.timer = 0;
    b
}

/// `H.started`: the real level start.
fn started(stage: i32) -> Board {
    let seed = 7;
    let mut b = Board::start_level_with(
        crate::reg::RULES,
        MtRand::new(seed),
        MtRand::new(seed ^ 0x5eed),
        6,
        stage,
        &[],
    );
    b.rules = crate::reg::RULES;
    b
}

fn kind_of(s: &str) -> Option<Kind> {
    Kind::ALL.into_iter().find(|k| k.name() == s)
}

/// `H.fish`: a still creature added to the tank; its index.
fn fish(b: &mut Board, kind: Kind, x: i32, y: i32, face: f64) -> usize {
    let mut f = b.t6_make(kind, x, y, false);
    f.facing = face;
    f.vx = 0.0;
    f.vy = 0.0;
    b.guppies.push(f);
    b.guppies.len() - 1
}

fn bub(b: &mut Board, x: i32, y: i32, g: i32, face: f64) -> usize {
    let i = fish(b, Kind::Bubblefin, x, y, face);
    t6m(&mut b.guppies[i]).g = g;
    i
}

/// `H.nut`: a bubble with the next id.
fn nut(b: &mut Board, x: f64, y: f64) -> u64 {
    b.next_seq += 1;
    let id = b.next_seq;
    b.t6_state().nuts.push(Nut {
        id,
        x,
        y,
        age: 0,
        claim: 0,
    });
    id
}

fn t6r(f: &Fish) -> &T6Fish {
    f.t6.as_deref().expect("tank-6 creature")
}

fn t6m(f: &mut Fish) -> &mut T6Fish {
    f.t6.as_deref_mut().expect("tank-6 creature")
}

fn mouth(f: &Fish) -> (f64, f64) {
    t6::mouth(t6r(f), f.x, f.y, f.facing)
}

fn pearl_point(f: &Fish, slot: usize) -> (f64, f64) {
    t6::pearl_point(t6r(f), f.x, f.y, f.facing, slot)
}

fn pt(p: (f64, f64)) -> Value {
    json!([p.0, p.1])
}

/// `H.mouth_to`: move a creature so that its mouth sits on `at`.
fn mouth_to(f: &mut Fish, at: (f64, f64)) {
    let m = mouth(f);
    f.x += at.0 - m.0;
    f.y += at.1 - m.1;
    f.widget_x = f.x as i32;
    f.widget_y = f.y as i32;
}

fn ripen(f: &mut Fish, slot: usize) {
    let pl = &mut t6m(f).pearls[slot];
    pl.s = 2;
    pl.p = 0;
    pl.need = 800;
}

fn pearl_json(pl: &Pearl) -> Value {
    json!([pl.s, pl.p, pl.need, pl.generation, pl.claim])
}

fn pearls(f: &Fish) -> Value {
    Value::from(t6r(f).pearls.iter().map(pearl_json).collect::<Vec<_>>())
}

fn nut_json(n: &Nut) -> Value {
    json!({"id": n.id, "x": n.x, "y": n.y, "age": n.age, "claim": n.claim})
}

fn state_json(s: &T6Board) -> Value {
    json!({"nuts": s.nuts.iter().map(nut_json).collect::<Vec<_>>(),
        "pops": s.pops.iter().map(|&p| pt(p)).collect::<Vec<_>>(),
        "first_adult": s.first_adult, "conch_hint": s.conch_hint})
}

fn ref_json(r: Option<PearlRef>) -> Value {
    r.map_or(
        Value::Null,
        |r| json!({"cid": r.cid, "slot": r.slot, "gen": r.generation}),
    )
}

/// A parsed JSON table as Godot's `JSON.parse_string` gives it: every
/// number a float, snapped as the remaster's `T.digest` does.
fn godot_numbers(v: &Value) -> Value {
    match v {
        Value::Number(n) => json!(crate::reg::snap(n.as_f64().unwrap_or(0.0))),
        Value::Array(a) => Value::from(a.iter().map(godot_numbers).collect::<Vec<_>>()),
        Value::Object(o) => Value::Object(
            o.iter()
                .map(|(k, x)| (k.clone(), godot_numbers(x)))
                .collect(),
        ),
        x => x.clone(),
    }
}

fn is_over(b: &Board) -> bool {
    matches!(b.dialog, Some(Dialog::GameOver | Dialog::LastFishDied))
}

fn nuts(b: &Board) -> &[Nut] {
    b.t6.as_ref().map_or(&[], |s| &s.nuts)
}

pub fn register(r: &mut Reg) {
    levels(r);
    basics(r);
    hunger(r);
    pearl_tests(r);
    conch(r);
    bubblefin(r);
    anim(r);
    click(r);
    dead_end(r);
    waves(r);
}

fn levels(r: &mut Reg) {
    for stage in 1..=5 {
        r.run(1666 + stage as u32, move || {
            let b = started(stage);
            let fish: Vec<Value> = b
                .guppies
                .iter()
                .map(|f| {
                    json!([t6r(f).kind.name(), t6r(f).g, f.growth, f.widget_x, f.widget_y, f.hunger])
                })
                .collect();
            json!({"fish": fish, "money": b.money, "alien_type": b.wave_kind, "wave_timer": b.wave_countdown,
                "unlocked": crate::t10::unlocked(&b), "t6": b.t6.as_deref().map(state_json),
                "hint": b.message.text, "next_id": b.next_id()})
        });
    }
    for stage in 1..=5 {
        r.run(1671 + stage as u32, move || {
            let mut b = started(stage);
            for _ in 0..300 {
                b.update();
            }
            let fish: Vec<Value> = b
                .guppies
                .iter()
                .map(|f| {
                    let t = t6r(f);
                    json!([t.kind.name(), t.g, f.hunger, f.x, f.y, t.clip.name(), t.fi])
                })
                .collect();
            json!({"tick": b.tick, "fish": fish, "coins": b.coins.len(), "nuts": nuts(&b).len(),
                "over": is_over(&b), "wave_timer": b.wave_countdown})
        });
    }
    r.run(1677, || {
        let mut b = started(1);
        let mut n = 0;
        while !is_over(&b) && n < 3000 {
            b.update();
            n += 1;
        }
        json!({"ticks": n, "fish": b.guppies.len(), "dead": b.dead_fish.len(), "over": is_over(&b)})
    });
    r.skip(
        1678,
        Skip::RemasterOnly,
        "the remaster's qa_immortal_fish cheat (and the Abyss Jaw's states, package t6b)",
    );
    for (n, slot) in [
        (1679, Slot::Bubblefin),
        (1680, Slot::Coralback),
        (1681, Slot::BellConch),
    ] {
        r.run(n, move || {
            let mut b = started(if slot == Slot::BellConch { 2 } else { 1 });
            b.money = 20000;
            for s in [Slot::Bubblefin, Slot::Coralback, Slot::BellConch] {
                b.shop.reveal(s, false);
            }
            b.events.clear();
            let price = b.shop.price[slot as usize];
            let ok = b.purchase(slot) == insaniquarium_sim::board::ClickResult::Bought(slot);
            b.stamp_new();
            let f = b.guppies.last().unwrap();
            json!({"ok": ok, "price": price, "money": b.money, "fish": b.guppies.len(),
                "kind": t6r(f).kind.name(), "x": f.x, "y": f.y, "vy": f.vy, "imp_v": f.vy_damp_timer,
                "g": t6r(f).g, "reserve": f.hunger, "hint": b.message.text, "ev": ev_types(&b.events)})
        });
    }
}

fn basics(r: &mut Reg) {
    r.run(1682, || {
        let dc: Map<String, Value> = Kind::ALL
            .iter()
            .map(|k| (k.name().to_string(), json!(k.dead_class())))
            .collect();
        json!({"cfg": {"bub_reserve": cfg::BUB_RESERVE, "coral_reserve": cfg::CORAL_RESERVE,
                "conch_reserve": cfg::CONCH_RESERVE, "bub_mid": cfg::BUB_MID, "bub_adult": cfg::BUB_ADULT,
                "coin_s": cfg::COIN_S, "nutrient_s": cfg::NUTRIENT_S, "nutrient_life_s": cfg::NUTRIENT_LIFE_S,
                "nutrient_feed": cfg::NUTRIENT_FEED, "reserve_cap_coral": cfg::RESERVE_CAP_CORAL,
                "pearl_lo_s": cfg::PEARL_LO_S, "pearl_hi_s": cfg::PEARL_HI_S, "pearl_value": cfg::PEARL_VALUE,
                "pearl_min_reserve": cfg::PEARL_MIN_RESERVE, "conch_pearl_feed": cfg::CONCH_PEARL_FEED,
                "conch_cap": cfg::CONCH_CAP, "conch_digest_s": cfg::CONCH_DIGEST_S, "conch_need": cfg::CONCH_NEED,
                "cluster_value": cfg::CLUSTER_VALUE, "seek_below": cfg::SEEK_BELOW},
            "kinds": Kind::ALL.iter().map(|k| k.name()).collect::<Vec<_>>(), "dead_class": dc,
            "ceil": t6::NUTRIENT_CEIL, "coral_ymin": t6::CORAL_YMIN, "ripe": t6::PEARL_RIPE,
            "cluster_kind": t6::CLUSTER_KIND})
    });
    r.run(1683, || {
        // The raw table as loaded (its keys and digest), and the creature
        // numbers the sim took from it.
        let Some(raw) = project_dir().and_then(|d| t6_data::geometry_json(&d)) else {
            return json!({});
        };
        let keys = |v: &Value| {
            let mut k: Vec<String> = v.as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
            k.sort();
            k
        };
        let g = t6::geometry();
        json!({"keys": keys(&raw), "creatures": keys(&raw["creatures"]), "pets": keys(&raw["pets"]),
            "draw_w": [g.of(Kind::Bubblefin).draw_w, g.of(Kind::Coralback).draw_w, g.of(Kind::BellConch).draw_w],
            "scales": g.of(Kind::Bubblefin).scales, "digest": crate::t70::digest(&godot_numbers(&raw))})
    });
    r.run(1684, || {
        let mut o = Map::new();
        for s in [
            0.4, 0.55, 0.65, 0.7, 0.8, 1.0, 1.1, 1.3, 1.8, 1.9, 2.0, 2.5, 3.0, 3.8, 4.5, 5.0, 6.0,
            7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 15.0, 20.0, 25.0, 30.0,
        ] {
            o.insert(format!("{s:?}"), json!(t6::ticks(s)));
        }
        Value::Object(o)
    });
    r.run(1685, || {
        let mut o = Map::new();
        for k in [
            "t6bub", "t6coral", "t6conch", "fish", "t6pet", "breeder", "",
        ] {
            let kd = kind_of(k);
            o.insert(
                k.into(),
                json!([kd.is_some(), kd.map_or("", |k| k.sheet())]),
            );
        }
        Value::Object(o)
    });
    r.run(1686, || {
        let mut b = Board::new(MtRand::new(1), MtRand::new(1 ^ 0x5eed));
        b.rules = crate::reg::RULES;
        assert!(b.t6.is_none());
        state_json(b.t6_state())
    });
    for (n, kind) in [
        (1687, Kind::Bubblefin),
        (1688, Kind::Coralback),
        (1689, Kind::BellConch),
    ] {
        r.run(n, move || {
            let mut b = board(1, 11);
            let f = b.t6_make(kind, 200, 180, false);
            let t = t6r(&f);
            let mut o = json!({"w": t6::CELL as i32, "h": t6::CELL as i32, "kind": kind.name(), "x": f.x, "y": f.y, "g": t.g, "stage": f.stage,
                "progress": f.growth, "clip": t.clip.name(), "fi": t.fi, "act": t.act.name(), "reserve": f.hunger,
                "drop_thr": f.coin_interval, "ymin": f.ceil_y, "ymax": f.floor_y, "face": f.facing, "div": f.divisor});
            if kind == Kind::Coralback {
                o["pearls"] = pearls(&f);
            }
            if kind == Kind::BellConch {
                o["conch"] = json!([t.eaten, t.digest, ref_json(t.target), ref_json(t.bite_slot)]);
            }
            o
        });
    }
    r.run(1690, || {
        let mut b = board(1, 11);
        let f = b.t6_make(Kind::Bubblefin, 200, 65, true);
        json!({"y": f.y, "iy": f.widget_y, "vy": f.vy, "imp_v": f.vy_damp_timer, "x": f.x})
    });
    for (n, kind) in [
        (1691, Kind::Bubblefin),
        (1692, Kind::Coralback),
        (1693, Kind::BellConch),
    ] {
        r.run(n, move || {
            let mut b = board(1, 23);
            let i = b.t6_spawn_bought(kind);
            let f = &b.guppies[i];
            json!({"kind": kind.name(), "x": f.x, "y": f.y, "vy": f.vy, "imp_v": f.vy_damp_timer, "reserve": f.hunger})
        });
    }
    r.run(1694, || {
        let mut b = board(1, 7);
        let mut o = Map::new();
        for g in 0..3 {
            let i = bub(&mut b, 100, 100, g, -1.0);
            let t = t6r(&b.guppies[i]);
            o.insert(format!("bub{g}"), json!([t.body_scale(), t.draw_width()]));
        }
        for (name, k) in [("coral", Kind::Coralback), ("conch", Kind::BellConch)] {
            let i = fish(&mut b, k, 100, 100, -1.0);
            let t = t6r(&b.guppies[i]);
            o.insert(name.into(), json!([t.body_scale(), t.draw_width()]));
        }
        Value::Object(o)
    });
    r.run(1695, || {
        let mut b = board(1, 7);
        let i = fish(&mut b, Kind::Coralback, 200, 150, -1.0);
        let f = &mut b.guppies[i];
        let at = |f: &Fish, p: [f64; 2]| t6::cell_point(t6r(f), f.x, f.y, f.facing, p);
        let left = at(f, [80.0, 160.0]);
        f.facing = 1.0;
        let right = at(f, [80.0, 160.0]);
        t6m(f).clip = Clip::Turn;
        let turn = at(f, [80.0, 160.0]);
        json!({"left": pt(left), "right": pt(right), "turn": pt(turn), "center": pt(at(f, [160.0, 160.0]))})
    });
    for (n, kind) in [
        (1696, Kind::Bubblefin),
        (1697, Kind::Coralback),
        (1698, Kind::BellConch),
    ] {
        r.run(n, move || {
            let mut b = board(1, 7);
            let i = fish(&mut b, kind, 200, 150, -1.0);
            let f = &mut b.guppies[i];
            let l = mouth(f);
            f.facing = 1.0;
            let rr = mouth(f);
            t6m(f).fi = 22;
            json!({"left": pt(l), "right": pt(rr), "right_fi22": pt(mouth(f))})
        });
    }
    r.run(1699, || {
        let mut b = board(1, 7);
        let i = fish(&mut b, Kind::Coralback, 200, 150, -1.0);
        let f = &mut b.guppies[i];
        let l: Vec<Value> = (0..3).map(|s| pt(pearl_point(f, s))).collect();
        f.facing = 1.0;
        let rr: Vec<Value> = (0..3).map(|s| pt(pearl_point(f, s))).collect();
        json!({"left": l, "right": rr})
    });
}

fn hunger(r: &mut Reg) {
    for (base, kind) in [(1700, Kind::Coralback), (1705, Kind::BellConch)] {
        r.run(base, move || {
            let mut b = board(1, 7);
            let i = fish(&mut b, kind, 200, 200, -1.0);
            b.guppies[i].hunger = 900;
            let seeking = b.t6_hunger_only(i);
            json!({"reserve": b.guppies[i].hunger, "seeking": seeking})
        });
        r.run(base + 1, move || {
            let mut b = board(1, 7);
            let i = fish(&mut b, kind, 200, 200, -1.0);
            b.guppies[i].hunger = 900;
            let mut a = b.new_alien(400, 100, 3);
            (a.last_vx, a.vx, a.vy, a.warp, a.eat_delay, a.cooldown) = (-1.0, 0.0, 0.0, 0, 0, 0);
            b.aliens.push(a);
            for _ in 0..10 {
                b.t6_hunger_only(i);
            }
            json!(b.guppies[i].hunger)
        });
        r.run(base + 2, move || {
            let mut b = board(1, 7);
            let i = fish(&mut b, kind, 200, 200, -1.0);
            b.guppies[i].hunger = 1;
            let id = b.guppies[i].seq;
            b.events.clear();
            let ret = b.t6_hunger_only(i);
            let dead = !b.guppies.iter().any(|f| f.seq == id);
            json!({"ret": ret, "dead": dead, "cls": b.dead_fish.first().map(|d| d.kind),
                "ev": ev_types(&b.events)})
        });
        r.run(base + 3, move || {
            let mut b = board(1, 7);
            let i = fish(&mut b, kind, 200, 200, -1.0);
            b.guppies[i].hunger = 300;
            let seeking = b.t6_hunger_only(i);
            let shown = b.t6.as_ref().map_or(vec![], |s| s.hints_shown.clone());
            json!({"seeking": seeking, "hint": b.message.text, "hint_t": b.message.timer, "shown": shown})
        });
        r.skip(
            base + 4,
            Skip::RemasterOnly,
            "the remaster's qa_immortal_fish cheat",
        );
    }
    r.run(1710, || {
        let mut b = board(1, 7);
        // Difficulty 3 (SEGS Brutal): `_starve_step`'s extra point
        // (`pets_t6.rs`).
        b.difficulty = insaniquarium_sim::difficulty::Difficulty::Brutal;
        let i = fish(&mut b, Kind::Coralback, 200, 200, -1.0);
        b.guppies[i].hunger = 900;
        for t in 0..10 {
            b.tick = t;
            b.t6_hunger_only(i);
        }
        json!(b.guppies[i].hunger)
    });
    r.run(1711, || {
        let mut b = board(1, 7);
        let i = fish(&mut b, Kind::Coralback, 200, 200, -1.0);
        let f = &mut b.guppies[i];
        f.mode_timer = 2;
        insaniquarium_sim::board::tank6_steer(f, 0.0, 0.0);
        let early = json!([f.vx, f.vy, f.mode_timer]);
        f.mode_timer = 3;
        insaniquarium_sim::board::tank6_steer(f, 0.0, 0.0);
        json!({"early": early, "after": [f.vx, f.vy, f.mode_timer, f.anim_frame]})
    });
    let mut n = 1712;
    for off in [
        (-100, -100),
        (100, 100),
        (-6, -3),
        (6, 3),
        (-2, 0),
        (2, 0),
        (0, 0),
    ] {
        for hungry in [false, true] {
            r.run(n, move || {
                let mut b = board(1, 7);
                let i = fish(&mut b, Kind::Coralback, 200, 200, -1.0);
                let f = &mut b.guppies[i];
                f.hunger = if hungry { 200 } else { 600 };
                let m = mouth(f);
                let (tx, ty) = (m.0 + f64::from(off.0), m.1 + f64::from(off.1));
                insaniquarium_sim::board::tank6_steer(f, tx, ty);
                let one = json!([f.vx, f.vy]);
                for _ in 0..12 {
                    f.mode_timer = 3;
                    insaniquarium_sim::board::tank6_steer(f, tx, ty);
                }
                json!({"first": one, "after13": [f.vx, f.vy], "swim": f.anim_frame})
            });
            n += 1;
        }
    }
    r.run(1726, || {
        let mut b = board(1, 7);
        let i = fish(&mut b, Kind::Coralback, 200, 200, -1.0);
        b.guppies[i].hunger = 600;
        let me = b.guppies[i].seq;
        let m = mouth(&b.guppies[i]);
        let far = nut(&mut b, m.0 + 200.0, m.1);
        let near = nut(&mut b, m.0 - 80.0, m.1 - 20.0);
        let taken = nut(&mut b, m.0 - 30.0, m.1);
        for nn in &mut b.t6_state().nuts {
            if nn.id == taken {
                nn.claim = 999;
            } else if nn.id == far {
                nn.claim = me;
            }
        }
        b.t6_hunger_only(i);
        let claim = |b: &Board, id: u64| nuts(b).iter().find(|x| x.id == id).map(|x| x.claim);
        let f = &b.guppies[i];
        json!({"vx": f.vx, "vy": f.vy, "claims": [claim(&b, far), claim(&b, near), claim(&b, taken)],
            "nuts": nuts(&b).len()})
    });
    r.run(1727, || {
        let mut b = board(1, 7);
        let i = fish(&mut b, Kind::Coralback, 200, 200, -1.0);
        b.guppies[i].hunger = 600;
        assert!(b.t6_nearest_nutrient(i).is_none());
        json!(b.t6_seek_coral(i))
    });
    for (n, res) in [(1728, 300), (1729, 900)] {
        r.run(n, move || {
            let mut b = board(1, 7);
            let i = fish(&mut b, Kind::Coralback, 200, 200, -1.0);
            b.guppies[i].hunger = res;
            let m = mouth(&b.guppies[i]);
            nut(&mut b, m.0 - 5.0, m.1 + 5.0);
            b.events.clear();
            let ret = b.t6_seek_coral(i);
            let f = &b.guppies[i];
            json!({"ret": ret, "reserve": f.hunger, "act": t6r(f).act.name(), "ev": events_json(&b.events)})
        });
    }
}

fn pearl_tests(r: &mut Reg) {
    r.run(1730, || {
        let mut b = board(1, 5);
        let i = fish(&mut b, Kind::Coralback, 200, 200, -1.0);
        b.guppies[i].hunger = 900;
        let start = pearls(&b.guppies[i]);
        let (mut started, mut ripe) = ([-1; 3], [-1; 3]);
        for k in 0..1500 {
            b.t6_update_board_only();
            for s in 0..3 {
                let pl = t6r(&b.guppies[i]).pearls[s];
                if started[s] < 0 && pl.s == 1 {
                    started[s] = k + 1;
                }
                if ripe[s] < 0 && pl.s == 2 {
                    ripe[s] = k + 1;
                }
            }
        }
        let f = &b.guppies[i];
        json!({"start": start, "started": started, "ripe": ripe, "end": pearls(f), "act": t6r(f).act.name()})
    });
    r.run(1731, || {
        let mut b = board(1, 5);
        let i = fish(&mut b, Kind::Coralback, 200, 200, -1.0);
        b.guppies[i].hunger = 249;
        {
            let pl = &mut t6m(&mut b.guppies[i]).pearls[0];
            (pl.s, pl.p, pl.need) = (1, 10, 800);
        }
        let before = pearls(&b.guppies[i]);
        for _ in 0..50 {
            b.t6_update_board_only();
        }
        b.guppies[i].hunger = 250;
        b.t6_update_board_only();
        json!({"before": before, "after": pearls(&b.guppies[i])})
    });
    r.run(1732, || {
        let mut out: Vec<Value> = [0, 266, 267, 533, 534, 799, 800, 2000]
            .into_iter()
            .map(|p| {
                let pl = Pearl {
                    s: 1,
                    p,
                    need: 800,
                    ..Default::default()
                };
                json!([p, t6::pearl_level(&pl)])
            })
            .collect();
        let empty = Pearl {
            s: 0,
            p: -50,
            need: 0,
            ..Default::default()
        };
        out.push(json!(["empty-slot", t6::pearl_level(&empty)]));
        Value::from(out)
    });
    r.run(1733, || {
        let mut b = board(1, 7);
        let i = fish(&mut b, Kind::Coralback, 200, 200, -1.0);
        let pls = &mut t6m(&mut b.guppies[i]).pearls;
        let unripe = t6::claim_pearl(pls, 0, 0, 5);
        (pls[0].s, pls[0].p, pls[0].need) = (2, 0, 800);
        let wrong = t6::claim_pearl(pls, 0, 1, 5);
        let good = t6::claim_pearl(pls, 0, 0, 5);
        let again = t6::claim_pearl(pls, 0, 0, 6);
        json!([unripe, wrong, good, again])
    });
    r.run(1734, || {
        let mut b = board(1, 9);
        let mut pl = Pearl {
            s: 2,
            p: 800,
            need: 800,
            generation: 4,
            claim: 7,
            claim_t: 0,
        };
        t6::reset_pearl(&mut pl, |n| b.rng.next_range(n));
        json!({"s": pl.s, "p": pl.p, "need": pl.need, "gen": pl.generation, "claim": pl.claim, "claim_t": pl.claim_t})
    });
    r.run(1735, || {
        let mut b = board(1, 7);
        let c = fish(&mut b, Kind::Coralback, 200, 200, -1.0);
        b.guppies[c].hunger = 100;
        let k = fish(&mut b, Kind::BellConch, 300, 200, -1.0);
        let kid = b.guppies[k].seq as i64;
        for s in 0..3 {
            ripen(&mut b.guppies[c], s);
        }
        {
            let pls = &mut t6m(&mut b.guppies[c]).pearls;
            pls[0].claim = 4242;
            pls[1].claim = kid;
            pls[2].claim = kid;
        }
        b.t6_update_board_only();
        let idle = {
            let pls = &t6r(&b.guppies[c]).pearls;
            json!([pls[0].claim, pls[1].claim])
        };
        t6m(&mut b.guppies[c]).pearls[2].claim = kid;
        t6m(&mut b.guppies[k]).act = Act::Eat;
        b.t6_update_board_only();
        json!({"idle": idle, "eating": t6r(&b.guppies[c]).pearls[2].claim})
    });
}

fn conch(r: &mut Reg) {
    r.run(1736, || {
        let mut b = board(1, 7);
        let c1 = fish(&mut b, Kind::Coralback, 100, 200, -1.0);
        let c2 = fish(&mut b, Kind::Coralback, 380, 200, -1.0);
        let k = fish(&mut b, Kind::BellConch, 300, 200, -1.0);
        b.guppies[k].hunger = 600;
        ripen(&mut b.guppies[c1], 0);
        ripen(&mut b.guppies[c2], 1);
        ripen(&mut b.guppies[c2], 2);
        t6m(&mut b.guppies[c2]).pearls[2].claim = 77;
        let c2id = b.guppies[c2].seq;
        b.t6_hunger_only(k);
        let f = &b.guppies[k];
        let tg = t6r(f).target;
        json!({"target": [tg.is_some_and(|t| t.cid == c2id), tg.map(|t| t.slot)], "vx": f.vx, "vy": f.vy,
            "act": t6r(f).act.name()})
    });
    r.run(1737, || {
        let mut b = board(1, 7);
        let c1 = fish(&mut b, Kind::Coralback, 100, 200, -1.0);
        let c2 = fish(&mut b, Kind::Coralback, 380, 200, -1.0);
        let k = fish(&mut b, Kind::BellConch, 300, 200, -1.0);
        ripen(&mut b.guppies[c1], 0);
        let c1id = b.guppies[c1].seq;
        t6m(&mut b.guppies[k]).target = Some(PearlRef {
            cid: c1id,
            slot: 0,
            generation: 0,
        });
        ripen(&mut b.guppies[c2], 1);
        let keep = b.t6_pearl_target(k);
        b.t6_reset_pearl(c1, 0);
        let re = b.t6_pearl_target(k);
        json!({"keep_slot": keep.map(|t| t.slot), "re_slot": re.map(|t| t.slot)})
    });
    r.run(1738, || {
        let mut b = board(1, 7);
        let k = fish(&mut b, Kind::BellConch, 300, 200, -1.0);
        b.guppies[k].hunger = 600;
        let none = b.t6_seek_conch(k);
        t6m(&mut b.guppies[k]).act = Act::Produce;
        let busy = b.t6_seek_conch(k);
        json!([none, busy])
    });
    for (n, res) in [(1739, 600), (1740, 1400)] {
        r.run(n, move || {
            let mut b = board(1, 3);
            let c = fish(&mut b, Kind::Coralback, 200, 200, -1.0);
            b.guppies[c].hunger = 900;
            let k = fish(&mut b, Kind::BellConch, 300, 200, -1.0);
            b.guppies[k].hunger = res;
            ripen(&mut b.guppies[c], 1);
            let p = pearl_point(&b.guppies[c], 1);
            mouth_to(&mut b.guppies[k], (p.0 + 3.0, p.1 + 2.0));
            b.t6_seek_conch(k);
            let mut eaten_at = -1;
            for j in 0..12 {
                b.t6_animate_only(k);
                b.t6_update_board_only();
                if eaten_at < 0 && t6r(&b.guppies[k]).eaten == 1 {
                    eaten_at = j + 1;
                }
            }
            let f = &b.guppies[k];
            json!({"eaten_at": eaten_at, "reserve": f.hunger, "digest": t6r(f).digest, "eaten": t6r(f).eaten,
                "money": b.money, "pearl": pearl_json(&t6r(&b.guppies[c]).pearls[1]), "ev": ev_types(&b.events)})
        });
    }
    r.run(1741, || {
        let mut b = board(1, 3);
        let c = fish(&mut b, Kind::Coralback, 200, 200, -1.0);
        let k = fish(&mut b, Kind::BellConch, 300, 200, -1.0);
        b.guppies[k].hunger = 600;
        ripen(&mut b.guppies[c], 1);
        let p = pearl_point(&b.guppies[c], 1);
        mouth_to(&mut b.guppies[k], p);
        b.t6_seek_conch(k);
        b.t6_reset_pearl(c, 1);
        for _ in 0..12 {
            b.t6_animate_only(k);
            b.t6_update_board_only();
        }
        let f = &b.guppies[k];
        json!({"eaten": t6r(f).eaten, "reserve": f.hunger, "ev": ev_types(&b.events)})
    });
    r.run(1742, || {
        let mut b = board(1, 7);
        let k = fish(&mut b, Kind::BellConch, 300, 200, -1.0);
        t6m(&mut b.guppies[k]).eaten = 3;
        t6m(&mut b.guppies[k]).digest = 5;
        let mut waits = 0;
        while t6r(&b.guppies[k]).act == Act::None && waits < 20 {
            b.t6_update_board_only();
            waits += 1;
        }
        let m = mouth(&b.guppies[k]);
        let (mut fired_at, mut done_at) = (-1, -1);
        for j in 0..40 {
            b.t6_animate_only(k);
            if fired_at < 0 && !b.coins.is_empty() {
                fired_at = j + 1;
            }
            if done_at < 0 && t6r(&b.guppies[k]).act == Act::None {
                done_at = j + 1;
            }
        }
        // Our coins have no sideways launch (`vx_launch`): left out.
        let cn = b.coins.first().map(|c: &Coin| json!([c.kind, c.x, c.y]));
        json!({"waits": waits, "fired_at": fired_at, "done_at": done_at, "coin": cn, "mouth_start": pt(m),
            "ev": ev_types(&b.events)})
    });
    r.run(1743, || {
        let mut b = board(1, 7);
        let k = fish(&mut b, Kind::BellConch, 300, 200, -1.0);
        t6m(&mut b.guppies[k]).eaten = 2;
        for _ in 0..30 {
            b.t6_update_board_only();
        }
        let t = t6r(&b.guppies[k]);
        json!({"act": t.act.name(), "eaten": t.eaten})
    });
    r.run(1744, || {
        let mut b = board(1, 3);
        let c = fish(&mut b, Kind::Coralback, 200, 200, -1.0);
        let k = fish(&mut b, Kind::BellConch, 300, 200, -1.0);
        t6m(&mut b.guppies[k]).digest = 100;
        t6m(&mut b.guppies[k]).eaten = 1;
        ripen(&mut b.guppies[c], 0);
        let p = pearl_point(&b.guppies[c], 0);
        mouth_to(&mut b.guppies[k], p);
        b.t6_seek_conch(k);
        for _ in 0..9 {
            b.t6_animate_only(k);
            b.t6_update_board_only();
        }
        let t = t6r(&b.guppies[k]);
        json!({"eaten": t.eaten, "digest": t.digest})
    });
}

fn bubblefin(r: &mut Reg) {
    r.run(1745, || {
        let mut b = board(1, 7);
        let i = bub(&mut b, 200, 200, 0, -1.0);
        for _ in 0..600 {
            b.t6_timed_only(i);
        }
        let f = &b.guppies[i];
        json!([b.coins.len(), f.coin_timer, t6r(f).nut_cnt])
    });
    r.run(1746, || {
        let mut b = board(1, 7);
        let c = fish(&mut b, Kind::Coralback, 200, 200, -1.0);
        let k = fish(&mut b, Kind::BellConch, 300, 200, -1.0);
        for _ in 0..600 {
            b.t6_timed_only(c);
            b.t6_timed_only(k);
        }
        json!(b.coins.len())
    });
    for (n, g) in [(1747, 1), (1748, 2)] {
        r.run(n, move || {
            let mut b = board(1, 7);
            let i = bub(&mut b, 200, 200, g, -1.0);
            let mut at = Vec::new();
            for j in 0..600 {
                let c = b.coins.len();
                b.t6_timed_only(i);
                if b.coins.len() > c {
                    at.push(j + 1);
                }
            }
            let cn = &b.coins[0];
            let f = &b.guppies[i];
            json!({"at": at, "coin": [cn.kind, cn.x, cn.y, b.coin_value(cn)], "nut_cnt": t6r(f).nut_cnt,
                "act": t6r(f).act.name()})
        });
    }
    r.run(1749, || {
        let mut b = board(1, 7);
        b.song = true;
        let i = bub(&mut b, 200, 200, 1, -1.0);
        for _ in 0..70 {
            b.t6_timed_only(i);
        }
        json!(b.coins.len())
    });
    r.run(1750, || {
        let mut b = board(1, 7);
        let i = bub(&mut b, 200, 200, 2, -1.0);
        let mut start = -1;
        for j in 0..400 {
            b.t6_timed_only(i);
            if start < 0 && t6r(&b.guppies[i]).act == Act::Produce {
                start = j + 1;
            }
        }
        let mut made = -1;
        for j in 0..30 {
            b.t6_animate_only(i);
            if made < 0 && nuts(&b).len() == 1 {
                made = j + 1;
            }
        }
        json!({"start": start, "made": made, "nut": nuts(&b).first().map(nut_json),
            "act_after": t6r(&b.guppies[i]).act.name(), "ev": ev_types(&b.events)})
    });
    r.run(1751, || {
        let mut b = board(1, 7);
        let i = bub(&mut b, 200, 200, 2, 1.0);
        t6m(&mut b.guppies[i]).act = Act::Produce;
        t6m(&mut b.guppies[i]).act_t = 9;
        b.t6_fire_events_only(i);
        b.t6_fire_events_only(i);
        json!(nuts(&b).first().map(nut_json))
    });
    r.run(1752, || {
        let mut b = board(1, 7);
        let i = bub(&mut b, 200, 200, 2, -1.0);
        t6m(&mut b.guppies[i]).act = Act::Eat;
        for _ in 0..400 {
            b.t6_timed_only(i);
        }
        t6m(&mut b.guppies[i]).act = Act::None;
        b.t6_timed_only(i);
        let t = t6r(&b.guppies[i]);
        json!([t.nut_cnt, t.act.name()])
    });
    r.run(1753, || {
        let mut b = board(1, 7);
        b.shop.lock_all();
        b.shop.reveal(Slot::Bubblefin, false);
        let i = bub(&mut b, 200, 200, 0, -1.0);
        let mut log = Vec::new();
        for p in 0..11 {
            b.guppies[i].growth = p;
            b.t6_bub_growth(i);
            log.push(json!([p, t6r(&b.guppies[i]).g]));
        }
        let keys = crate::t10::unlocked(&b);
        let hint = b.message.text.clone();
        b.message.text.clear();
        let j = bub(&mut b, 200, 200, 1, -1.0);
        b.guppies[j].growth = 10;
        b.t6_bub_growth(j);
        json!({"log": log, "unlocked": keys, "hint": hint, "ev": events_json(&b.events),
            "rt": b.guppies[i].pulse_timer})
    });
    r.run(1754, || {
        let mut b = board(1, 7);
        let i = bub(&mut b, 200, 200, 0, -1.0);
        b.guppies[i].hunger = 100;
        let mut gs = Vec::new();
        for _ in 0..4 {
            let fd = b.new_food(0, 0, 0);
            b.t6_feed_only(i, &fd);
            let f = &b.guppies[i];
            gs.push(json!([f.growth, t6r(f).g, f.hunger]));
        }
        Value::from(gs)
    });
}

fn anim(r: &mut Reg) {
    r.run(1755, || {
        let mut o = Map::new();
        for k in Kind::ALL {
            for c in [
                Clip::Swim,
                Clip::Turn,
                Clip::Eat,
                Clip::Produce,
                Clip::Hungry,
            ] {
                let cl = &t6::geometry().of(k).clips[c as usize];
                o.insert(
                    format!("{}/{}", k.name(), c.name()),
                    json!([f64::from(cl.frames[0]), cl.frames.len(), cl.fps, cl.looped]),
                );
            }
        }
        Value::Object(o)
    });
    r.run(1756, || {
        let mut b = board(1, 7);
        let i = fish(&mut b, Kind::Coralback, 200, 200, -1.0);
        b.guppies[i].hunger = 900;
        b.guppies[i].pulse_timer = 3;
        let mut seq = Vec::new();
        for _ in 0..50 {
            b.t6_animate_only(i);
            seq.push(t6r(&b.guppies[i]).fi);
        }
        json!(seq)
    });
    for (n, dir) in [(1757, 1.0), (1758, -1.0)] {
        r.run(n, move || {
            let mut b = board(1, 7);
            let i = fish(&mut b, Kind::Bubblefin, 200, 200, -dir);
            b.guppies[i].hunger = 900;
            b.guppies[i].vx = 0.3 * dir;
            let (mut seq, mut done) = (Vec::new(), -1);
            for j in 0..45 {
                b.t6_animate_only(i);
                let t = t6r(&b.guppies[i]);
                seq.push(t.fi);
                if done < 0 && t.clip == Clip::Swim {
                    done = j + 1;
                }
            }
            json!({"seq": seq, "done_at": done, "face": b.guppies[i].facing})
        });
    }
    r.run(1759, || {
        let mut b = board(1, 7);
        let i = fish(&mut b, Kind::Bubblefin, 200, 200, -1.0);
        b.guppies[i].vx = 0.25;
        b.t6_animate_only(i);
        json!(t6r(&b.guppies[i]).clip.name())
    });
    r.run(1760, || {
        let mut b = board(1, 7);
        let i = fish(&mut b, Kind::BellConch, 200, 200, -1.0);
        b.guppies[i].hunger = 299;
        let mut seq = Vec::new();
        for _ in 0..30 {
            b.t6_animate_only(i);
            seq.push(t6r(&b.guppies[i]).fi);
        }
        json!(seq)
    });
    r.run(1761, || {
        let mut b = board(1, 7);
        let i = bub(&mut b, 200, 200, 1, -1.0);
        b.guppies[i].hunger = 900;
        b.guppies[i].eat_timer = 8;
        let (mut seq, mut done) = (Vec::new(), -1);
        for j in 0..30 {
            b.t6_animate_only(i);
            let t = t6r(&b.guppies[i]);
            seq.push(t.fi);
            if done < 0 && j > 0 && t.act == Act::None {
                done = j + 1;
            }
        }
        json!({"seq": seq, "done_at": done, "clip": t6r(&b.guppies[i]).clip.name()})
    });
    r.run(1762, || {
        let mut b = board(1, 7);
        let i = fish(&mut b, Kind::Coralback, 200, 200, -1.0);
        b.guppies[i].hunger = 900;
        t6m(&mut b.guppies[i]).act = Act::Produce;
        let (mut seq, mut done) = (Vec::new(), -1);
        for j in 0..30 {
            b.t6_animate_only(i);
            let t = t6r(&b.guppies[i]);
            seq.push(t.fi);
            if done < 0 && t.act == Act::None {
                done = j + 1;
            }
        }
        json!({"seq": seq, "done_at": done})
    });
    r.run(1763, || {
        let mut t = T6Fish::new(Kind::Bubblefin);
        (t.clip, t.turn_dir, t.anim_t) = (Clip::Turn, -1, 30);
        let mut face = 1.0;
        t.clip_done(&mut face);
        let a = json!([t.clip.name(), face, t.turn_dir, t.anim_t]);
        let mut t = T6Fish::new(Kind::Bubblefin);
        (t.clip, t.anim_t, t.act, t.act_t) = (Clip::Eat, 30, Act::Eat, 9);
        let mut face = 1.0;
        t.clip_done(&mut face);
        let e = json!([t.clip.name(), t.act.name(), t.act_t, t.anim_t]);
        let mut t = T6Fish::new(Kind::Bubblefin);
        (t.clip, t.anim_t, t.act, t.act_t) = (Clip::Swim, 30, Act::Other, 9);
        let mut face = 1.0;
        t.clip_done(&mut face);
        let s = json!([t.clip.name(), t.act.name(), t.anim_t]);
        json!([a, e, s])
    });
}

fn click(r: &mut Reg) {
    r.run(1764, || {
        let mut b = board(1, 4);
        b.money = 100;
        let c = fish(&mut b, Kind::Coralback, 200, 200, -1.0);
        ripen(&mut b.guppies[c], 1);
        let p = pearl_point(&b.guppies[c], 1);
        b.events.clear();
        b.t6_click_pearl(p.0 as i32, p.1 as i32 - 8, 0);
        json!({"money": b.money, "pearl": pearl_json(&t6r(&b.guppies[c]).pearls[1]), "ev": events_json(&b.events)})
    });
    r.run(1765, || {
        let mut b = board(1, 4);
        let c = fish(&mut b, Kind::Coralback, 200, 200, -1.0);
        {
            let pl = &mut t6m(&mut b.guppies[c]).pearls[0];
            (pl.s, pl.p, pl.need) = (1, 100, 800);
        }
        let p = pearl_point(&b.guppies[c], 0);
        b.events.clear();
        let hit = b.t6_click_pearl(p.0 as i32, p.1 as i32 - 8, 0);
        json!({"hit": hit, "money": b.money, "ev": ev_types(&b.events)})
    });
    r.run(1766, || {
        let mut b = board(1, 4);
        let c = fish(&mut b, Kind::Coralback, 200, 200, -1.0);
        ripen(&mut b.guppies[c], 0);
        t6m(&mut b.guppies[c]).pearls[0].claim = 55;
        let p = pearl_point(&b.guppies[c], 0);
        json!(b.t6_click_pearl(p.0 as i32, p.1 as i32 - 8, 0))
    });
    r.run(1767, || {
        let mut b = board(1, 4);
        let c = fish(&mut b, Kind::Coralback, 200, 200, -1.0);
        ripen(&mut b.guppies[c], 2);
        let p = pearl_point(&b.guppies[c], 2);
        let (px, py) = (p.0.round() as i32, (p.1 - 8.0).round() as i32);
        let miss = b.t6_click_pearl(px + 14, py, 0);
        let e0 = pearl_point(&b.guppies[c], 0);
        let far_empty = b.t6_click_pearl(e0.0 as i32 - 30, (e0.1 - 8.0) as i32 - 30, 0);
        let slop = b.t6_click_pearl(px + 14, py, 6);
        json!([miss, far_empty, slop, b.money])
    });
    r.run(1768, || {
        let mut b = board(1, 4);
        let c = fish(&mut b, Kind::Coralback, 200, 200, -1.0);
        ripen(&mut b.guppies[c], 1);
        ripen(&mut b.guppies[c], 2);
        let p = pearl_point(&b.guppies[c], 2);
        b.t6_click_pearl(p.0.round() as i32, (p.1 - 8.0).round() as i32, 40);
        pearls(&b.guppies[c])
    });
    r.run(1769, || {
        let mut b = board(1, 4);
        let c = fish(&mut b, Kind::Coralback, 200, 200, -1.0);
        ripen(&mut b.guppies[c], 0);
        let p = pearl_point(&b.guppies[c], 0);
        b.events.clear();
        b.click(p.0 as i32, p.1 as i32 - 8);
        json!({"money": b.money, "food": b.foods.len(), "ev": ev_types(&b.events)})
    });
}

fn dead_end(r: &mut Reg) {
    // (who, money, a bubble, pearl 0's state, reserve)
    let cases: [(&str, i32, bool, i32, i32); 9] = [
        ("none", 0, false, 0, 900),
        ("bub", 0, false, 0, 900),
        ("coral", 199, false, 0, 900),
        ("coral", 200, false, 0, 900),
        ("coral", 0, true, 0, 900),
        ("coral", 0, false, 2, 100),
        ("coral", 0, false, 1, 250),
        ("coral", 0, false, 1, 249),
        ("conch", 0, false, 0, 900),
    ];
    for (k, (who, money, bubble, ps, res)) in cases.into_iter().enumerate() {
        r.run(1770 + k as u32, move || {
            let mut b = board(1, 7);
            b.money = money;
            match who {
                "bub" => {
                    bub(&mut b, 200, 200, 0, -1.0);
                }
                "coral" => {
                    let i = fish(&mut b, Kind::Coralback, 200, 200, -1.0);
                    b.guppies[i].hunger = res;
                    let pl = &mut t6m(&mut b.guppies[i]).pearls[0];
                    pl.s = ps;
                    pl.need = 800;
                }
                "conch" => {
                    fish(&mut b, Kind::BellConch, 200, 200, -1.0);
                }
                _ => {}
            }
            if bubble {
                nut(&mut b, 100.0, 180.0);
            }
            json!(b.t6_dead_end())
        });
    }
    r.run(1779, || {
        let mut b = board(1, 7);
        b.money = 0;
        fish(&mut b, Kind::Coralback, 200, 200, -1.0);
        b.coins.push(Coin::new(100, 100, 4));
        b.stamp_new();
        let before = b.t6_dead_end();
        b.coins[0].collect();
        let after = b.t6_dead_end();
        json!([before, after])
    });
    r.run(1780, || {
        let mut b = board(1, 7);
        b.money = 0;
        let i = fish(&mut b, Kind::Coralback, 200, 200, -1.0);
        b.guppies[i].hunger = 900;
        b.events.clear();
        b.update();
        json!({"over": is_over(&b), "ev": ev_types(&b.events), "fish": b.guppies.len()})
    });
    r.run(1781, || {
        let mut b = board(1, 7);
        let low = nut(&mut b, 200.0, 300.0);
        let high = nut(&mut b, 300.0, 120.0);
        let track = |b: &Board| {
            let g = |id| nuts(b).iter().find(|n| n.id == id).map(|n| (n.x, n.y));
            let (l, h) = (g(low), g(high));
            json!([
                l.map(|p| p.0),
                l.map(|p| p.1),
                h.map(|p| p.0),
                h.map(|p| p.1)
            ])
        };
        b.t6_update_board_only();
        let mut tr = vec![track(&b)];
        let mut popped = -1;
        for j in 0..600 {
            b.t6_update_board_only();
            if j == 98 || j == 498 {
                tr.push(track(&b));
            }
            if popped < 0 && nuts(&b).is_empty() {
                popped = j + 2;
            }
        }
        let pop = events_json(&b.events)
            .into_iter()
            .find(|e| e["type"] == "t6_nutrient_pop");
        json!({"track": tr, "popped": popped, "pop_ev": pop})
    });
}

fn waves(r: &mut Reg) {
    r.run(1782, || {
        json!({"first": t6::FIRST, "ticks": t6::FIRST_WAVE_TICKS, "money": t6::START_MONEY, "jaw": t6::JAW,
            "sel": [t6::SEL_JAW, t6::SEL_JAW_BALROG, t6::SEL_JAW_DESTRUCTOR]})
    });
    for stage in 1..=6 {
        r.run(1782 + stage as u32, move || {
            let mut b = board(stage, 42);
            let seq: Vec<i32> = (0..20)
                .map(|_| t6::reroll(stage, 99, || b.rng.next_u31()))
                .collect();
            json!(seq)
        });
    }
    let xy = [(100, 150), (300, 200)];
    for (n, sel) in [(1789, 28), (1790, 29), (1791, 30), (1792, 3)] {
        r.run(n, move || {
            let pair = t6::wave_pair(sel);
            let calls: Vec<Value> = pair
                .iter()
                .flatten()
                .map(|&(t, at_b)| {
                    let (x, y) = xy[usize::from(at_b)];
                    json!([t, x, y])
                })
                .collect();
            json!({"handled": pair.is_some(), "calls": calls})
        });
    }
    for (n, sel) in [(1793, 28), (1794, 29), (1795, 30)] {
        r.run(n, move || {
            let mut b = board(5, 8);
            b.wave_kind = sel;
            (b.wave_a, b.wave_b) = (xy[0], xy[1]);
            b.wave_countdown = 1;
            b.events.clear();
            b.step_wave();
            // `has j`: the Abyss Jaw's own state (`abyss_jaw.rs`).
            let out: Vec<Value> = b
                .aliens
                .iter()
                .map(|a| json!([a.kind, a.x, a.y, a.health, a.t6.jaw.is_some()]))
                .collect();
            json!({"aliens": out, "ev": ev_types(&b.events)})
        });
    }
}
