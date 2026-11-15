//! The Virtual Tank's screens: the tank with its top bar and food strip,
//! Fish Setup, Add/Remove Pets and Tank Setup as Deluxe draws them
//! (`docs/re/screens/virtual-tank-screens.md`), the Fish Emporium
//! (`docs/re/screens/virtual-tank-store.md`) and the dialogs' texts. A child
//! module of `scene`, so it shares the cel helpers and the text caches.
//!
//! The layout constants are `vt_layout.rs`'s (also what the app hit-tests
//! against). Coordinates are the 640×480 frame. Game text comes from the
//! player's exe (`vt_text.rs`).

use super::*;

use insaniquarium_sim::pet_screen::PetScreen;
use insaniquarium_sim::virtual_screen::{
    FISH_SLOTS, INFO_FADE, POPUP_TICKS, Refusal, SETUP_CHECKS, SetupCheck, VirtualScreen,
    VtButton, VtDialog, VtView,
};
use insaniquarium_sim::virtual_tank::{Species, VirtualTank, VtFish, purchase_date};
use insaniquarium_sim::vt_bio;
use insaniquarium_sim::vt_store::{self, FishOffer, OfferKind, Upgrade};

use crate::vt_text::{VtStr, VtTexts};

// -- Layout (shared with the functest harness: `vt_layout.rs`) -----------------

pub use crate::vt_layout::{
    BACKDROP_PICTURE, FEED_CLOSE, FEED_STRIP, FISH_CARD, FISH_HIDE, FISH_HIDE_ALL, FISH_PREVIEW,
    FISH_RENAME, FISH_RETURN, FISH_SELL, PETS_RETURN, SETUP_NEXT, SETUP_PREV, SETUP_RETURN,
    SETUP_SCREENSAVER, SETUP_SELL, STORE_BACK, TANK_CHOOSER, bay_at, bay_rect, button_at, buttons,
    check_rect, dialog_frame, dialog_title, feed_option_rect, fish_slot_at, fish_slot_centre,
    fish_slot_rect, hits, inside, pet_at, pet_slot_centre, pet_slot_rect, setup_spot_at,
    store_slot_at, store_slot_rect, vt_backdrop_images,
};
pub use crate::vt_layout::{
    MERYL_BLINK, SPEECH_BUBBLE, SPEECH_LINE, SPEECH_W, SPEECH_X, STORE_BUTTONS, STORE_SHELLS, speech_y,
    store_dialog_title, store_highlight, store_plate, store_price_anchor, store_size_class,
};

/// A pet's `IMAGE_SCL_*` icon (10 cels across).
pub(crate) fn pet_scl(id: i32) -> Option<&'static str> {
    crate::screen_layout::pet_scl(id)
}

/// The text edit's line with its caret.
fn edit_line(text: &str) -> String {
    format!("{text}_")
}

/// A dialog's header, body and button labels; the panel and its buttons
/// are [`dialog_frame`]'s. Every text is the exe's (`texts`): the store's
/// by their addresses (`vt_store::text`, `virtual-tank-store.md` "Buying").
pub fn dialog_text(
    d: &VtDialog,
    v: &VirtualScreen,
    tank: &VirtualTank,
    texts: &VtTexts,
) -> (String, String, Vec<String>) {
    let offer = |s: usize| v.stock.as_ref().and_then(|st| st.slots.get(s));
    let t = |s: VtStr| texts.get(s).to_string();
    let store_title =
        |d: &VtDialog| store_dialog_title(d).map_or_else(|| dialog_title(d).to_string(), |a| texts.at(a).to_string());
    let (title, body) = match d {
        // `VirtualDialog` (0x27): the intro and the three rows (their icons
        // and captions' pixel offsets weren't decoded).
        VtDialog::Welcome => (
            t(VtStr::WelcomeTitle),
            [
                VtStr::WelcomeIntro,
                VtStr::WelcomeStore,
                VtStr::WelcomeShells,
                VtStr::WelcomeTank,
            ]
            .map(|s| texts.get(s))
            .join("\n\n"),
        ),
        VtDialog::NotEnoughShells(s) => offer(*s)
            .map(|o| {
                let (body, noun) = vt_store::not_enough(o);
                texts.at(body).replacen("%s", texts.at(noun), 1)
            })
            .map(|b| (store_title(d), b))
            .unwrap_or_default(),
        VtDialog::TankFull => (
            store_title(d),
            texts.at(vt_store::tank_full(tank.upgrades.bubbulator)).into(),
        ),
        // The edit box is drawn as a text line with a caret, the money-back
        // note under it.
        VtDialog::NameFish(_) => (
            store_title(d),
            format!(
                "{}\n\n{}\n\n{}",
                texts.at(vt_store::text::NAME_PROMPT),
                edit_line(&v.text),
                texts.at(vt_store::text::NAME_NOTE)
            ),
        ),
        VtDialog::InvalidName(_) => (store_title(d), texts.at(vt_store::text::INVALID_NAME).into()),
        VtDialog::ConfirmBuy(s) => (
            store_title(d),
            offer(*s)
                .and_then(vt_store::confirm)
                .map(|a| texts.at(a).to_string())
                .unwrap_or_default(),
        ),
        // FishNamingDialog: the prompt and the edit.
        VtDialog::RenameFish(_) => (
            String::new(),
            format!("{}\n\n{}", t(VtStr::RenamePrompt), edit_line(&v.text)),
        ),
        // Dialog 0x24: the confirm text, plus the note for a breeder whose
        // baby is in the tank.
        VtDialog::SellFish(id) => {
            let note = if tank.baby_of(*id).is_some() {
                t(VtStr::SellBreederNote)
            } else {
                String::new()
            };
            (t(VtStr::SureTitle), format!("{}{note}", t(VtStr::SellFishText)))
        }
        VtDialog::SellBackdrop => (
            t(VtStr::SureTitle),
            texts.format(VtStr::SellBackdropText, insaniquarium_sim::virtual_screen::BACKDROP_REFUND),
        ),
        VtDialog::Refusal(r) => match r {
            Refusal::NoBubbulator => (t(VtStr::UnavailableTitle), t(VtStr::NeedBubbulator)),
            Refusal::NoAttractor => (t(VtStr::UnavailableTitle), t(VtStr::NeedAttractor)),
            Refusal::OnlyBackdrop => (t(VtStr::NotAllowedTitle), t(VtStr::OnlyBackdrop)),
        },
    };
    let labels = dialog_frame(d)
        .1
        .iter()
        .map(|(l, _)| match *l {
            "OK" => t(VtStr::Ok),
            "Sell" => t(VtStr::Sell),
            l => l.to_string(),
        })
        .collect();
    (title, body, labels)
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
    /// `y` is the baseline (SexyApp's `DrawString`).
    Base,
}

/// A text line: font, text, anchor, colour, depth, opacity.
struct Label {
    font: RoundFont,
    text: String,
    x: i32,
    y: i32,
    h: H,
    v: V,
    colour: [u8; 3],
    z: f32,
    alpha: u8,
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
        alpha: 255,
    }
}

/// A composite image at (x, y, z).
type Placed = (Pic, i32, i32, f32);

/// A composite image (cached in `Fonts::vt` by its debug key).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Pic {
    /// A solid rectangle.
    Fill([u8; 3], i32, i32),
    /// A black rectangle at this opacity.
    Shade(u8, i32, i32),
    /// A 1-px outline (RGB).
    Outline([u8; 3], i32, i32),
    /// Cel `cel` of `cels` across of `image`, as a 3×3 box `w`×`h`.
    Boxed {
        image: &'static str,
        cel: u32,
        cels: u32,
        w: i32,
        h: i32,
    },
    /// A screen's static layer (its frame, holes and title), 640×480.
    Background(Bg),
}

/// The sub-screens' static layers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Bg {
    Fish,
    Pets,
    Setup,
}

const LABEL_GOLD: [u8; 3] = [255, 200, 0];
const BUTTON_LABEL: [u8; 3] = [255, 245, 128];
/// The bar labels' colour (`MenuButtonWidget`, (110, 250, 110)).
const BAR_GREEN: [u8; 3] = [110, 250, 110];
/// The hungry name colour (`GameObject::DrawName`).
const HUNGRY_NAME: [u8; 3] = [214, 207, 41];
const WHITE: [u8; 3] = [255; 3];

/// A button's art: `IMAGE_MAINBUTTON` and its left / centre / right
/// pieces (3 cels: up, over, down) or `IMAGE_DIALOGBUTTON`.
fn button_art(input: insaniquarium_sim::virtual_screen::VtInput) -> &'static str {
    use insaniquarium_sim::virtual_screen::VtInput as I;
    match input {
        I::FishHide | I::SetupPrev => "IMAGE_LEFTBUTTON",
        I::FishRename | I::SetupSell => "IMAGE_CENTERBUTTON",
        I::FishSell | I::SetupNext => "IMAGE_RIGHTBUTTON",
        I::FishReturn | I::SetupReturn | I::SetupScreensaver | I::FeedClose => {
            "IMAGE_DIALOGBUTTON"
        }
        _ => "IMAGE_MAINBUTTON",
    }
}

/// A 3-cel 9-slice button (over / down = the second / third cel) and its
/// label.
#[allow(clippy::too_many_arguments)]
fn button(
    r: Rect,
    image: &'static str,
    text: &str,
    cursor: Option<(i32, i32)>,
    down: bool,
    z: f32,
    pics: &mut Vec<Placed>,
    labels: &mut Vec<Label>,
) {
    let hot = cursor.is_some_and(|c| inside(r, c));
    let cel = match (hot, down) {
        (true, true) => 2,
        (true, false) => 1,
        _ => 0,
    };
    pics.push((
        Pic::Boxed {
            image,
            cel,
            cels: 3,
            w: r.2,
            h: r.3,
        },
        r.0,
        r.1,
        z,
    ));
    labels.push(label(
        RoundFont::J10,
        text,
        (r.0 + r.2 / 2, r.1 + r.3 / 2),
        H::Centre,
        V::Mid,
        BUTTON_LABEL,
        z + 0.01,
    ));
}

/// Word-wrap `text` to `width` px in `font` (the screens' word-wrapped
/// texts), each paragraph on its own.
fn wrap(fonts: &Fonts, font: RoundFont, text: &str, width: i32) -> Vec<String> {
    let f = match font {
        RoundFont::J15 => fonts.hatch_fonts.as_ref().map(|f| &f[1]),
        RoundFont::J12 => fonts.hatch_fonts.as_ref().map(|f| &f[2]),
        RoundFont::J10 => fonts.hatch_fonts.as_ref().map(|f| &f[3]),
        RoundFont::Tiny => fonts.tiny.as_ref(),
        _ => None,
    };
    text.split('\n')
        .flat_map(|p| match f {
            Some(f) => f.wrap(p, width),
            None => vec![p.to_string()],
        })
        .collect()
}

/// A font's line height (12 without the font).
fn line_height(fonts: &Fonts, font: RoundFont) -> i32 {
    let f = match font {
        RoundFont::J15 => fonts.hatch_fonts.as_ref().map(|f| &f[1]),
        RoundFont::J12 => fonts.hatch_fonts.as_ref().map(|f| &f[2]),
        RoundFont::J10 => fonts.hatch_fonts.as_ref().map(|f| &f[3]),
        RoundFont::Tiny => fonts.tiny.as_ref(),
        _ => None,
    };
    f.map_or(12, ImageFont::height)
}

/// Lines word-wrapped and centred in the box (x, y, w): each line
/// centred on x + w/2, from y down.
#[allow(clippy::too_many_arguments)]
fn wrapped(
    fonts: &Fonts,
    font: RoundFont,
    text: &str,
    (x, y, w): (i32, i32, i32),
    colour: [u8; 3],
    z: f32,
    alpha: u8,
    labels: &mut Vec<Label>,
) {
    let lh = line_height(fonts, font);
    for (k, l) in wrap(fonts, font, text, w).into_iter().enumerate() {
        let mut lb = label(font, l, (x + w / 2, y + lh * k as i32), H::Centre, V::Top, colour, z);
        lb.alpha = alpha;
        labels.push(lb);
    }
}


/// A button's label: the exe's, by what the button does.
fn button_text(
    b: &crate::vt_layout::VtBtn,
    v: &VirtualScreen,
    tank: &VirtualTank,
    texts: &VtTexts,
) -> String {
    use insaniquarium_sim::virtual_screen::VtInput as I;
    let s = match b.input {
        I::FeedClose => VtStr::FoodClose,
        I::FishHideAll if v.any_slot_shown(tank) => VtStr::HideAll,
        I::FishHideAll => VtStr::ShowAll,
        I::FishReturn | I::PetsReturn | I::SetupReturn => VtStr::ReturnToTank,
        I::FishHide => {
            let hidden = v
                .selected_fish()
                .and_then(|id| tank.fish(id))
                .is_some_and(|f| f.hidden);
            if hidden { VtStr::Show } else { VtStr::Hide }
        }
        I::FishRename => VtStr::Rename,
        I::FishSell | I::SetupSell => VtStr::Sell,
        I::SetupScreensaver => VtStr::Screensaver,
        I::SetupPrev => VtStr::Prev,
        I::SetupNext => VtStr::Next,
        // The store's (vti-store's).
        _ => return b.text.to_string(),
    };
    texts.get(s).to_string()
}

/// A top-bar button's label and tooltip (`0x53e280`'s table).
fn bar_texts(b: VtButton) -> (VtStr, VtStr) {
    match b {
        VtButton::Store => (VtStr::CaptionStore, VtStr::TipStore),
        VtButton::Fish => (VtStr::LabelFish, VtStr::TipFish),
        VtButton::Pets => (VtStr::LabelPets, VtStr::TipPets),
        VtButton::Feed => (VtStr::LabelFeed, VtStr::TipFeed),
        VtButton::Tank => (VtStr::CaptionTank, VtStr::TipTank),
        VtButton::Back => (VtStr::LabelBack, VtStr::TipBack),
    }
}

/// The current view's buttons, drawn with their art and the exe's labels.
#[allow(clippy::too_many_arguments)]
fn view_buttons(
    v: &VirtualScreen,
    tank: &VirtualTank,
    texts: &VtTexts,
    cursor: Option<(i32, i32)>,
    down: bool,
    z: f32,
    pics: &mut Vec<Placed>,
    labels: &mut Vec<Label>,
) {
    for b in buttons(v, tank) {
        let text = button_text(&b, v, tank, texts);
        button(b.rect, button_art(b.input), &text, cursor, down, z, pics, labels);
    }
}

/// Everything textual and composited the current view shows.
fn overlay(
    v: &VirtualScreen,
    tank: &VirtualTank,
    shells: i32,
    cursor: Option<(i32, i32)>,
    down: bool,
    fonts: &Fonts,
    help: &str,
) -> (Vec<Placed>, Vec<Label>) {
    let texts = &fonts.vt_texts;
    let mut pics = Vec::new();
    let mut labels = Vec::new();
    match v.view {
        VtView::Tank => tank_overlay(v, tank, shells, cursor, down, fonts, &mut pics, &mut labels),
        VtView::Store => {
            // Behind the store's windows (the item plates fill them).
            pics.push((Pic::Fill([10, 40, 70], 640, 480), 0, 0, -1.0));
            store_overlay(v, tank, shells, cursor, down, fonts, &mut pics, &mut labels);
        }
        VtView::Fish => fish_overlay(v, tank, fonts, &mut labels),
        VtView::Pets => pics.push((Pic::Background(Bg::Pets), 0, 0, 5.0)),
        VtView::Setup => setup_overlay(v, tank, fonts, help, &mut labels),
    }
    match v.view {
        VtView::Fish => pics.push((Pic::Background(Bg::Fish), 0, 0, 5.0)),
        VtView::Setup => pics.push((Pic::Background(Bg::Setup), 0, 0, 5.0)),
        _ => {}
    }
    if v.view != VtView::Store {
        view_buttons(v, tank, texts, cursor, down, 5.6, &mut pics, &mut labels);
    }
    (pics, labels)
}

/// The tank's texts: the top bar's labels and tooltip, the shell counter,
/// the food strip, the names, the pickup popups and the help arrow.
#[allow(clippy::too_many_arguments)]
fn tank_overlay(
    v: &VirtualScreen,
    tank: &VirtualTank,
    shells: i32,
    cursor: Option<(i32, i32)>,
    _down: bool,
    fonts: &Fonts,
    pics: &mut Vec<Placed>,
    labels: &mut Vec<Label>,
) {
    let texts = &fonts.vt_texts;
    // The bar labels: FONT_TINY (110, 250, 110), centred, their tops 45
    // px down the button (baseline = ascent + 45).
    for (i, b) in VtButton::ALL.into_iter().enumerate() {
        let (x, y, w, _) = bay_rect(i);
        let mut l = label(
            RoundFont::Tiny,
            texts.get(bar_texts(b).0),
            (x + w / 2, y + 45),
            H::Centre,
            V::Top,
            BAR_GREEN,
            5.3,
        );
        if !v.bar_enabled(b, tank) {
            l.alpha = 120;
        }
        labels.push(l);
    }
    // The tooltip at (bx + 15, by + 60) while the pointer is over a button.
    // Its look (a pale box, black FONT_TINY) is the port's: the tooltip
    // widget's drawing wasn't decoded.
    if v.dialog.is_none()
        && let Some((cx, cy)) = cursor
        && let Some(i) = VtButton::ALL.iter().position(|&b| bay_at(cx, cy) == Some(b))
    {
        let (bx, by, ..) = bay_rect(i);
        let tip = texts.get(bar_texts(VtButton::ALL[i]).1);
        let w = fonts.tiny.as_ref().map_or(6 * tip.len() as i32, |f| f.width(tip.as_bytes()));
        let h = line_height(fonts, RoundFont::Tiny) + 4;
        let (x, y) = (bx + 15, by + 60);
        pics.push((Pic::Fill([255, 255, 200], w + 8, h), x, y, 5.8));
        pics.push((Pic::Outline([0, 0, 0], w + 8, h), x, y, 5.81));
        labels.push(label(RoundFont::Tiny, tip, (x + 4, y + 2), H::Left, V::Top, [0; 3], 5.82));
    }
    // The shell counter (`board+0x438`, (535, 40, 80), mode 5's colour).
    labels.push(label(
        RoundFont::C12,
        shells.to_string(),
        (615, 40),
        H::Right,
        V::Top,
        [250, 155, 150],
        5.3,
    ));
    if v.feed_bar {
        // FoodDialog: ARGB 0xB0000000 with a white outline, the caption's
        // two lines at x 10 in JF12outline yellow.
        let (x, y, w, h) = FEED_STRIP;
        pics.push((Pic::Shade(0xb0, w, h), x, y, 5.5));
        pics.push((Pic::Outline(WHITE, w, h), x, y, 5.51));
        for (k, s) in [VtStr::FoodLine1, VtStr::FoodLine2].into_iter().enumerate() {
            labels.push(label(
                RoundFont::J12,
                texts.get(s),
                (10, y + 22 + 16 * k as i32),
                H::Left,
                V::Base,
                [255, 255, 0],
                5.52,
            ));
        }
    }
    // Names (`GameObject::DrawName`): as stored, JF10outline, centred on
    // the body, baseline 2 px above its bottom; white, or (214, 207, 41)
    // with the hungry look.
    if tank.settings.show_names {
        for f in tank.fish.iter().filter(|f| !f.hidden && !f.name.is_empty()) {
            if let Some((x, y)) = v.body(f.id) {
                let size = if f.species == Species::Ultravore { 160 } else { 80 };
                let colour = if v.hungry_look(tank, f.id) {
                    HUNGRY_NAME
                } else {
                    WHITE
                };
                labels.push(label(
                    RoundFont::J10,
                    f.name.clone(),
                    (x + size / 2, y + size - 2),
                    H::Centre,
                    V::Base,
                    colour,
                    3.5,
                ));
            }
        }
    }
    // "+N" after a pickup: rising 30 px/s, left-aligned on its baseline at
    // the drop's top-left.
    for p in v.popups.iter().filter(|p| p.age < POPUP_TICKS) {
        let rise = p.age * 30 * 28 / 1000;
        labels.push(label(
            RoundFont::J12,
            p.reason.map_or_else(|| format!("+{}", p.shells), str::to_string),
            (p.x, p.y - 12 - rise),
            H::Left,
            V::Top,
            [255, 240, 120],
            3.6,
        ));
    }
    // The help arrow's two lines while the tank has no fish.
    if help_arrow(v, tank) {
        for (s, at) in [(VtStr::HelpArrow1, (125, 95)), (VtStr::HelpArrow2, (140, 107))] {
            labels.push(label(RoundFont::J10, texts.get(s), at, H::Left, V::Base, BAR_GREEN, 5.3));
        }
    }
}

/// The help arrow under the Store button: shown while the tank has no fish
/// and no dialog is open.
fn help_arrow(v: &VirtualScreen, tank: &VirtualTank) -> bool {
    tank.fish.is_empty() && v.dialog.is_none() && !v.feed_bar
}

/// Fish Setup's texts (`0x528dd0` and the info card).
fn fish_overlay(v: &VirtualScreen, tank: &VirtualTank, fonts: &Fonts, labels: &mut Vec<Label>) {
    let texts = &fonts.vt_texts;
    let t = |s: VtStr| texts.get(s).to_string();
    // A hidden fish's red word at (x + 13, y + 50).
    for (i, id) in v.fish_slots.iter().enumerate() {
        if let Some(f) = id.and_then(|id| tank.fish(id))
            && f.hidden
        {
            let (x, y, ..) = fish_slot_rect(i);
            labels.push(label(
                RoundFont::J12,
                t(VtStr::Hidden),
                (x + 13, y + 50),
                H::Left,
                V::Base,
                [255, 96, 96],
                5.2,
            ));
        }
    }
    let Some(f) = v.selected_fish().and_then(|id| tank.fish(id)) else {
        // No selection: JF15outline gold, wrapped in (230, 180, 180, 100).
        wrapped(
            fonts,
            RoundFont::J15,
            texts.get(VtStr::SelectFish),
            (230, 180, 180),
            LABEL_GOLD,
            5.4,
            255,
            labels,
        );
        return;
    };
    // The name: JF15outline gold, centred at y 80.
    labels.push(label(
        RoundFont::J15,
        f.name.clone(),
        (320, 80),
        H::Centre,
        V::Base,
        LABEL_GOLD,
        5.4,
    ));
    // The fields cross-fade with the price panel while Sell is hovered:
    // the info at `info_fade·255/8`, the prices at the rest.
    let ia = (v.info_fade.clamp(0, INFO_FADE) * 255 / INFO_FADE) as u8;
    let pa = 255 - ia;
    let lh = line_height(fonts, RoundFont::J10);
    let step = lh + (lh as f32 * 1.75).round() as i32;
    let field = |head: String, value: String, y: i32, alpha: u8, labels: &mut Vec<Label>| {
        for (text, dy, colour) in [(head, 0, LABEL_GOLD), (value, lh, WHITE)] {
            let mut l = label(RoundFont::J10, text, (320, y + dy), H::Centre, V::Base, colour, 5.4);
            l.alpha = alpha;
            labels.push(l);
        }
    };
    if ia > 0 {
        let mut y = 180;
        field(t(VtStr::PurchaseDate), purchase_date(f.born), y, ia, labels);
        y += step;
        field(t(VtStr::Hometown), texts.hometown(f.hometown).to_string(), y, ia, labels);
        y += step;
        field(t(VtStr::MentalState), texts.mood(f.mood_label()).to_string(), y, ia, labels);
        y += step;
        let mut l = label(
            RoundFont::J10,
            t(VtStr::Notes),
            (320, y),
            H::Centre,
            V::Base,
            LABEL_GOLD,
            5.4,
        );
        l.alpha = ia;
        labels.push(l);
        let notes = texts.likes(f.interests);
        wrapped(fonts, RoundFont::J10, &notes, (234, y + 5, 172), WHITE, 5.4, ia, labels);
    }
    if pa > 0 {
        let price = if f.purchase_price > 0 {
            texts.format(VtStr::ShellsFormat, f.purchase_price)
        } else {
            t(VtStr::NotApplicable)
        };
        field(t(VtStr::PurchasePrice), price, 190, pa, labels);
        let resale = match f.resale(v.now) {
            -1 => t(VtStr::FullRefund),
            n => texts.format(VtStr::ShellsFormat, n),
        };
        field(t(VtStr::ResaleValue), resale, 190 + step, pa, labels);
    }
}

/// Tank Setup's texts (`0x52a6d0`): the checkbox labels, the help line
/// and the screensaver's status line.
fn setup_overlay(
    _v: &VirtualScreen,
    tank: &VirtualTank,
    fonts: &Fonts,
    help: &str,
    labels: &mut Vec<Label>,
) {
    let texts = &fonts.vt_texts;
    for (i, c) in SETUP_CHECKS.into_iter().enumerate() {
        let (x, y, ..) = check_rect(i);
        let lines: Vec<(String, i32)> = if c == SetupCheck::AlwaysShowHungry {
            vec![
                (texts.get(VtStr::HungryLine1).to_string(), y + 15),
                (texts.get(VtStr::HungryLine2).to_string(), y + 30),
            ]
        } else {
            vec![(c.label().to_string(), y + 24)]
        };
        for (text, ly) in lines {
            labels.push(label(RoundFont::J10, text, (x + 43, ly), H::Left, V::Base, WHITE, 5.3));
        }
    }
    // The help line: wrapped to 520 and centred on (60, 70 − h/2, 520).
    let n = wrap(fonts, RoundFont::J10, help, 520).len() as i32;
    let h = n * line_height(fonts, RoundFont::J10);
    wrapped(fonts, RoundFont::J10, help, (60, 70 - h / 2, 520), [255, 255, 170], 5.3, 255, labels);
    // The status line, centred under the Screensaver button. The port has
    // no screensaver, so it always reads disabled.
    let (x, y, w, h) = SETUP_SCREENSAVER;
    let state = if tank.settings.screensaver { "enabled" } else { "disabled" };
    let mut text = texts.get(VtStr::ScreensaverIs).to_string();
    text = match text.find("%s") {
        Some(k) => format!("{}{state}{}", &text[..k], &text[k + 2..]),
        None => text,
    };
    labels.push(label(RoundFont::J10, text, (x + w / 2, y + h + 20), H::Centre, V::Base, WHITE, 5.3));
}

impl Fonts {
    /// Render whatever the Virtual Tank shows and isn't cached yet.
    fn update_vt(&mut self, v: &VirtualScreen, pics: &[Placed], labels: &[Label], images: &GameImages) {
        for l in labels {
            self.round_label(l.font, l.text.clone());
            if l.alpha < 255 {
                let key = faded_key(l);
                if !self.vt.contains_key(&key)
                    && let Some((img, _)) = self.round_labels.get(&(l.font, l.text.clone()))
                {
                    let mut r = (**img).clone();
                    for p in &mut r.pixels {
                        p[3] = (u32::from(p[3]) * u32::from(l.alpha) / 255) as u8;
                    }
                    self.vt.insert(key, Arc::new(r));
                }
            }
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
                Pic::Shade(a, w, h) => {
                    let mut r = Rgba::new_transparent(*w as u32, *h as u32);
                    r.pixels.fill([0, 0, 0, *a]);
                    Some(r)
                }
                Pic::Outline(c, w, h) => {
                    let (w, h) = (*w as u32, *h as u32);
                    let mut r = Rgba::new_transparent(w, h);
                    for y in 0..h {
                        for x in 0..w {
                            if x == 0 || y == 0 || x == w - 1 || y == h - 1 {
                                r.pixels[(y * w + x) as usize] = [c[0], c[1], c[2], 255];
                            }
                        }
                    }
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
                Pic::Background(bg) => self.vt_background(*bg, images),
            };
            if let Some(img) = img {
                self.vt.insert(key, Arc::new(img));
            }
        }
        // Add/Remove Pets: the Adventure pet screen's card and prompt.
        if let Some(ps) = &v.pet_screen
            && let (Some([_, f15, ..]), Some(tiny)) = (&self.hatch_fonts, &self.tiny)
        {
            for id in [ps.card(), ps.fallback] {
                if id >= 0 && !self.pets_info.contains_key(&id) {
                    let img = render_pet_info(f15, tiny, &pet_name_lines(&self.pet_texts, id));
                    self.pets_info.insert(id, Arc::new(img));
                }
            }
            let key = vt_pet_prompt(ps, &self.vt_texts);
            if !key.0.is_empty() && !self.pets_prompt.contains_key(&format!("{}\n{}", key.0, key.1)) {
                let img = render_pet_prompt(tiny, &key.0, &key.1);
                self.pets_prompt.insert(format!("{}\n{}", key.0, key.1), Arc::new(img));
            }
        }
    }

    /// A sub-screen's static layer.
    fn vt_background(&self, bg: Bg, img: &GameImages) -> Option<Rgba> {
        let [f17, f12, ..] = self.hatch_fonts.as_ref()?;
        let texts = &self.vt_texts;
        let white = [255; 3];
        let all = (0, 0, WIDTH as i32, HEIGHT as i32);
        let mut out = Rgba::new_transparent(WIDTH, HEIGHT);
        out.draw_image_box(img.get("IMAGE_SCREENBACK")?, (-5, -5, 650, 490));
        let title = img.get("IMAGE_SCREENTITLE")?;
        out.draw_image_box(title, (20, 0, 600, title.height as i32));
        let put = |out: &mut Rgba, id: &str, (x, y): (i32, i32)| -> Option<()> {
            let i = img.get(id)?;
            out.blit(i, (0, 0, i.width as i32, i.height as i32), (x, y), white, all);
            Some(())
        };
        let centred = |out: &mut Rgba, f: &ImageFont, text: &str, cx: i32, y: i32, c: [u8; 3]| {
            let w = f.width(text.as_bytes());
            f.draw(out, text.as_bytes(), cx - w / 2, y, c);
        };
        match bg {
            Bg::Fish => {
                let hole = img.get("IMAGE_SCREENTITLEHOLE")?;
                let (x, y, w, h) = FISH_HIDE_ALL;
                out.draw_image_box(hole, (x - 1, y - 1, w + 2, h + 2));
                let fb = img.get("IMAGE_FISHBOX")?;
                let (x, y, w, h) = FISH_CARD;
                let _ = w;
                out.draw_image_box(fb, (x, y, fb.width as i32, h));
                put(&mut out, "IMAGE_FISHBOXBUTTON", (221, 385))?;
                cut_holes(&mut out, img.get("IMAGE_PETBUTTONHOLE")?, (0..FISH_SLOTS).map(fish_slot_rect));
                centred(&mut out, f17, texts.get(VtStr::FishTitle), 320, 25, LABEL_GOLD);
            }
            Bg::Pets => {
                // The Adventure pet screen's, with no hole around Menu and
                // the VT title (`0x528690`).
                put(&mut out, "IMAGE_FISHBOX", (216, 48))?;
                put(&mut out, "IMAGE_FISHBOXBUTTON", (221, 243))?;
                cut_holes(
                    &mut out,
                    img.get("IMAGE_PETBUTTONHOLE")?,
                    (0..24).map(pet_screen::bubble),
                );
                f17.draw(&mut out, texts.get(VtStr::TipPets).as_bytes(), 215, 25, LABEL_GOLD);
            }
            Bg::Setup => {
                let hc = img.get("IMAGE_HORZCREASE")?;
                for y in [100, 400] {
                    let s = hc.tile(614, hc.height);
                    out.blit(&s, (0, 0, 614, s.height as i32), (13, y), white, all);
                }
                let vc = img.get("IMAGE_VERTCREASE")?;
                let s = vc.tile(vc.width, 298);
                out.blit(&s, (0, 0, s.width as i32, 298), (310, 105), white, all);
                for at in [(33, 115), (587, 115), (33, 385), (587, 385)] {
                    put(&mut out, "IMAGE_BOLT", at)?;
                }
                put(&mut out, "IMAGE_TANKCHOOSER", TANK_CHOOSER)?;
                let chooser = img.get("IMAGE_TANKCHOOSER")?;
                let cx = TANK_CHOOSER.0 + chooser.width as i32 / 2;
                centred(&mut out, f12, texts.get(VtStr::CurrentBackdrop), cx, 135, white);
                centred(&mut out, f17, texts.get(VtStr::SetupTitle), 320, 25, LABEL_GOLD);
            }
        }
        Some(out)
    }

    fn vt_text(&self, v: &VirtualScreen, pics: &[Placed], labels: &[Label]) -> Vec<Text> {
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
            let Some((img, ascent)) = self.round_labels.get(&(l.font, l.text.clone())) else {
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
                V::Base => l.y - ascent,
            };
            let image = if l.alpha < 255 {
                match self.vt.get(&faded_key(l)) {
                    Some(i) => i.clone(),
                    None => continue,
                }
            } else {
                img.clone()
            };
            out.push(Text {
                image,
                x: (x - 4) as f32,
                y: (y - 4) as f32,
                z: l.z,
                colour: l.colour,
            });
        }
        // Add/Remove Pets: the card cross-fades with the fade countdown as
        // in Adventure; the prompt over it.
        if let Some(ps) = &v.pet_screen {
            let at = |image: &Arc<Rgba>, z: f32, alpha: u8| Text {
                image: image.clone(),
                x: 0.0,
                y: 0.0,
                z,
                colour: [alpha; 3],
            };
            let c = ps.fade;
            let a = if (1..=4).contains(&c) {
                (c * 255 / 5) as u8
            } else {
                255
            };
            if let Some(img) = self.pets_info.get(&ps.card()) {
                out.push(at(img, 5.3, a));
            }
            if (1..=4).contains(&c)
                && let Some(img) = self.pets_info.get(&ps.fallback)
            {
                out.push(at(img, 5.31, 255 - a));
            }
            let (l1, l2) = vt_pet_prompt(ps, &self.vt_texts);
            if let Some(img) = self.pets_prompt.get(&format!("{l1}\n{l2}")) {
                out.push(at(img, 5.4, 255));
            }
        }
        out
    }
}

/// The cache key of a label's faded copy.
fn faded_key(l: &Label) -> String {
    format!("fade:{:?}:{}:{}", l.font, l.alpha, l.text)
}

/// The VT pets prompt: the Adventure first line and the exe's mode-5
/// second line (`0x528690`); empty when nothing more may be chosen.
fn vt_pet_prompt(ps: &PetScreen, texts: &VtTexts) -> (String, String) {
    match ps.prompt() {
        Some(l1) => (l1, texts.get(VtStr::PetsLine2).to_string()),
        None => (String::new(), String::new()),
    }
}

/// Cut `PETBUTTONHOLE`'s shape out of `bg` at each rect's top-left.
fn cut_holes(bg: &mut Rgba, cut: &Rgba, at: impl Iterator<Item = Rect>) {
    for (x, y, ..) in at {
        for j in 0..cut.height as i32 {
            for i in 0..cut.width as i32 {
                let (px, py) = (x + i, y + j);
                if cut.pixels[(j as u32 * cut.width + i as u32) as usize][3] != 0
                    && (0..WIDTH as i32).contains(&px)
                    && (0..HEIGHT as i32).contains(&py)
                {
                    bg.pixels[(py as u32 * WIDTH + px as u32) as usize][3] = 0;
                }
            }
        }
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
    let (pics, labels) = overlay(v, tank, shells, cursor, down, fonts, &help);
    fonts.update_vt(v, &pics, &labels, images);
    let mut cels = Vec::new();
    match v.view {
        VtView::Tank => tank_cels_vt(v, tank, cursor, down, &mut cels),
        VtView::Store => store_cels(v, tank, fonts, &mut cels),
        VtView::Fish => fish_screen_cels(v, tank, cursor, down, &mut cels),
        VtView::Pets => {
            if let Some(ps) = &v.pet_screen {
                pets_screen_cels(ps, cursor, down, &mut cels);
            }
        }
        VtView::Setup => setup_cels(v, tank, &mut cels),
    }
    Frame {
        cels,
        texts: fonts.vt_text(v, &pics, &labels),
    }
}


// -- Fish art ----------------------------------------------------------------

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

/// A species icon (cel 2 of its sheet; variants at stage 1) centred on
/// (cx, cy), at most `max` px.
/// `col` is the swim cel: 2 for a still icon (the remaster's `frame = 2`).
fn icon_cels(
    f: &VtFish,
    (cx, cy): (i32, i32),
    max: i32,
    col: i32,
    z: f32,
    alpha: i32,
    cels: &mut Vec<Cel>,
) {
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
        variant_cels(&r, col, x, y, z, false, cels);
    } else {
        let mut c = Cel::new(sheet, col, row, x, y, z);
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
    // The displayed pets, drawn as in Adventure.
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

    // IMAGE_TROPHYBAR and the six buttons (`MenuButtonWidget` draw
    // `0x530540`: the state image, the TROPHYBUTTONS icon at (5, 1), the
    // label (an overlay text) and MENUBUTTONREFLECTION).
    cels.push(Cel::new("IMAGE_TROPHYBAR", 0, 0, 0, 0, 5.0));
    for (i, btn) in VtButton::ALL.into_iter().enumerate() {
        let r = bay_rect(i);
        let (bx, by) = (r.0, r.1);
        let enabled = v.bar_enabled(btn, tank);
        let hot = enabled && v.dialog.is_none() && cursor.is_some_and(|c| inside(r, c));
        let art = match (hot, down) {
            (true, true) => "IMAGE_MENUBTND",
            (true, false) => "IMAGE_MENUBTNO",
            _ => "IMAGE_MENUBTNU",
        };
        // A disabled button's look wasn't decoded: drawn faded.
        let a = if enabled { 255 } else { 120 };
        cels.push(Cel::new(art, 0, 0, bx, by, 5.1).alpha(a));
        cels.push(Cel::new("IMAGE_TROPHYBUTTONS", btn.icon_col(), 0, bx + 5, by + 1, 5.2).alpha(a));
        cels.push(Cel::new("IMAGE_MENUBUTTONREFLECTION", 0, 0, bx, by, 5.35).alpha(a));
    }
    if help_arrow(v, tank) {
        cels.push(Cel::new("IMAGE_HELPARROW", 0, 0, 100, 70, 5.3));
    }
    if v.feed_bar {
        // FoodDialog's cells: PETBTNU, pressed at (+1, +1), PETBTNO under
        // the pointer; the category's icon and a 40 px reflection.
        let cells = v.feed_cells(tank);
        for (i, &k) in cells.iter().enumerate() {
            let r = feed_option_rect(cells.len(), i);
            let (x, y) = (r.0, r.1);
            let hot = v.dialog.is_none() && cursor.is_some_and(|c| inside(r, c));
            let (art, d) = match (hot, down) {
                (true, true) => ("IMAGE_PETBTNU", 1),
                (true, false) => ("IMAGE_PETBTNO", 0),
                _ => ("IMAGE_PETBTNU", 0),
            };
            cels.push(Cel::new(art, 0, 0, x + d, y + d, 5.6));
            let (sheet, row, (dx, dy)) = match k {
                0 => ("IMAGE_SMALLSWIM", 0, (-10, -17)),
                1 => ("IMAGE_MONEY", 2, (-8, -12)),
                2 => ("IMAGE_MONEY", 5, (-8, -15)),
                3 => ("IMAGE_SCL_OSCAR", 0, (8, 3)),
                4 => ("IMAGE_SCL_ULTRA", 0, (8, 3)),
                5 => ("IMAGE_CHICKEN", 0, (6, 0)),
                6 => ("IMAGE_PIZZA", 0, (8, 2)),
                _ => ("IMAGE_ICECREAM", 0, (13, 0)),
            };
            cels.push(Cel::new(sheet, 0, row, x + d + dx, y + d + dy, 5.7));
            let mut refl = Cel::new("IMAGE_MENUBUTTONREFLECTION", 0, 0, x + d, y + d, 5.75);
            refl.size = Some((r.2, 40));
            cels.push(refl);
        }
    }
}

/// Fish Setup's slots (`FishButtonWidget`, under the background's holes),
/// their rings and reflections, and the card's swimming preview.
fn fish_screen_cels(
    v: &VirtualScreen,
    tank: &VirtualTank,
    cursor: Option<(i32, i32)>,
    down: bool,
    cels: &mut Vec<Cel>,
) {
    // The slot icons swim: a cel per 2 updates of the screen.
    let col = ((v.fish_anim / 2) % 10) as i32;
    let open = v.dialog.is_none();
    for i in 0..FISH_SLOTS {
        let r = fish_slot_rect(i);
        let (x, y) = (r.0, r.1);
        let f = v.fish_slots[i].and_then(|id| tank.fish(id));
        let hot = open && cursor.is_some_and(|c| inside(r, c));
        // PETBUTTON: 0 disabled (empty), 1 normal, 3 over, 2 down or
        // selected.
        let cel = match (f, v.selected == Some(i), hot, down) {
            (None, ..) => 0,
            (_, true, ..) | (_, _, true, true) => 2,
            (_, _, true, false) => 3,
            _ => 1,
        };
        cels.push(Cel::new("IMAGE_PETBUTTON", cel, 0, x, y, 1.0));
        if let Some(f) = f {
            // Icon mode 3: the 80×80 icon at (5, 0); a hidden fish keeps
            // its full icon.
            icon_cels(f, (x + 45, y + 40), 80, col, 1.1, 255, cels);
            cels.push(Cel::new("IMAGE_PETBUTTONREFLECT", 0, 0, x, y, 5.11));
        }
        cels.push(Cel::new("IMAGE_PETBUTTONRING", 0, 0, x, y, 5.1));
    }
    if let Some(f) = v.selected_fish().and_then(|id| tank.fish(id)) {
        // The preview: icon mode 4 at (320, 90), animated like the slots.
        let (px, py) = FISH_PREVIEW;
        icon_cels(f, (px + 40, py + 40), 80, col, 5.3, 255, cels);
    }
}

/// Add/Remove Pets' bubbles (the Adventure pet screen's: `PETBUTTON`
/// cels, a chosen bubble pressed), each owned pet's animated `SCL_*` icon,
/// the rings and reflections over the background and the card's picture.
fn pets_screen_cels(s: &PetScreen, cursor: Option<(i32, i32)>, down: bool, cels: &mut Vec<Cel>) {
    let hovered = cursor.and_then(|(x, y)| pet_at(x, y));
    let anim = (s.ticks / 2) % 10;
    for id in 0..24 {
        let (x, y, _, _) = pet_screen::bubble(id);
        let owned = s.owned[id as usize];
        let chosen = s.chosen[id as usize];
        let under = hovered == Some(id);
        let cel = match (owned, chosen, under, down) {
            (false, ..) => 0,
            (true, true, true, true) => 1,
            (true, true, ..) => 2,
            (true, false, true, true) => 2,
            (true, false, true, false) => 3,
            (true, false, false, _) => 1,
        };
        cels.push(Cel::new("IMAGE_PETBUTTON", cel, 0, x, y, 1.0));
        if owned && let Some(icon) = pet_scl(id) {
            cels.push(Cel::new(icon, anim, 0, x + 14, y + 10, 1.1));
        }
        cels.push(Cel::new("IMAGE_PETBUTTONRING", 0, 0, x, y, 5.1));
        if owned {
            cels.push(Cel::new("IMAGE_PETBUTTONREFLECT", 0, 0, x, y, 5.11));
        }
    }
    let c = s.fade;
    let a = if (1..=4).contains(&c) {
        (c * 255 / 5) as u8
    } else {
        255
    };
    let mut picture = |id: i32, alpha: u8, z: f32| {
        let Some(sheet) = pet_sheet(id) else { return };
        let t = s.ticks;
        let f = match id {
            1 | 6 => {
                let f = t % 18;
                if f > 9 { 18 - f } else { f }
            }
            5 | 10 | 11 | 14 => (t % 40) / 4,
            _ => (t % 20) / 2,
        };
        let (x, y) = match id {
            1 => (280, 85),
            16 => (240, 90),
            _ => (280, 90),
        };
        cels.push(Cel::new(sheet, f, 0, x, y, z).alpha(i32::from(alpha)));
    };
    picture(s.card(), a, 5.2);
    if (1..=4).contains(&c) {
        picture(s.fallback, 255 - a, 5.21);
    }
}

/// Tank Setup's pictures: the shown backdrop's `TANKBACKDROPn` in the
/// chooser and the checkboxes as they stand on the screen.
fn setup_cels(v: &VirtualScreen, tank: &VirtualTank, cels: &mut Vec<Cel>) {
    const BACKDROPS: [&str; 6] = [
        "IMAGE_TANKBACKDROP1",
        "IMAGE_TANKBACKDROP2",
        "IMAGE_TANKBACKDROP3",
        "IMAGE_TANKBACKDROP4",
        "IMAGE_TANKBACKDROP5",
        "IMAGE_TANKBACKDROP6",
    ];
    let (x, y) = BACKDROP_PICTURE;
    let id = tank.selected_backdrop.clamp(0, 5) as usize;
    cels.push(Cel::new(BACKDROPS[id], 0, 0, x, y, 5.2));
    for i in 0..SETUP_CHECKS.len() {
        let img = if v.setup_boxes[i] {
            "IMAGE_CHECKED"
        } else {
            "IMAGE_UNCHECKED"
        };
        let (cx, cy, ..) = check_rect(i);
        cels.push(Cel::new(img, 0, 0, cx, cy, 5.2));
    }
}

// -- The Fish Emporium (Deluxe `StoreScreen`) ---------------------------------
//
// `docs/re/screens/virtual-tank-store.md` "Layout and drawing" and "Item
// art": the buttons (plate + item art) under `IMAGE_STORESCREEN`, then the
// overlay (prices, highlights, Meryl, the speech), then Back and the shell
// counter on top.

const STORE_PRICE: [u8; 3] = [110, 250, 110];
const STORE_SOLD: [u8; 3] = [0xcc, 0xcc, 0xcc];
const STORE_HILIGHT: [u8; 3] = [240, 255, 193];
const STORE_SHELL_COUNT: [u8; 3] = [250, 155, 150];
const STORE_BACK_LABEL: [u8; 3] = [255, 240, 0];
/// The sold text (`0x5a7ca4`, a 4-character UI label).
const SOLD: &str = "SOLD";

/// Is store button `s` drawn over, down or selected (cel 1, the
/// highlight)? Down implies over; a modal dialog takes the over.
fn store_lit(v: &VirtualScreen, s: usize) -> bool {
    v.store_selected == Some(s) || (v.store_over == Some(s) && v.dialog.is_none())
}

/// A fish's store icon (fish slot 79): its class's 80-px cel at the
/// button-local offset of size class `k`, unscaled, swimming with the
/// button's update counter `c`.
fn store_fish_cels(o: &FishOffer, k: usize, (bx, by): (i32, i32), c: u32, z: f32, cels: &mut Vec<Cel>) {
    let at = |t: [(i32, i32); 3]| (bx + t[k].0, by + t[k].1);
    let col = ((c / 2) % 10) as i32;
    match o.species {
        Species::Guppy | Species::Carnivore if o.variant => {
            let (x, y) = if o.species == Species::Guppy {
                at([(19, 20), (10, 17), (19, 0)])
            } else {
                at([(17, 17), (7, 17), (17, 0)])
            };
            // The offer as a record, for its colours.
            let r = VirtualTank::new(1).new_fish(o, 0, 0, &mut sexy_core::rand::MtRand::new(1));
            variant_cels(&r, col, x, y, z, false, cels);
        }
        Species::Guppy => {
            let (x, y) = at([(19, 20), (10, 17), (19, 0)]);
            cels.push(Cel::new("IMAGE_SMALLSWIM", col, 0, x, y, z));
        }
        Species::Carnivore => {
            let (x, y) = at([(17, 17), (7, 17), (17, 0)]);
            cels.push(Cel::new("IMAGE_SMALLSWIM", col, 4, x, y, z));
        }
        Species::Ultravore => {
            let (x, y) = at([(13, -22), (3, -22), (3, -42)]);
            let mut cel = Cel::new("IMAGE_ULTRA", col, 0, x, y, z);
            if o.sid == 4 {
                cel = cel.tint(rgb(0xffaaff));
            }
            cels.push(cel);
        }
        Species::Beetlemuncher => {
            let (x, y) = at([(23, 20), (15, 17), (20, 0)]);
            cels.push(Cel::new("IMAGE_GEKKO", col, 0, x, y, z));
        }
        Species::Starcatcher => {
            let (x, y) = at([(20, 17), (5, 17), (15, -5)]);
            cels.push(Cel::new("IMAGE_STARCATCHER", col, 0, x, y, z));
        }
        Species::Guppycruncher => {
            let (x, y) = at([(19, 17), (5, 13), (15, -5)]);
            cels.push(Cel::new("IMAGE_GRUBBER", col, 0, x, y, z));
        }
        Species::Breeder => {
            let (x, y) = at([(18, 20), (7, 20), (15, 0)]);
            cels.push(Cel::new("IMAGE_BREEDER", col, 0, x, y, z));
        }
        Species::SylvesterFish => {
            // Store fish are stage 0: the 160-px SYLV.
            let (x, y) = at([(-20, 0), (-25, 0), (-20, -10)]);
            cels.push(Cel::new("IMAGE_SYLV", col, 0, x, y, z));
        }
        Species::BallFish => {
            let (x, y) = at([(35, 35), (20, 30), (30, 10)]);
            cels.push(Cel::new("IMAGE_BALLS", ((c / 4) % 10) as i32, 0, x, y, z));
        }
        Species::BiFish => {
            // The counter wraps at 20: form 0 swims c/2, form 1 ping-pongs.
            let c = (c % 20) as i32;
            let (col, row, right) = if o.draw_form == 0 {
                (c / 2, 5, (15, 5))
            } else {
                ((c - 10).abs().min(9), 2, (15, 0))
            };
            let (x, y) = at([(15, 20), (5, 15), right]);
            cels.push(Cel::new("IMAGE_BILATERUS", col, row, x, y, z));
        }
    }
}

/// The store's cels: plates and item art (under `IMAGE_STORESCREEN`),
/// then the overlay's shells, highlights, Meryl and the speech bubble.
fn store_cels(v: &VirtualScreen, tank: &VirtualTank, fonts: &Fonts, cels: &mut Vec<Cel>) {
    let Some(stock) = &v.stock else { return };
    let c = v.store_ticks;
    for (s, o) in stock.slots.iter().enumerate() {
        let (bx, by, ..) = STORE_BUTTONS[s];
        let lit = store_lit(v, s);
        let sold = v.store_sold(tank, s);
        let ((px, py), plate) = store_plate(s);
        cels.push(Cel::new(plate, i32::from(lit), 0, bx + px, by + py, 0.8));
        if !sold {
            match &o.kind {
                OfferKind::Fish(f) => store_fish_cels(f, store_size_class(s), (bx, by), c, 1.0, cels),
                OfferKind::Upgrade(Upgrade::Bubbulator) => {
                    cels.push(Cel::new("IMAGE_BUBBULATOR_STORE", 0, 0, bx + 35, by + 23, 1.0));
                }
                OfferKind::Upgrade(Upgrade::AlienAttractor) => {
                    cels.push(Cel::new("IMAGE_AA_STORE", 0, 0, bx + 30, by + 20, 1.0));
                }
                OfferKind::Upgrade(Upgrade::FoodUpgrade) => {
                    let col = ((c / 4) % 10) as i32;
                    cels.push(Cel::new("IMAGE_FOOD", col, 2, bx + 40, by + 40, 1.0));
                }
                OfferKind::Backdrop(id) => {
                    cels.push(Cel::new("IMAGE_STOREBACKDROPS", *id, 0, bx, by, 1.0));
                    if lit {
                        cels.push(
                            Cel::new("IMAGE_STOREBACKDROPS", *id, 0, bx, by, 1.01)
                                .tint([50, 50, 50])
                                .additive(),
                        );
                    }
                }
            }
        }
        // Button slot 44: the shell left of the price, the highlight.
        if !sold {
            let (ax, ay) = store_price_anchor(s);
            let w = fonts.round_width(RoundFont::C12o, &o.price.to_string());
            let x = ax - w / 2 + 45;
            cels.push(Cel::new("IMAGE_STORESHELL", 0, 0, bx + x - 20, by + ay + 3, 2.1));
        }
        if lit {
            let ((hx, hy), sheet) = store_highlight(s);
            cels.push(Cel::new(sheet, 0, 0, bx + hx, by + hy, 2.15).tint(STORE_HILIGHT));
        }
    }
    cels.push(Cel::new("IMAGE_STORESCREEN", 0, 0, 0, 0, 1.5));
    if let Some(cel) = v.blink_cel() {
        cels.push(Cel::new("IMAGE_MERYLBLINK", cel, 0, MERYL_BLINK.0, MERYL_BLINK.1, 2.3));
    }
    if v.speech(tank).is_some() {
        cels.push(Cel::new("IMAGE_SPEECHBUBBLE", 0, 0, SPEECH_BUBBLE.0, SPEECH_BUBBLE.1, 2.5));
    }
}

/// Greedy word wrap of one line at `w` px.
fn wrap_px(line: &str, w: i32, width: impl Fn(&str) -> i32) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for word in line.split(' ') {
        let try_line = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
        if !cur.is_empty() && width(&try_line) > w {
            out.push(std::mem::replace(&mut cur, word.to_string()));
        } else {
            cur = try_line;
        }
    }
    out.push(cur);
    out
}

/// The store's text and its Back button: prices (or SOLD), the shell
/// counter, Back, and Meryl's speech (word-wrapped in its rect).
#[allow(clippy::too_many_arguments)]
fn store_overlay(
    v: &VirtualScreen,
    tank: &VirtualTank,
    shells: i32,
    cursor: Option<(i32, i32)>,
    down: bool,
    fonts: &Fonts,
    pics: &mut Vec<Placed>,
    labels: &mut Vec<Label>,
) {
    if let Some(stock) = &v.stock {
        for (s, o) in stock.slots.iter().enumerate() {
            let (bx, by, ..) = STORE_BUTTONS[s];
            let (ax, ay) = store_price_anchor(s);
            // `x = anchor − w/2 + 45` is the left edge: centre at anchor + 45.
            let (text, colour, cx) = if v.store_sold(tank, s) {
                (SOLD.to_string(), STORE_SOLD, ax + 40)
            } else {
                (o.price.to_string(), STORE_PRICE, ax + 45)
            };
            labels.push(label(RoundFont::C12o, text, (bx + cx, by + ay), H::Centre, V::Top, colour, 2.1));
        }
    }
    // The counter: ContinuumBold12, right-justified in its rect.
    let (sx, sy, sw, _) = STORE_SHELLS;
    labels.push(label(
        RoundFont::C12,
        shells.to_string(),
        (sx + sw, sy),
        H::Right,
        V::Top,
        STORE_SHELL_COUNT,
        2.7,
    ));
    // Back: a DIALOGBUTTON (up / over / down thirds), JF10 outline label.
    let (bx, by, bw, bh) = STORE_BACK;
    let over = v.dialog.is_none() && cursor.is_some_and(|c| inside(STORE_BACK, c));
    let cel = match (over, down) {
        (true, true) => 2,
        (true, false) => 1,
        _ => 0,
    };
    pics.push((
        Pic::Boxed {
            image: "IMAGE_DIALOGBUTTON",
            cel,
            cels: 3,
            w: bw,
            h: bh,
        },
        bx,
        by,
        2.7,
    ));
    labels.push(label(
        RoundFont::J10,
        "Back",
        (bx + bw / 2, by + bh / 2),
        H::Centre,
        V::Mid,
        STORE_BACK_LABEL,
        2.71,
    ));
    // Meryl's speech: FONT_BLAMBOTPRO8, black, centred in (393, y, 200),
    // 20 px a line.
    if let Some(t) = v.speech(tank) {
        let text = fonts.vt_texts.store_text(&t);
        let nl = text.matches('\n').count();
        let mut y = speech_y(nl);
        for l in text.split('\n') {
            for line in wrap_px(l, SPEECH_W, |s| fonts.round_width(RoundFont::B8, s)) {
                labels.push(label(
                    RoundFont::B8,
                    line,
                    (SPEECH_X + SPEECH_W / 2, y),
                    H::Centre,
                    V::Top,
                    [0, 0, 0],
                    2.6,
                ));
                y += SPEECH_LINE;
            }
        }
    }
}
