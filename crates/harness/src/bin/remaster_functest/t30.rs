//! Remaster module t_30_pets: every pet 0-28 (spawning, walking pets, coin pickup,
//! clicks, timed abilities, fighters, helpers, reactions to aliens).
//!
//! The remaster tests call `NativeTank.update_pet(board, pet)` on one pet in isolation.
//! Our walking pets (`OtherTypePet`: 0, 1, 5, 7, 14) have a public, self-contained
//! `Pet::update`, so those tests drive it directly ([`pet_tick`], which banks what it
//! picked up the way `Board::update_pet` does) and nothing else in the tank moves.
//! The fish-shaped pets run through the board's single-pet hooks ([`step`]: the
//! board's counters advance and only the pets update), so nothing else in the tank
//! moves either.

mod fishpets;
mod walkers;

use crate::reg::Reg;
use insaniquarium_sim::alien::Alien;
use insaniquarium_sim::board::{Board, Dialog};
use insaniquarium_sim::fish::FishKind;
use insaniquarium_sim::pet::{Pet, PetOut};
use insaniquarium_sim::sound::Sound;
use insaniquarium_sim::{Coin, Fish};
use serde_json::{Value, json};
use sexy_core::rand::MtRand;

/// remaster `H.board(seed, tank)`: a bare Adventure board with $200 and no waves.
fn lab(seed: u32, tank: i32) -> Board {
    let mut b = Board::new(MtRand::new(seed), MtRand::new(seed));
    b.rules = crate::reg::RULES;
    b.tank = tank;
    b.money = 200;
    // Most scenarios have no fish: an open dialog skips the board's "no fish left"
    // game over (it only fires with no dialog up) without pausing the object pass.
    b.dialog = Some(Dialog::OutOfMoney);
    b
}

fn is_walker(id: i32) -> bool {
    matches!(id, 0 | 1 | 5 | 7 | 14)
}

/// remaster `H.pet(b, id, x, y)`: a pet made at (x, y) without position draws; a walker
/// starts in wander state 0. Returns its index in `pets` / `fish_pets`.
fn pet_at(b: &mut Board, id: i32, x: i32, y: i32) -> usize {
    b.add_pet_at(id, Some((x, y)), id == 19);
    if is_walker(id) {
        let p = b.pets.last_mut().unwrap();
        // Our Niko always sits at his tank's fixed spot; the remaster test asks for
        // him at (x, y).
        if id == 1 {
            place(p, f64::from(x), f64::from(y));
        }
        p.mode = 0;
        b.pets.len() - 1
    } else {
        b.fish_pets.len() - 1
    }
}

fn place(p: &mut Pet, x: f64, y: f64) {
    (p.x, p.y) = (x, y);
    (p.widget_x, p.widget_y) = (x as i32, y as i32);
}

/// remaster `add_fish`: a guppy (`Fish::Init`'s 6 draws, no shadow).
fn add_fish(b: &mut Board, x: i32, y: i32) -> usize {
    let mut f = Fish::new(x, y, &mut b.rng);
    f.announces = false;
    b.guppies.push(f);
    b.guppies.len() - 1
}

/// remaster `H.alien`: an alien held at exactly (x, y).
fn alien(b: &mut Board, x: i32, y: i32, kind: i32) -> usize {
    let mut a = Alien::new(x, y, kind, &mut b.rng);
    (a.x, a.y) = (f64::from(x), f64::from(y));
    (a.widget_x, a.widget_y) = (x, y);
    b.aliens.push(a);
    b.has_aliens = true;
    b.aliens.len() - 1
}

/// remaster `add_coin`: our board keeps pearls (15) and Meryl's notes (16) on their
/// own lists.
fn add_coin(b: &mut Board, x: i32, y: i32, kind: i32) {
    match kind {
        15 => b.pearls.push(Coin::new_pearl(x, y)),
        16 => b.notes.push(Coin::new(x, y, 16)),
        _ => b.coins.push(Coin::new(x, y, kind)),
    }
}

fn ncoins(b: &Board) -> usize {
    b.coins.len() + b.pearls.len() + b.notes.len()
}

/// Every coin-like object, in the remaster's single-list sense.
fn all_coins(b: &Board) -> Vec<&Coin> {
    b.coins.iter().chain(&b.pearls).chain(&b.notes).collect()
}

/// The remaster's event name for one of our sounds (its events are mostly sounds).
fn ev(s: Sound) -> Option<&'static str> {
    Some(match s {
        Sound::Punch => "itchy",
        Sound::NikoOpen => "niko_open",
        Sound::NikoClose => "niko_close",
        Sound::Eel1 => "amp_boom",
        Sound::Eel2 => "eel2",
        Sound::Eel3 => "eel3",
        Sound::Sonar => "sonar",
        Sound::Sing => "sing",
        Sound::Unleash => "unleash",
        Sound::Baby | Sound::Fart | Sound::Fart2 => "birth",
        Sound::Heal => "revive",
        Sound::Sfx => "punch",
        Sound::Rattle => "rattle",
        // The remaster logs one "explosion" per death; Deluxe plays two samples.
        Sound::Explode => "explosion",
        Sound::Explosion4 => "snd_explosion4",
        Sound::Chomp | Sound::Chomp2 => "eaten",
        _ => return None,
    })
}

/// The mapped events of the sounds played since they were last cleared.
/// Fighter-pet hits come from `punch_marks` (one "itchy" per hit, as the remaster
/// logs them), not from their throttled PUNCH sound.
fn events(b: &Board) -> Vec<&'static str> {
    let mut o = Vec::new();
    for i in 0..=b.sounds.len() {
        let mut punch_sound = false;
        for &(at, played) in &b.punch_marks {
            if at == i {
                o.push("itchy");
                punch_sound |= played;
            }
        }
        if let Some(p) = b.sounds.get(i).filter(|_| !punch_sound) {
            o.extend(ev(p.sound));
        }
    }
    o
}

/// One remaster `H.run` tick (`b["tick"] += 1`, then `update_pet` on the pet):
/// the board's counters advance and only the pets update (`Board::update_pets_only`);
/// returns the tick's mapped events.
fn step(b: &mut Board) -> Vec<&'static str> {
    b.advance_clock();
    b.update_pets_only();
    events(b)
}

/// A walking pet's own update, as `Board::update_pet` runs it: the pickup is banked,
/// Rufus's hits come off the alien's health, Niko's pearl appears, Rhubarb's flings
/// launch the fish. Returns the update's output for the test to log.
fn pet_tick(b: &mut Board, i: usize) -> PetOut {
    let mut out = PetOut::default();
    let fish: Vec<(i32, i32)> = b.guppies.iter().map(|f| (f.widget_x, f.widget_y)).collect();
    b.pets[i].update(
        b.has_aliens,
        &b.aliens,
        &b.coins,
        &fish,
        &mut b.rng,
        &mut out,
    );
    for &(f, vy) in &out.flings {
        b.guppies[f].vy = vy;
        b.guppies[f].vy_damp_timer = 50;
    }
    for &(a, damage) in &out.hits {
        b.aliens[a].health -= damage;
    }
    if let Some(ci) = out.picked {
        let c = b.coins.remove(ci);
        b.money = (b.money + c.value() * c.multiplier).min(9_999_999);
    }
    if let Some((x, y)) = out.pearl {
        b.pearls.push(Coin::new_pearl(x, y));
    }
    out
}

/// Our pet id of a fish-shaped pet.
fn fish_pet_id(f: &Fish) -> i32 {
    use insaniquarium_sim::itchy::*;
    match f.kind {
        FishKind::Prego => PREGO,
        FishKind::Vert => VERT,
        FishKind::Zorf => ZORF,
        FishKind::Meryl => MERYL,
        FishKind::Wadsworth => WADSWORTH,
        FishKind::Seymour => SEYMOUR,
        FishKind::Shrapnel => SHRAPNEL,
        FishKind::Gumbo => GUMBO,
        FishKind::Blip => BLIP,
        FishKind::Nimbus => NIMBUS,
        FishKind::Amp => AMP,
        FishKind::Gash => GASH,
        FishKind::Angie => ANGIE,
        FishKind::Presto => insaniquarium_sim::presto::PRESTO,
        FishKind::Brinkley => BRINKLEY,
        FishKind::Nostradamus => NOSTRADAMUS,
        FishKind::Stanley => STANLEY,
        FishKind::Walter => WALTER,
        FishKind::Itchy => ITCHY,
        _ => -1,
    }
}

/// remaster `H.watch`: n board ticks; every mapped event and every new coin, food
/// pellet and guppy as `[tick, what, ...]`. `pre` runs before each tick (to hold a
/// fish's hunger, say).
fn watch(b: &mut Board, n: u32, mut pre: impl FnMut(&mut Board)) -> Vec<Value> {
    let mut log = Vec::new();
    for _ in 0..n {
        pre(b);
        let (nc, np, nn) = (b.coins.len(), b.pearls.len(), b.notes.len());
        let (nf, ng) = (b.foods.len(), b.guppies.len());
        let evs = step(b);
        let t = b.tick;
        for e in evs {
            log.push(json!([t, "event", e]));
        }
        let new_coins = b
            .coins
            .iter()
            .skip(nc)
            .chain(b.pearls.iter().skip(np))
            .chain(b.notes.iter().skip(nn));
        for c in new_coins {
            log.push(json!([t, "coin", c.kind, c.widget_x, c.widget_y]));
        }
        for f in b.foods.iter().skip(nf) {
            log.push(json!([t, "food", f.kind, f.motion, f.widget_x, f.widget_y]));
        }
        for g in b.guppies.iter().skip(ng) {
            log.push(json!([t, "fish", g.widget_x, g.widget_y]));
        }
    }
    log
}

fn pos(x: f64, y: f64, vx: f64, vy: f64) -> Value {
    json!([x, y, vx, vy])
}

pub fn register(r: &mut Reg) {
    walkers::register(r);
    fishpets::register(r);
}
