//! The tank-6 test builders (the remaster's `h_50_t6.gd`) for the Abyss
//! Jaw and the tank-6 pets.
//!
//! The Abyss Jaw's mouth points, the tank-6 creatures' body boxes, the
//! tank-6 pets' clips and sockets and the Jaw's hint lines are remaster
//! content: they are read at run time from the decrypted remaster project
//! (`INSANIQUARIUM_REMASTER_PROJECT`, else `<functest>/../../project`) by
//! the app's loader (`t6_data.rs`). Without the project the tests that
//! need them are not run.
//!
//! The creatures are made by the tank-6 creature code (`Board::t6_make`)
//! and live in `Board::guppies` with their `Fish::t6`.

use insaniquarium_sim::board::Board;
use insaniquarium_sim::t6_world::V2;
use insaniquarium_sim::tank6::{Kind, Nut};
use insaniquarium_sim::{abyss_jaw, alien::Alien, food::Food, t6_assets};
use serde_json::{Value, json};
use sexy_core::rand::MtRand;

/// Load and install the tank-6 data once; false without the project.
pub fn assets() -> bool {
    static OK: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *OK.get_or_init(|| {
        if let Some(dir) = super::tank6::project_dir() {
            super::t6_data::install(&dir);
        }
        t6_assets::geo().is_some()
    })
}

/// `H.board(stage, seed)`: an empty tank-6 board.
pub fn board(stage: i32, seed: u32) -> Board {
    let mut b = Board::new(MtRand::new(seed), MtRand::new(seed ^ 0x5eed));
    b.rules = crate::reg::RULES;
    b.tank = 6;
    b.level = stage;
    b.money = 200;
    b.t6 = Some(Default::default());
    b
}

/// Difficulty code 3 (the hardest) or 0.
pub fn set_diff(b: &mut Board, code: i32) {
    use insaniquarium_sim::difficulty::Difficulty;
    b.difficulty = if code == 3 {
        Difficulty::Brutal
    } else {
        Difficulty::Original
    };
}

/// `H.fish`: a still creature from `Tank6.make`, added to the tank; its
/// index in `guppies`.
pub fn fish(b: &mut Board, kind: Kind, x: i32, y: i32, face: f64) -> usize {
    let mut f = b.t6_make(kind, x, y, false);
    f.facing = face;
    f.vx = 0.0;
    f.vy = 0.0;
    b.guppies.push(f);
    b.guppies.len() - 1
}

pub fn bub(b: &mut Board, x: i32, y: i32, g: i32) -> usize {
    let i = fish(b, Kind::Bubblefin, x, y, -1.0);
    b.guppies[i].t6.as_deref_mut().expect("a creature").g = g;
    i
}

/// The tank-6 creatures in the tank.
pub fn n_creatures(b: &Board) -> usize {
    b.guppies.iter().filter(|f| f.t6.is_some()).count()
}

/// `H.alien`: a new alien, still and ready.
pub fn alien(b: &mut Board, x: i32, y: i32, kind: i32, face: f64) -> usize {
    let mut a = b.new_alien(x, y, kind);
    a.last_vx = face;
    a.vx = 0.0;
    a.vy = 0.0;
    a.warp = 0;
    a.eat_delay = 0;
    a.cooldown = 0;
    b.aliens.push(a);
    b.aliens.len() - 1
}

pub fn jaw(b: &mut Board, x: i32, y: i32, face: f64) -> usize {
    alien(b, x, y, abyss_jaw::KIND, face)
}

/// `H.pet`: a tank-6 pet, still.
pub fn pet(b: &mut Board, id: i32, x: i32, y: i32, face: f64) -> usize {
    let mut p = b.t6_make_pet(id, x, y);
    p.face = face;
    p.vx = 0.0;
    p.vy = 0.0;
    b.t6w.pets.push(p);
    b.t6w.pets.len() - 1
}

/// `H.food(cx, cy)`: a still pellet centred at (cx, cy).
pub fn food(b: &mut Board, cx: f64, cy: f64) -> usize {
    let mut fd: Food = b.new_food(cx as i32 - 20, cy as i32 - 20, 0);
    fd.delay = 0;
    fd.vx = 0.0;
    fd.vy = 0.0;
    b.foods.push(fd);
    b.stamp_new();
    b.foods.len() - 1
}

/// `H.nut`: a nutrient bubble.
pub fn nut(b: &mut Board, x: f64, y: f64, age: i32) {
    b.stamp_new();
    b.next_seq += 1;
    let id = b.next_seq;
    b.t6_state().nuts.push(Nut {
        id,
        x,
        y,
        age,
        claim: 0,
    });
}

/// `H.center_to` for creature `i`.
pub fn center_creature(b: &mut Board, i: usize, at: V2) {
    let f = &mut b.guppies[i];
    f.x = at.xf() - 40.0;
    f.y = at.yf() - 40.0;
    f.widget_x = f.x as i32;
    f.widget_y = f.y as i32;
}

/// `H.center_to` for tank-6 pet `k`.
pub fn center_pet(b: &mut Board, k: usize, at: V2) {
    let p = &mut b.t6w.pets[k];
    p.x = at.xf() - 40.0;
    p.y = at.yf() - 40.0;
    p.ix = p.x as i32;
    p.iy = p.y as i32;
}

/// A creature's index in `guppies` by id.
pub fn ci(b: &Board, id: u64) -> Option<usize> {
    b.guppies.iter().position(|f| f.seq == id && f.t6.is_some())
}

pub fn v2(v: V2) -> Value {
    json!([v.xf(), v.yf()])
}

/// `H.jsum`.
pub fn jsum(a: &Alien) -> Value {
    let j = a.t6.jaw.as_ref().expect("a Jaw");
    json!({"st": j.st, "t": j.t, "clip": j.clip, "fi": j.fi, "cd": j.cd, "x": a.x, "y": a.y,
        "vx": a.vx, "vy": a.vy, "face": a.last_vx, "hp": a.health})
}

/// `H.jaw_timeline`: the Jaw alone for up to `n` ticks, [[tick, state]]
/// at every change.
pub fn jaw_timeline(b: &mut Board, i: usize, n: i32) -> Vec<Value> {
    let mut out = Vec::new();
    let mut last = b.aliens[i].t6.jaw.as_ref().map_or("", |j| j.st);
    for t in 0..n {
        if i >= b.aliens.len() {
            break;
        }
        b.tick += 1;
        if !b.update_jaw(i) {
            break;
        }
        let st = b.aliens[i].t6.jaw.as_ref().map_or("", |j| j.st);
        if st != last {
            last = st;
            out.push(json!([t + 1, st]));
        }
    }
    out
}

/// `H.ev`, `H.ev_n`, `H.ev_first`.
pub fn ev(b: &Board) -> Value {
    crate::reg::ev_types(&b.events)
}

pub fn ev_n(b: &Board, kind: &str) -> usize {
    b.events.iter().filter(|e| e.kind == kind).count()
}

pub fn ev_first(b: &Board, kind: &str) -> Value {
    crate::reg::events_json(&b.events)
        .into_iter()
        .find(|e| e["type"] == kind)
        .unwrap_or(Value::Null)
}

/// A stand-in Cyrax (`b["boss"] = {...}` in the remaster tests): only its
/// presence matters to the Jaw; made with a throw-away generator.
pub fn stub_boss(b: &mut Board) {
    let mut a = Alien::new(0, 0, 21, &mut MtRand::new(1));
    a.health = 100.0;
    b.boss = Some(a);
}

/// Register test `n`, which needs the tank-6 data: skipped without the
/// remaster project.
pub fn data(r: &mut crate::reg::Reg, n: u32, f: impl Fn() -> Value + 'static) {
    if assets() {
        r.run(n, f);
    } else {
        r.skip(
            n,
            crate::reg::Skip::NotInPort,
            "needs the remaster project's tank-6 data (INSANIQUARIUM_REMASTER_PROJECT)",
        );
    }
}
