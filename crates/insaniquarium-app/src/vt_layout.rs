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

/// The Fish Emporium (Deluxe `StoreScreen` ctor `0x0052b2d0`;
/// `docs/re/screens/virtual-tank-store.md` "Layout and drawing"): the 8
/// item buttons (3 down the left, 4 across the top, the backdrop plate).
/// Their rects are also the hit rects.
pub const STORE_BUTTONS: [Rect; 8] = [
    (1, 5, 109, 140),
    (1, 143, 109, 140),
    (1, 282, 109, 140),
    (193, 38, 98, 140),
    (304, 38, 98, 140),
    (415, 38, 98, 140),
    (526, 38, 98, 140),
    (489, 339, 121, 100),
];

/// What kind of item button a slot is: 0 left, 1 top, 2 right (the item
/// art's size class).
pub fn store_size_class(s: usize) -> usize {
    match s {
        0..=2 => 0,
        3..=6 => 1,
        _ => 2,
    }
}

/// The plate's offset inside its button (left (15, 4), top (0, 5), right
/// (0, 0)), and its 2-cel strip.
pub fn store_plate(s: usize) -> ((i32, i32), &'static str) {
    match store_size_class(s) {
        0 => ((15, 4), "IMAGE_STORELEFTBUTTON"),
        1 => ((0, 5), "IMAGE_STORETOPBUTTON"),
        _ => ((0, 0), "IMAGE_STORERIGHTBUTTON"),
    }
}

/// The price anchor, local to the button: (13, 108); top buttons x 0;
/// the right one y 84.
pub fn store_price_anchor(s: usize) -> (i32, i32) {
    match store_size_class(s) {
        0 => (13, 108),
        1 => (0, 108),
        _ => (13, 84),
    }
}

/// The over/selected highlight and its button-local offset.
pub fn store_highlight(s: usize) -> ((i32, i32), &'static str) {
    match store_size_class(s) {
        0 => ((4, 4), "IMAGE_STORELEFTHILIGHT"),
        1 => ((-7, -2), "IMAGE_STORETOPHILIGHT"),
        _ => ((-4, -3), "IMAGE_STORERIGHTHILIGHT"),
    }
}

/// Back (id `0x63`): an `IMAGE_DIALOGBUTTON` 113 wide, the image's height
/// (33) tall.
pub const STORE_BACK: Rect = (6, 440, 113, 33);
/// The shell counter: right-justified in this rect (height = the font's).
pub const STORE_SHELLS: Rect = (238, 439, 80, 0);
/// Meryl's blink and the speech bubble's spots; the speech text's rect
/// (its y set by the line count) and line spacing.
pub const MERYL_BLINK: (i32, i32) = (255, 289);
pub const SPEECH_BUBBLE: (i32, i32) = (390, 220);
pub const SPEECH_X: i32 = 393;
pub const SPEECH_W: i32 = 200;
pub const SPEECH_LINE: i32 = 20;

/// The speech text's top for a line with `nl` newlines (overlay draw).
pub fn speech_y(nl: usize) -> i32 {
    let mut y = if nl < 1 { 250 } else { 235 };
    if nl < 2 {
        y += 10;
    } else if nl >= 3 {
        y -= 5;
    }
    y
}

/// Store slot `s`'s hit rect (its button).
pub fn store_slot_rect(s: usize) -> Rect {
    STORE_BUTTONS[s.min(7)]
}

/// The store slot under (x, y), sold or not (a sold one is
/// mouse-invisible, but Meryl still talks about it).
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
            for s in (0..n).filter(|&s| !v.store_sold(tank, s)) {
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

/// A dialog's hard-coded title: none. The store dialogs' titles are the
/// exe's by address ([`store_dialog_title`]), the others' the exe's too
/// (`vt_scene::dialog_text`).
pub fn dialog_title(_d: &VtDialog) -> &'static str {
    ""
}

/// A store dialog's title, by its address in the exe (`vt_text.rs` looks
/// it up; `virtual-tank-store.md` "Buying").
pub fn store_dialog_title(d: &VtDialog) -> Option<u32> {
    use insaniquarium_sim::vt_store::text;
    Some(match d {
        VtDialog::NotEnoughShells(_) => text::NOT_ENOUGH_TITLE,
        VtDialog::TankFull => text::TANK_FULL_TITLE,
        VtDialog::ConfirmBuy(_) => text::CONFIRM_TITLE,
        VtDialog::NameFish(_) => text::NAME_TITLE,
        VtDialog::InvalidName(_) => text::INVALID_NAME_TITLE,
        _ => return None,
    })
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
        // Deluxe: width 350, yes label "BUY" (`0x54fdd0`).
        VtDialog::ConfirmBuy(_) => (350, 170, &["BUY", "Cancel"]),
        VtDialog::NameFish(_) => (400, 225, &["OK", "Cancel"]),
        // Deluxe's dialogs: the panel sizes and labels the port picks (the
        // dialog base's layout of these wasn't decoded). The sell confirm
        // (0x24) has yes / "Sell"; the rename dialog the naming one's.
        VtDialog::SellFish(_) | VtDialog::SellBackdrop => (340, 200, &["Sell", "Cancel"]),
        VtDialog::RenameFish(_) => (400, 225, &["OK", "Cancel"]),
        VtDialog::Refusal(_) => (360, 200, &["OK"]),
        VtDialog::InvalidName(_) => (360, 200, &["OK"]),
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
