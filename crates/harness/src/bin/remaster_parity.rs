//! Functional parity against the Godot "Insaniquarium Remaster".
//!
//! The remaster side runs the remaster's own sim scripts headless under Wine
//! and writes `remaster.json` (runner, packer and launcher live outside this
//! repo, next to the remaster: `Remastered/tools/parity/`). This binary runs
//! the *same* scenarios (seeds, input policies, tick counts) through our sim,
//! writes `rust.json` next to it and prints a PASS/DIFF summary as Markdown.
//! See `docs/remaster-port/parity-report.md`.
//!
//! ```text
//! REMASTER_PARITY_JSON=<dir>/remaster.json cargo run -p harness --bin remaster_parity --release
//! ```
//! Exits 0 (with a note) when the JSON is missing.

use insaniquarium_sim::Board;
use insaniquarium_sim::board::Dialog;
use insaniquarium_sim::bonus_round::BonusRound;
use insaniquarium_sim::board::Input;
use insaniquarium_sim::shop::Slot;
use insaniquarium_sim::virtual_tank::{Species, Upgrades};
use insaniquarium_sim::vt_store::{self, OfferKind, Upgrade};
use serde_json::{Value, json};
use sexy_core::rand::MtRand;
use std::fmt::Write as _;

const BUCKET: u32 = 500;

fn main() {
    let path = std::env::var("REMASTER_PARITY_JSON").unwrap_or_else(|_| {
        "../InsaniquariDeluv1.1/Remastered/tools/parity/out/remaster.json".into()
    });
    let Ok(text) = std::fs::read_to_string(&path) else {
        println!("remaster_parity: no remaster JSON at {path} (set REMASTER_PARITY_JSON); skipped");
        return;
    };
    let rem: Value = serde_json::from_str(&text).expect("remaster JSON");
    let seeds: Vec<u32> = rem["seeds"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as u32).collect();
    let idle_ticks = rem["idle_ticks"].as_u64().unwrap() as u32;
    let script_ticks = rem["script_ticks"].as_u64().unwrap() as u32;

    let mut rust = json!({"source": "rust"});
    if rem.get("rng").is_some() {
        rust["rng"] = rng_scenarios(&rem["rng"]);
    }
    if rem.get("bonus").is_some() {
        rust["bonus"] = Value::Array(
            rem["bonus"].as_array().unwrap().iter().map(|c| {
                run_bonus(c["tank"].as_i64().unwrap() as i32, c["seed"].as_u64().unwrap() as u32, c["clicks"].as_bool().unwrap())
            }).collect(),
        );
    }
    if rem.get("vt_store").is_some() {
        rust["vt_store"] = Value::Array(rem["vt_store"].as_array().unwrap().iter().map(vt_case).collect());
    }
    if rem.get("levels").is_some() {
        let mut levels = Vec::new();
        for l in rem["levels"].as_array().unwrap() {
            let (tank, level) = (l["tank"].as_i64().unwrap() as i32, l["level"].as_i64().unwrap() as i32);
            let runs: Vec<Value> = seeds.iter().map(|&s| json!({
                "seed": s,
                "init": level_init(tank, level, s),
                "idle": run_level(tank, level, s, 0, idle_ticks, false),
                "fed": run_level(tank, level, s, 1, idle_ticks, false),
                "scripted": run_level(tank, level, s, 2, script_ticks, false),
                "scripted_open": run_level(tank, level, s, 3, script_ticks, false),
            })).collect();
            levels.push(json!({"tank": tank, "level": level, "runs": runs}));
        }
        rust["levels"] = Value::Array(levels);
    }
    // `trace=tank,level,seed,mode` on the remaster side: per-tick rows of one run.
    if let Ok(tr) = std::env::var("PARITY_TRACE") {
        let v: Vec<u32> = tr.split(',').map(|x| x.parse().unwrap()).collect();
        rust["trace"] = run_level(v[0] as i32, v[1] as i32, v[2], v[3], script_ticks, true);
    }
    if rem.get("tank5").is_some() {
        rust["tank5"] = Value::Array(rem["tank5"].as_array().unwrap().iter().map(|c| {
            run_tank5(c["seed"].as_u64().unwrap() as u32, c["scripted"].as_bool().unwrap())
        }).collect());
    }
    let out = std::path::Path::new(&path).with_file_name("rust.json");
    std::fs::write(&out, serde_json::to_string(&rust).unwrap()).unwrap();
    eprintln!("wrote {}", out.display());
    let report = compare(&rem, &rust);
    print!("{report}");
}

// ------------------------------------------------------------------ RNG

fn rng_scenarios(rem: &Value) -> Value {
    Value::Array(rem.as_array().unwrap().iter().map(|c| {
        let seed = c["seed"].as_u64().unwrap() as u32;
        let mut r = MtRand::new(seed);
        let mut first = Vec::new();
        let mut h: u64 = 2166136261;
        for i in 0..5000 {
            let v = r.next_u31();
            if i < 16 {
                first.push(v);
            }
            h = ((h ^ u64::from(v)) * 16777619) & 0xFFFF_FFFF;
        }
        let mods: Vec<u32> = [2, 3, 5, 10, 100, 265, 520, 640, 1000].iter().map(|&n| r.next_range(n)).collect();
        json!({"seed": seed, "first": first, "fnv5000": h, "mods": mods})
    }).collect())
}

// ------------------------------------------------------------------ bonus round

fn run_bonus(tank: i32, seed: u32, clicks: bool) -> Value {
    let mut b = BonusRound::new(tank, MtRand::new(seed));
    let mut spawns = Vec::new();
    let mut t = 0u32;
    let mut n_clicks = 0;
    while !b.won && t < 5000 {
        t += 1;
        if clicks && t % 7 == 0 {
            if let Some(c) = b.coins.iter().find(|c| !c.collected && c.iy > 90) {
                let (x, y) = (c.ix + 20, c.iy + 20);
                b.click(x, y);
                n_clicks += 1;
            }
        }
        b.step();
        for c in &b.coins {
            // Just spawned: not yet updated (anim 0) and still at the top.
            if c.anim == 0 && !c.collected && c.y < 60.0 && b.last_spawn == b.tick {
                spawns.push(json!([t, c.ix, c.iy, (c.vy * 10.0).round() as i32, c.kind]));
            }
        }
    }
    json!({"tank": tank, "seed": seed, "clicks": clicks, "spawns": spawns, "end_tick": t, "won": b.won,
        "shells": b.shells, "n_clicks": n_clicks})
}

// ------------------------------------------------------------------ Virtual Tank store

fn cls(s: Species) -> i32 {
    match s {
        Species::Guppy => 0,
        Species::Carnivore => 5,
        Species::Ultravore => 6,
        Species::Beetlemuncher => 7,
        Species::Starcatcher => 8,
        Species::Guppycruncher => 9,
        Species::Breeder => 10,
        Species::SylvesterFish => 34,
        Species::BallFish => 35,
        Species::BiFish => 36,
    }
}

fn vt_case(c: &Value) -> Value {
    let ints = |v: &Value| -> Vec<i32> { v.as_array().unwrap().iter().map(|x| x.as_i64().unwrap() as i32).collect() };
    let up = c["upgrades"].as_bool().unwrap();
    let upgrades = Upgrades { bubbulator: up, alien_attractor: up, food_upgrade: up };
    let stock = vt_store::build(
        c["day"].as_i64().unwrap(),
        c["seed"].as_u64().unwrap() as u32,
        &upgrades,
        &ints(&c["backdrops"]),
        &ints(&c["special"]),
    );
    let slots: Vec<Value> = stock.slots.iter().map(|o| match &o.kind {
        OfferKind::Upgrade(u) => json!({"kind": "upgrade", "id": match u {
            Upgrade::Bubbulator => "bubbulator", Upgrade::AlienAttractor => "alien_attractor", Upgrade::FoodUpgrade => "food_upgrade",
        }, "price": o.price}),
        OfferKind::Backdrop(id) => json!({"kind": "backdrop", "id": id, "price": o.price}),
        OfferKind::Fish(f) => json!({"kind": "fish", "cls": cls(f.species), "price": o.price, "variant": f.variant,
            "rare": f.rare, "seed": f.seed, "fc": f.fc, "f104": f.f104, "ff6": f.ff6, "f110": f.f110, "ff5": f.ff5,
            "f0": f.f0, "sid": f.sid}),
    }).collect();
    json!({"seed": c["seed"], "day": c["day"], "slots": slots})
}

// ------------------------------------------------------------------ Adventure levels

fn new_board(tank: i32, level: i32, seed: u32) -> Board {
    Board::start_level(MtRand::new(seed), MtRand::new(seed ^ 0x5eed), tank, level, &[])
}

/// Remaster-style fish list (its `board.fish`, pets excluded).
fn fish_count(b: &Board) -> usize {
    b.guppies.len() + b.breeders.len() + b.carnivores.len() + b.ultravores.len() + b.starcatchers.len()
        + b.guppycrunchers.len() + b.beetlemunchers.len()
}

/// The remaster's `board.fish[0]` (insertion order): the level's starting
/// fish — the Breeder on tank 4, else the first guppy.
fn first_fish(b: &Board) -> Option<(i32, i32)> {
    b.breeders.iter().chain(&b.guppies).chain(&b.carnivores).next().map(|f| (f.widget_x, f.widget_y))
}

fn prices(b: &Board) -> Vec<i32> {
    (0..12).map(|i| if b.shop.revealed[i] && b.shop.position[i].is_some() { b.shop.price[i] } else { -1 }).collect()
}

fn level_init(tank: i32, level: i32, seed: u32) -> Value {
    let mut b = new_board(tank, level, seed);
    let mut counts = serde_json::Map::new();
    let mut fish = Vec::new();
    for (name, list) in [("fish", &b.guppies), ("breeder", &b.breeders), ("oscar", &b.carnivores)] {
        if !list.is_empty() {
            counts.insert(name.into(), json!(list.len()));
        }
        for f in list {
            fish.push(json!({"kind": name, "x": f.widget_x, "y": f.widget_y, "hunger": f.hunger, "growth": f.growth,
                "growth_needed": f.growth_needed,
                // Breeders drop no coins (they give birth); the remaster has no field.
                "drop_thr": if name == "breeder" { -1 } else { f.coin_interval }}));
        }
    }
    let mut d = json!({"money": b.money, "counts": counts, "fish": fish, "prices": prices(&b),
        "egg_price": b.shop.price[11], "wave_countdown": b.wave_countdown, "wave_kind": b.wave_kind,
        "egg_pieces": b.egg_count, "food_cost": b.food_price, "laser": b.laser, "food_capacity": b.max_food,
        "food_quality": b.food_level});
    b.step(&[]);
    d["prices_t1"] = json!(prices(&b));
    d
}

fn shot_target(b: &Board) -> Option<(i32, i32)> {
    if let Some(a) = b.boss.iter().chain(&b.aliens).next() {
        return Some((a.widget_x + a.size() / 2, (a.widget_y + a.size() / 2).max(80)));
    }
    b.bilaterus.iter().find_map(|bc| bc.head_a.as_ref()).map(|h| (h.x as i32 + 40, (h.y as i32 + 40).max(80)))
}

fn first_coin(b: &Board) -> Option<(i32, i32)> {
    b.coins.iter().find(|c| !c.collected && c.kind != 16 && c.kind != 20 && c.widget_y >= 80)
        .map(|c| (c.widget_x + 36, c.widget_y + 36))
}

fn buy_choice(b: &Board) -> Option<Slot> {
    let p = prices(b);
    let m = b.money;
    if p[11] >= 0 && b.egg_count < 4 && m >= p[11] {
        return Some(Slot::EggPiece);
    }
    let fish = if b.tank == 4 { Slot::Breeder } else { Slot::Guppy };
    if p[fish as usize] >= 0 && fish_count(b) < 8 && m >= p[fish as usize] + 100 {
        return Some(fish);
    }
    if p[2] >= 0 && b.food_level < 2 && m >= p[2] + 150 {
        return Some(Slot::FoodQuality);
    }
    None
}

fn is_over(b: &Board) -> bool {
    matches!(b.dialog, Some(Dialog::GameOver | Dialog::LastFishDied))
}

/// Auto-dismiss the board's hint/warning dialogs (the remaster shows hints
/// as non-modal lines); returns the inputs that start this tick.
fn dismiss(b: &Board) -> Vec<Input> {
    if b.dialog.is_some() && !is_over(b) { vec![Input::DismissDialog] } else { Vec::new() }
}

/// Mode 0 idle, 1 fed (shoot, collect, feed; no buys), 2 scripted (fed + buys).
/// Mirrors `run_level` in the remaster runner exactly. Mode 3 (Rust only) is
/// mode 2 with the guppy button revealed at tick 0, as the remaster has it.
fn run_level(tank: i32, level: i32, seed: u32, mode: u32, ticks: u32, trace: bool) -> Value {
    let mut b = new_board(tank, level, seed);
    if mode == 3 {
        b.shop.reveal(Slot::Guppy, false);
    }
    let (mut warn, mut spawns, mut money, mut alive, mut on_board) = (vec![], vec![], vec![], vec![], vec![]);
    let (mut coins_dropped, mut first_coin_t, mut kills, mut shots) = (0, -1i64, 0, 0);
    let mut buys = serde_json::Map::new();
    let (mut won, mut over) = (-1i64, -1i64);
    let mut n_dead = 0;
    let (mut aliens_t, mut rows) = (vec![], vec![]);
    let mut prev_cd = b.wave_countdown;
    let mut t = 0u32;
    while t < ticks {
        t += 1;
        let mut inputs = dismiss(&b);
        if !inputs.is_empty() {
            b.apply_inputs(&inputs);
            inputs.clear();
        }
        if mode > 0 {
            if let Some((x, y)) = shot_target(&b) {
                if t % 3 == 0 {
                    inputs.push(Input::Click { x, y });
                    shots += 1;
                }
            } else if t % 5 == 0 && first_coin(&b).is_some() {
                let (x, y) = first_coin(&b).unwrap();
                inputs.push(Input::Click { x, y });
            } else if t % 40 == 0 && let Some((fx, fy)) = first_fish(&b) {
                inputs.push(Input::Click { x: fx + 40, y: (fy - 30).max(80) });
            }
        }
        b.apply_inputs(&inputs);
        if mode >= 2 && t % 25 == 0 && b.dialog.is_none() && let Some(slot) = buy_choice(&b) {
            if let insaniquarium_sim::board::ClickResult::Bought(_) = b.purchase(slot) {
                *buys.entry((slot as usize).to_string()).or_insert(json!(0)) =
                    json!(buys.get(&(slot as usize).to_string()).and_then(Value::as_i64).unwrap_or(0) + 1);
            }
        }
        let (na, nb) = (b.aliens.len(), b.bilaterus.len());
        b.update();
        if b.wave_countdown == 275 && prev_cd != 275 {
            warn.push(t);
        }
        prev_cd = b.wave_countdown;
        if b.aliens.len() > na {
            for a in &b.aliens[na..] {
                spawns.push(json!([t, a.kind]));
            }
        }
        for _ in nb..b.bilaterus.len() {
            spawns.push(json!([t, 8]));
        }
        let new_coins = b.coins.iter().filter(|c| c.age == 1 && c.kind != 16 && c.kind != 20).count();
        if new_coins > 0 && first_coin_t < 0 {
            first_coin_t = i64::from(t);
        }
        coins_dropped += new_coins;
        if b.dead_aliens.len() > n_dead {
            kills += b.dead_aliens.len() - n_dead;
        }
        n_dead = b.dead_aliens.len();
        if t % BUCKET == 0 {
            money.push(b.money);
            alive.push(fish_count(&b));
            on_board.push(b.coins.len());
            aliens_t.push(b.aliens.len() + b.bilaterus.len());
        }
        if trace {
            let mut row = vec![i64::from(t), i64::from(b.money), fish_count(&b) as i64, b.coins.len() as i64,
                (b.aliens.len() + b.bilaterus.len()) as i64, i64::from(b.wave_countdown), b.foods.len() as i64, b.missiles.len() as i64];
            if let Some(a) = b.aliens.first() {
                row.extend([i64::from(a.kind), a.health as i64, i64::from(a.widget_x), i64::from(a.widget_y)]);
            } else if let Some(h) = b.bilaterus.iter().find_map(|bc| bc.head_a.as_ref()) {
                row.extend([8, h.hp as i64, h.x as i64, h.y as i64]);
            } else {
                row.extend([-1, -1, -1, -1]);
            }
            if let Some(f) = b.breeders.iter().chain(&b.guppies).chain(&b.carnivores).next() {
                row.extend([i64::from(f.hunger), i64::from(f.widget_x), i64::from(f.widget_y), i64::from(f.stage)]);
            }
            rows.push(row);
        }
        if b.level_complete {
            won = i64::from(t);
            break;
        }
        if is_over(&b) {
            over = i64::from(t);
            break;
        }
    }
    warn.truncate(6);
    spawns.truncate(8);
    json!({"warn": warn, "spawns": spawns, "money": money, "alive": alive, "coins_on_board": on_board,
        "aliens": aliens_t, "trace": rows, "coins_dropped": coins_dropped, "first_coin": first_coin_t, "won": won, "over": over, "kills": kills,
        "buys": buys, "end_money": b.money, "end_alive": fish_count(&b), "ticks": t, "shots": shots,
        "egg_pieces": b.egg_count})
}

// ------------------------------------------------------------------ tank 5

fn run_tank5(seed: u32, scripted: bool) -> Value {
    let mut b = new_board(5, 1, seed);
    let pets = |b: &Board| b.pets.len() + b.fish_pets.len();
    let init = json!({"money": b.money, "pets": pets(&b), "wave_countdown": b.wave_countdown,
        "wave_kind": b.wave_kind, "egg_pieces": b.egg_count});
    let (mut boss_tick, mut boss_hp0, mut boss_dead) = (-1i64, -1.0, -1i64);
    let (mut pet_t, mut aliens_t, mut hp_t) = (vec![], vec![], vec![]);
    let (mut won, mut over) = (-1i64, -1i64);
    let mut t = 0u32;
    while t < 6000 {
        t += 1;
        let mut inputs = dismiss(&b);
        if scripted && t % 3 == 0 && let Some((x, y)) = shot_target(&b) {
            inputs.push(Input::Click { x, y });
        }
        b.apply_inputs(&inputs);
        if scripted && t % 25 == 0 && b.dialog.is_none() && prices(&b)[11] >= 0 {
            b.purchase(Slot::EggPiece);
        }
        let had_boss = b.boss.is_some();
        b.update();
        if let Some(a) = &b.boss && boss_tick < 0 {
            boss_tick = i64::from(t);
            boss_hp0 = a.max_health;
        }
        if had_boss && b.boss.is_none() && boss_dead < 0 {
            boss_dead = i64::from(t);
        }
        if t % BUCKET == 0 {
            pet_t.push(pets(&b));
            aliens_t.push(b.aliens.len());
            hp_t.push(b.boss.as_ref().map_or(-1, |a| a.health as i64));
        }
        if b.level_complete {
            won = i64::from(t);
            break;
        }
        if is_over(&b) {
            over = i64::from(t);
            break;
        }
    }
    json!({"seed": seed, "scripted": scripted, "pets18": false, "init": init, "boss_tick": boss_tick, "boss_hp0": boss_hp0,
        "pets": pet_t, "aliens": aliens_t, "boss_hp": hp_t, "boss_dead": boss_dead, "won": won, "over": over,
        "ticks": t, "end_pets": pets(&b), "egg_pieces": b.egg_count})
}

// ------------------------------------------------------------------ comparison

#[derive(Clone, Copy, PartialEq)]
enum Status {
    Pass,
    Diff,
    /// A difference explained by a documented, intentional deviation.
    Known,
}

struct Report {
    out: String,
    counts: [usize; 3],
}

impl Report {
    fn row(&mut self, section: &str, name: &str, st: Status, detail: String) {
        let (i, label) = match st {
            Status::Pass => (0, "PASS"),
            Status::Diff => (1, "**DIFF**"),
            Status::Known => (2, "KNOWN"),
        };
        self.counts[i] += 1;
        let _ = writeln!(self.out, "| {section} | {name} | {label} | {detail} |");
    }
}

fn pass_if(ok: bool) -> Status {
    if ok { Status::Pass } else { Status::Diff }
}

fn med(mut v: Vec<f64>) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = v.len();
    if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 }
}

/// Compare medians over seeds; pushes a note, false when outside tolerance
/// (|a - b| <= max(abs, rel * max(|a|, |b|))). An outcome present in only a
/// few seeds on one side (<= max(2, n/8)) is not a difference by itself.
fn cmp_med(seeds: usize, name: &str, a: Vec<f64>, b: Vec<f64>, rel: f64, abs: f64, notes: &mut Vec<String>) -> bool {
    if a.is_empty() != b.is_empty() {
        let few = a.len().max(b.len()) <= (seeds / 8).max(2);
        notes.push(format!("{}{name}: in {} vs {} of {seeds} seeds", if few { "" } else { "**" }, a.len(), b.len()));
        return few;
    }
    if a.is_empty() {
        return true;
    }
    let (na, nb) = (a.len(), b.len());
    let (ma, mb) = (med(a), med(b));
    let good = (ma - mb).abs() <= abs.max(rel * ma.abs().max(mb.abs()));
    let n = if na == seeds && nb == seeds { String::new() } else { format!(" (n {na}/{nb})") };
    notes.push(format!("{}{name} {ma:.0}/{mb:.0}{n}", if good { "" } else { "**" }));
    good
}

fn first_diff(a: &Value, b: &Value) -> String {
    match (a, b) {
        (Value::Array(x), Value::Array(y)) => {
            for (i, (p, q)) in x.iter().zip(y).enumerate() {
                if p != q {
                    return format!("[{i}] remaster {p} vs rust {q}");
                }
            }
            format!("len remaster {} vs rust {}", x.len(), y.len())
        }
        _ => format!("remaster {a} vs rust {b}"),
    }
}

/// Behavioural comparison of one run mode over all seeds.
fn cmp_runs(ra: &[&Value], rb: &[&Value], mode_a: &str, mode_b: &str) -> (bool, Vec<String>) {
    let n = ra.len();
    let get = |runs: &[&Value], m: &str, k: &str| -> Vec<f64> { runs.iter().map(|x| x[m][k].as_f64().unwrap_or(f64::NAN)).collect() };
    let pos = |v: Vec<f64>| -> Vec<f64> { v.into_iter().filter(|x| *x >= 0.0).collect() };
    let mut notes = vec![];
    let mut ok = true;
    ok &= cmp_med(n, "over", pos(get(ra, mode_a, "over")), pos(get(rb, mode_b, "over")), 0.15, 60.0, &mut notes);
    ok &= cmp_med(n, "won", pos(get(ra, mode_a, "won")), pos(get(rb, mode_b, "won")), 0.25, 200.0, &mut notes);
    ok &= cmp_med(n, "coins", get(ra, mode_a, "coins_dropped"), get(rb, mode_b, "coins_dropped"), 0.3, 3.0, &mut notes);
    ok &= cmp_med(n, "1st coin", pos(get(ra, mode_a, "first_coin")), pos(get(rb, mode_b, "first_coin")), 0.15, 120.0, &mut notes);
    if mode_a != "idle" {
        let w = |runs: &[&Value], m: &str| -> Vec<f64> { runs.iter().filter_map(|x| x[m]["warn"][0].as_f64()).collect() };
        ok &= cmp_med(n, "1st warn", w(ra, mode_a), w(rb, mode_b), 0.0, 35.0, &mut notes);
        let s = |runs: &[&Value], m: &str| -> Vec<f64> { runs.iter().filter_map(|x| x[m]["spawns"][0][0].as_f64()).collect() };
        ok &= cmp_med(n, "1st alien", s(ra, mode_a), s(rb, mode_b), 0.0, 35.0, &mut notes);
        ok &= cmp_med(n, "kills", get(ra, mode_a, "kills"), get(rb, mode_b, "kills"), 0.4, 1.0, &mut notes);
        ok &= cmp_med(n, "end fish", get(ra, mode_a, "end_alive"), get(rb, mode_b, "end_alive"), 0.35, 2.0, &mut notes);
        let kinds = |runs: &[&Value], m: &str| -> std::collections::BTreeSet<i64> {
            runs.iter().flat_map(|x| x[m]["spawns"].as_array().unwrap().iter().map(|s| s[1].as_i64().unwrap())).collect()
        };
        let (ka, kb) = (kinds(ra, mode_a), kinds(rb, mode_b));
        if ka != kb {
            // A kind seen on one side only, in at most 2 seeds, is chance.
            let rare = ka.symmetric_difference(&kb).all(|k| {
                let c = |runs: &[&Value], m: &str| runs.iter().filter(|x| x[m]["spawns"].as_array().unwrap().iter().any(|s| s[1].as_i64() == Some(*k))).count();
                c(ra, mode_a) + c(rb, mode_b) <= 2
            });
            ok &= rare;
            notes.push(format!("{}alien kinds {ka:?}/{kb:?}", if rare { "" } else { "**" }));
        } else if !ka.is_empty() {
            notes.push(format!("kinds {ka:?}"));
        }
    }
    if mode_a == "scripted" {
        ok &= cmp_med(n, "end $", get(ra, mode_a, "end_money"), get(rb, mode_b, "end_money"), 0.5, 300.0, &mut notes);
        let wins = |runs: &[&Value], m: &str| runs.iter().filter(|x| x[m]["won"].as_i64().unwrap() >= 0).count();
        let (wa, wb) = (wins(ra, mode_a), wins(rb, mode_b));
        let good = wa.abs_diff(wb) <= (n / 4).max(1);
        ok &= good;
        notes.push(format!("{}wins {wa}/{wb}", if good { "" } else { "**" }));
    }
    (ok, notes)
}

fn compare(rem: &Value, rust: &Value) -> String {
    let mut r = Report { out: String::new(), counts: [0; 3] };
    let _ = writeln!(r.out, "| Section | Scenario | Result | Detail (remaster/rust) |\n|---|---|---|---|");
    let empty = vec![];
    let arr = |v: &Value| v.as_array().cloned().unwrap_or_default();
    // RNG
    for (a, b) in arr(&rem["rng"]).iter().zip(&arr(&rust["rng"])) {
        let ok = a["first"] == b["first"] && a["fnv5000"] == b["fnv5000"] && a["mods"] == b["mods"];
        r.row("exact: RNG", &format!("seed {}", a["seed"]), pass_if(ok),
            if ok { "16 outputs, FNV of 5000, 9 `% n` draws identical".into() } else { first_diff(&a["first"], &b["first"]) });
    }
    // Bonus
    for (a, b) in arr(&rem["bonus"]).iter().zip(&arr(&rust["bonus"])) {
        let ok = a["spawns"] == b["spawns"] && a["end_tick"] == b["end_tick"] && a["shells"] == b["shells"];
        let n = a["spawns"].as_array().map_or(0, Vec::len);
        let detail = if ok {
            format!("{n} spawns (tick, x, y, speed, kind), end tick {}, shells {}", a["end_tick"], a["shells"])
        } else {
            format!("spawns: {}; end tick {} vs {}; shells {} vs {}", first_diff(&a["spawns"], &b["spawns"]),
                a["end_tick"], b["end_tick"], a["shells"], b["shells"])
        };
        r.row("exact: bonus round", &format!("tank {} seed {}{}", a["tank"], a["seed"],
            if a["clicks"] == json!(true) { " clicking" } else { " no clicks" }), pass_if(ok), detail);
    }
    // VT store
    for (a, b) in arr(&rem["vt_store"]).iter().zip(&arr(&rust["vt_store"])) {
        let ok = a["slots"] == b["slots"];
        r.row("exact: VT store", &format!("seed {} day {} (upg {}, bd {}, sp {})", a["seed"], a["day"], a["upgrades"],
            a["backdrops"], a["special"]), pass_if(ok), if ok { "8 slots identical".into() } else { first_diff(&a["slots"], &b["slots"]) });
    }
    // Levels
    let random_kind = [(2, 5), (3, 2), (3, 5)];
    for (la, lb) in rem["levels"].as_array().unwrap_or(&empty).iter().zip(rust["levels"].as_array().unwrap_or(&empty)) {
        let (tank, level) = (la["tank"].as_i64().unwrap(), la["level"].as_i64().unwrap());
        let lv = format!("{tank}-{level}");
        let ra: Vec<&Value> = la["runs"].as_array().unwrap().iter().collect();
        let rb: Vec<&Value> = lb["runs"].as_array().unwrap().iter().collect();
        // init: seed-independent fields, first seed.
        let (ia, ib) = (&ra[0]["init"], &rb[0]["init"]);
        let mut bad = vec![];
        let mut known = vec![];
        for k in ["money", "counts", "prices", "prices_t1", "egg_price", "wave_countdown", "wave_kind", "egg_pieces",
            "food_cost", "laser", "food_capacity", "food_quality"] {
            if k == "wave_kind" {
                // 2-5, 3-2, 3-5 draw the kind: compare the set over seeds.
                let sa: std::collections::BTreeSet<String> = ra.iter().map(|x| x["init"]["wave_kind"].to_string()).collect();
                let sb: std::collections::BTreeSet<String> = rb.iter().map(|x| x["init"]["wave_kind"].to_string()).collect();
                if sa != sb {
                    bad.push(format!("wave_kind over seeds {sa:?} vs {sb:?}"));
                }
                continue;
            }
            if ia[k] != ib[k] {
                // The remaster unlocks the guppy button at tick 0; the original
                // (and Rust) reveal it at the first stage-up (shop-bar.md#reveal).
                let mut pa = ia[k].clone();
                if k.starts_with("prices") && pa[0] == json!(100) && ib[k][0] == json!(-1) {
                    pa[0] = json!(-1);
                    if pa == ib[k] {
                        known.push(format!("{k}[guppy] 100 vs -1"));
                        continue;
                    }
                }
                bad.push(format!("{k}: {} vs {}", ia[k], ib[k]));
            }
        }
        let st = if !bad.is_empty() { Status::Diff } else if !known.is_empty() { Status::Known } else { Status::Pass };
        r.row("init", &lv, st, if bad.is_empty() {
            let mut d = format!("money {}, fish {}, egg {}, wave kind {} in {}, shop {}", ia["money"], ia["counts"], ia["egg_price"],
                ia["wave_kind"], ia["wave_countdown"], ib["prices"]);
            if !known.is_empty() {
                d += &format!("; remaster has the guppy button from tick 0 ({})", known.join(", "));
            }
            d
        } else { bad.join("; ") });
        // fish starting stats (behavioural: ranges over seeds)
        let stat = |runs: &[&Value], k: &str| -> (i64, i64) {
            let v: Vec<i64> = runs.iter().flat_map(|x| x["init"]["fish"].as_array().unwrap().iter().map(|f| f[k].as_i64().unwrap())).collect();
            (*v.iter().min().unwrap_or(&0), *v.iter().max().unwrap_or(&0))
        };
        let mut fbad = vec![];
        let mut fnote = vec![];
        for k in ["hunger", "growth", "growth_needed", "drop_thr", "x", "y"] {
            let (a, b) = (stat(&ra, k), stat(&rb, k));
            // Positions are uniform draws (20..539, 105..369): only require the
            // ranges to overlap. Counters must agree within ~12%.
            let close = |p: i64, q: i64| (p - q).abs() <= 2 + (p.abs().max(q.abs()) / 8);
            let good = if k == "x" || k == "y" { a.0 <= b.1 && b.0 <= a.1 } else { close(a.0, b.0) && close(a.1, b.1) };
            if !good {
                fbad.push(format!("{k} {a:?} vs {b:?}"));
            } else {
                fnote.push(format!("{k} {}..{}", a.0, a.1));
            }
        }
        r.row("init fish stats", &lv, pass_if(fbad.is_empty()), if fbad.is_empty() { fnote.join(", ") } else { fbad.join("; ") });
        // behavioural runs; where the wave kind is drawn, only seeds whose first
        // wave is the same kind on both sides are compared (paired).
        let paired: Vec<usize> = (0..ra.len()).filter(|&i| {
            !random_kind.contains(&(tank, level)) || ra[i]["init"]["wave_kind"] == rb[i]["init"]["wave_kind"]
        }).collect();
        let pa: Vec<&Value> = paired.iter().map(|&i| ra[i]).collect();
        let pb: Vec<&Value> = paired.iter().map(|&i| rb[i]).collect();
        let pnote = if paired.len() == ra.len() { String::new() } else { format!("paired on first wave kind: {}/{} seeds; ", paired.len(), ra.len()) };
        for (mode_a, mode_b, label) in [("idle", "idle", "idle"), ("fed", "fed", "fed"), ("scripted", "scripted", "scripted"),
            ("scripted", "scripted_open", "scripted, Rust guppy button open")] {
            let (ok, notes) = cmp_runs(&pa, &pb, mode_a, mode_b);
            r.row(&format!("behaviour: {label}"), &lv, pass_if(ok), format!("{pnote}{}", notes.join(", ")));
        }
    }
    // Tank 5
    let t5a = arr(&rem["tank5"]);
    let t5b = arr(&rust["tank5"]);
    if !t5a.is_empty() {
        for want18 in [false, true] {
            let Some(i) = t5a.iter().position(|x| x["pets18"] == json!(want18)) else { continue };
            let (a, b) = (&t5a[i]["init"], &t5b[i]["init"]);
            let mut bad = vec![];
            for k in ["money", "pets", "wave_countdown", "wave_kind", "egg_pieces"] {
                if a[k] != b[k] {
                    bad.push(format!("{k}: {} vs {}", a[k], b[k]));
                }
            }
            let pets_only = bad.len() == 1 && bad[0].starts_with("pets");
            let st = if bad.is_empty() { Status::Pass } else if pets_only && !want18 { Status::Known } else { Status::Diff };
            r.row("init", if want18 { "5-1 (remaster cut to 18 pets)" } else { "5-1" }, st,
                if bad.is_empty() { format!("money {}, pets {}, boss countdown {}", a["money"], a["pets"], a["wave_countdown"]) } else { bad.join("; ") });
        }
        for scripted in [false, true] {
            for want18 in [false, true] {
                let idx: Vec<usize> = (0..t5a.len()).filter(|&i| t5a[i]["scripted"] == json!(scripted) && t5a[i]["pets18"] == json!(want18)).collect();
                if idx.is_empty() {
                    continue;
                }
                let mut notes = vec![];
                let mut ok = true;
                let exact_same = |k: &str| idx.iter().all(|&i| t5a[i][k].as_f64() == t5b[i][k].as_f64());
                for k in ["boss_tick", "boss_hp0"] {
                    let g = exact_same(k);
                    ok &= g;
                    notes.push(format!("{}{k} {}/{} (all seeds {})", if g { "" } else { "**" }, t5a[idx[0]][k], t5b[idx[0]][k], if g { "equal" } else { "differ" }));
                }
                let n = idx.len();
                let col = |src: &Vec<Value>, k: &str| -> Vec<f64> { idx.iter().map(|&i| src[i][k].as_f64().unwrap()).filter(|x| *x >= 0.0).collect() };
                ok &= cmp_med(n, "over", col(&t5a, "over"), col(&t5b, "over"), 0.25, 150.0, &mut notes);
                ok &= cmp_med(n, "boss dead", col(&t5a, "boss_dead"), col(&t5b, "boss_dead"), 0.25, 150.0, &mut notes);
                let hp = |src: &Vec<Value>| -> Vec<f64> { idx.iter().filter_map(|&i| src[i]["boss_hp"][0].as_f64()).filter(|x| *x >= 0.0).collect() };
                ok &= cmp_med(n, "boss hp@500", hp(&t5a), hp(&t5b), 0.05, 50.0, &mut notes);
                let p5 = |src: &Vec<Value>| -> Vec<f64> { idx.iter().filter_map(|&i| src[i]["pets"][0].as_f64()).collect() };
                ok &= cmp_med(n, "pets@500", p5(&t5a), p5(&t5b), 0.3, 2.0, &mut notes);
                let st = if ok { Status::Pass } else if !want18 { Status::Known } else { Status::Diff };
                r.row("behaviour: tank 5", &format!("{}, {} seeds{}", if scripted { "shooting Cyrax" } else { "idle" }, n,
                    if want18 { ", remaster cut to 18 pets" } else { ", remaster 23 pets" }), st, notes.join(", "));
            }
        }
    }
    let _ = writeln!(r.out, "\n**{} PASS, {} DIFF, {} KNOWN**", r.counts[0], r.counts[1], r.counts[2]);
    r.out
}
