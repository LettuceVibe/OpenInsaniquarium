//! Where the menu-side screens put their buttons and which texts they show:
//! the main menu, the player dialog, the pet screen, the bonus results
//! screen, the story screen's buttons and the ending's cast pictures.
//!
//! Pure functions of sim state, shared by the app (which draws and
//! hit-tests with them) and the remaster functest harness (which includes
//! this file by path, as it does `vt_text.rs`). It must depend on nothing
//! but `std` and `insaniquarium_sim`.
//!
//! Strings here are the app's short labels and dialog lines. Long game
//! texts (pet names and descriptions, bought-pet lines) come from the
//! player's install (`pet_text.rs`) and are passed in.

use insaniquarium_sim::bonus::{BonusDialog, BonusScreen, Offer};
use insaniquarium_sim::ending::Art;
use insaniquarium_sim::game::MenuButton;
use insaniquarium_sim::pet_screen::{self, PetScreen};

/// A screen rect (x, y, w, h).
pub type Rect = (i32, i32, i32, i32);

pub fn inside((x, y, w, h): Rect, (px, py): (i32, i32)) -> bool {
    (x..x + w).contains(&px) && (y..y + h).contains(&py)
}

/// A rect's centre (rounded down).
pub fn centre((x, y, w, h): Rect) -> (i32, i32) {
    (x + w / 2, y + h / 2)
}

/// Standard dialog button height.
pub const BTN_H: i32 = 33;

// -- Main menu (`game-selector.md#widgets`) ------------------------------------

/// Main-menu buttons (`game-selector.md#widgets`), in drawing order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MenuWidget {
    Adventure,
    TimeTrial,
    Challenge,
    VirtualTank,
    HallOfFame,
    Options,
    Help,
    Quit,
}

pub const MENU_WIDGETS: [(MenuWidget, Rect); 8] = [
    (MenuWidget::Adventure, (357, 48, 217, 66)),
    (MenuWidget::TimeTrial, (359, 142, 213, 48)),
    (MenuWidget::Challenge, (359, 212, 213, 48)),
    (MenuWidget::VirtualTank, (357, 287, 217, 66)),
    (MenuWidget::HallOfFame, (401, 380, 127, 29)),
    (MenuWidget::Options, (325, 412, 92, 29)),
    (MenuWidget::Help, (419, 412, 93, 29)),
    (MenuWidget::Quit, (514, 412, 89, 29)),
];

/// The v0.1.0 preview acts only on these (`game-selector.md#deviations`).
pub fn menu_widget_active(w: MenuWidget) -> bool {
    matches!(
        w,
        MenuWidget::Adventure | MenuWidget::VirtualTank | MenuWidget::Options | MenuWidget::Quit
    )
}

pub fn menu_widget_at(p: (i32, i32)) -> Option<MenuWidget> {
    MENU_WIDGETS
        .iter()
        .find(|(_, r)| inside(*r, p))
        .map(|(w, _)| *w)
}

/// remaster: C49 the "N SHELLS" label under Virtual Tank opens the store.
pub const STORE_LABEL_RECT: Rect = (357, 326, 217, 20);

/// The bubble's "If this is not you, click here." (remaster main menu).
pub const SWITCH_USER_RECT: Rect = (55, 82, 230, 18);

/// The main-menu button a click at `p` presses (the store label first,
/// under the remaster rules; then the active widgets).
pub fn menu_button_at(remaster: bool, p: (i32, i32)) -> Option<MenuButton> {
    if remaster && inside(STORE_LABEL_RECT, p) {
        return Some(MenuButton::Store);
    }
    match menu_widget_at(p)? {
        MenuWidget::Adventure => Some(MenuButton::Adventure),
        MenuWidget::VirtualTank => Some(MenuButton::VirtualTank),
        MenuWidget::Options => Some(MenuButton::Options),
        MenuWidget::Quit => Some(MenuButton::Quit),
        _ => None,
    }
}

// -- Player dialog ("WHO ARE YOU?") ----------------------------------------------

/// The player dialogs' kinds, for their layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UsersKind {
    List,
    Prompt,
    Transfer,
}

/// Where a player dialog's parts are, in screen pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsersLayout {
    pub dialog: Rect,
    pub list: Option<Rect>,
    pub field: Option<Rect>,
    pub buttons: Vec<(Rect, &'static str)>,
}

/// List row height (remaster `ProfileDialog._List`).
pub const ROW_H: i32 = 16;

/// Layout of a player dialog, centred on the screen. Sizes and positions
/// follow the remaster's `ProfileDialog`.
pub fn users_layout(kind: UsersKind) -> UsersLayout {
    let (w, h) = match kind {
        UsersKind::List => (380, 315),
        UsersKind::Prompt => (360, 220),
        UsersKind::Transfer => (380, 305),
    };
    let (x, y) = ((640 - w) / 2, (480 - h) / 2);
    let at = |(rx, ry, rw, rh): Rect| (x + rx, y + ry, rw, rh);
    match kind {
        UsersKind::List => UsersLayout {
            dialog: (x, y, w, h),
            list: Some(at((36, 61, 308, 130))),
            field: None,
            buttons: vec![
                (at((27, 208, 160, 28)), "Rename"),
                (at((193, 208, 160, 28)), "Delete"),
                (at((27, 240, 160, 28)), "OK"),
                (at((193, 240, 160, 28)), "Cancel"),
                (at((27, 272, 326, 28)), "Transfer Shells"),
            ],
        },
        UsersKind::Prompt => UsersLayout {
            dialog: (x, y, w, h),
            list: None,
            field: Some(at((60, 108, 240, 30))),
            buttons: vec![
                (at((36, h - 36 - BTN_H, 140, BTN_H)), "OK"),
                (at((184, h - 36 - BTN_H, 140, BTN_H)), "Cancel"),
            ],
        },
        UsersKind::Transfer => UsersLayout {
            dialog: (x, y, w, h),
            list: Some(at((36, 74, 308, 128))),
            field: Some(at((198, 212, 146, 26))),
            buttons: vec![
                (at((27, 252, 160, 28)), "OK"),
                (at((193, 252, 160, 28)), "Cancel"),
            ],
        },
    }
}

// -- Pet screen (`pet-screen.md`; remaster C51) ------------------------------------

/// The pet screen's title.
pub const PETS_TITLE: &str = "Choose Your Pets";
/// The Continue button's label (pet, hatch and bonus screens).
pub const CONTINUE_LABEL: &str = "Click Here To Continue";
/// The Menu button's label.
pub const MENU_LABEL: &str = "Menu";

/// The pet screen's texts in drawing order: the title, the prompt's lines
/// (when shown), then the Continue and Menu labels. The info card's name
/// and description are drawn separately.
pub fn pets_texts(s: &PetScreen) -> Vec<String> {
    let mut out = vec![PETS_TITLE.to_string()];
    out.extend(s.prompt());
    out.extend(s.prompt_line2().map(str::to_string));
    out.push(CONTINUE_LABEL.into());
    out.push(MENU_LABEL.into());
    out
}

/// Where a pet's bubble sits: the left or right column pair, or the centre
/// panel (the fish box) holding the bonus pets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BubbleGroup {
    Left,
    Center,
    Right,
}

/// The fish box (`IMAGE_FISHBOX`): the screen's centre panel, x from 216
/// to 425 (the right columns start there).
const FISHBOX_X: (i32, i32) = (216, 425);

pub fn bubble_group(id: i32) -> BubbleGroup {
    let (x, ..) = pet_screen::bubble(id);
    if x < FISHBOX_X.0 {
        BubbleGroup::Left
    } else if x < FISHBOX_X.1 {
        BubbleGroup::Center
    } else {
        BubbleGroup::Right
    }
}

/// The info card's name from a pet's name line: its first word with the
/// rest lowercased ("STINKY the Snail" → "Stinky", `0x00500e80`).
pub fn card_name(name_line: &str) -> String {
    let word = name_line.split(' ').next().unwrap_or("");
    word.chars()
        .enumerate()
        .map(|(i, c)| if i == 0 { c } else { c.to_ascii_lowercase() })
        .collect()
}

// -- Bonus results (remaster `ui/bonus_results.gd`) ---------------------------------

/// The remaster's bonus results screen: its title.
pub const BONUS_TITLE: &str = "BONUS RESULTS";
/// Story Time's Continue label (after a bonus round).
pub const STORY_LABEL: &str = "Click for Story Time";

/// remaster: C50 the bonus results screen's hit buttons: the price pill
/// (while something is offered and nothing was bought) and Continue.
pub const BONUS_BUY_RECT: Rect = (220, 362, 200, 33);
pub const BONUS_CONTINUE_RECT: Rect = (186, 441, 268, 36);

/// The bonus results screen's texts in drawing order. `pet` gives a bought
/// bonus pet's name lines and description lines (from the install,
/// `pet_text.rs`, wrapped by the caller).
pub fn bonus_texts(
    b: &BonusScreen,
    shells: i32,
    pet: impl Fn(i32) -> (Vec<String>, Vec<String>),
) -> Vec<String> {
    let mut out = vec![BONUS_TITLE.to_string()];
    let label = if b.story { STORY_LABEL } else { CONTINUE_LABEL };
    if let Some(id) = b.bought_pet {
        out.push("You Have Bought".into());
        let (name, lines) = pet(id);
        out.extend(name);
        out.extend(lines);
        out.push(label.into());
        return out;
    }
    out.push("You collected".into());
    out.push(format!("{} Shells!", b.collected));
    out.push(format!("You now have {shells} Shells."));
    if let Some(what) = bonus_offer_label(b) {
        out.push(what);
        out.push(format!("for {} Shells", b.price));
    }
    out.push(label.into());
    out
}

/// The offer line ("Buy Bonus Pet #2", "Buy 4 Pet Limit", ...), if any.
pub fn bonus_offer_label(b: &BonusScreen) -> Option<String> {
    if b.bought_pet.is_some() || b.price <= 0 {
        return None;
    }
    match b.offer {
        Offer::Pet(id) => Some(format!("Buy Bonus Pet #{}", id - 19)),
        Offer::Upgrade(4) => Some("Buy 4 Pet Limit".into()),
        Offer::Upgrade(_) => Some("Buy 7 Pet Virtual Tank Limit".into()),
        Offer::None => None,
    }
}

/// The screen's hit buttons, in order: the price pill (when shown), Continue.
pub fn bonus_buttons(b: &BonusScreen) -> Vec<Rect> {
    let mut out = Vec::new();
    if bonus_offer_label(b).is_some() {
        out.push(BONUS_BUY_RECT);
    }
    out.push(BONUS_CONTINUE_RECT);
    out
}

/// The open dialog's title, body and buttons (`_ask_buy`).
pub fn bonus_dialog(b: &BonusScreen) -> Option<(String, String, Vec<&'static str>)> {
    let what = if matches!(b.offer, Offer::Pet(_)) {
        "Bonus Pet"
    } else {
        "Bonus Upgrade"
    };
    Some(match b.dialog? {
        BonusDialog::NotEnough => (
            "Not Enough Shells".into(),
            format!(
                "Sorry, but you need more Shells to purchase this {what}.  Keep playing to earn more!"
            ),
            vec!["OK"],
        ),
        BonusDialog::Confirm => (
            "Confirm Purchase".into(),
            format!("Would you like to\nbuy this {what}?"),
            vec!["Yes", "No"],
        ),
    })
}

// -- Story screen (remaster `ui/story_screen.gd`) ------------------------------------

/// The story screen's buttons (remaster `StoryScreen.BUTTONS`): Back To
/// Main Menu, Back, Next.
pub const STORY_BUTTONS: [&str; 3] = ["Back To Main Menu", "Back", "Next"];

/// Story button `i`'s rect (remaster `StoryScreen._button_rect`): the
/// label's width + 20 by the font height (`size` = label width and font
/// height; without a font 100 × 16). Back To Main Menu bottom-right, Back
/// right-aligned at x 220 and Next at x 420 in the top bar.
pub fn story_button_rect(i: usize, size: Option<(i32, i32)>) -> Rect {
    let (w, h) = size.map_or((100, 16), |(lw, fh)| (lw + 20, fh));
    match i {
        0 => (630 - w, 460 - h / 2, w, h),
        1 => (220 - w, 15, w, h),
        _ => (420, 15, w, h),
    }
}

/// The visible story button under `p` (Back/Next only when browsing).
pub fn story_button_at(browse: bool, p: (i32, i32), rect: impl Fn(usize) -> Rect) -> Option<usize> {
    (0..3)
        .filter(|&i| i == 0 || browse)
        .find(|&i| inside(rect(i), p))
}

// -- Ending crawl (C52) ------------------------------------------------------------

/// Pets' pet-screen pictures (`IMAGE_SCL_*`) by profile pet id.
pub fn pet_scl(id: i32) -> Option<&'static str> {
    const SCL: [&str; 24] = [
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

/// The image a cast line's creature is drawn from.
pub fn cast_sheet(art: Art) -> Option<&'static str> {
    Some(match art {
        Art::SmallSwim => "IMAGE_SMALLSWIM",
        Art::Starcatcher => "IMAGE_STARCATCHER",
        Art::Guppycruncher => "IMAGE_GRUBBER",
        Art::Beetlemuncher => "IMAGE_GEKKO",
        Art::Breeder => "IMAGE_BREEDER",
        Art::Ultravore => "IMAGE_ULTRA",
        Art::Sylvester => "IMAGE_SYLV",
        Art::Balrog => "IMAGE_BALROG",
        Art::Gus => "IMAGE_GUS",
        Art::Destructor => "IMAGE_DESTRUCTOR",
        Art::Ulysses => "IMAGE_ULYSSES",
        Art::Psychosquid => "IMAGE_PSYCHOSQUID",
        // remaster: C52 row 3 of the segment sheet (the head).
        Art::Bilaterus => "IMAGE_BILATERUS",
        Art::Cyrax => "IMAGE_BOSS",
        Art::Pet(id) => return pet_scl(id),
    })
}
