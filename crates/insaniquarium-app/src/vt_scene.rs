//! The Virtual Tank's screens (remaster port,
//! `docs/remaster-port/virtual-tank.md` §5): the tank with its menubar and
//! feed bar, the store, the fish screen (with Rename), the pets screen and
//! Tank Setup, and the "Name Your Fish" dialog. A child module of `scene`, so
//! it shares the cel helpers and the text caches.
//!
//! The layout constants here are also what the app hit-tests against
//! ([`button_at`], [`store_slot_at`]). Coordinates are the 640×480 frame.
//! The remaster's own VT art (`virtualbar`, `virtualicons`, `storebg`) is
//! not in the original install; the original's menubar, buttons and
//! `IMAGE_STORESCREEN` stand in (spec §5.2).

use super::*;

use insaniquarium_sim::profile::PET_COUNT;
use insaniquarium_sim::virtual_screen::{
    FISH_SLOTS, HINT, POPUP_TICKS, PetCard, SETUP_CHECKS, SetupSpot, VirtualScreen, VtButton,
    VtDialog, VtInput, VtView,
};
use insaniquarium_sim::virtual_tank::{Species, VirtualTank, VtFish, purchase_date};
use insaniquarium_sim::vt_bio;
use insaniquarium_sim::vt_store::{self, OfferKind, Upgrade};

// -- Layout ------------------------------------------------------------------

/// Menubar bay `i` (STORE … BACK): the Adventure shop's button spots 1–6
/// (`shop::BUTTON_X`). remaster: the remaster's bays centre at
/// `BAY_X = [99.7, 173.6, …]` on its own bar art; these are the original
/// bar's button holes, within a few pixels of them.
pub fn bay_rect(i: usize) -> Rect {
    (BUTTON_X[i + 1], BUTTON_Y, 58, 60)
}

/// The feed bar (`VV 990–1006`): strip, option `i` of `n`, Close.
const FEED_STRIP: Rect = (0, 68, 640, 46);
pub const FEED_CLOSE: Rect = (536, 77, 94, 28);
pub fn feed_option_rect(n: usize, i: usize) -> Rect {
    (300 - 28 * n as i32 + 56 * i as i32, 69, 52, 40)
}

/// Store (`VV _draw_store` 1365–1413, hit rects 1417–1424).
const PLATE_LEFT: [(i32, i32); 3] = [(7, 7), (7, 144), (7, 284)];
const PLATE_TOP: [(i32, i32); 4] = [(187, 35), (296, 35), (408, 35), (520, 35)];
const PLATE_RIGHT: (i32, i32) = (486, 332);
const LEFT_ITEMS: [(i32, i32); 3] = [(62, 65), (62, 197), (62, 345)];
const TOP_X: [i32; 4] = [241, 347, 463, 567];
const TOP_Y: i32 = 93;
const RIGHT_ITEM: (i32, i32) = (547, 372);
const LEFT_PRICE_Y: [i32; 3] = [127, 264, 403];
pub const STORE_BACK: Rect = (10, 443, 100, 28);

/// Store slot `s`'s hit rect.
pub fn store_slot_rect(s: usize) -> Rect {
    match s {
        0..=2 => (LEFT_ITEMS[s].0 - 40, LEFT_ITEMS[s].1 - 40, 80, 100),
        3..=6 => (TOP_X[s - 3] - 50, 61, 100, 120),
        _ => (500, 338, 110, 110),
    }
}

/// The store slot under (x, y).
pub fn store_slot_at(x: i32, y: i32) -> Option<usize> {
    (0..vt_store::SLOTS).find(|&s| inside(store_slot_rect(s), (x, y)))
}

/// Fish setup (`VV 505–562`, 1706–1740).
const SLOT_X: [i32; 4] = [68, 163, 469, 564];
const SLOT_Y: [i32; 5] = [81, 164, 247, 331, 414];
const FISH_CARD: Rect = (224, 51, 192, 334);
pub const FISH_HIDE: Rect = (226, 390, 64, 28);
pub const FISH_RENAME: Rect = (290, 390, 72, 28);
/// The Rename line edit (`VV _begin_rename`).
const RENAME_EDIT: Rect = (232, 133, 180, 28);
pub const FISH_SELL: Rect = (362, 390, 54, 28);
pub const FISH_HIDE_ALL: Rect = (502, 6, 100, 28);
pub const FISH_RETURN: Rect = (226, 431, 190, 28);

/// Fish-screen slot `i`'s centre: column `i%2 (+2 from 10)`, row `(i%10)/2`.
pub fn fish_slot_centre(i: usize) -> (i32, i32) {
    let col = i % 2 + if i >= 10 { 2 } else { 0 };
    (SLOT_X[col], SLOT_Y[(i % 10) / 2])
}

/// Pets screen (`VV _pet_slot`, `_pet_slot_of`, `_build_pets`): pets 0–19
/// in the fish screen's four columns, five a column; 20–23 in two pairs
/// under the card. (The remaster's tank-6 pets 24+ aren't ported.)
pub fn pet_slot_centre(id: usize) -> (i32, i32) {
    if id < 20 {
        (SLOT_X[id / 5], SLOT_Y[id % 5])
    } else {
        ([266, 361][id % 2], SLOT_Y[3 + (id - 20) / 2])
    }
}

const PET_CARD: Rect = (222, 52, 193, 192);
pub const PETS_RETURN: Rect = (226, 246, 190, 30);

/// The pet bubble under (x, y) (an 86-px square on its centre).
pub fn pet_at(x: i32, y: i32) -> Option<i32> {
    (0..PET_COUNT)
        .find(|&i| {
            let (cx, cy) = pet_slot_centre(i);
            inside((cx - 43, cy - 43, 86, 86), (x, y))
        })
        .map(|i| i as i32)
}

/// Tank Setup (`VV _build_setup`, `_draw_setup`).
const CHECK_Y: [i32; 5] = [159, 204, 249, 294, 344];
pub const SETUP_SCREENSAVER: Rect = (78, 322, 180, 28);
pub const SETUP_PREV: Rect = (72, 275, 64, 28);
pub const SETUP_SELL: Rect = (136, 275, 66, 28);
pub const SETUP_NEXT: Rect = (202, 275, 64, 28);
pub const SETUP_RETURN: Rect = (224, 420, 180, 30);

fn check_rect(i: usize) -> Rect {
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

/// Pet names by profile id (short UI labels; `GD PET_NAMES`).
const PET_NAMES: [&str; PET_COUNT] = [
    "Stinky",
    "Niko",
    "Itchy",
    "Prego",
    "Zorf",
    "Clyde",
    "Vert",
    "Rufus",
    "Meryl",
    "Wadsworth",
    "Seymour",
    "Shrapnel",
    "Gumbo",
    "Blip",
    "Rhubarb",
    "Nimbus",
    "Amp",
    "Gash",
    "Angie",
    "Presto",
    "Brinkley",
    "Nostradamus",
    "Stanley",
    "Walter",
];

/// A pet's `IMAGE_SCL_*` icon (10 cels across).
pub(crate) fn pet_scl(id: i32) -> Option<&'static str> {
    const SCL: [&str; PET_COUNT] = [
        "IMAGE_SCL_STINKY",
        "IMAGE_SCL_NIKO",
        "IMAGE_SCL_ITCHY",
        "IMAGE_SCL_PREGO",
        "IMAGE_SCL_ZORF",
        "IMAGE_SCL_CLYDE",
        "IMAGE_SCL_VERT",
        "IMAGE_SCL_RUFUS",
        "IMAGE_SCL_MERYL",
        "IMAGE_SCL_WADSWORTH",
        "IMAGE_SCL_SEYMOUR",
        "IMAGE_SCL_SHRAPNEL",
        "IMAGE_SCL_GUMBO",
        "IMAGE_SCL_BLIP",
        "IMAGE_SCL_RHUBARB",
        "IMAGE_SCL_NIMBUS",
        "IMAGE_SCL_AMP",
        "IMAGE_SCL_GASH",
        "IMAGE_SCL_ANGIE",
        "IMAGE_SCL_PRESTO",
        "IMAGE_SCL_BRINKLEY",
        "IMAGE_SCL_NOSTRADAMUS",
        "IMAGE_SCL_STANLEY",
        "IMAGE_SCL_WALTER",
    ];
    usize::try_from(id).ok().and_then(|i| SCL.get(i)).copied()
}

fn fish_slot_rect(i: usize) -> Rect {
    let (cx, cy) = fish_slot_centre(i);
    (cx - 43, cy - 43, 86, 86)
}

fn inside((x, y, w, h): Rect, (px, py): (i32, i32)) -> bool {
    (x..x + w).contains(&px) && (y..y + h).contains(&py)
}

/// The button a release at (x, y) lands on, as an input (dialogs aside:
/// the app hit-tests those against the menus layer). `None` off buttons.
pub fn button_at(v: &VirtualScreen, tank: &VirtualTank, x: i32, y: i32) -> Option<VtInput> {
    let p = (x, y);
    match v.view {
        VtView::Tank => {
            if let Some(i) = (0..6).find(|&i| inside(bay_rect(i), p)) {
                let b = VtButton::ALL[i];
                return b.enabled().then_some(VtInput::Bar(b));
            }
            // The original bar's painted "Menu" box leaves the tank too.
            if inside(crate::menus::TANK_MENU_BUTTON, p) {
                return Some(VtInput::Bar(VtButton::Back));
            }
            if v.feed_bar {
                if inside(FEED_CLOSE, p) {
                    return Some(VtInput::FeedClose);
                }
                let opts = tank.feed_bar_options();
                for (i, &o) in opts.iter().enumerate() {
                    if inside(feed_option_rect(opts.len(), i), p) {
                        return Some(VtInput::Feed(o));
                    }
                }
            }
            None
        }
        VtView::Store => {
            if inside(STORE_BACK, p) {
                Some(VtInput::StoreBack)
            } else {
                store_slot_at(x, y).map(VtInput::StoreBuy)
            }
        }
        VtView::Fish => {
            if let Some(i) = (0..FISH_SLOTS).find(|&i| inside(fish_slot_rect(i), p)) {
                return Some(VtInput::FishSelect(i));
            }
            let has = !tank.fish.is_empty();
            [
                (FISH_HIDE, VtInput::FishHide, has),
                (FISH_RENAME, VtInput::FishRename, has),
                (FISH_SELL, VtInput::FishSell, has),
                (FISH_HIDE_ALL, VtInput::FishHideAll, true),
                (FISH_RETURN, VtInput::FishReturn, true),
            ]
            .into_iter()
            .find(|(r, _, ok)| *ok && inside(*r, p))
            .map(|(_, i, _)| i)
        }
        VtView::Pets => {
            if inside(PETS_RETURN, p) {
                return Some(VtInput::PetsReturn);
            }
            pet_at(x, y)
                .filter(|&id| v.owns_pet(id))
                .map(VtInput::PetToggle)
        }
        VtView::Setup => {
            if let Some(i) = (0..5).find(|&i| inside(check_rect(i), p)) {
                return SETUP_CHECKS[i]
                    .enabled(tank)
                    .then_some(VtInput::SetupCheck(i));
            }
            [
                (SETUP_SCREENSAVER, VtInput::SetupScreensaver),
                (SETUP_PREV, VtInput::SetupPrev),
                (SETUP_SELL, VtInput::SetupSell),
                (SETUP_NEXT, VtInput::SetupNext),
                (SETUP_RETURN, VtInput::SetupReturn),
            ]
            .into_iter()
            .find(|(r, _)| inside(*r, p))
            .map(|(_, i)| i)
        }
    }
}

/// The text edit's line with its caret.
fn edit_line(text: &str) -> String {
    format!("{text}_")
}

/// A dialog's header, body and button labels (`ST` texts, `VV 450–480`,
/// `VV 532`).
pub fn dialog_text(
    d: &VtDialog,
    v: &VirtualScreen,
    tank: &VirtualTank,
) -> (String, String, Vec<String>) {
    let offer = |s: usize| v.stock.as_ref().and_then(|st| st.slots.get(s));
    let ok = vec!["OK".to_string()];
    match d {
        VtDialog::Welcome => (
            "WELCOME TO VIRTUAL TANK!".into(),
            "Customize your very own virtual aquarium!\n\nBuy all sorts of fish in the Store.  Virtual fish never die, but try to take good care of them.\n\nUse shells to buy fish -- you can earn shells in every game mode!\n\nMake Virtual Tank your screensaver!  Click on the Tank button to set it up."
                .into(),
            ok,
        ),
        VtDialog::NotEnoughShells(s) => (
            "Not Enough Shells".into(),
            offer(*s).map(vt_store::not_enough).unwrap_or_default(),
            ok,
        ),
        VtDialog::TankFull => (
            "Fishtank is Full".into(),
            vt_store::tank_full(tank.upgrades.bubbulator).into(),
            ok,
        ),
        VtDialog::NameFish(_) => (
            "Name Your Fish".into(),
            // The line edit is drawn as a text line with a caret.
            format!("{}\n\n{}", vt_store::NAME_PROMPT, edit_line(&v.text)),
            vec!["OK".into(), "CANCEL".into()],
        ),
        VtDialog::ConfirmBuy(s) => (
            "Confirm Purchase".into(),
            offer(*s).map(vt_store::confirm).unwrap_or_default(),
            vec!["BUY".into(), "CANCEL".into()],
        ),
        VtDialog::SellFish(id) => {
            let note = if tank.fish(*id).is_some_and(|f| f.species == Species::Breeder) {
                "\n\nNote that selling the mama fish will not sell her baby fish."
            } else {
                ""
            };
            (
                "Sell Fish?".into(),
                format!("Are you sure you want to sell your fish?{note}"),
                vec!["YES".into(), "NO".into()],
            )
        }
    }
}

// -- Text and composite images -----------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum H {
    Left,
    Centre,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum V {
    /// `y` is the line's top.
    Top,
    /// `y` is the line's middle.
    Mid,
}

/// A text line: font, text, anchor, colour, depth.
struct Label {
    font: RoundFont,
    text: String,
    x: i32,
    y: i32,
    h: H,
    v: V,
    colour: [u8; 3],
    z: f32,
}

fn label(
    font: RoundFont,
    text: impl Into<String>,
    (x, y): (i32, i32),
    h: H,
    v: V,
    colour: [u8; 3],
    z: f32,
) -> Label {
    Label {
        font,
        text: text.into(),
        x,
        y,
        h,
        v,
        colour,
        z,
    }
}

/// A composite image at (x, y, z).
type Placed = (Pic, i32, i32, f32);

/// A composite image (cached in `Fonts::vt` by its debug key).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Pic {
    /// A solid rectangle.
    Fill([u8; 3], i32, i32),
    /// Cel `cel` of `cels` across of `image`, as a 3×3 box `w`×`h`.
    Boxed {
        image: &'static str,
        cel: u32,
        cels: u32,
        w: i32,
        h: i32,
    },
    /// The first-visit hint line (as the board's message line).
    Hint,
}

const LABEL_GOLD: [u8; 3] = [255, 199, 0];
const BUTTON_LABEL: [u8; 3] = [255, 245, 128];

/// A `MAINBUTTON` 9-slice button (hover = the second third) and its label.
fn button(
    r: Rect,
    text: &str,
    cursor: Option<(i32, i32)>,
    enabled: bool,
    z: f32,
    pics: &mut Vec<Placed>,
    labels: &mut Vec<Label>,
) {
    let hot = enabled && cursor.is_some_and(|c| inside(r, c));
    pics.push((
        Pic::Boxed {
            image: "IMAGE_MAINBUTTON",
            cel: u32::from(hot),
            cels: 3,
            w: r.2,
            h: r.3,
        },
        r.0,
        r.1,
        z,
    ));
    let colour = if enabled {
        BUTTON_LABEL
    } else {
        [130, 130, 110]
    };
    labels.push(label(
        RoundFont::J10,
        text,
        (r.0 + r.2 / 2, r.1 + r.3 / 2),
        H::Centre,
        V::Mid,
        colour,
        z + 0.01,
    ));
}

/// Everything textual and composited the current view shows.
fn overlay(
    v: &VirtualScreen,
    tank: &VirtualTank,
    shells: i32,
    cursor: Option<(i32, i32)>,
    help: &str,
) -> (Vec<Placed>, Vec<Label>) {
    let mut pics = Vec::new();
    let mut labels = Vec::new();
    match v.view {
        VtView::Tank => {
            // Bay labels (`Pix118Bold`, (0.72, 1, 0.75), y 52).
            for (i, b) in VtButton::ALL.into_iter().enumerate() {
                let (x, y, w, _) = bay_rect(i);
                let c = if b.enabled() {
                    [184, 255, 191]
                } else {
                    [110, 130, 110]
                };
                labels.push(label(
                    RoundFont::Tiny,
                    b.label(),
                    (x + w / 2, y + 45),
                    H::Centre,
                    V::Top,
                    c,
                    5.3,
                ));
            }
            // Shells where the money goes, in mode 5's colour
            // (`shop-bar.md`: (250, 155, 150)).
            labels.push(label(
                RoundFont::C12,
                shells.to_string(),
                (615, 40),
                H::Right,
                V::Top,
                [250, 155, 150],
                5.3,
            ));
            // remaster: the remaster's bar has a "Virtual Tank" plaque; the
            // original bar's tank label spot says it instead.
            labels.push(label(
                RoundFont::C12,
                "Virtual Tank",
                (15, 458),
                H::Left,
                V::Top,
                [165, 140, 80],
                5.3,
            ));
            if v.feed_bar {
                let (x, y, w, h) = FEED_STRIP;
                pics.push((
                    Pic::Boxed {
                        image: "IMAGE_SCREENTITLE",
                        cel: 0,
                        cels: 1,
                        w,
                        h,
                    },
                    x,
                    y,
                    5.5,
                ));
                labels.push(label(
                    RoundFont::J12,
                    "Select Food",
                    (66, 91),
                    H::Centre,
                    V::Mid,
                    LABEL_GOLD,
                    5.6,
                ));
                button(
                    FEED_CLOSE,
                    "Close",
                    cursor,
                    true,
                    5.6,
                    &mut pics,
                    &mut labels,
                );
            }
            if tank.settings.show_names {
                for f in tank.fish.iter().filter(|f| !f.hidden) {
                    if let Some((x, y)) = v.body(f.id) {
                        let (cx, cy) = body_centre(f, x, y);
                        labels.push(label(
                            RoundFont::J10,
                            f.name.to_uppercase(),
                            (cx, cy + 36),
                            H::Centre,
                            V::Top,
                            [255, 217, 51],
                            3.5,
                        ));
                    }
                }
            }
            // "+N" after a pickup: rising 30 px/s, left-aligned on its
            // baseline at the drop's top-left (`VV _draw_tank` 1277).
            for p in &v.popups {
                let rise = p.age * 30 * 28 / 1000;
                if p.age < POPUP_TICKS {
                    labels.push(label(
                        RoundFont::J12,
                        format!("+{}", p.shells),
                        (p.x, p.y - 12 - rise),
                        H::Left,
                        V::Top,
                        [255, 240, 120],
                        3.6,
                    ));
                }
            }
            if v.hint > 0 {
                let (x, y, _) = MESSAGE_RECT;
                pics.push((Pic::Hint, x, y, 5.7));
            }
        }
        VtView::Store => {
            // Behind the store's windows (the remaster's `storebg`).
            pics.push((Pic::Fill([10, 40, 70], 640, 480), 0, 0, -1.0));
            if let Some(stock) = &v.stock {
                for (s, o) in stock.slots.iter().enumerate() {
                    let (px, py) = match s {
                        0..=2 => (68, LEFT_PRICE_Y[s]),
                        3..=6 => (TOP_X[s - 3], 155),
                        _ => (547, 433),
                    };
                    if tank.sold(v.day, s) {
                        labels.push(label(
                            RoundFont::J10,
                            "SOLD",
                            (px, py - 5),
                            H::Centre,
                            V::Top,
                            [255; 3],
                            2.1,
                        ));
                    } else {
                        labels.push(label(
                            RoundFont::J12,
                            o.price.to_string(),
                            (px - 12, py - 5),
                            H::Left,
                            V::Top,
                            [178, 255, 102],
                            2.1,
                        ));
                    }
                }
            }
            // remaster: (290, 449) left-aligned on the remaster's `storebg`;
            // centred in the original art's red counter box here.
            labels.push(label(
                RoundFont::J12,
                shells.to_string(),
                (281, 444),
                H::Centre,
                V::Mid,
                [255, 242, 204],
                2.1,
            ));
            button(
                STORE_BACK,
                "Back",
                cursor,
                true,
                2.0,
                &mut pics,
                &mut labels,
            );
            // The shopkeeper (`VV _draw_speech` 1439–1463): ContinuumBold12
            // black, centred on x 493.
            if let Some(text) = v.speech(tank) {
                let lines: Vec<&str> = text.split('\n').collect();
                let n = lines.len();
                let mut y = if n == 1 { 250 } else { 235 };
                if n < 3 {
                    y += 10;
                } else if n > 3 {
                    y -= 5;
                }
                for l in lines {
                    labels.push(label(
                        RoundFont::C12,
                        l,
                        (493, y),
                        H::Centre,
                        V::Top,
                        [0, 0, 0],
                        2.6,
                    ));
                    y += 15;
                }
            }
        }
        VtView::Fish => {
            pics.push((Pic::Fill([20, 60, 130], 640, 480), 0, 0, -1.0));
            pics.push((
                Pic::Boxed {
                    image: "IMAGE_SCREENBACK",
                    cel: 0,
                    cels: 1,
                    w: 640,
                    h: 480,
                },
                0,
                0,
                -0.9,
            ));
            pics.push((
                Pic::Boxed {
                    image: "IMAGE_SCREENTITLE",
                    cel: 0,
                    cels: 1,
                    w: 596,
                    h: 40,
                },
                22,
                0,
                -0.8,
            ));
            labels.push(label(
                RoundFont::J15,
                "Fish Setup",
                (318, 18),
                H::Centre,
                V::Mid,
                LABEL_GOLD,
                -0.7,
            ));
            let (cx, cy, cw, ch) = FISH_CARD;
            pics.push((
                Pic::Boxed {
                    image: "IMAGE_FISHBOX",
                    cel: 0,
                    cels: 1,
                    w: cw,
                    h: ch,
                },
                cx,
                cy,
                -0.5,
            ));
            let white = [255; 3];
            match tank.fish.get(v.selected) {
                Some(f) if v.renaming => {
                    // The Rename line edit over the card (`VV _begin_rename`).
                    let (ex, ey, ew, eh) = RENAME_EDIT;
                    pics.push((Pic::Fill([20, 20, 40], ew, eh), ex, ey, 0.9));
                    labels.push(label(
                        RoundFont::J12,
                        edit_line(&v.text),
                        (ex + 6, ey + eh / 2),
                        H::Left,
                        V::Mid,
                        [255; 3],
                        1.0,
                    ));
                    let _ = f;
                }
                Some(f) => {
                    labels.push(label(
                        RoundFont::J15,
                        f.name.clone(),
                        (320, 72),
                        H::Centre,
                        V::Mid,
                        [255, 224, 25],
                        1.0,
                    ));
                    let rows = [
                        ("Purchase Date", purchase_date(f.born)),
                        ("Hometown", f.hometown().to_string()),
                        ("Mental State", f.mood_label().to_string()),
                    ];
                    let mut y = 174;
                    for (head, value) in rows {
                        labels.push(label(
                            RoundFont::J10,
                            head,
                            (320, y - 8),
                            H::Centre,
                            V::Top,
                            LABEL_GOLD,
                            1.0,
                        ));
                        labels.push(label(
                            RoundFont::J10,
                            value,
                            (320, y + 6),
                            H::Centre,
                            V::Top,
                            white,
                            1.0,
                        ));
                        y += 38;
                    }
                    labels.push(label(
                        RoundFont::J10,
                        "Additional Notes",
                        (320, y - 8),
                        H::Centre,
                        V::Top,
                        LABEL_GOLD,
                        1.0,
                    ));
                    for (k, l) in wrap_tiny(&f.likes(), 26).into_iter().enumerate() {
                        labels.push(label(
                            RoundFont::Tiny,
                            l,
                            (320, y + 8 + 12 * k as i32),
                            H::Centre,
                            V::Top,
                            white,
                            1.0,
                        ));
                    }
                }
                None => {
                    labels.push(label(
                        RoundFont::J12,
                        "No fish yet.",
                        (320, 190),
                        H::Centre,
                        V::Mid,
                        white,
                        1.0,
                    ));
                    labels.push(label(
                        RoundFont::J12,
                        "Visit the Store.",
                        (320, 212),
                        H::Centre,
                        V::Mid,
                        white,
                        1.0,
                    ));
                }
            }
            let has = !tank.fish.is_empty();
            let hidden = tank.fish.get(v.selected).is_some_and(|f| f.hidden);
            button(
                FISH_HIDE,
                if hidden { "Show" } else { "Hide" },
                cursor,
                has,
                1.0,
                &mut pics,
                &mut labels,
            );
            button(
                FISH_RENAME,
                "Rename",
                cursor,
                has,
                1.0,
                &mut pics,
                &mut labels,
            );
            button(FISH_SELL, "Sell", cursor, has, 1.0, &mut pics, &mut labels);
            button(
                FISH_HIDE_ALL,
                "Hide All",
                cursor,
                true,
                1.0,
                &mut pics,
                &mut labels,
            );
            button(
                FISH_RETURN,
                "Return to Tank",
                cursor,
                true,
                1.0,
                &mut pics,
                &mut labels,
            );
        }
        VtView::Pets => pets_overlay(v, tank, cursor, &mut pics, &mut labels),
        VtView::Setup => setup_overlay(v, tank, cursor, help, &mut pics, &mut labels),
    }
    (pics, labels)
}

/// The copper frame (`VV _draw_copper`): blue fill, `IMAGE_SCREENBACK`,
/// the title strip and its title.
fn copper(title: &str, pics: &mut Vec<Placed>, labels: &mut Vec<Label>) {
    pics.push((Pic::Fill([10, 51, 128], 640, 480), 0, 0, -1.0));
    pics.push((
        Pic::Boxed {
            image: "IMAGE_SCREENBACK",
            cel: 0,
            cels: 1,
            w: 650,
            h: 490,
        },
        -5,
        -5,
        -0.9,
    ));
    pics.push((
        Pic::Boxed {
            image: "IMAGE_SCREENTITLE",
            cel: 0,
            cels: 1,
            w: 596,
            h: 40,
        },
        22,
        0,
        -0.8,
    ));
    labels.push(label(
        RoundFont::J15,
        title,
        (318, 18),
        H::Centre,
        V::Mid,
        LABEL_GOLD,
        -0.7,
    ));
}

/// "Add/Remove Pets" (`VV _draw_pets`): the card and its texts.
fn pets_overlay(
    v: &VirtualScreen,
    tank: &VirtualTank,
    cursor: Option<(i32, i32)>,
    pics: &mut Vec<Placed>,
    labels: &mut Vec<Label>,
) {
    copper("Add/Remove Pets", pics, labels);
    let (cx, cy, cw, ch) = PET_CARD;
    pics.push((
        Pic::Boxed {
            image: "IMAGE_FISHBOX",
            cel: 0,
            cels: 1,
            w: cw,
            h: ch,
        },
        cx,
        cy,
        -0.5,
    ));
    let white = [255; 3];
    match v.pet_card(tank) {
        PetCard::Pet(id) => {
            labels.push(label(
                RoundFont::J15,
                PET_NAMES.get(id as usize).copied().unwrap_or(""),
                (318, 168),
                H::Centre,
                V::Mid,
                LABEL_GOLD,
                1.0,
            ));
            // The pet screen's description, where the app has it.
            let (_, lines) = pet_text(id);
            for (k, l) in lines.iter().enumerate() {
                labels.push(label(
                    RoundFont::Tiny,
                    *l,
                    (318, 188 + 13 * k as i32),
                    H::Centre,
                    V::Top,
                    white,
                    1.0,
                ));
            }
        }
        PetCard::Choose(n) => {
            let s = if n == 1 { "" } else { "s" };
            for (t, y) in [
                (format!("Choose {n} more pet{s}"), 84),
                ("to display in your tank".to_string(), 100),
            ] {
                labels.push(label(
                    RoundFont::J10,
                    t,
                    (318, y),
                    H::Centre,
                    V::Mid,
                    white,
                    1.0,
                ));
            }
        }
        PetCard::Full => labels.push(label(
            RoundFont::J10,
            "Your tank is full of pets.",
            (318, 92),
            H::Centre,
            V::Mid,
            white,
            1.0,
        )),
    }
    button(
        PETS_RETURN,
        "Return to Tank",
        cursor,
        true,
        1.0,
        pics,
        labels,
    );
}

/// "Tank Setup" (`VV _draw_setup`): help line, creases, the backdrop
/// preview and its buttons, the screensaver line, the checkboxes.
fn setup_overlay(
    v: &VirtualScreen,
    tank: &VirtualTank,
    cursor: Option<(i32, i32)>,
    help: &str,
    pics: &mut Vec<Placed>,
    labels: &mut Vec<Label>,
) {
    let _ = v;
    copper("Tank Setup", pics, labels);
    // The help line, each paragraph wrapped to ~520 px, centred on y 68.
    let lines: Vec<String> = help.split('\n').flat_map(|p| wrap_tiny(p, 84)).collect();
    let n = lines.len() as i32;
    for (k, l) in lines.into_iter().enumerate() {
        let y = 68 + (2 * k as i32 - (n - 1)) * 15 / 2;
        labels.push(label(
            RoundFont::J10,
            l,
            (316, y),
            H::Centre,
            V::Mid,
            [255, 255, 170],
            1.0,
        ));
    }
    let (dark, light) = ([128, 77, 13], [255, 209, 115]);
    for y in [104, 402] {
        pics.push((Pic::Fill(dark, 611, 2), 10, y, -0.4));
        pics.push((Pic::Fill(light, 611, 1), 10, y + 2, -0.4));
    }
    pics.push((Pic::Fill(dark, 2, 298), 310, 104, -0.4));
    pics.push((Pic::Fill(light, 1, 298), 312, 104, -0.4));
    labels.push(label(
        RoundFont::J12,
        "Current Backdrop",
        (168, 129),
        H::Centre,
        V::Mid,
        [255; 3],
        1.0,
    ));
    pics.push((Pic::Fill([219, 173, 56], 202, 128), 66, 141, -0.3));
    pics.push((Pic::Fill([140, 97, 20], 196, 122), 69, 144, -0.29));
    let on = if tank.settings.screensaver {
        "The Screensaver is enabled"
    } else {
        "The Screensaver is disabled"
    };
    labels.push(label(
        RoundFont::J10,
        on,
        (168, 368),
        H::Centre,
        V::Mid,
        [255; 3],
        1.0,
    ));
    for (i, c) in SETUP_CHECKS.into_iter().enumerate() {
        let tint = if c.enabled(tank) {
            [255; 3]
        } else {
            [178, 153, 128]
        };
        let text = c.label();
        let y = CHECK_Y[i];
        if text.len() > 26 {
            // Two lines, split at the first space from the middle − 4.
            let cut = text[text.len() / 2 - 4..]
                .find(' ')
                .map_or(text.len(), |k| k + text.len() / 2 - 4);
            let (a, b) = text.split_at(cut);
            labels.push(label(
                RoundFont::J10,
                a,
                (383, y - 8),
                H::Left,
                V::Mid,
                tint,
                1.0,
            ));
            labels.push(label(
                RoundFont::J10,
                b.trim_start(),
                (383, y + 8),
                H::Left,
                V::Mid,
                tint,
                1.0,
            ));
        } else {
            labels.push(label(
                RoundFont::J10,
                text,
                (383, y),
                H::Left,
                V::Mid,
                tint,
                1.0,
            ));
        }
    }
    for (r, t) in [
        (SETUP_PREV, "Prev"),
        (SETUP_SELL, "Sell"),
        (SETUP_NEXT, "Next"),
        (SETUP_SCREENSAVER, "Screensaver..."),
        (SETUP_RETURN, "Return to Tank"),
    ] {
        button(r, t, cursor, true, 1.0, pics, labels);
    }
}

/// Greedy word wrap at `chars` characters (the notes' 160 px column).
fn wrap_tiny(text: &str, chars: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut line = String::new();
    for w in text.split_whitespace() {
        if !line.is_empty() && line.len() + 1 + w.len() > chars {
            out.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(w);
    }
    if !line.is_empty() {
        out.push(line);
    }
    out
}

impl Fonts {
    /// Render whatever the Virtual Tank shows and isn't cached yet.
    fn update_vt(&mut self, pics: &[Placed], labels: &[Label], images: &GameImages) {
        for l in labels {
            self.round_label(l.font, l.text.clone());
        }
        for (p, ..) in pics {
            let key = format!("{p:?}");
            if self.vt.contains_key(&key) {
                continue;
            }
            let img = match p {
                Pic::Fill(c, w, h) => {
                    let mut r = Rgba::new_transparent(*w as u32, *h as u32);
                    r.pixels.fill([c[0], c[1], c[2], 255]);
                    Some(r)
                }
                Pic::Boxed {
                    image,
                    cel,
                    cels,
                    w,
                    h,
                } => images.get(image).map(|src| {
                    let cw = src.width / cels;
                    let part = src.crop(cel * cw, 0, cw, src.height);
                    let mut r = Rgba::new_transparent(*w as u32, *h as u32);
                    r.draw_image_box(&part, (0, 0, *w, *h));
                    r
                }),
                Pic::Hint => self
                    .message_fonts
                    .as_ref()
                    .map(|f| render_message(f, HINT, false)),
            };
            if let Some(img) = img {
                self.vt.insert(key, Arc::new(img));
            }
        }
    }

    fn vt_text(&self, pics: &[Placed], labels: &[Label]) -> Vec<Text> {
        let mut out = Vec::new();
        for (p, x, y, z) in pics {
            if let Some(img) = self.vt.get(&format!("{p:?}")) {
                out.push(Text {
                    image: img.clone(),
                    x: *x as f32,
                    y: *y as f32,
                    z: *z,
                    colour: [255; 3],
                });
            }
        }
        for l in labels {
            let Some((img, _)) = self.round_labels.get(&(l.font, l.text.clone())) else {
                continue;
            };
            let (w, h) = (img.width as i32 - 8, img.height as i32 - 8);
            let x = match l.h {
                H::Left => l.x,
                H::Centre => l.x - w / 2,
                H::Right => l.x - w,
            };
            let y = match l.v {
                V::Top => l.y,
                V::Mid => l.y - h / 2,
            };
            out.push(Text {
                image: img.clone(),
                x: (x - 4) as f32,
                y: (y - 4) as f32,
                z: l.z,
                colour: l.colour,
            });
        }
        out
    }
}

/// The Virtual Tank frame for the current view.
pub(super) fn frame(
    v: &VirtualScreen,
    tank: &VirtualTank,
    shells: i32,
    cursor: Option<(i32, i32)>,
    down: bool,
    fonts: &mut Fonts,
    images: &GameImages,
) -> Frame {
    let help = fonts.vt_texts.help(v.setup_help()).to_string();
    let (pics, labels) = overlay(v, tank, shells, cursor, &help);
    fonts.update_vt(&pics, &labels, images);
    let mut cels = Vec::new();
    match v.view {
        VtView::Tank => tank_cels_vt(v, tank, cursor, down, &mut cels),
        VtView::Store => store_cels(v, tank, &mut cels),
        VtView::Fish => fish_screen_cels(v, tank, cursor, &mut cels),
        VtView::Pets => pets_screen_cels(v, tank, cursor, &mut cels),
        VtView::Setup => setup_cels(tank, &mut cels),
    }
    Frame {
        cels,
        texts: fonts.vt_text(&pics, &labels),
    }
}

// -- Fish art ----------------------------------------------------------------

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

fn rgb(c: u32) -> [u8; 3] {
    [(c >> 16) as u8, (c >> 8) as u8, c as u8]
}

/// A variant's colour for layer `k`: the named special's own, else
/// `fish_palettes.json[kind][layer][seed % n]` (spec §5.3).
fn variant_colour(f: &VtFish, k: usize, palettes: &[&[[u8; 3]]]) -> [u8; 3] {
    if let Some(&c) = f.colors.get(k) {
        return rgb(c);
    }
    let p = palettes[k.min(palettes.len() - 1)];
    p[f.seed.rem_euclid(p.len() as i32) as usize]
}

/// The colour-variant layers (`VV _draw_variant` 1317–1332): guppy =
/// `SIMSWIM1` row `min(stage, 2)` + additive `SIMSWIM2` tinted B and
/// `SIMSWIM3` tinted A; carnivore = `SIMCARNIVORE` row 3 + additive rows
/// 0, 1, 2 tinted A, B, C. Variants never show hungry/eating art.
fn variant_cels(f: &VtFish, col: i32, x: i32, y: i32, z: f32, mirror: bool, cels: &mut Vec<Cel>) {
    if f.species == Species::Carnivore {
        let pal: [&[[u8; 3]]; 3] = [
            vt_bio::CARNIVORE_A,
            vt_bio::CARNIVORE_B,
            vt_bio::CARNIVORE_C,
        ];
        cels.push(Cel::new("IMAGE_SIMCARNIVORE", col, 3, x, y, z).mirror(mirror));
        for k in 0..3 {
            cels.push(
                Cel::new(
                    "IMAGE_SIMCARNIVORE",
                    col,
                    k as i32,
                    x,
                    y,
                    z + 0.0001 * (k + 1) as f32,
                )
                .mirror(mirror)
                .tint(variant_colour(f, k, &pal))
                .additive(),
            );
        }
    } else {
        let pal: [&[[u8; 3]]; 2] = [vt_bio::GUPPY_A, vt_bio::GUPPY_B];
        let row = f.stage.clamp(0, 2);
        cels.push(Cel::new("IMAGE_SIMSWIM1", col, row, x, y, z).mirror(mirror));
        cels.push(
            Cel::new("IMAGE_SIMSWIM2", col, row, x, y, z + 0.0001)
                .mirror(mirror)
                .tint(variant_colour(f, 1, &pal))
                .additive(),
        );
        cels.push(
            Cel::new("IMAGE_SIMSWIM3", col, row, x, y, z + 0.0002)
                .mirror(mirror)
                .tint(variant_colour(f, 0, &pal))
                .additive(),
        );
    }
}

/// Placeholder tint of the virtual-only species (`SMALLSWIM` row 3 tinted
/// (0.8, 0.7, 1), spec §5.3).
const PLACEHOLDER_TINT: [u8; 3] = [204, 178, 255];

fn is_placeholder(s: Species) -> bool {
    matches!(
        s,
        Species::SylvesterFish | Species::BallFish | Species::BiFish
    )
}

/// The Beetlemuncher's `IMAGE_GEKKO` row. remaster: guessed from the
/// sheet (rows 0–2 green swim/turn/eat, 3+ the yellow hungry look);
/// `beetlemuncher.md` leaves the cel layout `static`.
fn gekko_row(f: &Fish) -> i32 {
    let base = if f.turn_timer != 0 {
        1
    } else if f.eat_timer > 0 || f.timer_108 > 100 {
        2
    } else {
        0
    };
    if f.looks_hungry() { base + 3 } else { base }
}

/// A board fish body, by its record's look.
fn body_cels(f: &Fish, rec: Option<&VtFish>, z: f32, cels: &mut Vec<Cel>) {
    let (x, y) = (f.widget_x, f.widget_y);
    if let Some(r) = rec {
        if r.variant && matches!(r.species, Species::Guppy | Species::Carnivore) {
            variant_cels(r, f.cel, x, y, z, fish_mirror(f), cels);
            return;
        }
        if is_placeholder(r.species) {
            cels.push(
                Cel::new("IMAGE_SMALLSWIM", f.cel, 3, x, y, z)
                    .mirror(fish_mirror(f))
                    .tint(PLACEHOLDER_TINT),
            );
            return;
        }
    }
    let (sheet, col, row, mirror) = guppy_cel(f);
    cels.push(Cel::new(sheet, col, row, x, y, z).mirror(mirror));
    if f.fade > 0 {
        let (sheet, col, row, mirror) = guppy_cel_as(f, true);
        cels.push(
            Cel::new(sheet, col, row, x, y, z + 0.0005)
                .mirror(mirror)
                .alpha(f.fade.clamp(0, 5) * 255 / 5),
        );
    }
}

/// Where a record's body centre is (the name goes under it).
fn body_centre(f: &VtFish, x: i32, y: i32) -> (i32, i32) {
    let half = if f.species == Species::Ultravore {
        80
    } else {
        40
    };
    (x + half, y + half)
}

/// A species icon (cel 2 of its sheet; variants at stage 1) centred on
/// (cx, cy), at most `max` px.
fn icon_cels(f: &VtFish, (cx, cy): (i32, i32), max: i32, z: f32, alpha: i32, cels: &mut Vec<Cel>) {
    let start = cels.len();
    let species = f.species;
    let (sheet, row, size) = match species {
        Species::Guppy => ("IMAGE_SMALLSWIM", f.stage.clamp(0, 2), 80),
        Species::Carnivore => ("IMAGE_SMALLSWIM", 4, 80),
        Species::Ultravore => ("IMAGE_ULTRA", 0, 160),
        Species::Beetlemuncher => ("IMAGE_GEKKO", 0, 80),
        Species::Starcatcher => ("IMAGE_STARCATCHER", 0, 80),
        Species::Guppycruncher => ("IMAGE_GRUBBER", 0, 80),
        Species::Breeder => ("IMAGE_BREEDER", 0, 80),
        _ => ("IMAGE_SMALLSWIM", 3, 80),
    };
    let s = size.min(max);
    let (x, y) = (cx - s / 2, cy - s / 2);
    if f.variant && matches!(species, Species::Guppy | Species::Carnivore) {
        let mut r = f.clone();
        r.stage = r.stage.max(1);
        variant_cels(&r, 2, x, y, z, false, cels);
    } else {
        let mut c = Cel::new(sheet, 2, row, x, y, z);
        if is_placeholder(species) {
            c = c.tint(PLACEHOLDER_TINT);
        }
        cels.push(c);
    }
    for c in &mut cels[start..] {
        if s != size {
            c.size = Some((s, s));
        }
        c.alpha = alpha.clamp(0, 255) as u8;
    }
}

// -- Views -------------------------------------------------------------------

/// The tank (`VV _draw_tank` 1256–1292, spec §5.1), back to front.
fn tank_cels_vt(
    v: &VirtualScreen,
    tank: &VirtualTank,
    cursor: Option<(i32, i32)>,
    down: bool,
    cels: &mut Vec<Cel>,
) {
    let b = &v.board;
    let start = cels.len();
    backdrop_cels(b, cels);
    let (aq, mask) = vt_backdrop_images(tank.selected_backdrop);
    for c in &mut cels[start..] {
        if c.sheet.starts_with("IMAGE_AQUARIUM") {
            c.sheet = aq;
        } else if c.sheet.starts_with("IMAGE_TANKMASK") {
            c.sheet = mask;
        }
    }
    for f in &b.foods {
        cels.push(Cel::new(
            "IMAGE_FOOD",
            f.anim / f.anim_speed.max(1),
            f.level,
            f.widget_x - 5,
            f.widget_y - 4,
            1.0,
        ));
    }
    let rec = |id: u32| tank.fish(id);
    let shown = |id: u32| rec(id).is_none_or(|r| !r.hidden);
    for (i, s) in b.starcatchers.iter().enumerate() {
        if !shown(s.vt_id) {
            continue;
        }
        let hungry = s.hunger < 301 && s.fade == 0;
        cels.push(Cel::new(
            "IMAGE_STARCATCHER",
            s.cel,
            i32::from(hungry),
            s.widget_x,
            s.widget_y,
            1.9 + i as f32 * 0.001,
        ));
    }
    // Feeders (unsaved prey) behind the owned fish.
    for (i, f) in b.feeders.iter().chain(&b.feeder_carnivores).enumerate() {
        body_cels(f, None, 1.95 + i as f32 * 0.001, cels);
    }
    let mut n = 0;
    for f in b.guppies.iter().chain(&b.carnivores) {
        if shown(f.vt_id) {
            body_cels(f, rec(f.vt_id), 2.0 + n as f32 * 0.001, cels);
        }
        n += 1;
    }
    for f in b.ultravores.iter().chain(&b.breeders) {
        n += 1;
        if !shown(f.vt_id) {
            continue;
        }
        let z = 2.0 + n as f32 * 0.001;
        let hungry = f.looks_hungry();
        let (sheet, row, tint) = if f.is_ultravore() {
            ultravore_cel(f, hungry)
        } else {
            breeder_cel(f, hungry)
        };
        let mut c = Cel::new(sheet, f.cel, row, f.widget_x, f.widget_y, z).mirror(fish_mirror(f));
        if let Some(t) = tint {
            c = c.tint(t);
        }
        cels.push(c);
    }
    // Beetlemunchers and Guppycrunchers: never mirrored
    // (`guppycruncher.md`, `beetlemuncher.md`).
    for f in &b.beetlemunchers {
        n += 1;
        if shown(f.vt_id) {
            cels.push(Cel::new(
                "IMAGE_GEKKO",
                f.cel,
                gekko_row(f),
                f.widget_x,
                f.widget_y,
                2.0 + n as f32 * 0.001,
            ));
        }
    }
    for g in &b.guppycrunchers {
        n += 1;
        if shown(g.vt_id) {
            let hungry = g.hunger < 301 && g.fade == 0;
            cels.push(Cel::new(
                "IMAGE_GRUBBER",
                g.cel,
                i32::from(hungry),
                g.widget_x,
                g.widget_y,
                2.0 + n as f32 * 0.001,
            ));
        }
    }
    // The displayed pets (spec §5.6), drawn as in Adventure.
    for (i, p) in b.pets.iter().enumerate() {
        pet_cels(p, 2.7 + i as f32 * 0.001, cels);
    }
    for (i, f) in b.fish_pets.iter().enumerate() {
        let z = 2.75 + i as f32 * 0.001;
        cels.push(match f.kind {
            FishKind::Prego => prego_cel(f, z),
            FishKind::Itchy => itchy_cel(f, false, z),
            FishKind::Presto => presto_cel(f, z),
            FishKind::Stanley => stanley_cel(f, false, z),
            FishKind::Walter => walter_cel(f, z),
            _ => fish_pet_cel(f, z),
        });
    }
    // Feed-bar foods 1–7 (`VV _draw_tank` 1274–1275): `IMAGE_FOOD` column
    // 0, row = the kind (the sheet has 5 rows; kinds 5–7 reuse the last),
    // 17 px square centred on the food.
    for (i, f) in v.foods.iter().enumerate() {
        let mut c = Cel::new(
            "IMAGE_FOOD",
            0,
            f.kind.clamp(0, 4),
            f.x as i32 - 8,
            f.y as i32 - 8,
            2.9 + i as f32 * 0.001,
        );
        c.size = Some((17, 17));
        cels.push(c);
    }
    let beetle = (b.level_ticks / 2) % 10;
    // Drops: shells (`shells` cel (ms/60) % 20, row 0) and rising larvæ.
    let shell_cel = ((v.ticks * 28 / 60) % 20) as i32;
    for (i, d) in v.drops.iter().enumerate() {
        let z = 3.2 + i as f32 * 0.001;
        if d.larva {
            cels.push(Cel::new(
                "IMAGE_MONEY",
                beetle,
                5,
                d.x as i32 - 20,
                d.y as i32 - 20,
                z,
            ));
        } else {
            cels.push(Cel::new(
                "IMAGE_SHELLS",
                shell_cel,
                0,
                d.x as i32,
                d.y as i32,
                z,
            ));
        }
    }
    // The menubar and its six bays, over the tank.
    cels.push(Cel::new("IMAGE_MENUBAR", 0, 0, 0, 0, 5.0));
    let tick = b.level_ticks;
    for (i, btn) in VtButton::ALL.into_iter().enumerate() {
        let r = bay_rect(i);
        let (bx, by) = (r.0, r.1);
        let hot = btn.enabled() && cursor.is_some_and(|c| inside(r, c));
        let art = match (hot, down) {
            (true, true) => "IMAGE_MENUBTND",
            (true, false) => "IMAGE_MENUBTNO",
            _ => "IMAGE_MENUBTNU",
        };
        let a = if btn.enabled() { 255 } else { 120 };
        cels.push(Cel::new(art, 0, 0, bx, by, 5.1).alpha(a));
        let mut icon = match btn {
            VtButton::Store => Cel::new("IMAGE_STORESHELL", 0, 0, bx + 17, by + 12, 5.2),
            VtButton::Fish => {
                Cel::new("IMAGE_SMALLSWIM", (tick / 2) % 10, 0, bx - 12, by - 18, 5.2)
            }
            VtButton::Pets => {
                let mut c = Cel::new("IMAGE_SCL_STINKY", 0, 0, bx + 9, by + 2, 5.2);
                c.size = Some((40, 40));
                c
            }
            VtButton::Feed => Cel::new("IMAGE_FOOD", (tick / 2) % 10, 0, bx + 9, by + 2, 5.2),
            VtButton::Tank => {
                let mut c = Cel::new(
                    "IMAGE_STOREBACKDROPS",
                    tank.selected_backdrop.clamp(0, 5),
                    0,
                    bx + 7,
                    by + 10,
                    5.2,
                );
                c.size = Some((44, 26));
                c
            }
            VtButton::Back => Cel::new("IMAGE_HELPARROW", 0, 0, bx + 13, by + 8, 5.2),
        };
        icon.alpha = a as u8;
        cels.push(icon);
    }
    if v.feed_bar {
        let opts = tank.feed_bar_options();
        for (i, &o) in opts.iter().enumerate() {
            let (x, y, w, _) = feed_option_rect(opts.len(), i);
            let (cx, cy) = (x + w / 2, y + 21);
            cels.push(Cel::new("IMAGE_PETBTNU", 0, 0, cx - 25, cy - 25, 5.6));
            let (sheet, col, row) = match o {
                0 => ("IMAGE_SMALLSWIM", 0, 0),
                1 => ("IMAGE_MONEY", 0, 2),
                2 => ("IMAGE_MONEY", 0, 5),
                _ => ("IMAGE_SMALLSWIM", 0, 4),
            };
            let mut c = Cel::new(sheet, col, row, cx - 20, cy - 20, 5.7);
            c.size = Some((40, 40));
            cels.push(c);
        }
    }
}

/// The store (`VV _draw_store` 1365–1413, spec §5.4).
fn store_cels(v: &VirtualScreen, tank: &VirtualTank, cels: &mut Vec<Cel>) {
    let Some(stock) = &v.stock else { return };
    if let Some(s) = v.hover {
        let (sheet, (x, y)) = match s {
            0..=2 => ("IMAGE_STORELEFTHILIGHT", PLATE_LEFT[s]),
            3..=6 => ("IMAGE_STORETOPHILIGHT", PLATE_TOP[s - 3]),
            _ => ("IMAGE_STORERIGHTHILIGHT", PLATE_RIGHT),
        };
        cels.push(Cel::new(sheet, 0, 0, x, y, 0.5).additive());
    }
    for (s, o) in stock.slots.iter().enumerate() {
        let (cx, cy) = match s {
            0..=2 => LEFT_ITEMS[s],
            3..=6 => (TOP_X[s - 3], TOP_Y),
            _ => RIGHT_ITEM,
        };
        match &o.kind {
            OfferKind::Fish(f) => {
                // The offer as a record, for its colours.
                let mut r =
                    VirtualTank::new(1).new_fish(f, 0, 0, &mut sexy_core::rand::MtRand::new(1));
                r.stage = 1;
                icon_cels(&r, (cx, cy), 90, 1.0, 255, cels);
            }
            OfferKind::Upgrade(u) => {
                let (sheet, w, h) = match u {
                    Upgrade::AlienAttractor => ("IMAGE_AA_STORE", 58, 68),
                    // Food Upgrade reuses the Bubbulator's art (spec §5.4).
                    _ => ("IMAGE_BUBBULATOR_STORE", 43, 67),
                };
                cels.push(Cel::new(sheet, 0, 0, cx - w / 2, cy - h / 2, 1.0));
            }
            OfferKind::Backdrop(id) => {
                let mut c = Cel::new("IMAGE_STOREBACKDROPS", *id, 0, 484, 335, 1.0);
                c.size = Some((132, 82));
                cels.push(c);
            }
        }
        if !tank.sold(v.day, s) {
            let (px, py) = match s {
                0..=2 => (68, LEFT_PRICE_Y[s]),
                3..=6 => (TOP_X[s - 3], 155),
                _ => (547, 433),
            };
            let mut c = Cel::new("IMAGE_STORESHELL", 0, 0, px - 26, py - 5, 2.1);
            c.size = Some((17, 16));
            cels.push(c);
        }
    }
    cels.push(Cel::new("IMAGE_STORESCREEN", 0, 0, 0, 0, 1.5));
    if v.speech(tank).is_some() {
        cels.push(Cel::new("IMAGE_SPEECHBUBBLE", 0, 0, 390, 220, 2.5));
    }
}

/// The fish screen's slots and the selected fish's sprite (spec §5.5).
fn fish_screen_cels(
    v: &VirtualScreen,
    tank: &VirtualTank,
    cursor: Option<(i32, i32)>,
    cels: &mut Vec<Cel>,
) {
    for i in 0..FISH_SLOTS {
        let (cx, cy) = fish_slot_centre(i);
        let f = tank.fish.get(i);
        let hot = cursor.is_some_and(|c| inside(fish_slot_rect(i), c));
        let state = match (f, i == v.selected, hot) {
            (None, ..) => 0,
            (_, true, _) => 2,
            (_, false, true) => 3,
            _ => 1,
        };
        cels.push(Cel::new("IMAGE_PETBUTTONRING", 0, 0, cx - 45, cy - 41, 0.9));
        cels.push(Cel::new(
            "IMAGE_PETBUTTON",
            state,
            0,
            cx - 45,
            cy - 41,
            0.91,
        ));
        if let Some(f) = f {
            let a = if f.hidden { 102 } else { 255 };
            icon_cels(f, (cx, cy), 72, 0.92, a, cels);
        }
        cels.push(Cel::new("IMAGE_PETBUTTONREFLECT", 0, 0, cx - 45, cy - 41, 0.95).additive());
    }
    if let Some(f) = tank.fish.get(v.selected) {
        icon_cels(f, (320, 125), 56, 1.0, 255, cels);
    }
}

/// The pets screen's bubbles (`VV _draw_slot`): ring, `IMAGE_PETBUTTON`
/// (0 not earned, 1 earned, 2 in the tank, 3 hovered), the pet's animated
/// `IMAGE_SCL_*` icon and the reflection; the card's pet picture.
fn pets_screen_cels(
    v: &VirtualScreen,
    tank: &VirtualTank,
    cursor: Option<(i32, i32)>,
    cels: &mut Vec<Cel>,
) {
    let hovered = cursor.and_then(|(x, y)| pet_at(x, y));
    let cel = ((v.ticks * 28 / 80) % 10) as i32;
    for id in 0..PET_COUNT as i32 {
        let (cx, cy) = pet_slot_centre(id as usize);
        let owned = v.owns_pet(id);
        let state = match (owned, tank.pets.contains(&id), hovered == Some(id)) {
            (false, ..) => 0,
            (true, true, _) => 2,
            (true, false, true) => 3,
            _ => 1,
        };
        cels.push(Cel::new("IMAGE_PETBUTTONRING", 0, 0, cx - 45, cy - 41, 0.9));
        cels.push(Cel::new(
            "IMAGE_PETBUTTON",
            state,
            0,
            cx - 45,
            cy - 41,
            0.91,
        ));
        if owned && let Some(sheet) = pet_scl(id) {
            let mut c = Cel::new(sheet, cel, 0, cx - 29, cy - 30, 0.92);
            c.size = Some((58, 58));
            cels.push(c);
            cels.push(Cel::new("IMAGE_PETBUTTONREFLECT", 0, 0, cx - 45, cy - 41, 0.95).additive());
        }
    }
    if let PetCard::Pet(id) = v.pet_card(tank)
        && let Some(sheet) = pet_scl(id)
    {
        let mut c = Cel::new(sheet, cel, 0, 318 - 35, 125 - 35, 1.0);
        c.size = Some((70, 70));
        cels.push(c);
    }
}

/// Tank Setup's pictures: the selected backdrop's preview and the
/// checkboxes (`IMAGE_CHECKED` / `IMAGE_UNCHECKED`, 46×45, centred at
/// (352, y)).
fn setup_cels(tank: &VirtualTank, cels: &mut Vec<Cel>) {
    let (aq, _) = vt_backdrop_images(tank.selected_backdrop);
    let mut c = Cel::new(aq, 0, 0, 76, 150, 0.5);
    c.size = Some((184, 110));
    cels.push(c);
    for (i, c) in SETUP_CHECKS.into_iter().enumerate() {
        let img = if c.get(tank) {
            "IMAGE_CHECKED"
        } else {
            "IMAGE_UNCHECKED"
        };
        let mut cel = Cel::new(img, 0, 0, 352 - 23, CHECK_Y[i] - 22, 1.0);
        if !c.enabled(tank) {
            cel = cel.alpha(140);
        }
        cels.push(cel);
    }
}
