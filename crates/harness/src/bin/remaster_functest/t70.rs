//! Remaster modules t_70* (T2473–T3018): the Virtual Tank model (`t_70a`) and
//! store (`t_70b`), profiles / game data / board save (`t_70c`), storybook and
//! translation (`t_70d`), options and audio autoloads (`t_70e`).
//!
//! The Virtual Tank maps onto `virtual_tank.rs` (`VirtualTank`, `VtFish`) and
//! `vt_store.rs` (`build`, `special_fish`, `speech`, ...). Fish motion and
//! eating run on the Adventure `Board` in virtual mode in our port
//! (`docs/remaster-port/virtual-tank.md` §6), so the remaster's record-level
//! `step`/`step_feeding` tests are skipped as deviations.

pub(crate) mod model;
mod players;
mod profiles;
mod store;
mod story;

use crate::reg::{Reg, Skip};
use serde_json::{Map, Value};
use sexy_core::rand::MtRand;

/// Number of draws taken from a generator seeded with `seed` to reach `r`'s state.
pub fn draws(seed: u32, r: &MtRand) -> usize {
    let mut f = MtRand::new(seed);
    let mut n = 0;
    while &f != r {
        f.next_u31();
        n += 1;
        assert!(n < 1_000_000, "draw count not found");
    }
    n
}

/// Godot's `JSON.stringify` (compact, keys sorted) of a value.
fn godot_json(v: &Value, out: &mut String) {
    match v {
        Value::Object(o) => {
            let mut keys: Vec<&String> = o.keys().collect();
            keys.sort();
            out.push('{');
            for (i, k) in keys.into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&Value::String(k.clone()).to_string());
                out.push(':');
                godot_json(&o[k], out);
            }
            out.push('}');
        }
        Value::Array(a) => {
            out.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                godot_json(x, out);
            }
            out.push(']');
        }
        x => out.push_str(&x.to_string()),
    }
}

/// The remaster harness's `T.digest`: first 16 hex digits of the MD5 of the JSON text.
pub fn digest(v: &Value) -> String {
    let mut s = String::new();
    godot_json(v, &mut s);
    md5_hex(s.as_bytes())[..16].to_string()
}

fn md5_hex(data: &[u8]) -> String {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    let k: Vec<u32> = (0..64)
        .map(|i| ((i as f64 + 1.0).sin().abs() * 4_294_967_296.0) as u32)
        .collect();
    let mut msg = data.to_vec();
    let bits = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bits.to_le_bytes());
    let mut h: [u32; 4] = [0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476];
    for chunk in msg.chunks(64) {
        let m: Vec<u32> = chunk
            .chunks(4)
            .map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]))
            .collect();
        let [mut a, mut b, mut c, mut d] = h;
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let t = d;
            d = c;
            c = b;
            b = b.wrapping_add(
                a.wrapping_add(f)
                    .wrapping_add(k[i])
                    .wrapping_add(m[g])
                    .rotate_left(S[i]),
            );
            a = t;
        }
        h = [
            h[0].wrapping_add(a),
            h[1].wrapping_add(b),
            h[2].wrapping_add(c),
            h[3].wrapping_add(d),
        ];
    }
    h.iter()
        .flat_map(|w| w.to_le_bytes())
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A JSON object from `(key, value)` pairs.
pub fn obj<I: IntoIterator<Item = (String, Value)>>(it: I) -> Value {
    Value::Object(it.into_iter().collect::<Map<_, _>>())
}

/// Count occurrences into a `{key: n}` object.
pub fn hist<I: IntoIterator<Item = String>>(it: I) -> Value {
    let mut m = std::collections::BTreeMap::new();
    for k in it {
        *m.entry(k).or_insert(0i64) += 1;
    }
    obj(m.into_iter().map(|(k, v)| (k, Value::from(v))))
}

/// `vt_store::build` with the specials' preset names filled in, as the store
/// screen does (Deluxe's names, from the install's exe).
pub fn build(
    day: i64,
    seed: u32,
    up: &insaniquarium_sim::virtual_tank::Upgrades,
    backdrops: &[i32],
    specials: &[i32],
) -> insaniquarium_sim::vt_store::Stock {
    let mut s = insaniquarium_sim::vt_store::build(day, seed, up, backdrops, specials);
    s.name_specials(crate::reg::deluxe_special_names());
    s
}

/// `vt_store::special_fish` with its preset name (see [`build`]).
pub fn special_fish(r: &mut MtRand, id: i32) -> insaniquarium_sim::vt_store::FishOffer {
    let mut f = insaniquarium_sim::vt_store::special_fish(r, id);
    if let Some(n) = usize::try_from(id).ok().and_then(|i| crate::reg::deluxe_special_names().get(i)) {
        f.name = n.clone();
    }
    f
}

pub fn register(r: &mut Reg) {
    model::register(r);
    store::register(r);
    profiles::register(r);
    players::register(r);

    // t_70d: storybook, translation, pet descriptions, text layout.
    story::register(r);
    r.skip_range(
        2828,
        2857,
        Skip::RemasterOnly,
        "the remaster's translator (Vietnamese language files)",
    );
    r.skip_range(
        2858,
        2881,
        Skip::AppLevel,
        "pet names and descriptions live in the app (hatch/pet screen text)",
    );
    r.skip_range(
        2882,
        2886,
        Skip::RemasterOnly,
        "tank-6 pets (Momo, Iris, Taro, Riff, Puck)",
    );
    r.skip_range(
        2887,
        2888,
        Skip::AppLevel,
        "pet description lookup and line breaks are app text",
    );
    r.skip_range(
        2889,
        2894,
        Skip::AppLevel,
        "font fitting and word wrapping are app text layout",
    );

    // t_70e: options and audio autoloads.
    r.skip_range(
        2895,
        2905,
        Skip::AppLevel,
        "graphics/display options live in insaniquarium-app settings",
    );
    r.skip_range(
        2906,
        2908,
        Skip::RemasterOnly,
        "the remaster's adaptive/classic/phone layout system",
    );
    r.skip_range(
        2909,
        2933,
        Skip::AppLevel,
        "settings file and option application live in insaniquarium-app settings.rs",
    );
    r.skip_range(
        2934,
        3000,
        Skip::AppLevel,
        "sample loading, channels, throttling and volumes are app audio playback",
    );
    r.skip_range(
        3001,
        3018,
        Skip::AppLevel,
        "music playback/cross-fades are in the app (our music is mo3 track/order, music.rs)",
    );
}
