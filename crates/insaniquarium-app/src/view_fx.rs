//! remaster: the in-level view's own effect lists (`native_view.gd`
//! `_consume_events`, `_process`, `_draw_shots`, `_draw_blood`), without
//! Bevy. The remaster's board only queues plain event records
//! (`Board::events`, docs/remaster-port/remaster-rules.md#5-board-events);
//! its view turns them into laser beams, crosshair shot marks, sparks,
//! booms, blood puffs, floating texts, warp holes and the red alarm wash,
//! ages them every frame and drops them when they expire. It also counts
//! the fish lost (the game-over summary) and times the win's applause.
//!
//! [`ViewFx`] is that state. The app feeds it each step's events and one
//! 28-ms tick of age; `scene.rs` draws it under remaster rules. The
//! remaster functest (`crates/harness/.../t80`) includes this file by path
//! next to `hud.rs`, so it may only use `insaniquarium_sim`, `std` and its
//! sibling `hud`.
//!
//! Spec: `docs/remaster-port/hud.md#5-view-effects`.

use super::hud::Glow;
use insaniquarium_sim::Board;
use insaniquarium_sim::board::Dialog;
use insaniquarium_sim::event::{Event, Val};

/// One view frame of the remaster at its tick rate: 28 ms.
pub const TICK: f64 = 0.028;

/// The applause plays this long after the "won" record (`create_timer(0.6)`).
pub const APPLAUSE_DELAY: f64 = 0.6;

/// The view reports the won level this long after the board is won
/// (`create_timer(0.8)` → `level_done(true)`).
pub const DONE_DELAY: f64 = 0.8;

/// The floating text over a Presto still recharging.
pub const RECHARGING: &str = "Recharging...";

/// A spark, boom or blood puff (`_effects`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectKind {
    Spark,
    Boom,
    Blood,
}

impl EffectKind {
    /// The remaster's `kind` string.
    pub fn name(self) -> &'static str {
        match self {
            EffectKind::Spark => "spark",
            EffectKind::Boom => "boom",
            EffectKind::Blood => "blood",
        }
    }

    /// Seconds it lives: blood 0.12, the others 0.6.
    fn life(self) -> f64 {
        if self == EffectKind::Blood { 0.12 } else { 0.6 }
    }
}

/// A beam, shot mark or warp hole: where, and its age in seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mark {
    pub x: f64,
    pub y: f64,
    pub age: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Effect {
    pub kind: EffectKind,
    pub x: f64,
    pub y: f64,
    pub age: f64,
}

/// A text floating up and fading over 1.1 s (`_float_text`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Floater {
    pub text: &'static str,
    pub x: f64,
    pub y: f64,
    pub age: f64,
    pub colour: [u8; 3],
}

/// What a timer asks the app to do when it runs out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cue {
    /// Play `SOUND_APPLAUSE`.
    Applause,
    /// The view's `level_done(won)`.
    LevelDone(bool),
}

/// The view's effect state for one level (`start` clears it).
#[derive(Debug, Clone, PartialEq)]
pub struct ViewFx {
    pub beams: Vec<Mark>,
    pub shots: Vec<Mark>,
    pub effects: Vec<Effect>,
    pub floaters: Vec<Floater>,
    pub warps: Vec<Mark>,
    /// Seconds of red alarm wash left (3 s from the wave warning).
    pub alarm: f64,
    /// Fish lost so far: "starved" and "eaten" records (`_lost_starved`,
    /// `_lost_eaten`).
    pub lost_starved: i32,
    pub lost_eaten: i32,
    /// The game-over dialog is up (`_over_dlg`).
    pub over_dialog: bool,
    /// The won level's report is scheduled (`_won_sent`).
    pub won_sent: bool,
    /// Pending timers: seconds left and what they do.
    pub timers: Vec<(f64, Cue)>,
    /// The pointer over the tank, as the view last passed it on
    /// (`mouse_move`: the board's `mouse_x`, `mouse_y`; (0, 0) at start).
    pub mouse: (i32, i32),
    /// The view's own stream for the blood puffs (the remaster uses
    /// Godot's global `randi()`; ours is a small xorshift, view-only).
    rng: u32,
}

impl Default for ViewFx {
    fn default() -> Self {
        ViewFx {
            beams: Vec::new(),
            shots: Vec::new(),
            effects: Vec::new(),
            floaters: Vec::new(),
            warps: Vec::new(),
            alarm: 0.0,
            lost_starved: 0,
            lost_eaten: 0,
            over_dialog: false,
            won_sent: false,
            timers: Vec::new(),
            mouse: (0, 0),
            rng: 0x2545_f491,
        }
    }
}

fn num(e: &Event, key: &str) -> Option<f64> {
    e.fields
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, v)| match *v {
            Val::F(f) => f,
            Val::I(i) => i as f64,
            Val::B(b) => f64::from(u8::from(b)),
            Val::S(_) => 0.0,
        })
}

impl ViewFx {
    /// A fresh level (`start`): every list empty, nothing counted. Pending
    /// timers belong to the scene tree, not the view, and keep running.
    pub fn restart(&mut self) {
        let timers = std::mem::take(&mut self.timers);
        *self = ViewFx {
            timers,
            ..ViewFx::default()
        };
    }

    fn randi(&mut self) -> u32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        x
    }

    /// Take a step's event records (`_consume_events`), then the board's
    /// end state: a lost board opens the game-over dialog once; a won one
    /// schedules its report once. Sounds are the sim's (`Board::sounds`),
    /// except the applause the "won" record schedules.
    pub fn consume(&mut self, events: &[Event], won: bool, over: bool) {
        self.consume_records(events);
        if over && !won {
            self.over_dialog = true;
        } else if won && !self.won_sent {
            self.won_sent = true;
            self.timers.push((DONE_DELAY, Cue::LevelDone(true)));
        }
    }

    /// [`Self::consume`] for a board: its records and its end state.
    pub fn consume_board(&mut self, b: &mut Board) {
        let ev = b.take_events();
        let over = b.dialog == Some(Dialog::GameOver);
        self.consume(&ev, b.level_complete, over);
    }

    fn consume_records(&mut self, events: &[Event]) {
        for e in events {
            let x = num(e, "x").unwrap_or(0.0);
            let y = num(e, "y").unwrap_or(0.0);
            let mark = |x, y| Mark { x, y, age: 0.0 };
            let effect = |kind, x, y| Effect {
                kind,
                x,
                y,
                age: 0.0,
            };
            match e.kind {
                "alien" => {
                    let kind = num(e, "kind").unwrap_or(0.0) as i32;
                    let wy = if matches!(kind, 5 | 6) { 280.0 } else { y };
                    if kind == 8 {
                        self.warps.push(mark(x - 10.0, y - 70.0));
                    } else if kind != 20 {
                        self.warps.push(mark(x + 30.0, wy - 40.0));
                    }
                }
                "warning" => self.alarm = 3.0,
                "hit" | "laser" => {
                    self.beams.push(mark(x, y));
                    self.shots.push(mark(x, y));
                    self.effects.push(effect(EffectKind::Spark, x, y));
                }
                "zap" => self.shots.push(mark(x, y)),
                "explosion" | "amp_boom" => {
                    self.effects
                        .push(effect(EffectKind::Boom, x + 80.0, y + 80.0))
                }
                "explode" => self.effects.push(effect(EffectKind::Spark, x, y)),
                "eaten" => {
                    self.lost_eaten += 1;
                    let n = 2 + self.randi() % 3;
                    for _ in 0..n {
                        let dx = f64::from(self.randi() % 20 + 15);
                        let dy = f64::from(self.randi() % 20 + 15);
                        self.effects.push(effect(EffectKind::Blood, x + dx, y + dy));
                    }
                }
                "starved" => self.lost_starved += 1,
                "recharging" => self.floaters.push(Floater {
                    text: RECHARGING,
                    x: x + 20.0,
                    y: y - 10.0,
                    age: 0.0,
                    colour: [255, 230, 128],
                }),
                "won" => self.timers.push((APPLAUSE_DELAY, Cue::Applause)),
                _ => {}
            }
        }
    }

    /// Age everything by `dt` seconds (`_process`, also while paused) and
    /// drop what expired; return the cues of the timers that ran out.
    pub fn advance(&mut self, dt: f64) -> Vec<Cue> {
        for f in &mut self.floaters {
            f.age += dt;
        }
        self.floaters.retain(|f| f.age < 1.1);
        for b in &mut self.beams {
            b.age += dt;
        }
        self.beams.retain(|b| b.age < 0.18);
        for s in &mut self.shots {
            s.age += dt;
        }
        self.shots.retain(|s| s.age < 14.0 * TICK);
        for e in &mut self.effects {
            e.age += dt;
        }
        self.effects.retain(|e| e.age < e.kind.life());
        for w in &mut self.warps {
            w.age += dt;
        }
        self.warps.retain(|w| w.age < 36.0 * TICK);
        self.alarm = (self.alarm - dt).max(0.0);
        let mut fired = Vec::new();
        self.timers.retain_mut(|(left, cue)| {
            *left -= dt;
            if *left <= 0.0 {
                fired.push(*cue);
                false
            } else {
                true
            }
        });
        fired
    }

    /// The red wash shows this frame (`floor(alarm · 4)` even).
    pub fn alarm_on(&self) -> bool {
        self.alarm > 0.0 && (self.alarm * 4.0).floor() as i64 % 2 == 0
    }

    /// The game-over summary's numbers (`_loss_summary`): `None` when no
    /// fish was lost; else whether starving was the bigger cause.
    pub fn loss(&self) -> Option<(i32, i32, bool)> {
        (self.lost_starved + self.lost_eaten > 0).then_some((
            self.lost_starved,
            self.lost_eaten,
            self.lost_starved >= self.lost_eaten,
        ))
    }

    /// The shot marks' crosshair glows in draw order (`_draw_shots`):
    /// frame `age / TICK / 2` while below 5, centred on the mark, tinted
    /// by the laser level.
    pub fn shot_glows(&self, laser: i32) -> Vec<(Glow, f64, f64)> {
        self.shots
            .iter()
            .filter_map(|s| {
                let col = (s.age / TICK) as i32 / 2;
                (col < 5).then_some((
                    Glow {
                        sheet: "IMAGE_CROSSHAIR",
                        col,
                        row: 0,
                        alpha: 255,
                        tint: shot_tint(laser),
                    },
                    s.x,
                    s.y,
                ))
            })
            .collect()
    }

    /// The sparks', booms' and blood puffs' cels: sheet, frame, centre and
    /// drawn width (`_draw`, `_draw_blood`). Blood shows frames 0..4 of
    /// `IMAGE_CHOMP` from its second tick; the others `IMAGE_EXPLOSION`.
    pub fn effect_cels(&self) -> Vec<(&'static str, i32, f64, f64, f64)> {
        self.effects
            .iter()
            .filter_map(|e| match e.kind {
                EffectKind::Blood => {
                    let f = (e.age / TICK) as i32 / 2 - 1;
                    (0..=4)
                        .contains(&f)
                        .then_some(("IMAGE_CHOMP", f, e.x + 15.0, e.y + 15.0, 30.0))
                }
                k => {
                    let boom = k == EffectKind::Boom;
                    let rate = if boom { 22.0 } else { 40.0 };
                    let f = ((e.age * rate).floor() as i32).min(9);
                    Some((
                        "IMAGE_EXPLOSION",
                        f,
                        e.x,
                        e.y,
                        if boom { 150.0 } else { 50.0 },
                    ))
                }
            })
            .collect()
    }
}

/// The game-over dialog's strings (`Dlg.make(..., "Oops!", ...)`,
/// `_loss_summary`): the remaster's own text, which this repository
/// doesn't carry. They are found by a 64-bit FNV-1a hash among the English
/// keys of the remaster project's translation table
/// (`<project>/data/lang/vi.json`, `{"strings": {english: ...}}`), so only
/// the hashes are committed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LossTexts {
    pub title: String,
    pub died: String,
    /// "%d starved, %d eaten."
    pub counts: String,
    pub tip_starved: String,
    pub tip_eaten: String,
}

const LOSS_HASHES: [u64; 5] = [
    0xf73e_8803_039a_d57d,
    0x2413_503a_8c63_d2f9,
    0x9c3d_a3dc_28fd_78a3,
    0xff66_c2d4_f18d_8573,
    0xd86b_6a77_a2e7_657d,
];

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

impl LossTexts {
    /// From candidate strings; `None` unless all five are found.
    pub fn from_strings<'a>(all: impl IntoIterator<Item = &'a str>) -> Option<Self> {
        let mut found: [Option<String>; 5] = Default::default();
        for s in all {
            let h = fnv1a(s.as_bytes());
            if let Some(i) = LOSS_HASHES.iter().position(|&x| x == h) {
                found[i] = Some(s.to_string());
            }
        }
        let [title, died, counts, tip_starved, tip_eaten] = found;
        Some(LossTexts {
            title: title?,
            died: died?,
            counts: counts?,
            tip_starved: tip_starved?,
            tip_eaten: tip_eaten?,
        })
    }

    /// From the remaster project at `dir`; `None` when it isn't there.
    pub fn load(dir: &std::path::Path) -> Option<Self> {
        let text = std::fs::read_to_string(dir.join("data/lang/vi.json")).ok()?;
        let v: serde_json::Value = serde_json::from_str(&text).ok()?;
        Self::from_strings(v.get("strings")?.as_object()?.keys().map(String::as_str))
    }

    /// The dialog's body: "All of your fish have died!", a newline, then
    /// the summary of `fx`'s losses (none when nothing was lost).
    pub fn body(&self, fx: &ViewFx) -> String {
        let mut out = format!("{}\n", self.died);
        if let Some((starved, eaten, more_starved)) = fx.loss() {
            let counts = self
                .counts
                .replacen("%d", &starved.to_string(), 1)
                .replacen("%d", &eaten.to_string(), 1);
            out.push_str(&counts);
            out.push('\n');
            out.push_str(if more_starved {
                &self.tip_starved
            } else {
                &self.tip_eaten
            });
        }
        out
    }
}

/// The view passes mouse input to the board (`_unhandled_input`): not while
/// paused, nor once the level is won or lost.
pub fn takes_input(b: &Board) -> bool {
    !b.paused && !b.level_complete && b.dialog != Some(Dialog::GameOver)
}

/// The crosshair's tint by laser level (`_shot_tint`).
pub fn shot_tint(level: i32) -> [u8; 3] {
    match level {
        3 | 10 => [255, 0, 0],
        4 => [255, 55, 0],
        5 => [255, 200, 0],
        6 => [125, 255, 90],
        7 => [10, 200, 35],
        8 => [5, 150, 250],
        9 => [160, 0, 255],
        12 => [235, 0, 215],
        2 | 11 => [50, 180, 200],
        _ => [255, 255, 255],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn laser_click_makes_beam_shot_and_spark() {
        let mut fx = ViewFx::default();
        fx.consume(&[Event::at("laser", 380.0, 230.0)], false, false);
        assert_eq!(
            (fx.beams.len(), fx.shots.len(), fx.effects.len()),
            (1, 1, 1)
        );
        // The beam lasts 0.18 s: gone after 7 ticks.
        for _ in 0..7 {
            fx.advance(TICK);
        }
        assert!(fx.beams.is_empty());
        assert_eq!(fx.shots.len(), 1);
    }

    #[test]
    fn applause_and_done_timers() {
        let mut fx = ViewFx::default();
        fx.consume(&[Event::new("won")], true, false);
        let mut cues = Vec::new();
        let mut t = 0;
        while cues.len() < 2 && t < 100 {
            t += 1;
            for c in fx.advance(TICK) {
                cues.push((t, c));
            }
        }
        assert_eq!(cues, vec![(22, Cue::Applause), (29, Cue::LevelDone(true))]);
    }

    #[test]
    fn warning_starts_the_alarm() {
        let mut fx = ViewFx::default();
        fx.consume(&[Event::new("warning")], false, false);
        fx.advance(TICK);
        assert!((fx.alarm - 2.972).abs() < 1e-9);
    }
}
