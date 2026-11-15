//! t_10d_coins_input: coins, money, mouse input, bonus round, board update.

use super::*;
use crate::reg::{Reg, Skip, ev_counts, ev_types, events_json};
use insaniquarium_sim::alien::Alien;
use insaniquarium_sim::board::{ClickResult, Dialog, Input};
use insaniquarium_sim::bonus_round::{BonusRound, shells_for};
use insaniquarium_sim::coin::CoinStep;
use serde_json::{Map, Value, json};

/// Update a coin until it leaves (max `cap` ticks): (ticks, banked value).
fn run_coin(c: &mut Coin, long_rest: bool, seymour: bool, cap: u32) -> (u32, Option<i32>) {
    let mut n = 0;
    while n < cap {
        n += 1;
        match c.update_with(long_rest, seymour) {
            CoinStep::Keep => {}
            CoinStep::Bank(v) => return (n, Some(v)),
            _ => return (n, None),
        }
    }
    (n, None)
}

fn is_over(b: &Board) -> bool {
    matches!(b.dialog, Some(Dialog::GameOver | Dialog::LastFishDied))
}

fn with_alien(seed: u64, kind: i32) -> Board {
    let mut b = quiet(seed, 1, 2);
    board_guppy(&mut b, 100, 300, 0, 5000);
    let a = Alien::new(300, 150, kind, &mut b.rng);
    b.aliens.push(a);
    b.has_aliens = true;
    b
}

/// The bonus round from `start_level(77, tank, 6)`; `collect` clicks every
/// shell as soon as it is on screen.
fn bonus(tank: i32, collect: bool) -> Value {
    let mut b = BonusRound::new(tank, rng(77));
    b.rules = crate::reg::RULES;
    let (mut n, mut first, mut last, mut spawned) = (0, -1i64, -1i64, 0);
    let mut by_kind: Map<String, Value> = Map::new();
    while !b.won && n < 5000 {
        b.step();
        n += 1;
        if b.last_spawn == b.tick {
            // New shells are the only ones not yet animated, near the top.
            spawned += b
                .coins
                .iter()
                .filter(|c| c.anim == 0 && !c.collected && c.y < 60.0)
                .count();
            last = i64::from(n);
            if first < 0 {
                first = i64::from(n);
            }
        }
        if collect {
            // The remaster test calls `collect_coin` on every open coin in
            // list order (no click hit test).
            for i in 0..b.coins.len() {
                if !b.coins[i].collected {
                    let k = b.coins[i].kind;
                    let e = by_kind.entry(k.to_string()).or_insert(json!(0));
                    *e = json!(e.as_i64().unwrap() + 1);
                    b.collect(i);
                }
            }
        }
    }
    let events = events_json(&b.events);
    if collect {
        // The remaster test drops the "coin" records of its own collecting.
        let events: Vec<Value> = events.into_iter().filter(|e| e["type"] != "coin").collect();
        json!({"end_tick": n, "shells": b.shells, "spawned_by_kind": by_kind, "events": events})
    } else {
        json!({"end_tick": n, "first_shell_tick": first, "last_shell_tick": last, "shells_spawned": spawned,
               "events": events})
    }
}

/// The remaster's 900-tick script: feed every 30 ticks, shoot the first alien
/// every 4, take resting coins (by clicking them; hover-collect is remaster
/// only). Our board's hint dialogs are dismissed as soon as they allow it.
fn script(tank: i32, stage: i32) -> Value {
    let seed = 100 + tank as u64 * 10 + stage as u64;
    let mut b = level(seed, tank, stage);
    b.wave_countdown = 500;
    let mut ev = Vec::new();
    // Every 300 ticks. The remaster's `digest` (an md5 of the Godot board
    // dictionary's JSON) has no counterpart and is left out.
    let mut marks = Vec::new();
    for i in 0..900 {
        if b.dialog.is_some() && !is_over(&b) {
            b.apply_inputs(&[Input::DismissDialog]);
        }
        b.update();
        if b.level_complete || is_over(&b) {
            break;
        }
        let mut clicks = Vec::new();
        // As the remaster script: the feed click also runs on the other
        // ticks while an alien is in (where it fires the laser).
        if let Some(a) = b.aliens.first().filter(|_| i % 4 == 0) {
            clicks.push((a.widget_x + a.size() / 2, a.widget_y + a.size() / 2));
        } else if i % 30 == 0 {
            let fish: Vec<&Fish> = b.breeders.iter().chain(&b.guppies).collect();
            if !fish.is_empty() {
                let f = fish[(i / 30) % fish.len()];
                clicks.push((
                    (f.widget_x + 40).clamp(40, 580),
                    (f.widget_y - 20).clamp(70, 390),
                ));
            }
        }
        for c in b.coins.iter().filter(|c| !c.collected && c.floor_time > 0) {
            clicks.push((c.widget_x + 5, c.widget_y + 5));
        }
        // The remaster script presses the board itself (`mouse_down`),
        // below the view's menu-bar rule (y > 75).
        b.apply_inputs(&[]);
        for (x, y) in clicks {
            b.click(x, y);
            b.stamp_new();
        }
        ev.append(&mut b.take_events());
        if i % 300 == 299 {
            marks.push(json!({"tick": b.tick, "money": b.money, "fish": all_fish(&b), "food": b.foods.len(),
                "coins": b.coins.len(), "aliens": b.aliens.len(), "draws": draws(seed, &b.rng)}));
        }
    }
    ev.append(&mut b.take_events());
    json!({"won": b.level_complete, "over": is_over(&b), "wave_count": b.waves, "events": ev_counts(&ev),
        "earned": b.remaster_state.earned, "marks": marks})
}

pub fn register(r: &mut Reg) {
    // ---- coins
    r.run(446, || {
        // `add_coin` on a new board: the coin and its id (`stamp_new`).
        let mut b = empty(7, 1, 2);
        b.coins.push(Coin::new(100, 200, 3));
        b.stamp_new();
        assert_eq!(b.next_id(), 2);
        let c = &b.coins[0];
        json!({"collected": c.collected, "expire": c.expire, "floor_t": c.floor_time, "ix": c.widget_x, "iy": c.widget_y,
            "kind": c.kind, "x": c.x, "y": c.y, "id": c.seq, "w": Coin::SIZE, "h": Coin::SIZE, "landed": c.landed(),
            "t16c": c.anim, "t170": c.age})
    });
    r.skip(467, Skip::RemasterOnly, "coin kind 21 is the tank-6 pearl cluster");
    for kind in 1..=20 {
        r.run(446 + kind as u32, move || {
            // The pickup sound is the "coin" record's `snd`.
            let snd = |ev: &[insaniquarium_sim::event::Event]| {
                events_json(ev)
                    .into_iter()
                    .find(|e| e["type"] == "coin")
                    .map_or(Value::Null, |e| e["snd"].clone())
            };
            let mut b = quiet(5, 1, 2);
            b.coins.push(Coin::new(100, 200, kind));
            let res = b.click(110, 210);
            assert_eq!(res, ClickResult::CoinCollected);
            // A Virtual Tank board (`mode` "virtual").
            let mut v = quiet(5, 1, 2);
            v.virtual_mode = true;
            v.coins.push(Coin::new(100, 200, kind));
            v.click(110, 210);
            // A bonus-round board: the round's own collect.
            let mut br = BonusRound::new(1, rng(5));
            br.rules = crate::reg::RULES;
            br.coins.push(insaniquarium_sim::bonus_round::BonusCoin {
                x: 100.0,
                y: 200.0,
                ix: 100,
                iy: 200,
                kind,
                vy: 0.0,
                collected: false,
                expire: 0,
                anim: 0,
            });
            br.collect(0);
            let c = Coin::new(100, 200, kind);
            json!({"value": b.coin_value(&c), "virtual_value": v.coin_value(&c), "shells": shells_for(kind),
                "sound": snd(&b.events), "virtual_sound": snd(&v.events), "bonus_sound": snd(&br.events),
                "draws": draws(5, &b.rng)})
        });
    }
    r.skip(468, Skip::NoEquivalent, "pickup sound names are presentation (Sound::points variant from one draw, counted in T0447)");
    r.skip(
        469,
        Skip::NoEquivalent,
        "the event list; a collected coin no longer takes clicks (Board::click), covered by T0501",
    );
    r.skip(470, Skip::NoEquivalent, "sample throttling (sample_ready) is presentation; the RNG draw it gates is counted in T0447-T0467");
    r.skip(471, Skip::NoEquivalent, "Niko's pearl_taken flag is set for every Niko (no coin owner); covered by the Niko tests (t_30)");
    for (n, tutorial, seymour) in [(472, false, false), (473, true, false), (474, false, true)] {
        r.run(n, move || {
            let mut c = Coin::new(100, 100, 1);
            assert_eq!(c.ticks_left(tutorial, seymour), None);
            let (mut k, mut landed, mut expiring) = (0, -1, -1);
            let (mut left_at_landing, mut window) = (-2, Vec::new());
            loop {
                k += 1;
                let s = c.update_with(tutorial, seymour);
                if landed < 0 && c.landed() {
                    landed = k;
                    let t = c.ticks_left(tutorial, seymour);
                    left_at_landing = t.map_or(-1, |t| t.0);
                    window = t.map(|t| t.1).into_iter().collect();
                }
                if expiring < 0 && c.expire != 0 {
                    expiring = k;
                }
                if s != CoinStep::Keep || k > 3000 {
                    break;
                }
            }
            json!({"landed_tick": landed, "expire_starts_tick": expiring, "gone_tick": k, "y": c.y,
                "ticks_left_at_landing": left_at_landing, "blink_window": window})
        });
    }
    // The board's coin pass alone, which banks it.
    r.run(475, || {
        let mut b = empty(5, 1, 2);
        b.coins.push(Coin::new(100, 300, 2));
        b.coins[0].collect();
        assert_eq!(b.pending_coin_value(), 35);
        let mut trace = Vec::new();
        let mut n = 0;
        while !b.coins.is_empty() && n < 200 {
            b.update_coins_only();
            n += 1;
            if n <= 3 {
                let c = &b.coins[0];
                trace.push(json!([c.x, c.y]));
            }
        }
        json!({"ticks": n, "first_steps": trace, "money": b.money, "earned": b.remaster_state.earned})
    });
    r.skip(476, Skip::RemasterOnly, "widescreen boards");
    r.skip(
        477,
        Skip::NoEquivalent,
        "Virtual Tank coins are valued by the VT board (virtual_board.rs), not a coin-value table",
    );
    r.run(478, || {
        let mut b = empty(5, 1, 2);
        b.coins.push(Coin::new(100, 369, 1));
        for _ in 0..22 {
            b.update_coins_only();
        }
        let before = b.coins[0].expire;
        let (left, window) = b.coins[0].ticks_left(false, false).unwrap();
        b.coins[0].collect();
        b.update_coins_only();
        assert_eq!(b.coins[0].expire, 0);
        let mut n = 0;
        while !b.coins.is_empty() && n < 3000 {
            b.update_coins_only();
            n += 1;
        }
        json!({"expire_before": before, "ticks_left": left, "window": [window], "money": b.money})
    });
    for (i, kind) in [5, 8, 11, 14, 18].into_iter().enumerate() {
        r.run(479 + i as u32, move || {
            let mut c = Coin::new(100, 300, kind);
            let (mut n, mut apex, mut min_y, mut first) = (0, -1, 1000.0f64, Vec::new());
            loop {
                n += 1;
                let s = c.update(false);
                if n <= 3 {
                    first.push(c.y);
                }
                min_y = min_y.min(c.y);
                if apex < 0 && c.risen {
                    apex = n;
                }
                if s != CoinStep::Keep || n > 3000 {
                    break;
                }
            }
            json!({"first_steps": first, "apex_y": min_y, "turns_at_tick": apex, "gone_tick": n})
        });
    }
    // Clicking a note: our notes live in `Board::notes`, never in the click path.
    r.run(484, || {
        let mut c = Coin::new(100, 300, 16);
        let (n, _) = run_coin(&mut c, false, false, 3000);
        let mut hi = Coin::new(100, 60, 16);
        let (n2, _) = run_coin(&mut hi, false, false, 3000);
        json!({"ticks": n, "end_y": c.y, "ticks_from_y60": n2})
    });
    r.run(485, || {
        let mut c = Coin::new(100, 300, 15);
        let (left0, _) = c.ticks_left(false, false).unwrap();
        for _ in 0..17 {
            c.update(false);
        }
        let (left17, window) = c.ticks_left(false, false).unwrap();
        let (n, _) = run_coin(&mut c, false, false, 3000);
        assert_eq!(c.y, 300.0);
        json!({"ticks": 17 + n, "left_at_start": left0, "left_after_17": left17, "window": [window]})
    });
    r.skip(486, Skip::RemasterOnly, "tank-6 bubbles");
    r.skip(487, Skip::AppLevel, "coin blink timing is drawing code");
    r.skip_range(488, 491, Skip::NoEquivalent, "Shrapnel's bomb (coin 0x11) is checked against aliens in board code (pet-shrapnel.md); covered by the Shrapnel pet tests");

    // ---- money
    r.skip(
        492,
        Skip::NoEquivalent,
        "credit helper; money is clamped to 9,999,999 inline where it is paid (board.rs)",
    );
    r.run(493, || {
        let mut b = quiet(5, 1, 2);
        for k in [1, 4, 7] {
            b.coins.push(Coin::new(10, 300, k));
        }
        b.coins[1].collect();
        b.coins[2].collect();
        json!(b.pending_coin_value())
    });
    r.skip(494, Skip::NoEquivalent, "Board::try_spend is private; paying shows through purchases (t_40c shop tests) and food clicks (T0496-T0498)");

    // ---- mouse input
    r.partial(495, || {
        let mut o = Map::new();
        for (x, y) in [
            (31, 61),
            (30, 61),
            (31, 60),
            (586, 399),
            (587, 399),
            (586, 400),
            (320, 240),
        ] {
            let mut b = quiet(1, 1, 2);
            o.insert(
                format!("{x},{y}"),
                json!(b.click(x, y) == ClickResult::FoodDropped),
            );
        }
        Value::Object(o)
    });
    // `mouse` is the held press (`feed_hold`, `hold_pos`).
    r.run(496, || {
        let mut b = quiet(1, 1, 2);
        b.tick = 50;
        b.click(300, 200);
        let f = &b.foods[0];
        json!({"money": b.money, "pellet": [f.widget_x, f.widget_y, f.level, f.delay], "events": ev_types(&b.events),
            "mouse": [b.feed_hold.is_some(), b.hold_pos.0, b.hold_pos.1], "last_click_ms": b.remaster_state.last_click_ms})
    });
    r.run(497, || {
        let mut b = quiet(1, 1, 2);
        b.click(300, 200);
        b.click(320, 200);
        json!({"money": b.money, "food": b.foods.len()})
    });
    r.run(498, || {
        let mut b = quiet(1, 1, 2);
        b.money = 4;
        b.click(300, 200);
        assert!(b.foods.is_empty());
        json!({"money": b.money, "mouse_down": b.feed_hold.is_some()})
    });
    r.skip(
        499,
        Skip::NoEquivalent,
        "the held-press flag is app input state; the feeding rectangle is T0495",
    );
    r.run(500, || {
        let mut b = quiet(1, 1, 2);
        b.money = 0;
        b.potion_armed = true;
        b.click(300, 200);
        json!({"money": b.money, "nutrition": b.foods[0].level, "potion_armed": b.potion_armed})
    });
    r.partial(501, || {
        let mut b = quiet(1, 1, 2);
        b.coins.push(Coin::new(100, 200, 1));
        b.coins.push(Coin::new(120, 210, 2));
        b.click(130, 220);
        assert!(!b.coins[0].collected && b.coins[1].collected && b.foods.is_empty());
        b.click(130, 220);
        assert!(b.coins[0].collected);
        json!({"money": b.money, "events": ev_types(&b.events)})
    });
    r.partial(502, || {
        let mut o = Map::new();
        for (x, y, slop) in [
            (100, 200, 0),
            (99, 200, 0),
            (171, 271, 0),
            (172, 271, 0),
            (171, 272, 0),
            (95, 195, 5),
            (94, 195, 5),
            (176, 276, 5),
            (177, 276, 5),
        ] {
            let mut b = quiet(1, 1, 2);
            b.money = 0;
            b.coins.push(Coin::new(100, 200, 1));
            b.click_touch(x, y, slop);
            o.insert(format!("{x},{y} slop {slop}"), json!(b.coins[0].collected));
        }
        Value::Object(o)
    });
    r.run(503, || {
        let mut b = with_alien(5, 1);
        let hp0 = b.aliens[0].health;
        b.tick = 10;
        b.click(380, 230);
        let hit = ev_types(&b.events);
        let dmg = hp0 - b.aliens[0].health;
        b.events.clear();
        b.click(50, 300);
        assert!(b.foods.is_empty() && b.feed_hold.is_none());
        json!({"damage": dmg, "hit_events": hit, "miss_events": ev_types(&b.events),
            "last_click_ms": b.remaster_state.last_click_ms})
    });
    r.run(504, || {
        let mut b = with_alien(5, 1);
        let hp0 = b.aliens[0].health;
        b.coins.push(Coin::new(350, 200, 1));
        b.click(380, 230);
        assert!(b.coins[0].collected);
        b.coins.push(Coin::new(20, 300, 1));
        b.events.clear();
        b.click(30, 310);
        assert!(b.coins[1].collected);
        json!({"damage": hp0 - b.aliens[0].health, "away_from_alien_events": ev_types(&b.events)})
    });
    r.run(505, || {
        let mut b = with_alien(5, 4);
        b.max_food = 5;
        b.tick = 20;
        b.click(100, 300);
        b.click(380, 230);
        b.click(100, 390);
        let pellets: Vec<Value> = b
            .foods
            .iter()
            .map(|f| json!([f.widget_x, f.widget_y, f.delay]))
            .collect();
        let lasers = b.events.iter().filter(|e| e.kind == "laser" || e.kind == "zap").count();
        assert!(b.feed_hold.is_none());
        json!({"pellets": pellets, "money": b.money, "laser_events": lasers,
            "last_click_ms": b.remaster_state.last_click_ms})
    });
    r.partial(506, || {
        let mut b = empty(5, 5, 1);
        let boss = Alien::new(300, 150, 21, &mut b.rng);
        b.boss = Some(boss);
        let hp0 = b.boss.as_ref().unwrap().health;
        b.click(380, 230);
        b.click(50, 300);
        assert!(b.foods.is_empty());
        json!({"boss_damage": hp0 - b.boss.as_ref().unwrap().health, "events": ev_types(&b.events)})
    });
    r.skip(507, Skip::NoEquivalent, "click outcome events; Bilaterus-only waves fire the laser via Board::aliens_in (tank4.md §4.5), covered by the tank-4 tests (t_20c)");
    r.partial(508, || {
        let mut b = empty(5, 5, 1);
        b.click(300, 200);
        assert_eq!(b.money, 200);
        // A Virtual Tank board in tank 5 (`mode` "virtual").
        let mut v = empty(5, 5, 1);
        v.virtual_mode = true;
        v.click(300, 200);
        json!({"adventure_food": b.foods.len(), "mouse_down": b.feed_hold.is_some(),
            "virtual_food": v.foods.len(), "virtual_money": v.money})
    });
    r.vt_deluxe(508, "Virtual Tank pellets are free (the spend routine returns at once in mode 5)");
    r.skip(509, Skip::NoEquivalent, "the bonus-round click (BonusRound::click) has no food or held-press path; shells: T0517-T0523");
    r.skip(510, Skip::NoEquivalent, "Amp's charged clicks crackle then zap (pet-amp.md), no confirmation step; covered by the Amp pet tests");
    r.skip_range(511, 512, Skip::RemasterOnly, "tank 6");
    r.skip_range(
        513,
        514,
        Skip::RemasterOnly,
        "collecting coins by sweeping the cursor over them (Deluxe needs a click)",
    );
    r.skip(
        515,
        Skip::AppLevel,
        "mouse button and position tracking is app input",
    );

    // ---- bonus round
    for (i, tank) in [1, 2, 3, 4].into_iter().enumerate() {
        // The remaster's event list has no counterpart.
        r.partial(516 + 2 * i as u32, move || bonus(tank, false));
        r.partial(517 + 2 * i as u32, move || bonus(tank, true));
    }
    r.skip(524, Skip::NoEquivalent, "per-shell fall speed override (bvy) and the wait for flying shells are inside BonusRound::step; covered by T0516-T0523");

    // ---- board update
    r.skip(525, Skip::NoEquivalent, "the remaster's per-tick hint/shake/time-trial counters in one row; our message timer and shake run in Board::update (no time trial)");
    r.skip(526, Skip::NoEquivalent, "won/lost boards: ours pause under the hatch or game-over screen (paused flag), covered by T0535");
    r.skip_range(527, 529, Skip::NotInPort, "Challenge and Time Trial modes");
    // T0530-T0534: t10/autofeed.rs.
    r.partial(535, || {
        let mut b = level(5, 2, 1);
        b.guppies.clear();
        b.update();
        json!({"over": b.dialog == Some(Dialog::GameOver), "events": events_json(&b.events)})
    });
    r.skip_range(536, 537, Skip::NotInPort, "Time Trial / Challenge modes");
    r.skip(
        538,
        Skip::NoEquivalent,
        "the Virtual Tank is its own board (virtual_board.rs), not a tank-2 mode",
    );
    r.partial(539, || {
        let mut b = empty(5, 5, 1);
        b.wave_kind = 0;
        b.update();
        let no_boss = b.dialog == Some(Dialog::GameOver);
        let boss = Alien::new(300, 150, 21, &mut b.rng);
        b.boss = Some(boss);
        b.update();
        json!({"without_boss": no_boss, "with_boss_no_pets": b.dialog == Some(Dialog::GameOver),
               "events": ev_types(&b.events)})
    });
    r.skip(540, Skip::RemasterOnly, "tank 6");
    for (i, (t, s)) in [
        (1, 1),
        (1, 2),
        (1, 5),
        (2, 1),
        (2, 4),
        (3, 1),
        (3, 3),
        (4, 1),
        (4, 2),
    ]
    .into_iter()
    .enumerate()
    {
        // Marks hold the remaster's digests and draw counts; outcomes are compared.
        r.partial(541 + i as u32, move || script(t, s));
    }
    r.skip_range(550, 551, Skip::RemasterOnly, "tank 6");
    r.partial(552, || {
        let mut b = level(55, 5, 1);
        let mut ev = Vec::new();
        for _ in 0..500 {
            b.update();
            ev.append(&mut b.take_events());
            if is_over(&b) || b.level_complete {
                break;
            }
        }
        json!({"over": is_over(&b), "weapon": b.laser, "events": ev_counts(&ev)})
    });
    r.partial(553, || {
        let mut b = level(9, 1, 1);
        let (mut hints, mut last, mut n) = (Vec::new(), b.message.text.clone(), 0);
        while !is_over(&b) && n < 3000 {
            b.update();
            n += 1;
            if b.message.text != last {
                last = b.message.text.clone();
                hints.push(json!([n, last]));
            }
        }
        json!({"game_over_tick": n, "hints": hints, "events": ev_types(&b.events)})
    });
}
