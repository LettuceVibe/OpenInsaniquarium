//! Hold-to-auto-feed (T0530–T0534 `NativeTank.update_board`'s held-mouse drop,
//! T3111 the same through the view): a press goes to `Board::click` at once (the
//! remaster's `mouse_down`, outside the tick), then every tick the button stays
//! down steps the board with `Input::Hold` (the app sends one per tick) and the
//! release is `Input::HoldEnd`. docs/remaster-port/story-and-autofeed.md §2.

use super::*;
use insaniquarium_sim::board::Input;
use serde_json::json;

const HOLD: Input = Input::Hold { x: 300, y: 100 };

pub fn register(r: &mut Reg) {
    for (n, cap) in [(530, 1), (531, 3), (532, 6), (533, 10)] {
        r.run(n, move || {
            let mut b = level(5, 1, 2);
            for g in &mut b.guppies {
                g.hunger = 5000;
            }
            b.max_food = cap;
            b.wave_countdown = 100_000;
            b.click(300, 100);
            let mut seen = b.foods.len();
            let mut drops = Vec::new();
            for _ in 0..100 {
                b.step(&[HOLD]);
                for f in &b.foods[seen.min(b.foods.len())..] {
                    drops.push(json!([b.level_ticks, f.delay]));
                }
                seen = seen.max(b.foods.len());
            }
            b.step(&[Input::HoldEnd]);
            for _ in 0..39 {
                b.step(&[]);
            }
            assert!(b.foods.len() <= seen, "nothing more after release");
            json!({"auto_drops": drops, "pellets_total": seen, "money": b.money})
        });
    }
    r.run(534, || {
        let mut b = level(5, 1, 2);
        b.wave_countdown = 100_000;
        b.max_food = 5;
        b.click(300, 100);
        for _ in 0..60 {
            b.step(&[Input::Hold { x: 5, y: 5 }]);
        }
        let outside = b.foods.len();
        b.money = 3;
        for _ in 0..60 {
            b.step(&[HOLD]);
        }
        assert_eq!(outside, 1);
        json!({"pellets": b.foods.len(), "money": b.money})
    });
    // The view test (seed 7, 1-3, as t80's boards).
    r.run(3111, || {
        let mut b = Board::start_level(MtRand::new(7), MtRand::new(7 ^ 0x5eed), 1, 3, &[]);
        b.rules = crate::reg::RULES;
        b.max_food = 5;
        b.click(300, 200);
        for _ in 0..60 {
            b.step(&[Input::Hold { x: 300, y: 200 }]);
        }
        let mut out =
            json!({"money": b.money, "tick": b.level_ticks, "held": b.feed_hold.is_some()});
        b.step(&[Input::HoldEnd]);
        for _ in 0..29 {
            b.step(&[]);
        }
        out["money_30_ticks_after_release"] = json!(b.money);
        out
    });
}
