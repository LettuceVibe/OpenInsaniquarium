//! Remaster modules t_50* (tank 6) and t_60* (the legacy TankCore prototype sim, its
//! responsive layout and its drawing).
//!
//! Tank 6 does not exist in our port: `Board::start_level` / `Shop::adventure` know tanks
//! 1-5 only, and none of its creatures (Bubblefin, Coralback, BellConch), the Abyss Jaw
//! (alien 28; `final_battle.rs` leaves it out) or pets 24-28 are implemented. No t_50 test
//! exercises behaviour shared with tanks 1-5, so all are skipped.
//!
//! TankCore (t_60a) is the remaster's separate seconds-based prototype rules engine with its
//! own non-MT RNG (`TankRng`), reached only with `--legacy`; it is not the game the remaster
//! plays, so its tests are skipped by default. With REMASTER_FUNCTEST_TANKCORE=1 its data
//! tables and deterministic rules are compared with our Board in `t50/core.rs`.

mod core;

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
    r.skip_range(
        1667,
        1681,
        Skip::RemasterOnly,
        "tank 6 levels (no tank 6 in the port)",
    );
    r.skip_range(
        1682,
        1699,
        Skip::RemasterOnly,
        "tank 6 creatures (Bubblefin/Coralback/BellConch)",
    );
    r.skip_range(
        1700,
        1729,
        Skip::RemasterOnly,
        "tank 6 creature hunger/steering",
    );
    r.skip_range(1730, 1735, Skip::RemasterOnly, "Coralback pearls (tank 6)");
    r.skip_range(1736, 1744, Skip::RemasterOnly, "BellConch (tank 6)");
    r.skip_range(
        1745,
        1754,
        Skip::RemasterOnly,
        "Bubblefin coins/bubbles (tank 6; Meryl's tank-6 rate included)",
    );
    r.skip_range(1755, 1763, Skip::RemasterOnly, "tank 6 creature animation");
    r.skip_range(1764, 1769, Skip::RemasterOnly, "tank 6 pearl clicks");
    r.skip_range(1770, 1780, Skip::RemasterOnly, "tank 6 dead-end check");
    r.skip(1781, Skip::RemasterOnly, "tank 6 nutrient bubbles");
    r.skip_range(
        1782,
        1795,
        Skip::RemasterOnly,
        "tank 6 wave tables/selectors 28-30",
    );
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
