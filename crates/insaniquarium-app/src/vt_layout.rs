//! The Virtual Tank screens' layout, in the 640×480 frame: the tank's top
//! bar and food strip, Fish Setup, Add/Remove Pets and Tank Setup as
//! Deluxe lays them out (`docs/re/screens/virtual-tank-screens.md`), the
//! store (`docs/remaster-port/virtual-tank.md` §5.10) and the dialogs'
//! panels. Pure (no Bevy, no art), so the remaster functest harness
//! includes this file too (as it does `vt_text.rs`); `vt_scene` draws from
//! it and the app hit-tests against it.

use insaniquarium_sim::pet_screen;
use insaniquarium_sim::profile::DELUXE_PET_COUNT;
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

/// Top-bar button `i` (STORE … BACK, `0x53e280`): (x, 2, 58, 60) with x
/// 70, 144, 216, 290, 364, 438.
pub fn bay_rect(i: usize) -> Rect {
    (VtButton::ALL[i].x(), 2, 58, 60)
}

/// The top-bar button under (x, y).
pub fn bay_at(x: i32, y: i32) -> Option<VtButton> {
    (0..VtButton::ALL.len())
        .find(|&i| inside(bay_rect(i), (x, y)))
        .map(|i| VtButton::ALL[i])
}

/// The board's Menu button (`board+0x114`, (525, 3, 101, 29); equal to
/// `menus::TANK_MENU_BUTTON`, checked by an app test). It opens the
/// Options dialog over the tank.
pub const MENU_BOX: Rect = (525, 3, 101, 29);

/// The food strip (FoodDialog 0x20 at (0, 65, 640, 50)); cell `i` of `n`
/// (50×50 at y 2 in it, from x 300 − n·56/2, 56 apart); its CLOSE button
/// (where the dialog base puts it was not decoded: the port's spot).
pub const FEED_STRIP: Rect = (0, 65, 640, 50);
pub const FEED_CLOSE: Rect = (536, 77, 94, 28);
pub fn feed_option_rect(n: usize, i: usize) -> Rect {
    (300 - (n as i32 * 56) / 2 + 56 * i as i32, 67, 50, 50)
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

/// The heights of the button art: `IMAGE_MAINBUTTON` / `LEFTBUTTON` /
/// `CENTERBUTTON` / `RIGHTBUTTON` are 29 px, `IMAGE_DIALOGBUTTON` 33.
pub const MAIN_H: i32 = 29;
pub const DIALOG_BUTTON_H: i32 = 33;

/// Fish Setup (`SimFishScreen`): slot columns at x 25, 119, 425, 519, the
/// info card's box and the buttons (ids 105, 100, 102, 104, 103).
pub const FISH_SLOT_X: [i32; 4] = [25, 119, 425, 519];
pub const FISH_CARD: Rect = (216, 48, 207, 350);
pub const FISH_HIDE_ALL: Rect = (500, 4, 100, MAIN_H);
pub const FISH_RETURN: Rect = (218, 428, 206, DIALOG_BUTTON_H);
pub const FISH_HIDE: Rect = (225, 390, 58, MAIN_H);
pub const FISH_RENAME: Rect = (281, 390, 77, MAIN_H);
/// Sell's width wasn't decoded: up to the button box's right inset.
pub const FISH_SELL: Rect = (355, 390, 62, MAIN_H);
/// The card's swimming preview: translate (320, 90), icon mode 4's
/// (−40, −5).
pub const FISH_PREVIEW: (i32, i32) = (280, 85);

/// Fish Setup slot `i` (90×83, column by column: x by `i / 5`, y = 41 +
/// 83·(i % 5)).
pub fn fish_slot_rect(i: usize) -> Rect {
    (FISH_SLOT_X[i / 5 % 4], 41 + 83 * (i % 5) as i32, 90, 83)
}

/// Slot `i`'s centre.
pub fn fish_slot_centre(i: usize) -> (i32, i32) {
    let (x, y, w, h) = fish_slot_rect(i);
    (x + w / 2, y + h / 2)
}

/// The Fish Setup slot under (x, y).
pub fn fish_slot_at(x: i32, y: i32) -> Option<usize> {
    (0..FISH_SLOTS).find(|&i| inside(fish_slot_rect(i), (x, y)))
}

/// Add/Remove Pets: the Adventure pet screen's bubbles for pets 0–23
/// (`pet_screen::bubble`, 20–23 at x 226 / 323) and its Continue, which
/// reads "Return to Tank" in mode 5.
pub fn pet_slot_rect(id: usize) -> Rect {
    pet_screen::bubble(id as i32)
}

pub fn pet_slot_centre(id: usize) -> (i32, i32) {
    let (x, y, w, h) = pet_slot_rect(id);
    (x + w / 2, y + h / 2)
}

pub const PETS_RETURN: Rect = pet_screen::CONTINUE;

/// The pet bubble under (x, y) (Deluxe's 24).
pub fn pet_at(x: i32, y: i32) -> Option<i32> {
    pet_screen::bubble_at(x, y)
}

/// Tank Setup (`SimSetupScreen`): ids 9, 8, 0, 1, 2 (Sell on top where it
/// overlaps Prev and Next).
pub const SETUP_RETURN: Rect = (225, 420, 186, DIALOG_BUTTON_H);
pub const SETUP_SCREENSAVER: Rect = (80, 320, 186, DIALOG_BUTTON_H);
pub const SETUP_PREV: Rect = (74, 274, 65, MAIN_H);
pub const SETUP_SELL: Rect = (137, 274, 70, MAIN_H);
pub const SETUP_NEXT: Rect = (204, 274, 65, MAIN_H);
/// The backdrop chooser and its picture.
pub const TANK_CHOOSER: (i32, i32) = (60, 140);
pub const BACKDROP_PICTURE: (i32, i32) = (76, 150);

/// Checkbox `i` (46×45, the first at (340, 140), each below the last).
pub fn check_rect(i: usize) -> Rect {
    (340, 140 + 45 * i as i32, 46, 45)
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

/// A labelled button of the current view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VtBtn {
    pub text: &'static str,
    pub rect: Rect,
    pub input: VtInput,
}

/// The current view's labelled buttons in the order their screen builds
/// them (the last one on top). Fish Setup's Hide/Show, Rename and Sell are
/// always there and act only with a fish selected; Hide All reads Show All
/// once no slot's fish is shown (`0x529cc0`).
pub fn buttons(v: &VirtualScreen, tank: &VirtualTank) -> Vec<VtBtn> {
    let b = |text, rect, input| VtBtn { text, rect, input };
    match v.view {
        VtView::Tank if v.feed_bar => vec![b("CLOSE", FEED_CLOSE, VtInput::FeedClose)],
        VtView::Tank => Vec::new(),
        VtView::Store => vec![b("Back", STORE_BACK, VtInput::StoreBack)],
        VtView::Fish => {
            let all = if v.any_slot_shown(tank) {
                "Hide All"
            } else {
                "Show All"
            };
            let hidden = v
                .selected_fish()
                .and_then(|id| tank.fish(id))
                .is_some_and(|f| f.hidden);
            vec![
                b(all, FISH_HIDE_ALL, VtInput::FishHideAll),
                b("Return to Tank", FISH_RETURN, VtInput::FishReturn),
                b(
                    if hidden { "Show" } else { "Hide" },
                    FISH_HIDE,
                    VtInput::FishHide,
                ),
                b("Rename", FISH_RENAME, VtInput::FishRename),
                b("Sell", FISH_SELL, VtInput::FishSell),
            ]
        }
        VtView::Pets => vec![b("Return to Tank", PETS_RETURN, VtInput::PetsReturn)],
        VtView::Setup => vec![
            b("Return to Tank", SETUP_RETURN, VtInput::SetupReturn),
            b(
                "Screensaver...",
                SETUP_SCREENSAVER,
                VtInput::SetupScreensaver,
            ),
            b("Prev", SETUP_PREV, VtInput::SetupPrev),
            b("Next", SETUP_NEXT, VtInput::SetupNext),
            b("Sell", SETUP_SELL, VtInput::SetupSell),
        ],
    }
}

/// Every clickable spot of the current view, bottom to top: the enabled
/// bar buttons, the food strip's cells; unsold store slots; the filled
/// fish slots; owned pets; the Tank Setup checkboxes; then the view's
/// [`buttons`]. (The board's Menu button is the app's: it opens Options.)
pub fn hits(v: &VirtualScreen, tank: &VirtualTank) -> Vec<(Rect, VtInput)> {
    let mut out = Vec::new();
    let btns = buttons(v, tank);
    match v.view {
        VtView::Tank => {
            for (i, &b) in VtButton::ALL.iter().enumerate() {
                if v.bar_enabled(b, tank) {
                    out.push((bay_rect(i), VtInput::Bar(b)));
                }
            }
            if v.feed_bar {
                let cells = v.feed_cells(tank);
                for (i, &k) in cells.iter().enumerate() {
                    out.push((feed_option_rect(cells.len(), i), VtInput::Feed(k)));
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
            for i in (0..FISH_SLOTS).filter(|&i| v.fish_slots[i].is_some()) {
                out.push((fish_slot_rect(i), VtInput::FishSelect(i)));
            }
        }
        VtView::Pets => {
            for id in (0..DELUXE_PET_COUNT as i32).filter(|&id| v.owns_pet(id)) {
                out.push((pet_slot_rect(id as usize), VtInput::PetToggle(id)));
            }
        }
        VtView::Setup => {
            for i in (0..SETUP_CHECKS.len()).filter(|&i| SETUP_CHECKS[i].enabled(tank)) {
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

/// A store dialog's title (`VV _buy`, `_name_new_fish`); the other
/// dialogs' titles are the exe's (`vt_scene::dialog_text`).
pub fn dialog_title(d: &VtDialog) -> &'static str {
    match d {
        VtDialog::NotEnoughShells(_) => "Not Enough Shells",
        VtDialog::TankFull => "Fishtank is Full",
        VtDialog::ConfirmBuy(_) => "Confirm Purchase",
        VtDialog::NameFish(_) => "Name Your Fish",
        _ => "",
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
        // Deluxe's dialogs: the panel sizes and labels the port picks (the
        // dialog base's layout of these wasn't decoded). The sell confirm
        // (0x24) has yes / "Sell"; the rename dialog the naming one's.
        VtDialog::SellFish(_) | VtDialog::SellBackdrop => (340, 200, &["Sell", "Cancel"]),
        VtDialog::RenameFish(_) => (400, 225, &["OK", "Cancel"]),
        VtDialog::Refusal(_) => (360, 200, &["OK"]),
    };
    let (sw, sh) = SCREEN_SIZE;
    let (x, y) = match d {
        // `ShowVirtualDialog`: x = 320 − w/2, y = 70.
        VtDialog::Welcome => ((sw - w) / 2, 70),
        VtDialog::NameFish(_) | VtDialog::RenameFish(_) => (218, 200),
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
