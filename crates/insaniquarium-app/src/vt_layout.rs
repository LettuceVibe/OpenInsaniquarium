//! The Virtual Tank screens' layout (remaster port,
//! `docs/remaster-port/virtual-tank.md` §5.10): the hit boxes and buttons
//! of each view and the dialogs' panels, in the 640×480 frame. Pure (no
//! Bevy, no art), so the remaster functest harness includes this file too
//! (as it does `vt_text.rs`); `vt_scene` draws from it and the app
//! hit-tests against it.

use insaniquarium_sim::profile::PET_COUNT;
use insaniquarium_sim::shop::{BUTTON_X, BUTTON_Y};
use insaniquarium_sim::virtual_screen::{
    FISH_SLOTS, SETUP_CHECKS, SetupSpot, VirtualScreen, VtButton, VtDialog, VtInput, VtView,
};
use insaniquarium_sim::virtual_tank::VirtualTank;
use insaniquarium_sim::vt_store;

/// x, y, width, height.
pub type Rect = (i32, i32, i32, i32);

/// The screen the Virtual Tank lays out on (`Dlg` covers 640×480; the
/// remaster's views are its 640×480 frame).
pub const SCREEN_SIZE: (i32, i32) = (640, 480);

/// Menubar bay `i` (STORE … BACK): the Adventure shop's button spots 1–6
/// (`shop::BUTTON_X`). remaster: the remaster's bays centre at
/// `BAY_X = [99.7, 173.6, …]` on its own bar art; these are the original
/// bar's button holes, within a few pixels of them.
pub fn bay_rect(i: usize) -> Rect {
    (BUTTON_X[i + 1], BUTTON_Y, 58, 60)
}

/// The original bar's painted "Menu" box (`menus::TANK_MENU_BUTTON`,
/// checked equal by an app test); the remaster's own is (528, 4, 96, 30).
/// It leaves the tank like BACK.
pub const MENU_BOX: Rect = (525, 3, 101, 29);

/// The feed bar (`VV 990–1006`): strip, option `i` of `n`, Close.
pub const FEED_STRIP: Rect = (0, 68, 640, 46);
pub const FEED_CLOSE: Rect = (536, 77, 94, 28);
pub fn feed_option_rect(n: usize, i: usize) -> Rect {
    (300 - 28 * n as i32 + 56 * i as i32, 69, 52, 40)
}

/// Store (`VV _draw_store` 1365–1413, hit rects 1417–1424).
pub const PLATE_LEFT: [(i32, i32); 3] = [(7, 7), (7, 144), (7, 284)];
pub const PLATE_TOP: [(i32, i32); 4] = [(187, 35), (296, 35), (408, 35), (520, 35)];
pub const PLATE_RIGHT: (i32, i32) = (486, 332);
pub const LEFT_ITEMS: [(i32, i32); 3] = [(62, 65), (62, 197), (62, 345)];
pub const TOP_X: [i32; 4] = [241, 347, 463, 567];
pub const TOP_Y: i32 = 93;
pub const RIGHT_ITEM: (i32, i32) = (547, 372);
pub const LEFT_PRICE_Y: [i32; 3] = [127, 264, 403];
pub const STORE_BACK: Rect = (10, 443, 100, 28);

/// Store slot `s`'s hit rect.
pub fn store_slot_rect(s: usize) -> Rect {
    match s {
        0..=2 => (LEFT_ITEMS[s].0 - 40, LEFT_ITEMS[s].1 - 40, 80, 100),
        3..=6 => (TOP_X[s - 3] - 50, 61, 100, 120),
        _ => (500, 338, 110, 110),
    }
}

/// The store slot under (x, y) (sold or not: the shopkeeper still talks
/// about a sold one).
pub fn store_slot_at(x: i32, y: i32) -> Option<usize> {
    (0..vt_store::SLOTS).find(|&s| inside(store_slot_rect(s), (x, y)))
}

/// Fish setup (`VV 505–562`, 1706–1740).
pub const SLOT_X: [i32; 4] = [68, 163, 469, 564];
pub const SLOT_Y: [i32; 5] = [81, 164, 247, 331, 414];
/// The tank-6 pets' column on the pets screen: the centre of the
/// widescreen view's 107-px left margin ([`pet_slot_centre`]).
pub const TANK6_PET_X: i32 = -54;
pub const FISH_CARD: Rect = (224, 51, 192, 334);
pub const FISH_HIDE: Rect = (226, 390, 64, 28);
pub const FISH_RENAME: Rect = (290, 390, 72, 28);
/// The Rename line edit (`VV _begin_rename`).
pub const RENAME_EDIT: Rect = (232, 133, 180, 28);
pub const FISH_SELL: Rect = (362, 390, 54, 28);
pub const FISH_HIDE_ALL: Rect = (502, 6, 100, 28);
pub const FISH_RETURN: Rect = (226, 431, 190, 28);

/// Fish-screen slot `i`'s centre: column `i%2 (+2 from 10)`, row `(i%10)/2`.
pub fn fish_slot_centre(i: usize) -> (i32, i32) {
    let col = i % 2 + if i >= 10 { 2 } else { 0 };
    (SLOT_X[col], SLOT_Y[(i % 10) / 2])
}

pub fn fish_slot_rect(i: usize) -> Rect {
    let (cx, cy) = fish_slot_centre(i);
    (cx - 43, cy - 43, 86, 86)
}

/// Pets screen (`VV _pet_slot`, `_pet_slot_of`, `_build_pets`): pets 0–19
/// in the fish screen's four columns, five a column; 20–23 in two pairs
/// under the card; the tank-6 pets 24–28 in a column of their own.
pub fn pet_slot_centre(id: usize) -> (i32, i32) {
    if id < 20 {
        (SLOT_X[id / 5], SLOT_Y[id % 5])
    } else if id < 24 {
        ([266, 361][id % 2], SLOT_Y[3 + (id - 20) / 2])
    } else {
        // remaster: tank 6's pets (`VV _pet_slot_of`) sit at x = 258 plus
        // the left anchor's shift, which in its wide layout also moves the
        // left columns out of the way. Our pets screen keeps the 640
        // layout, where x = 258 lies under the card, so the column goes in
        // the widescreen view's left margin (107 px) instead: reachable in
        // widescreen only. Deviation: docs/remaster-port/virtual-tank.md.
        (TANK6_PET_X, SLOT_Y[(id - 24).min(4)])
    }
}

pub fn pet_slot_rect(id: usize) -> Rect {
    let (cx, cy) = pet_slot_centre(id);
    (cx - 43, cy - 43, 86, 86)
}

pub const PET_CARD: Rect = (222, 52, 193, 192);
pub const PETS_RETURN: Rect = (226, 246, 190, 30);

/// The pet bubble under (x, y) (an 86-px square on its centre).
pub fn pet_at(x: i32, y: i32) -> Option<i32> {
    (0..PET_COUNT)
        .find(|&i| inside(pet_slot_rect(i), (x, y)))
        .map(|i| i as i32)
}

/// Tank Setup (`VV _build_setup`, `_draw_setup`).
pub const CHECK_Y: [i32; 5] = [159, 204, 249, 294, 344];
pub const SETUP_SCREENSAVER: Rect = (78, 322, 180, 28);
pub const SETUP_PREV: Rect = (72, 275, 64, 28);
pub const SETUP_SELL: Rect = (136, 275, 66, 28);
pub const SETUP_NEXT: Rect = (202, 275, 64, 28);
pub const SETUP_RETURN: Rect = (224, 420, 180, 30);

pub fn check_rect(i: usize) -> Rect {
    (335, CHECK_Y[i] - 18, 280, 36)
}

/// What the pointer is over on Tank Setup (`VV _setup_help`'s order).
pub fn setup_spot_at(x: i32, y: i32) -> Option<SetupSpot> {
    let p = (x, y);
    if let Some(i) = (0..5).find(|&i| inside(check_rect(i), p)) {
        return Some(SetupSpot::Check(i));
    }
    [
        (SETUP_SCREENSAVER, SetupSpot::Screensaver),
        (SETUP_SELL, SetupSpot::Sell),
        (SETUP_PREV, SetupSpot::Prev),
        (SETUP_NEXT, SetupSpot::Next),
    ]
    .into_iter()
    .find(|(r, _)| inside(*r, p))
    .map(|(_, s)| s)
}

pub fn inside((x, y, w, h): Rect, (px, py): (i32, i32)) -> bool {
    (x..x + w).contains(&px) && (y..y + h).contains(&py)
}

/// A labelled button of the current view (the remaster's `_btn_art`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VtBtn {
    pub text: &'static str,
    pub rect: Rect,
    pub input: VtInput,
}

/// The current view's labelled buttons in the order the remaster builds
/// them (`VV _build_tank_bar`, `_build_store`, `_build_fish_setup`,
/// `_build_pets`, `_build_setup`). The fish screen's Hide/Show, Rename and
/// Sell exist only while a fish is selected.
pub fn buttons(v: &VirtualScreen, tank: &VirtualTank) -> Vec<VtBtn> {
    let b = |text, rect, input| VtBtn { text, rect, input };
    match v.view {
        VtView::Tank if v.feed_bar => vec![b("Close", FEED_CLOSE, VtInput::FeedClose)],
        VtView::Tank => Vec::new(),
        VtView::Store => vec![b("Back", STORE_BACK, VtInput::StoreBack)],
        VtView::Fish => {
            let mut out = vec![b("Hide All", FISH_HIDE_ALL, VtInput::FishHideAll)];
            if let Some(f) = tank.fish.get(v.selected) {
                let hide = if f.hidden { "Show" } else { "Hide" };
                out.push(b(hide, FISH_HIDE, VtInput::FishHide));
                out.push(b("Rename", FISH_RENAME, VtInput::FishRename));
                out.push(b("Sell", FISH_SELL, VtInput::FishSell));
            }
            out.push(b("Return to Tank", FISH_RETURN, VtInput::FishReturn));
            out
        }
        VtView::Pets => vec![b("Return to Tank", PETS_RETURN, VtInput::PetsReturn)],
        VtView::Setup => vec![
            b(
                "Screensaver...",
                SETUP_SCREENSAVER,
                VtInput::SetupScreensaver,
            ),
            b("Prev", SETUP_PREV, VtInput::SetupPrev),
            b("Sell", SETUP_SELL, VtInput::SetupSell),
            b("Next", SETUP_NEXT, VtInput::SetupNext),
            b("Return to Tank", SETUP_RETURN, VtInput::SetupReturn),
        ],
    }
}

/// Every clickable spot of the current view, in the remaster's build
/// order (its `_ui` hit buttons): menubar bays and the Menu box, the feed
/// bar's foods; unsold store slots; the 20 fish slots; earned pets; the
/// enabled Tank Setup checks; then the view's [`buttons`] where the
/// remaster adds them.
pub fn hits(v: &VirtualScreen, tank: &VirtualTank) -> Vec<(Rect, VtInput)> {
    let mut out = Vec::new();
    let btns = buttons(v, tank);
    match v.view {
        VtView::Tank => {
            for (i, &b) in VtButton::ALL.iter().enumerate() {
                if b.enabled() {
                    out.push((bay_rect(i), VtInput::Bar(b)));
                }
            }
            out.push((MENU_BOX, VtInput::Bar(VtButton::Back)));
            if v.feed_bar {
                let opts = tank.feed_bar_options();
                for (i, &o) in opts.iter().enumerate() {
                    out.push((feed_option_rect(opts.len(), i), VtInput::Feed(o)));
                }
            }
        }
        VtView::Store => {
            let n = v.stock.as_ref().map_or(0, |s| s.slots.len());
            for s in (0..n).filter(|&s| !tank.sold(v.day, s)) {
                out.push((store_slot_rect(s), VtInput::StoreBuy(s)));
            }
        }
        VtView::Fish => {
            for i in 0..FISH_SLOTS {
                out.push((fish_slot_rect(i), VtInput::FishSelect(i)));
            }
        }
        VtView::Pets => {
            for id in (0..PET_COUNT as i32).filter(|&id| v.owns_pet(id)) {
                out.push((pet_slot_rect(id as usize), VtInput::PetToggle(id)));
            }
        }
        VtView::Setup => {
            for i in (0..5).filter(|&i| SETUP_CHECKS[i].enabled(tank)) {
                out.push((check_rect(i), VtInput::SetupCheck(i)));
            }
        }
    }
    out.extend(btns.iter().map(|b| (b.rect, b.input)));
    out
}

/// The input a release at (x, y) gives (dialogs aside: see
/// [`dialog_frame`]); the last-built spot on top, as Godot's input order.
pub fn button_at(v: &VirtualScreen, tank: &VirtualTank, x: i32, y: i32) -> Option<VtInput> {
    hits(v, tank)
        .into_iter()
        .rev()
        .find(|(r, _)| inside(*r, (x, y)))
        .map(|(_, i)| i)
}

/// A dialog's title (`VV _buy`, `_name_new_fish`, `_welcome_dialog`, the
/// fish screen's Sell).
pub fn dialog_title(d: &VtDialog) -> &'static str {
    match d {
        VtDialog::Welcome => "WELCOME TO VIRTUAL TANK!",
        VtDialog::NotEnoughShells(_) => "Not Enough Shells",
        VtDialog::TankFull => "Fishtank is Full",
        VtDialog::ConfirmBuy(_) => "Confirm Purchase",
        VtDialog::NameFish(_) => "Name Your Fish",
        VtDialog::SellFish(_) => "Sell Fish?",
    }
}

/// A dialog's panel and its buttons (label, screen rect), first = OK /
/// Yes / Buy (remaster `Dlg.make` and `VV _store_dialog`): the panel is
/// centred on 640×480 at the dialog's own size; buttons are 96×33, 8 px
/// apart, centred, their tops 67 px above the panel's bottom. A
/// one-button store dialog's button spans the panel less 26 px a side.
/// The welcome panel sits 20 px lower; Name Your Fish's at (218, 200).
pub fn dialog_frame(d: &VtDialog) -> (Rect, Vec<(&'static str, Rect)>) {
    let (w, h, labels): (i32, i32, &[&'static str]) = match d {
        VtDialog::Welcome => (530, 380, &["OK"]),
        VtDialog::NotEnoughShells(_) => (360, 240, &["OK"]),
        VtDialog::TankFull => (360, 230, &["OK"]),
        VtDialog::ConfirmBuy(_) => (330, 170, &["Buy", "Cancel"]),
        VtDialog::NameFish(_) => (400, 225, &["OK", "Cancel"]),
        VtDialog::SellFish(_) => (340, 200, &["Yes", "No"]),
    };
    let (sw, sh) = SCREEN_SIZE;
    let (x, y) = match d {
        VtDialog::Welcome => ((sw - w) / 2, (sh - h) / 2 + 20),
        VtDialog::NameFish(_) => (218, 200),
        _ => ((sw - w) / 2, (sh - h) / 2),
    };
    let (bw, bh, gap) = (96, 33, 8);
    let by = y + h - 34 - bh;
    let n = labels.len() as i32;
    let total = n * bw + (n - 1) * gap;
    let store_one = n == 1;
    let buttons = labels
        .iter()
        .enumerate()
        .map(|(i, &l)| {
            let r = if store_one {
                (x + 26, by, w - 52, bh)
            } else {
                (x + (w - total) / 2 + i as i32 * (bw + gap), by, bw, bh)
            };
            (l, r)
        })
        .collect();
    ((x, y, w, h), buttons)
}

/// The VT backdrop id's aquarium and mask (spec §4.8).
pub fn vt_backdrop_images(id: i32) -> (&'static str, &'static str) {
    match id {
        1 => ("IMAGE_AQUARIUM2", "IMAGE_TANKMASK2"),
        2 => ("IMAGE_AQUARIUM3", "IMAGE_TANKMASK3"),
        3 => ("IMAGE_AQUARIUM4", "IMAGE_TANKMASK4"),
        4 => ("IMAGE_AQUARIUM5", "IMAGE_TANKMASK5"),
        5 => ("IMAGE_AQUARIUM6", "IMAGE_TANKMASK6"),
        _ => ("IMAGE_AQUARIUM1", "IMAGE_TANKMASK1"),
    }
}
