//! remaster: tank-6 data the sim needs but this repository does not carry
//! (docs/remaster-port/tank6-jaw-pets.md §1).
//!
//! The Abyss Jaw's mouth, the tank-6 creatures' body boxes and the tank-6
//! pets' clip tables and attachment points are numbers measured off the
//! remaster's sprite sheets (`<project>/data/tank6_geometry.json`); the
//! Jaw's hint lines are the remaster's text (the English keys of
//! `<project>/data/lang/vi_tank6.json`). Both are remaster content, so the
//! sim never embeds them: whoever has the decrypted project (the app with
//! `--remaster-project`, the functest harness) parses them and calls
//! [`install`] once. The sim stays free of I/O; without the data the Jaw
//! and the tank-6 pets fall back to their body centre and an empty hint.

use std::sync::OnceLock;

/// One Jaw sprite strip: its frame count and the mouth point of each frame
/// in the 640-px cell (drawn at 1/4 scale).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct JawStrip {
    pub frames: i32,
    pub mouth: Vec<(f64, f64)>,
}

/// A tank-6 creature sheet (`creatures.<sheet>`): drawn width, the mouth
/// and body box of each frame in the 320-px cell, and (Bubblefin) the
/// body scale of each growth stage.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CreatureSheet {
    pub draw_w: f64,
    pub mouth: Vec<(f64, f64)>,
    pub bounds: Vec<[f64; 4]>,
    pub scales: Vec<f64>,
}

/// One pet clip: its sheet frames, speed and whether it loops.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PetClip {
    pub frames: Vec<i32>,
    pub fps: f64,
    pub looping: bool,
}

/// An attachment point of a pet frame: one point, or several (Momo's food
/// slots).
#[derive(Debug, Clone, PartialEq)]
pub enum Socket {
    One((f64, f64)),
    Many(Vec<(f64, f64)>),
}

/// A tank-6 pet sheet: its clips by name and the sockets of every frame.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PetSheet {
    pub clips: Vec<(String, PetClip)>,
    pub sockets: Vec<Vec<(String, Socket)>>,
}

impl PetSheet {
    pub fn clip(&self, name: &str) -> Option<&PetClip> {
        self.clips.iter().find(|(k, _)| k == name).map(|(_, c)| c)
    }
}

/// `tank6_geometry.json`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Geometry {
    /// By clip name (`swim`, `turn`, ...).
    pub jaw: Vec<(String, JawStrip)>,
    /// By sheet name (`bubblefin`, `coralback`, `bellconch`).
    pub creatures: Vec<(String, CreatureSheet)>,
    /// By pet key (`momo`, `iris`, `taro`, `riff`, `puck`).
    pub pets: Vec<(String, PetSheet)>,
}

impl Geometry {
    pub fn jaw_strip(&self, clip: &str) -> Option<&JawStrip> {
        self.jaw.iter().find(|(k, _)| k == clip).map(|(_, s)| s)
    }
    pub fn creature(&self, sheet: &str) -> Option<&CreatureSheet> {
        self.creatures
            .iter()
            .find(|(k, _)| k == sheet)
            .map(|(_, s)| s)
    }
    pub fn pet(&self, key: &str) -> Option<&PetSheet> {
        self.pets.iter().find(|(k, _)| k == key).map(|(_, s)| s)
    }
}

/// Everything [`install`] takes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Assets {
    pub geo: Geometry,
    /// Candidate strings (the translation table's English keys); a hint
    /// is found among them by its hash.
    pub texts: Vec<String>,
}

static ASSETS: OnceLock<Assets> = OnceLock::new();

/// Install the tank-6 data (first call wins). True if this call set it.
pub fn install(a: Assets) -> bool {
    ASSETS.set(a).is_ok()
}

/// The installed data, if any.
pub fn get() -> Option<&'static Assets> {
    ASSETS.get()
}

/// The installed geometry, if any.
pub fn geo() -> Option<&'static Geometry> {
    get().map(|a| &a.geo)
}

/// 64-bit FNV-1a (the hash the app's remaster texts are looked up by).
pub fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// The installed string with this hash, or "" without one.
pub fn text(hash: u64) -> &'static str {
    get()
        .and_then(|a| a.texts.iter().find(|s| fnv1a(s.as_bytes()) == hash))
        .map_or("", String::as_str)
}
