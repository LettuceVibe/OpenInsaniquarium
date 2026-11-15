//! Remaster module t_00_selftest: harness self-checks.

use crate::reg::{Reg, Skip};
use serde_json::json;
use sexy_core::rand::MtRand;

pub fn register(r: &mut Reg) {
    r.skip(1, Skip::GodotOnly, "checks the remaster harness itself");
    // NativeRand is the remaster's MT19937 (same as Deluxe's MTRand): first three draws, seed 1.
    r.run(2, || {
        let mut m = MtRand::new(1);
        json!([m.next_u31(), m.next_u31(), m.next_u31()])
    });
    r.skip(3, Skip::GodotOnly, "Godot autoload nodes");
    r.skip(
        4,
        Skip::GodotOnly,
        "checks the remaster harness's value serialiser",
    );
}
