//! t_82_a_tank (T3447–T3548): opening, layout, menu bar, feeding, shells, gadgets and
//! aliens, the frame update.

use super::{
    DAY, Rig, add_fish, all_fish, fish_mut, settings_json, tank, upgrades_json, view_name,
};
use crate::reg::{Reg, Skip};
use insaniquarium_sim::virtual_screen::{VtButton, VtDrop, VtInput, VtView};
use insaniquarium_sim::board::Board;
use insaniquarium_sim::profile::PET_COUNT;
use insaniquarium_sim::virtual_tank::{VirtualTank, drop_interval};
use serde_json::{Value, json};
use sexy_core::rand::MtRand;

fn one(key: &str) -> Rig {
    let mut t = tank();
    add_fish(&mut t, key);
    Rig::open(t)
}

fn mixed() -> Rig {
    let mut t = tank();
    for k in ["guppy", "penta", "gekko", "ultra", "oscar"] {
        add_fish(&mut t, k);
    }
    Rig::open(t)
}

/// The feed-bar foods 1–7 in the water (`_foods`).
fn special_foods(r: &Rig) -> Vec<Value> {
    r.s.foods
        .iter()
        .map(|f| json!({"kind": f.kind, "y": f.y, "nutrition": f.nutrition, "x_in_bounds": (71.0..=546.0).contains(&f.x)}))
        .collect()
}

fn bar_test(r: &mut Reg, n: u32, b: VtButton) {
    r.run(n, move || {
        let mut g = one("guppy");
        g.step(&[VtInput::Bar(b)]);
        json!({"screen": view_name(g.s.view), "feed_bar": g.s.feed_bar, "back_emitted": g.backs, "selected_fish": g.sel_fish(), "size": Rig::size()})
    });
}

fn drop_test(r: &mut Reg, n: u32, key: &'static str, stage: i32) {
    r.run(n, move || {
        let mut t = tank();
        let id = add_fish(&mut t, key);
        let f = fish_mut(&mut t, id);
        (f.stage, f.drop_baseline, f.drop_counter) = (stage, 4320, 2699);
        let mut g = Rig::open(t);
        g.ticks(1);
        let mut out = json!({"drops": g.s.drops.len(), "interval": drop_interval(4320, 3), "counter_after": g.t.fish[0].drop_counter});
        if let Some(d) = g.s.drops.first() {
            out["shells"] = json!(d.shells);
            out["larva"] = json!(d.larva);
        }
        out
    });
}

/// The remaster music name of the main track after entering the Virtual Tank through
/// the game (`Game::open_virtual`), by its start order (`audio_manager.gd` MUSIC).
fn vt_music() -> String {
    use insaniquarium_sim::game::Game;
    use insaniquarium_sim::music::MAIN;
    let mut game = Game::new_with(crate::reg::RULES, Default::default(), MtRand::new(1), MtRand::new(2));
    game.open_virtual(MtRand::new(82), DAY);
    let t = &game.music.tracks[MAIN as usize];
    match (t.playing, t.order) {
        (true, 49) => "vtank".into(),
        (true, o) => format!("insaniq2_o{o}"),
        (false, _) => String::new(),
    }
}

pub fn register(r: &mut Reg) {
    // T0656 (t_20b): a Virtual Tank board's carnivore leaves an owned guppy alone and eats
    // a feeder guppy; one board update stands for `_oscar_target` + `_oscar_eat_test`.
    // Each update's own hunger tick takes 1, so the reserve starts at 102 for the
    // remaster's 100 (as T0657 starts at 101).
    r.run(656, || {
        use insaniquarium_sim::fish::Fish;
        let mut b = insaniquarium_sim::Board::new(MtRand::new(1), MtRand::new(2));
        b.virtual_mode = true;
        b.wave_kind = 0;
        let place = |f: &mut Fish, x: i32, y: i32| {
            (f.x, f.y, f.widget_x, f.widget_y, f.vx, f.vy) = (x.into(), y.into(), x, y, 0.0, 0.0);
        };
        let mut c = Fish::new_carnivore(300, 200, &mut b.rng);
        place(&mut c, 300, 200);
        (c.hunger, c.mode, c.vt_id) = (102, 1, 1);
        b.carnivores.push(c);
        let mut g = Fish::new(300, 205, &mut b.rng);
        place(&mut g, 300, 205);
        g.vt_id = 2;
        b.guppies.push(g);
        b.update();
        let mut feeder = Fish::new(300, 205, &mut b.rng);
        place(&mut feeder, 300, 205);
        b.feeders.push(feeder);
        b.update();
        json!({"fish": b.carnivores.len() + b.guppies.len() + b.feeders.len(), "reserve": b.carnivores[0].hunger})
    });
    // --- opening ---
    r.run(3447, || {
        let mut g = Rig::open_with(tank(), super::SHELLS, true);
        let had_welcome = g.s.dialog.is_some();
        let (title, _) = g.dlg_info();
        let frame = g.dlg_frame();
        g.step(&[VtInput::DialogOk]);
        assert!(had_welcome && g.s.dialog.is_none(), "welcome shown and dismissed");
        json!({"screen": view_name(g.s.view), "fish": g.t.fish.len(), "owned_backdrops": g.t.owned_backdrops,
            "settings": settings_json(&g.t), "upgrades": upgrades_json(&g.t), "capacity": g.t.capacity(),
            "title": title, "size": frame["size"], "buttons": frame["buttons"], "music": vt_music()})
    });
    r.run(3448, || {
        let mut t = tank();
        add_fish(&mut t, "guppy");
        let g = Rig::open_with(t, super::SHELLS, true);
        json!({"dialogs": g.dialogs(), "screen": view_name(g.s.view), "bar_hits": g.hit_count()})
    });
    // A profile without VT data: the app starts from `VirtualTank::new`.
    r.run(3449, || {
        let g = Rig::open(tank());
        let t = &g.t;
        json!({"fish": t.fish.len(), "pets": t.pets, "owned": t.owned_backdrops, "selected": t.selected_backdrop,
            "runtime": {"alienCountdown": t.alien_countdown, "bubbulatorCounter": t.bubbulator_counter,
                "activeAlien": t.active_alien, "alienEffect": t.alien_effect}, "next_id": t.next_id})
    });
    // Saved text without `store_seed`: the loader falls back to the seed the app rolls.
    r.run(3450, || {
        let text: String = tank()
            .to_text()
            .lines()
            .filter(|l| !l.starts_with("store_seed="))
            .map(|l| format!("{l}\n"))
            .collect();
        let t = VirtualTank::from_text(&text, 777);
        json!({"has_seed": t.store_seed == 777})
    });
    r.skip(
        3451,
        Skip::RemasterOnly,
        "Tank 5 backdrop (id 6) is the remaster's level 6-1 reward",
    );
    r.skip_range(
        3452,
        3453,
        Skip::NotInPort,
        "Virtual Tank screensaver mode isn't built: Tank Setup's Screensaver button only stores the flag (virtual-tank.md 5.9)",
    );
    r.skip(
        3454,
        Skip::AppLevel,
        "profile file writing is the app's save.rs",
    );
    r.skip(3455, Skip::GodotOnly, "node process across real frames");
    // --- layout ---
    r.skip(
        3456,
        Skip::AppLevel,
        "screen layout and slot grids are drawn by the app (vt_scene.rs)",
    );
    r.skip_range(
        3457,
        3460,
        Skip::RemasterOnly,
        "remaster widescreen/phone layout system",
    );
    // --- menu bar ---
    for (n, b) in [
        (3461, VtButton::Store),
        (3462, VtButton::Fish),
        (3463, VtButton::Pets),
        (3464, VtButton::Feed),
        (3465, VtButton::Tank),
        (3466, VtButton::Back),
    ] {
        bar_test(r, n, b);
    }
    r.skip(
        3467,
        Skip::AppLevel,
        "the shell-counter hot spot is app input mapping",
    );
    r.run(3468, || {
        let mut g = Rig::open(tank());
        g.step(&[VtInput::Bar(VtButton::Fish)]);
        json!({"screen": view_name(g.s.view), "selected_fish": g.sel_fish(), "buttons": g.buttons()})
    });
    r.skip(3469, Skip::RemasterOnly, "remaster widescreen layout");
    // --- feeding ---
    r.run(3470, || {
        let mut g = mixed();
        let hits_closed = g.hit_count();
        g.step(&[VtInput::Bar(VtButton::Feed)]);
        let choices = g.t.feed_options();
        let (hits_open, buttons) = (g.hit_count(), g.buttons());
        g.step(&[VtInput::FeedClose]);
        json!({"choices": choices, "open_after_close": g.s.feed_bar, "hits_closed": hits_closed,
            "hits_open": hits_open, "buttons": buttons, "hits_after_close": g.hit_count()})
    });
    r.run(3471, || {
        let mut g = one("guppy");
        g.step(&[VtInput::Bar(VtButton::Feed)]);
        json!({"choices": g.t.feed_options(), "hits": g.hit_count()})
    });
    for i in 0..4 {
        r.partial(3472 + i as u32, move || {
            let mut g = mixed();
            g.frozen(&[VtInput::Bar(VtButton::Feed), VtInput::Feed(i)]);
            json!({"feeder_guppies": g.s.board.feeders.len(), "special_food": special_foods(&g)})
        });
    }
    // `_drop_special(kind)` called directly (the feed bar offers 0-3 only).
    for k in 1..=7 {
        r.run(3475 + k as u32, move || {
            let mut g = one("guppy");
            let t = g.t.clone();
            g.s.drop_special(&t, k);
            let fd = g.s.foods[0];
            assert!((71.0..=546.0).contains(&fd.x), "x within 40px margins");
            json!({"count": g.s.foods.len(), "kind": fd.kind, "y": fd.y, "nutrition": fd.nutrition})
        });
    }
    r.run(3483, || {
        let mut t = tank();
        add_fish(&mut t, "penta");
        t.upgrades.food_upgrade = true;
        let mut g = Rig::open(t);
        let t = g.t.clone();
        g.s.drop_special(&t, 1);
        json!({"nutrition": g.s.foods[0].nutrition})
    });
    r.run(3484, || {
        let mut g = one("oscar");
        let mut inputs = vec![VtInput::Bar(VtButton::Feed)];
        inputs.extend([VtInput::Feed(0); 7]);
        g.frozen(&inputs);
        json!({"feeder_guppies": g.s.board.feeders.len(), "board_fish": g.board_fish()})
    });
    // Star food placed on the Starcatcher's centre, up to 50 ticks each.
    r.run(3485, || {
        let mut g = one("penta");
        let id = g.t.fish[0].id;
        g.ticks(1);
        let mut eaten_at = Vec::new();
        let place = |g: &mut Rig| {
            let t = g.t.clone();
            g.s.drop_special(&t, 1);
            let (x, y) = g.s.body(id).expect("body");
            let fd = g.s.foods.last_mut().expect("food");
            (fd.x, fd.y) = (f64::from(x + 40), f64::from(y + 40));
        };
        for _ in 0..3 {
            place(&mut g);
            for k in 0..50 {
                g.ticks(1);
                if g.s.foods.is_empty() {
                    eaten_at.push(k + 1);
                    break;
                }
            }
        }
        let drops: Vec<Value> = g.s.drops.iter().map(|d| json!({"shells": d.shells, "larva": d.larva})).collect();
        place(&mut g);
        g.ticks(5);
        let f = &g.t.fish[0];
        json!({"ticks_to_eat": eaten_at, "feedsToday": f.feeds_today, "totalFeeds": f.total_feeds, "mood": f.mood,
            "careDayAnchor": f.care_day_anchor, "drops": drops, "uneaten": g.s.foods.len()})
    });
    r.run(3486, || {
        let mut g = one("guppy");
        let t = g.t.clone();
        g.s.drop_special(&t, 2);
        g.s.foods[0].x = 300.0;
        g.ticks(10);
        let y10 = g.s.foods[0].y;
        let mut n = 10;
        while !g.s.foods.is_empty() && n < 1000 {
            g.ticks(1);
            n += 1;
        }
        json!({"y_after_10": y10, "ticks_until_gone": n})
    });
    r.run(3487, || {
        let mut g = one("guppy");
        g.frozen(&[VtInput::Click { x: 300, y: 200 }]);
        let fd = &g.s.board.foods[0];
        json!({"pellets": g.s.board.foods.len(), "x": fd.x, "y": fd.y, "nutrition": fd.level, "special": g.s.foods.len()})
    });
    r.run(3488, || {
        let mut t = tank();
        add_fish(&mut t, "guppy");
        t.upgrades.food_upgrade = true;
        let mut g = Rig::open(t);
        g.frozen(&[VtInput::Click { x: 300, y: 200 }]);
        json!({"nutrition": g.s.board.foods[0].level, "food_quality": g.s.board.food_level})
    });
    r.run(3489, || {
        let mut g = one("guppy");
        let clicks: Vec<VtInput> = (0..9)
            .map(|i| VtInput::Click {
                x: 100 + i * 40,
                y: 200,
            })
            .collect();
        g.frozen(&clicks);
        json!({"pellets": g.s.board.foods.len()})
    });
    r.partial(3490, || {
        let mut g = Rig::open_unbuilt(tank(), super::SHELLS, false);
        g.frozen(&[VtInput::Click { x: 20, y: 60 }, VtInput::Click { x: 300, y: 200 }]);
        assert!(g.s.board.foods.is_empty(), "no pellet in an empty tank");
        let built = g.s.twin_built;
        add_fish(&mut g.t, "guppy");
        g.board();
        g.frozen(&[VtInput::Click { x: 20, y: 60 }]);
        let after_ignored = g.s.board.foods.len();
        g.s.feed_bar = true;
        g.frozen(&[VtInput::Click { x: 300, y: 100 }]);
        let under = g.s.board.foods.len();
        g.frozen(&[VtInput::Click { x: 300, y: 114 }]);
        let below = g.s.board.foods.len();
        // `v._show_screen("setup")`, then a click where the tank was.
        g.s.view = VtView::Setup;
        g.step(&[VtInput::Click { x: 300, y: 200 }]);
        json!({"after_bar_and_right_click": after_ignored, "under_feed_bar": under, "below_feed_bar": below,
            "board_created_for_empty_tank": built, "on_setup_screen": g.s.board.foods.len()})
    });
    r.run(3491, || {
        let mut g = one("guppy");
        g.frozen(&[VtInput::Click { x: 636, y: 70 }]);
        json!({"x": g.s.board.foods[0].x, "y": g.s.board.foods[0].y})
    });
    r.skip(
        3492,
        Skip::NoEquivalent,
        "dead remaster branch (_food_kind is always -1, spec 3.1); feed-bar drops: T3472-T3478",
    );
    // A pellet at the guppy's top-left + 20 whenever none is in the water.
    r.run(3493, || {
        let mut g = one("guppy");
        let id = g.t.fish[0].id;
        let mut n = 0;
        while g.t.fish[0].feeds_today < 1 && n < 4000 {
            let mut inp = Vec::new();
            if g.s.board.foods.is_empty() {
                let (x, y) = g.s.body(id).expect("body");
                inp.push(VtInput::Click { x: x + 30, y: y + 30 });
            }
            g.step(&inp);
            n += 1;
        }
        let f = &g.t.fish[0];
        json!({"ticks": n, "feedsToday": f.feeds_today, "totalFeeds": f.total_feeds, "growthProgress": f.growth_progress,
            "growthThreshold": f.growth_threshold, "mood": f.mood})
    });
    r.run(3494, || {
        let mut g = one("oscar");
        g.s.feed_bar = true;
        let mut n = 0;
        while g.t.fish[0].feeds_today < 1 && n < 6000 {
            let inp = if g.s.board.feeders.is_empty() {
                vec![VtInput::Feed(0)]
            } else {
                vec![]
            };
            g.step(&inp);
            n += 1;
        }
        let f = &g.t.fish[0];
        json!({"ticks": n, "feedsToday": f.feeds_today, "totalFeeds": f.total_feeds})
    });
    r.skip(3495, Skip::RemasterOnly, "remaster dev feed cheat");
    // Our board is the tank itself (no hidden twin); the sold fish leaves through the sell flow.
    r.partial(3496, || {
        let mut t = tank();
        for k in ["guppy", "oscar", "gekko", "penta", "grubber", "breeder", "ultra", "bifish"] {
            add_fish(&mut t, k);
        }
        t.pets = vec![0, 1];
        let mut g = Rig::open(t);
        g.s.set_pets(&g.t, [true; PET_COUNT], 3);
        let twins = |g: &Rig| g.t.fish.iter().filter(|f| g.s.body(f.id).is_some()).count();
        let pets = |g: &Rig| g.s.board.pets.len() + g.s.board.fish_pets.len();
        let mut out = json!({"board_mode": if g.s.board.virtual_mode { "virtual" } else { "adventure" }, "food_capacity": g.s.board.max_food,
            "weapon": g.s.board.laser, "wave_timer": g.s.board.wave_countdown,
            "twins": twins(&g), "board_fish": g.board_fish(), "pets": pets(&g),
            "pet_layer_children": g.s.twin_built});
        // Stinky out, Zorf in (the pets screen), and the last fish sold.
        g.step(&[VtInput::Bar(VtButton::Pets)]);
        g.step(&[VtInput::PetToggle(0), VtInput::PetToggle(4), VtInput::PetsReturn]);
        g.step(&[VtInput::Bar(VtButton::Fish)]);
        g.step(&[VtInput::FishSelect(7), VtInput::FishSell]);
        g.step(&[VtInput::DialogOk, VtInput::FishReturn]);
        // The board's pets in the order they were added (their insertion numbers).
        let b = &g.s.board;
        let mut added: Vec<(u64, i32)> = b.pets.iter().map(|p| (p.seq, p.id)).collect();
        added.extend(b.fish_pets.iter().map(|f| (f.seq, Board::fish_pet_id(f))));
        added.sort();
        let pet_keys: Vec<&str> = added.iter().map(|&(_, id)| super::screens::pet_key(id)).collect();
        out["after"] = json!({"twins": twins(&g), "board_fish": g.board_fish(), "pets": pets(&g), "pet_keys": pet_keys});
        g.ticks(3);
        out["synced"] = json!(g.t.fish.iter().all(|f| g.s.body(f.id) == Some((f.x, f.y))));
        out
    });
    // --- shells ---
    for (k, (key, stage)) in [
        ("guppy", 0),
        ("guppy", 1),
        ("guppy", 2),
        ("guppy", 3),
        ("guppy", 4),
        ("oscar", 0),
        ("ultra", 0),
        ("gekko", 0),
        ("bifish", 0),
        ("sylvester_fish", 1),
        ("sylvester_fish", 0),
        ("ballfish", 0),
        ("ballfish", 1),
        ("ballfish", 2),
        ("penta", 0),
        ("breeder", 0),
        ("grubber", 0),
    ]
    .into_iter()
    .enumerate()
    {
        drop_test(r, 3497 + k as u32, key, stage);
    }
    r.run(3514, || {
        let mut t = tank();
        let id = add_fish(&mut t, "oscar");
        let f = fish_mut(&mut t, id);
        (f.drop_baseline, f.drop_counter) = (4320, 2699);
        t.settings.allow_shell_drops = false;
        let mut g = Rig::open(t);
        g.ticks(3);
        json!({"drops": g.s.drops.len(), "counter": g.t.fish[0].drop_counter})
    });
    r.run(3515, || {
        let mut g = one("guppy");
        g.s.drops.push(VtDrop { x: 200.0, y: 300.0, shells: 5, larva: false, age: 0, kind: 4 });
        g.s.drops.push(VtDrop { x: 600.0, y: 100.0, shells: 7, larva: true, age: 0, kind: 0 });
        g.ticks(10);
        let after10 = json!([g.s.drops[0].y, g.s.drops[1].y, g.s.drops[1].x]);
        g.ticks(100);
        json!({"after_10_ticks": after10, "after_110_count": g.s.drops.len(), "shell_y": g.s.drops[0].y})
    });
    r.run(3516, || {
        let mut g = one("guppy");
        g.shells = 50;
        g.s.drops.push(VtDrop {
            x: 200.0,
            y: 300.0,
            shells: 7,
            larva: false,
            age: 0,
            kind: 0,
        });
        g.frozen(&[VtInput::Click { x: 236, y: 316 }]);
        let msgs: Vec<Value> =
            g.s.popups
                .iter()
                .map(|p| json!([format!("+{}", p.shells), p.x, p.y]))
                .collect();
        json!({"shells": g.shells, "msgs": msgs, "pellets_dropped": g.s.board.foods.len()})
    });
    r.run(3517, || {
        let mut g = one("guppy");
        g.shells = 50;
        g.s.drops.push(VtDrop { x: 200.0, y: 300.0, shells: 7, larva: false, age: 0, kind: 0 });
        g.frozen(&[VtInput::Click { x: 243, y: 316 }]);
        json!({"shells": g.shells, "drops": g.s.drops.len(), "pellets_dropped": g.s.board.foods.len()})
    });
    r.skip(3518, Skip::Deviation, "twin-board diamonds (pet/carnivore coins worth 5 shells) are deliberately not ported, spec 3.5");
    r.skip_range(
        3519,
        3520,
        Skip::Deviation,
        "VT follows Deluxe (user's choice 2026-11-15): the remaster's first-visit hint line is \
         not in Deluxe's tank",
    );
    // Where Deluxe's tank differs from the remaster's
    // (`docs/re/screens/virtual-tank-screens.md`).
    for (n, what) in [
        (3447, "the tank plays no music, and the welcome title is the exe's text (read by the app)"),
        (3448, "disabled top-bar buttons take no clicks, and Menu is the app's Options button"),
        (3462, "Fish Setup opens with no fish selected"),
        (3463, "the Pets button is disabled while no pet is owned"),
        (3464, "Feed drops the food directly when the fish eat one diet (no strip)"),
        (3468, "the Fish Setup button is disabled while the tank has no fish"),
        (3470, "disabled top-bar buttons take no clicks; the strip has one cell per diet present"),
        (3471, "Feed drops the food directly when the fish eat one diet (no strip)"),
        (3484, "Feed drops only the food that is short, directly, when the fish eat one diet"),
        (3490, "the tank is Deluxe's board: a click drops a pellet even with no fish"),
        (3491, "a click is clamped to Deluxe's pellet bounds x 31..586, y >= 61 (not the remaster's 576 / 60)"),
    ] {
        r.vt_deluxe(n, what);
    }
    // --- gadgets and aliens ---
    r.skip_range(
        3521,
        3522,
        Skip::NotInPort,
        "Bubbulator animation and bubbles (spec phase 4; only its capacity is ported)",
    );
    r.skip_range(
        3523,
        3542,
        Skip::NotInPort,
        "Alien Attractor: countdown, warning, VT aliens and combat (spec phase 4)",
    );
    r.skip(
        3543,
        Skip::NotInPort,
        "f104 primal scream needs VT aliens (spec phase 4)",
    );
    // Tank ticks are `board.tick`.
    r.run(3544, || {
        let mut g = one("guppy");
        g.s.view = VtView::Setup;
        g.ticks(5);
        let on_setup = g.s.board.tick;
        g.s.view = VtView::Tank;
        g.ticks(5);
        json!({"ticks_on_setup": on_setup, "ticks_on_tank": g.s.board.tick})
    });
    // --- frame update ---
    r.skip(
        3545,
        Skip::AppLevel,
        "frame time to 28 ms ticks is the app's loop",
    );
    r.skip(3546, Skip::AppLevel, "real-time fades; our popups/thanks are tick counters (POPUP_TICKS, THANKS_TICKS), see T3516, T3551");
    r.run(3547, || {
        let mut t = tank();
        let a = add_fish(&mut t, "guppy");
        let b = add_fish(&mut t, "oscar");
        let mut g = Rig::open(t);
        for (id, feeds, mood) in [(a, 3, 5), (b, 1, 0)] {
            let f = fish_mut(&mut g.t, id);
            (
                f.feeds_today,
                f.mood,
                f.last_reconciled_day,
                f.care_day_anchor,
            ) = (feeds, mood, DAY - 3, DAY - 3);
        }
        g.s.day = DAY - 3;
        g.step(&[VtInput::Bar(VtButton::Fish)]);
        json!({"fish": all_fish(&g.t), "day_is_today": g.s.day == DAY})
    });
    r.skip(
        3548,
        Skip::RemasterOnly,
        "Tank 5 backdrop (id 6) is the remaster's level 6-1 reward",
    );

    // The remaster expectations above that Deluxe's Virtual Tank doesn't share.
    vt_deluxe(r, 3464, "FEED with no special diet in the tank opens no strip (with one category needed it drops that food)");
    vt_deluxe(r, 3471, "FEED with only guppies opens no strip, so its buttons aren't there");
    vt_deluxe(r, 3476, "a special food is dropped only while the census says a fish still needs it (none for a guppy)");
    vt_deluxe(r, 3477, "a special food is dropped only while the census says a fish still needs it (none for a guppy)");
    vt_deluxe(r, 3478, "a special food is dropped only while the census says a fish still needs it (none for a guppy)");
    vt_deluxe(r, 3479, "a special food is dropped only while the census says a fish still needs it (none for a guppy)");
    vt_deluxe(r, 3480, "a special food is dropped only while the census says a fish still needs it (none for a guppy)");
    vt_deluxe(r, 3481, "a special food is dropped only while the census says a fish still needs it (none for a guppy)");
    vt_deluxe(r, 3482, "a special food is dropped only while the census says a fish still needs it (none for a guppy)");
    vt_deluxe(r, 3483, "the Food Upgrade gives food level 2 (pellet nutrition 2)");
    vt_deluxe(r, 3484, "feeder guppies are dropped only up to the census (one per fish that eats them)");
    vt_deluxe(r, 3486, "a special food is dropped only while the census says a fish still needs it (none for a guppy)");
    vt_deluxe(r, 3488, "the Food Upgrade gives food level 2 (pellet nutrition 2)");
    vt_deluxe(r, 3489, "pellets max out at clamp(guppies + feeders + breeders, 5, 9)");
    vt_deluxe(r, 3490, "pellets are free and drop with or without fish");
    vt_deluxe(r, 3493, "growth threshold Rand() % 9 + 12 drawn at birth from the global stream");
    vt_deluxe(r, 3494, "feeder guppies swim freely (not pinned) and the carnivore's hunger comes from its record");
    vt_deluxe(r, 3496, "the VT board's weapon is 8 and its pellet max is clamp(guppies + feeders + breeders, 5, 9)");
    vt_deluxe(r, 3498, "guppy drops are coin kind = stage: 1, 2, 3, 5 shells for stages 1, 2, 3, 4");
    vt_deluxe(r, 3499, "guppy drops are coin kind = stage: 1, 2, 3, 5 shells for stages 1, 2, 3, 4");
    vt_deluxe(r, 3500, "guppy drops are coin kind = stage: 1, 2, 3, 5 shells for stages 1, 2, 3, 4");
    vt_deluxe(r, 3501, "guppy drops are coin kind = stage: 1, 2, 3, 5 shells for stages 1, 2, 3, 4");
    vt_deluxe(r, 3511, "a Penta has no drop timer (its drop is every third star eaten)");
    vt_deluxe(r, 3514, "with drops off the timer still runs and is reset when it passes the interval");
    vt_deluxe(r, 3547, "the day is reconciled on open, on unpause and every 2048 ticks, not on the next tick after midnight");
}

/// Re-register test `n`, which checks the remaster's Virtual Tank rule, as a
/// deviation: the port's VT follows Deluxe (`docs/re/sim/virtual-tank-sim.md`).
/// The test body above is kept as the record of the remaster's expectation.
fn vt_deluxe(r: &mut Reg, n: u32, what: &str) {
    assert!(r.tests.remove(&n).is_some(), "T{n:04} not registered");
    r.skip(n, Skip::Deviation, &format!("VT follows Deluxe (user's choice 2026-11-15): {what}"));
}
