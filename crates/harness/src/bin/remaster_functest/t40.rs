//! Remaster modules t_40a_aliens, t_40b_waves_missiles, t_40c_shop: every alien
//! type, laser hits, waves and warnings, missiles, the shop of every tank and level,
//! egg pieces and winning.
//!
//! The remaster tests mostly call one `NativeTank` step on a bare board. Here an
//! alien's step is `Alien::update` (one full tick: hunt/wander, eat test, move,
//! timers, animation) and a board's is `Board::update`. A bare board with no fish
//! would end the game at once, so board-level scenarios open a dialog first
//! ([`hold`]): `Board::update` skips its "no fish left" check while a dialog is up
//! without pausing the object pass.

mod aliens;
mod shop;
mod waves;

use crate::reg::Reg;
use insaniquarium_sim::Fish;
use insaniquarium_sim::alien::Alien;
use insaniquarium_sim::board::{Board, Dialog};
use insaniquarium_sim::shop::Shop;
use sexy_core::rand::MtRand;

pub fn register(r: &mut Reg) {
    aliens::register(r);
    waves::register(r);
    shop::register(r);
}

/// remaster `H.bare(seed, tank, stage)`: an empty board ($200, the level's shop,
/// no wave selector, no fish, no draws).
fn bare(seed: u32, tank: i32, level: i32) -> Board {
    let mut b = Board::new(MtRand::new(seed), MtRand::new(seed ^ 0x5eed));
    b.rules = crate::reg::RULES;
    b.tank = tank;
    b.level = level;
    b.money = 200;
    b.shop = Shop::adventure(tank, level);
    // remaster `new_board` (C05).
    b.shop.unlock_at_creation();
    b
}

/// remaster `H.level(seed, tank, stage)`: the board as the level starts.
fn level(seed: u32, tank: i32, level: i32) -> Board {
    let mut b = Board::start_level_with(crate::reg::RULES, 
        MtRand::new(seed),
        MtRand::new(seed ^ 0x5eed),
        tank,
        level,
        &[],
    );
    b.rules = crate::reg::RULES;
    b
}

/// Keep a fishless board running (see the module doc).
fn hold(b: &mut Board) {
    b.dialog = Some(Dialog::OutOfMoney);
}

/// remaster `H.fish`: a guppy from `Fish::Init`'s 6 draws (no shadow draw).
fn fish(b: &mut Board, x: i32, y: i32, stage: i32) -> usize {
    let mut f = Fish::new(x, y, &mut b.rng);
    f.stage = stage;
    b.guppies.push(f);
    b.guppies.len() - 1
}

/// remaster `H.alien`: an alien ready to act (no warp, eat delay or hit cooldown)
/// unless `raw`.
fn new_alien(rng: &mut MtRand, kind: i32, x: i32, y: i32, raw: bool) -> Alien {
    let mut a = Alien::new(x, y, kind, rng);
    a.remaster = true;
    if !raw {
        a.warp = 0;
        a.eat_delay = 0;
        a.cooldown = 0;
    }
    a
}

/// [`new_alien`] added to the board's alien list; returns its index.
fn alien(b: &mut Board, kind: i32, x: i32, y: i32, raw: bool) -> usize {
    let a = new_alien(&mut b.rng, kind, x, y, raw);
    b.aliens.push(a);
    b.has_aliens = true;
    b.aliens.len() - 1
}

/// remaster `H.types`: alien kinds, 8 per bilaterus, 21 for the boss.
fn types(b: &Board) -> Vec<i32> {
    let mut v: Vec<i32> = b.aliens.iter().map(|a| a.kind).collect();
    v.extend(b.bilaterus.iter().map(|_| 8));
    if b.boss.is_some() {
        v.push(21);
    }
    v
}

/// remaster `H.coins`: `[kind, ix, iy]` per coin.
fn coins(b: &Board) -> Vec<[i32; 3]> {
    b.coins
        .iter()
        .map(|c| [c.kind, c.widget_x, c.widget_y])
        .collect()
}
