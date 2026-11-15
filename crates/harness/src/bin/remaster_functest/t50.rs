//! Remaster modules t_50* (tank 6) and t_60* (the legacy TankCore prototype sim, its
//! responsive layout and its drawing).
//!
//! Tank 6 (remaster rules only): its levels and creatures (Bubblefin, Coralback,
//! BellConch) and wave tables are compared in `t50/tank6.rs` (T1667-T1795). The Abyss Jaw
//! (alien 28), pets 24-28 and the tank-6 view are still skipped.
//!
//! TankCore (t_60a) is the remaster's separate seconds-based prototype rules engine with its
//! own non-MT RNG (`TankRng`), reached only with `--legacy`; it is not the game the remaster
//! plays, so its tests are skipped by default. With REMASTER_FUNCTEST_TANKCORE=1 its data
//! tables and deterministic rules are compared with our Board in `t50/core.rs`.

mod core;
#[path = "../../../../insaniquarium-app/src/t6_data.rs"]
mod t6_data;
mod tank6;

use crate::reg::{Reg, Skip};

pub fn register(r: &mut Reg) {
    tank6(r);
    // TankCore is reached only through the remaster's `--legacy` tank view (main.gd); the
    // remaster players get is NativeTank. So its tests are not a target for our port and are
    // skipped. REMASTER_FUNCTEST_TANKCORE=1 still runs the comparison in `t50/core.rs`.
    if std::env::var_os("REMASTER_FUNCTEST_TANKCORE").is_some() {
        core::register(r);
    } else {
        r.skip_range(
            2000,
            2270,
            Skip::RemasterOnly,
            "the remaster's legacy TankCore prototype sim (only reachable with --legacy)",
        );
    }
    // t_60b: the remaster's responsive layout (tank widths, phone/notch profiles, touch
    // targets). Our 16:9 HD layout lives in insaniquarium-app.
    r.skip_range(
        2271,
        2389,
        Skip::RemasterOnly,
        "remaster responsive layout system (TankBounds/ResponsiveLayout)",
    );
    // t_60c: sprite sheets, tank art and the prototype tank view's drawing/HUD.
    r.skip_range(
        2390,
        2422,
        Skip::RemasterOnly,
        "remaster sprite-sheet / tank-art drawing helpers",
    );
    r.skip_range(
        2423,
        2472,
        Skip::RemasterOnly,
        "TankCore prototype tank view (HUD, effects, drawing)",
    );
}

fn tank6(r: &mut Reg) {
    // remaster: tank 6's geometry and hint lines, from the remaster's
    // project (as the app loads them).
    if let Some(dir) = tank6::project_dir() {
        t6_data::install(&dir);
    }
    tank6::register(r);
    r.skip_range(
        1796,
        1855,
        Skip::RemasterOnly,
        "Abyss Jaw (alien 28), incl. its final-boss variant (not in final_battle.rs)",
    );
    r.skip_range(
        1856,
        1922,
        Skip::RemasterOnly,
        "tank 6 pets 24-28 (Momo, Iris, Taro, Riff, Puck)",
    );
    r.skip_range(1923, 1963, Skip::RemasterOnly, "tank 6 view events/effects");
    r.skip_range(1964, 1999, Skip::RemasterOnly, "tank 6 drawing");
}
