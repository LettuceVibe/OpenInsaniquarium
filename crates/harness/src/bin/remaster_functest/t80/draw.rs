//! t_80d_draw: drawing is the app's; only the sim data the draw tests read are compared.

use super::*;
use crate::reg::Skip;
use insaniquarium_sim::Coin;

/// An alien of `kind` made on 2-3: its health and widget size.
fn alien_stats(kind: i32, blip: bool) -> Value {
    let mut b = board(2, 3);
    let mut a = b.new_alien(300, 150, kind);
    if blip {
        b.add_pet(13);
        a.health = a.max_health * 0.5;
    }
    json!({"hp": a.health, "size": [a.size(), a.size()]})
}

pub fn register(r: &mut Reg) {
    r.skip_range(
        3321,
        3392,
        Skip::AppLevel,
        "fish and pet sprites, overlays and tooltips are drawn by the app (scene.rs)",
    );
    let cases = [1, 1, 1, 3, 4, 5, 5, 6, 7, 7, 7, 20, 22, 23, 24, 2, 2];
    for (i, k) in cases.into_iter().enumerate() {
        let n = 3393 + i as u32;
        if (22..=24).contains(&k) {
            r.skip(n, Skip::RemasterOnly, "tank-6 alien");
        } else {
            r.partial(n, move || alien_stats(k, n == 3409));
        }
    }
    r.partial(3410, || {
        let mut b = board(5, 1);
        b.wave_countdown = 2;
        for _ in 0..3 {
            b.step(&[]);
        }
        json!({"hp0": b.boss.as_ref().map(|a| a.max_health)})
    });
    r.skip_range(
        3411,
        3442,
        Skip::AppLevel,
        "sprites, effects, overlays, art and coin sizes are the app's",
    );
    // The pickup sound family when a coin of each kind is clicked.
    r.run(3443, || {
        let mut m = Map::new();
        for k in 1..=18 {
            let mut b = board(2, 3);
            b.coins.push(Coin::new(300, 200, k));
            b.click(320, 230);
            let fam = b.sounds.iter().find_map(|p| match p.sound {
                Sound::Points | Sound::Points2 | Sound::Points3 | Sound::Points4 => Some("coin"),
                Sound::Diamond => Some("diamond"),
                Sound::Pearl => Some("pearl"),
                Sound::Treasure => Some("chest"),
                _ => None,
            });
            m.insert(k.to_string(), json!(fam.unwrap_or("")));
        }
        Value::Object(m)
    });
    r.skip_range(
        3444,
        3446,
        Skip::AppLevel,
        "crosshair colour and shop icon art",
    );
}
