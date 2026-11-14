//! Smoke test: every built Adventure level runs for a long stretch of random
//! play (clicks, shop buys, money pushed up so everything gets bought)
//! without panicking. Not a fidelity test; the replays are.

use insaniquarium_sim::Board;
use insaniquarium_sim::board::Input;
use insaniquarium_sim::shop::Slot;
use sexy_core::rand::MtRand;

const SLOTS: [Slot; 11] = [
    Slot::Guppy,
    Slot::Breeder,
    Slot::FoodQuality,
    Slot::FoodQuantity,
    Slot::Carnivore,
    Slot::StarPotion,
    Slot::Starcatcher,
    Slot::Guppycruncher,
    Slot::Beetlemuncher,
    Slot::Ultravore,
    Slot::Weapon,
];

fn play(tank: i32, level: i32, pets: &[i32], seed: u32, ticks: u32) {
    let mut b = Board::start_level(MtRand::new(seed), MtRand::new(seed ^ 0x5eed), tank, level, pets);
    let mut r = MtRand::new(seed.wrapping_mul(31) + 7);
    for t in 0..ticks {
        let mut inputs = Vec::new();
        if t % 300 == 0 {
            b.money = b.money.max(20_000);
        }
        match r.next_u31() % 12 {
            0..=3 => inputs.push(Input::Click {
                x: (r.next_u31() % 640) as i32,
                y: (r.next_u31() % 480) as i32,
            }),
            4 => inputs.push(Input::Buy(SLOTS[(r.next_u31() % SLOTS.len() as u32) as usize])),
            5 => inputs.push(Input::DismissDialog),
            _ => {}
        }
        b.step(&inputs);
    }
}

#[test]
fn built_levels_survive_random_play() {
    for tank in 1..=4 {
        for level in 1..=5 {
            for (i, pets) in [vec![], vec![0, 1, 2], vec![9, 11, 17, 22]].iter().enumerate() {
                // Tank 4 runs longer: two waves (Bilaterus, pairs, re-rolls).
                let ticks = if tank == 4 { 9000 } else { 6000 };
                play(tank, level, pets, 1000 * tank as u32 + 10 * level as u32 + i as u32, ticks);
            }
        }
    }
}

/// The final battle (5-1): random clicks, half of them aimed at Cyrax or
/// an alien, so he takes damage and the minis and summoned waves die and
/// come back; the free egg is tried too.
#[test]
fn final_battle_survives_random_play() {
    for seed in 0..4u32 {
        let mut b = Board::start_level(MtRand::new(seed), MtRand::new(seed ^ 0x5eed), 5, 1, &[]);
        let mut r = MtRand::new(seed.wrapping_mul(31) + 7);
        let mut hit_boss = false;
        for t in 0..6000 {
            let mut inputs = Vec::new();
            if t % 300 == 0 {
                b.money = b.money.max(20_000);
            }
            let target = b
                .boss
                .iter()
                .chain(&b.aliens)
                .nth((r.next_u31() % 3) as usize)
                .map(|a| (a.widget_x + a.size() / 2, a.widget_y + a.size() / 2));
            match r.next_u31() % 12 {
                0..=4 => {
                    if let Some((x, y)) = target {
                        inputs.push(Input::Click { x, y });
                    }
                }
                5..=7 => inputs.push(Input::Click {
                    x: (r.next_u31() % 640) as i32,
                    y: (r.next_u31() % 480) as i32,
                }),
                8 => inputs.push(Input::Buy(Slot::EggPiece)),
                9 => inputs.push(Input::DismissDialog),
                _ => {}
            }
            b.step(&inputs);
            hit_boss |= b.boss.as_ref().is_some_and(|a| a.health < a.max_health);
        }
        assert!(hit_boss, "seed {seed}: Cyrax never took a hit");
    }
}
