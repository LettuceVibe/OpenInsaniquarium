//! t_80b_input: keys, mouse, touch, cheats. Clicks go straight to `Board::click` (the
//! remaster handles a press at once, outside the tick).

use super::*;
use crate::reg::Skip;
use insaniquarium_sim::Coin;
use insaniquarium_sim::alien::Alien;
use insaniquarium_sim::board::Input;

/// 2-3 with one alien of `kind` at (300, 150) and laser level `weapon`.
fn alien_board(kind: i32, weapon: i32) -> Board {
    let mut b = board(2, 3);
    let a = Alien::new(300, 150, kind, &mut b.rng);
    b.aliens.push(a);
    b.laser = weapon;
    b
}

/// Health lost by the first alien.
fn damage(b: &Board) -> f64 {
    b.aliens.first().map_or(0.0, |a| a.max_health - a.health)
}

/// Last swimming pet's widget centre.
fn last_pet_centre(b: &Board) -> (i32, i32) {
    let f = b.fish_pets.last().expect("pet");
    (f.widget_x + 40, f.widget_y + 40)
}

pub fn register(r: &mut Reg) {
    r.skip_range(
        3102,
        3106,
        Skip::RemasterOnly,
        "keyboard controls (Space pause, Tab speed, Esc menu)",
    );
    // "held" = the board's auto-feed hold (`feed_hold`, the remaster's `mouse_down`); the
    // app drains the event queue after every step (`drain_events`), and sends `HoldEnd`
    // when the button goes up.
    r.partial(3107, || {
        let mut b = board(1, 3);
        b.apply_inputs(&[Input::Click { x: 300, y: 200 }]);
        let f = &b.foods[0];
        let mut out = json!({"money": b.money, "food": b.foods.len(), "food_xy": [f.x, f.y],
            "sounds": sounds(&b), "held": b.feed_hold.is_some()});
        b.take_events();
        out["events_left"] = json!(b.events.len());
        b.apply_inputs(&[Input::HoldEnd]);
        out["held_after_release"] = json!(b.feed_hold.is_some());
        out
    });
    // "held" = the press reached the tank (here: dropped food). Through the
    // player's input path, which is where the view's y > 75 rule sits.
    r.run(3108, || {
        let mut b = board(1, 3);
        b.apply_inputs(&[Input::Click { x: 300, y: 75 }]);
        let y75 = json!([b.foods.len(), !b.foods.is_empty(), b.money]);
        let n = b.foods.len();
        b.apply_inputs(&[Input::Click { x: 300, y: 76 }]);
        json!({"y75": y75, "y76": [b.foods.len(), b.foods.len() > n, b.money]})
    });
    // "mouse": our board doesn't track the pointer (the remaster's hover tracking, T3113).
    r.partial(3109, || {
        let mut b = board(1, 3);
        b.apply_inputs(&[Input::SetPaused(true), Input::Click { x: 300, y: 200 }]);
        json!({"food": b.foods.len(), "money": b.money})
    });
    r.skip(3110, Skip::AppLevel, "screen-to-board transform");
    // T3111: t10/autofeed.rs.
    r.run(3112, || {
        let mut b = board(2, 3);
        b.coins.push(Coin::new(300, 200, 2));
        b.click(320, 230);
        let mut out = json!({"collected": b.coins[0].collected, "sounds": sounds(&b), "food": b.foods.len(), "money_now": b.money});
        for _ in 0..80 {
            b.step(&[]);
        }
        out["money_after_80_ticks"] = json!(b.money);
        out["coins_left"] = json!(b.coins.len());
        out
    });
    r.skip(
        3113,
        Skip::RemasterOnly,
        "hover-collect option and mouse tracking",
    );
    for (n, w) in [(3114, 2), (3115, 5), (3116, 10)] {
        r.partial(n, move || {
            let mut b = alien_board(1, w);
            b.click(380, 230);
            json!({"damage": damage(&b), "sounds": sounds(&b), "food": b.foods.len()})
        });
    }
    r.partial(3117, || {
        let mut b = alien_board(1, 2);
        b.click(100, 300);
        json!({"damage": damage(&b), "fx": {"shots": b.shots.len()}, "sounds_has_zap": sounds(&b).contains(&"zap")})
    });
    r.partial(3118, || {
        let mut b = alien_board(4, 2);
        b.click(100, 300);
        json!({"food": b.foods.len(), "money": b.money, "fx": {"shots": b.shots.len()}})
    });
    r.partial(3119, || {
        let mut b = board(5, 1);
        b.click(300, 200);
        let before = json!([b.foods.len(), b.money]);
        b.wave_countdown = 2;
        for _ in 0..3 {
            b.step(&[]);
        }
        let mut out = json!({"click_before_boss": before, "weapon": b.laser});
        let Some(boss) = &mut b.boss else { return out };
        boss.cooldown = 0;
        let (x, y) = (boss.widget_x + 80, boss.widget_y + 80);
        b.sounds.clear();
        b.click(x, y);
        let boss = b.boss.as_ref().unwrap();
        out["boss_damage"] = json!(boss.max_health - boss.health);
        out
    });
    r.partial(3120, || {
        let mut b = board(2, 3);
        b.add_pet(23);
        let (x, y) = last_pet_centre(&b);
        b.click(x, y);
        let w = b.fish_pets.last().unwrap();
        json!({"food": b.foods.len(), "sounds": sounds(&b), "eat": w.eat_timer, "glove": w.glove.is_some()})
    });
    r.partial(3121, || {
        let mut b = board(2, 3);
        b.add_pet(16);
        let amp = b.fish_pets.last_mut().unwrap();
        amp.coin_timer = amp.coin_interval;
        let (x, y) = last_pet_centre(&b);
        let mut steps = Vec::new();
        for _ in 0..3 {
            b.sounds.clear();
            b.click(x, y);
            steps.push(json!({"sounds": sounds(&b)}));
        }
        let coins: Vec<i32> = b.coins.iter().map(|c| c.kind).collect();
        json!({"coins": coins, "steps": steps})
    });
    r.partial(3122, || {
        let mut b = board(2, 3);
        b.add_pet(19);
        let (x, y) = last_pet_centre(&b);
        b.apply_inputs(&[Input::RightClick { x: 5, y: 400 }]);
        let food = b.foods.len();
        b.apply_inputs(&[Input::RightClick { x, y }]);
        let owned: Vec<usize> = (0..b.owned.len()).filter(|&i| b.owned[i]).collect();
        json!({"menus": b.pet_dialog.is_some() as i32, "food": food, "owned": owned})
    });
    // Owned: Presto and the four store pets; the remaster picks Walter from the menu.
    r.partial(3123, || {
        let mut b = board(2, 3);
        for id in 19..=23 {
            b.owned[id] = true;
        }
        b.add_pet(19);
        let (x, y) = last_pet_centre(&b);
        b.apply_inputs(&[Input::RightClick { x, y }]);
        let menus = b.pet_dialog.is_some() as i32;
        b.pet_dialog = None;
        b.presto_change(23);
        b.step(&[]);
        let now = b
            .fish_pets
            .iter()
            .find(|f| f.presto)
            .and_then(|f| fish_pet_id(f.kind));
        json!({"menus": menus, "pet_now": now})
    });
    r.skip_range(
        3124,
        3131,
        Skip::RemasterOnly,
        "touch input and the touch cheat prompt",
    );
    r.skip_range(
        3132,
        3198,
        Skip::RemasterOnly,
        "the remaster's cheat console",
    );
}
