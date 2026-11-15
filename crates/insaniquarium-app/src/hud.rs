//! The tank screen's HUD state and glow rules without Bevy: shop-button
//! labels, states and positions, the money counter, the "Tank n-m" label
//! colour, the backdrop, and the additive flashes drawn over aliens and
//! warps. [`crate::scene`] draws from these; the remaster functest
//! (`crates/harness/.../t80`) includes this file by path, like
//! `vt_text.rs`, so it may only use `insaniquarium_sim` (and `std`).
//!
//! Spec: `docs/re/sim/shop-bar.md#button-art`, `docs/remaster-port/hud.md`.

use insaniquarium_sim::Board;
use insaniquarium_sim::alien::{Alien, Warp};
use insaniquarium_sim::shop::{BUTTON_X, Slot};

/// A slot at its cap: the button reads MAX and is disabled (`0x00534450`).
/// Food quality at 2, quantity at 9, the laser at 12. remaster: an armed
/// star potion's button also reads MAX until the potion is dropped
/// (`NativeTank.shop_available`).
pub fn maxed(b: &Board, slot: Slot) -> bool {
    match slot {
        Slot::FoodQuality => b.food_level >= 2,
        Slot::FoodQuantity => b.max_food >= 9,
        Slot::Weapon => b.laser >= 12,
        Slot::StarPotion => b.rules.remaster && b.potion_armed,
        _ => false,
    }
}

/// A shop button is disabled exactly while it reads MAX.
pub fn disabled(b: &Board, slot: Slot) -> bool {
    maxed(b, slot)
}

/// Button price text: `$n`, or MAX at a cap (`0x00534450`); empty for a
/// price below 1.
pub fn price_text(b: &Board, slot: Slot) -> String {
    let price = b.shop.price[slot as usize];
    if maxed(b, slot) {
        "MAX".into()
    } else if price > 0 {
        format!("${price}")
    } else {
        String::new()
    }
}

/// remaster: a revealed button whose item is MAXed or costs more than the
/// money in hand is dimmed: its icon tinted (140, 140, 153) at alpha 204,
/// the button itself (153, 153, 179) (`native_view._update_hud`, the
/// slot icon and disc modulate). Deluxe draws every button alike.
pub fn dimmed(b: &Board, slot: Slot) -> bool {
    b.rules.remaster && (maxed(b, slot) || b.money < b.shop.price[slot as usize])
}

/// [`dimmed`]'s icon tint and alpha.
pub const DIM_ICON: ([u8; 3], i32) = ([140, 140, 153], 204);

/// [`dimmed`]'s button tint.
pub const DIM_DISC: [u8; 3] = [153, 153, 179];

/// The food-quantity button's number, while the button is revealed:
/// pellets after the next upgrade, `min(qty + 1, 9)`, and none at MAX
/// (Deluxe). remaster: `qty + 1` always, so the capped button reads "10"
/// over MAX (`native_view._update_hud`).
pub fn quantity_digit(b: &Board) -> Option<i32> {
    if !b.shop.revealed[Slot::FoodQuantity as usize] {
        return None;
    }
    if b.rules.remaster {
        Some(b.max_food + 1)
    } else if maxed(b, Slot::FoodQuantity) {
        None
    } else {
        Some((b.max_food + 1).min(9))
    }
}

/// A shop button's left edge on the bar, if the level lays the slot out.
pub fn slot_x(b: &Board, slot: Slot) -> Option<i32> {
    b.shop.position[slot as usize].map(|p| BUTTON_X[p])
}

/// The money counter's text.
pub fn money_text(money: i32) -> String {
    money.to_string()
}

/// The backdrop number SetupShop picks per tank (`0x00541200`): tanks
/// 1, 2 → 1, 2; 3 → 4; 4 → 5; 5 → 6. `static`.
pub fn backdrop(tank: i32) -> i32 {
    match tank {
        2 => 2,
        3 => 4,
        4 => 5,
        5 => 6,
        _ => 1,
    }
}

/// The tank's aquarium and mask images ([`backdrop`]).
pub fn backdrop_images(tank: i32) -> (&'static str, &'static str) {
    match backdrop(tank) {
        2 => ("IMAGE_AQUARIUM2", "IMAGE_TANKMASK2"),
        4 => ("IMAGE_AQUARIUM4", "IMAGE_TANKMASK4"),
        5 => ("IMAGE_AQUARIUM5", "IMAGE_TANKMASK5"),
        6 => ("IMAGE_AQUARIUM6", "IMAGE_TANKMASK6"),
        _ => ("IMAGE_AQUARIUM1", "IMAGE_TANKMASK1"),
    }
}

/// The "Tank n-m" label's colour, by backdrop (`Board::Draw`; the
/// remaster's `_label_color` keys the same table by backdrop): 2 →
/// (220, 150, 150), 3 → (125, 200, 215), 4 → (60, 180, 80), else
/// (165, 140, 80). `static`.
pub fn label_colour(tank: i32) -> [u8; 3] {
    match backdrop(tank) {
        2 => [220, 150, 150],
        3 => [125, 200, 215],
        4 => [60, 180, 80],
        _ => [165, 140, 80],
    }
}

/// One additive (glow) pass: a cel of `sheet` drawn again in white,
/// additively, at `alpha` (0..=255) over the sprite.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Glow {
    pub sheet: &'static str,
    pub col: i32,
    pub row: i32,
    pub alpha: i32,
    /// The pass's colour (white for the alien and warp flashes).
    pub tint: [u8; 3],
}

/// An alien kind's sprite sheet (`Alien::DrawSprite` @ `0x004dae20`,
/// `DeadAlien` draw @ `0x004dddb0`): kinds 1–2 Sylvester, 3 Balrog.
/// TODO(spec): the other kinds' sheets.
pub fn alien_sheet(kind: i32) -> &'static str {
    match kind {
        3 => "IMAGE_BALROG",
        4 => "IMAGE_GUS",
        5 => "IMAGE_DESTRUCTOR",
        // Tank 5 (remaster `ALIEN_SHEET`): the minis and Cyrax.
        20 => "IMAGE_MINISYLV",
        21 => "IMAGE_BOSS",
        _ => "IMAGE_SYLV",
    }
}

/// Does the alien shrink in from its warp hole? Deluxe: while the warp-in
/// counter is above 0 (`alien-sylvester.md#71-alien`). remaster: never, a
/// new alien is drawn at full size under its warp glow (`_draw_alien`
/// ignores the arrival delay).
pub fn alien_warping(a: &Alien, remaster: bool) -> bool {
    a.warp > 0 && !remaster
}

/// An alien's sprite cel: (column, row, mirrored).
pub fn alien_cel(a: &Alien) -> (i32, i32, bool) {
    // Gus's gulp (alien-kind4.md#71): row 2, column = the gulp counter,
    // mirrored by vx even while turning; no white flash.
    if a.kind == 4 && a.cooldown > 0 {
        (a.cooldown, 2, a.vx >= 0.0)
    } else if a.turn != 0 {
        (a.cel, 1, a.turn > 0)
    } else {
        (a.cel, 0, a.vx >= 0.0)
    }
}

/// The white flash over an alien, if any:
/// - the hit flash, alpha `25 · cooldown` (not Gus, whose cooldown is his
///   gulp, nor a mini, remaster §2.11);
/// - else the Destructor's fire flash (alien-kind5.md, drawing): while
///   `0 < fire_anim < 10`, alpha `k · 255 / 5` with `k = fire_anim`, or
///   `10 − k` above 5.
///
/// None while the alien is still shrinking in ([`alien_warping`]).
pub fn alien_glow(a: &Alien, remaster: bool) -> Option<Glow> {
    if alien_warping(a, remaster) {
        return None;
    }
    let (col, row, _) = alien_cel(a);
    let alpha = if a.cooldown > 0 && !matches!(a.kind, 4 | 20) {
        (25 * a.cooldown).min(255)
    } else if a.kind == 5 && (1..10).contains(&a.fire_anim) {
        let k = if a.fire_anim > 5 {
            10 - a.fire_anim
        } else {
            a.fire_anim
        };
        k * 255 / 5
    } else {
        return None;
    };
    Some(Glow {
        sheet: alien_sheet(a.kind),
        col,
        row,
        alpha,
        tint: [255; 3],
    })
}

/// `IMAGE_WARPGLOW`'s cel count.
const WARP_CELS: i32 = 17;

/// A warp hole's glow (`Warp::Draw`): its frame of `IMAGE_WARPGLOW`,
/// full white. None for a frame outside the sheet (the first and last
/// ticks of its life).
pub fn warp_glow(w: &Warp) -> Option<Glow> {
    let col = w.frame();
    (0..WARP_CELS).contains(&col).then_some(Glow {
        sheet: "IMAGE_WARPGLOW",
        col,
        row: 0,
        alpha: 255,
        tint: [255; 3],
    })
}

/// The glows of the warps and aliens in draw order: warps, Cyrax, then
/// the aliens (as `scene::tank_cels` draws them).
pub fn creature_glows(b: &Board) -> Vec<Glow> {
    let remaster = b.rules.remaster;
    b.warps
        .iter()
        .filter_map(warp_glow)
        .chain(b.boss.iter().filter_map(|a| alien_glow(a, remaster)))
        .chain(b.aliens.iter().filter_map(|a| alien_glow(a, remaster)))
        .collect()
}
