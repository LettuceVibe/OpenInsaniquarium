//! t_20d_special_pets: Presto (T0757–T0793), music (T0794–T0803),
//! Brinkley (T0804–T0818), Stanley (T0819–T0827) and Walter (T0828–T0855).
//!
//! Presto's changes go through `Board::presto_change` and right-clicks
//! (`Input::RightClick`). Brinkley and Stanley run their own
//! `Fish::update_fish_pet` with a hand-built `PetCtx` plus the board's
//! handling of what they return ([`brink_tick`]); Walter runs through
//! `Fish::walter_click`, `Board::click` and `Board::update` (his glove's hits
//! are applied by the board).

use super::{brd, obj};
use crate::reg::{Reg, Skip, ev_types};
use insaniquarium_sim::Board;
use insaniquarium_sim::alien::Alien;
use insaniquarium_sim::board::Input;
use insaniquarium_sim::coin::Coin;
use insaniquarium_sim::fish::{Fish, FishKind};
use insaniquarium_sim::food::Food;
use insaniquarium_sim::guppycruncher::Guppycruncher;
use insaniquarium_sim::itchy::{MissileView, PetCtx, PetFishOut, WALTER};
use insaniquarium_sim::missile::Glove;
use insaniquarium_sim::presto::PRESTO;
use insaniquarium_sim::starcatcher::Starcatcher;
use serde_json::{Value, json};

/// The remaster's `_pet` placement: at rest, facing right, swim state 1
/// (and our swim-step timer at 0 so no swim step changes the speed).
fn still(f: &mut Fish) {
    (f.vx, f.vy, f.facing, f.mode, f.mode_timer) = (0.0, 0.0, 1.0, 1, 0);
}

/// Pet `id` added at (x, y), at rest; its index in `fish_pets`.
fn fish_pet(b: &mut Board, id: i32, x: i32, y: i32, presto: bool) -> usize {
    b.add_pet_at(id, Some((x, y)), presto);
    let i = b.fish_pets.len() - 1;
    still(&mut b.fish_pets[i]);
    i
}

/// A well-fed Starcatcher on the floor far from everything, so the board's
/// no-fish game over does not stop `Board::update` (pets alone don't count,
/// and our guppies off the tutorial starve at hunger 0). It has no remaster
/// counterpart, so it makes its draws from a stream of its own.
fn keep_alive(b: &mut Board) {
    let mut s = Starcatcher::bought(&mut sexy_core::rand::MtRand::new(0));
    (s.x, s.y, s.widget_x, s.widget_y) = (520.0, 359.0, 520, 359);
    (s.hunger, s.splash) = (1_000_000, 0);
    b.starcatchers.push(s);
}

fn ctx<'a>(
    aliens: &'a [Alien],
    foods: &'a [Food],
    balled: &'a [usize],
    missiles: &'a [MissileView],
) -> PetCtx<'a> {
    PetCtx {
        aliens,
        hungry: false,
        guppies: &[],
        coins: &[],
        foods,
        reveal_due: false,
        corpses: &[],
        brinkley: false,
        balled,
        missiles,
        heads: &[],
        remaster: true,
        level_ticks: 0,
    }
}

// ---- Presto

/// The Presto-flagged pet as the remaster's change test reports it.
fn presto_obs(b: &Board) -> Value {
    let seymours = b
        .fish_pets
        .iter()
        .filter(|f| f.kind == FishKind::Seymour)
        .count();
    if let Some(f) = b.fish_pets.iter().find(|f| f.presto) {
        let id = (0..=WALTER).find(|&id| b.pet_position(id) == Some((f.widget_x, f.widget_y)));
        let punches = if f.kind == FishKind::Walter {
            f.punches
        } else {
            -1
        };
        json!({"kind": "fpet", "pet": id, "xy": [f.widget_x, f.widget_y], "w": f.widget_w(),
            "div": f.divisor, "drop_thr": f.coin_interval, "seymour": seymours, "punches": punches})
    } else if let Some(p) = b.pets.iter().find(|p| p.presto) {
        json!({"kind": "pet", "pet": p.id, "xy": [p.widget_x, p.widget_y], "w": 80, "div": p.divisor,
            "drop_thr": -1, "seymour": seymours, "punches": -1})
    } else {
        Value::Null
    }
}

/// The id of the Presto-flagged pet.
fn presto_id(b: &Board) -> Option<i32> {
    presto_obs(b)["pet"].as_i64().map(|i| i as i32)
}

fn presto_recharge(b: &mut Board) -> Option<&mut i32> {
    if let Some(f) = b.fish_pets.iter_mut().find(|f| f.presto) {
        Some(&mut f.recharge)
    } else {
        b.pets
            .iter_mut()
            .find(|p| p.presto)
            .map(|p| &mut p.countdown_1ac)
    }
}

/// A board with Presto at (x, y).
fn presto_board(seed: u32, tank: i32, level: i32, x: i32, y: i32) -> Board {
    let mut b = brd(seed, tank, level);
    fish_pet(&mut b, PRESTO, x, y, true);
    b
}

/// After the first change, how many board ticks until a change to Vert (6)
/// goes through (the remaster's recharge test).
fn recharge_run(first: i32) -> Value {
    let mut b = presto_board(11, 1, 1, 200, 200);
    keep_alive(&mut b);
    b.presto_change(first);
    let mut ticks = 0;
    while ticks < 1000 {
        b.update();
        ticks += 1;
        b.presto_change(6);
        if presto_id(&b) == Some(6) {
            break;
        }
    }
    json!({"ticks": ticks, "now": presto_id(&b), "kind": presto_obs(&b)["kind"]})
}

// ---- Brinkley and Stanley

/// One Brinkley update and the board's handling of an eaten pellet
/// (`Board::update`'s fish-pet pass, minus the slurp sound's draw): the
/// pellet goes and every 3rd is a coin at his widget spot before the move.
fn brink_tick(b: &mut Board, f: &mut Fish, aliens: &[Alien]) -> bool {
    let (wx, wy) = (f.widget_x, f.widget_y);
    let out = f.update_fish_pet(ctx(aliens, &b.foods, &[], &[]), &mut b.rng);
    let Some(i) = out.eat else { return false };
    b.foods.remove(i);
    if let Some((x, y, kind)) = f.brinkley_ate_with(wx, wy, true) {
        b.coins.push(Coin::new(x, y, kind));
    }
    true
}

fn brinkley(b: &mut Board, x: i32, y: i32) -> Fish {
    let mut f = Fish::new_brinkley(x, y, &mut b.rng);
    still(&mut f);
    f
}

fn stanley(b: &mut Board, x: i32, y: i32) -> Fish {
    let mut f = Fish::new_stanley(x, y, &mut b.rng);
    still(&mut f);
    f
}

fn pellet(b: &mut Board, x: i32, y: i32) {
    let f = Food::new_pellet(x, y, 0, &mut b.rng);
    b.foods.push(f);
}

fn stan_tick(
    b: &mut Board,
    f: &mut Fish,
    aliens: &[Alien],
    balled: &[usize],
    ms: &[MissileView],
) -> PetFishOut {
    f.update_fish_pet(ctx(aliens, &[], balled, ms), &mut b.rng)
}

/// An alien missile as Stanley sees it, 5 ticks into its flight (launch
/// timer 10), aimed at a fish at (tx, ty).
fn missile_view(
    index: usize,
    kind: i32,
    x: i32,
    y: i32,
    target: Option<(i32, i32)>,
) -> MissileView {
    MissileView {
        index,
        kind,
        launch: 10,
        shot: false,
        bounced: false,
        widget_x: x,
        widget_y: y,
        target,
    }
}

// ---- Walter

fn walter(b: &mut Board) -> &mut Fish {
    b.fish_pets
        .iter_mut()
        .find(|f| f.kind == FishKind::Walter)
        .unwrap()
}

/// The remaster's `update_pet(b, walter)` / `_walter_update(b, walter)`: Walter's
/// update alone (`Board::update_fish_pet_only`); nothing else in the tank moves.
fn walter_tick(b: &mut Board) {
    let i = b
        .fish_pets
        .iter()
        .position(|f| f.kind == FishKind::Walter)
        .unwrap();
    b.update_fish_pet_only(i);
}

/// A board with Walter at (200, 200), at rest facing right.
fn walter_board(seed: u32, tank: i32, level: i32) -> Board {
    let mut b = brd(seed, tank, level);
    fish_pet(&mut b, WALTER, 200, 200, false);
    b
}

fn glove_obs(g: &Glove) -> Value {
    json!({"dir": if g.right { 1 } else { -1 }, "timer": g.life, "x": g.widget_x, "y": g.widget_y,
        "snd_cd": g.sound_cooldown})
}

/// Where a punch target lives.
#[derive(Clone, Copy)]
enum Tgt {
    Guppy(usize),
    Carnivore,
    Ultravore,
    Beetlemuncher,
    Breeder,
    FishPet(usize),
    /// A creature with no knock-back fields (Starcatcher, Guppycruncher,
    /// snail pet): our glove can't touch it.
    Untouchable,
}

fn target_fish(b: &Board, t: Tgt) -> Option<&Fish> {
    match t {
        Tgt::Guppy(i) => b.guppies.get(i),
        Tgt::Carnivore => b.carnivores.last(),
        Tgt::Ultravore => b.ultravores.last(),
        Tgt::Beetlemuncher => b.beetlemunchers.last(),
        Tgt::Breeder => b.breeders.last(),
        Tgt::FishPet(i) => b.fish_pets.get(i),
        Tgt::Untouchable => None,
    }
}

/// The remaster's `_punch_target(b, what, cx, cy)`: centred on (cx, cy), at
/// rest.
fn punch_target(b: &mut Board, what: &str, cx: i32, cy: i32) -> Tgt {
    let place = |f: &mut Fish| {
        // Amp's widget is 160 × 80.
        let (w, h) = (f.size().max(f.widget_w()), f.size());
        super::place_fish(f, f64::from(cx - w / 2), f64::from(cy - h / 2));
    };
    let push = |list: &mut Vec<Fish>, mut f: Fish| {
        place(&mut f);
        list.push(f);
    };
    match what {
        "guppy" => {
            b.add_guppy_at(0, 0);
            let g = b.guppies.last_mut().unwrap();
            g.stage = 1;
            place(g);
            Tgt::Guppy(b.guppies.len() - 1)
        }
        "carnivore" => {
            let f = Fish::new_carnivore(0, 0, &mut b.rng);
            push(&mut b.carnivores, f);
            Tgt::Carnivore
        }
        "ultravore" => {
            let f = Fish::new_ultravore(0, 0, &mut b.rng);
            push(&mut b.ultravores, f);
            Tgt::Ultravore
        }
        "beetlemuncher" => {
            // The remaster's `spawn_bought_gekko`: x and y, the fish, then
            // vy and the damp timer (4 draws around ours).
            b.rng.next_u31();
            b.rng.next_u31();
            let f = Fish::new_beetlemuncher(0, 0, &mut b.rng);
            b.rng.next_u31();
            b.rng.next_u31();
            push(&mut b.beetlemunchers, f);
            Tgt::Beetlemuncher
        }
        "breeder" => {
            let f = Fish::new_breeder(0, 0, &mut b.rng);
            push(&mut b.breeders, f);
            Tgt::Breeder
        }
        "starcatcher" => {
            let mut s = Starcatcher::bought(&mut b.rng);
            (s.x, s.y) = (f64::from(cx - 40), f64::from(cy - 40));
            (s.widget_x, s.widget_y) = (cx - 40, cy - 40);
            b.starcatchers.push(s);
            Tgt::Untouchable
        }
        "guppycruncher" => {
            let mut g = Guppycruncher::bought(&mut b.rng);
            (g.x, g.y) = (f64::from(cx - 40), f64::from(cy - 40));
            (g.widget_x, g.widget_y) = (cx - 40, cy - 40);
            b.guppycrunchers.push(g);
            Tgt::Untouchable
        }
        "snail" => {
            b.add_pet_at(0, Some((cx - 40, cy - 40)), false);
            Tgt::Untouchable
        }
        id => {
            let id: i32 = id.parse().unwrap();
            let i = fish_pet(b, id, 0, 0, false);
            place(&mut b.fish_pets[i]);
            Tgt::FishPet(i)
        }
    }
}

/// Punch right at a target centred at (260, 240) and update the board 30
/// ticks: whether it was knocked back, by how much (read after the tick, so
/// a pet updated after Walter has already had one step of drag), and its
/// coin-drop timer at the hit. "Changed" compares that timer with the same
/// tick of a twin board where Walter does not punch.
fn punch_run(what: &str) -> Value {
    let setup = |punch: bool| {
        let mut b = walter_board(3, 1, 3);
        keep_alive(&mut b);
        let t = punch_target(&mut b, what, 260, 240);
        if punch {
            walter(&mut b).walter_click(false);
            walter(&mut b).eat_timer = 0;
        }
        (b, t)
    };
    let (mut b, t) = setup(true);
    let (mut twin, _) = setup(false);
    let (mut punched, mut imp, mut gap, mut changed) = (false, 0.0, Value::Null, false);
    for _ in 0..30 {
        walter_tick(&mut b);
        walter_tick(&mut twin);
        if punched {
            continue;
        }
        if let Some(f) = target_fish(&b, t)
            && f.push_timer > 0
        {
            punched = true;
            imp = f.push.abs();
            gap = json!(f.coin_interval - f.coin_timer);
            changed = target_fish(&twin, t).is_some_and(|g| g.coin_timer != f.coin_timer);
        }
    }
    // The remaster reads a fish pet's drop gap whether it was hit or not.
    if !punched
        && what.parse::<i32>().is_ok()
        && let Some(f) = target_fish(&b, t)
    {
        gap = json!(f.coin_interval - f.coin_timer);
    }
    json!({"punched": punched, "imp_val": imp, "ticks_to_next_drop": gap, "drop_cnt_changed": changed})
}

/// Glove reach: the first glove tick that knocks back a guppy centred
/// `d` px out in front.
fn reach(right: bool) -> Value {
    let mut out = Vec::new();
    for d in [0, 30, 60, 110] {
        let mut b = walter_board(1, 1, 3);
        let cx = if right { 260 + d } else { 220 - d };
        let t = punch_target(&mut b, "guppy", cx, 240);
        walter(&mut b).facing = if right { 1.0 } else { -1.0 };
        walter(&mut b).walter_click(false);
        walter(&mut b).eat_timer = 0;
        let mut first = -1;
        let mut away = false;
        for i in 0..30 {
            walter_tick(&mut b);
            if let Some(g) = target_fish(&b, t)
                && first < 0
                && g.push_timer > 0
            {
                first = i + 1;
                away = g.push * if right { 1.0 } else { -1.0 } > 0.0;
            }
        }
        out.push((d, json!([first, away, i32::from(first > 0)])));
    }
    obj(out)
}

pub fn register(r: &mut Reg) {
    // ---- Presto
    // "Found" = a right-click there opens the PRESTO CHANGE-O dialog.
    r.run(757, || {
        let mut res = Vec::new();
        for (x, y) in [
            (100, 100),
            (179, 179),
            (180, 100),
            (100, 180),
            (99, 150),
            (150, 99),
        ] {
            let mut b = brd(1, 1, 1);
            // remaster: the menu (our proxy for "found") needs a pet to
            // offer (C43).
            b.owned[2] = true;
            fish_pet(&mut b, 2, 100, 100, false);
            fish_pet(&mut b, PRESTO, 100, 100, true);
            b.step(&[Input::RightClick { x, y }]);
            res.push(b.pet_dialog.is_some());
        }
        json!(res)
    });
    // Found = the right-click reaches the changed pet (it is recharging,
    // so it answers "Recharging...").
    r.run(758, || {
        let mut b = presto_board(1, 1, 1, 100, 100);
        b.owned[6] = true; // the menu needs a pet to offer (C43)
        b.presto_change(6);
        b.step(&[Input::RightClick { x: 120, y: 120 }]);
        let found = b.pet_dialog.is_some() || !b.pearls.is_empty();
        let o = presto_obs(&b);
        json!({"found_pet": if found { o["pet"].clone() } else { Value::Null },
            "presto_src": b.fish_pets.iter().any(|f| f.presto) || b.pets.iter().any(|p| p.presto)})
    });
    for id in (0..=23).filter(|&i| i != PRESTO) {
        r.run((759 + id - i32::from(id > PRESTO)) as u32, move || {
            let mut b = presto_board(11, 1, 1, 200, 200);
            let p = b.fish_pets.last_mut().unwrap();
            (p.vx, p.vy) = (1.5, -0.25);
            b.presto_change(id);
            presto_obs(&b)
        });
    }
    r.skip_range(782, 786, Skip::RemasterOnly, "tank-6 pets (ids 24–28)");
    // A Presto not in the tank has no counterpart (our change acts on the
    // tank's Presto pet).
    r.partial(787, || {
        let mut b = presto_board(1, 1, 1, 200, 200);
        b.presto_change(PRESTO);
        json!({"pets": b.pets.len() + b.fish_pets.len(), "events": ev_types(&b.events)})
    });
    r.run(788, || recharge_run(2));
    r.run(789, || recharge_run(0));
    r.partial(790, || {
        let mut b = presto_board(11, 5, 1, 200, 200);
        b.presto_change(2);
        for _ in 0..400 {
            b.update();
        }
        b.events.clear();
        b.presto_change(6);
        let cd = presto_recharge(&mut b).map(|c| *c);
        json!({"morph_cd": cd, "still_same": presto_id(&b) == Some(2), "events": ev_types(&b.events)})
    });
    r.run(791, || {
        let mut b = presto_board(1, 1, 1, 200, 200);
        b.presto_change(WALTER);
        let w = walter(&mut b);
        json!([w.punches, w.tired, w.tired == 0])
    });
    r.skip(792, Skip::RemasterOnly, "tank-6 pets holding food");
    r.run(793, || {
        let mut b = presto_board(1, 1, 1, 200, 200);
        keep_alive(&mut b);
        b.presto_change(10);
        *presto_recharge(&mut b).unwrap() = 0;
        b.presto_change(9);
        let a = Alien::new(300, 150, 1, &mut b.rng);
        b.aliens.push(a);
        b.has_aliens = true;
        b.update();
        *presto_recharge(&mut b).unwrap() = 0;
        b.presto_change(2);
        b.aliens.clear();
        // The remaster's `seymour` count: live Seymours plus those left.
        let seymours = b.fish_pets.iter().filter(|f| f.kind == FishKind::Seymour).count()
            + b.seymour_left as usize;
        json!({"seymour_after_leaving": seymours, "shelter_after_leaving": i32::from(b.shelter.is_some())})
    });

    // ---- Music
    r.skip_range(
        794,
        803,
        Skip::NoEquivalent,
        "music_state is a remaster helper; our board emits music cues (Board::music) from the wave countdown and boss instead",
    );

    // ---- Brinkley
    r.run(804, || {
        let mut xs = Vec::new();
        for off in [40, 26, 22, 20, 18, 14, 0] {
            let mut b = brd(1, 1, 1);
            let mut f = brinkley(&mut b, 300 + off - 40, 100);
            pellet(&mut b, 300, 320);
            f.mode_timer = 5;
            brink_tick(&mut b, &mut f, &[]);
            xs.push((off, json!(f.vx)));
        }
        let mut ys = Vec::new();
        for off in [30, 23, 20, 17, 5] {
            let mut b = brd(1, 1, 1);
            let mut f = brinkley(&mut b, 20, 200 + off - 40);
            pellet(&mut b, 420, 200);
            f.mode_timer = 5;
            brink_tick(&mut b, &mut f, &[]);
            ys.push((off, json!(f.vy)));
        }
        json!({"x": obj(xs), "y": obj(ys)})
    });
    r.skip(
        805,
        Skip::NoEquivalent,
        "_brinkley_seek's return is internal; Brinkley not eating without food is T0816, T0818",
    );
    for (n, count) in (806..=815).zip([1, 2, 3, 6, 15, 30, 45, 90, 135, 270]) {
        r.run(n, move || {
            let mut b = brd(1, 1, 1);
            let mut f = brinkley(&mut b, 200, 200);
            f.count_240 = count - 1;
            pellet(&mut b, 220, 220);
            brink_tick(&mut b, &mut f, &[]);
            let coins: Vec<Value> = b
                .coins
                .iter()
                .map(|c| json!([c.kind, c.widget_x, c.widget_y]))
                .collect();
            json!({"coins": coins, "value": b.coins.first().map_or(0, |c| c.value())})
        });
    }
    r.run(816, || {
        let mut b = brd(1, 1, 1);
        let mut f = brinkley(&mut b, 200, 200);
        pellet(&mut b, 240, 220);
        brink_tick(&mut b, &mut f, &[]);
        json!({"food": b.foods.len(), "food_count": f.count_240})
    });
    r.run(817, || {
        let mut b = brd(5, 1, 1);
        let mut f = brinkley(&mut b, 200, 200);
        let mut meals = Vec::new();
        for i in 0..400 {
            if b.foods.is_empty() {
                pellet(&mut b, 0, 0);
            }
            let fd = &mut b.foods[0];
            (fd.widget_x, fd.widget_y) = (f.widget_x + 20, f.widget_y + 20);
            (fd.x, fd.y) = (f64::from(fd.widget_x), f64::from(fd.widget_y));
            if brink_tick(&mut b, &mut f, &[]) {
                meals.push(i + 1);
            }
        }
        let kinds: Vec<i32> = b.coins.iter().map(|c| c.kind).collect();
        json!({"meal_ticks": meals, "coin_kinds": kinds, "food_count": f.count_240})
    });
    r.run(818, || {
        let mut b = brd(5, 1, 1);
        let mut f = brinkley(&mut b, 200, 200);
        let aliens = [Alien::new(300, 150, 1, &mut b.rng)];
        pellet(&mut b, 220, 220);
        brink_tick(&mut b, &mut f, &aliens);
        let with_alien = b.foods.len();
        let fd = &mut b.foods[0];
        (fd.widget_x, fd.widget_y) = (f.widget_x + 20, f.widget_y + 20);
        (fd.x, fd.y) = (f64::from(fd.widget_x), f64::from(fd.widget_y));
        brink_tick(&mut b, &mut f, &[]);
        json!({"with_alien": with_alien, "after": b.foods.len()})
    });

    // ---- Stanley
    // His target pick is internal: the alien his ball goes to on a firing
    // tick, with the earlier balls' aliens marked.
    r.run(819, || {
        let mut b = brd(1, 1, 3);
        let aliens = [
            Alien::new(100, 100, 1, &mut b.rng),
            Alien::new(300, 100, 3, &mut b.rng),
        ];
        let f = stanley(&mut b, 200, 200);
        let mut fire = |balled: &[usize]| {
            let mut s = f.clone();
            s.coin_timer = s.coin_interval;
            stan_tick(&mut b, &mut s, &aliens, balled, &[])
                .ball
                .map(|(_, _, t)| aliens[t].kind)
        };
        let (t1, t2, t3) = (fire(&[]), fire(&[0]), fire(&[0, 1]));
        json!({"first": t1, "second": t2, "third_is_null": t3.is_none()})
    });
    // Stanley on the board, its update alone (`update_fish_pet_only`): the
    // board makes his balls.
    r.run(820, || {
        let mut b = brd(5, 1, 3);
        let mut f = stanley(&mut b, 200, 200);
        (f.facing, f.mode) = (1.0, 1);
        b.fish_pets.push(f);
        b.aliens.push(Alien::new(400, 120, 1, &mut b.rng));
        b.has_aliens = true;
        let mut armed = -1;
        let mut shots = Vec::new();
        for i in 0..320 {
            if i == 150 {
                let a = Alien::new(100, 120, 3, &mut b.rng);
                b.aliens.push(a);
            }
            let n0 = b.missiles.len();
            b.update_fish_pet_only(0);
            if armed < 0 && b.fish_pets[0].grow == 10 {
                armed = i + 1;
            }
            if b.missiles.len() > n0 {
                let m = b.missiles.last().unwrap();
                let t = m.target.map(|t| b.aliens[t].kind);
                shots.push(json!([i + 1, m.kind, t, m.size(), m.divisor]));
            }
        }
        let snd = crate::reg::events_json(&b.events)
            .iter()
            .filter(|e| e["type"] == "snd_grow")
            .count();
        json!({"armed_tick": armed, "shot_cd": b.fish_pets[0].timer_23c, "shots": shots, "snd": snd})
    });
    r.run(821, || {
        let mut out = Vec::new();
        for vx in [1.0, 0.0, -1.0] {
            let mut b = brd(5, 1, 3);
            let mut f = stanley(&mut b, 200, 200);
            let aliens = [Alien::new(400, 120, 1, &mut b.rng)];
            f.vx = vx;
            f.coin_timer = 100;
            let (wx, wy) = (f.widget_x, f.widget_y);
            let o = stan_tick(&mut b, &mut f, &aliens, &[], &[]);
            let v = o
                .ball
                .map(|(x, y, _)| json!([x - wx, y - wy, f.eat_timer, f.timer_23c, f.coin_timer]));
            out.push((format!("{vx:?}"), json!(v)));
        }
        obj(out)
    });
    r.run(822, || {
        let mut b = brd(5, 1, 3);
        let mut f = stanley(&mut b, 200, 200);
        f.grow = 4;
        let mut morphs = Vec::new();
        for _ in 0..6 {
            stan_tick(&mut b, &mut f, &[], &[], &[]);
            morphs.push(f.grow);
        }
        f.coin_timer = 100;
        // `_stanley_fire` alone: no calm-tick idle count (C34).
        f.update_stanley_only(ctx(&[], &[], &[], &[]), &mut b.rng);
        json!({"morphs": morphs, "drop_cnt": f.coin_timer, "shot_cd": f.timer_23c, "eat": f.eat_timer})
    });
    r.skip_range(
        823,
        824,
        Skip::NoEquivalent,
        "_stanley_intercept's pull and rest roll are made by the board's pet pass on its live missiles; the pick is T0825, T0826",
    );
    // Our pick has no "locked-on" flag: homing = kind 1, plain = kind 0.
    r.run(825, || {
        let orders: [(&str, &[(i32, bool)]); 5] = [
            ("plain,homing", &[(0, false), (1, false)]),
            ("homing,plain", &[(1, false), (0, false)]),
            ("homing,locked", &[(1, false), (1, true)]),
            ("locked,homing,plain", &[(1, true), (1, false), (0, false)]),
            ("plain,locked", &[(0, false), (1, true)]),
        ];
        let mut res = Vec::new();
        for (key, specs) in orders {
            let mut b = brd(5, 1, 3);
            let mut f = stanley(&mut b, 300, 200);
            let mut ms = Vec::new();
            let mut x = 100;
            for (i, &(kind, locked)) in specs.iter().enumerate() {
                let gx = x + if kind == 0 { 10 } else { 200 };
                let mut m = missile_view(i, kind, x, 300, Some((gx, 300)));
                m.bounced = locked;
                ms.push(m);
                x += 20;
            }
            let pick = f.stanley_intercept(&ctx(&[], &[], &[], &ms));
            res.push((key.to_string(), json!(pick.map_or(-1, |i| i as i32))));
        }
        let mut b = brd(5, 1, 3);
        let mut f = stanley(&mut b, 300, 200);
        let ms = [
            missile_view(0, 0, 100, 100, Some((400, 300))),
            missile_view(1, 0, 100, 100, Some((150, 120))),
        ];
        let pick = f.stanley_intercept(&ctx(&[], &[], &[], &ms));
        let ages = [i32::from(pick == Some(0)), i32::from(pick == Some(1))];
        res.push(("two_plain_nearest_victim".to_string(), json!(ages)));
        obj(res)
    });
    r.run(826, || {
        let mut b = brd(5, 1, 3);
        let mut f = stanley(&mut b, 300, 200);
        let g = Some((500, 300));
        let mut fresh = missile_view(0, 0, 100, 100, g);
        fresh.launch = 15;
        let mut caught = missile_view(1, 1, 100, 100, g);
        caught.shot = true;
        let own = missile_view(2, 2, 100, 100, Some((300, 150)));
        let lost = missile_view(3, 0, 100, 100, None);
        let mut ms = vec![fresh, caught, own, lost];
        f.stanley_intercept(&ctx(&[], &[], &[], &ms));
        let cd0 = f.timer_23c;
        ms.push(missile_view(4, 0, 100, 100, g));
        f.timer_23c = 1;
        f.stanley_intercept(&ctx(&[], &[], &[], &ms));
        json!({"shot_cd": [cd0, f.timer_23c], "eat": f.eat_timer})
    });
    r.skip(
        827,
        Skip::NoEquivalent,
        "the shoot-down's missile timeline is the board's (live alien missiles); Stanley's pick is T0825, T0826",
    );

    // ---- Walter
    r.skip(
        828,
        Skip::NoEquivalent,
        "walter_faces_right is a remaster helper; our punch picks the side in walter_click (T0829–T0831)",
    );
    for (n, right) in [(829, true), (830, false)] {
        r.run(n, move || {
            let mut b = walter_board(1, 1, 3);
            let w = walter(&mut b);
            w.facing = if right { 1.0 } else { -1.0 };
            w.walter_click(false);
            json!({"glove": w.glove.as_ref().map(glove_obs), "punches": w.punches})
        });
    }
    r.run(831, || {
        let mut out = Vec::new();
        for vx in [0.7, -0.7] {
            let mut b = walter_board(1, 1, 3);
            walter(&mut b).vx = vx;
            // (300, 240) is off him; (240, 240) on him.
            b.click(300, 240);
            b.click(240, 240);
            let dir = walter(&mut b)
                .glove
                .as_ref()
                .map(|g| if g.right { 1 } else { -1 });
            out.push((format!("{vx:?}"), json!(dir)));
        }
        obj(out)
    });
    r.run(832, || {
        let mut out = Vec::new();
        for what in ["eat", "turn", "cool", "glove"] {
            let mut b = walter_board(1, 1, 3);
            let w = walter(&mut b);
            match what {
                "eat" => w.eat_timer = 5,
                "turn" => w.turn_timer = 3,
                "cool" => w.tired = 10,
                _ => {
                    let mut g = Glove::new(true);
                    g.life = 3;
                    w.glove = Some(g);
                }
            }
            let punched = w.walter_click(false);
            out.push((what, json!([w.punches, i32::from(punched)])));
        }
        obj(out)
    });
    r.run(833, || {
        let mut b = walter_board(1, 1, 3);
        let w = walter(&mut b);
        let mut log = Vec::new();
        for _ in 0..5 {
            (w.eat_timer, w.glove, w.mode) = (0, None, 3);
            w.walter_click(false);
            log.push(json!([w.punches, w.tired, w.tired == 0]));
        }
        json!(log)
    });
    // On tank 5 a click goes to the final battle's click handling.
    r.run(834, || {
        let mut b = walter_board(1, 5, 1);
        let mut punches = 0;
        for _ in 0..8 {
            let w = walter(&mut b);
            (w.eat_timer, w.glove) = (0, None);
            b.click(240, 240);
            punches += i32::from(walter(&mut b).glove.is_some());
        }
        let w = walter(&mut b);
        json!([w.punches, w.tired, punches])
    });
    r.run(835, || {
        let mut b = walter_board(1, 1, 3);
        keep_alive(&mut b);
        let w = walter(&mut b);
        w.tired = 3;
        let mut g = Glove::new(true);
        g.life = 2;
        w.glove = Some(g);
        let mut log = Vec::new();
        for _ in 0..4 {
            b.update();
            let w = walter(&mut b);
            log.push(json!([w.tired, w.tired == 0, w.glove.is_some()]));
        }
        json!(log)
    });
    r.run(836, || {
        let mut b = walter_board(1, 1, 3);
        keep_alive(&mut b);
        walter(&mut b).walter_click(false);
        b.update();
        let wait = walter(&mut b).glove.as_ref().map(|g| g.life);
        let w = walter(&mut b);
        w.eat_timer = 35;
        super::place_fish(w, 250.0, 220.0);
        b.update();
        json!({"waiting_timer": wait, "glove": walter(&mut b).glove.as_ref().map(glove_obs)})
    });
    r.run(837, || reach(true));
    r.run(838, || reach(false));
    let targets = [
        "guppy",
        "carnivore",
        "ultravore",
        "beetlemuncher",
        "breeder",
        "starcatcher",
    ]
    .into_iter()
    .chain(["guppycruncher", "snail", "2", "3", "6", "11", "16", "21"]);
    for (n, what) in (839..=852).zip(targets) {
        r.run(n, move || punch_run(what));
    }
    r.skip(
        853,
        Skip::NoEquivalent,
        "the glove's skip of flying / dead fish is inside the board's glove pass, whose fish keep updating; knock-back is T0837–T0852",
    );
    r.run(854, || {
        let mut b = walter_board(9, 1, 3);
        keep_alive(&mut b);
        let t = punch_target(&mut b, "guppy", 270, 240);
        let (mut punch_ticks, mut hit_tick, mut slept, mut woke) = (Vec::new(), -1, -1, -1);
        let mut hits = 0;
        let mut last_push = 0;
        for i in 0..1500 {
            if slept < 0 {
                let w = walter(&mut b);
                if w.walter_click(false) {
                    punch_ticks.push(i);
                }
                if w.tired > 0 {
                    slept = i;
                }
            }
            walter_tick(&mut b);
            if let Some(g) = target_fish(&b, t) {
                if g.push_timer > last_push {
                    hits += 1;
                    if hit_tick < 0 {
                        hit_tick = i + 1;
                    }
                }
                last_push = g.push_timer;
            }
            if slept >= 0 && walter(&mut b).tired == 0 {
                woke = i + 1;
                break;
            }
        }
        json!({"punch_ticks": punch_ticks, "hit_tick": hit_tick, "slept": slept, "woke": woke,
            "glove_hits": hits})
    });
    r.run(855, || {
        let mut b = walter_board(9, 5, 1);
        let mut punches = i32::from(walter(&mut b).walter_click(true));
        for _ in 0..300 {
            walter_tick(&mut b);
        }
        let w = walter(&mut b);
        let stuck = w.glove.is_some();
        let timer = w.glove.as_ref().map_or(-1, |g| g.life);
        punches += i32::from(w.walter_click(true));
        json!({"glove_still_out": stuck, "glove_timer": timer, "punch_events": punches,
            "eat": walter(&mut b).eat_timer})
    });
}
