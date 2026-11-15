//! t_80a_setup: level setup per mode, ticking, HUD, save.

use super::*;
use crate::reg::Skip;

/// A level as the view opens it, then 30 ticks.
fn level_start(tank: i32, level: i32) -> Value {
    let mut g = game(tank, level);
    let b = gb(&g);
    let mut out = json!({
        "money": b.money, "fish": kinds(b), "pets": pet_count(b), "alien_type": b.wave_kind,
        "wave_timer": b.wave_countdown, "egg_pieces": b.egg_count, "slots": slots(b),
        "bg": bg_name(b.tank), "can_save": g.can_save(), "difficulty": b.difficulty.code(),
        "label_color": label_color(b.tank),
    });
    // No counterpart: the remaster's 853-px wide view (`world_w`, `wallet_x`, C42), its
    // game-speed setting (`speed`) and its mode clock label (`info_label`).
    for _ in 0..30 {
        g.step_tank(&[]);
    }
    let b = gb(&g);
    out["tick"] = json!(b.level_ticks);
    out["music"] = json!(music_name(&g.music));
    out["hud"] = hud(b);
    out["hint"] = json!(hint(b));
    out["money_label"] = json!(hud::money_text(b.money));
    out["elapsed"] = json!(elapsed(b.level_ticks));
    out
}

fn bonus_start(tank: i32) -> Value {
    let mut g = game(tank, 6);
    let bonus = matches!(g.screen, Screen::BonusRound(_));
    // The round has no tank board: no fish, no money, no shop bar.
    let b = g.board();
    let mut out = json!({
        "fish": b.map_or(0, fish_count),
        "money": b.map_or(0, |b| b.money),
        "slots": b.map_or(0, |b| slots(b).len()),
        "can_save": g.can_save(),
        "bg": bg_name(tank),
    });
    if let Screen::BonusRound(r) = &g.screen {
        // The round's own (zeroed) money and the counter showing it.
        out["money"] = json!(r.round.money);
        out["money_label"] = json!(hud::money_text(r.round.money));
    }
    for _ in 0..20 {
        g.step_bonus_round(&[]);
    }
    let shells = match &g.screen {
        Screen::BonusRound(b) => b.round.shells,
        _ => -1,
    };
    out["bonus"] = json!(bonus);
    out["music"] = json!(music_name(&g.music));
    out["shells"] = json!(shells);
    out
}

pub fn register(r: &mut Reg) {
    r.skip(
        3019,
        Skip::NoEquivalent,
        "remaster draw of a dict record before its first tick; buying these fish is T3294/T3300",
    );
    for (ti, tank) in [1, 2, 3, 4].into_iter().enumerate() {
        for level in 1..=5 {
            r.partial(3020 + ti as u32 * 5 + level as u32 - 1, move || {
                level_start(tank, level)
            });
        }
    }
    r.skip_range(3040, 3044, Skip::RemasterOnly, "tank 6");
    r.partial(3045, || level_start(5, 1));
    for (ti, tank) in [1, 2, 3, 4].into_iter().enumerate() {
        r.partial(3046 + ti as u32, move || bonus_start(tank));
    }
    r.skip(3050, Skip::RemasterOnly, "tank 6 bonus round");
    r.skip_range(
        3051,
        3061,
        Skip::NotInPort,
        "Time Trial and Challenge modes",
    );
    r.skip_range(
        3062,
        3066,
        Skip::RemasterOnly,
        "the remaster's difficulty option",
    );
    r.run(
        3067,
        || json!({"pets": pet_ids(&board_pets(2, 1, &[0, 3, 13]))}),
    );
    // The tank-6 pets (C09) are out of scope, so "pets" counts 18 of the remaster's 23.
    r.partial(3068, || {
        let mut g = game(5, 1);
        // The shell passes relief 5 (`H.make(T, 5, 1, {"relief": 5})`).
        gb_mut(&mut g).boss_relief = 5;
        let b = gb(&g);
        let n = pet_count(b) as i64;
        let mut out = json!({
            "pets": n, "wave_timer": b.wave_countdown,
            "boss_damage_no_boss": b.boss.as_ref().map_or(0.0, |a| a.max_health - a.health),
            "pets_saved0": n - b.pets_lost.len() as i64,
        });
        for _ in 0..300 {
            g.step_tank(&[]);
        }
        let music = music_name(&g.music);
        let b = gb_mut(&mut g);
        out["relief"] = json!(b.boss_relief);
        out["boss_arrived"] = json!(b.boss.is_some());
        if let Some(a) = &mut b.boss {
            out["boss_hp0"] = json!(a.max_health);
            out["weapon"] = json!(b.laser);
            out["music"] = json!(music);
            a.health -= 123.0;
            out["boss_damage"] = json!(a.max_health - a.health);
        }
        b.pets_lost.extend([3, 7]);
        out["pets_saved_after_2_lost"] = json!(n - b.pets_lost.len() as i64);
        out
    });
    r.skip(
        3069,
        Skip::NoEquivalent,
        "remaster view restart; a fresh level start is T3020..T3045",
    );
    r.skip(3070, Skip::GodotOnly, "time-based seed of the view");
    r.skip_range(3071, 3074, Skip::RemasterOnly, "wide/classic layout system");
    r.skip_range(3075, 3084, Skip::RemasterOnly, "game speed setting");
    r.skip(
        3085,
        Skip::AppLevel,
        "frame pacing (ticks per frame) is the app's",
    );
    r.skip(3086, Skip::NoEquivalent, "view-level gate; our board pause is T3109/T3318, a won board is replaced by the hatch screen in Game");
    r.skip(3087, Skip::GodotOnly, "per-tick sync callback");
    r.skip_range(
        3088,
        3090,
        Skip::AppLevel,
        "screen effects and shake are drawn by the app",
    );
    // Music by threat: wave timer set to 277, then to 2 (alien in).
    // "alarm" and "warps" are the view's (`view_fx.rs`), fed every step.
    r.run(3091, || {
        let mut g = game(2, 2);
        let mut fx = view_fx::ViewFx::default();
        let step = |g: &mut Game, fx: &mut view_fx::ViewFx| {
            g.step_tank(&[]);
            fx_tick(fx, gb_mut(g));
        };
        step(&mut g, &mut fx);
        let calm = music_name(&g.music);
        gb_mut(&mut g).wave_countdown = 277;
        let mut snds = Vec::new();
        for _ in 0..2 {
            step(&mut g, &mut fx);
            snds.extend(sounds(gb(&g)));
        }
        let warning = music_name(&g.music);
        let alarm = fx.alarm;
        gb_mut(&mut g).wave_countdown = 2;
        for _ in 0..3 {
            step(&mut g, &mut fx);
        }
        json!({"calm": calm, "warning": warning, "warning_sounds": snds, "attack": music_name(&g.music),
            "alarm": alarm, "aliens": gb(&g).aliens.len(), "warps": fx.warps.len()})
    });
    r.skip(3092, Skip::RemasterOnly, "timed cheats");
    r.skip_range(
        3093,
        3097,
        Skip::AppLevel,
        "HUD widgets (money label, slot art, menu button)",
    );
    r.skip(3098, Skip::RemasterOnly, "hidden next button");
    // T3099-T3101 (saving a running level): t85/save.rs.
}
