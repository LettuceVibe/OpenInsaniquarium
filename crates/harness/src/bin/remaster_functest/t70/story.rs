//! t_70d storybook (T2805–T2827): `story::StoryBook` (pages owned, the page a
//! bonus round earns, page turning). Page names, texts and pictures are game
//! content the app loads at runtime (insaniquarium-app `story.rs`); the
//! remaster's tank-6 pages 33–39 are not in the port.

use crate::reg::{Reg, Skip};
use insaniquarium_sim::story::{self, StoryBook};
use serde_json::{Value, json};
use sexy_core::rand::MtRand;

/// Godot's `RandomNumberGenerator` (PCG32, `pcg32_srandom_r` with Godot's
/// default stream) seeded like the remaster test's `_rng(s)`. Its `randi()`
/// is [`Self::next`].
pub struct GodotRng {
    state: u64,
    inc: u64,
}

impl GodotRng {
    pub fn new(seed: u64) -> Self {
        const DEFAULT_INC: u64 = 1_442_695_040_888_963_407;
        let mut r = GodotRng {
            state: 0,
            inc: (DEFAULT_INC << 1) | 1,
        };
        r.next();
        r.state = r.state.wrapping_add(seed);
        r.next();
        r
    }

    pub fn next(&mut self) -> u32 {
        let old = self.state;
        self.state = old
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(self.inc);
        let xorshifted = (((old >> 18) ^ old) >> 27) as u32;
        let rot = (old >> 59) as u32;
        xorshifted.rotate_right(rot)
    }
}

/// `Story.unlock_for_tank(prog, tank, rng)`: the page, or -2 for no page.
fn unlock(b: &mut StoryBook, tank: i32, store: i32, r: &mut GodotRng) -> i32 {
    b.unlock_for_tank_with(tank, store, &mut || r.next())
        .unwrap_or(-2)
}

pub fn register(r: &mut Reg) {
    // Only the page count is the sim's; the 33 names and texts are loaded by the
    // app, and the 40-page total includes the remaster's tank-6 pages.
    r.partial(2805, || json!({"pages": story::PAGES}));
    r.skip_range(
        2806,
        2807,
        Skip::AppLevel,
        "page titles and texts are game content the app loads at runtime (insaniquarium-app story.rs: the Deluxe exe's tables or the remaster's story.json); also lists the tank-6 pages",
    );
    r.skip_range(
        2808,
        2809,
        Skip::RemasterOnly,
        "Vietnamese page titles and texts",
    );
    r.run(2810, || {
        let mut b = StoryBook {
            mask: (1 << 0) | (1 << 7) | (1 << 31),
            ..StoryBook::default()
        };
        let owned: Vec<i32> = (0..40).filter(|&p| b.has_page(p)).collect();
        b.extra = true;
        json!({"owned": owned, "page 32 with extra": b.has_page(story::LAST)})
    });
    r.skip(
        2811,
        Skip::RemasterOnly,
        "tank-6 story pages 33-39 (tank 6 is not in the port)",
    );
    // "everything" counts the tank-6 pages.
    r.partial(2812, || {
        let n = |mask: u32, extra: bool| {
            StoryBook {
                mask,
                extra,
                last: 0,
            }
            .unlocked_count()
        };
        json!({"none": n(0, false), "three bits": n(7, false), "all 32": n(u32::MAX, false),
            "all 32 + extra": n(u32::MAX, true), "only extra": n(0, true)})
    });
    r.skip(
        2813,
        Skip::RemasterOnly,
        "case 4 owns a tank-6 page (t6_story); the other four cases are T2812's counts and T4107/T4108",
    );
    r.run(2814, || {
        let mut out = serde_json::Map::new();
        for st in 0..6 {
            let row: Vec<bool> = (20..24).map(|p| story::owns_bonus_pet(st, p)).collect();
            out.insert(st.to_string(), json!(row));
        }
        Value::Object(out)
    });
    for tank in 1..=4 {
        r.run(2814 + tank as u32, move || {
            let mut b = StoryBook::default();
            let mut rng = GodotRng::new(100 + tank as u64);
            let pages: Vec<i32> = (0..10).map(|_| unlock(&mut b, tank, 0, &mut rng)).collect();
            json!({"pages": pages, "mask": b.mask})
        });
    }
    r.run(2819, || {
        let mut b = StoryBook::default();
        let out: Vec<i32> = (0..8)
            .map(|_| unlock(&mut b, 2, 4, &mut GodotRng::new(1)))
            .collect();
        json!(out)
    });
    r.run(2820, || {
        let mut b = StoryBook::default();
        let out: Vec<i32> = [0, 5, 7, -1]
            .into_iter()
            .map(|t| unlock(&mut b, t, 0, &mut GodotRng::new(1)))
            .collect();
        assert_eq!(b, StoryBook::default());
        json!(out)
    });
    r.skip(
        2821,
        Skip::RemasterOnly,
        "tank-6 bonus rounds and their story pages",
    );
    r.run(2822, || {
        let mut b = StoryBook {
            mask: u32::MAX,
            ..StoryBook::default()
        };
        let first = unlock(&mut b, 3, 6, &mut GodotRng::new(1));
        let mut rng = GodotRng::new(77);
        let later: Vec<i32> = (0..200).map(|_| unlock(&mut b, 3, 6, &mut rng)).collect();
        json!({"first": first, "next 10": later[..10], "min": later.iter().min(), "max": later.iter().max()})
    });
    r.run(2823, || {
        let mut b = StoryBook {
            mask: u32::MAX,
            ..StoryBook::default()
        };
        let mut rng = GodotRng::new(78);
        let later: Vec<i32> = (0..300).map(|_| unlock(&mut b, 1, 5, &mut rng)).collect();
        assert!(!b.extra);
        json!({"first 10": later[..10], "min": later.iter().min(), "max": later.iter().max()})
    });
    // Without supplied dice: the game's own roll (`StoryBook::unlock_for_tank`
    // with an MT stream, as `Game` passes it).
    r.run(2824, || {
        let mut b = StoryBook {
            mask: 0b11111 | (1 << 24) | (1 << 25),
            ..StoryBook::default()
        };
        let p = b.unlock_for_tank(1, 0, &mut MtRand::new(1));
        json!(matches!(p, Some(0..=4 | 24 | 25)))
    });
    // The keys that reach the tank-6 pages (33 and 39) have no counterpart.
    r.partial(2825, || {
        let b = StoryBook {
            mask: (1 << 2) | (1 << 9) | (1 << 30),
            ..StoryBook::default()
        };
        json!({"next from 2": b.step(2, 1), "next from 9": b.step(9, 1),
            "stay on owned": b.step(9, 0), "open on unowned 5": b.step(5, 0)})
    });
    r.run(2826, || {
        let one = StoryBook {
            mask: 16,
            ..StoryBook::default()
        };
        let none = StoryBook::default();
        json!([
            one.step(4, 1),
            one.step(4, -1),
            none.step(7, 1),
            none.step(7, 0)
        ])
    });
    r.skip(
        2827,
        Skip::AppLevel,
        "the page → picture table is the app's (insaniquarium-app story.rs `picture`, Deluxe IMAGE_SCL_* ids); also lists the tank-6 pages",
    );
}
