//! remaster: tank 6's data from the remaster's decrypted project
//! (`--remaster-project` / `INSANIQUARIUM_REMASTER_PROJECT`), handed to the
//! sim at startup (`insaniquarium_sim::tank6`). Bevy-free: the
//! `remaster_functest` harness includes this file too.
//!
//! - `data/tank6_geometry.json`: the creatures' mouth and pearl points per
//!   animation frame, draw widths, Bubblefin scales and clip timing.
//! - `data/lang/vi_tank6.json`: its English keys are the tank-6 hint lines.
//!   They are remaster text, so only their 64-bit FNV-1a hashes are here
//!   (as `view_fx::LossTexts` does).

use insaniquarium_sim::tank6::{self, ClipGeo, CreatureGeo, Geometry, Kind};
use serde_json::Value;
use std::path::Path;

/// Tank-6 hint ids and the hashes of their English lines.
const HINT_HASHES: [(i32, u64); 6] = [
    (100, 0x0fb7_97c7_23ec_64e2),
    (101, 0x528d_0ec0_44fc_dc4d),
    (102, 0xbbc0_4fad_2524_1b90),
    (103, 0x0317_4b42_4285_8472),
    (108, 0x7434_cd47_cd30_c751),
    (109, 0x42c6_9185_3839_2db8),
];

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// The raw geometry table at `dir`, if there.
pub fn geometry_json(dir: &Path) -> Option<Value> {
    let text = std::fs::read_to_string(dir.join("data/tank6_geometry.json")).ok()?;
    serde_json::from_str(&text).ok()
}

fn point(v: &Value) -> Option<[f64; 2]> {
    let a = v.as_array()?;
    Some([a.first()?.as_f64()?, a.get(1)?.as_f64()?])
}

fn creature(v: &Value) -> Option<CreatureGeo> {
    let clips = v.get("clips")?;
    let mut out = Vec::new();
    for c in tank6::Clip::ALL {
        let cv = clips.get(c.name())?;
        out.push(ClipGeo {
            frames: cv
                .get("frames")?
                .as_array()?
                .iter()
                .map(|f| f.as_f64().map(|x| x as i32))
                .collect::<Option<_>>()?,
            fps: cv.get("fps")?.as_f64()?,
            looped: cv.get("loop")?.as_bool()?,
        });
    }
    let mouth = v
        .get("mouth")?
        .as_array()?
        .iter()
        .map(point)
        .collect::<Option<_>>()?;
    let pearl_slots = v
        .get("pearl_slots")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .map(|s| {
                    s.as_array()
                        .map(|p| p.iter().filter_map(point).collect())
                        .unwrap_or_default()
                })
                .collect()
        })
        .unwrap_or_default();
    let scales = v
        .get("scales")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_f64).collect())
        .unwrap_or_default();
    Some(CreatureGeo {
        draw_w: v.get("draw_w")?.as_f64()?,
        clips: out,
        mouth,
        pearl_slots,
        scales,
    })
}

/// The creature geometry from the raw table.
pub fn geometry_from(v: &Value) -> Option<Geometry> {
    let cr = v.get("creatures")?;
    let creatures = Kind::ALL
        .iter()
        .map(|k| creature(cr.get(k.sheet())?))
        .collect::<Option<_>>()?;
    Some(Geometry { creatures })
}

/// The tank-6 hint lines found in the project's translation table.
pub fn hint_texts(dir: &Path) -> Vec<(i32, String)> {
    let Some(v) = std::fs::read_to_string(dir.join("data/lang/vi_tank6.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
    else {
        return Vec::new();
    };
    let Some(keys) = v.get("strings").and_then(Value::as_object) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for k in keys.keys() {
        let h = fnv1a(k.as_bytes());
        if let Some(&(id, _)) = HINT_HASHES.iter().find(|(_, x)| *x == h) {
            out.push((id, k.clone()));
        }
    }
    out.sort();
    out
}

/// Load tank 6's data from the project at `dir` and give it to the sim.
/// False when the geometry isn't there (the sim then uses its fallback).
pub fn install(dir: &Path) -> bool {
    tank6::install_texts(hint_texts(dir));
    match geometry_json(dir).as_ref().and_then(geometry_from) {
        Some(g) => {
            tank6::install_geometry(g);
            true
        }
        None => false,
    }
}
