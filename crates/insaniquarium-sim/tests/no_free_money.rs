//! Regression test for the remaster's "free money" bug (parity report):
//! the remaster refunds the food price whenever the pellet limit is hit,
//! even for pellets that were free (clicks while Gus is in the tank), so
//! every such click adds $5. The original refunds only with no aliens in
//! and no star potion armed (`food.md#dropping-food`), and Gus is an alien,
//! so feeding him at the limit must never pay out.

use insaniquarium_sim::Board;
use insaniquarium_sim::board::Input;
use sexy_core::rand::MtRand;

#[test]
fn feeding_gus_at_the_food_limit_pays_nothing() {
    let mut b = Board::start_level(MtRand::new(5), MtRand::new(6), 2, 3, &[]);
    // 2-3's first wave is Gus (kind 4); wait for him. Keep money up so
    // the fish survive and no one starves the wave timer.
    let mut t = 0;
    while !(b.has_aliens && b.aliens.iter().any(|a| a.kind == 4)) {
        b.money = b.money.max(500);
        let mut inputs = vec![Input::DismissDialog];
        if t % 40 == 0 {
            inputs.push(Input::DropFood { x: 300, y: 150 });
        }
        b.step(&inputs);
        t += 1;
        assert!(t < 6000, "Gus never arrived");
    }
    let start = b.money;
    // Many clicks per tick, away from Gus: each drops a free pellet until
    // the limit is reached; the rest hit the limit path.
    for _ in 0..100 {
        let clicks: Vec<Input> = (0..5).map(|i| Input::Click { x: 60 + 10 * i, y: 300 }).collect();
        b.step(&clicks);
        assert!(b.money <= start, "money went up to {} from {start} feeding Gus", b.money);
    }
}

#[test]
fn paid_pellets_at_the_limit_are_refunded_without_aliens() {
    // The legitimate refund: with no aliens in, a paid pellet that can't be
    // dropped gives its price back, so spamming clicks never loses money
    // beyond the pellets actually in the tank.
    let mut b = Board::start_level(MtRand::new(5), MtRand::new(6), 1, 2, &[]);
    b.money = 1000;
    for _ in 0..10 {
        let clicks: Vec<Input> = (0..5).map(|i| Input::Click { x: 100 + 40 * i, y: 300 }).collect();
        b.step(&clicks);
    }
    assert!(!b.has_aliens);
    let spent = 1000 - b.money;
    assert!(spent >= 0, "a refund never pays more than was spent");
    assert!(spent <= b.food_price * (b.foods.len() as i32 + 5), "spent {spent} for {} pellets", b.foods.len());
}
