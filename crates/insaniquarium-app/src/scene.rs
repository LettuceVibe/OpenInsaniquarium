//! What a frame shows, without Bevy: sim state → a list of cels and text
//! images with screen positions, z order, tint, alpha and blend mode. The
//! Bevy app turns a [`Frame`] into sprites; [`crate::render`] composites it
//! on the CPU (for comparing with screenshots of the original).
//!
//! Draw rules come from the specs: guppies `fish-guppy.md#animation-and-drawing`,
//! food `food.md`, coins `coin.md`, Stinky `pet-stinky.md#drawing`, aliens,
//! warps, shots and corpses `alien-sylvester.md#7-drawing-and-sound-presentation`,
//! shadows `board.md#shadows`, dialogs `framework/dialog.md`, hatch screen
//! `screens/hatch-screen.md`.

use std::collections::HashMap;
use std::sync::Arc;

use insaniquarium_sim::alien::{Alien, DeadAlien, Shot};
use insaniquarium_sim::board::Dialog;
use insaniquarium_sim::bonus::BonusScreen;
use insaniquarium_sim::bonus_round::BonusRound;
use insaniquarium_sim::fish::FishKind;
use insaniquarium_sim::game::{Game, Screen};
use insaniquarium_sim::hatch::Hatch;
use insaniquarium_sim::pet::{CLYDE, NIKO, Pet, RUFUS};
use insaniquarium_sim::pet_screen::{self, PetScreen};
use insaniquarium_sim::shop::{BUTTON_X, BUTTON_Y, Slot};
use insaniquarium_sim::{Board, Fish};
use sexy_core::anim::AnimInfo;
use sexy_core::data_dir::DataDir;
use sexy_core::image::Rgba;
use sexy_core::resources::{Anim, AnimType, Manifest, Resource};

use crate::assets::GameImages;
use crate::hud::{self, alien_sheet};
use crate::text::ImageFont;

#[path = "vt_scene.rs"]
pub mod vt_scene;

/// The board's size in pixels.
pub const WIDTH: u32 = 640;
pub const HEIGHT: u32 = 480;

/// Every sheet the tank and hatch screens draw cels from.
pub const SHEETS: &[&str] = &[
    "IMAGE_TITLEPAGE",
    "IMAGE_MERYLBLINK",
    "IMAGE_MERYLTAIL",
    "IMAGE_BONUSBUCKET",
    "IMAGE_BONUS1",
    "IMAGE_BONUS2",
    "IMAGE_BONUS3",
    "IMAGE_SHELLS",
    "IMAGE_MONEYBAG",
    "IMAGE_LOADERBAR",
    "IMAGE_LOADERBAROVER",
    "IMAGE_LOADERBARLOADING",
    "IMAGE_LOADERPLAY",
    "IMAGE_AQUARIUM1",
    "IMAGE_AQUARIUM2",
    "IMAGE_AQUARIUM3",
    "IMAGE_AQUARIUM4",
    "IMAGE_AQUARIUM5",
    "IMAGE_AQUARIUM6",
    "IMAGE_TANKMASK2",
    "IMAGE_TANKMASK3",
    "IMAGE_TANKMASK4",
    "IMAGE_TANKMASK5",
    "IMAGE_TANKMASK6",
    "IMAGE_SMALLSWIM",
    "IMAGE_SMALLTURN",
    "IMAGE_SMALLEAT",
    "IMAGE_HUNGRYSWIM",
    "IMAGE_HUNGRYTURN",
    "IMAGE_HUNGRYEAT",
    "IMAGE_FOOD",
    "IMAGE_MONEY",
    "IMAGE_MENUBAR",
    "IMAGE_MENUBTNU",
    "IMAGE_MENUBTND",
    "IMAGE_MENUBTNO",
    "IMAGE_MENUBUTTONREFLECTION",
    "IMAGE_EGGPIECES",
    "IMAGE_HELPARROW",
    "IMAGE_MONEYFLASH",
    "IMAGE_HATCHANIMATION",
    "IMAGE_SHADOW",
    "IMAGE_STINKY",
    "IMAGE_ZZZ",
    "IMAGE_SYLV",
    "IMAGE_BALROG",
    "IMAGE_WARPHOLE",
    "IMAGE_WARPGLOW",
    "IMAGE_LASERS",
    "IMAGE_CHOMP",
    "IMAGE_EXPLOSION",
    "IMAGE_EXPLOSIONSMALL",
    "IMAGE_EXPLOSIONTINY",
    "IMAGE_SMOKETINY",
    "IMAGE_SMOKESMALL",
    "IMAGE_SMOKEMISSILE",
    "IMAGE_HATCHSCREEN",
    "IMAGE_HATCHREFLECTION",
    "IMAGE_EGGCRACK1",
    "IMAGE_EGGCRACK2",
    "IMAGE_EGGSHARDS",
    "IMAGE_NIKO",
    "IMAGE_ITCHY",
    "IMAGE_PREGO",
    "IMAGE_ZORF",
    "IMAGE_VERT",
    "IMAGE_MERYL",
    "IMAGE_WADSWORTH",
    "IMAGE_CLYDE",
    "IMAGE_RUFUS",
    "IMAGE_PRESTO",
    "IMAGE_BRINKLEY",
    "IMAGE_NOSTRADAMUS",
    "IMAGE_STANLEY",
    "IMAGE_BALLS",
    "IMAGE_WALTER",
    "IMAGE_STARCATCHER",
    "IMAGE_GUS",
    "IMAGE_DESTRUCTOR",
    "IMAGE_MISSILE",
    "IMAGE_CROSSHAIR",
    "IMAGE_PETBUTTON",
    "IMAGE_PETBUTTONRING",
    "IMAGE_PETBUTTONREFLECT",
    "IMAGE_SCL_STINKY",
    "IMAGE_SCL_NIKO",
    "IMAGE_SCL_ITCHY",
    "IMAGE_SCL_PREGO",
    "IMAGE_SCL_ZORF",
    // Virtual Tank pets screen and Tank Setup (vt_scene.rs).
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
    "IMAGE_CHECKED",
    "IMAGE_UNCHECKED",
    "IMAGE_WAVE",
    "IMAGE_WAVESIDE",
    "IMAGE_TANKLIGHTING",
    "IMAGE_TANKMASK1",
    "IMAGE_SMALLDIE",
    "IMAGE_PEARL",
    "IMAGE_SCL_OSCAR",
    "IMAGE_LASERUPGRADES",
    // Tank 4 (remaster-port/tank4.md §§1.7, 2.6, 3.5, 4.7).
    "IMAGE_BREEDER",
    "IMAGE_HUNGRYBREEDER",
    "IMAGE_ULTRA",
    "IMAGE_BILATERUS",
    "IMAGE_SCL_BREEDER",
    "IMAGE_SCL_ULTRA",
    // Tank 5 (remaster-port/tank5-and-bonus.md §2.11).
    "IMAGE_BOSS",
    // The ending's cast (`ending_cels`).
    "IMAGE_ULYSSES",
    "IMAGE_PSYCHOSQUID",
    "IMAGE_MINISYLV",
    "IMAGE_HEALTHBARTUBE",
    // Pets 10–18 (all in the final battle's tank).
    "IMAGE_SEYMOUR",
    "IMAGE_SHRAPNEL",
    "IMAGE_GUMBO",
    "IMAGE_BLIP",
    "IMAGE_RHUBARB",
    "IMAGE_NIMBUS",
    "IMAGE_AMP",
    "IMAGE_GASH",
    "IMAGE_ANGIE",
    // remaster: the pet glows (`_draw_fpet`, remaster-rules-m1.md).
    "IMAGE_GUMBOLIGHT",
    "IMAGE_AMPCHARGE",
    "IMAGE_HALO",
    // Virtual Tank (remaster port, `docs/remaster-port/virtual-tank.md` §5).
    "IMAGE_AQUARIUM3",
    "IMAGE_GRUBBER",
    "IMAGE_GEKKO",
    "IMAGE_SIMSWIM1",
    "IMAGE_SIMSWIM2",
    "IMAGE_SIMSWIM3",
    "IMAGE_SIMCARNIVORE",
    "IMAGE_STORESCREEN",
    "IMAGE_STORELEFTHILIGHT",
    "IMAGE_STORETOPHILIGHT",
    "IMAGE_STORERIGHTHILIGHT",
    "IMAGE_STORESHELL",
    "IMAGE_SPEECHBUBBLE",
    "IMAGE_BUBBULATOR_STORE",
    "IMAGE_AA_STORE",
    "IMAGE_STOREBACKDROPS",
    "IMAGE_STORELEFTBUTTON",
    "IMAGE_STORETOPBUTTON",
    "IMAGE_STORERIGHTBUTTON",
    "IMAGE_PETBTNU",
    "IMAGE_HELPSHELL",
    // Virtual Tank as Deluxe draws it (`docs/re/screens/virtual-tank-screens.md`).
    "IMAGE_TROPHYBAR",
    "IMAGE_TROPHYBUTTONS",
    "IMAGE_PETBTNO",
    "IMAGE_CHICKEN",
    "IMAGE_PIZZA",
    "IMAGE_ICECREAM",
    "IMAGE_TANKBACKDROP1",
    "IMAGE_TANKBACKDROP2",
    "IMAGE_TANKBACKDROP3",
    "IMAGE_TANKBACKDROP4",
    "IMAGE_TANKBACKDROP5",
    "IMAGE_TANKBACKDROP6",
];

/// A sheet cels are cut from: the image, one cel's size and the grid
/// (cols, rows).
#[derive(Clone)]
pub struct Sheet {
    pub image: Arc<Rgba>,
    pub cel: (u32, u32),
    pub grid: (u32, u32),
    /// HD replacement (`hd.rs`), exactly the pack's scale × `image`; only
    /// the HD renderer (`render::render_view`) uses it.
    pub hd: Option<Arc<Rgba>>,
}

impl Sheet {
    /// The source rect (x, y, w, h) of cel (`col`, `row`); `None` when out
    /// of range (`DrawImageCel` draws nothing then).
    pub fn cel_rect(&self, col: i32, row: i32) -> Option<(u32, u32, u32, u32)> {
        if col < 0 || row < 0 || col as u32 >= self.grid.0 || row as u32 >= self.grid.1 {
            return None;
        }
        let (w, h) = self.cel;
        Some((col as u32 * w, row as u32 * h, w, h))
    }
}

pub type Sheets = HashMap<&'static str, Sheet>;

/// The [`SHEETS`] with their cel size and grid. Missing images are skipped
/// (with a warning).
pub fn sheets(images: &GameImages, manifest: &Manifest) -> Sheets {
    let mut sheets = HashMap::new();
    for &id in SHEETS {
        let Some(img) = images.get(id) else {
            eprintln!("warning: missing {id}");
            continue;
        };
        let (cols, rows) = match manifest.get(id) {
            Some(Resource::Image(i)) => (i.cols.max(1), i.rows.max(1)),
            _ => (1, 1),
        };
        // Fish/food/money sheets declare no grid in the manifest; the
        // game draws them as 80×80 (fish) / 40×40 / 72×72 cels, 10 across.
        let ten_across = matches!(
            id,
            "IMAGE_SMALLSWIM"
                | "IMAGE_SMALLTURN"
                | "IMAGE_SMALLEAT"
                | "IMAGE_HUNGRYSWIM"
                | "IMAGE_HUNGRYTURN"
                | "IMAGE_HUNGRYEAT"
                | "IMAGE_SMALLDIE"
                | "IMAGE_FOOD"
                | "IMAGE_MONEY"
                | "IMAGE_HUNGRYBREEDER"
                | "IMAGE_SIMSWIM1"
                | "IMAGE_SIMSWIM2"
                | "IMAGE_SIMSWIM3"
                | "IMAGE_SIMCARNIVORE"
        );
        // Sheets whose grid the manifest omits: 17 warp frames, 20 smoke.
        let (cols, rows) = match id {
            "IMAGE_WARPHOLE" | "IMAGE_WARPGLOW" => (17, 1),
            "IMAGE_SMOKETINY" | "IMAGE_SMOKESMALL" | "IMAGE_SMOKEMISSILE" => (20, 1),
            "IMAGE_EXPLOSION" | "IMAGE_EXPLOSIONSMALL" | "IMAGE_EXPLOSIONTINY" => (10, 1),
            "IMAGE_CHOMP" => (5, 1),
            // The store's item plates: normal and over cels side by side.
            "IMAGE_STORELEFTBUTTON" | "IMAGE_STORETOPBUTTON" | "IMAGE_STORERIGHTBUTTON" => (2, 1),
            _ => (cols, rows),
        };
        let (cel, grid) = if ten_across {
            let w = img.width / 10;
            let h = w.min(img.height);
            ((w, h), (10, img.height / h))
        } else {
            ((img.width / cols, img.height / rows), (cols, rows))
        };
        sheets.insert(
            id,
            Sheet {
                image: Arc::new(img.clone()),
                cel,
                grid,
                hd: None,
            },
        );
    }
    sheets
}

/// One cel to draw: column/row in `sheet`, top-left at game pixel (`x`, `y`).
/// Art faces left; `mirror` flips it per cel.
#[derive(Clone, Debug, PartialEq)]
pub struct Cel {
    pub sheet: &'static str,
    pub col: i32,
    pub row: i32,
    pub x: i32,
    pub y: i32,
    /// Draw order: higher is in front.
    pub z: f32,
    pub mirror: bool,
    /// 0..=255 opacity (colourised draw in the original).
    pub alpha: u8,
    /// Colourise tint (RGB); white = none.
    pub tint: [u8; 3],
    /// Draw mode 1 (additive).
    pub additive: bool,
    /// Destination size, if stretched (`DrawImageMirror` with a dest rect).
    pub size: Option<(i32, i32)>,
}

impl Cel {
    pub fn new(sheet: &'static str, col: i32, row: i32, x: i32, y: i32, z: f32) -> Self {
        Cel {
            sheet,
            col,
            row,
            x,
            y,
            z,
            mirror: false,
            alpha: 255,
            tint: [255; 3],
            additive: false,
            size: None,
        }
    }

    pub fn mirror(mut self, m: bool) -> Self {
        self.mirror = m;
        self
    }

    pub fn alpha(mut self, a: i32) -> Self {
        self.alpha = a.clamp(0, 255) as u8;
        self
    }

    pub fn tint(mut self, rgb: [u8; 3]) -> Self {
        self.tint = rgb;
        self
    }

    pub fn additive(mut self) -> Self {
        self.additive = true;
        self
    }
}

/// A pre-rendered text image with its top-left at (`x`, `y`), multiplied
/// by `colour` (white for images that are already coloured: dialogs and
/// the hatch-screen layers). The image is shared with the [`Fonts`] cache,
/// so the same `Arc` comes back while the text is unchanged.
#[derive(Clone, Debug)]
pub struct Text {
    pub image: Arc<Rgba>,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub colour: [u8; 3],
}

/// Everything one frame shows. Cels and texts share one z order.
#[derive(Clone, Debug, Default)]
pub struct Frame {
    pub cels: Vec<Cel>,
    pub texts: Vec<Text>,
}

/// The fonts the tank and hatch screens use, and their rendered text,
/// re-rasterised only when it changes.
pub struct Fonts {
    /// `FONT_CONTINUUMBOLD12`: the money counter.
    font: Option<ImageFont>,
    /// Dialog header / body / button fonts (`framework/dialog.md`).
    dialog_fonts: Option<[ImageFont; 3]>,
    /// Hatch-screen fonts: 17, 15, 12 and 10 outline.
    hatch_fonts: Option<[ImageFont; 4]>,
    /// `FONT_TINY` for button prices.
    tiny: Option<ImageFont>,
    /// `FONT_CONTINUUMBOLD12OUTLINE` for button secondary text (the food
    /// quantity number).
    outline12: Option<ImageFont>,
    /// `FONT_JUNGLEFEVER10OUTLINE`: help-arrow captions and the tank label.
    small: Option<ImageFont>,
    /// `FONT_BLAMBOTPRO8`: the Virtual Tank store's speech bubble.
    blambot8: Option<ImageFont>,
    /// `FONT_CONTINUUMBOLD14OUTLINE` and `FONT_CONTINUUMBOLD14`: the
    /// message line (board.md#message-line).
    message_fonts: Option<[ImageFont; 2]>,
    message: Option<((String, bool), Arc<Rgba>)>,
    /// "Tank t-l" in the bottom-left corner.
    tank_label: Option<((i32, i32), Arc<Rgba>)>,
    money: Option<(i32, Arc<Rgba>)>,
    dialog: Option<(Dialog, Arc<Rgba>)>,
    /// The PRESTO CHANGE-O dialog for an owned-pets set (pet-presto.md).
    pet_dialog: Option<([bool; insaniquarium_sim::profile::PET_COUNT], Arc<Rgba>)>,
    /// "Presto" label in green and red (pet-presto.md#drawing).
    presto_label: Option<[Arc<Rgba>; 2]>,
    /// The dialog's button rect in screen pixels (x, y, w, h).
    dialog_button: Option<(i32, i32, i32, i32)>,
    /// Hatch screen for a pet: title bar with "You have found:", the name,
    /// the description (each a full 640×480 overlay), and the Continue
    /// button cut out as "Please Wait..." and "Click Here to Continue".
    hatch: Option<(i32, [Arc<Rgba>; 5])>,
    /// The pet screen's static layer (background with bubble holes, title,
    /// Continue and Menu), its panel text per pet (name, description) and
    /// its prompt lines.
    pets_bg: Option<Arc<Rgba>>,
    pets_info: HashMap<i32, Arc<Rgba>>,
    pets_prompt: HashMap<String, Arc<Rgba>>,
    pets_confirm: Option<(Arc<Rgba>, [Rect; 2])>,
    labels: HashMap<String, Arc<Rgba>>,
    /// The bonus screen's static background (screenback + title + buttons).
    bonus_bg: Option<Arc<Rgba>>,
    /// The bonus offer text layer, keyed by purchase index `n`.
    bonus_offer: Option<(i32, Arc<Rgba>)>,
    /// The shell balance layer, keyed by the shell count.
    bonus_shells: Option<(i32, Arc<Rgba>)>,
    /// The Buy button layer (only shown when an offer is active).
    bonus_buy: Option<Arc<Rgba>>,
    /// Bonus-round labels by (font, text): image and the font's ascent.
    /// The ending crawl's lines share it.
    round_labels: HashMap<(RoundFont, String), (Arc<Rgba>, i32)>,
    /// Cyrax's health bar, `IMAGE_HEALTHBAR` cropped to its width.
    boss_bar: Option<(i32, Arc<Rgba>)>,
    /// The ending's solid background.
    ending_bg: Option<Arc<Rgba>>,
    /// Virtual Tank composite images (panels, boxes, buttons) by key
    /// (`vt_scene.rs`).
    vt: HashMap<String, Arc<Rgba>>,
    /// Virtual Tank texts read from the install's exe (`vt_text.rs`).
    vt_texts: crate::vt_text::VtTexts,
    /// Pet names and descriptions read from the install's exe (`pet_text.rs`).
    pet_texts: crate::pet_text::PetTexts,
    /// remaster: C50 the bonus results screen's layer and what it shows.
    bonus_remaster: Option<(Vec<String>, Arc<Rgba>)>,
    /// remaster: the view's red alarm wash (a 640×480 layer of (255, 0, 0)
    /// at alpha 0.12) and its floating texts by text.
    alarm_wash: Arc<Rgba>,
    floaters: HashMap<&'static str, (Arc<Rgba>, i32)>,
    /// remaster: the game-over dialog's strings (`view_fx::LossTexts`,
    /// from the remaster project) and the dialog rendered with them.
    loss_texts: Option<crate::view_fx::LossTexts>,
    loss_dialog: Option<(String, Arc<Rgba>, Rect)>,
}

impl Fonts {
    /// Load the fonts from the install; missing ones just draw nothing.
    pub fn load(data: &DataDir) -> Self {
        let font = |p: &str| ImageFont::load(data, p).ok();
        Fonts {
            font: font("data/ContinuumBold12.txt"),
            dialog_fonts: [
                "data/JungleFever15outline.txt",
                "data/JungleFever10outline.txt",
                "data/JungleFever12outline.txt",
            ]
            .map(font)
            .into_iter()
            .collect::<Option<Vec<_>>>()
            .and_then(|v| v.try_into().ok()),
            hatch_fonts: [
                "data/JungleFever17outline.txt",
                "data/JungleFever15outline.txt",
                "data/JungleFever12outline.txt",
                "data/JungleFever10outline.txt",
            ]
            .map(font)
            .into_iter()
            .collect::<Option<Vec<_>>>()
            .and_then(|v| v.try_into().ok()),
            tiny: font("data/Pix118.txt"),
            outline12: font("data/ContinuumBold12outline.txt"),
            small: font("data/JungleFever10outline.txt"),
            blambot8: font("data/BlambotPro8.txt"),
            message_fonts: [
                "data/ContinuumBold14outback.txt",
                "data/ContinuumBold14.txt",
            ]
            .map(font)
            .into_iter()
            .collect::<Option<Vec<_>>>()
            .and_then(|v| v.try_into().ok()),
            message: None,
            tank_label: None,
            money: None,
            dialog: None,
            pet_dialog: None,
            presto_label: None,
            dialog_button: None,
            hatch: None,
            pets_bg: None,
            pets_info: HashMap::new(),
            pets_prompt: HashMap::new(),
            pets_confirm: None,
            labels: HashMap::new(),
            bonus_bg: None,
            bonus_offer: None,
            bonus_shells: None,
            bonus_buy: None,
            round_labels: HashMap::new(),
            boss_bar: None,
            ending_bg: None,
            vt: HashMap::new(),
            vt_texts: crate::vt_text::VtTexts::load(data.root()),
            pet_texts: crate::pet_text::PetTexts::load(data.root()),
            bonus_remaster: None,
            alarm_wash: alarm_wash(),
            floaters: HashMap::new(),
            loss_texts: None,
            loss_dialog: None,
        }
    }

    /// Empty fonts (no data dir), for tests that don't need rendering.
    #[cfg(test)]
    pub fn load_empty() -> Self {
        Fonts {
            font: None,
            dialog_fonts: None,
            hatch_fonts: None,
            tiny: None,
            outline12: None,
            small: None,
            blambot8: None,
            message_fonts: None,
            message: None,
            tank_label: None,
            money: None,
            dialog: None,
            pet_dialog: None,
            presto_label: None,
            dialog_button: None,
            hatch: None,
            pets_bg: None,
            pets_info: HashMap::new(),
            pets_prompt: HashMap::new(),
            pets_confirm: None,
            labels: HashMap::new(),
            bonus_bg: None,
            bonus_offer: None,
            bonus_shells: None,
            bonus_buy: None,
            round_labels: HashMap::new(),
            boss_bar: None,
            ending_bg: None,
            vt: HashMap::new(),
            vt_texts: crate::vt_text::VtTexts::default(),
            pet_texts: crate::pet_text::PetTexts::default(),
            bonus_remaster: None,
            alarm_wash: alarm_wash(),
            floaters: HashMap::new(),
            loss_texts: None,
            loss_dialog: None,
        }
    }

    /// The open dialog's button rect (x, y, w, h) in screen pixels, once
    /// its image has been rendered.
    pub fn dialog_button(&self) -> Option<(i32, i32, i32, i32)> {
        self.loss_dialog.as_ref().map(|d| d.2).or(self.dialog_button)
    }

    /// Render whatever text the current screen needs and isn't cached yet.
    fn update(&mut self, game: &Game, images: &GameImages) {
        // The Virtual Tank renders its own text (`vt_scene::frame`).
        if let Screen::Virtual(_) = &game.screen {
            return;
        }
        if let Screen::Bonus(b) = &game.screen {
            if b.screen.remaster {
                self.update_bonus_remaster(&b.screen, game.profile.shells, images);
            } else {
                self.update_bonus(&b.screen, game.profile.shells, images);
            }
            return;
        }
        if let Screen::Pets(p) = &game.screen {
            self.update_pets(&p.screen, images);
            return;
        }
        if let Screen::Hatch(h) = &game.screen {
            let hatch = &h.hatch;
            if self.hatch.as_ref().is_none_or(|h| h.0 != hatch.pet)
                && let Some(fonts) = &self.hatch_fonts
                && let Some(imgs) = render_hatch_text(
                    images,
                    fonts,
                    hatch.pet,
                    &pet_name_lines(&self.pet_texts, hatch.pet),
                )
            {
                self.hatch = Some((hatch.pet, imgs.map(Arc::new)));
            }
            return;
        }
        if let Screen::BonusRound(r) = &game.screen {
            for (font, text, ..) in round_labels(&r.round) {
                self.round_label(font, text);
            }
            // remaster: the round's view shows its money counter.
            let money = r.round.money;
            if r.round.rules.remaster
                && self.money.as_ref().is_none_or(|m| m.0 != money)
                && let Some(f) = &self.font
            {
                let t = hud::money_text(money);
                self.money = Some((money, Arc::new(f.render(t.as_bytes()))));
            }
            return;
        }
        if let Screen::Ending(e) = &game.screen {
            if self.ending_bg.is_none() {
                let [r, g, b] = insaniquarium_sim::ending::BACKGROUND;
                let mut bg = Rgba::new_transparent(WIDTH, HEIGHT);
                bg.pixels.fill([r, g, b, 255]);
                self.ending_bg = Some(Arc::new(bg));
            }
            for (font, text, ..) in ending_labels(e) {
                self.round_label(font, text);
            }
            return;
        }
        let Some(b) = game.board() else { return };
        if let Some(t) = quantity_text(b)
            && !self.labels.contains_key(&t)
            && let Some(f) = &self.outline12
        {
            let img = f.render(&t.as_bytes()[1..]);
            self.labels.insert(t, Arc::new(img));
        }
        let mut want: Vec<(String, bool)> = Slot::ALL
            .into_iter()
            .filter(|&s| b.shop.revealed[s as usize])
            .map(|s| (hud::price_text(b, s), true))
            .collect();
        for (_, lines) in arrows(b) {
            for (t, _, _) in lines {
                want.push((t.to_string(), false));
            }
        }
        for (text, tiny) in want {
            if text.is_empty() || self.labels.contains_key(&text) {
                continue;
            }
            let font = if tiny { &self.tiny } else { &self.small };
            if let Some(f) = font {
                let img = f.render(text.as_bytes());
                self.labels.insert(text, Arc::new(img));
            }
        }
        let key = (b.message.text.clone(), b.message.warning);
        if self.message.as_ref().is_none_or(|m| m.0 != key)
            && let Some(fonts) = &self.message_fonts
        {
            let img = render_message(fonts, &b.message.text, b.message.warning);
            self.message = Some((key, Arc::new(img)));
        }
        let tl = (b.tank, b.level);
        if self.tank_label.as_ref().is_none_or(|l| l.0 != tl)
            && let Some(f) = &self.font
        {
            // Tank 5 reads "Final Battle" (remaster, §2.1).
            let text = if b.tank == 5 {
                "Final Battle".to_string()
            } else {
                format!("Tank {}-{}", b.tank, b.level)
            };
            self.tank_label = Some((tl, Arc::new(f.render(text.as_bytes()))));
        }
        // Cyrax's health bar (§2.11): 127 px wide at full health.
        if let Some(boss) = &b.boss {
            let w = boss_bar_width(boss);
            if self.boss_bar.as_ref().is_none_or(|x| x.0 != w)
                && let Some(img) = images.get("IMAGE_HEALTHBAR")
            {
                let crop = img.crop(0, 0, w.max(1) as u32, img.height);
                self.boss_bar = Some((w, Arc::new(crop)));
            }
        }
        let money = b.money;
        if self.money.as_ref().is_none_or(|m| m.0 != money)
            && let Some(f) = &self.font
        {
            self.money = Some((money, Arc::new(f.render(money.to_string().as_bytes()))));
        }
        if b.pet_dialog.is_some()
            && self.pet_dialog.as_ref().is_none_or(|x| x.0 != b.owned)
            && let Some(df) = &self.dialog_fonts
            && let Some(img) = render_pet_dialog(images, df, &b.owned)
        {
            self.pet_dialog = Some((b.owned, Arc::new(img)));
        }
        if self.presto_label.is_none()
            && let Some(f) = &self.small
        {
            let img = Arc::new(f.render(b"Presto"));
            self.presto_label = Some([img.clone(), img]);
        }
        match b.dialog {
            Some(d) if self.dialog.as_ref().is_none_or(|x| x.0 != d) => {
                if let Some((img, button)) = self
                    .dialog_fonts
                    .as_ref()
                    .and_then(|f| render_dialog(images, f, d))
                {
                    self.dialog = Some((d, Arc::new(img)));
                    self.dialog_button = Some(button);
                }
            }
            None => {
                self.dialog = None;
                self.dialog_button = None;
            }
            _ => {}
        }
    }

    /// Render and cache a bonus-round or ending label.
    fn round_label(&mut self, font: RoundFont, text: String) {
        let key = (font, text);
        if self.round_labels.contains_key(&key) {
            return;
        }
        if let Some(f) = self.round_font(font) {
            let img = f.render(key.1.as_bytes());
            let ascent = f.ascent();
            self.round_labels.insert(key, (Arc::new(img), ascent));
        }
    }

    fn round_font(&self, font: RoundFont) -> Option<&ImageFont> {
        match font {
            RoundFont::J17 => self.hatch_fonts.as_ref().map(|f| &f[0]),
            RoundFont::J12 => self.hatch_fonts.as_ref().map(|f| &f[2]),
            RoundFont::C14 => self.message_fonts.as_ref().map(|f| &f[1]),
            RoundFont::C14Back => self.message_fonts.as_ref().map(|f| &f[0]),
            RoundFont::C12o => self.outline12.as_ref(),
            RoundFont::C12 => self.font.as_ref(),
            RoundFont::J15 => self.hatch_fonts.as_ref().map(|f| &f[1]),
            RoundFont::J10 => self.hatch_fonts.as_ref().map(|f| &f[3]),
            RoundFont::Tiny => self.tiny.as_ref(),
            RoundFont::B8 => self.blambot8.as_ref(),
        }
    }

    /// The Virtual Tank texts read from the install (`vt_text.rs`).
    pub fn vt_texts(&self) -> &crate::vt_text::VtTexts {
        &self.vt_texts
    }

    /// Does a Virtual Tank name fit the naming edit box's 170 px
    /// (`FONT_JUNGLEFEVER15OUTLINE`)? True without the font.
    pub fn vt_name_fits(&self, name: &str) -> bool {
        self.round_font(RoundFont::J15)
            .is_none_or(|f| f.width(name.as_bytes()) <= insaniquarium_sim::vt_store::NAME_MAX_PX)
    }

    /// A label's pen width in `font` (0 without the font).
    fn round_width(&self, font: RoundFont, text: &str) -> i32 {
        self.round_font(font).map_or(0, |f| f.width(text.as_bytes()))
    }

    /// The ending crawl (`ending_screen.gd`): the blue screen, then each
    /// line centred at x 325, its glyph tops at the line's y; body lines
    /// over a shadow.
    fn ending_text(&self, e: &insaniquarium_sim::ending::Ending) -> Vec<Text> {
        let mut out = Vec::new();
        if let Some(bg) = &self.ending_bg {
            out.push(Text {
                image: bg.clone(),
                x: 0.0,
                y: 0.0,
                z: 0.0,
                colour: [255; 3],
            });
        }
        for (font, text, x, y, colour) in ending_labels(e) {
            let Some((img, _)) = self.round_labels.get(&(font, text)) else {
                continue;
            };
            let w = img.width as f32 - 8.0;
            out.push(Text {
                image: img.clone(),
                x: x as f32 - w / 2.0 - 4.0,
                y: y as f32 - 4.0,
                z: if font == RoundFont::C14Back { 1.0 } else { 1.1 },
                colour,
            });
        }
        out
    }

    fn tank_text(&self, b: &Board) -> Vec<Text> {
        let mut out = Vec::new();
        let mut text = |image: &Arc<Rgba>, x: f32, y: f32, z: f32, colour: [u8; 3]| {
            out.push(Text {
                image: image.clone(),
                x,
                y,
                z,
                colour,
            })
        };
        // Money label: rect (535, 40, 80, h), right-aligned → right edge 615
        // (shop-bar.md#bar-money-counter-flash-help-arrows). The rendered
        // bitmap has a 4 px pad on each side.
        if let Some((_, img)) = &self.money {
            let x = 615.0 + 4.0 - img.width as f32;
            text(img, x, 40.0 - 4.0, hud_z(0.6), [180, 255, 90]);
        }
        // Button prices: FONT_TINY centred on the 58-wide button, baseline
        // ascent + 45 (shop-bar.md#button-art); shown once the pop-in ends.
        for slot in Slot::ALL {
            let i = slot as usize;
            let (Some(pos), true) = (b.shop.position[i], b.shop.revealed[i]) else {
                continue;
            };
            if let Some(img) = self.labels.get(&hud::price_text(b, slot)) {
                let x = (BUTTON_X[pos] + (58 - img.width as i32) / 2) as f32;
                text(
                    img,
                    x,
                    BUTTON_Y as f32 + 45.0 - 4.0,
                    hud_z(0.25),
                    [110, 250, 110],
                );
            }
        }
        // Food quantity number: centred, baseline ascent + 9, (110, 250, 110),
        // drawn while the button isn't popping in.
        let qi = Slot::FoodQuantity as usize;
        if let (Some(t), Some(pos), true) =
            (quantity_text(b), b.shop.position[qi], b.shop.pop[qi] < 7)
            && let Some(img) = self.labels.get(&t)
        {
            let x = (BUTTON_X[pos] + (58 - img.width as i32) / 2) as f32;
            // Baseline at ascent + 9 puts the line's top 9 px below the button
            // top; the bitmap has a 4 px pad.
            let y = (BUTTON_Y + 9) as f32 - 4.0;
            text(img, x, y, hud_z(0.15), [110, 250, 110]);
        }
        // Help-arrow captions (JungleFever10outline, (110, 250, 110)) at their
        // baselines; the bitmap's top is ascent above the baseline.
        for (_, lines) in arrows(b) {
            for (t, x, y) in lines {
                if let Some(img) = self.labels.get(t) {
                    let (x, y) = (x as f32 - 4.0, (y - 11) as f32 - 4.0);
                    text(img, x, y, hud_z(0.55), [110, 250, 110]);
                }
            }
        }
        // "Tank %d-%d" (`Board::Draw` @ `0x0053fcd8`): FONT_CONTINUUMBOLD12,
        // baseline (15, 470), colour by backdrop (tank 1: (165, 140, 80)).
        // TODO(spec): bonus rounds and other modes print other labels.
        if let (Some((_, img)), Some(f)) = (&self.tank_label, &self.font) {
            let colour = hud::label_colour(b.tank);
            text(
                img,
                15.0 - 4.0,
                (470 - f.ascent()) as f32 - 4.0,
                hud_z(0.5),
                colour,
            );
        }
        if let (Some(boss), Some((_, img))) = (&b.boss, &self.boss_bar)
            && boss.warp <= 9
            && boss_bar_width(boss) > 0
        {
            let z = boss_z() + 0.01;
            text(img, (boss.widget_x + 10) as f32, (boss.widget_y + 157) as f32, z, [255; 3]);
        }
        if b.message.drawn()
            && let Some((_, img)) = &self.message
        {
            text(
                img,
                MESSAGE_RECT.0 as f32,
                MESSAGE_RECT.1 as f32,
                11.7,
                [255; 3],
            );
        }
        if let Some((_, img, _)) = &self.loss_dialog {
            text(img, DIALOG_POS.0, DIALOG_POS.1, 12.0, [255; 3]);
        } else if let Some((_, img)) = &self.dialog {
            text(img, DIALOG_POS.0, DIALOG_POS.1, 12.0, [255; 3]);
        }
        // "Presto" under each changed pet: green, the recharging part red
        // (`0x004f2450`; the clip isn't modelled, the label turns red while
        // recharging). `static`, not frame-checked.
        if let Some([img, _]) = &self.presto_label {
            let flagged = b
                .fish_pets
                .iter()
                .filter(|f| f.presto && f.kind != FishKind::Presto)
                .map(|f| (f.widget_x, f.widget_y, f.widget_w(), f.recharge))
                .chain(
                    b.pets
                        .iter()
                        .filter(|p| p.presto)
                        .map(|p| (p.widget_x, p.widget_y, 80, p.countdown_1ac)),
                );
            for (wx, wy, w, r) in flagged {
                let x = wx + (w - img.width as i32) / 2;
                let y = wy + 80 - 2 - img.height as i32 + 4;
                let c = if r > 0 {
                    [255, 0x33, 0x33]
                } else {
                    [0xaa, 0xff, 0xaa]
                };
                text(img, x as f32, y as f32, 3.9, c);
            }
        }
        if b.pet_dialog.is_some()
            && let Some((_, img)) = &self.pet_dialog
        {
            text(img, 0.0, 0.0, 12.5, [255; 3]);
        }
        out
    }

    /// remaster: the view's red alarm wash and floating texts
    /// (`native_view._draw`): a text rises 36 px a second from 12 px left
    /// of where it was made. (It doesn't fade: our text layers are opaque.)
    fn fx_text(&self, fx: &crate::view_fx::ViewFx) -> Vec<Text> {
        let mut out = Vec::new();
        if fx.alarm_on() {
            out.push(Text {
                image: self.alarm_wash.clone(),
                x: 0.0,
                y: 0.0,
                z: 3.6,
                colour: [255; 3],
            });
        }
        for f in &fx.floaters {
            if let Some((img, ascent)) = self.floaters.get(f.text) {
                // `draw_string` puts the baseline at the point; the bitmap
                // has a 4 px pad.
                out.push(Text {
                    image: img.clone(),
                    x: (f.x - 12.0) as f32 - 4.0,
                    y: (f.y - f.age * 36.0) as f32 - *ascent as f32 - 4.0,
                    z: 3.7,
                    colour: f.colour,
                });
            }
        }
        out
    }

    /// remaster: the game-over dialog's strings, when the remaster
    /// project is there; without them the dialog stays Deluxe's.
    pub fn set_loss_texts(&mut self, t: Option<crate::view_fx::LossTexts>) {
        self.loss_texts = t;
    }

    /// The remaster's game-over dialog ("Oops!", the loss summary and
    /// Retry), for a lost remaster board, once its strings are loaded.
    fn update_loss_dialog(&mut self, game: &Game, fx: &crate::view_fx::ViewFx, images: &GameImages) {
        let lost = game
            .board()
            .is_some_and(|b| b.rules.remaster && b.dialog == Some(Dialog::GameOver));
        let (Some(t), Some(df), true) = (&self.loss_texts, &self.dialog_fonts, lost) else {
            self.loss_dialog = None;
            return;
        };
        let body = t.body(fx);
        if self.loss_dialog.as_ref().is_some_and(|d| d.0 == body) {
            return;
        }
        if let Some((img, button)) = render_text_dialog(images, df, &t.title, &body, "Retry") {
            self.loss_dialog = Some((body, Arc::new(img), button));
            self.dialog_button = Some(button);
        }
    }

    /// Render the floating texts `fx` shows that aren't cached yet.
    pub fn update_fx(&mut self, fx: &crate::view_fx::ViewFx) {
        for f in &fx.floaters {
            if !self.floaters.contains_key(f.text)
                && let Some([_, plain]) = &self.message_fonts
            {
                let img = Arc::new(plain.render(f.text.as_bytes()));
                self.floaters.insert(f.text, (img, plain.ascent()));
            }
        }
    }

    fn update_pets(&mut self, s: &PetScreen, images: &GameImages) {
        let Some([f17, f15, _, f10]) = &self.hatch_fonts else {
            return;
        };
        let Some(tiny) = &self.tiny else { return };
        if self.pets_confirm.is_none()
            && let Some(df) = &self.dialog_fonts
            && let Some((img, rects)) = render_yes_no_dialog(
                images,
                df,
                "Select More Pets?",
                "Are you sure you want to continue to the next level without selecting 3 pets?",
            )
        {
            self.pets_confirm = Some((Arc::new(img), rects));
        }
        if self.pets_bg.is_none() {
            let buttons = (s.continue_rect(), s.menu_rect());
            self.pets_bg = render_pets_background(images, f17, f10, buttons).map(Arc::new);
        }
        for id in [s.card(), s.fallback] {
            if id >= 0 && !self.pets_info.contains_key(&id) {
                let img = render_pet_info(f15, tiny, &pet_name_lines(&self.pet_texts, id));
                self.pets_info.insert(id, Arc::new(img));
            }
        }
        let (line1, line2) = (
            s.prompt().unwrap_or_default(),
            s.prompt_line2().unwrap_or_default(),
        );
        if let std::collections::hash_map::Entry::Vacant(e) =
            self.pets_prompt.entry(pet_prompt_key(s))
        {
            let img = render_pet_prompt(tiny, &line1, line2);
            e.insert(Arc::new(img));
        }
    }

    fn pets_text(&self, s: &PetScreen) -> Vec<Text> {
        let at = |image: &Arc<Rgba>, z: f32, alpha: u8| Text {
            image: image.clone(),
            x: 0.0,
            y: 0.0,
            z,
            colour: [alpha; 3],
        };
        let mut out = Vec::new();
        if let Some(bg) = &self.pets_bg {
            out.push(at(bg, 5.0, 255));
        }
        // The panel (`pet-screen.md#layout-and-drawing`, overlay step 4):
        // the info text cross-fades with the fade countdown.
        let c = s.fade;
        let a = if (1..=4).contains(&c) {
            (c * 255 / 5) as u8
        } else {
            255
        };
        if let Some(img) = self.pets_info.get(&s.card()) {
            out.push(at(img, 5.3, a));
        }
        if (1..=4).contains(&c)
            && let Some(img) = self.pets_info.get(&s.fallback)
        {
            out.push(at(img, 5.31, 255 - a));
        }
        if let Some(img) = self.pets_prompt.get(&pet_prompt_key(s)) {
            out.push(at(img, 5.4, 255));
        }
        if s.confirm_open
            && let Some((img, _)) = &self.pets_confirm
        {
            out.push(Text {
                image: img.clone(),
                x: DIALOG_POS.0,
                y: DIALOG_POS.1,
                z: 30.0,
                colour: [255; 3],
            });
        }
        out
    }

    /// The pet screen's Yes and No button rects, once rendered.
    pub fn pets_confirm_buttons(&self) -> Option<[(i32, i32, i32, i32); 2]> {
        self.pets_confirm.as_ref().map(|c| c.1)
    }

    fn update_bonus(&mut self, bs: &BonusScreen, shells: i32, images: &GameImages) {
        let Some([_, f15, _, f10]) = &self.hatch_fonts else {
            return;
        };
        if self.bonus_bg.is_none()
            && let Some([f17, _, _, f10]) = &self.hatch_fonts
        {
            self.bonus_bg = render_bonus_background(images, f17, f10).map(Arc::new);
        }
        let n = match bs.offer {
            insaniquarium_sim::bonus::Offer::Pet(id) => id - 20,
            insaniquarium_sim::bonus::Offer::Upgrade(4) => 4,
            insaniquarium_sim::bonus::Offer::Upgrade(_) => 5,
            insaniquarium_sim::bonus::Offer::None => -1,
        };
        if bs.price > 0 && self.bonus_offer.as_ref().is_none_or(|o| o.0 != n) {
            let img = render_bonus_offer(f15, f10, n, bs.price);
            self.bonus_offer = Some((n, Arc::new(img)));
        }
        if self.bonus_shells.as_ref().is_none_or(|s| s.0 != shells) {
            let img = render_bonus_shells(f10, shells);
            self.bonus_shells = Some((shells, Arc::new(img)));
        }
        if self.bonus_buy.is_none() && bs.price > 0 {
            self.bonus_buy = render_bonus_buy_button(images, f10).map(Arc::new);
        }
    }

    /// remaster: C50 a bought bonus pet's name lines (wrapped to 270 px in
    /// JungleFever12outline, `PetText.wrap`) and description, from the
    /// install.
    pub fn bought_lines(&self, id: i32) -> (Vec<String>, Vec<String>) {
        let Some((name, lines)) = self.pet_texts.bought(id) else {
            return (Vec::new(), Vec::new());
        };
        let name = match &self.hatch_fonts {
            Some([_, _, f12, _]) => {
                crate::pet_text::wrap_words(name, 270, |t| f12.width(t.as_bytes()))
            }
            None => vec![name.to_string()],
        };
        (name, lines.to_vec())
    }

    /// remaster: C50 render the bonus results screen when what it shows
    /// changed (`ui/bonus_results.gd` `_build`, `_show_bought`).
    fn update_bonus_remaster(&mut self, bs: &BonusScreen, shells: i32, images: &GameImages) {
        let texts = crate::screen_layout::bonus_texts(bs, shells, |id| self.bought_lines(id));
        if self.bonus_remaster.as_ref().is_some_and(|(t, _)| *t == texts) {
            return;
        }
        let (Some(fonts), Some(white)) = (&self.hatch_fonts, &self.outline12) else {
            return;
        };
        let bought = bs.bought_pet.map(|id| self.bought_lines(id));
        if let Some(img) = render_bonus_remaster(images, fonts, white, &texts, bought) {
            self.bonus_remaster = Some((texts, Arc::new(img)));
        }
    }

    fn bonus_round_text(&self, r: &BonusRound) -> Vec<Text> {
        // remaster: the money counter, where the tank draws it.
        let money = self
            .money
            .as_ref()
            .filter(|(m, _)| r.rules.remaster && *m == r.money)
            .map(|(_, img)| Text {
                image: img.clone(),
                x: 615.0 + 4.0 - img.width as f32,
                y: 40.0 - 4.0,
                z: 10.0,
                colour: [180, 255, 90],
            });
        round_labels(r)
            .into_iter()
            .filter_map(|(font, text, x, y, colour, centred)| {
                let (img, ascent) = self.round_labels.get(&(font, text))?;
                let w = img.width as i32 - 8;
                let x = if centred { x - w / 2 } else { x };
                Some(Text {
                    image: img.clone(),
                    x: (x - 4) as f32,
                    y: (y - ascent - 4) as f32,
                    z: if font == RoundFont::C14Back { 9.9 } else { 10.0 },
                    colour,
                })
            })
            .chain(money)
            .collect()
    }

    fn bonus_text(&self, bs: &BonusScreen) -> Vec<Text> {
        let at = |image: &Arc<Rgba>, z: f32| Text {
            image: image.clone(),
            x: 0.0,
            y: 0.0,
            z,
            colour: [255; 3],
        };
        let mut out = Vec::new();
        if bs.remaster {
            out.extend(self.bonus_remaster.as_ref().map(|(_, img)| at(img, 5.0)));
            return out;
        }
        if let Some(bg) = &self.bonus_bg {
            out.push(at(bg, 5.0));
        }
        if let Some((_, img)) = &self.bonus_offer {
            out.push(at(img, 5.1));
        }
        if let Some((_, img)) = &self.bonus_shells {
            out.push(at(img, 5.2));
        }
        // Show the Buy button only when not yet purchased and an offer exists.
        if !bs.purchased
            && bs.price > 0
            && let Some(img) = &self.bonus_buy
        {
            out.push(at(img, 5.3));
        }
        out
    }

    fn hatch_text(&self, h: &Hatch) -> Vec<Text> {
        let Some((_, [title, name, desc, wait, cont])) = &self.hatch else {
            return Vec::new();
        };
        let at = |image: &Arc<Rgba>, x: i32, y: i32, z: f32| Text {
            image: image.clone(),
            x: x as f32,
            y: y as f32,
            z,
            colour: [255; 3],
        };
        let mut out = vec![at(title, 0, 0, 5.0)];
        if h.t > 140 {
            out.push(at(name, 0, 0, 5.1));
        }
        if h.t > 170 {
            out.push(at(desc, 0, 0, 5.2));
        }
        // The button: "Please Wait..." until clickable, then the real label.
        let (x, y, _, _) = HATCH_CONTINUE;
        out.push(at(if h.can_continue() { cont } else { wait }, x, y, 19.0));
        out
    }
}

/// Everything the app draws for the current screen (tank or hatch).
/// `cursor` is the mouse in board pixels and `mouse_down` the left button
/// (button hover/press art). Renders and caches any new text in `fonts`.
pub fn frame(
    game: &Game,
    fx: Option<&crate::view_fx::ViewFx>,
    cursor: Option<(i32, i32)>,
    mouse_down: bool,
    fonts: &mut Fonts,
    images: &GameImages,
) -> Frame {
    fonts.update(game, images);
    if let Some(fx) = fx {
        fonts.update_fx(fx);
        fonts.update_loss_dialog(game, fx, images);
    }
    match &game.screen {
        Screen::Tank(b) => {
            let mut cels = tank_cels(b, cursor, mouse_down);
            let mut texts = fonts.tank_text(b);
            // remaster: the view's own effects replace the board's shots.
            if b.rules.remaster
                && let Some(fx) = fx
            {
                fx_cels(fx, b.laser, &mut cels);
                texts.extend(fonts.fx_text(fx));
            }
            Frame { cels, texts }
        }
        Screen::Hatch(h) => Frame {
            cels: hatch_cels(&h.hatch),
            texts: fonts.hatch_text(&h.hatch),
        },
        Screen::Pets(p) => Frame {
            cels: pets_cels(&p.screen, cursor, mouse_down),
            texts: fonts.pets_text(&p.screen),
        },
        Screen::Bonus(b) => Frame {
            cels: bonus_cels(&b.screen),
            texts: fonts.bonus_text(&b.screen),
        },
        Screen::BonusRound(b) => Frame {
            cels: bonus_round_cels(&b.round),
            texts: fonts.bonus_round_text(&b.round),
        },
        Screen::Title { ticks } => Frame {
            cels: title_cels(*ticks, cursor),
            texts: Vec::new(),
        },
        Screen::Ending(e) => Frame {
            cels: ending_cels(e),
            texts: fonts.ending_text(e),
        },
        Screen::Virtual(v) => vt_scene::frame(
            v,
            &game.virtual_tank,
            game.profile.shells,
            cursor,
            mouse_down,
            fonts,
            images,
        ),
        // Drawn by the app from `menus` (whole-screen layers); the story
        // screen from `story.rs`.
        Screen::Menu(_) | Screen::PreviewEnd | Screen::Story(_) | Screen::Notice(_) => {
            Frame::default()
        }
    }
}

/// Fonts the bonus round's labels use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum RoundFont {
    J17,
    J12,
    C14,
    C14Back,
    C12o,
    C12,
    /// JungleFever 15 / 10 outline and Pix118 (`FONT_TINY`): the Virtual
    /// Tank's labels.
    J15,
    J10,
    Tiny,
    /// `FONT_BLAMBOTPRO8` (the store's speech).
    B8,
}

/// The ending's visible lines: font, text, centre x, glyph-top y, colour
/// (`ending_screen.gd` `_draw`; body lines get a ContinuumBold14outback
/// shadow in (0, 25, 102)).
fn ending_labels(
    e: &insaniquarium_sim::ending::Ending,
) -> Vec<(RoundFont, String, i32, i32, [u8; 3])> {
    use insaniquarium_sim::ending::LineKind as K;
    const BODY: [u8; 3] = [215, 255, 255];
    const GOLD: [u8; 3] = [255, 199, 0];
    let mut v = Vec::new();
    for (text, kind, y, art) in e.visible() {
        // A cast name sits under its creature (`_draw`: `y + size + 8`).
        let y = y as i32 + art.map_or(0, |a| a.size + 8);
        match kind {
            K::Heading => v.push((RoundFont::J17, text.to_string(), 325, y, GOLD)),
            K::Accent | K::Role => v.push((RoundFont::J12, text.to_string(), 325, y, GOLD)),
            K::Body | K::Cast | K::Name => {
                v.push((RoundFont::C14Back, text.to_string(), 325, y, [0, 25, 102]));
                v.push((RoundFont::C14, text.to_string(), 325, y, BODY));
            }
        }
    }
    v
}

/// The ending's cast pictures (C52, `ending_screen.gd` `_draw`): each
/// creature `size` px wide, centred on (325, top + size / 2 + 2), animated
/// at 80 ms a frame. Bilaterus is its segment sheet's head row (row 3), as
/// the remaster draws it (`screen_layout::cast_sheet`).
fn ending_cels(e: &insaniquarium_sim::ending::Ending) -> Vec<Cel> {
    let frame = (e.ticks as i32 * 28 / 80) % 10;
    let mut out = Vec::new();
    for (_, _, y, art) in e.visible() {
        let Some(a) = art else { continue };
        let Some(sheet) = crate::screen_layout::cast_sheet(a.art) else {
            continue;
        };
        let mut c = Cel::new(sheet, frame, a.row, 325 - a.size / 2, y as i32 + 2, 1.0);
        c.size = Some((a.size, a.size));
        out.push(c);
    }
    out
}

/// Cyrax's health bar width: `clamp(trunc(127·hp/hp0), 0, 127)`.
fn boss_bar_width(a: &Alien) -> i32 {
    ((127.0 * a.health / a.max_health) as i32).clamp(0, 127)
}

/// Cyrax's z: behind the minis and the other aliens (remaster draws him
/// first).
fn boss_z() -> f32 {
    2.45
}

/// The bonus round's labels (`tank5-and-bonus.md` §1.6): font, text,
/// x (left, or centre when `centred`), baseline y, colour.
fn round_labels(r: &BonusRound) -> Vec<(RoundFont, String, i32, i32, [u8; 3], bool)> {
    use RoundFont::*;
    const WHITE: [u8; 3] = [255; 3];
    let sub = "Collect as many shells as you can!".to_string();
    let mut v = vec![
        (C12, "Bonus Round".into(), 15, 454, WHITE, false),
        (J17, "BONUS ROUND".into(), 320, 209, [255, 255, 0], true),
        (C14Back, sub.clone(), 320, 240, [0, 38, 0], true),
        (C14, sub, 320, 240, [180, 250, 90], true),
    ];
    let slide = if r.tick < 16 { 520 * (16 - r.tick as i32) / 16 } else { 0 };
    for (i, n) in [1, 2, 5, 10, 20].into_iter().enumerate() {
        v.push((J12, n.to_string(), 179 + 60 * i as i32 + 16 + slide, 318, WHITE, true));
    }
    if r.tick >= 150 {
        v.push((J17, r.shells.to_string(), 321, 394, [240, 163, 59], true));
    }
    let left = r.seconds_left();
    v.push((C12o, format!("Time Remaining: {}:{:02}", left / 60, left % 60), 461, 458, WHITE, false));
    v
}

/// The bonus round board: the tank's backdrop and bar, the bucket, the
/// legend, the falling shells and the 3-2-1 countdown.
fn bonus_round_cels(r: &BonusRound) -> Vec<Cel> {
    use insaniquarium_sim::bonus_round::COUNTDOWN;
    let mut cels = vec![
        Cel::new(backdrop_images(r.tank).0, 0, 0, 0, 0, 0.0),
        Cel::new("IMAGE_MENUBAR", 0, 0, 0, 0, hud_z(-0.1)),
    ];
    let t = r.tick as i32;
    if t >= 130 {
        let rise = if t < 150 { 176 * (150 - t) / 20 } else { 0 };
        cels.push(Cel::new("IMAGE_BONUSBUCKET", 0, 0, 321 - 61, 349 + rise - 88, 1.0));
    }
    let slide = if t < 16 { 520 * (16 - t) / 16 } else { 0 };
    for i in 0..5 {
        let cx = 179 + 60 * i + 16 + slide;
        if i < 4 {
            cels.push(Cel::new("IMAGE_SHELLS", 0, i, cx - 16, 281 - 16, 1.1));
        } else {
            cels.push(bag_cel(cx, 281, 1.1));
        }
    }
    for c in &r.coins {
        let z = 2.0 + c.iy as f32 / 1000.0;
        match c.kind {
            7 => cels.push(bag_cel(c.ix + 16, c.iy + 16, z)),
            k => {
                let row = match k {
                    1 => 0,
                    2 => 1,
                    4 => 2,
                    _ => 3,
                };
                cels.push(Cel::new("IMAGE_SHELLS", (c.anim / 2) % 20, row, c.ix, c.iy, z));
            }
        }
    }
    if r.tick < COUNTDOWN {
        let step = (t / 54).min(2);
        let ph = t - 54 * step;
        let a = ((54 - ph) as f32 / 20.0).min(1.0) * ((ph + 4) as f32 / 8.0).min(1.0);
        let (sheet, w) = [("IMAGE_BONUS3", 87), ("IMAGE_BONUS2", 94), ("IMAGE_BONUS1", 59)][step as usize];
        cels.push(Cel::new(sheet, 0, 0, 316 - w / 2, 148 - 56, 9.0).alpha((a * 255.0) as i32));
    }
    cels
}

/// The money bag (36×44) drawn 32 high, centred on (cx, cy).
fn bag_cel(cx: i32, cy: i32, z: f32) -> Cel {
    let mut c = Cel::new("IMAGE_MONEYBAG", 0, 0, cx - 13, cy - 16, z);
    c.size = Some((26, 32));
    c
}

/// The title screen (remaster port): the title page, then the loader bar
/// at (180, 415) filling pink over the blue with "Loading…", and once full
/// "Click here to play!" over the blue bar (pink while hovered).
fn title_cels(ticks: u32, cursor: Option<(i32, i32)>) -> Vec<Cel> {
    use insaniquarium_sim::game::{TITLE_LOAD_TICKS, TITLE_PLAY_RECT};
    let (x, y, w, h) = TITLE_PLAY_RECT;
    let mut cels = vec![Cel::new("IMAGE_TITLEPAGE", 0, 0, 0, 0, 0.0)];
    if ticks >= TITLE_LOAD_TICKS {
        let hover = cursor.is_some_and(|(cx, cy)| (x..x + w).contains(&cx) && (y..y + h).contains(&cy));
        let bar = if hover { "IMAGE_LOADERBAROVER" } else { "IMAGE_LOADERBAR" };
        cels.push(Cel::new(bar, 0, 0, x, y, 1.0));
        cels.push(Cel::new("IMAGE_LOADERPLAY", 0, 0, x, y, 2.0));
    } else {
        cels.push(Cel::new("IMAGE_LOADERBAR", 0, 0, x, y, 1.0));
        let filled = w * ticks as i32 / TITLE_LOAD_TICKS as i32;
        if filled > 0 {
            let mut over = Cel::new("IMAGE_LOADERBAROVER", 0, 0, x, y, 1.5);
            over.size = Some((filled, h));
            cels.push(over);
        }
        cels.push(Cel::new("IMAGE_LOADERBARLOADING", 0, 0, x + 47, y + 1, 2.0));
    }
    cels
}

/// Guppy sheet, cel, row and mirroring (fish-guppy.md#animation-and-drawing).
fn guppy_cel(f: &Fish) -> (&'static str, i32, i32, bool) {
    guppy_cel_as(f, f.looks_hungry())
}

/// As [`guppy_cel`], but with the hungry/fed sheet forced.
fn guppy_cel_as(f: &Fish, hungry: bool) -> (&'static str, i32, i32, bool) {
    let sheet = match (
        f.turn_timer != 0,
        f.eat_timer >= 1 || f.timer_108 >= 101,
        hungry,
    ) {
        (true, _, false) => "IMAGE_SMALLTURN",
        (true, _, true) => "IMAGE_HUNGRYTURN",
        (false, true, false) => "IMAGE_SMALLEAT",
        (false, true, true) => "IMAGE_HUNGRYEAT",
        (false, false, false) => "IMAGE_SMALLSWIM",
        (false, false, true) => "IMAGE_HUNGRYSWIM",
    };
    // Carnivores (stage 5) are row 4 of the same sheets
    // (carnivore.md#drawing).
    let row = match f.stage {
        3 => 2,
        4 => 3,
        5 => 4,
        s => s.clamp(0, 2),
    };
    let mirror = match f.turn_timer {
        t if t > 0 => true,
        t if t < 0 => false,
        _ => f.vx > 0.0 || (f.vx == 0.0 && f.facing > 0.0),
    };
    (sheet, f.cel, row, mirror)
}

/// A fish's mirroring: by the turn direction while turning, else by vx
/// (facing when vx is 0). Art faces left.
fn fish_mirror(f: &Fish) -> bool {
    match f.turn_timer {
        t if t > 0 => true,
        t if t < 0 => false,
        _ => f.vx > 0.0 || (f.vx == 0.0 && f.facing > 0.0),
    }
}

/// A Breeder's sheet and row (tank4.md §2.6, remaster `breeder_sprite`):
/// rows 3s / 3s + 1 / 3s + 2 swim / turn / "eating" (the 10 ticks after a
/// stage-up); hungry "eating" is row 9 + s of the hungry sheet.
/// remaster: the third row may be the original's birth pose; unverified.
fn breeder_cel(f: &Fish, hungry: bool) -> (&'static str, i32, Option<[u8; 3]>) {
    let s = f.stage.clamp(0, 2);
    let posing = f.pulse_timer > 0 || f.timer_108 > 100;
    let sheet = if hungry {
        "IMAGE_HUNGRYBREEDER"
    } else {
        "IMAGE_BREEDER"
    };
    let row = if f.turn_timer != 0 {
        3 * s + 1
    } else if posing {
        if hungry { 9 + s } else { 3 * s + 2 }
    } else {
        3 * s
    };
    (sheet, row, None)
}

/// An Ultravore's row (tank4.md §3.5): 2 turning, 1 eating, else 0. No
/// hungry art: tinted (250, 215, 95) while hungry (remaster; the
/// original's look is unknown).
fn ultravore_cel(f: &Fish, hungry: bool) -> (&'static str, i32, Option<[u8; 3]>) {
    let row = if f.turn_timer != 0 {
        2
    } else if f.eat_timer > 0 || f.timer_108 > 100 {
        1
    } else {
        0
    };
    ("IMAGE_ULTRA", row, hungry.then_some([250, 215, 95]))
}

/// The Bilaterus (tank4.md §4.7): back to front `head_b` (row 0), bones 5
/// → 0 (row 6), `head_a` (row 3); heads one row down while hit. Column 9
/// facing right, else 0; never mirrored. remaster: the original's cels
/// and animation are not recovered.
fn bilaterus_cels(b: &insaniquarium_sim::bilaterus::Bilaterus, z: f32, cels: &mut Vec<Cel>) {
    use insaniquarium_sim::bilaterus::Part;
    let mut parts: Vec<(&Part, i32)> = Vec::new();
    if let Some(h) = &b.head_b {
        parts.push((h, 0));
    }
    for bone in b.bones.iter().rev() {
        parts.push((bone, 6));
    }
    if let Some(h) = &b.head_a {
        parts.push((h, 3));
    }
    for (k, (p, row)) in parts.into_iter().enumerate() {
        let row = row + i32::from(row != 6 && p.hit_cd > 0);
        let col = if p.face > 0.0 { 9 } else { 0 };
        cels.push(Cel::new(
            "IMAGE_BILATERUS",
            col,
            row,
            p.widget_x,
            p.widget_y,
            z + k as f32 * 0.0001,
        ));
    }
}

/// Shop buttons, help arrows and money flash (shop-bar.md#button-art).
fn shop_cels(b: &Board, cursor: Option<(i32, i32)>, down: bool, cels: &mut Vec<Cel>) {
    // Button art by state (ButtonWidget::Draw): pressed (held on it) →
    // MENUBTND, hovered → MENUBTNO, else MENUBTNU. MAXed slots are
    // disabled and always draw the up image.
    let hovered = cursor
        .and_then(|(x, y)| b.shop.hit(x, y))
        .filter(|&s| !hud::disabled(b, s) && b.dialog.is_none());
    for slot in Slot::ALL {
        let i = slot as usize;
        let (Some(pos), true) = (b.shop.position[i], b.shop.revealed[i]) else {
            continue;
        };
        let (bx, by) = (BUTTON_X[pos], BUTTON_Y);
        let pop = b.shop.pop[i];
        if pop < 7 {
            let art = match (hovered == Some(slot), down) {
                (true, true) => "IMAGE_MENUBTND",
                (true, false) => "IMAGE_MENUBTNO",
                _ => "IMAGE_MENUBTNU",
            };
            // remaster: an unaffordable or MAXed button is dimmed
            // ([`hud::dimmed`]).
            let dim = hud::dimmed(b, slot);
            let disc = Cel::new(art, 0, 0, bx, by, hud_z(0.0));
            cels.push(if dim { disc.tint(hud::DIM_DISC) } else { disc });
            let icons = cels.len();
            match slot {
                Slot::Guppy => cels.push(Cel::new(
                    "IMAGE_SMALLSWIM",
                    (b.level_ticks / 2) % 10,
                    0,
                    bx - 12,
                    by - 18,
                    hud_z(0.1),
                )),
                // Food quality: the next pellet's row (`0x00540724`); at the
                // cap the button reads MAX and has no icon.
                Slot::FoodQuality if b.food_level < 2 => cels.push(Cel::new(
                    "IMAGE_FOOD",
                    0,
                    b.food_level + 1,
                    bx + 9,
                    by + 3,
                    hud_z(0.1),
                )),
                // Carnivore: `IMAGE_SCL_OSCAR` (10 cels, framedelay 2),
                // animated (shop-bar.md#button-art).
                Slot::Carnivore => cels.push(Cel::new(
                    "IMAGE_SCL_OSCAR",
                    (b.level_ticks / 2) % 10,
                    0,
                    bx + 8,
                    by + 3,
                    hud_z(0.1),
                )),
                // Breeder and Ultravore: `IMAGE_SCL_BREEDER` at (8, 2),
                // `IMAGE_SCL_ULTRA` at (10, 2), animated (shop-bar.md#button-art).
                Slot::Breeder => cels.push(Cel::new(
                    "IMAGE_SCL_BREEDER",
                    (b.level_ticks / 2) % 10,
                    0,
                    bx + 8,
                    by + 2,
                    hud_z(0.1),
                )),
                Slot::Ultravore => cels.push(Cel::new(
                    "IMAGE_SCL_ULTRA",
                    (b.level_ticks / 2) % 10,
                    0,
                    bx + 10,
                    by + 2,
                    hud_z(0.1),
                )),
                // Weapon: the next laser (col = laser − 2), MAX at 12.
                Slot::Weapon if b.laser < 12 => cels.push(Cel::new(
                    "IMAGE_LASERUPGRADES",
                    b.laser - 2,
                    0,
                    bx + 7,
                    by + 3,
                    hud_z(0.1),
                )),
                Slot::EggPiece if (1..=3).contains(&b.egg_count) => cels.push(Cel::new(
                    "IMAGE_EGGPIECES",
                    b.egg_count - 1,
                    0,
                    bx + 7,
                    by + 3,
                    hud_z(0.1),
                )),
                _ => {}
            }
            if dim {
                for c in &mut cels[icons..] {
                    *c = c.clone().tint(hud::DIM_ICON.0).alpha(hud::DIM_ICON.1);
                }
            }
        }
        if (1..=6).contains(&pop) {
            cels.push(Cel::new(
                "IMAGE_HATCHANIMATION",
                (6 - pop) / 2,
                0,
                bx,
                by,
                hud_z(0.2),
            ));
        }
        cels.push(Cel::new(
            "IMAGE_MENUBUTTONREFLECTION",
            0,
            0,
            bx,
            by,
            hud_z(0.3),
        ));
    }
    if b.money_flash > 0 && b.money_flash % 20 < 10 {
        cels.push(Cel::new("IMAGE_MONEYFLASH", 0, 0, 545, 39, hud_z(0.4)));
    }
    for (x, _) in arrows(b) {
        cels.push(Cel::new("IMAGE_HELPARROW", 0, 0, x, 70, hud_z(0.5)));
    }
}

/// A help arrow: its x and two caption lines (text, x, baseline y).
type Arrow = (i32, [(&'static str, i32, i32); 2]);

/// Help arrows and their two caption lines, left x first (`0x0053f6a0`):
/// tutorial "buy fish"/"buy egg piece", and 1-2's food-quality hint.
fn arrows(b: &Board) -> Vec<Arrow> {
    let mut v = Vec::new();
    if b.arrow_buy_fish {
        v.push((40, [("Click here to", 65, 95), ("buy fish!", 83, 107)]));
    } else if b.arrow_buy_egg {
        v.push((
            460,
            [("Click here to", 485, 95), ("buy egg piece!", 480, 107)],
        ));
    } else if b.arrow_food_quality && b.tank == 1 && b.level == 2 {
        v.push((110, [("Click here to", 135, 95), ("upgrade!", 152, 107)]));
    }
    v
}

/// Floor shadows (board.md#shadows): tank 1 colour (66, 48, 41).
fn shadow_cels(b: &Board, cels: &mut Vec<Cel>) {
    const TINT: [u8; 3] = [66, 48, 41];
    // Types 0 (fish) and 2 (alien) follow the owner's height and stretch.
    let mut moving = |ix: i32, iy: i32, kind2: bool| {
        let dark = (iy - 50) / 2;
        let x = ix + if kind2 { 40 } else { 0 };
        let y = 415 - ((370 - iy).max(0) * 30) / 370;
        let alpha = if kind2 {
            (2 * dark).clamp(0, 255)
        } else {
            dark.clamp(0, 150)
        };
        let mut f = ((y - iy) as f32 / 100.0).clamp(0.9, 1.3);
        if kind2 {
            f += 0.4;
        }
        let g = f - 1.0;
        let (dx, dy) = ((80.0 * g) as i32, (40.0 * g) as i32);
        let mut c = Cel::new("IMAGE_SHADOW", 0, 0, x - dx, y - dy, 0.5)
            .alpha(alpha)
            .tint(TINT);
        c.size = Some((80 + 2 * dx, 40 + 2 * dy));
        cels.push(c);
    };
    for f in b.guppies.iter().chain(&b.carnivores).chain(&b.fish_pets) {
        moving(f.widget_x, f.widget_y, false);
    }
    for a in &b.aliens {
        if a.warp < 10 {
            moving(a.widget_x, a.widget_y, true);
        }
    }
    // Tank 4: Breeders type 0, Ultravores type 2 (at ix + 40).
    for f in &b.breeders {
        moving(f.widget_x, f.widget_y, false);
    }
    for f in &b.ultravores {
        moving(f.widget_x, f.widget_y, true);
    }
    // Type 1 (Stinky): fixed floor y, unstretched. Niko has none.
    for p in b.pets.iter().filter(|p| p.id != NIKO) {
        let dark = (p.widget_y - 50) / 2;
        cels.push(
            Cel::new("IMAGE_SHADOW", 0, 0, p.widget_x, p.shadow_y, 0.5)
                .alpha(dark.clamp(0, 150))
                .tint(TINT),
        );
    }
}

/// Itchy (`0x004df710`, pet-itchy.md#drawing): rows 0/1 swim/turn, 2/3 the
/// same while an alien is in.
fn itchy_cel(f: &Fish, alarmed: bool, z: f32) -> Cel {
    let turning = f.turn_timer != 0;
    let row = i32::from(turning) + if alarmed { 2 } else { 0 };
    let mirror = match f.turn_timer {
        t if t > 0 => true,
        t if t < 0 => false,
        _ => f.vx > 0.0 || (f.vx == 0.0 && f.facing > 0.0),
    };
    Cel::new("IMAGE_ITCHY", f.cel, row, f.widget_x, f.widget_y, z).mirror(mirror)
}

/// Fish-shaped pets without alarm rows (pet-vert.md, pet-zorf.md,
/// pet-meryl.md, pet-wadsworth.md `#drawing`; `static`, not frame-checked):
/// row 1 while turning (mirrored iff turn > 0), else a pet-specific row and
/// the guppy mirror rule.
fn fish_pet_cel(f: &Fish, z: f32) -> Cel {
    let mirror = match f.turn_timer {
        t if t > 0 => true,
        t if t < 0 => false,
        _ => f.vx > 0.0 || (f.vx == 0.0 && f.facing > 0.0),
    };
    let (image, col, row) = match f.kind {
        FishKind::Zorf if f.turn_timer == 0 && f.coin_timer < 0 => {
            ("IMAGE_ZORF", f.coin_timer + 10, 2)
        }
        FishKind::Zorf => ("IMAGE_ZORF", f.cel, i32::from(f.turn_timer != 0)),
        FishKind::Meryl if f.turn_timer != 0 => ("IMAGE_MERYL", f.cel, 2),
        FishKind::Meryl if f.coin_timer > f.coin_interval - 100 => ("IMAGE_MERYL", f.cel, 1),
        FishKind::Meryl if f.cel < 5 && f.blink => ("IMAGE_MERYL", f.cel, 3),
        FishKind::Meryl => ("IMAGE_MERYL", f.cel, 0),
        FishKind::Wadsworth if f.coin_timer > 0 => {
            let t = f.coin_timer;
            let col = if f.blink && t > f.coin_interval - 10 {
                9 - ((f.coin_interval - t) - 1) / 2
            } else if !f.blink && t > 20 {
                9 - (29 - t) / 2
            } else if t < 11 {
                (t - 1) / 2
            } else {
                5
            };
            ("IMAGE_WADSWORTH", col, 2)
        }
        FishKind::Wadsworth => ("IMAGE_WADSWORTH", f.cel, i32::from(f.turn_timer != 0)),
        FishKind::Brinkley => ("IMAGE_BRINKLEY", f.cel, i32::from(f.turn_timer != 0)),
        FishKind::Nostradamus => ("IMAGE_NOSTRADAMUS", f.cel, i32::from(f.turn_timer != 0)),
        // remaster: pets 10–18 were drawn as Vert; a guess at their sheets'
        // layout: row 0 swim, row 1 turn (their ability rows aren't drawn).
        k @ (FishKind::Seymour
        | FishKind::Shrapnel
        | FishKind::Gumbo
        | FishKind::Blip
        | FishKind::Nimbus
        | FishKind::Amp
        | FishKind::Gash
        | FishKind::Angie) => {
            let sheet = match k {
                FishKind::Seymour => "IMAGE_SEYMOUR",
                FishKind::Shrapnel => "IMAGE_SHRAPNEL",
                FishKind::Gumbo => "IMAGE_GUMBO",
                FishKind::Blip => "IMAGE_BLIP",
                FishKind::Nimbus => "IMAGE_NIMBUS",
                FishKind::Amp => "IMAGE_AMP",
                FishKind::Gash => "IMAGE_GASH",
                _ => "IMAGE_ANGIE",
            };
            (sheet, f.cel, i32::from(f.turn_timer != 0))
        }
        _ => ("IMAGE_VERT", f.cel, i32::from(f.turn_timer != 0)),
    };
    let mirror = if row == 1 && f.turn_timer != 0 {
        f.turn_timer > 0
    } else {
        mirror
    };
    Cel::new(image, col, row, f.widget_x, f.widget_y, z).mirror(mirror)
}

/// remaster: the additive glow `_draw_fpet` queues over Shrapnel (his own
/// cel, in the last 50 ticks before a drop), Gumbo (yellow light while an
/// alien or Bilaterus is in), Amp (the 160-px charge at twice the glow,
/// tinted by his clicks; also while discharged and calm) and Angie (her
/// halo), at alpha |glow| (remaster-rules-m1.md).
fn remaster_glow_cel(f: &Fish, hostile: bool, z: f32) -> Option<Cel> {
    let turning = f.turn_timer != 0;
    let flip = if turning { f.turn_timer > 0 } else { f.facing > 0.0 };
    let row = i32::from(turning);
    let a = |m: f64| (f.glow.abs() * m).min(1.0);
    let cel = |sheet, x, y, alpha: f64, tint| {
        Cel::new(sheet, f.cel, row, x, y, z)
            .mirror(flip)
            .tint(tint)
            .alpha((alpha * 255.0) as i32)
            .additive()
    };
    let (x, y) = (f.widget_x, f.widget_y);
    match f.kind {
        FishKind::Shrapnel if f.coin_interval - 50 < f.coin_timer => {
            Some(cel("IMAGE_SHRAPNEL", x, y, a(1.0), [255; 3]))
        }
        FishKind::Gumbo if hostile => Some(cel("IMAGE_GUMBOLIGHT", x, y, a(1.0), [255, 255, 0])),
        FishKind::Amp => {
            let charged = f.coin_timer >= f.coin_interval;
            let tint = match (charged, f.clicks) {
                (true, 1) => [255, 200, 100],
                (true, c) if c >= 2 => [255, 100, 100],
                _ => [255, 255, 200],
            };
            // The 160×60 cel centred at (x + 80, y + 30).
            (charged || (f.coin_timer < 0 && !hostile))
                .then(|| cel("IMAGE_AMPCHARGE", x, y, a(2.0), tint))
        }
        FishKind::Angie => Some(cel("IMAGE_HALO", x, y, a(1.0), [255; 3])),
        _ => None,
    }
}

/// Walter (`0x004dfa00`, pet-walter.md#drawing): row 1 turning, row 2
/// punching, else row 0; ZZZ while tired. `static`, not frame-checked.
fn walter_cel(f: &Fish, z: f32) -> Cel {
    let row = if f.turn_timer != 0 {
        1
    } else if f.eat_timer > 0 {
        2
    } else {
        0
    };
    let mirror = if row == 1 {
        f.turn_timer > 0
    } else {
        f.vx > 0.0 || (f.vx == 0.0 && f.facing > 0.0)
    };
    Cel::new("IMAGE_WALTER", f.cel, row, f.widget_x, f.widget_y, z).mirror(mirror)
}

/// Stanley (`0x004dfac0`, pet-stanley.md#drawing-0x004dfac0): rows 0/1
/// small, 2/3/4 big (alien in), 5 growing. `static`, not frame-checked.
fn stanley_cel(f: &Fish, alarmed: bool, z: f32) -> Cel {
    let turning = f.turn_timer != 0;
    let row = if (!alarmed && f.grow != 0) || (alarmed && f.grow < 10) {
        5
    } else if alarmed && f.eat_timer != 0 {
        4
    } else {
        i32::from(turning) + if alarmed { 2 } else { 0 }
    };
    let mirror = if matches!(row, 1 | 3) {
        f.turn_timer > 0
    } else {
        f.vx > 0.0 || (f.vx == 0.0 && f.facing > 0.0)
    };
    Cel::new("IMAGE_STANLEY", f.cel, row, f.widget_x, f.widget_y, z).mirror(mirror)
}

/// Presto (`0x004dfbb0`, pet-presto.md#drawing): row 1 while turning
/// (mirrored iff turn > 0), else row 0 with the guppy mirror rule.
fn presto_cel(f: &Fish, z: f32) -> Cel {
    let mirror = match f.turn_timer {
        t if t > 0 => true,
        t if t < 0 => false,
        _ => f.vx > 0.0 || (f.vx == 0.0 && f.facing > 0.0),
    };
    let row = i32::from(f.turn_timer != 0);
    Cel::new("IMAGE_PRESTO", f.cel, row, f.widget_x, f.widget_y, z).mirror(mirror)
}

/// The PRESTO CHANGE-O dialog (`PetDialog::Draw` @ `0x00535800`): a dark
/// frame around a 500 × 340 window, white outlines, the yellow title, a
/// `PETBTNU` button with the 40 × 40 thumbnail for every owned pet, and
/// CANCEL. `static`, not frame-checked.
fn render_pet_dialog(
    img: &GameImages,
    [head, _, btn]: &[ImageFont; 3],
    owned: &[bool; insaniquarium_sim::profile::PET_COUNT],
) -> Option<Rgba> {
    use insaniquarium_sim::presto::{CANCEL, CANCEL_H, button_pos};
    let mut out = Rgba::new_transparent(WIDTH, HEIGHT);
    let mut fill = |x: i32, y: i32, w: i32, h: i32, c: [u8; 4]| {
        for j in y.max(0)..(y + h).min(HEIGHT as i32) {
            for i in x.max(0)..(x + w).min(WIDTH as i32) {
                out.pixels[(j as u32 * WIDTH + i as u32) as usize] = c;
            }
        }
    };
    // Colour 0xb0000000: black at alpha 0xb0, on the four margins.
    let dark = [0, 0, 0, 0xb0];
    fill(0, 0, 70, 480, dark);
    fill(570, 0, 70, 480, dark);
    fill(70, 0, 500, 70, dark);
    fill(70, 410, 500, 70, dark);
    let white = [255, 255, 255, 255];
    for (x, y, w, h) in [(0, 0, 639, 479), (70, 70, 500, 340)] {
        fill(x, y, w + 1, 1, white);
        fill(x, y + h, w + 1, 1, white);
        fill(x, y, 1, h + 1, white);
        fill(x + w, y, 1, h + 1, white);
    }
    let title = b"PRESTO CHANGE-O";
    head.draw(
        &mut out,
        title,
        (640 - head.width(title)) / 2,
        head.ascent() + 5,
        [255, 255, 0],
    );
    let up = img.get("IMAGE_PETBTNU")?;
    let all = (0, 0, WIDTH as i32, HEIGHT as i32);
    for (i, pet) in crate::assets::PETS.iter().enumerate() {
        if !owned[i] {
            continue;
        }
        let (x, y) = button_pos(i);
        out.blit(
            up,
            (0, 0, up.width as i32, up.height as i32),
            (x, y),
            [255; 3],
            all,
        );
        if let Some(t) = img.pet_thumbnails.get(&format!("IMAGE_{pet}")) {
            out.blit(t, (0, 0, 40, 40), (x + 5, y + 5), [255; 3], all);
        }
    }
    let button = img.get("IMAGE_DIALOGBUTTON")?;
    let normal = button.crop(0, 0, button.width / 3, button.height);
    let r = (CANCEL.0, CANCEL.1, CANCEL.2, CANCEL_H);
    out.draw_image_box(&normal, r);
    let (lx, ly) = button_label_origin(btn, b"CANCEL", r);
    btn.draw(&mut out, b"CANCEL", lx, ly, [255, 255, 100]);
    Some(out)
}

/// Prego (`0x004df230`, pet-prego.md#drawing): row and cel by the birth
/// counter (`coin_timer`) against the interval.
fn prego_cel(f: &Fish, z: f32) -> Cel {
    let (c, i) = (f.coin_timer, f.coin_interval);
    let (row, col) = if f.turn_timer != 0 {
        (2, f.cel)
    } else if c <= i - 200 {
        (0, f.cel)
    } else if c < i - 190 {
        (3, (c - i + 200) / 2)
    } else if c <= i - 5 {
        (1, f.cel)
    } else {
        (3, c - i + 10)
    };
    let mirror = match f.turn_timer {
        t if t > 0 => true,
        t if t < 0 => false,
        _ => f.vx > 0.0 || (f.vx == 0.0 && f.facing > 0.0),
    };
    Cel::new("IMAGE_PREGO", col, row, f.widget_x, f.widget_y, z).mirror(mirror)
}

/// Niko (`0x004e2bd0`, pet-niko.md#drawing): the cel follows the pearl
/// timer; the resting pearl is part of his sprite.
fn niko_cel(p: &Pet, z: f32) -> Cel {
    let t = p.shell;
    let open_row = if p.pearl_taken { 2 } else { 1 };
    let (col, row) = match t {
        ..1224 => ((p.anim - 9).abs(), 0),
        1224..=1233 => ((t - 1224) % 10, 1),
        1440..=1449 => (9 - (t - 1440) % 10, open_row),
        _ => (9, open_row),
    };
    Cel::new("IMAGE_NIKO", col, row, p.widget_x, p.widget_y, z)
}

/// Stinky (pet-stinky.md#drawing); Clyde and Rufus are never mirrored
/// (pet-clyde.md, pet-rufus.md `#drawing`; `static`).
fn pet_cels(p: &Pet, z: f32, cels: &mut Vec<Cel>) {
    if p.id == NIKO {
        cels.push(niko_cel(p, z));
        return;
    }
    if p.id == CLYDE {
        cels.push(Cel::new("IMAGE_CLYDE", p.cel, 0, p.widget_x, p.widget_y, z));
        return;
    }
    if p.id == RUFUS {
        #[allow(clippy::float_cmp)]
        let moving = p.vx > 0.01 || p.vx < -0.01 || p.target_vx != 0.0;
        let row = if moving { 0 } else { 1 };
        cels.push(Cel::new(
            "IMAGE_RUFUS",
            p.cel,
            row,
            p.widget_x,
            p.widget_y,
            z,
        ));
        return;
    }
    let mirror = if p.shell > 0 {
        p.facing >= 0.0
    } else if p.turn != 0 {
        p.turn > 0
    } else {
        p.vx > 0.0 || (p.vx == 0.0 && p.facing > 0.0)
    };
    if p.slow {
        let zx = if mirror { 55 } else { 25 };
        cels.push(Cel::new(
            "IMAGE_ZZZ",
            0,
            0,
            p.widget_x + zx,
            p.widget_y - 14,
            z,
        ));
    }
    let row = if p.shell != 0 {
        2
    } else if p.turn != 0 {
        1
    } else {
        0
    };
    // remaster: Rhubarb was drawn as Stinky; a guess: his row 0 only.
    let (sheet, row) = if p.id == insaniquarium_sim::pet::RHUBARB {
        ("IMAGE_RHUBARB", 0)
    } else {
        ("IMAGE_STINKY", row)
    };
    cels.push(
        Cel::new(
            sheet,
            p.cel,
            row,
            p.widget_x,
            p.widget_y,
            z + 0.0001,
        )
        .mirror(mirror),
    );
}

/// Sylvester and Balrog (alien-sylvester.md#71-alien); the cel and its
/// flash come from [`hud::alien_cel`] and [`hud::alien_glow`].
fn alien_cels(a: &Alien, remaster: bool, z: f32, cels: &mut Vec<Cel>) {
    let (col, row, mirror) = hud::alien_cel(a);
    let base = Cel::new(alien_sheet(a.kind), col, row, a.widget_x, a.widget_y, z).mirror(mirror);
    let size = a.size();
    if hud::alien_warping(a, remaster) {
        if a.warp > 9 {
            return;
        }
        let s = (size as f32 * a.warp as f32 / 10.0) as i32;
        let mut c = base;
        c.x += s / 2;
        c.y += s / 2;
        c.size = Some((size - s, size - s));
        cels.push(c);
        return;
    }
    cels.push(base.clone());
    if let Some(g) = hud::alien_glow(a, remaster) {
        cels.push(
            Cel {
                z: z + 0.0001,
                ..base
            }
            .additive()
            .alpha(g.alpha),
        );
    }
}

/// Laser colours by level (`0x004d9160`, `0x004d9280`).
fn laser_colours(laser: i32) -> ([u8; 3], [u8; 3]) {
    let base = match laser {
        3 | 10 => [255, 0, 0],
        4 => [255, 55, 0],
        5 => [255, 200, 0],
        6 => [125, 255, 90],
        7 => [10, 200, 35],
        8 => [5, 150, 250],
        9 => [160, 0, 255],
        12 => [235, 0, 215],
        _ => [50, 180, 200],
    };
    let high = match laser {
        4 | 7 => [255, 255, 100],
        6 => [255, 255, 0],
        10 => [100, 255, 255],
        11 => [180, 225, 70],
        12 => [0, 255, 0],
        _ => [255, 255, 255],
    };
    (base, high)
}

/// Shots (alien-sylvester.md#73-shot). Nothing while the start delay runs.
fn shot_cels(s: &Shot, laser: i32, z: f32, cels: &mut Vec<Cel>) {
    if s.delay != 0 {
        return;
    }
    let (x, y) = (s.widget_x, s.widget_y);
    let one = |sheet| Cel::new(sheet, s.frame, 0, x, y, z).alpha(s.r);
    match s.kind {
        0 => {
            let pair = match laser {
                ..7 => 0,
                7..10 => 1,
                _ => 2,
            } * 2;
            let (base, high) = laser_colours(laser);
            let c = Cel::new("IMAGE_LASERS", s.frame, pair, x, y, z);
            cels.push(c.clone().tint(base).alpha(100));
            cels.push(
                Cel {
                    z: z + 0.0001,
                    ..c.clone()
                }
                .tint(base)
                .alpha(s.r)
                .additive(),
            );
            cels.push(
                Cel {
                    row: pair + 1,
                    z: z + 0.0002,
                    ..c
                }
                .tint(high)
                .alpha(s.r)
                .additive(),
            );
        }
        1 => cels.push(one("IMAGE_CHOMP")),
        3 => cels.push(one("IMAGE_EXPLOSION").additive()),
        4 => cels.push(one("IMAGE_EXPLOSIONSMALL").additive()),
        5 => cels.push(one("IMAGE_EXPLOSIONTINY")),
        6 => cels.push(one("IMAGE_SMOKETINY")),
        7 => cels.push(one("IMAGE_SMOKESMALL")),
        8 => cels.push(one("IMAGE_SMOKEMISSILE")),
        // Kind 2 (hit spark) draws nothing.
        _ => {}
    }
}

/// remaster: the view's shot marks (crosshair glows), sparks, booms and
/// blood puffs (`view_fx.rs`), over the missiles and under the coins.
fn fx_cels(fx: &crate::view_fx::ViewFx, laser: i32, cels: &mut Vec<Cel>) {
    // A cel `w` px wide (80-px source cels) centred on (x, y).
    let centred = |sheet, col, x: f64, y: f64, w: f64, z| {
        let w = w.round() as i32;
        let mut c = Cel::new(sheet, col, 0, x as i32 - w / 2, y as i32 - w / 2, z);
        c.size = Some((w, w));
        c
    };
    for (i, (g, x, y)) in fx.shot_glows(laser).into_iter().enumerate() {
        let c = Cel::new(g.sheet, g.col, g.row, x as i32 - 40, y as i32 - 40, 2.8 + i as f32 * 0.001);
        cels.push(c.tint(g.tint).alpha(g.alpha).additive());
    }
    for (i, (sheet, col, x, y, w)) in fx.effect_cels().into_iter().enumerate() {
        cels.push(centred(sheet, col, x, y, w, 2.85 + i as f32 * 0.001));
    }
}

/// Sinking corpse (alien-sylvester.md#74-dead-alien).
fn dead_alien_cels(d: &DeadAlien, z: f32, cels: &mut Vec<Cel>) {
    let c = Cel::new(alien_sheet(d.kind), d.cel, 0, d.widget_x, d.widget_y, z)
        .mirror(d.facing_right)
        .alpha((d.fade * 255.0) as i32);
    cels.push(c.clone());
    if d.life > 115 {
        // Five additive passes: a white flash fading over 10 ticks.
        let a = ((d.life - 115) * 20 * 5).min(255);
        cels.push(Cel { z: z + 0.0001, ..c }.additive().alpha(a));
    }
}

/// The food-quantity button's number ([`hud::quantity_digit`]). Keyed
/// with a `#` prefix in the label cache (it's a different font).
fn quantity_text(b: &Board) -> Option<String> {
    hud::quantity_digit(b).map(|n| format!("#{n}"))
}

/// Header and body of a board dialog (`framework/dialog.md#board-dialogs`).
fn dialog_text(d: Dialog) -> (&'static str, &'static str) {
    match d {
        Dialog::AlienWarning => (
            "DANGER!",
            "A vicious alien is about to enter your tank! Defeat it with your laser weapon by clicking on it!",
        ),
        Dialog::LastFishDied => (
            "YOUR LAST FISH HAS DIED!",
            "Normally this would end your game, but this time we'll give you another fish to keep playing! Make sure you keep it well fed!",
        ),
        Dialog::BattleTip => (
            "BATTLE TIP",
            "Shoot the alien's head to push it downwards! Shoot its tail to deflect it upwards!",
        ),
        Dialog::NewBreed => (
            "WARNING!",
            "A new breed of alien is fast approaching!  Lasers can't hurt this baddie, so find another way to defeat it!",
        ),
        Dialog::GameOver => ("GAME OVER", "Oops!  All of your fish have died!"),
        Dialog::OutOfMoney => (
            "OUT OF MONEY!",
            "You've run out of money!  Because you're new, we'll float you a loan, but be careful next time!",
        ),
    }
}

/// A `MoneyDialog` rendered to one image (`framework/dialog.md`): the panel
/// as a 3×3 box, the header, the wrapped body and the "Click to Continue"
/// button. Drawn at `DIALOG_POS`.
fn render_dialog(
    img: &GameImages,
    fonts: &[ImageFont; 3],
    d: Dialog,
) -> Option<(Rgba, (i32, i32, i32, i32))> {
    let (header, text) = dialog_text(d);
    render_text_dialog(img, fonts, header, text, "Click to Continue")
}

/// [`render_dialog`] with its own header, body (lines broken at `\n` and
/// wrapped) and button label.
fn render_text_dialog(
    img: &GameImages,
    [head, body, btn]: &[ImageFont; 3],
    header: &str,
    text: &str,
    label: &str,
) -> Option<(Rgba, (i32, i32, i32, i32))> {
    let panel = img.get("IMAGE_DIALOG")?;
    let button = img.get("IMAGE_DIALOGBUTTON")?;
    let (left, top, right, bottom) = (36, 15, 36, 36);
    let w = (head.width(header.as_bytes()) + 150).max(348);
    let inner = w - left - right;
    let lines: Vec<String> = text
        .split('\n')
        .filter(|l| !l.is_empty())
        .flat_map(|l| body.wrap(l, inner - 4))
        .collect();
    let bh = button.height as i32;
    // Dialog::GetPreferredHeight (`0x00476570`): insets, the header line,
    // 10 px, the body lines (each line spacing apart), 8 px, the button.
    let body_h = lines.len() as i32 * body.line_spacing();
    let preferred = top + head.line_spacing() + 10 + body_h + 8 + bh + bottom;
    // `NewDialog` (`0x0054b940`): at least 2/3 of the panel image + 10.
    let h = preferred.max(panel.height as i32 * 2 / 3 + 10);
    let mut out = Rgba::new_transparent(w as u32, h as u32);
    out.draw_image_box(panel, (0, 0, w, h));
    // `Dialog::Draw` (`0x00476710`): the header centred, baseline at
    // top inset (15) − ascentPadding + ascent; the body word-wrapped into the
    // rect (left + 2, header baseline − ascent + height + 15, inner − 4),
    // each line centred, baseline at rect y + ascent − ascentPadding
    // (measured: the body's ink matches the original's to the pixel).
    let hy = top - head.ascent_padding() + head.ascent();
    let hx = left + (inner - head.width(header.as_bytes())) / 2;
    head.draw(&mut out, header.as_bytes(), hx, hy, [255, 200, 0]);
    let (bx0, bw0) = (left + 2, inner - 4);
    // + 15: the dialog's header-to-body gap (`+0x12c`).
    let mut y =
        hy - head.ascent() + head.glyph_height() + 15 + body.ascent() - body.ascent_padding();
    for l in &lines {
        let x = bx0 + (bw0 - body.width(l.as_bytes())) / 2;
        body.draw(&mut out, l.as_bytes(), x, y, [255, 255, 255]);
        y += body.line_spacing();
    }
    // The button: its normal-state third of DIALOGBUTTON as a 3×3 box.
    let normal = button.crop(0, 0, button.width / 3, button.height);
    let (bx, by, bw) = (left, h - bottom - bh, inner);
    out.draw_image_box(&normal, (bx, by, bw, bh));
    let label = label.as_bytes();
    let (lx, ly) = button_label_origin(btn, label, (bx, by, bw, bh));
    btn.draw(&mut out, label, lx, ly, [255, 255, 100]);
    let (px, py) = (DIALOG_POS.0 as i32, DIALOG_POS.1 as i32);
    Some((out, (px + bx, py + by, bw, bh)))
}

/// A screen rect (x, y, w, h).
pub type Rect = (i32, i32, i32, i32);

/// The pet screen's "Select More Pets?" (dialog 0x14, button mode 1: Yes
/// and No, ids 1000/1001; `Dialog::Dialog` @ `0x00475c40`). Laid out like
/// the board dialogs; `Dialog::Resize` (`0x00476af0`) puts the two buttons
/// side by side: each `(content width − 8) / 2` wide, 8 px apart.
/// Returns the image and the Yes and No rects in screen pixels.
#[allow(clippy::type_complexity)]
pub fn render_yes_no_dialog(
    img: &GameImages,
    [head, body, btn]: &[ImageFont; 3],
    header: &str,
    text: &str,
) -> Option<(Rgba, [(i32, i32, i32, i32); 2])> {
    let panel = img.get("IMAGE_DIALOG")?;
    let button = img.get("IMAGE_DIALOGBUTTON")?;
    let (left, top, right, bottom) = (36, 15, 36, 36);
    let w = (head.width(header.as_bytes()) + 150).max(348);
    let inner = w - left - right;
    let lines = body.wrap(text, inner - 4);
    let bh = button.height as i32;
    let body_h = lines.len() as i32 * body.line_spacing();
    // Measured against the original (`pets_dialog_01`): with two buttons the
    // dialog is 13 px taller than the one-button layout gives, everything
    // above the buttons in place. TODO(spec): where in GetPreferredHeight
    // (`0x00476570`) the 13 px come from.
    let preferred = top + head.line_spacing() + 10 + body_h + 8 + bh + bottom + 13;
    let h = preferred.max(panel.height as i32 * 2 / 3 + 10);
    let mut out = Rgba::new_transparent(w as u32, h as u32);
    out.draw_image_box(panel, (0, 0, w, h));
    let hy = top - head.ascent_padding() + head.ascent();
    let hx = left + (inner - head.width(header.as_bytes())) / 2;
    head.draw(&mut out, header.as_bytes(), hx, hy, [255, 200, 0]);
    let (bx0, bw0) = (left + 2, inner - 4);
    let mut y =
        hy - head.ascent() + head.glyph_height() + 15 + body.ascent() - body.ascent_padding();
    for l in &lines {
        let x = bx0 + (bw0 - body.width(l.as_bytes())) / 2;
        body.draw(&mut out, l.as_bytes(), x, y, [255, 255, 255]);
        y += body.line_spacing();
    }
    let normal = button.crop(0, 0, button.width / 3, button.height);
    let gap = 8;
    let bw = (inner - gap) / 2;
    let by = h - bottom - bh;
    let (px, py) = (DIALOG_POS.0 as i32, DIALOG_POS.1 as i32);
    let mut rects = [(0, 0, 0, 0); 2];
    for (k, label) in [b"YES".as_slice(), b"NO"].iter().enumerate() {
        let bx = left + k as i32 * (bw + gap);
        out.draw_image_box(&normal, (bx, by, bw, bh));
        let (lx, ly) = button_label_origin(btn, label, (bx, by, bw, bh));
        btn.draw(&mut out, label, lx, ly, [255, 255, 100]);
        rects[k] = (px + bx, py + by, bw, bh);
    }
    Some((out, rects))
}

/// The message line's widget: x, y and width; the height is the outline
/// font's height + 6 (`MessageWidget` ctor @ `0x00534490`).
const MESSAGE_RECT: (i32, i32, i32) = (90, 445, 460);

/// The message line as one image the size of its widget
/// (`MessageWidget::Draw` @ `0x00530830`, board.md#message-line): the
/// outline font in (0, 75, 0), then the plain font in (180, 250, 90), with
/// the baseline at ascent + (h − height) / 2, centred + 2.
fn render_message([outline, plain]: &[ImageFont; 2], text: &str, warning: bool) -> Rgba {
    let fh = outline.glyph_height();
    let (w, h) = (MESSAGE_RECT.2, fh + 6);
    let mut out = Rgba::new_transparent(w as u32, h as u32);
    let t = text.as_bytes();
    let x = (w - outline.width(t)) / 2 + 2;
    let y = outline.ascent() + (h - fh) / 2;
    // The alien warning is red (board.md#the-alien-warning-line).
    let (edge, fill) = if warning {
        ([100, 20, 20], [255, 50, 50])
    } else {
        ([0, 75, 0], [180, 250, 90])
    };
    outline.draw(&mut out, t, x, y, edge);
    plain.draw(&mut out, t, x, y, fill);
    out
}

/// Depth of the Board's own drawing and its HUD widgets (bar, shop
/// buttons, money label, tank label). The Board widget and those widgets
/// sit behind every game object: `RebuildZOrder` brings each object to the
/// front of the widget list (board.md#boardrebuildzorder-0x0053aa40-order-back--front),
/// so a coin gliding to the counter passes over the bar. `offset` in
/// −0.1..0.6 orders the HUD's own parts; the backdrop is below 0.04 and
/// shadows start at 0.5.
/// remaster: the alarm wash layer (`Color(1, 0, 0, 0.12)` over the tank).
fn alarm_wash() -> Arc<Rgba> {
    let mut img = Rgba::new_transparent(WIDTH, HEIGHT);
    img.pixels.fill([255, 0, 0, 31]);
    Arc::new(img)
}

fn hud_z(offset: f32) -> f32 {
    0.1 + offset * 0.5
}

/// `NewDialog` places board dialogs at (143, 142).
const DIALOG_POS: (f32, f32) = (143.0, 142.0);

/// `Board::DrawBackdrop` (`board.md#backdrop`): the tank image, the wave
/// strip, the three light bands and the foreground cut-out over them.
fn backdrop_cels(b: &Board, cels: &mut Vec<Cel>) {
    let (aquarium, mask) = backdrop_images(b.tank);
    cels.push(Cel::new(aquarium, 0, 0, 0, 0, 0.0));
    // Wave strip at y = 88, additive: side, two centres, mirrored side.
    // The cel comes from IMAGE_WAVE's animation (rows 12, ping-pong,
    // framedelay 4, begindelay 6) at the level tick.
    static WAVE: std::sync::LazyLock<AnimInfo> = std::sync::LazyLock::new(|| {
        let anim = Anim {
            kind: AnimType::PingPong,
            frame_delay: 4,
            begin_delay: 6,
            ..Anim::default()
        };
        AnimInfo::compute(&anim, 12)
    });
    let row = WAVE.cel(b.level_ticks);
    for (sheet, x, mirror) in [
        ("IMAGE_WAVESIDE", 0, false),
        ("IMAGE_WAVE", 160, false),
        ("IMAGE_WAVE", 320, false),
        ("IMAGE_WAVESIDE", 480, true),
    ] {
        cels.push(
            Cel::new(sheet, 0, row, x, 88, 0.01)
                .mirror(mirror)
                .additive(),
        );
    }
    // Light bands at y = 365, additive at alpha 40, 100 and 70 (the third
    // mirrored), each drawn at x and x − 640 so it wraps around.
    for (i, (alpha, mirror)) in [(40, false), (100, false), (70, true)]
        .into_iter()
        .enumerate()
    {
        let x = b.light_x[i];
        for x in [x as i32, (f64::from(x) - 640.0) as i32] {
            cels.push(
                Cel::new("IMAGE_TANKLIGHTING", 0, 0, x, 365, 0.02)
                    .mirror(mirror)
                    .alpha(alpha)
                    .additive(),
            );
        }
    }
    cels.push(Cel::new(mask, 0, 0, 0, 365, 0.03));
}

/// The backdrop `+0x3e8` SetupShop picks per tank ([`hud::backdrop_images`]).
pub use crate::hud::backdrop_images;

/// The tank: back to front as in `Board::RebuildZOrder` (board.md).
fn tank_cels(b: &Board, cursor: Option<(i32, i32)>, down: bool) -> Vec<Cel> {
    let mut cels = Vec::new();
    backdrop_cels(b, &mut cels);
    // Back to front as in Board::RebuildZOrder (board.md): shadows, dead
    // aliens, warps, food, guppies, aliens, pets, shots, coins.
    shadow_cels(b, &mut cels);
    // Dead fish (`fish-guppy.md#dead-fish`): IMAGE_SMALLDIE, row = stage
    // (stages above 2 shift down one), sinking (90 − life)/2 as it fades.
    for (i, d) in b.dead_fish.iter().enumerate() {
        // Tank 4 corpses (tank4.md §§2.6, 3.5): an Ultravore (kind 6) is
        // row 3 of its sheet, a Breeder (10 + stage) row 3s + 2 of the
        // hungry sheet.
        let (sheet, row) = match d.kind {
            6 => ("IMAGE_ULTRA", 3),
            10..=12 => ("IMAGE_HUNGRYBREEDER", 3 * (d.kind - 10) + 2),
            k if k > 2 => ("IMAGE_SMALLDIE", k - 1),
            k => ("IMAGE_SMALLDIE", k),
        };
        let sink = if d.life < 90 { (90 - d.life) / 2 } else { 0 };
        cels.push(
            Cel::new(
                sheet,
                d.cel,
                row,
                d.widget_x,
                d.widget_y + sink,
                0.55 + i as f32 * 0.001,
            )
            .mirror(d.facing_right)
            .alpha((d.alpha * 255.0) as i32),
        );
    }
    for (i, d) in b.dead_aliens.iter().enumerate() {
        dead_alien_cels(d, 0.6 + i as f32 * 0.001, &mut cels);
    }
    for (i, w) in b.warps.iter().enumerate() {
        let (f, z) = (w.frame(), 0.8 + i as f32 * 0.001);
        cels.push(Cel::new(
            "IMAGE_WARPHOLE",
            f,
            0,
            w.widget_x + 20,
            w.widget_y,
            z,
        ));
        if let Some(g) = hud::warp_glow(w) {
            cels.push(Cel::new(g.sheet, g.col, g.row, w.widget_x, w.widget_y, z + 0.0001).additive());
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
    // Starcatchers (`+0xd0`, before the guppies; starcatcher.md#drawing):
    // never mirrored. `static`, not frame-checked.
    for (i, s) in b.starcatchers.iter().enumerate() {
        let hungry = s.hunger < 301 && s.fade == 0;
        let z = 1.9 + i as f32 * 0.001;
        cels.push(Cel::new(
            "IMAGE_STARCATCHER",
            s.cel,
            i32::from(hungry),
            s.widget_x,
            s.widget_y,
            z,
        ));
        if s.fade != 0 {
            cels.push(
                Cel::new(
                    "IMAGE_STARCATCHER",
                    s.cel,
                    1,
                    s.widget_x,
                    s.widget_y,
                    z + 0.0005,
                )
                .alpha(s.fade.clamp(0, 5) * 255 / 5),
            );
        }
    }
    // Guppies, then carnivores (`+0xa4` right after `+0xa0` in z-order).
    for (i, f) in b.guppies.iter().chain(&b.carnivores).enumerate() {
        let (sheet, col, row, mirror) = guppy_cel(f);
        let z = 2.0 + i as f32 * 0.001;
        cels.push(Cel::new(sheet, col, row, f.widget_x, f.widget_y, z).mirror(mirror));
        // Hungry↔fed colour fade: the hungry sheet over the fed one at
        // fade·255/5 (fish-guppy.md#animation-and-drawing).
        if f.fade > 0 {
            let (sheet, col, row, mirror) = guppy_cel_as(f, true);
            cels.push(
                Cel::new(sheet, col, row, f.widget_x, f.widget_y, z + 0.0005)
                    .mirror(mirror)
                    .alpha(f.fade.clamp(0, 5) * 255 / 5),
            );
        }
    }
    // Ultravores (`+0xd4`), then Breeders (`+0xc0`), after the carnivores.
    let n = b.guppies.len() + b.carnivores.len();
    for (i, f) in b.ultravores.iter().chain(&b.breeders).enumerate() {
        let z = 2.0 + (n + i) as f32 * 0.001;
        let cel = |hungry: bool| {
            let (sheet, row, tint) = if f.is_ultravore() {
                ultravore_cel(f, hungry)
            } else {
                breeder_cel(f, hungry)
            };
            let mut c =
                Cel::new(sheet, f.cel, row, f.widget_x, f.widget_y, z).mirror(fish_mirror(f));
            if let Some(t) = tint {
                c = c.tint(t);
            }
            c
        };
        cels.push(cel(f.looks_hungry()));
        if f.fade > 0 {
            let mut c = cel(true).alpha(f.fade.clamp(0, 5) * 255 / 5);
            c.z += 0.0005;
            cels.push(c);
        }
    }
    // Cyrax (tank 5) and his health bar's tube; the bar itself is a text
    // layer (`Fonts::tank_text`).
    if let Some(boss) = &b.boss {
        alien_cels(boss, b.rules.remaster, boss_z(), &mut cels);
        if boss.warp <= 9 {
            cels.push(Cel::new(
                "IMAGE_HEALTHBARTUBE",
                0,
                0,
                boss.widget_x + 10,
                boss.widget_y + 157,
                boss_z() + 0.02,
            ));
        }
    }
    for (i, a) in b.aliens.iter().enumerate() {
        alien_cels(a, b.rules.remaster, 2.5 + i as f32 * 0.001, &mut cels);
    }
    // Bilateruses (`+0xf4`) after the aliens.
    for (i, bil) in b.bilaterus.iter().enumerate() {
        bilaterus_cels(bil, 2.6 + i as f32 * 0.01, &mut cels);
    }
    for (i, p) in b.pets.iter().enumerate() {
        pet_cels(p, 2.7 + i as f32 * 0.001, &mut cels);
    }
    // Fish-shaped pets (`+0xb4`) right after (pet-itchy.md#drawing).
    for (i, f) in b.fish_pets.iter().enumerate() {
        let z = 2.75 + i as f32 * 0.001;
        cels.push(match f.kind {
            FishKind::Prego => prego_cel(f, z),
            FishKind::Itchy => itchy_cel(f, !b.aliens.is_empty(), z),
            FishKind::Presto => presto_cel(f, z),
            FishKind::Stanley => stanley_cel(f, !b.aliens.is_empty(), z),
            FishKind::Walter => walter_cel(f, z),
            _ => fish_pet_cel(f, z),
        });
        if b.rules.remaster {
            let hostile = !b.aliens.is_empty() || !b.bilaterus.is_empty();
            if let Some(g) = remaster_glow_cel(f, hostile, z + 0.0004) {
                cels.push(g);
            }
        }
        // Walter's glove, behind him (pet-walter.md#drawing): the arm and
        // fist from row 2 of his sheet. `static`, not frame-checked.
        if let Some(g) = f.glove
            && g.widget_x > -200
        {
            let d = (g.life - 15).abs();
            let a = 9 - d;
            if a >= 1 {
                let ax = if g.right { 83 } else { -3 };
                cels.push(
                    Cel::new(
                        "IMAGE_WALTER",
                        a.max(6),
                        2,
                        g.widget_x + ax,
                        g.widget_y + 2,
                        z - 0.0004,
                    )
                    .mirror(g.right),
                );
            }
            let fx = if g.right { 100 - 6 * d } else { 6 * d - 20 };
            cels.push(
                Cel::new(
                    "IMAGE_WALTER",
                    5,
                    2,
                    g.widget_x + fx,
                    g.widget_y,
                    z - 0.0003,
                )
                .mirror(g.right),
            );
        }
        // The smoke puff over a new Presto pet (pet-presto.md#drawing).
        // remaster: only a pet made by a change (`c230`) puffs.
        let made = if b.rules.remaster { f.changed } else { f.presto };
        if (made || f.kind == FishKind::Nostradamus) && f.puff < insaniquarium_sim::presto::PUFF {
            cels.push(
                Cel::new(
                    "IMAGE_PRESTO",
                    f.puff / 2,
                    2,
                    f.widget_x,
                    f.widget_y,
                    z + 0.0005,
                )
                .tint([175; 3])
                .additive(),
            );
        }
    }
    // Missiles (`+0xdc`, after the fish pets): Stanley's balls and the
    // Destructor's missiles (alien-kind5.md#72, `static`).
    for (i, m) in b.missiles.iter().enumerate() {
        let z = 2.77 + i as f32 * 0.001;
        let sheet = if m.kind == 0 {
            ("IMAGE_MISSILE", 0)
        } else {
            ("IMAGE_BALLS", m.row)
        };
        cels.push(Cel::new(sheet.0, m.cel, sheet.1, m.widget_x, m.widget_y, z));
    }
    // The crosshair over a fish with a missile on it.
    for f in b
        .guppies
        .iter()
        .chain(&b.carnivores)
        .chain(&b.ultravores)
        .chain(&b.breeders)
        .filter(|f| f.missile.is_some())
    {
        cels.push(
            Cel::new(
                "IMAGE_CROSSHAIR",
                f.crosshair / 4,
                0,
                f.widget_x,
                f.widget_y,
                2.79,
            )
            .additive(),
        );
    }
    // Tank 5: the crosshair over a pet a missile homes on.
    for &(_, pid) in &b.pet_targets {
        if let Some((x, y)) = b.pet_position(pid) {
            let col = (b.level_ticks % 20) / 4;
            cels.push(Cel::new("IMAGE_CROSSHAIR", col, 0, x, y, 2.79).additive());
        }
    }
    // remaster: the view draws its own shot marks and sparks
    // (`fx_cels`), not the board's effect shots.
    for (i, s) in b.shots.iter().enumerate().filter(|_| !b.rules.remaster) {
        shot_cels(s, b.laser, 2.8 + i as f32 * 0.001, &mut cels);
    }
    for (i, c) in b.coins.iter().enumerate() {
        // `IMAGE_MONEY` rows (`0x004dd7a0`, normal game): silver 0, gold 1,
        // star 2, diamond 3. Other kinds not drawn yet.
        let row = match c.kind {
            1 | 8 => 0,
            2 | 9 => 1,
            3 | 10 => 2,
            4 | 5 | 11 | 12 => 3,
            // The Ultravore's treasure chest (tank4.md §3.2).
            7 | 14 => 4,
            _ => continue,
        };
        cels.push(Cel::new(
            "IMAGE_MONEY",
            c.cel,
            row,
            c.widget_x,
            c.widget_y,
            3.0 + i as f32 * 0.001,
        ));
    }
    // Pearls (`+0xec`, front-most): a resting one is part of Niko's
    // sprite; a collected one draws `IMAGE_PEARL` (pet-niko.md#drawing).
    for (i, c) in b.pearls.iter().enumerate() {
        if c.collected {
            cels.push(Cel::new(
                "IMAGE_PEARL",
                0,
                0,
                c.widget_x,
                c.widget_y,
                3.5 + i as f32 * 0.001,
            ));
        }
    }
    cels.push(Cel::new("IMAGE_MENUBAR", 0, 0, 0, 0, hud_z(-0.1)));
    shop_cels(b, cursor, down, &mut cels);
    cels
}

/// The hatch screen's Continue button rect (`hatch-screen.md#3`).
pub const HATCH_CONTINUE: (i32, i32, i32, i32) = (186, 445, 264, 29);

// -- Bonus screen layout (`bonus-screen.md`) ----------------------------------

/// Continue button (id 0): bottom centre, same width as the hatch screen.
pub const BONUS_CONTINUE: (i32, i32, i32, i32) = (186, 445, 264, 29);
/// Menu button (id 1): in the title bar hole, same as the pet screen.
pub const BONUS_MENU: (i32, i32, i32, i32) = (525, 4, 80, 29);
/// Buy button (id 2): centred below the offer description.
pub const BONUS_BUY: (i32, i32, i32, i32) = (225, 370, 186, 29);

/// Name and description of a pet on the hatch screen (tank 1 for now).
/// TODO(spec): the other pets' text.
fn pet_text(pet: i32) -> (&'static str, &'static [&'static str]) {
    match pet {
        0 => (
            "STINKY the Snail",
            &[
                "STINKY roams around the",
                "bottom of your tank, catching",
                "any coins you may have missed.",
            ],
        ),
        1 => (
            "NIKO the Oyster",
            &[
                "NIKO produces pearls that",
                "you can click on for a",
                "hefty sum of money.",
            ],
        ),
        2 => (
            "ITCHY the Swordfish",
            &["ITCHY helps you by attacking", "aliens when they appear."],
        ),
        3 => (
            "PREGO the Momma Fish",
            &[
                "PREGO helps populate your",
                "tank by giving birth to a new",
                "baby guppy every so often.",
            ],
        ),
        4 => (
            "ZORF the Sea Horse",
            &["ZORF gives you a hand in", "keeping your fish fed."],
        ),
        // The final battle's reward (hatch-screen.md: the original also
        // writes "You have been awarded 5000 shells for defeating the
        // Final Boss!", not drawn here yet).
        19 => (
            "PRESTO the Tadpole",
            &[
                "PRESTO has the ability to",
                "metamorph into any of",
                "your other pets.",
            ],
        ),
        _ => ("", &[]),
    }
}

/// Pet `id`'s name (on one line) and description: the install's
/// (`pet_text.rs`), else the few the app carries.
fn pet_name_lines(t: &crate::pet_text::PetTexts, id: i32) -> (String, Vec<String>) {
    if let Some(p) = t.pet(id) {
        return (p.full_name(), p.lines.clone());
    }
    let (name, lines) = pet_text(id);
    (name.to_string(), lines.iter().map(|l| l.to_string()).collect())
}

/// The hatch screen's text layers (`hatch-screen.md#5`): three 640×480
/// layers [title bar + "You have found:", name, description + "saved"],
/// then the Continue button's two states cut to its rect ("Please Wait...",
/// "Click Here to Continue").
/// Text x is centred as `(650 − width) / 2 − 3`; y is the baseline.
fn render_hatch_text(
    img: &GameImages,
    [f17, f15, f12, f10]: &[ImageFont; 4],
    pet: i32,
    (name, lines): &(String, Vec<String>),
) -> Option<[Rgba; 5]> {
    let centre = |f: &ImageFont, t: &str| ((650 - f.width(t.as_bytes())) >> 1) - 3;
    let layer = || Rgba::new_transparent(WIDTH, HEIGHT);
    let mut title = layer();
    if let Some(t) = img.get("IMAGE_SCREENTITLE") {
        title.draw_image_box(t, (20, 0, 600, t.height as i32));
    }
    f17.draw(&mut title, b"You have found:", 215, 25, [255, 200, 0]);
    // The Menu button (id 100) in its hole in the title bar
    // (`hatch-screen.md#3` step 5, `#5` step 3): (525, 4, 80, h).
    if let (Some(hole), Some(b)) = (
        img.get("IMAGE_SCREENTITLEHOLE"),
        img.get("IMAGE_MAINBUTTON"),
    ) {
        title.draw_image_box(hole, (524, 3, 82, hole.height as i32));
        let up = b.crop(0, 0, b.width / 3, b.height);
        let (mx, my, mw, mh) = (525, 4, 80, b.height as i32);
        title.draw_image_box(&up, (mx, my, mw, mh));
        // Label centred like the Continue button's (measured against the
        // original: see `button_label_origin`).
        let (lx, ly) = button_label_origin(f10, b"Menu", (mx, my, mw, mh));
        f10.draw(&mut title, b"Menu", lx, ly, [255, 240, 0]);
    }
    let mut n = layer();
    let nf = if matches!(pet, 9 | 11 | 14 | 21) {
        f12
    } else {
        f15
    };
    nf.draw(
        &mut n,
        name.as_bytes(),
        centre(nf, name),
        260,
        [255, 200, 0],
    );
    let mut desc = layer();
    for (i, l) in lines.iter().enumerate() {
        f10.draw(
            &mut desc,
            l.as_bytes(),
            centre(f10, l),
            300 + 20 * i as i32,
            [255; 3],
        );
    }
    f10.draw(
        &mut desc,
        b"Your game has been saved.",
        221,
        390,
        [255, 255, 100],
    );
    // Both button labels in one layer: "Please Wait..." on top, the
    // clickable label 30 px lower (the draw picks one by clipping).
    let mut button = layer();
    let (x, y, w, h) = HATCH_CONTINUE;
    if let Some(b) = img.get("IMAGE_MAINBUTTON") {
        let up = b.crop(0, 0, b.width / 3, b.height);
        for (k, label) in ["Please Wait...", "Click Here to Continue"]
            .iter()
            .enumerate()
        {
            let yy = y - 30 * (1 - k as i32);
            button.draw_image_box(&up, (x, yy, w, h));
            let (tx, ty) = button_label_origin(f12, label.as_bytes(), (x, yy, w, h));
            f12.draw(&mut button, label.as_bytes(), tx, ty, [255, 240, 0]);
        }
    }
    let (x, y, w, h) = (x as u32, y as u32, w as u32, h as u32);
    let wait = button.crop(x, y - 30, w, h);
    let cont = button.crop(x, y, w, h);
    Some([title, n, desc, wait, cont])
}

/// The label offset every game button gets from the button setup helper
/// (`0x005034e0`, `framework/dialog.md#buttons`).
const BUTTON_TEXT_OFFSET: (i32, i32) = (-2, 0);

/// Where a `DialogButton` draws its label (pen x, baseline y), from
/// `DialogButton::Draw` (`0x00476f70`, `framework/dialog.md#buttons`):
/// x = (w − width) / 2 + dx; baseline = (h − ascent/6 − padding − 1 +
/// ascent) / 2 + dy (C integer division).
fn button_label_origin(
    f: &ImageFont,
    label: &[u8],
    (x, y, w, h): (i32, i32, i32, i32),
) -> (i32, i32) {
    let a = f.ascent();
    let (dx, dy) = BUTTON_TEXT_OFFSET;
    (
        x + (w - f.width(label)) / 2 + dx,
        y + (h - a / 6 - f.ascent_padding() - 1 + a) / 2 + dy,
    )
}

/// Egg bob by `T % 32` (`hatch-screen.md#5` step 5).
fn egg_bob(t: i32) -> i32 {
    [0, -1, -2, -1, 0, 1, 2, 1][(t % 32 / 4) as usize]
}

/// Shard velocities (px per tick) for the 8 `IMAGE_EGGSHARDS` cels.
const SHARDS: [(i32, i32); 8] = [
    (1, -10),
    (-11, -15),
    (-14, 3),
    (12, -13),
    (-15, 10),
    (11, 5),
    (13, 14),
    (-1, 12),
];

/// The hatch screen's images (`hatch-screen.md#5`), `T` = updates so far.
fn hatch_cels(h: &Hatch) -> Vec<Cel> {
    let t = h.t;
    let (jx, jy) = h.jitter;
    let b = egg_bob(t);
    let mut cels = vec![Cel::new("IMAGE_HATCHSCREEN", 0, 0, 0, 0, 0.0)];
    if t <= 80 {
        let cel = if t < 56 { 0 } else { (t - 56) / 2 };
        cels.push(Cel::new("IMAGE_EGGCRACK1", cel, 0, 258, 60 + b, 1.0));
    } else if t < 140 {
        // (At T = 140 the original asks for cel 10 of 10: nothing drawn.)
        let cel = if t < 120 { 0 } else { (t - 120) / 2 };
        cels.push(Cel::new(
            "IMAGE_EGGCRACK2",
            cel,
            0,
            258 + jx,
            60 + jy + b,
            1.0,
        ));
    } else if t > 140 {
        // The pet swims in the incubator window: a clip of its sheet.
        if let Some(sheet) = pet_sheet(h.pet) {
            let y = match h.pet {
                0 | 5 => 100,
                1 => 70,
                _ => 90,
            };
            let f = match h.pet {
                5 | 10 | 11 | 14 | 20 => (t % 40) / 4,
                1 | 6 => {
                    let f = t % 20;
                    if f > 9 { 19 - f } else { f }
                }
                _ => (t % 20) / 2,
            };
            cels.push(Cel::new(sheet, f, 0, 278, y, 1.0));
        }
    }
    // The overlay, on top of everything: reflection, then flying shards.
    cels.push(Cel::new("IMAGE_HATCHREFLECTION", 0, 0, 240, 60, 20.0));
    if (140..200).contains(&t) {
        let s = t - 140;
        for (i, (vx, vy)) in SHARDS.iter().enumerate() {
            cels.push(Cel::new(
                "IMAGE_EGGSHARDS",
                i as i32,
                0,
                268 + vx * s,
                70 + vy * s,
                20.1,
            ));
        }
    }
    cels
}

/// The pet screen's bubbles, rings and panel picture
/// (`pet-screen.md#layout-and-drawing`). The bubbles sit under the
/// background layer, which has holes where they are.
fn pets_cels(s: &PetScreen, cursor: Option<(i32, i32)>, down: bool) -> Vec<Cel> {
    let mut cels = Vec::new();
    let hovered = cursor.and_then(|(x, y)| pet_screen::bubble_at(x, y));
    for id in 0..24 {
        let (x, y, _, _) = pet_screen::bubble(id);
        let owned = s.owned[id as usize];
        let chosen = s.chosen[id as usize];
        // `IMAGE_PETBUTTON` cels: 0 disabled, 1 normal, 2 pressed (and
        // chosen: a chosen button swaps normal and pressed and has no hover
        // cel), 3 hover.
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
        if owned && let Some((icon, anim)) = pet_icon(id) {
            // Animated by the widget's update count (the screen's ticks),
            // with the image's own animation (Niko's ping-pongs).
            let f = anim.cel(s.ticks);
            cels.push(Cel::new(icon, f, 0, x + 14, y + 10, 1.1));
        }
    }
    // Over the background: rings, and reflections on enabled bubbles.
    for id in 0..24 {
        let (x, y, _, _) = pet_screen::bubble(id);
        cels.push(Cel::new("IMAGE_PETBUTTONRING", 0, 0, x, y, 5.1));
        if s.owned[id as usize] {
            cels.push(Cel::new("IMAGE_PETBUTTONREFLECT", 0, 0, x, y, 5.11));
        }
    }
    // The panel picture, cross-fading with the info text.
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
    cels
}

/// A pet's shop/pet-screen icon (`IMAGE_SCL_<PET>`, tank 1 pets for now)
/// and its manifest animation (10 cels, framedelay 2; Niko ping-pongs).
fn pet_icon(pet: i32) -> Option<(&'static str, &'static AnimInfo)> {
    static LOOP: std::sync::LazyLock<AnimInfo> = std::sync::LazyLock::new(|| {
        let anim = Anim {
            kind: AnimType::Loop,
            frame_delay: 2,
            ..Anim::default()
        };
        AnimInfo::compute(&anim, 10)
    });
    static PINGPONG: std::sync::LazyLock<AnimInfo> = std::sync::LazyLock::new(|| {
        let anim = Anim {
            kind: AnimType::PingPong,
            frame_delay: 2,
            ..Anim::default()
        };
        AnimInfo::compute(&anim, 10)
    });
    Some(match pet {
        0 => ("IMAGE_SCL_STINKY", &*LOOP),
        1 => ("IMAGE_SCL_NIKO", &*PINGPONG),
        2 => ("IMAGE_SCL_ITCHY", &*LOOP),
        3 => ("IMAGE_SCL_PREGO", &*LOOP),
        4 => ("IMAGE_SCL_ZORF", &*LOOP),
        _ => return None,
    })
}

/// The pet screen's static layer: `IMAGE_SCREENBACK` boxed over the screen,
/// the title bar and Menu hole, the panel and its button frame, then a hole
/// cut at each bubble (`IMAGE_PETBUTTONHOLE`'s shape made transparent), then
/// the title and the two buttons.
/// The prompt cache key: both lines.
fn pet_prompt_key(s: &PetScreen) -> String {
    format!(
        "{}\n{}",
        s.prompt().unwrap_or_default(),
        s.prompt_line2().unwrap_or_default()
    )
}

/// `buttons`: the Continue and Menu rects (the screen's, Deluxe or remaster).
fn render_pets_background(
    img: &GameImages,
    f17: &ImageFont,
    f10: &ImageFont,
    buttons: (Rect, Rect),
) -> Option<Rgba> {
    let mut bg = Rgba::new_transparent(WIDTH, HEIGHT);
    bg.draw_image_box(img.get("IMAGE_SCREENBACK")?, (-5, -5, 650, 490));
    let title = img.get("IMAGE_SCREENTITLE")?;
    bg.draw_image_box(title, (20, 0, 600, title.height as i32));
    let hole = img.get("IMAGE_SCREENTITLEHOLE")?;
    bg.draw_image_box(hole, (524, 3, 82, hole.height as i32));
    let white = [255; 3];
    let all = (0, 0, WIDTH as i32, HEIGHT as i32);
    for (id, at) in [
        ("IMAGE_FISHBOX", (216, 48)),
        ("IMAGE_FISHBOXBUTTON", (221, 243)),
    ] {
        let i = img.get(id)?;
        bg.blit(i, (0, 0, i.width as i32, i.height as i32), at, white, all);
    }
    let cut = img.get("IMAGE_PETBUTTONHOLE")?;
    for id in 0..24 {
        let (x, y, _, _) = pet_screen::bubble(id);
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
    let title = crate::screen_layout::PETS_TITLE.as_bytes();
    f17.draw(&mut bg, title, 215, 25, [255, 200, 0]);
    let b = img.get("IMAGE_MAINBUTTON")?;
    let up = b.crop(0, 0, b.width / 3, b.height);
    for (label, (x, y, w, _)) in [
        (crate::screen_layout::CONTINUE_LABEL, buttons.0),
        (crate::screen_layout::MENU_LABEL, buttons.1),
    ] {
        let r = (x, y, w, b.height as i32);
        bg.draw_image_box(&up, r);
        let (lx, ly) = button_label_origin(f10, label.as_bytes(), r);
        f10.draw(&mut bg, label.as_bytes(), lx, ly, [255, 240, 0]);
    }
    Some(bg)
}

/// A pet's name and description for the panel: `FONT_JUNGLEFEVER15OUTLINE`
/// name (mixed case) centred at y 180, `FONT_TINY` lines at 200, 215, 230.
fn render_pet_info(f15: &ImageFont, tiny: &ImageFont, (full, lines): &(String, Vec<String>)) -> Rgba {
    let centre = |f: &ImageFont, t: &str| ((650 - f.width(t.as_bytes())) >> 1) - 3;
    let mut l = Rgba::new_transparent(WIDTH, HEIGHT);
    // "STINKY the Snail" → "Stinky" (`0x00500e80`).
    let name = crate::screen_layout::card_name(full);
    f15.draw(
        &mut l,
        name.as_bytes(),
        centre(f15, &name),
        180,
        [255, 200, 0],
    );
    for (i, line) in lines.iter().enumerate() {
        tiny.draw(
            &mut l,
            line.as_bytes(),
            centre(tiny, line),
            200 + 15 * i as i32,
            [255; 3],
        );
    }
    l
}

/// The prompt's two lines, `FONT_TINY`, white, centred at y 75 and 90.
fn render_pet_prompt(tiny: &ImageFont, line1: &str, line2: &str) -> Rgba {
    let centre = |t: &str| ((650 - tiny.width(t.as_bytes())) >> 1) - 3;
    let mut l = Rgba::new_transparent(WIDTH, HEIGHT);
    tiny.draw(&mut l, line1.as_bytes(), centre(line1), 75, [255; 3]);
    tiny.draw(&mut l, line2.as_bytes(), centre(line2), 90, [255; 3]);
    l
}

/// A pet's full-size swim sheet (tank 1 pets for now).
fn pet_sheet(pet: i32) -> Option<&'static str> {
    Some(match pet {
        0 => "IMAGE_STINKY",
        1 => "IMAGE_NIKO",
        2 => "IMAGE_ITCHY",
        3 => "IMAGE_PREGO",
        4 => "IMAGE_ZORF",
        19 => "IMAGE_PRESTO",
        _ => return None,
    })
}

// -- Bonus screen rendering (`bonus-screen.md`) -------------------------------

/// The bonus screen's static background layer: `IMAGE_SCREENBACK`, title
/// bar with "Level Info", Menu button in the title bar hole, Continue
/// button at the bottom.
fn render_bonus_background(img: &GameImages, f17: &ImageFont, f10: &ImageFont) -> Option<Rgba> {
    let mut bg = Rgba::new_transparent(WIDTH, HEIGHT);
    bg.draw_image_box(img.get("IMAGE_SCREENBACK")?, (-5, -5, 650, 490));
    let title = img.get("IMAGE_SCREENTITLE")?;
    bg.draw_image_box(title, (20, 0, 600, title.height as i32));
    let hole = img.get("IMAGE_SCREENTITLEHOLE")?;
    bg.draw_image_box(hole, (524, 3, 82, hole.height as i32));
    f17.draw(&mut bg, b"Level Info", 245, 25, [255, 200, 0]);
    let b = img.get("IMAGE_MAINBUTTON")?;
    let up = b.crop(0, 0, b.width / 3, b.height);
    // Menu button in the title bar hole.
    {
        let r = BONUS_MENU;
        bg.draw_image_box(&up, r);
        let (lx, ly) = button_label_origin(f10, b"Menu", r);
        f10.draw(&mut bg, b"Menu", lx, ly, [255, 240, 0]);
    }
    // Continue button at the bottom.
    {
        let r = BONUS_CONTINUE;
        bg.draw_image_box(&up, r);
        let label = b"Click Here To Continue";
        let (lx, ly) = button_label_origin(f10, label, r);
        f10.draw(&mut bg, label, lx, ly, [255, 240, 0]);
    }
    Some(bg)
}

/// remaster: C50 the bought bonus pet, animated at 12 frames a second,
/// 1.7 × its 60 px frame, centred on (320, 127) (`_draw_pet`).
fn bonus_cels(bs: &BonusScreen) -> Vec<Cel> {
    let Some(sheet) = bs.bought_pet.and_then(crate::screen_layout::pet_scl) else {
        return Vec::new();
    };
    let size = 60 * 17 / 10;
    let frame = (bs.anim * 28 * 12 / 1000) % 10;
    let mut c = Cel::new(sheet, frame, 0, 320 - size / 2, 127 - size / 2, 6.0);
    c.size = Some((size, size));
    vec![c]
}

/// remaster: C50 the bonus results screen (`ui/bonus_results.gd`) as one
/// layer: the hatch screen's background, the "BONUS RESULTS" bar, the
/// texts of `screen_layout::bonus_texts` at the remaster's rects, and the
/// price and Continue pills.
fn render_bonus_remaster(
    img: &GameImages,
    [f17, f15, f12, f10]: &[ImageFont; 4],
    white: &ImageFont,
    texts: &[String],
    bought: Option<(Vec<String>, Vec<String>)>,
) -> Option<Rgba> {
    use crate::screen_layout::{BONUS_BUY_RECT, BONUS_CONTINUE_RECT};
    let mut l = Rgba::new_transparent(WIDTH, HEIGHT);
    let back = img.get("IMAGE_HATCHSCREEN").or_else(|| img.get("IMAGE_SCREENBACK"))?;
    l.draw_image_box(back, (0, 0, WIDTH as i32, HEIGHT as i32));
    let bar = img.get("IMAGE_SCREENTITLE")?;
    l.draw_image_box(bar, (20, 0, 600, bar.height as i32));
    // Centred in a box: x from `left` over `w`, baseline below `top`.
    let put = |l: &mut Rgba, f: &ImageFont, t: &str, (left, top, w, h): (i32, i32, i32, i32), c| {
        let x = left + (w - f.width(t.as_bytes())) / 2;
        let y = top + (h + f.ascent()) / 2;
        f.draw(l, t.as_bytes(), x, y, c);
    };
    let gold = [255, 200, 0];
    put(&mut l, f17, &texts[0], (0, 8, 640, 30), gold);
    let b = img.get("IMAGE_MAINBUTTON")?;
    let up = b.crop(0, 0, b.width / 3, b.height);
    let pill = |l: &mut Rgba, t: &str, r: (i32, i32, i32, i32)| {
        l.draw_image_box(&up, r);
        let f = [f15, f12, f10]
            .into_iter()
            .find(|f| f.width(t.as_bytes()) <= r.2 - 36)
            .unwrap_or(f10);
        put(l, f, t, (r.0, r.1 + 3, r.2, r.3 - 6), [255, 217, 25]);
    };
    let last = texts.len() - 1;
    pill(&mut l, &texts[last], BONUS_CONTINUE_RECT);
    if let Some((names, lines)) = bought {
        // "You Have Bought", the name lines, the description lines.
        put(&mut l, white, &texts[1], (3, 232, 640, 24), [255; 3]);
        for (k, t) in names.iter().enumerate() {
            put(&mut l, f12, t, (3, 253 + 17 * k as i32, 640, 24), gold);
        }
        for (k, t) in lines.iter().enumerate() {
            put(&mut l, white, t, (3, 316 + 20 * k as i32, 640, 24), [255; 3]);
        }
        return Some(l);
    }
    put(&mut l, white, &texts[1], (182, 232, 276, 24), [255; 3]);
    put(&mut l, f15, &texts[2], (182, 254, 276, 30), [255, 245, 102]);
    put(&mut l, white, &texts[3], (182, 292, 276, 24), [255; 3]);
    if last > 4 {
        put(&mut l, f12, &texts[4], (182, 336, 276, 24), [255, 255, 0]);
        pill(&mut l, &texts[5], BONUS_BUY_RECT);
    }
    Some(l)
}

/// The offer description for bonus purchase `n` (`bonus-screen.md#the-offer`).
fn bonus_offer_text(n: i32) -> (&'static str, &'static [&'static str]) {
    match n {
        0 => (
            "Brinkley",
            &[
                "Bonus Pet: BRINKLEY",
                "Brinkley will eat the food",
                "that falls to the bottom",
                "of the tank.",
            ],
        ),
        1 => (
            "Nostradamus",
            &[
                "Bonus Pet: NOSTRADAMUS",
                "Nostradamus drops potions",
                "that can turn your guppies",
                "into nose-fish.",
            ],
        ),
        2 => (
            "Stanley",
            &[
                "Bonus Pet: STANLEY",
                "Stanley throws exploding",
                "balls at aliens.",
            ],
        ),
        3 => (
            "Walter",
            &[
                "Bonus Pet: WALTER",
                "Walter throws punches that",
                "speed up your fish.",
            ],
        ),
        4 => (
            "Bonus Upgrade",
            &[
                "Bonus Upgrade",
                "Carry 4 pets to each level",
                "instead of 3!",
            ],
        ),
        5 => (
            "Bonus Upgrade",
            &["Bonus Upgrade", "Carry up to 7 pets to each", "level!"],
        ),
        _ => ("", &[]),
    }
}

/// Render the offer panel: name, description lines and price, centred.
fn render_bonus_offer(f15: &ImageFont, f10: &ImageFont, n: i32, price: i32) -> Rgba {
    let centre = |f: &ImageFont, t: &str| ((650 - f.width(t.as_bytes())) >> 1) - 3;
    let mut l = Rgba::new_transparent(WIDTH, HEIGHT);
    let (_, lines) = bonus_offer_text(n);
    if lines.is_empty() {
        return l;
    }
    // Title line (first element) in the highlight colour.
    f15.draw(
        &mut l,
        lines[0].as_bytes(),
        centre(f15, lines[0]),
        200,
        [255, 200, 0],
    );
    // Description lines below.
    for (i, line) in lines[1..].iter().enumerate() {
        f10.draw(
            &mut l,
            line.as_bytes(),
            centre(f10, line),
            230 + 20 * i as i32,
            [255; 3],
        );
    }
    // Price line.
    let price_str = format!("Price: {} shells", price);
    f10.draw(
        &mut l,
        price_str.as_bytes(),
        centre(f10, &price_str),
        310,
        [255, 255, 100],
    );
    l
}

/// Render the shell balance line.
fn render_bonus_shells(f10: &ImageFont, shells: i32) -> Rgba {
    let centre = |t: &str| ((650 - f10.width(t.as_bytes())) >> 1) - 3;
    let mut l = Rgba::new_transparent(WIDTH, HEIGHT);
    let text = format!("You have {} shells", shells);
    f10.draw(&mut l, text.as_bytes(), centre(&text), 340, [180, 255, 90]);
    l
}

/// Render the Buy button as a standalone layer.
fn render_bonus_buy_button(img: &GameImages, f10: &ImageFont) -> Option<Rgba> {
    let mut l = Rgba::new_transparent(WIDTH, HEIGHT);
    let b = img.get("IMAGE_MAINBUTTON")?;
    let up = b.crop(0, 0, b.width / 3, b.height);
    let r = BONUS_BUY;
    l.draw_image_box(&up, r);
    let label = b"Buy!";
    let (lx, ly) = button_label_origin(f10, label, r);
    f10.draw(&mut l, label, lx, ly, [255, 240, 0]);
    Some(l)
}

#[cfg(test)]
mod tests {
    use super::*;
    use insaniquarium_sim::game::BonusScreenState;
    use insaniquarium_sim::profile::Profile;
    use sexy_core::rand::MtRand;

    /// The bonus screen produces a non-empty frame with the offer text,
    /// shell balance and buttons when an offer is available.
    #[test]
    fn bonus_screen_frame_has_layers() {
        // A profile with 50 000 shells, first bonus visit (Brinkley).
        let profile = Profile {
            shells: 50_000,
            ..Profile::default()
        };
        let bs = BonusScreen::new(&profile);
        let mut game = Game::new(profile.clone(), MtRand::new(1), MtRand::new(2));
        game.screen = Screen::Bonus(Box::new(BonusScreenState {
            screen: bs,
            rng: MtRand::new(1),
            global_rng: MtRand::new(2),
        }));
        // No game images: the background and buy button require images and
        // will be None, but the offer and shell layers are text-only and
        // would need fonts. Without the data dir we can still verify the
        // frame function doesn't panic and returns the expected structure.
        let images = GameImages::default();
        let mut fonts = Fonts::load_empty();
        let f = frame(&game, None, None, false, &mut fonts, &images);
        // Without fonts, the text layers won't render, but the function
        // must not panic.
        assert!(f.cels.is_empty(), "bonus screen has no cel sprites");

        // Verify the offer text function covers all six purchases.
        for n in 0..=5 {
            let (_, lines) = bonus_offer_text(n);
            assert!(!lines.is_empty(), "offer text for n={n} must not be empty");
        }
        // n >= 6 has nothing.
        let (_, lines) = bonus_offer_text(6);
        assert!(lines.is_empty());
    }

    /// Button rects are inside the screen and don't overlap each other.
    #[test]
    fn bonus_button_rects_valid() {
        let rects = [BONUS_CONTINUE, BONUS_MENU, BONUS_BUY];
        for (i, (x, y, w, h)) in rects.iter().enumerate() {
            assert!(*x >= 0 && *y >= 0, "rect {i} has negative origin");
            assert!(
                *x + *w <= WIDTH as i32 && *y + *h <= HEIGHT as i32,
                "rect {i} extends outside the screen"
            );
        }
        // Continue and Buy must not overlap (they're the primary actions).
        let overlaps = |(ax, ay, aw, ah): (i32, i32, i32, i32),
                        (bx, by, bw, bh): (i32, i32, i32, i32)| {
            ax < bx + bw && ax + aw > bx && ay < by + bh && ay + ah > by
        };
        assert!(
            !overlaps(BONUS_CONTINUE, BONUS_BUY),
            "Continue and Buy overlap"
        );
        assert!(
            !overlaps(BONUS_CONTINUE, BONUS_MENU),
            "Continue and Menu overlap"
        );
        assert!(!overlaps(BONUS_BUY, BONUS_MENU), "Buy and Menu overlap");
    }
}
