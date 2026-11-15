//! Remaster modules t_80a..d: the in-game adventure screen (`native_view`): level setup
//! per mode, ticking, input, board events → sounds, game over / win, bonus rounds, shop
//! buttons and drawing. Our counterparts: `Board` (input, events, sounds), `Game` (screens,
//! music); drawing lives in insaniquarium-app.
//!
//! The remaster view is made with seed 7 (`h_80_view.gd`); boards here use the same seed
//! with the convention of `remaster_parity.rs` (`seed`, `seed ^ 0x5eed`). The remaster's
//! board tick (`board["tick"]`) is our `level_ticks` (ours `tick` also runs while paused).

mod draw;
mod events;
mod input;
mod setup;

/// The app's HUD state and glow rules (Bevy-free, shared with `scene.rs`).
#[allow(dead_code)]
#[path = "../../../../insaniquarium-app/src/hud.rs"]
mod hud;

/// The remaster view's own effect lists (Bevy-free, shared with the app).
#[allow(dead_code)]
#[path = "../../../../insaniquarium-app/src/view_fx.rs"]
mod view_fx;

use crate::reg::Reg;
use insaniquarium_sim::Board;
use insaniquarium_sim::difficulty::Difficulty;
use insaniquarium_sim::fish::FishKind;
use insaniquarium_sim::game::{Game, Screen};
use insaniquarium_sim::music::{ALIEN, MAIN, MusicState, Track};
use insaniquarium_sim::profile::Profile;
use insaniquarium_sim::shop::{SLOTS, Slot};
use insaniquarium_sim::sound::Sound;
use serde_json::{Map, Value, json};
use sexy_core::rand::MtRand;

pub fn register(r: &mut Reg) {
    setup::register(r);
    input::register(r);
    events::register(r);
    draw::register(r);
}

/// The remaster test view's seed.
const SEED: u32 = 7;

fn rngs() -> (MtRand, MtRand) {
    (MtRand::new(SEED), MtRand::new(SEED ^ 0x5eed))
}

/// An Adventure board at `tank`-`level` with `pets`, classic rules, at the
/// view's difficulty (the remaster's menu default "Normal", C06).
fn board_pets(tank: i32, level: i32, pets: &[i32]) -> Board {
    let (a, b) = rngs();
    let mut b = Board::start_level_with(crate::reg::RULES, a, b, tank, level, pets);
    b.rules = crate::reg::RULES;
    b.set_difficulty(Difficulty::Normal);
    b
}

fn board(tank: i32, level: i32) -> Board {
    board_pets(tank, level, &[])
}

/// A game opened at `tank`-`level` with a fresh profile (no pets), as the remaster's
/// view starts a level (with its music). Level 6 is the tank's bonus round.
fn game(tank: i32, level: i32) -> Game {
    let mut p = Profile::default();
    p.tank = tank;
    p.level = level;
    let (a, b) = rngs();
    let mut g = Game::new_with(crate::reg::RULES, p, a, b);
    if let Screen::Tank(b) = &mut g.screen {
        b.rules = crate::reg::RULES;
    }
    g.set_difficulty(Difficulty::Normal);
    g
}

fn gb(g: &Game) -> &Board {
    g.board().expect("tank screen")
}

fn gb_mut(g: &mut Game) -> &mut Board {
    match &mut g.screen {
        Screen::Tank(b) => b,
        _ => panic!("not on the tank screen"),
    }
}

/// The remaster's `Audio` name for one of our samples (the same sound file).
fn snd(s: Sound) -> &'static str {
    match s {
        Sound::DropFood => "drop",
        Sound::Slurp => "slurp",
        Sound::Slurp2 => "slurp2",
        Sound::Slurp3 => "slurp3",
        Sound::Points => "points",
        Sound::Points2 => "points2",
        Sound::Points3 => "points3",
        Sound::Points4 => "points4",
        Sound::Splash => "splash",
        Sound::Splash2 => "splash2",
        Sound::Splash3 => "splash3",
        Sound::Buy => "buy",
        Sound::Grow => "grew",
        Sound::Die => "starved",
        Sound::Buzzer => "buzz",
        Sound::Awooga => "warning",
        Sound::Roar => "roar",
        Sound::Roar2 => "roar2",
        Sound::Roar3 => "roar3",
        Sound::Zap => "zap",
        Sound::Zzam => "zzam",
        Sound::Ricochet => "ricochet",
        Sound::Hit => "hit",
        Sound::Chomp => "eat",
        Sound::Chomp2 => "eaten",
        Sound::Explode => "explosion",
        Sound::Explosion1 => "explosion1",
        Sound::Diamond => "diamond",
        Sound::Hatch => "won",
        Sound::Bubbles => "bubbles",
        Sound::NikoOpen => "nikoopen",
        Sound::NikoClose => "nikoclose",
        Sound::Pearl => "pearl",
        Sound::Punch => "punch130",
        Sound::Baby => "baby",
        Sound::Fart => "fart",
        Sound::Fart2 => "fart2",
        Sound::Sing => "sing",
        Sound::Unleash => "unleash",
        Sound::Sonar => "sonar",
        Sound::Heal => "revive",
        Sound::Eel1 => "eel1",
        Sound::Eel2 => "eel2",
        Sound::Eel3 => "eel3",
        Sound::TapGlass => "tapglass",
        Sound::Treasure => "chest",
        Sound::BonusCollect => "bonuscollect",
        Sound::Sfx => "punch",
        Sound::Guffaw => "guffaw",
        Sound::Missle => "missile",
        Sound::Interfer => "interfer",
        Sound::Rattle => "rattle",
        Sound::SplashBig => "splashbig",
        Sound::EvilLaff => "evillaff",
        Sound::Explosion4 => "explosion4",
        Sound::Crowned => "crowned",
        // Deluxe's button click (the Virtual Tank's sub-screens).
        Sound::ButtonClick => "buttonclick",
    }
}

/// This step's sounds, as remaster names.
fn sounds(b: &Board) -> Vec<&'static str> {
    b.sounds.iter().map(|p| snd(p.sound)).collect()
}

/// The remaster music name of what is playing: the alien song while it isn't fading out,
/// else the main track, named by its start order (`audio_manager.gd` MUSIC table).
fn music_name(m: &MusicState) -> String {
    let on = |t: &Track| t.playing && (t.volume > 0.0 || t.fade > 0.0);
    let a = &m.tracks[ALIEN as usize];
    if on(a) && a.fade >= 0.0 {
        return if a.order == 0 {
            "alien_intro".into()
        } else {
            "alien".into()
        };
    }
    let t = &m.tracks[MAIN as usize];
    if !on(t) {
        return String::new();
    }
    match t.order {
        0 => "world1".into(),
        12 => "world2".into(),
        25 => "world3".into(),
        37 => "world4".into(),
        45 => "menu".into(),
        49 => "vtank".into(),
        58 => "bonus".into(),
        o => format!("insaniq2_o{o}"),
    }
}

/// Fish counts by the remaster's kind names (only kinds present).
fn kinds(b: &Board) -> Value {
    let mut m = Map::new();
    for (k, n) in [
        ("fish", b.guppies.len()),
        ("oscar", b.carnivores.len()),
        ("breeder", b.breeders.len()),
        ("ultra", b.ultravores.len()),
        ("grubber", b.guppycrunchers.len()),
        ("gekko", b.beetlemunchers.len()),
        ("penta", b.starcatchers.len()),
    ] {
        if n > 0 {
            m.insert(k.into(), json!(n));
        }
    }
    Value::Object(m)
}

/// The shop bar as shown: {slot: "$price"} for revealed buttons.
fn hud(b: &Board) -> Value {
    let mut m = Map::new();
    for s in Slot::ALL {
        let i = s as usize;
        if b.shop.revealed[i] && b.shop.position[i].is_some() {
            m.insert(i.to_string(), json!(format!("${}", b.shop.price[i])));
        }
    }
    Value::Object(m)
}

/// Slots the level's bar uses.
/// The tank's shop bays (the remaster's `_buttons`, one per `BAY_ITEM[tank]` entry,
/// whatever the level): the slots the tank's bar lays out on its last level, where none
/// is unmapped. A level's unmapped and hidden slots are `hud`'s business.
fn slots(b: &Board) -> Vec<usize> {
    let bar = insaniquarium_sim::shop::Shop::adventure(b.tank, 5);
    (0..SLOTS).filter(|&i| bar.position[i].is_some()).collect()
}

/// Reveal every used slot and set the money (`unlock_all` in the remaster tests).
fn unlock_all(b: &mut Board, money: i32) {
    for s in Slot::ALL {
        b.shop.reveal(s, false);
    }
    b.money = money;
}

/// The message line's text while it shows (the remaster's `hint_text`).
fn hint(b: &Board) -> String {
    if b.message.visible() {
        b.message.text.clone()
    } else {
        String::new()
    }
}

/// The pet id of a swimming pet.
fn fish_pet_id(k: FishKind) -> Option<i32> {
    Some(match k {
        FishKind::Itchy => 2,
        FishKind::Prego => 3,
        FishKind::Zorf => 4,
        FishKind::Vert => 6,
        FishKind::Meryl => 8,
        FishKind::Wadsworth => 9,
        FishKind::Seymour => 10,
        FishKind::Shrapnel => 11,
        FishKind::Gumbo => 12,
        FishKind::Blip => 13,
        FishKind::Nimbus => 15,
        FishKind::Amp => 16,
        FishKind::Gash => 17,
        FishKind::Angie => 18,
        FishKind::Presto => 19,
        FishKind::Brinkley => 20,
        FishKind::Nostradamus => 21,
        FishKind::Stanley => 22,
        FishKind::Walter => 23,
        _ => return None,
    })
}

/// Every pet in the tank (floor and swimming), by id.
fn pet_ids(b: &Board) -> Vec<i32> {
    let mut v: Vec<i32> = b
        .pets
        .iter()
        .map(|p| p.id)
        .chain(b.fish_pets.iter().filter_map(|f| fish_pet_id(f.kind)))
        .collect();
    v.sort();
    v
}

fn pet_count(b: &Board) -> usize {
    b.pets.len() + b.fish_pets.len()
}

/// Every fish in the tank (not the pets).
fn fish_count(b: &Board) -> usize {
    b.guppies.len()
        + b.carnivores.len()
        + b.breeders.len()
        + b.ultravores.len()
        + b.guppycrunchers.len()
        + b.beetlemunchers.len()
        + b.starcatchers.len()
}

/// The remaster's file name for one of our backdrop images: the same pictures, renamed
/// (`GameData.VT_BACKDROPS` lists them in the original's order).
fn bg_name(tank: i32) -> &'static str {
    match hud::backdrop_images(tank).0 {
        "IMAGE_AQUARIUM2" => "aquarium2",
        "IMAGE_AQUARIUM3" => "aquarium_castle",
        "IMAGE_AQUARIUM4" => "aquarium3",
        "IMAGE_AQUARIUM5" => "aquarium4",
        "IMAGE_AQUARIUM6" => "aquarium6",
        _ => "aquarium1",
    }
}

/// The tank label's colour as a Godot colour (0..1 RGBA).
fn label_color(tank: i32) -> Value {
    let [r, g, b] = hud::label_colour(tank);
    json!([f64::from(r) / 255.0, f64::from(g) / 255.0, f64::from(b) / 255.0, 1.0])
}

/// Seconds of play after `ticks` 28-ms ticks.
fn elapsed(ticks: impl Into<i64>) -> f64 {
    (ticks.into() * 28) as f64 / 1000.0
}

/// The remaster's sheet name for one of our images (the same art: `IMAGE_SYLV` is "sylv").
fn sheet_name(sheet: &str) -> String {
    sheet.trim_start_matches("IMAGE_").to_lowercase()
}

/// The frame's glows in the remaster's `H.glows` form ("sheet cC rR aA.AA"): the
/// additive flashes over warps and aliens (`hud::creature_glows`).
fn glows(b: &Board) -> Vec<String> {
    hud::creature_glows(b)
        .into_iter()
        .map(|g| {
            format!(
                "{} c{} r{} a{:.2}",
                sheet_name(g.sheet),
                g.col,
                g.row,
                f64::from(g.alpha) / 255.0
            )
        })
        .collect()
}

/// The view takes the board's queued records at once (`_consume_events`
/// right after a click), without ageing them.
fn fx_take(fx: &mut view_fx::ViewFx, b: &mut Board) {
    fx.consume_board(b);
}

/// One view frame after a board tick: take the tick's records, then age a tick.
fn fx_tick(fx: &mut view_fx::ViewFx, b: &mut Board) -> Vec<view_fx::Cue> {
    fx_take(fx, b);
    fx.advance(view_fx::TICK)
}

/// The view's effect lists as `H.fx` reports them.
fn fx_json(fx: &view_fx::ViewFx) -> Value {
    let effects: Vec<&str> = fx.effects.iter().map(|e| e.kind.name()).collect();
    let floaters: Vec<&str> = fx.floaters.iter().map(|f| f.text).collect();
    json!({"warps": fx.warps.len(), "beams": fx.beams.len(), "shots": fx.shots.len(),
        "effects": effects, "floaters": floaters, "alarm": fx.alarm})
}

/// The frame's glow passes with their tints, in draw order: the creature
/// flashes (`hud::creature_glows`), then the view's shot marks.
fn view_glow_list(b: &Board, fx: &view_fx::ViewFx) -> Vec<hud::Glow> {
    let mut v = hud::creature_glows(b);
    v.extend(fx.shot_glows(b.laser).into_iter().map(|(g, _, _)| g));
    v
}

fn glow_str(g: &hud::Glow) -> String {
    format!(
        "{} c{} r{} a{:.2}",
        sheet_name(g.sheet),
        g.col,
        g.row,
        f64::from(g.alpha) / 255.0
    )
}

/// [`view_glow_list`] in the `H.glows` form.
fn view_glows(b: &Board, fx: &view_fx::ViewFx) -> Vec<String> {
    view_glow_list(b, fx).iter().map(glow_str).collect()
}

/// A glow's tint as a Godot colour.
fn tint_json(t: [u8; 3]) -> Value {
    json!([f64::from(t[0]) / 255.0, f64::from(t[1]) / 255.0, f64::from(t[2]) / 255.0, 1.0])
}
