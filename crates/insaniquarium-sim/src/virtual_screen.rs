//! The Virtual Tank screen (`virtual_view.gd`, spec §1.2, §3, §5): the
//! tank (a [`Board`] in Virtual Tank mode), its menubar and feed bar, the
//! store, the fish, pets and tank-setup screens and their dialogs, and the
//! bridge from board meals to the persistent [`VirtualTank`].
//!
//! Text entry (naming a fish when buying it, renaming it on the fish
//! screen) arrives as [`VtInput::Char`] / [`VtInput::Backspace`] /
//! [`VtInput::Enter`] events from the app, applied in order at the start of
//! a tick like every other input, so it is as deterministic as clicks.
//!
//! Flow: the tank screen runs the board each tick; STORE and FISH open
//! sub-screens that pause it (`VV 779`); BACK leaves (the app saves). The
//! day number comes from the app every tick; on a new day every fish is
//! reconciled (`VV 765–767`). Away time is not simulated (spec §2.3).
//!
//! The tank screen and its sub-screens other than the store follow Deluxe
//! (`docs/re/screens/virtual-tank-screens.md`): the bar acts on mouse-down
//! with BUTTONCLICK, the Feed button and food strip follow the diet census,
//! Fish Setup lays the fish out by purchase time and hides them off the
//! board, Add/Remove Pets is the Adventure pet screen, and Tank Setup's
//! checkboxes apply on Return.

use sexy_core::rand::MtRand;

use crate::board::Board;
use crate::fish::Fish;
use crate::guppycruncher::Guppycruncher;
use crate::pet_screen::{PetInput, PetScreen};
use crate::profile::{DELUXE_PET_COUNT, PET_COUNT, Profile};
use crate::sound::{Played, Sound};
use crate::starcatcher::Starcatcher;
use crate::virtual_tank::{
    AWAY_CLEAR_SECONDS, DropEvent, FEEDS_PER_DAY, GodotRng, HUNGER_UNSET, NAME_MAX, PET_LIMIT,
    RECONCILE_TICKS, Species, VirtualTank, VtFish, clean_name, is_name_char, max_pellets, shells_of_kind,
};
use crate::vt_store::{self, OfferKind, Stock, StoreText};

/// Feed-bar foods (options 1–7) enter at this y (`VV 309`: `max(top, 120)`),
/// sink this far a tick (`VM FOOD_FALL`) and are gone once they reach the
/// tank floor (`VM BOUNDS` bottom, `VV 793`).
pub const FOOD_TOP: f64 = 120.0;
pub const FOOD_FALL: f64 = 0.65;
pub const FOOD_FLOOR: f64 = 399.0;
/// A fish steering to its food moves this far a tick along each axis
/// (scaled by the unit vector, `VM step_feeding`), and eats it within
/// [`FOOD_REACH`] px.
pub const FOOD_STEER: (f64, f64) = (0.55, 0.45);
pub const FOOD_REACH: f64 = 24.0;
/// Shells fall to here and stay (`VV 795`).
pub const SHELL_FLOOR: f64 = 372.0;
/// Fish Setup's slots (`SimFishScreen`: 20 = the Bubbulator capacity).
pub const FISH_SLOTS: usize = 20;
/// Fish Setup's info/price cross-fade length (`+0x114`, 8 = info shown).
pub const INFO_FADE: i32 = 8;
/// Tank Setup's Sell refund for a backdrop (`0x519470`: fixed 10000).
pub const BACKDROP_REFUND: i32 = 10_000;
/// The attractor countdown Tank Setup's Return sets when it is off
/// (`board+0x2c0 = 3000`).
pub const ATTRACTOR_RESET: i32 = 3000;

/// Which screen of the Virtual Tank is up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VtView {
    Tank,
    Store,
    Fish,
    /// "Add/Remove Pets" (`VV _build_pets`, spec §5.6).
    Pets,
    /// "Tank Setup" (`VV _build_setup`, spec §5.6).
    Setup,
}

/// The menubar's six bays (`VV BAY_X`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VtButton {
    Store,
    Fish,
    Pets,
    Feed,
    /// Tank Setup.
    Tank,
    Back,
}

impl VtButton {
    pub const ALL: [VtButton; 6] = [
        VtButton::Store,
        VtButton::Fish,
        VtButton::Pets,
        VtButton::Feed,
        VtButton::Tank,
        VtButton::Back,
    ];

    pub fn label(self) -> &'static str {
        match self {
            VtButton::Store => "STORE",
            VtButton::Fish => "FISH",
            VtButton::Pets => "PETS",
            VtButton::Feed => "FEED",
            VtButton::Tank => "TANK",
            VtButton::Back => "BACK",
        }
    }

    /// Built yet? (All six are; whether one is enabled now is
    /// [`VirtualScreen::bar_enabled`].)
    pub fn enabled(self) -> bool {
        true
    }

    /// The bar's x for this button (`0x53e280`: rect (x, 2, 58, 60)).
    pub fn x(self) -> i32 {
        match self {
            VtButton::Store => 70,
            VtButton::Fish => 144,
            VtButton::Pets => 216,
            VtButton::Feed => 290,
            VtButton::Tank => 364,
            VtButton::Back => 438,
        }
    }

    /// Its `IMAGE_TROPHYBUTTONS` column (a static cel, row 0).
    pub fn icon_col(self) -> i32 {
        match self {
            VtButton::Store => 2,
            VtButton::Fish => 3,
            VtButton::Pets => 4,
            VtButton::Feed => 1,
            VtButton::Tank => 5,
            VtButton::Back => 0,
        }
    }
}

/// Modal dialogs over the Virtual Tank screens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VtDialog {
    /// "WELCOME TO VIRTUAL TANK!" (`VV 450–480`), on entering with no fish.
    Welcome,
    /// "Not Enough Shells" for a store slot.
    NotEnoughShells(usize),
    /// "Fishtank is Full".
    TankFull,
    /// "Confirm Purchase" for a store slot's upgrade or backdrop.
    ConfirmBuy(usize),
    /// "Name Your Fish" for a store slot's fish (Deluxe FishNamingDialog):
    /// the typed name is [`VirtualScreen::text`]; OK with a non-blank name
    /// buys, a blank one opens [`VtDialog::InvalidName`].
    NameFish(usize),
    /// Dialog 0xe over the naming dialog: the name was blank. OK goes back
    /// to the naming dialog it covers (the store's or Fish Setup's
    /// rename: both are FishNamingDialogs, `virtual-tank-store.md`
    /// "Buying", Naming OK `0x0054eec0`).
    InvalidName(Box<VtDialog>),
    /// Fish Setup's sell confirm for a fish id (dialog 0x24).
    SellFish(u32),
    /// Fish Setup's Rename: the modal FishNamingDialog on a fish id; the
    /// typed name is [`VirtualScreen::text`] (it opens on the current one).
    RenameFish(u32),
    /// Tank Setup's backdrop sell confirm (dialog 0x24, 10000 shells).
    SellBackdrop,
    /// A refusal (dialog 0xe).
    Refusal(Refusal),
}

/// Dialog 0xe's refusals.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Refusal {
    /// Tank Setup: the Bubbulator box without the Bubbulator.
    NoBubbulator,
    /// Tank Setup: the attractor box without the Alien Attractor.
    NoAttractor,
    /// Tank Setup: Sell with one backdrop owned.
    OnlyBackdrop,
}

impl VtDialog {
    /// Two buttons (OK/Cancel-style) or one.
    pub fn two_buttons(&self) -> bool {
        matches!(
            self,
            VtDialog::ConfirmBuy(_)
                | VtDialog::NameFish(_)
                | VtDialog::SellFish(_)
                | VtDialog::RenameFish(_)
                | VtDialog::SellBackdrop
        )
    }

    /// The dialog takes typed text.
    pub fn takes_text(&self) -> bool {
        matches!(self, VtDialog::NameFish(_) | VtDialog::RenameFish(_))
    }
}

/// Music a step asks for (`virtual-tank-screens.md#sounds-and-music-per-screen`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VtMusic {
    /// A setup screen opened: stop all, then (2, 0), the menu song.
    Menu,
    /// Back on the tank: the board music (`0x538940`), which in mode 5
    /// stops all music.
    Board,
}

/// Inputs, applied at the start of a tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VtInput {
    /// A press on the tank area (drops, pellets).
    Click {
        x: i32,
        y: i32,
    },
    Bar(VtButton),
    /// A feed-bar food option (0 feeder guppy, 1 star, 2 larva, 3 feeder
    /// carnivore).
    Feed(i32),
    FeedClose,
    /// A mouse-down on an enabled sub-screen button or bubble: plays
    /// BUTTONCLICK (`ButtonPress`); the action comes with the mouse-up.
    ButtonDown,
    /// The store slot under the mouse (for the shopkeeper's speech).
    StoreHover(Option<usize>),
    StoreBuy(usize),
    StoreBack,
    /// Fish screen: select slot i, the buttons.
    FishSelect(usize),
    FishHide,
    FishSell,
    FishHideAll,
    FishReturn,
    /// Fish screen: Rename opens the naming dialog on the selected fish.
    FishRename,
    /// Fish screen: the mouse entered (true) or left (false) Sell (the
    /// info/price cross-fade).
    FishSellHover(bool),
    /// Text entry: a typed character, Backspace, Enter (`text_submitted`).
    Char(char),
    Backspace,
    Enter,
    /// Pets screen: the pet bubble under the mouse (the info card), a
    /// click on pet `id`'s bubble, Return to Tank.
    PetHover(Option<i32>),
    PetToggle(i32),
    PetsReturn,
    /// Tank Setup: what the mouse is over (the help line), a click on
    /// checkbox `i` ([`SETUP_CHECKS`]), the buttons.
    SetupHover(Option<SetupSpot>),
    SetupCheck(usize),
    SetupScreensaver,
    SetupPrev,
    SetupSell,
    SetupNext,
    SetupReturn,
    /// The dialog's OK / Yes (first button) and Cancel / No.
    DialogOk,
    DialogCancel,
}

/// Tank Setup's five checkboxes (`VV SETUP_CHECKS`), in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SetupCheck {
    ShowNames,
    ShowBubbulator,
    AlienAttractor,
    AllowShellDrops,
    AlwaysShowHungry,
}

pub const SETUP_CHECKS: [SetupCheck; 5] = [
    SetupCheck::ShowNames,
    SetupCheck::ShowBubbulator,
    SetupCheck::AlienAttractor,
    SetupCheck::AllowShellDrops,
    SetupCheck::AlwaysShowHungry,
];

impl SetupCheck {
    /// The checkbox label (a short UI label, as the original's).
    pub fn label(self) -> &'static str {
        match self {
            SetupCheck::ShowNames => "Show Fish Names",
            SetupCheck::ShowBubbulator => "Show Bubbulator",
            SetupCheck::AlienAttractor => "Enable Alien Attractor",
            SetupCheck::AllowShellDrops => "Allow Fish To Drop Shells",
            SetupCheck::AlwaysShowHungry => "Always Show When Fish Are Hungry",
        }
    }

    /// Deluxe never greys a box: one for an upgrade not bought refuses
    /// when checked (`0x52b110`).
    pub fn enabled(self, _tank: &VirtualTank) -> bool {
        true
    }

    /// The upgrade a checked box needs, and the refusal without it.
    pub fn needs(self, tank: &VirtualTank) -> Option<Refusal> {
        match self {
            SetupCheck::ShowBubbulator if !tank.upgrades.bubbulator => Some(Refusal::NoBubbulator),
            SetupCheck::AlienAttractor if !tank.upgrades.alien_attractor => {
                Some(Refusal::NoAttractor)
            }
            _ => None,
        }
    }

    pub fn get(self, tank: &VirtualTank) -> bool {
        let s = &tank.settings;
        match self {
            SetupCheck::ShowNames => s.show_names,
            SetupCheck::ShowBubbulator => s.show_bubbulator,
            SetupCheck::AlienAttractor => s.alien_attractor,
            SetupCheck::AllowShellDrops => s.allow_shell_drops,
            SetupCheck::AlwaysShowHungry => s.always_show_hungry,
        }
    }

    fn set(self, tank: &mut VirtualTank, on: bool) {
        let s = &mut tank.settings;
        let v = match self {
            SetupCheck::ShowNames => &mut s.show_names,
            SetupCheck::ShowBubbulator => &mut s.show_bubbulator,
            SetupCheck::AlienAttractor => &mut s.alien_attractor,
            SetupCheck::AllowShellDrops => &mut s.allow_shell_drops,
            SetupCheck::AlwaysShowHungry => &mut s.always_show_hungry,
        };
        *v = on;
    }
}

/// What the mouse is over on Tank Setup (the app hit-tests).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SetupSpot {
    Check(usize),
    Screensaver,
    Prev,
    Sell,
    Next,
}

/// Which help line Tank Setup shows (`VV _setup_help`). The texts are the
/// original's and are not in this repo: the app reads them from the
/// install (`vt_text.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SetupHelp {
    /// Pointing at nothing.
    Welcome,
    /// A checkbox (greyed ones too).
    Check(SetupCheck),
    Screensaver,
    Sell,
    /// Prev or Next.
    Backdrop,
}

/// `VV _setup_help` for a pointer spot.
pub fn setup_help(spot: Option<SetupSpot>) -> SetupHelp {
    match spot {
        Some(SetupSpot::Check(i)) if i < SETUP_CHECKS.len() => SetupHelp::Check(SETUP_CHECKS[i]),
        Some(SetupSpot::Screensaver) => SetupHelp::Screensaver,
        Some(SetupSpot::Sell) => SetupHelp::Sell,
        Some(SetupSpot::Prev | SetupSpot::Next) => SetupHelp::Backdrop,
        _ => SetupHelp::Welcome,
    }
}

/// What the pets screen's info card shows (`VV _draw_pets`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PetCard {
    /// The hovered owned pet, else the first displayed one.
    Pet(i32),
    /// "Choose N more pet(s)" / "to display in your tank".
    Choose(usize),
    /// "Your tank is full of pets."
    Full,
}

/// What a step asks the game to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VtOut {
    Stay,
    /// BACK: to the main menu (the game saves first).
    Leave,
}

/// A dropped shell (falls) or a Guppycruncher's larva (rises).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VtDrop {
    pub x: f64,
    pub y: f64,
    pub shells: i32,
    pub larva: bool,
    pub age: i32,
    /// The coin kind (`0x004d53a0`, the shell's look); 0 for a larva.
    pub kind: i32,
}

/// A feed-bar food for options 1–7 (`VV _foods`, spec §3.3 path 3): not a
/// board object but a point that sinks on its own; the record of a fish
/// that eats `kind` steers to it and eats it (`VM step_feeding`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VtFood {
    pub x: f64,
    pub y: f64,
    /// 1 with the Food Upgrade, else 0 (fixed when dropped).
    pub nutrition: i32,
    /// The feed-bar option (1 = star, 2 = beetle, 3 = carnivore, 4–7).
    pub kind: i32,
}

/// A rising "+N" after collecting shells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Popup {
    pub x: i32,
    pub y: i32,
    pub shells: i32,
    pub age: i32,
    /// A refused purchase's reason, shown instead of "+N" (`VV
    /// _finish_buy`).
    pub reason: Option<&'static str>,
}

/// How long a "+N" shows (1.2 s at 28 ms, `VV` messages).
pub const POPUP_TICKS: i32 = 43;
/// The VT weapon level (`board+0x3e4 = 8`, `0x0053a4f0`).
pub const VT_WEAPON: i32 = 8;

/// A body's hunger after it eats a feed-strip food: the species' Adventure
/// gain (Starcatcher +900 cap 1300, Guppycruncher +1000 cap 1400, else
/// +700 cap 1000), then lifted to ≥ 300 (`0x004d6a30`). The port's
/// mechanism (Deluxe's chase-and-eat isn't modelled for these foods).
fn vt_food_hunger(sp: Species, h: i32) -> i32 {
    let (gain, cap) = match sp {
        Species::Starcatcher => (900, 1300),
        Species::Guppycruncher => (1000, 1400),
        _ => (700, 1000),
    };
    (h.max(-1000) + gain).min(cap).max(300)
}

#[derive(Debug, Clone)]
pub struct VirtualScreen {
    pub board: Board,
    /// The port's stream: bios, and the seeds below.
    pub rng: MtRand,
    /// The remaster's view stream `_rng` (Godot's generator): shell-drop
    /// baselines and the feed-bar x.
    pub vt_rng: GodotRng,
    /// Feed-bar foods 1–7 in the water.
    pub foods: Vec<VtFood>,
    pub day: i64,
    pub view: VtView,
    pub dialog: Option<VtDialog>,
    pub feed_bar: bool,
    pub drops: Vec<VtDrop>,
    pub popups: Vec<Popup>,
    /// The store stock while the store is open.
    pub stock: Option<Stock>,
    pub hover: Option<usize>,
    pub hover_ticks: i32,
    /// "Thanks for shopping" countdown (store `+0xba0`).
    pub thanks: i32,
    /// Fish Setup: the fish (record id) on each slot, by purchase time
    /// (`0x518cc0`); `None` = an empty, disabled slot.
    pub fish_slots: [Option<u32>; FISH_SLOTS],
    /// Fish Setup: the selected slot (none when it opens).
    pub selected: Option<usize>,
    /// Fish Setup's Sell cross-fade (`+0x118` hover, `+0x119` locked by a
    /// press, `+0x114` info alpha in eighths: 8 = info, 0 = price panel).
    pub sell_hover: bool,
    pub sell_lock: bool,
    pub info_fade: i32,
    /// Fish Setup: the slot icons' swim counter (`+0x12c`, one a widget
    /// update; the cel is `counter / 2 % 10`).
    pub fish_anim: u32,
    /// The stock day (Deluxe `app+0x748`): fixed for the whole run. The
    /// game sets it from the app's launch day, `max(real day, last day
    /// seen)` (`docs/re/screens/virtual-tank-store.md` "Stock day and
    /// seed"); it defaults to the entry day.
    pub store_day: i64,
    /// The specials' preset names (ids 0..=4), read from the install by
    /// the app; empty without it.
    pub special_names: [String; 5],
    /// Meryl's blink timer (store `+0x1cc`, counts down; app stream).
    pub blink: i32,
    /// Store updates since it opened: the item buttons' animation counter.
    pub store_ticks: u32,
    /// The unsold item button the mouse is in (its MouseEnter/Leave), and
    /// the selected one (`+0xbc`, a pending purchase).
    pub store_over: Option<usize>,
    pub store_selected: Option<usize>,
    /// Ticks shown (all views).
    pub ticks: u32,
    /// The text being typed (the name dialog or a rename), at most
    /// [`NAME_MAX`] characters.
    pub text: String,
    /// The profile's earned pets and its pet limit (`profile+0xb4`: 3, 4
    /// or 7; [`Self::set_pets`]).
    pub pets_owned: [bool; PET_COUNT],
    pub pet_limit: usize,
    /// Add/Remove Pets: the Adventure pet screen in mode 5, and which pets
    /// were in the tank when it opened (`+0x100 + id`).
    pub pet_screen: Option<PetScreen>,
    pub pet_initial: [bool; DELUXE_PET_COUNT],
    pet_inputs: Vec<PetInput>,
    /// Pets screen: the owned pet under the mouse.
    pub pet_hover: Option<i32>,
    /// Tank Setup: what the mouse is over.
    pub setup_hover: Option<SetupSpot>,
    /// Tank Setup: the five boxes (`+0xb4..+0xc4`), applied on Return.
    pub setup_boxes: [bool; 5],
    /// Music this step asks for (cleared each step).
    pub music: Option<VtMusic>,
    /// Persistent state changed: the app should save.
    pub dirty: bool,
    /// remaster: the hidden board and its pet layer exist (`VV _nb_ensure`
    /// made `_nb` and `_pet_view`). The remaster makes them lazily: on the
    /// first tank tick, a pellet or feeder drop with fish in the tank, or a
    /// combat. Until then no pet is drawn (e.g. behind the welcome dialog).
    pub twin_built: bool,
    /// The Unix time the app passed in (purchases, refunds, saves).
    pub now: i64,
    /// The tank was paused (a sub-screen or dialog) last tick.
    pub was_paused: bool,
    /// The breeder baby's name suffix (the exe's string `0x59910c`, which
    /// the app reads from the install; empty without it).
    pub baby_suffix: String,
}

impl VirtualScreen {
    /// Enter the Virtual Tank on `day` (`VV _ready`): reconcile every
    /// fish, build the board with each owned fish, and the welcome dialog
    /// when the tank is empty.
    pub fn new(tank: &mut VirtualTank, rng: MtRand, day: i64) -> Self {
        let now = tank.saved_at.max(day * 86_400);
        Self::new_at(tank, rng, day, now)
    }

    /// Enter the Virtual Tank on `day` at Unix time `now` (`0x0054cbf0` /
    /// Board::Load): reconcile every fish (hidden ones too), build the
    /// board with each shown fish, keep the transient objects only if the
    /// last save was at most 120 s ago (`0x005437b0`), and the welcome
    /// dialog when the tank is empty.
    pub fn new_at(tank: &mut VirtualTank, mut rng: MtRand, day: i64, now: i64) -> Self {
        tank.reconcile_all_at(day, now);
        let seed = rng.next_u31();
        let mut board = Board::new(MtRand::new(seed), MtRand::new(rng.next_u31()));
        board.virtual_mode = true;
        board.max_food = crate::virtual_tank::PELLETS_MIN as i32;
        // The Adventure waves never run; the Attractor has its own block.
        board.wave_kind = 0;
        board.wave_countdown = 1 << 30;
        // Weapon level 8 (`0x0053a4f0`).
        board.laser = VT_WEAPON;
        // The lights are the view's, not the twin board's: the board's own
        // stream starts with the fish spawns (`VV _nb_ensure`).
        for x in &mut board.light_x {
            *x = board.global_rng.next_range(640) as f32;
        }
        let mut s = VirtualScreen {
            board,
            rng,
            vt_rng: GodotRng::new(u64::from(seed)),
            foods: Vec::new(),
            day,
            view: VtView::Tank,
            dialog: tank.fish.is_empty().then_some(VtDialog::Welcome),
            feed_bar: false,
            drops: Vec::new(),
            popups: Vec::new(),
            stock: None,
            hover: None,
            hover_ticks: 0,
            thanks: 0,
            fish_slots: [None; FISH_SLOTS],
            selected: None,
            sell_hover: false,
            sell_lock: false,
            info_fade: INFO_FADE,
            fish_anim: 0,
            store_day: day,
            special_names: Default::default(),
            blink: 0,
            store_ticks: 0,
            store_over: None,
            store_selected: None,
            ticks: 0,
            text: String::new(),
            pets_owned: [false; PET_COUNT],
            pet_limit: PET_LIMIT,
            pet_screen: None,
            pet_initial: [false; DELUXE_PET_COUNT],
            pet_inputs: Vec::new(),
            pet_hover: None,
            setup_hover: None,
            setup_boxes: [false; 5],
            music: None,
            dirty: true,
            twin_built: false,
            now,
            was_paused: false,
            baby_suffix: String::new(),
        };
        // Hidden fish stay in the records only (Board::Sync adds objects
        // with `+0xf4` to the board, the rest to list `+0x104`).
        for f in tank.fish.iter().filter(|f| !f.hidden) {
            s.spawn(f);
        }
        s.load_vt_board(tank);
        // The 120-s away rule: transients survive only a short absence.
        let away = now - tank.saved_at;
        if tank.saved_at != 0 && (0..=AWAY_CLEAR_SECONDS).contains(&away) {
            let t = tank.transients.clone();
            s.drops = t
                .drops
                .iter()
                .map(|&(x, y, shells, kind, larva)| VtDrop {
                    x,
                    y,
                    shells,
                    larva,
                    age: 0,
                    kind,
                })
                .collect();
            s.board
                .vt_restore_feeders(&t.feeders, &t.feeder_carnivores);
        }
        tank.transients = Default::default();
        s
    }

    /// The board's VT fields from the record (`0x0053a4f0` and the saved
    /// counters); a first alien is picked when none is saved
    /// (`0x005394e0`).
    fn load_vt_board(&mut self, tank: &VirtualTank) {
        let vt = &mut self.board.vt;
        vt.bubbulator_counter = tank.bubbulator_counter;
        vt.alien_countdown = tank.alien_countdown;
        vt.alien_glow = tank.alien_effect;
        self.setup_board(tank);
        match tank.active_alien {
            Some(k) if crate::board::VT_ALIEN_KINDS.contains(&k) => {
                self.board.vt.alien_kind = k;
                self.board.vt_points();
            }
            _ => self.board.vt_pick_alien(),
        }
    }

    /// VT setup (`0x0053a4f0`), each tank tick: weapon 8, the pellet limit
    /// `clamp(guppies + breeders, 5, 9)` (feeder guppies count), the
    /// Bubbulator shown and the Attractor on only when owned, the backdrop.
    fn setup_board(&mut self, tank: &VirtualTank) {
        let b = &mut self.board;
        b.laser = VT_WEAPON;
        let n = b.guppies.len() + b.feeders.len() + b.breeders.len();
        b.max_food = max_pellets(n) as i32;
        b.vt.bubbulator = tank.upgrades.bubbulator && tank.settings.show_bubbulator;
        b.vt.attractor = tank.upgrades.alien_attractor && tank.settings.alien_attractor;
        b.vt.backdrop = tank.selected_backdrop + 1;
    }

    /// The board's VT counters back into the record (saved).
    fn store_vt_board(&self, tank: &mut VirtualTank) {
        let vt = &self.board.vt;
        tank.bubbulator_counter = vt.bubbulator_counter;
        tank.alien_countdown = vt.alien_countdown;
        tank.active_alien = Some(vt.alien_kind);
        tank.alien_effect = vt.alien_glow;
    }

    /// The transients as they stand, kept with the record for the next
    /// save, stamped now.
    fn store_transients(&self, tank: &mut VirtualTank) {
        let b = &self.board;
        tank.transients.drops = self
            .drops
            .iter()
            .map(|d| (d.x, d.y, d.shells, d.kind, d.larva))
            .collect();
        tank.transients.feeders = b.feeders.iter().map(|f| (f.widget_x, f.widget_y)).collect();
        tank.transients.feeder_carnivores = b
            .feeder_carnivores
            .iter()
            .map(|f| (f.widget_x, f.widget_y))
            .collect();
        tank.saved_at = self.now;
    }

    /// Bodies follow the records' shown flags: hidden fish leave the board
    /// (they stay in the record and keep reconciling), shown ones without
    /// a body get one.
    pub fn sync_bodies(&mut self, tank: &VirtualTank) {
        for f in &tank.fish {
            let has = self.body(f.id).is_some();
            if f.hidden && has {
                self.despawn(f.id);
            } else if !f.hidden && !has {
                self.spawn(f);
            }
        }
    }

    /// Unpause (`0x0053db80`): reconcile every fish, a new point B, and
    /// the bodies follow the hide flags.
    fn unpause(&mut self, tank: &mut VirtualTank) {
        tank.reconcile_all_at(self.day, self.now);
        self.board.vt_unpause();
        self.sync_bodies(tank);
    }

    /// How many foods of category `k` are in the water (`0x005397a0`):
    /// feeder guppies for 0, feed-strip foods of that kind otherwise.
    /// `static`: which objects the original counts per kind isn't pinned.
    pub fn food_present(&self, k: usize) -> i32 {
        if k == 0 {
            self.board.feeders.len() as i32
        } else {
            self.foods.iter().filter(|f| f.kind == k as i32).count() as i32
        }
    }

    /// The food categories short now (census A[k] > present B[k]).
    pub fn food_short(&self, tank: &VirtualTank) -> Vec<i32> {
        let a = tank.food_census();
        (0..8)
            .filter(|&k| a[k] > self.food_present(k))
            .map(|k| k as i32)
            .collect()
    }

    /// FEED (`0x005492b0`): nothing when no category is short; the strip
    /// when more than one category is needed; else each short one drops
    /// directly. A second press closes the strip.
    fn feed_press(&mut self, tank: &VirtualTank) {
        if self.feed_bar {
            self.feed_bar = false;
            return;
        }
        let short = self.food_short(tank);
        let needed = tank.food_census().iter().filter(|&&a| a > 0).count();
        if short.is_empty() {
            return;
        }
        if needed > 1 {
            self.feed_bar = true;
        } else {
            for k in short {
                self.drop_special(tank, k);
            }
        }
    }

    /// The hungry look of fish `id` (`0x004d6f30`): its body's hunger ≤
    /// 300, no colour fade running, and fewer than 3 meals today unless
    /// "always show hungry" is on. Draws the name in the hungry colour.
    pub fn hungry_look(&self, tank: &VirtualTank, id: u32) -> bool {
        tank.fish(id).is_some_and(|f| {
            f.hungry_look(self.board.vt_fading(id), tank.settings.always_show_hungry)
        })
    }

    /// Put a board body in the tank for record `f`, at its saved spot.
    fn spawn(&mut self, f: &VtFish) {
        let b = &mut self.board;
        let (x, y) = (f.x.clamp(0, 560), f.y.clamp(60, 380));
        match f.species {
            Species::Starcatcher | Species::Guppycruncher => {
                let (fx, fy) = (f64::from(x), f64::from(y));
                if f.species == Species::Starcatcher {
                    let mut s = Starcatcher::bought(&mut b.rng);
                    (s.x, s.y, s.splash, s.vt_id) = (fx, fy, 0, f.id);
                    (s.widget_x, s.widget_y) = (x, y);
                    if f.hunger != HUNGER_UNSET {
                        s.hunger = f.hunger;
                    }
                    b.starcatchers.push(s);
                } else {
                    let mut g = Guppycruncher::bought(&mut b.rng);
                    (g.x, g.y, g.splash, g.vt_id) = (fx, fy, 0, f.id);
                    (g.widget_x, g.widget_y) = (x, y);
                    if f.hunger != HUNGER_UNSET {
                        g.hunger = f.hunger;
                    }
                    b.guppycrunchers.push(g);
                }
            }
            sp => {
                // The species' bought spawner (`NT spawn_bought_*`): x and y
                // draws, the constructor, the splash-speed and damping-timer
                // draws; `VV _nb_ensure` then puts the twin on its record
                // with vy 0.
                let sx = b.rng.next_range(520) as i32 + 20;
                let sy = b.rng.next_range(265) as i32 + 105;
                let mut fish = match sp {
                    Species::Carnivore => Fish::new_carnivore(sx, sy, &mut b.rng),
                    Species::Ultravore => Fish::new_ultravore(sx, sy, &mut b.rng),
                    Species::Breeder => Fish::new_breeder(sx, sy, &mut b.rng),
                    Species::Beetlemuncher => Fish::new_beetlemuncher(sx, sy, &mut b.rng),
                    // Guppies, and the virtual-only species on placeholder
                    // guppy bodies (spec §3.9).
                    _ => Fish::new(sx, sy, &mut b.rng),
                };
                b.rng.next_range(5);
                fish.vy_damp_timer = b.rng.next_range(10) as i32 + 45;
                (fish.x, fish.y, fish.vy) = (f64::from(x), f64::from(y), 0.0);
                (fish.widget_x, fish.widget_y) = (x, y);
                fish.vt_id = f.id;
                fish.announces = false;
                // An owned fish (`+0xac >= 0`): never starves, never prey.
                fish.state_ac = 0;
                if f.hunger != HUNGER_UNSET {
                    fish.hunger = f.hunger;
                }
                if sp.grows() {
                    fish.stage = if sp == Species::Guppy {
                        f.stage.clamp(0, 4)
                    } else {
                        f.stage.clamp(0, 2)
                    };
                }
                match sp {
                    Species::Carnivore => b.carnivores.push(fish),
                    Species::Ultravore => b.ultravores.push(fish),
                    Species::Breeder => b.breeders.push(fish),
                    Species::Beetlemuncher => b.beetlemunchers.push(fish),
                    _ => b.guppies.push(fish),
                }
            }
        }
    }

    /// Rebuild the twin board's bodies on a board stream seeded `seed` (the
    /// remaster seeds `_nb` with `randi()`, `VV 1068`; its tests fix that
    /// with `seed(82)`): every record's body, then the displayed pets.
    pub fn reseed_twin(&mut self, tank: &VirtualTank, seed: u32) {
        self.twin_built = true;
        let b = &mut self.board;
        b.rng = MtRand::new(seed);
        for l in [
            &mut b.guppies,
            &mut b.carnivores,
            &mut b.ultravores,
            &mut b.breeders,
            &mut b.beetlemunchers,
            &mut b.feeders,
            &mut b.feeder_carnivores,
        ] {
            l.clear();
        }
        b.starcatchers.clear();
        b.guppycrunchers.clear();
        for f in tank.fish.iter().filter(|f| !f.hidden) {
            self.spawn(f);
        }
        self.respawn_pets(tank);
    }

    /// The profile's pets and its pet limit (`profile+0xb4`, the Adventure
    /// `pet_slots`: 3, then 4 and 7 from the bonus store); puts the
    /// displayed, owned pets in the tank. The game calls this on entering.
    pub fn set_pets(&mut self, tank: &VirtualTank, owned: [bool; PET_COUNT], limit: usize) {
        self.pets_owned = owned;
        self.pet_limit = limit;
        self.respawn_pets(tank);
    }

    /// The pet layer is shown (`VV _pet_view.visible`): it exists once the
    /// hidden board does ([`Self::twin_built`]) and is visible on the tank
    /// view only (`VV _show_screen`, `_nb_ensure`, `_tick`).
    pub fn pet_layer_visible(&self) -> bool {
        self.twin_built && self.view == VtView::Tank
    }

    fn respawn_pets(&mut self, tank: &VirtualTank) {
        let ids: Vec<i32> = tank
            .pets
            .iter()
            .copied()
            .filter(|&id| self.owns_pet(id))
            .collect();
        self.board.vt_set_pets(&ids);
    }

    /// Pet `id` is owned and a Deluxe VT pet (0..23: the remaster's tank-6
    /// pets 24..28 are not VT pets).
    pub fn owns_pet(&self, id: i32) -> bool {
        usize::try_from(id)
            .ok()
            .filter(|&i| i < DELUXE_PET_COUNT)
            .and_then(|i| self.pets_owned.get(i))
            .copied()
            .unwrap_or(false)
    }

    /// The pets screen's info card: the pet screen's shown pet, else the
    /// prompt (how many more may be chosen) or nothing.
    pub fn pet_card(&self, _tank: &VirtualTank) -> PetCard {
        let Some(p) = &self.pet_screen else {
            return PetCard::Full;
        };
        if p.card() >= 0 {
            return PetCard::Pet(p.card());
        }
        match p.max - p.count {
            n if n > 0 => PetCard::Choose(n as usize),
            _ => PetCard::Full,
        }
    }

    /// Open Add/Remove Pets (`0x54c2d0`, ctor `0x527820` in mode 5): every
    /// owned pet already in the tank is pre-selected (the last one walked
    /// is shown); the limit is `min(profile+0xb4, owned)`, with no cap of 4.
    fn open_pets(&mut self, tank: &VirtualTank) {
        let mut owned = [false; PET_COUNT];
        for (id, o) in owned.iter_mut().enumerate().take(DELUXE_PET_COUNT) {
            *o = self.pets_owned[id];
        }
        let owned_n = owned.iter().filter(|&&o| o).count();
        let mut ps = PetScreen {
            owned,
            chosen: [false; PET_COUNT],
            ticks: 0,
            count: 0,
            shown: -1,
            fallback: -1,
            max: self.pet_limit.min(owned_n) as i32,
            fade: 0,
            confirm_open: false,
            remaster: false,
            order: Vec::new(),
            hover: -1,
            warned: false,
            warn_line1: false,
            warn_line2: false,
        };
        self.pet_initial = [false; DELUXE_PET_COUNT];
        for &id in &tank.pets {
            if self.owns_pet(id) && !ps.chosen[id as usize] {
                ps.chosen[id as usize] = true;
                ps.count += 1;
                ps.shown = id;
                ps.fallback = id;
                self.pet_initial[id as usize] = true;
            }
        }
        self.pet_screen = Some(ps);
        self.pet_inputs.clear();
        self.pet_hover = None;
    }

    /// Add/Remove Pets' Return (`0x5289f0` in mode 5): newly chosen pets
    /// go in, newly un-chosen ones come out; no "select more" dialog.
    fn close_pets(&mut self, tank: &mut VirtualTank) {
        let Some(ps) = self.pet_screen.take() else {
            return;
        };
        let chosen = |id: usize| ps.chosen[id];
        let mut pets: Vec<i32> = tank
            .pets
            .iter()
            .copied()
            .filter(|&id| !self.owns_pet(id) || chosen(id as usize))
            .collect();
        for id in 0..DELUXE_PET_COUNT {
            if chosen(id) && !self.pet_initial[id] {
                pets.push(id as i32);
            }
        }
        if pets != tank.pets {
            tank.pets = pets;
            // Deviation: the board's pets are rebuilt as a whole, so the
            // ones that stay are placed afresh (Deluxe adds and removes
            // only the changed ones).
            self.respawn_pets(tank);
            self.dirty = true;
        }
    }

    /// Whether a bar button is enabled (`0x53a4f0`): FEED with any food
    /// census entry, FISH with any fish, PETS with any VT pet owned
    /// (`profile+0x18 > 0`, read here as "owns a pet": not traced).
    pub fn bar_enabled(&self, b: VtButton, tank: &VirtualTank) -> bool {
        match b {
            VtButton::Feed => tank.food_census().iter().any(|&n| n > 0),
            VtButton::Fish => !tank.fish.is_empty(),
            VtButton::Pets => (0..DELUXE_PET_COUNT as i32).any(|id| self.owns_pet(id)),
            _ => true,
        }
    }

    /// The food strip's cells: one per diet category with any fish
    /// (`FoodDialog`, `+0x160 + 24·k`), in category order.
    pub fn feed_cells(&self, tank: &VirtualTank) -> Vec<i32> {
        let a = tank.food_census();
        (0..8).filter(|&k| a[k as usize] > 0).collect()
    }

    /// Tank Setup's help line for the current pointer spot.
    pub fn setup_help(&self) -> SetupHelp {
        setup_help(self.setup_hover)
    }

    /// Text entry into [`Self::text`] (Deluxe's edit box: at most
    /// [`NAME_MAX`] printable ASCII characters; the app also stops at
    /// [`vt_store::NAME_MAX_PX`]).
    fn type_text(&mut self, i: VtInput) {
        match i {
            VtInput::Char(c) if is_name_char(c) && self.text.chars().count() < NAME_MAX => {
                self.text.push(c);
            }
            VtInput::Backspace => {
                self.text.pop();
            }
            _ => {}
        }
    }

    /// Take record `id`'s body off the board.
    fn despawn(&mut self, id: u32) {
        let b = &mut self.board;
        for l in [
            &mut b.guppies,
            &mut b.carnivores,
            &mut b.ultravores,
            &mut b.breeders,
            &mut b.beetlemunchers,
        ] {
            l.retain(|f| f.vt_id != id);
        }
        b.starcatchers.retain(|s| s.vt_id != id);
        b.guppycrunchers.retain(|g| g.vt_id != id);
    }

    /// The board body of record `id`: top-left and whether it faces right.
    pub fn body(&self, id: u32) -> Option<(i32, i32)> {
        let b = &self.board;
        b.guppies
            .iter()
            .chain(&b.carnivores)
            .chain(&b.ultravores)
            .chain(&b.breeders)
            .chain(&b.beetlemunchers)
            .find(|f| f.vt_id == id)
            .map(|f| (f.widget_x, f.widget_y))
            .or_else(|| {
                b.starcatchers
                    .iter()
                    .find(|s| s.vt_id == id)
                    .map(|s| (s.widget_x, s.widget_y))
            })
            .or_else(|| {
                b.guppycrunchers
                    .iter()
                    .find(|g| g.vt_id == id)
                    .map(|g| (g.widget_x, g.widget_y))
            })
    }

    fn sound(&mut self, s: Sound) {
        self.board.sounds.push(Played::from(s));
    }

    /// One tick. `shells` is the profile's shell count (shared with
    /// Adventure). The Unix time stays as last set ([`Self::step_at`]).
    pub fn step(
        &mut self,
        tank: &mut VirtualTank,
        shells: &mut i32,
        inputs: &[VtInput],
        day: i64,
    ) -> VtOut {
        let now = self.now;
        self.step_at(tank, shells, inputs, day, now)
    }

    /// One tick at local day `day` and Unix time `now`.
    pub fn step_at(
        &mut self,
        tank: &mut VirtualTank,
        shells: &mut i32,
        inputs: &[VtInput],
        day: i64,
        now: i64,
    ) -> VtOut {
        // Clears last tick's sounds.
        self.board.apply_inputs(&[]);
        self.music = None;
        self.ticks += 1;
        self.now = now;
        if day != self.day {
            // The fish reconcile on their own cadence (every 2048 board
            // ticks, on unpause, at each meal), not at midnight.
            self.day = day;
            // The stock day doesn't follow (it is fixed for the run).
            self.dirty = true;
        }
        let mut out = VtOut::Stay;
        for &i in inputs {
            if self.input(tank, shells, i) == VtOut::Leave {
                out = VtOut::Leave;
            }
        }
        if out == VtOut::Leave {
            self.store_vt_board(tank);
            self.store_transients(tank);
            self.dirty = true;
            return out;
        }
        if self.view == VtView::Store {
            self.store_update();
        }
        match self.view {
            // The screen drives the slot icons' counter and the Sell
            // cross-fade while the board is paused (`0x529cc0` Update).
            VtView::Fish => {
                self.fish_anim += 1;
                if self.sell_hover {
                    self.info_fade = (self.info_fade - 1).max(0);
                } else {
                    self.info_fade = (self.info_fade + 1).min(INFO_FADE);
                }
            }
            VtView::Pets => {
                let inputs = std::mem::take(&mut self.pet_inputs);
                if let Some(ps) = &mut self.pet_screen {
                    // Enter/Leave/Toggle never touch the profile.
                    ps.step(&inputs, &mut Profile::default());
                }
            }
            _ => {}
        }
        // Floating messages age on every screen (`VV _process`).
        self.popups.retain_mut(|p| {
            p.age += 1;
            p.age < POPUP_TICKS
        });
        // Sub-screens and dialogs pause the tank (`VV 779`).
        let paused = self.view != VtView::Tank || self.dialog.is_some();
        if self.was_paused && !paused {
            self.unpause(tank);
        }
        self.was_paused = paused;
        if paused {
            return out;
        }
        // `VV _nb_step` → `_nb_ensure` every tank tick.
        self.twin_built = true;
        // Every 2048 board ticks every fish reconciles, hidden ones too.
        if self.board.tick.is_multiple_of(RECONCILE_TICKS) {
            tank.reconcile_all_at(self.day, self.now);
        }
        self.setup_board(tank);
        self.board.update();
        // Meals → the records: credited up to 3 a day; growth by the food
        // level (2 with the Food Upgrade).
        let level = tank.food_level();
        for id in std::mem::take(&mut self.board.vt_meals) {
            let Some(f) = tank.fish_mut(id) else { continue };
            if let Some(meal) = f.feed(self.day, level) {
                self.dirty = true;
                let stage = f.stage;
                self.meal_effects(id, stage, meal);
            }
        }
        // The records follow their bodies: position, facing and animation
        // column, and hunger (saved).
        for f in &mut tank.fish {
            if let Some((x, y)) = body_of(&self.board, f.id) {
                (f.x, f.y) = (x, y);
            }
            if let Some((vx, frame)) = motion_of(&self.board, f.id) {
                (f.vx, f.frame) = (vx, frame);
            }
            if let Some(h) = self.board.vt_hunger(f.id) {
                f.hunger = h;
            }
        }
        // Timed drops stop while an alien is in (slot 81).
        if !self.board.aliens_in() && self.board.bilaterus.is_empty() {
            let events = tank.tick_drops(&mut self.board.global_rng);
            for e in events {
                self.drop_event(tank, e);
            }
        }
        // Coins the board made (an alien's diamond) become shells.
        for c in std::mem::take(&mut self.board.coins) {
            let v = shells_of_kind(c.kind) * c.multiplier.max(1);
            if v > 0 {
                self.drops.push(VtDrop {
                    x: f64::from(c.widget_x),
                    y: f64::from(c.widget_y),
                    shells: v,
                    larva: false,
                    age: 0,
                    kind: c.kind,
                });
            }
        }
        // Feed-bar foods sink (`VM step` 433–434), fish steer to them and
        // eat (`VM step_feeding`), and those on the floor are gone (`VV
        // 793`).
        for fd in &mut self.foods {
            fd.y = (fd.y + FOOD_FALL).min(FOOD_FLOOR);
        }
        self.step_feeding(tank);
        self.foods.retain(|fd| fd.y < FOOD_FLOOR);
        // Shells fall 0.8 px a tick to y 372 and stay; larvæ rise 1 px a
        // tick and vanish above y 64 (`VV 788–800`).
        self.drops.retain_mut(|d| {
            d.age += 1;
            if d.larva {
                d.y -= 1.0;
                d.x = d.x.min(530.0);
                d.y > 64.0
            } else {
                d.y = (d.y + 0.8).min(SHELL_FLOOR);
                true
            }
        });
        self.store_vt_board(tank);
        self.store_transients(tank);
        out
    }

    /// What a credited meal does to the body: a new stage (GROW, pulse) or
    /// the crown (CROWNED, `0x115`).
    fn meal_effects(&mut self, id: u32, stage: i32, meal: crate::virtual_tank::Meal) {
        if meal.grew {
            self.grow_body(id, stage);
            self.sound(Sound::Grow);
        }
        if meal.crowned {
            self.grow_body(id, stage);
            self.sound(Sound::Crowned);
        }
    }

    /// A drop timer's event: a shell or larva; a breeder's birth (its VT
    /// baby while it has none and the tank has room, else a feeder baby
    /// when feeder guppies are short); the Gekko special's food.
    fn drop_event(&mut self, tank: &mut VirtualTank, e: DropEvent) {
        if e.breed {
            let stage = tank.fish(e.id).map_or(0, |f| f.stage);
            if let Some(b) = tank.breeder_baby(
                e.id,
                self.day,
                self.now,
                &self.baby_suffix,
                &mut self.board.global_rng,
            ) {
                if let Some(f) = tank.fish(b).cloned() {
                    self.spawn(&f);
                }
                self.sound(Sound::Baby);
                self.dirty = true;
            } else if stage >= 2 && tank.food_census()[0] > self.food_present(0) {
                self.board.vt_add_feeder_baby(e.x, e.y);
            }
            return;
        }
        if e.food {
            // The kinds the census needs (index 0 included: `board+0x150`
            // is taken as 0), one picked with a global draw.
            let short = self.food_short(tank);
            if !short.is_empty() {
                let k = self.board.global_rng.next_u31() as usize % short.len();
                self.spawn_food(tank, short[k]);
            }
            return;
        }
        self.drops.push(VtDrop {
            x: f64::from(e.x),
            y: f64::from(e.y),
            shells: e.shells,
            larva: e.larva,
            age: 0,
            kind: e.kind,
        });
    }

    /// The feed-strip foods (categories 1–7; the port's mechanism, kept:
    /// the Deluxe spawners `0x00544630`/`0x00544720`/`0x00543570` and how
    /// each species chases its food are not specified): every shown record
    /// with meals left today and a food of its category in the water moves
    /// toward the nearest one (0.55 / 0.45 px along the unit vector), and
    /// eats it when it was within 24 px. The eat lifts the body's hunger
    /// (≥ 300, `0x004d6a30`), credits the meal (growth by the food level),
    /// and a Starcatcher counts the star (every third: 5 shells at its
    /// body + (5, −12), `0x004d8e70`). A food nobody accepts sinks on.
    fn step_feeding(&mut self, tank: &mut VirtualTank) {
        for k in 0..tank.fish.len() {
            if self.foods.is_empty() {
                break;
            }
            let f = &tank.fish[k];
            if f.hidden || f.feeds_today >= FEEDS_PER_DAY {
                continue;
            }
            let (id, kind, half) = (f.id, f.food_option(), f64::from(f.species.half_size()));
            let Some((bx, by)) = self.body_pos(id) else {
                continue;
            };
            let (cx, cy) = (bx + half, by + half);
            let mut target = None;
            let mut best = f64::INFINITY;
            for (i, fd) in self.foods.iter().enumerate() {
                if fd.kind != kind {
                    continue;
                }
                let d2 = (fd.x - cx).powi(2) + (fd.y - cy).powi(2);
                if d2 < best {
                    (best, target) = (d2, Some(i));
                }
            }
            let Some(t) = target else { continue };
            let fd = self.foods[t];
            let dist = best.sqrt().max(1.0);
            let (nx, ny) = (
                bx + (fd.x - cx) / dist * FOOD_STEER.0,
                by + (fd.y - cy) / dist * FOOD_STEER.1,
            );
            self.set_body_pos(id, nx, ny);
            let f = &mut tank.fish[k];
            (f.x, f.y) = (nx as i32, ny as i32);
            if best > FOOD_REACH * FOOD_REACH {
                continue;
            }
            let meal = f.feed(self.day, fd.nutrition);
            let stage = f.stage;
            self.foods.remove(t);
            self.dirty = true;
            if let Some(h) = self.board.vt_hunger(id) {
                self.board.vt_set_hunger(id, vt_food_hunger(f.species, h));
            }
            if f.species == Species::Starcatcher
                && fd.kind == 1
                && let Some(e) = tank.star_eaten(id)
            {
                self.drop_event(tank, e);
            }
            if let Some(meal) = meal {
                self.meal_effects(id, stage, meal);
            }
        }
    }

    /// Record `id`'s body top-left, unrounded.
    fn body_pos(&self, id: u32) -> Option<(f64, f64)> {
        let b = &self.board;
        b.guppies
            .iter()
            .chain(&b.carnivores)
            .chain(&b.ultravores)
            .chain(&b.breeders)
            .chain(&b.beetlemunchers)
            .find(|f| f.vt_id == id)
            .map(|f| (f.x, f.y))
            .or_else(|| {
                b.starcatchers
                    .iter()
                    .find(|s| s.vt_id == id)
                    .map(|s| (s.x, s.y))
            })
            .or_else(|| {
                b.guppycrunchers
                    .iter()
                    .find(|g| g.vt_id == id)
                    .map(|g| (g.x, g.y))
            })
    }

    /// Move record `id`'s body to top-left `(x, y)` (`VV _nb_step`'s
    /// `fedmove` teleport; the drawn position is the integer part).
    fn set_body_pos(&mut self, id: u32, x: f64, y: f64) {
        let (wx, wy) = (x as i32, y as i32);
        let b = &mut self.board;
        if let Some(f) = b
            .guppies
            .iter_mut()
            .chain(&mut b.carnivores)
            .chain(&mut b.ultravores)
            .chain(&mut b.breeders)
            .chain(&mut b.beetlemunchers)
            .find(|f| f.vt_id == id)
        {
            (f.x, f.y, f.widget_x, f.widget_y) = (x, y, wx, wy);
        } else if let Some(s) = b.starcatchers.iter_mut().find(|s| s.vt_id == id) {
            (s.x, s.y, s.widget_x, s.widget_y) = (x, y, wx, wy);
        } else if let Some(g) = b.guppycrunchers.iter_mut().find(|g| g.vt_id == id) {
            (g.x, g.y, g.widget_x, g.widget_y) = (x, y, wx, wy);
        }
    }

    /// Set record `id`'s body to `stage` (0..2, or 4 crowned), with the
    /// grow pulse.
    fn grow_body(&mut self, id: u32, stage: i32) {
        let b = &mut self.board;
        if let Some(f) = b
            .guppies
            .iter_mut()
            .chain(&mut b.breeders)
            .find(|f| f.vt_id == id)
        {
            f.stage = if stage == 4 { 4 } else { stage.clamp(0, 2) };
            f.pulse_timer = 10;
        }
    }

    /// `Generate(0)` on the stock day, with the specials' preset names.
    fn stock_for(&self, tank: &VirtualTank) -> Stock {
        let mut s = vt_store::build(
            self.store_day,
            tank.store_seed,
            &tank.upgrades,
            &tank.owned_backdrops,
            &tank.owned_specials(),
        );
        s.name_specials(&self.special_names);
        s
    }

    /// Was store slot `slot` sold on the stock day?
    pub fn store_sold(&self, tank: &VirtualTank, slot: usize) -> bool {
        tank.sold(self.store_day, slot)
    }

    /// `App::ShowStore` + the store ctor (`0x0052b2d0`): Meryl's first
    /// blink delay is one app-stream draw; then the stock.
    fn open_store(&mut self, tank: &VirtualTank) {
        self.view = VtView::Store;
        self.blink = self.board.rng.next_range(150) as i32 + 100;
        self.stock = Some(self.stock_for(tank));
        self.hover = None;
        self.hover_ticks = 0;
        self.thanks = 0;
        self.store_ticks = 0;
        self.store_over = None;
        self.store_selected = None;
    }

    /// The store's Update (slot 22, `0x0051a1b0`), once a tick while it is
    /// open (dialogs included): Meryl's blink, the hover age, the thanks.
    fn store_update(&mut self) {
        self.blink -= 1;
        if self.blink <= 0 {
            let r = self.board.rng.next_u31();
            self.blink = if r.is_multiple_of(7) {
                self.board.rng.next_range(15) as i32 + 15
            } else {
                self.board.rng.next_range(150) as i32 + 100
            };
        }
        self.store_ticks += 1;
        self.hover_ticks += 1;
        if self.thanks != 0 {
            if self.hover.is_some() {
                self.thanks = 0;
            } else {
                self.thanks -= 1;
            }
        }
    }

    /// A mouse move in the store onto slot `p` (sold or not; `None` off
    /// the slots): the item buttons' MouseEnter/Leave and the store's own
    /// MouseMove (slot 52, `0x0051a120`). Sold buttons are mouse-invisible,
    /// so the store itself gets the move over them.
    fn store_mouse(&mut self, tank: &VirtualTank, p: Option<usize>) {
        let visible = p.filter(|&s| !self.store_sold(tank, s));
        if visible != self.store_over {
            if self.store_over.is_some() {
                self.hover = None;
            }
            if let Some(s) = visible {
                self.hover = Some(s);
                self.hover_ticks = 0;
            }
            self.store_over = visible;
        }
        if visible.is_none() {
            // Store slot 50: entering the store clears a stuck selection.
            self.store_selected = None;
            if self.thanks > 0 {
                self.thanks = (self.thanks - vt_store::THANKS_MOVE_CUT).max(0);
                self.hover = None;
            } else {
                self.hover = p;
            }
        }
    }

    /// A modal dialog over the store takes the mouse: the button under it
    /// gets its MouseLeave.
    fn store_dialog(&mut self, d: VtDialog) {
        if self.store_over.take().is_some() {
            self.hover = None;
        }
        self.dialog = Some(d);
    }

    fn input(&mut self, tank: &mut VirtualTank, shells: &mut i32, i: VtInput) -> VtOut {
        if let Some(d) = self.dialog.clone() {
            let naming = d.takes_text();
            match i {
                VtInput::Char(_) | VtInput::Backspace if naming => self.type_text(i),
                VtInput::DialogOk | VtInput::Enter if naming || i == VtInput::DialogOk => {
                    self.dialog = None;
                    match d {
                        VtDialog::ConfirmBuy(slot) => self.buy(tank, shells, slot, None),
                        VtDialog::NameFish(slot) => {
                            // Naming OK (`0x0054eec0`): a blank name is
                            // refused and the naming dialog stays; no
                            // default names.
                            match clean_name(&self.text) {
                                Some(name) => {
                                    self.buy(tank, shells, slot, Some(name));
                                    self.text.clear();
                                }
                                None => {
                                    self.dialog = Some(VtDialog::InvalidName(Box::new(d.clone())));
                                }
                            }
                        }
                        VtDialog::SellFish(id) => self.sell_fish(tank, shells, id),
                        VtDialog::RenameFish(id) => {
                            // The same FishNamingDialog and OK as buying
                            // (`0x0054eec0`): a non-blank name (trimmed) is
                            // kept; a blank one is refused (dialog 0xe).
                            match clean_name(&self.text) {
                                Some(name) => {
                                    if let Some(f) = tank.fish_mut(id) {
                                        f.name = name;
                                        self.dirty = true;
                                    }
                                    self.text.clear();
                                }
                                None => {
                                    self.dialog = Some(VtDialog::InvalidName(Box::new(d.clone())));
                                }
                            }
                        }
                        VtDialog::InvalidName(back) => self.dialog = Some(*back),
                        VtDialog::SellBackdrop => self.sell_backdrop(tank, shells),
                        _ => {}
                    }
                }
                VtInput::DialogCancel if matches!(d, VtDialog::InvalidName(_)) => {
                    // A one-button dialog: Escape acts as its OK.
                    if let VtDialog::InvalidName(back) = d {
                        self.dialog = Some(*back);
                    }
                }
                VtInput::DialogCancel => {
                    // The store button stays selected (store slot 50
                    // clears it).
                    self.dialog = None;
                    self.text.clear();
                    if matches!(d, VtDialog::SellFish(_)) {
                        self.end_sell_fade();
                    }
                }
                _ => {}
            }
            return VtOut::Stay;
        }
        match (self.view, i) {
            (VtView::Tank, VtInput::Bar(b)) => {
                if !self.bar_enabled(b, tank) {
                    return VtOut::Stay;
                }
                // Board::ButtonPress acts on mouse-down and clicks.
                self.sound(Sound::ButtonClick);
                match b {
                    VtButton::Store => {
                        // The store ctor: stop all, then song (2, 0)
                        // (`virtual-tank-store.md` "Layout and drawing").
                        self.feed_bar = false;
                        self.music = Some(VtMusic::Menu);
                        self.open_store(tank);
                    }
                    VtButton::Fish => self.open_fish(tank),
                    VtButton::Feed => self.feed_press(tank),
                    VtButton::Back => return VtOut::Leave,
                    VtButton::Pets => {
                        self.feed_bar = false;
                        self.view = VtView::Pets;
                        self.music = Some(VtMusic::Menu);
                        self.open_pets(tank);
                    }
                    VtButton::Tank => {
                        self.feed_bar = false;
                        self.view = VtView::Setup;
                        self.music = Some(VtMusic::Menu);
                        self.setup_hover = None;
                        self.setup_boxes = SETUP_CHECKS.map(|c| c.get(tank) && c.needs(tank).is_none());
                    }
                }
            }
            (VtView::Tank, VtInput::Click { x, y }) => self.click(tank, shells, x, y),
            (VtView::Tank, VtInput::Feed(k)) if self.feed_bar => {
                // FoodDialog MouseUp on a cell: a short category drops its
                // food, otherwise only BUTTONCLICK. The strip stays open.
                if self.food_short(tank).contains(&k) {
                    self.drop_special(tank, k);
                } else if (0..8).contains(&k) {
                    self.sound(Sound::ButtonClick);
                }
            }
            (VtView::Tank, VtInput::FeedClose) => self.feed_bar = false,
            (VtView::Store, VtInput::StoreHover(h)) => self.store_mouse(tank, h),
            (VtView::Store, VtInput::StoreBuy(slot)) => self.try_buy(tank, shells, slot),
            (VtView::Store, VtInput::StoreBack) => {
                // Back (`0x63`): the button click, then the tank again (the
                // game saves and plays the tank music).
                self.sound(Sound::ButtonClick);
                self.view = VtView::Tank;
                self.music = Some(VtMusic::Board);
                self.stock = None;
                self.store_over = None;
                self.store_selected = None;
                self.dirty = true;
            }
            (VtView::Fish | VtView::Pets | VtView::Setup, VtInput::ButtonDown) => {
                self.sound(Sound::ButtonClick);
            }
            // An empty slot is disabled; the selected one stays selected.
            (VtView::Fish, VtInput::FishSelect(k)) => {
                if k < FISH_SLOTS && self.fish_slots[k].is_some() {
                    self.selected = Some(k);
                }
            }
            (VtView::Fish, VtInput::FishHide) => {
                if let Some(id) = self.selected_fish() {
                    let hide = tank.fish(id).is_some_and(|f| !f.hidden);
                    self.set_hidden(tank, id, hide);
                    self.dirty = true;
                }
            }
            (VtView::Fish, VtInput::FishSell) => {
                if let Some(id) = self.selected_fish() {
                    // The price panel shows at once and stays while the
                    // confirm is up.
                    self.sell_lock = true;
                    self.sell_hover = true;
                    self.info_fade = 0;
                    self.dialog = Some(VtDialog::SellFish(id));
                }
            }
            (VtView::Fish, VtInput::FishSellHover(on)) => {
                if on {
                    self.sell_hover = true;
                    self.info_fade = INFO_FADE;
                } else if !self.sell_lock {
                    self.sell_hover = false;
                    self.info_fade = 1;
                }
            }
            (VtView::Fish, VtInput::FishHideAll) => {
                // Hide All while any slot's fish is shown, else Show All.
                let hide = self.any_slot_shown(tank);
                for id in self.fish_slots.into_iter().flatten() {
                    self.set_hidden(tank, id, hide);
                }
                self.dirty = true;
            }
            (VtView::Fish, VtInput::FishReturn) => {
                self.view = VtView::Tank;
                self.music = Some(VtMusic::Board);
                self.selected = None;
                self.dirty = true;
            }
            (VtView::Fish, VtInput::FishRename) => {
                if let Some(f) = self.selected_fish().and_then(|id| tank.fish(id)) {
                    // The dialog opens on the current name.
                    self.text = f.name.chars().take(NAME_MAX).collect();
                    self.dialog = Some(VtDialog::RenameFish(f.id));
                    self.dirty = true;
                }
            }
            (VtView::Pets, VtInput::PetHover(h)) => {
                if h != self.pet_hover {
                    if let Some(old) = self.pet_hover {
                        self.pet_inputs.push(PetInput::Leave(old));
                    }
                    if let Some(new) = h {
                        self.pet_inputs.push(PetInput::Enter(new));
                    }
                    self.pet_hover = h;
                }
            }
            (VtView::Pets, VtInput::PetToggle(id)) if self.owns_pet(id) => {
                // A pick beyond the limit is refused silently by the screen.
                self.pet_inputs.push(PetInput::Toggle(id));
            }
            (VtView::Pets, VtInput::PetsReturn) => {
                // Inputs already queued this tick land first.
                let queued = std::mem::take(&mut self.pet_inputs);
                if let Some(ps) = &mut self.pet_screen {
                    ps.step(&queued, &mut Profile::default());
                }
                self.close_pets(tank);
                self.view = VtView::Tank;
                self.music = Some(VtMusic::Board);
            }
            (VtView::Setup, VtInput::SetupHover(h)) => self.setup_hover = h,
            (VtView::Setup, VtInput::SetupCheck(k)) => {
                if let Some(c) = SETUP_CHECKS.get(k).copied() {
                    // `0x52b110`: BUTTONCLICK, changed, and a box for an
                    // upgrade not bought refuses and unchecks.
                    self.sound(Sound::ButtonClick);
                    self.dirty = true;
                    self.setup_boxes[k] ^= true;
                    if self.setup_boxes[k]
                        && let Some(r) = c.needs(tank)
                    {
                        self.setup_boxes[k] = false;
                        self.dialog = Some(VtDialog::Refusal(r));
                    }
                }
            }
            (VtView::Setup, VtInput::SetupScreensaver) => {
                // The port has no screensaver: the button only keeps the
                // flag it always did (Deluxe opens ScreenSaverDialog 0x25).
                tank.settings.screensaver ^= true;
                self.dirty = true;
            }
            (VtView::Setup, VtInput::SetupPrev) => {
                self.own_current_backdrop(tank);
                tank.cycle_backdrop(-1);
                self.dirty = true;
            }
            (VtView::Setup, VtInput::SetupNext) => {
                self.own_current_backdrop(tank);
                tank.cycle_backdrop(1);
                self.dirty = true;
            }
            (VtView::Setup, VtInput::SetupSell) => {
                self.dialog = Some(if tank.owned_backdrops.len() <= 1 {
                    VtDialog::Refusal(Refusal::OnlyBackdrop)
                } else {
                    VtDialog::SellBackdrop
                });
            }
            (VtView::Setup, VtInput::SetupReturn) => {
                // `0x52ae40` id 9: the boxes become the board bytes; an
                // attractor turned off restarts its countdown.
                for (k, c) in SETUP_CHECKS.into_iter().enumerate() {
                    c.set(tank, self.setup_boxes[k]);
                }
                if !tank.settings.alien_attractor {
                    tank.alien_countdown = ATTRACTOR_RESET;
                    self.board.vt.alien_countdown = ATTRACTOR_RESET;
                }
                self.setup_board(tank);
                self.view = VtView::Tank;
                self.music = Some(VtMusic::Board);
                self.dirty = true;
            }
            _ => {}
        }
        VtOut::Stay
    }

    /// Open Fish Setup (`0x54c060`): the fish by purchase time on slots
    /// 0..19, nothing selected, the info card shown.
    fn open_fish(&mut self, tank: &VirtualTank) {
        self.feed_bar = false;
        self.view = VtView::Fish;
        self.music = Some(VtMusic::Menu);
        self.fish_slots = fish_setup_slots(tank);
        self.selected = None;
        self.sell_hover = false;
        self.sell_lock = false;
        self.info_fade = INFO_FADE;
    }

    /// The selected slot's fish.
    pub fn selected_fish(&self) -> Option<u32> {
        self.selected.and_then(|k| self.fish_slots[k])
    }

    /// Any slot holds a shown fish (Hide All, else Show All).
    pub fn any_slot_shown(&self, tank: &VirtualTank) -> bool {
        self.fish_slots
            .iter()
            .flatten()
            .any(|&id| tank.fish(id).is_some_and(|f| !f.hidden))
    }

    /// `0x5449c0(fish, hide)`: a hidden fish leaves the board (kept in the
    /// records), a shown one comes back; a breeder's baby goes with her.
    fn set_hidden(&mut self, tank: &mut VirtualTank, id: u32, hide: bool) {
        let ids: Vec<u32> = std::iter::once(id)
            .chain(tank.baby_of(id).map(|b| b.id))
            .collect();
        for id in ids {
            let Some(f) = tank.fish_mut(id) else { continue };
            if f.hidden == hide {
                continue;
            }
            f.hidden = hide;
            let f = f.clone();
            if hide {
                self.despawn(id);
            } else {
                self.spawn(&f);
            }
        }
    }

    fn end_sell_fade(&mut self) {
        self.sell_lock = false;
        self.sell_hover = false;
        self.info_fade = INFO_FADE;
    }

    /// Dialog 0x24's yes on Fish Setup (`0x52a090(1)`, silent): credit
    /// [`VtFish::sell_value`] (the resale value, or the purchase price when
    /// that is ≤ 0), remove the fish; a breeder's baby takes her slot, else
    /// the slot empties.
    fn sell_fish(&mut self, tank: &mut VirtualTank, shells: &mut i32, id: u32) {
        self.end_sell_fade();
        let baby = tank.baby_of(id).map(|b| b.id);
        if !tank.sell(id, shells, self.now) {
            return;
        }
        self.despawn(id);
        if let Some(k) = self.fish_slots.iter().position(|&s| s == Some(id)) {
            self.fish_slots[k] = baby;
            if baby.is_none() && self.selected == Some(k) {
                self.selected = None;
            }
        }
        self.dirty = true;
    }

    /// Prev/Next first mark the shown backdrop owned (`profile+0x72 + cur`).
    fn own_current_backdrop(&mut self, tank: &mut VirtualTank) {
        let cur = tank.selected_backdrop;
        if (0..6).contains(&cur) && !tank.owned_backdrops.contains(&cur) {
            tank.owned_backdrops.push(cur);
            tank.owned_backdrops.sort_unstable();
        }
    }

    /// Dialog 0x24's yes on Tank Setup (`0x519470(1)`, silent): the shown
    /// backdrop is sold for a fixed 10000 when another is owned, and the
    /// next owned one after it is shown.
    fn sell_backdrop(&mut self, tank: &mut VirtualTank, shells: &mut i32) {
        self.dirty = true;
        let cur = tank.selected_backdrop;
        if tank.owned_backdrops.iter().any(|&b| b != cur) {
            tank.owned_backdrops.retain(|&b| b != cur);
        }
        *shells = (*shells + BACKDROP_REFUND).min(9_999_999);
        let next = (1..=6)
            .map(|d| (cur + d).rem_euclid(6))
            .find(|b| tank.owned_backdrops.contains(b));
        if let Some(b) = next {
            tank.selected_backdrop = b;
        }
    }

    /// A click on the tank: a shell or larva within 26 px of its centre is
    /// collected first; otherwise the ordinary board mouse-down
    /// (`0x543920`): coins, pets, the laser with aliens in, then a free
    /// pellet at (x − 10, y − 10) inside the tank, up to the pellet limit.
    fn click(&mut self, tank: &mut VirtualTank, shells: &mut i32, x: i32, y: i32) {
        let hit = self.drops.iter().position(|d| {
            let (dx, dy) = (d.x + 16.0 - f64::from(x), d.y + 16.0 - f64::from(y));
            dx * dx + dy * dy < 26.0 * 26.0
        });
        if let Some(k) = hit {
            let d = self.drops.remove(k);
            *shells = (*shells + d.shells).min(9_999_999);
            // At the drop's top-left, left-aligned (`VV 826`; remaster: C48).
            self.popups.push(Popup {
                x: d.x as i32,
                y: d.y as i32,
                shells: d.shells,
                age: 0,
                reason: None,
            });
            // The Adventure's collect sound for a shell-sized coin.
            self.sound(Sound::Points);
            self.dirty = true;
            return;
        }
        // With an alien or a Bilaterus in, the click shoots (weapon 8).
        if self.board.aliens_in() || !self.board.bilaterus.is_empty() {
            self.board.shoot(x, y);
            return;
        }
        // Otherwise a free pellet (`0x00543920`, TrySpend free in mode 5),
        // up to the census limit, at the board's food level.
        self.twin_built = true;
        self.board.food_level = tank.food_level();
        let max = self.board.max_food.max(0) as usize;
        self.board.vt_drop_pellet(x, y, self.board.food_level, max);
    }

    /// A food-strip pick (`0x005326c0`): category `option` drops only
    /// while the census needs more of it than is in the water
    /// ([`Self::food_short`]); otherwise nothing (the original plays the
    /// button click).
    pub fn drop_special(&mut self, tank: &VirtualTank, option: i32) {
        let Ok(k) = usize::try_from(option) else {
            return;
        };
        if k >= 8 || tank.food_census()[k] <= self.food_present(k) {
            return;
        }
        self.spawn_food(tank, option);
    }

    /// Spawn one food of category `option` (`0x00547530`, no cost). The
    /// spawners' positions are the port's (Deluxe's aren't specified):
    /// category 0 a feeder guppy at `x = 60 + r·440`; 1–7 a [`VtFood`] at
    /// `x = 71 + r·475`, y 120 (`r` from the screen's `vt_rng`). DROPFOOD.
    fn spawn_food(&mut self, tank: &VirtualTank, option: i32) {
        self.twin_built = true;
        if option == 0 {
            let x = 60.0 + f64::from(self.vt_rng.randf()) * 440.0;
            self.board.vt_add_feeder(x);
            return;
        }
        let x = 31.0 + 40.0 + f64::from(self.vt_rng.randf()) * (555.0 - 80.0);
        self.foods.push(VtFood {
            x,
            y: FOOD_TOP,
            nutrition: tank.food_level(),
            kind: option,
        });
        self.board.vt_play_drop();
    }

    /// A store slot clicked (ButtonDepress, `0x0052bf90`): sold slots are
    /// mouse-invisible (nothing); the button click; too poor → "not
    /// enough shells" (`price == shells` is enough); else the button is
    /// selected and a fish needs a free tank slot ("tank full") and a name,
    /// anything else a confirmation. No other sound plays.
    fn try_buy(&mut self, tank: &VirtualTank, shells: &i32, slot: usize) {
        let Some(offer) = self.stock.as_ref().and_then(|s| s.slots.get(slot)).cloned() else {
            return;
        };
        if self.store_sold(tank, slot) {
            return;
        }
        self.sound(Sound::ButtonClick);
        if offer.price > *shells {
            self.store_dialog(VtDialog::NotEnoughShells(slot));
            return;
        }
        self.store_selected = Some(slot);
        match &offer.kind {
            OfferKind::Fish(_) if tank.fish.len() >= tank.capacity() => {
                self.store_dialog(VtDialog::TankFull);
            }
            OfferKind::Fish(f) => {
                // The edit box starts with the fish's name: a special's
                // preset, else empty.
                self.text = f.name.chars().take(NAME_MAX).collect();
                self.store_dialog(VtDialog::NameFish(slot));
            }
            _ => self.store_dialog(VtDialog::ConfirmBuy(slot)),
        }
    }

    /// `Buy()` (`0x0052bd70`): the thank-you, the slot sold, the shells
    /// paid; a fish gets its name (and the naming eggs), its purchase
    /// time and goes in the tank. No sound.
    fn buy(&mut self, tank: &mut VirtualTank, shells: &mut i32, slot: usize, name: Option<String>) {
        self.thanks = vt_store::THANKS_TICKS;
        let Some(mut offer) = self.stock.as_ref().and_then(|s| s.slots.get(slot)).cloned() else {
            return;
        };
        if let (OfferKind::Fish(f), Some(n)) = (&mut offer.kind, &name) {
            f.name = n.clone();
            let has_5 = tank.fish.iter().any(|x| x.sid == 5);
            vt_store::apply_name_egg(f, n, has_5);
        }
        // The record's ctor and birth init (purchase time, money-back
        // flag) are the tank's, on the global stream.
        let Ok(id) = tank.buy_at(&offer, shells, self.day, self.now, &mut self.board.global_rng)
        else {
            return;
        };
        tank.mark_sold(self.store_day, slot);
        if let Some(f) = id.and_then(|id| tank.fish(id)).cloned() {
            self.spawn(&f);
        }
        self.dirty = true;
    }

    /// What Meryl says, if she's speaking (overlay draw, `0x0052bb50`):
    /// the thank-you while it runs, else the hovered slot's line once the
    /// hover is more than [`vt_store::HOVER_TICKS`] old.
    pub fn speech(&self, tank: &VirtualTank) -> Option<StoreText> {
        if self.thanks != 0 {
            return Some(StoreText::At(vt_store::text::THANKS));
        }
        let slot = self.hover?;
        if self.hover_ticks <= vt_store::HOVER_TICKS {
            return None;
        }
        let o = self.stock.as_ref()?.slots.get(slot)?;
        Some(vt_store::speech(o, self.store_sold(tank, slot)))
    }

    /// Meryl's blink cel now, if one shows.
    pub fn blink_cel(&self) -> Option<i32> {
        vt_store::blink_cel(self.blink)
    }
}

/// Fish Setup's slots (`0x518cc0`): the fish sorted by their 64-bit
/// purchase time (`+0xd0`, the record's `born_time`), then id, on slots
/// 0..19.
pub fn fish_setup_slots(tank: &VirtualTank) -> [Option<u32>; FISH_SLOTS] {
    let mut fish: Vec<(i64, u32)> = tank.fish.iter().map(|f| (f.born_time, f.id)).collect();
    fish.sort_unstable();
    let mut slots = [None; FISH_SLOTS];
    for (slot, (_, id)) in slots.iter_mut().zip(fish) {
        *slot = Some(id);
    }
    slots
}

fn body_of(b: &Board, id: u32) -> Option<(i32, i32)> {
    b.guppies
        .iter()
        .chain(&b.carnivores)
        .chain(&b.ultravores)
        .chain(&b.breeders)
        .chain(&b.beetlemunchers)
        .find(|f| f.vt_id == id)
        .map(|f| (f.widget_x, f.widget_y))
        .or_else(|| {
            b.starcatchers
                .iter()
                .find(|s| s.vt_id == id)
                .map(|s| (s.widget_x, s.widget_y))
        })
        .or_else(|| {
            b.guppycrunchers
                .iter()
                .find(|g| g.vt_id == id)
                .map(|g| (g.widget_x, g.widget_y))
        })
}

/// Record `id`'s body's facing (+1 right, −1 left; a turn counts as the
/// side it turns to) and sprite column.
fn motion_of(b: &Board, id: u32) -> Option<(f64, i32)> {
    let side = |v: f64| if v < 0.0 { -1.0 } else { 1.0 };
    b.guppies
        .iter()
        .chain(&b.carnivores)
        .chain(&b.ultravores)
        .chain(&b.breeders)
        .chain(&b.beetlemunchers)
        .find(|f| f.vt_id == id)
        .map(|f| {
            // `turn_timer` +20 turns to face left, −20 to face right.
            let face = match f.turn_timer {
                t if t > 0 => -1.0,
                t if t < 0 => 1.0,
                _ => side(f.facing),
            };
            (face, f.cel)
        })
        .or_else(|| {
            b.starcatchers
                .iter()
                .find(|s| s.vt_id == id)
                .map(|s| (side(s.vx), s.cel))
        })
        .or_else(|| {
            b.guppycrunchers
                .iter()
                .find(|g| g.vt_id == id)
                .map(|g| (side(g.vx), g.cel))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vt_store::{FishOffer, Offer};

    const DAY: i64 = 20_406;

    fn buy(t: &mut VirtualTank, s: Species) -> u32 {
        let mut shells = 1_000_000;
        t.buy(
            &Offer {
                kind: OfferKind::Fish(FishOffer::plain(s)),
                price: 25,
            },
            &mut shells,
            DAY,
            &mut MtRand::new(1),
        )
        .unwrap()
        .unwrap()
    }

    #[test]
    fn empty_tank_welcomes_and_pellets_are_free() {
        let mut t = VirtualTank::new(1);
        let mut s = VirtualScreen::new(&mut t, MtRand::new(2), DAY);
        let mut shells = 0;
        assert_eq!(s.dialog, Some(VtDialog::Welcome));
        // Covered by the dialog: no pellet, the tank waits.
        s.step(
            &mut t,
            &mut shells,
            &[VtInput::Click { x: 300, y: 200 }],
            DAY,
        );
        assert_eq!(s.board.tick, 0);
        s.step(&mut t, &mut shells, &[VtInput::DialogOk], DAY);
        // The ordinary board mouse-down: a pellet even with no fish, free.
        s.step(
            &mut t,
            &mut shells,
            &[VtInput::Click { x: 300, y: 200 }],
            DAY,
        );
        assert_eq!(s.board.foods.len(), 1, "a free pellet, fish or not");
        assert_eq!(shells, 0);
        assert_eq!(s.board.tick, 2);
        // Above the tank's top (y < 61) the pellet drops at y 61.
        s.step(&mut t, &mut shells, &[VtInput::Click { x: 300, y: 50 }], DAY);
        assert_eq!(s.board.foods.len(), 2);
        // The pellet limit is the board's.
        for _ in 0..20 {
            s.step(
                &mut t,
                &mut shells,
                &[VtInput::Click { x: 300, y: 200 }],
                DAY,
            );
        }
        assert!(s.board.foods.len() as i32 <= s.board.max_food);
    }

    #[test]
    fn pet_layer_waits_for_the_first_tank_tick_and_shows_on_the_tank_only() {
        let mut t = VirtualTank::new(1);
        t.pets = vec![0];
        let mut s = VirtualScreen::new(&mut t, MtRand::new(2), DAY);
        s.set_pets(&t, [true; PET_COUNT], 3);
        let mut shells = 0;
        // Behind the welcome dialog the hidden board isn't made yet, and a
        // click in the empty tank doesn't make it.
        s.step(
            &mut t,
            &mut shells,
            &[VtInput::Click { x: 300, y: 200 }],
            DAY,
        );
        assert!(!s.twin_built && !s.pet_layer_visible());
        s.step(&mut t, &mut shells, &[VtInput::DialogOk], DAY);
        assert!(s.pet_layer_visible());
        s.step(&mut t, &mut shells, &[VtInput::Bar(VtButton::Pets)], DAY);
        assert!(s.twin_built && !s.pet_layer_visible());
    }

    #[test]
    fn guppy_eats_a_pellet_and_the_meal_is_credited() {
        let mut t = VirtualTank::new(1);
        let id = buy(&mut t, Species::Guppy);
        let mut s = VirtualScreen::new(&mut t, MtRand::new(2), DAY);
        assert!(s.dialog.is_none());
        let mut shells = 0;
        s.board.guppies[0].hunger = 100;
        let mut fed = false;
        for k in 0..2000 {
            let (x, y) = s.body(id).unwrap();
            let input = if k % 60 == 0 {
                vec![VtInput::Click {
                    x: x + 40,
                    y: (y + 20).max(120),
                }]
            } else {
                vec![]
            };
            s.step(&mut t, &mut shells, &input, DAY);
            if t.fish(id).unwrap().feeds_today > 0 {
                fed = true;
                break;
            }
        }
        assert!(fed, "the guppy never ate");
        assert!(s.board.guppies[0].hunger >= 300, "an eat lifts hunger to ≥ 300");
    }

    #[test]
    fn carnivore_eats_feeders_only_and_owned_fish_never_die() {
        let mut t = VirtualTank::new(1);
        let gid = buy(&mut t, Species::Guppy);
        let cid = buy(&mut t, Species::Carnivore);
        let mut s = VirtualScreen::new(&mut t, MtRand::new(5), DAY);
        let mut shells = 0;
        s.board.carnivores[0].hunger = 50;
        // One diet in the tank (the guppy eats pellets): FEED drops the
        // feeder at once, with BUTTONCLICK, and opens no strip.
        s.step(&mut t, &mut shells, &[VtInput::Bar(VtButton::Feed)], DAY);
        assert!(!s.feed_bar);
        assert_eq!(s.board.feeders.len(), 1);
        assert!(s.board.sounds.iter().any(|p| p.sound == Sound::ButtonClick));
        // Not short any more: FEED does nothing.
        s.step(&mut t, &mut shells, &[VtInput::Bar(VtButton::Feed)], DAY);
        assert_eq!(s.board.feeders.len(), 1);
        let mut ate = false;
        for _ in 0..6000 {
            s.step(&mut t, &mut shells, &[], DAY);
            if t.fish(cid).unwrap().feeds_today > 0 {
                ate = true;
                break;
            }
        }
        assert!(ate, "the carnivore never caught the feeder");
        assert!(s.board.feeders.is_empty());
        // Thousands of ticks without food: nobody starves; hunger bottoms
        // out at −1000.
        for _ in 0..5000 {
            s.step(&mut t, &mut shells, &[], DAY);
        }
        assert!(s.body(gid).is_some() && s.body(cid).is_some());
        assert_eq!(t.fish.len(), 2);
        assert_eq!(s.board.guppies[0].hunger, -1000);
        assert_eq!(t.fish(gid).unwrap().hunger, -1000, "the record keeps it");
    }

    /// The name's hungry colour (`0x4d6f30`): hunger ≤ 300 with no fade,
    /// until the third meal of the day unless "always show hungry" is on.
    #[test]
    fn hungry_name_look() {
        let mut t = VirtualTank::new(1);
        buy(&mut t, Species::Guppy);
        let id = t.fish[0].id;
        let s = VirtualScreen::new(&mut t, MtRand::new(5), DAY);
        t.fish[0].hunger = 301;
        assert!(!s.hungry_look(&t, id));
        t.fish[0].hunger = 300;
        assert!(s.hungry_look(&t, id));
        t.fish[0].feeds_today = 3;
        assert!(!s.hungry_look(&t, id), "three meals today");
        t.settings.always_show_hungry = true;
        assert!(s.hungry_look(&t, id));
        assert!(!s.hungry_look(&t, id + 99), "no record");
    }

    /// The food strip opens when the fish eat more than one category; a
    /// cell drops its food only while that category is short, else it
    /// only clicks; FEED again closes it.
    #[test]
    fn feed_strip_follows_the_diet_census() {
        let mut t = VirtualTank::new(1);
        let s = VirtualScreen::new(&mut t, MtRand::new(5), DAY);
        assert!(!s.bar_enabled(VtButton::Feed, &t), "no diet, no FEED");
        assert!(!s.bar_enabled(VtButton::Fish, &t), "no fish, no FISH");
        drop(s);
        buy(&mut t, Species::Carnivore);
        buy(&mut t, Species::Starcatcher);
        buy(&mut t, Species::Starcatcher);
        let mut s = VirtualScreen::new(&mut t, MtRand::new(5), DAY);
        let mut shells = 0;
        assert_eq!(t.food_census(), [1, 2, 0, 0, 0, 0, 0, 0]);
        assert_eq!(s.feed_cells(&t), vec![0, 1]);
        s.step(&mut t, &mut shells, &[VtInput::Bar(VtButton::Feed)], DAY);
        assert!(s.feed_bar, "two diets: the strip");
        assert!(s.board.feeders.is_empty() && s.foods.is_empty());
        let feed = |s: &mut VirtualScreen, t: &mut VirtualTank, k| {
            let mut sh = 0;
            s.step(t, &mut sh, &[VtInput::Feed(k)], DAY);
        };
        feed(&mut s, &mut t, 1);
        feed(&mut s, &mut t, 1);
        assert_eq!(s.foods.len(), 2, "two starcatchers: two stars");
        feed(&mut s, &mut t, 1);
        assert_eq!(s.foods.len(), 2, "no shortfall: no food");
        assert!(s.board.sounds.iter().any(|p| p.sound == Sound::ButtonClick));
        feed(&mut s, &mut t, 0);
        assert_eq!(s.board.feeders.len(), 1);
        assert!(s.feed_bar, "the strip stays open");
        s.step(&mut t, &mut shells, &[VtInput::Bar(VtButton::Feed)], DAY);
        assert!(!s.feed_bar, "FEED toggles it shut");
        // Hidden fish don't count.
        t.fish.iter_mut().for_each(|f| f.hidden = f.species == Species::Starcatcher);
        assert_eq!(t.food_census(), [1, 0, 0, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn shells_drop_and_are_picked_up() {
        let mut t = VirtualTank::new(1);
        let id = buy(&mut t, Species::Beetlemuncher);
        t.fish_mut(id).unwrap().mood = 6;
        let mut s = VirtualScreen::new(&mut t, MtRand::new(5), DAY);
        let mut shells = 0;
        for _ in 0..1300 {
            // Kept fed: a hungry fish (hunger < 0) holds its drop.
            s.board.beetlemunchers[0].hunger = 900;
            s.step(&mut t, &mut shells, &[], DAY);
        }
        let d = *s
            .drops
            .first()
            .expect("a mood-6 fish drops within 1279 ticks");
        assert_eq!(d.shells, 10);
        s.step(
            &mut t,
            &mut shells,
            &[VtInput::Click {
                x: d.x as i32 + 16,
                y: d.y as i32 + 17,
            }],
            DAY,
        );
        assert_eq!(shells, 10);
        assert_eq!(s.popups.len(), 1);
    }

    #[test]
    fn store_buy_flow_and_sold_slots() {
        let mut t = VirtualTank::new(77);
        let mut s = VirtualScreen::new(&mut t, MtRand::new(5), DAY);
        s.dialog = None;
        s.now = 1_000_000;
        let mut shells = 20;
        s.step(&mut t, &mut shells, &[VtInput::Bar(VtButton::Store)], DAY);
        assert_eq!(s.view, VtView::Store);
        // 20 shells can't buy a 25-shell guppy: the dialog, no buzzer.
        s.step(&mut t, &mut shells, &[VtInput::StoreBuy(0)], DAY);
        assert_eq!(s.dialog, Some(VtDialog::NotEnoughShells(0)));
        let sounds: Vec<Sound> = s.board.sounds.iter().map(|p| p.sound).collect();
        assert_eq!(sounds, [Sound::ButtonClick], "only the button click");
        s.step(&mut t, &mut shells, &[VtInput::DialogOk], DAY);
        // Exactly the price is enough.
        shells = 25;
        s.step(&mut t, &mut shells, &[VtInput::StoreBuy(0)], DAY);
        assert_eq!(s.dialog, Some(VtDialog::NameFish(0)));
        assert_eq!(s.store_selected, Some(0));
        s.step(&mut t, &mut shells, &typed("Bob"), DAY);
        s.step(&mut t, &mut shells, &[VtInput::DialogOk], DAY);
        assert!(s.board.sounds.is_empty(), "buying is silent");
        assert_eq!((t.fish.len(), shells), (1, 0));
        assert_eq!(t.fish[0].born_time, 1_000_000);
        assert!(s.store_sold(&t, 0));
        assert_eq!(s.speech(&t), Some(StoreText::At(vt_store::text::THANKS)));
        // A sold slot ignores clicks; the stock day doesn't change with
        // the real day (it's fixed for the run).
        shells = 1000;
        s.step(&mut t, &mut shells, &[VtInput::StoreBuy(0)], DAY);
        assert!(s.dialog.is_none());
        s.step(&mut t, &mut shells, &[VtInput::StoreBuy(0)], DAY + 1);
        assert!(s.dialog.is_none(), "still the same stock day");
        // The fish is in the tank on return.
        s.step(&mut t, &mut shells, &[VtInput::StoreBack], DAY + 1);
        let id = t.fish[0].id;
        assert!(s.body(id).is_some());
        // A new run on a later day has a fresh stock.
        let mut s2 = VirtualScreen::new_at(&mut t, MtRand::new(5), DAY + 1, 1_000_000 + 60);
        s2.dialog = None;
        s2.step(&mut t, &mut shells, &[VtInput::Bar(VtButton::Store)], DAY + 1);
        s2.step(&mut t, &mut shells, &[VtInput::StoreBuy(0)], DAY + 1);
        assert_eq!(s2.dialog, Some(VtDialog::NameFish(0)));
        // Selling within a day refunds the full price.
        s.now = 1_000_000 + 3600;
        s.step(
            &mut t,
            &mut shells,
            &[VtInput::Bar(VtButton::Fish)],
            DAY + 1,
        );
        assert_eq!(s.selected, None, "nothing selected on opening");
        s.step(
            &mut t,
            &mut shells,
            &[VtInput::FishSelect(0), VtInput::FishHide],
            DAY + 1,
        );
        assert!(t.fish[0].hidden);
        assert!(s.body(id).is_none(), "a hidden fish leaves the board");
        let (value, before) = (t.fish[0].sell_value(s.now), shells);
        s.step(&mut t, &mut shells, &[VtInput::FishSell], DAY + 1);
        assert_eq!(s.dialog, Some(VtDialog::SellFish(id)));
        assert_eq!(s.info_fade, 0, "the price panel shows");
        s.step(&mut t, &mut shells, &[VtInput::DialogOk], DAY + 1);
        // The record's sell value (the 24-h money-back rule), silently.
        assert_eq!((t.fish.len(), shells), (0, before + value));
        assert!(!s.board.sounds.iter().any(|p| p.sound == Sound::Buy));
        assert_eq!(s.fish_slots[0], None);
        assert_eq!((value, shells), (25, 1025), "a full refund within a day");
        assert!(s.body(id).is_none());
    }

    /// The stock is built on the fixed stock day, not the entry day.
    #[test]
    fn stock_uses_the_store_day() {
        let mut t = VirtualTank::new(4242);
        let mut s = VirtualScreen::new(&mut t, MtRand::new(5), DAY);
        s.dialog = None;
        s.store_day = DAY + 40;
        let mut shells = 0;
        s.step(&mut t, &mut shells, &[VtInput::Bar(VtButton::Store)], DAY);
        let want = vt_store::build(DAY + 40, 4242, &t.upgrades, &[0], &[]);
        assert_eq!(s.stock.as_ref().unwrap().slots, want.slots);
    }

    /// Meryl blinks on app-stream draws: one when the store opens, then a
    /// new delay (`r%7 == 0` → 15..29, else 100..249) when it runs out.
    #[test]
    fn meryl_blinks_on_the_app_stream() {
        let mut t = VirtualTank::new(1);
        let mut s = VirtualScreen::new(&mut t, MtRand::new(5), DAY);
        s.dialog = None;
        let mut shells = 0;
        let mut rng = s.board.rng.clone();
        s.step(&mut t, &mut shells, &[VtInput::Bar(VtButton::Store)], DAY);
        let first = rng.next_range(150) as i32 + 100;
        assert_eq!(s.blink, first - 1, "drawn on open, one update since");
        let mut seen = std::collections::HashSet::new();
        for _ in 0..first - 1 {
            seen.insert(s.blink_cel());
            s.step(&mut t, &mut shells, &[], DAY);
        }
        let r = rng.next_u31();
        let next = if r.is_multiple_of(7) {
            rng.next_range(15) as i32 + 15
        } else {
            rng.next_range(150) as i32 + 100
        };
        assert_eq!(s.blink, next);
        assert_eq!(s.board.rng, rng);
        assert!(seen.contains(&Some(2)) && seen.contains(&None));
    }

    /// The hover rule (> 15 ticks after entering a button) and the
    /// thank-you: a hover cancels it, moves off the buttons cut it by 3.
    #[test]
    fn speech_hover_and_thanks() {
        let mut t = VirtualTank::new(1);
        let mut s = VirtualScreen::new(&mut t, MtRand::new(5), DAY);
        s.dialog = None;
        let mut shells = 100_000;
        s.step(&mut t, &mut shells, &[VtInput::Bar(VtButton::Store)], DAY);
        s.step(&mut t, &mut shells, &[VtInput::StoreHover(Some(1))], DAY);
        for _ in 0..14 {
            s.step(&mut t, &mut shells, &[], DAY);
        }
        assert_eq!(s.hover_ticks, 15);
        assert_eq!(s.speech(&t), None, "not yet at 15");
        s.step(&mut t, &mut shells, &[], DAY);
        assert_eq!(s.speech(&t), Some(StoreText::At(vt_store::text::OSCAR)));
        // Buy slot 0 (a confirm-free fish: name it).
        s.step(&mut t, &mut shells, &[VtInput::StoreBuy(0)], DAY);
        assert_eq!(s.hover, None, "the dialog takes the mouse");
        let mut k = typed("Al");
        k.push(VtInput::Enter);
        s.step(&mut t, &mut shells, &k, DAY);
        assert_eq!(s.thanks, vt_store::THANKS_TICKS - 1);
        // Moving over the background cuts it by 3 (and leaves no hover).
        s.step(&mut t, &mut shells, &[VtInput::StoreHover(None)], DAY);
        assert_eq!(s.thanks, vt_store::THANKS_TICKS - 1 - 3 - 1);
        assert_eq!(s.store_selected, None, "entering the store unselects");
        // Entering a button cancels it on the next update.
        s.step(&mut t, &mut shells, &[VtInput::StoreHover(Some(3))], DAY);
        assert_eq!(s.thanks, 0);
        assert_eq!(s.hover_ticks, 1);
        // Over a sold slot the store itself takes the move: the hover is
        // that slot, its age not reset.
        for _ in 0..20 {
            s.step(&mut t, &mut shells, &[], DAY);
        }
        s.step(&mut t, &mut shells, &[VtInput::StoreHover(Some(0))], DAY);
        assert_eq!(s.hover, Some(0));
        assert_eq!(s.speech(&t), Some(StoreText::At(vt_store::text::SOLD_OUT)));
    }

    /// Naming: blank names are refused with the error dialog (no default
    /// names); a special's preset name prefills the box; 12 printable
    /// characters at most.
    #[test]
    fn naming_rules() {
        let mut t = VirtualTank::new(12_345);
        let mut s = VirtualScreen::new(&mut t, MtRand::new(5), DAY);
        s.dialog = None;
        let mut shells = 1000;
        s.step(&mut t, &mut shells, &[VtInput::Bar(VtButton::Store)], DAY);
        s.step(&mut t, &mut shells, &[VtInput::StoreBuy(0)], DAY);
        s.step(&mut t, &mut shells, &typed("   "), DAY);
        s.step(&mut t, &mut shells, &[VtInput::DialogOk], DAY);
        assert_eq!(s.dialog, Some(VtDialog::InvalidName(Box::new(VtDialog::NameFish(0)))));
        assert!(t.fish.is_empty());
        s.step(&mut t, &mut shells, &[VtInput::DialogOk], DAY);
        assert_eq!(s.dialog, Some(VtDialog::NameFish(0)), "back to naming");
        let mut keys = vec![VtInput::Backspace; 3];
        keys.extend(typed("\tx\u{e9}"));
        keys.extend(typed(&"y".repeat(20)));
        keys.push(VtInput::Enter);
        s.step(&mut t, &mut shells, &keys, DAY);
        assert_eq!(t.fish[0].name, format!("x{}", "y".repeat(11)));
        assert_eq!(shells, 975);
        // Cancel keeps the button selected and buys nothing.
        s.step(&mut t, &mut shells, &[VtInput::StoreBuy(1)], DAY);
        assert!(s.text.is_empty(), "a random fish has no name");
        s.step(&mut t, &mut shells, &[VtInput::DialogCancel], DAY);
        assert_eq!((t.fish.len(), s.store_selected), (1, Some(1)));
        // A special's name prefills the box.
        let all = crate::virtual_tank::Upgrades {
            bubbulator: true,
            alien_attractor: true,
            food_upgrade: true,
        };
        t.upgrades = all;
        s.special_names[2] = "Preset".into();
        s.step(&mut t, &mut shells, &[VtInput::StoreBack], DAY);
        s.step(&mut t, &mut shells, &[VtInput::Bar(VtButton::Store)], DAY);
        shells = 50_000;
        s.step(&mut t, &mut shells, &[VtInput::StoreBuy(2)], DAY);
        assert_eq!(s.text, "Preset");
        s.step(&mut t, &mut shells, &[VtInput::Enter], DAY);
        let f = t.fish.last().unwrap();
        assert_eq!((f.sid, f.name.as_str()), (2, "Preset"));
        // Backdrops (and upgrades) confirm; buying one selects it.
        shells = 50_000;
        s.step(&mut t, &mut shells, &[VtInput::StoreBuy(7)], DAY);
        assert_eq!(s.dialog, Some(VtDialog::ConfirmBuy(7)));
        s.step(&mut t, &mut shells, &[VtInput::DialogOk], DAY);
        assert_eq!(shells, 35_000);
        assert_eq!(t.owned_backdrops.len(), 2);
        assert_eq!(t.selected_backdrop, t.owned_backdrops[1]);
    }

    #[test]
    fn every_species_feeds_through_its_own_food() {
        let mut t = VirtualTank::new(1);
        let ids: Vec<(Species, u32)> = [
            Species::Starcatcher,
            Species::Guppycruncher,
            Species::Beetlemuncher,
            Species::Ultravore,
            Species::Breeder,
        ]
        .into_iter()
        .map(|sp| (sp, buy(&mut t, sp)))
        .collect();
        assert_eq!(t.feed_options(), vec![0, 1, 2, 3]);
        let mut s = VirtualScreen::new(&mut t, MtRand::new(8), DAY);
        let mut shells = 0;
        // One feeder at a time now (the census is 1): a hungry cruncher.
        s.board.guppycrunchers[0].hunger = 50;
        s.feed_bar = true;
        let mut fed = std::collections::HashSet::new();
        for k in 0..20_000 {
            let mut input = Vec::new();
            if k % 200 == 0 {
                input.extend((0..4).map(VtInput::Feed));
                input.push(VtInput::Click {
                    x: 100 + (k % 400),
                    y: 150,
                });
            }
            s.step(&mut t, &mut shells, &input, DAY);
            // One feeder at a time now (the census is 1), and the cruncher
            // only catches it near the floor: put it there.
            let grub = s.body(ids[1].1);
            if k % 200 == 100
                && let (Some(f), Some((gx, gy))) = (s.board.feeders.first_mut(), grub)
            {
                (f.x, f.y) = (f64::from(gx), f64::from(gy - 20));
            }
            for (sp, id) in &ids {
                if t.fish(*id).unwrap().total_feeds > 0 {
                    fed.insert(*sp);
                }
            }
            if fed.len() == ids.len() {
                break;
            }
        }
        assert_eq!(fed.len(), ids.len(), "fed: {fed:?}");
    }

    fn typed(s: &str) -> Vec<VtInput> {
        s.chars().map(VtInput::Char).collect()
    }

    /// Rename opens the modal naming dialog on the current name; OK keeps
    /// a non-blank, trimmed name of at most 12 printable characters; a
    /// blank one is refused (dialog 0xe, then the naming dialog again);
    /// Cancel keeps the old one.
    #[test]
    fn renaming_on_the_fish_screen() {
        for (input, want) in [
            (" Nemo ", "Nemo"),
            // Deluxe's edit box: 12 printable characters at most.
            ("A name that is too long", "A name that"),
            ("Tab\there", "Tabhere"),
        ] {
            let mut t = VirtualTank::new(1);
            let id = buy(&mut t, Species::Guppy);
            let mut s = VirtualScreen::new(&mut t, MtRand::new(2), DAY);
            let mut shells = 0;
            s.step(&mut t, &mut shells, &[VtInput::Bar(VtButton::Fish)], DAY);
            s.step(
                &mut t,
                &mut shells,
                &[VtInput::FishSelect(0), VtInput::FishRename],
                DAY,
            );
            assert_eq!(s.dialog, Some(VtDialog::RenameFish(id)));
            assert_eq!(s.text, "Guppy", "the dialog opens on the name");
            let mut keys = vec![VtInput::Backspace; 5];
            keys.extend(typed(input));
            keys.push(VtInput::Enter);
            s.step(&mut t, &mut shells, &keys, DAY);
            assert!(s.dialog.is_none());
            assert_eq!(t.fish[0].name, want);
        }
        let mut t = VirtualTank::new(1);
        buy(&mut t, Species::Guppy);
        let mut s = VirtualScreen::new(&mut t, MtRand::new(2), DAY);
        let mut shells = 0;
        s.step(&mut t, &mut shells, &[VtInput::Bar(VtButton::Fish)], DAY);
        let mut keys = vec![VtInput::FishSelect(0), VtInput::FishRename];
        keys.extend(typed("Zed"));
        keys.push(VtInput::DialogCancel);
        s.step(&mut t, &mut shells, &keys, DAY);
        assert_eq!(t.fish[0].name, "Guppy", "Cancel keeps the name");
        // A blank name is refused; OK on the refusal goes back to renaming.
        let id = t.fish[0].id;
        let mut keys = vec![VtInput::FishRename];
        keys.extend(vec![VtInput::Backspace; 5]);
        keys.extend(typed("   "));
        keys.push(VtInput::Enter);
        s.step(&mut t, &mut shells, &keys, DAY);
        assert_eq!(
            s.dialog,
            Some(VtDialog::InvalidName(Box::new(VtDialog::RenameFish(id))))
        );
        assert_eq!(t.fish[0].name, "Guppy");
        s.step(&mut t, &mut shells, &[VtInput::DialogOk], DAY);
        assert_eq!(s.dialog, Some(VtDialog::RenameFish(id)));
        // The name survives the save.
        t.fish[0].name = "Nemo".into();
        assert_eq!(VirtualTank::from_text(&t.to_text(), 0).fish[0].name, "Nemo");
    }

    /// Fish Setup: slots by purchase time; Hide All ↔ Show All; a hidden
    /// fish leaves the board and comes back when shown; the Sell hover
    /// cross-fades the info card.
    #[test]
    fn fish_setup_slots_hide_all_and_sell_fade() {
        let mut t = VirtualTank::new(1);
        let a = buy(&mut t, Species::Guppy);
        let b = buy(&mut t, Species::Carnivore);
        let c = buy(&mut t, Species::Guppy);
        // An older purchase sorts first.
        t.fish_mut(c).unwrap().born_time -= 3 * 86_400;
        let mut s = VirtualScreen::new(&mut t, MtRand::new(2), DAY);
        let mut shells = 0;
        s.step(&mut t, &mut shells, &[VtInput::Bar(VtButton::Fish)], DAY);
        assert_eq!(&s.fish_slots[..4], &[Some(c), Some(a), Some(b), None]);
        assert_eq!(s.music, Some(VtMusic::Menu));
        // An empty slot can't be selected.
        s.step(&mut t, &mut shells, &[VtInput::FishSelect(3)], DAY);
        assert_eq!(s.selected, None);
        assert!(s.any_slot_shown(&t));
        s.step(&mut t, &mut shells, &[VtInput::FishHideAll], DAY);
        assert!(t.fish.iter().all(|f| f.hidden) && !s.any_slot_shown(&t));
        assert!([a, b, c].iter().all(|&id| s.body(id).is_none()));
        s.step(&mut t, &mut shells, &[VtInput::FishHideAll], DAY);
        assert!(t.fish.iter().all(|f| !f.hidden), "Show All");
        assert!([a, b, c].iter().all(|&id| s.body(id).is_some()));
        // The Sell hover fades the info out over 8 updates and back.
        s.step(&mut t, &mut shells, &[VtInput::FishSelect(1)], DAY);
        s.step(&mut t, &mut shells, &[VtInput::FishSellHover(true)], DAY);
        assert_eq!(s.info_fade, INFO_FADE - 1);
        for _ in 0..10 {
            s.step(&mut t, &mut shells, &[], DAY);
        }
        assert_eq!(s.info_fade, 0);
        s.step(&mut t, &mut shells, &[VtInput::FishSellHover(false)], DAY);
        assert_eq!(s.info_fade, 2);
        // Selling the fish bought today refunds its full price.
        let price = t.fish(a).unwrap().purchase_price;
        s.step(&mut t, &mut shells, &[VtInput::FishSell, VtInput::DialogOk], DAY);
        assert_eq!(shells, price);
        assert_eq!(s.fish_slots[1], None);
        s.step(&mut t, &mut shells, &[VtInput::FishReturn], DAY);
        assert_eq!((s.view, s.music), (VtView::Tank, Some(VtMusic::Board)));
    }

    fn owned(ids: &[i32]) -> [bool; PET_COUNT] {
        let mut o = [false; PET_COUNT];
        for &i in ids {
            o[i as usize] = true;
        }
        o
    }

    /// Add/Remove Pets is the Adventure pet screen: pets in the tank start
    /// chosen, the limit is min(pet limit, owned), and the tank changes
    /// only on Return.
    #[test]
    fn pets_screen_and_pets_in_the_tank() {
        let mut t = VirtualTank::new(1);
        buy(&mut t, Species::Guppy);
        let mut s = VirtualScreen::new(&mut t, MtRand::new(2), DAY);
        s.set_pets(&t, owned(&[0, 2, 3, 4, 19, 24]), 3);
        let mut shells = 0;
        s.step(&mut t, &mut shells, &[VtInput::Bar(VtButton::Pets)], DAY);
        assert_eq!(s.view, VtView::Pets);
        assert_eq!(s.pet_card(&t), PetCard::Choose(3));
        // Unowned pets, and the remaster's tank-6 pets, can't be picked.
        s.step(
            &mut t,
            &mut shells,
            &[VtInput::PetToggle(1), VtInput::PetToggle(24)],
            DAY,
        );
        assert_eq!(s.pet_screen.as_ref().unwrap().count, 0);
        for id in [0, 2, 3, 4] {
            s.step(&mut t, &mut shells, &[VtInput::PetToggle(id)], DAY);
        }
        let ps = s.pet_screen.as_ref().unwrap();
        assert_eq!((ps.count, ps.chosen[4]), (3, false), "the limit is 3");
        assert!(t.pets.is_empty(), "nothing changes before Return");
        s.step(&mut t, &mut shells, &[VtInput::PetHover(Some(4))], DAY);
        assert_eq!(s.pet_card(&t), PetCard::Pet(4), "the hovered one");
        assert!(s.board.pets.is_empty() && s.board.fish_pets.is_empty());
        s.step(&mut t, &mut shells, &[VtInput::PetsReturn], DAY);
        assert_eq!(s.view, VtView::Tank);
        assert_eq!(s.music, Some(VtMusic::Board));
        assert_eq!(t.pets, vec![0, 2, 3]);
        assert_eq!(s.board.pets.len(), 1, "Stinky");
        assert_eq!(s.board.fish_pets.len(), 2, "Itchy, Prego");
        // Reopened: the tank's pets are pre-selected; swap Itchy for Presto.
        s.step(&mut t, &mut shells, &[VtInput::Bar(VtButton::Pets)], DAY);
        let ps = s.pet_screen.as_ref().unwrap();
        assert_eq!((ps.count, ps.shown), (3, 3), "the last one walked shows");
        s.step(
            &mut t,
            &mut shells,
            &[
                VtInput::PetToggle(2),
                VtInput::PetToggle(19),
                VtInput::PetsReturn,
            ],
            DAY,
        );
        assert_eq!(t.pets, vec![0, 3, 19]);
        let x0 = s.board.pets[0].x;
        for _ in 0..600 {
            s.step(&mut t, &mut shells, &[], DAY);
        }
        assert_ne!(s.board.pets[0].x, x0, "Stinky moves");
        // The limit is min(7, owned): no cap of 4 in the Virtual Tank.
        t.pets.clear();
        s.set_pets(&t, [true; PET_COUNT], 7);
        s.step(&mut t, &mut shells, &[VtInput::Bar(VtButton::Pets)], DAY);
        let all: Vec<VtInput> = (0..10).map(VtInput::PetToggle).collect();
        s.step(&mut t, &mut shells, &all, DAY);
        s.step(&mut t, &mut shells, &[VtInput::PetsReturn], DAY);
        assert_eq!(t.pets.len(), 7);
        assert_eq!(s.board.pets.len() + s.board.fish_pets.len(), 7);
        s.set_pets(&t, owned(&[5, 6]), 7);
        s.step(&mut t, &mut shells, &[VtInput::Bar(VtButton::Pets)], DAY);
        assert_eq!(s.pet_screen.as_ref().unwrap().max, 2, "min(limit, owned)");
        // Saved and back.
        let back = VirtualTank::from_text(&t.to_text(), 0);
        assert_eq!(back.pets, t.pets);
    }

    /// Tank Setup: boxes never greyed (an unbought upgrade refuses and
    /// unchecks), all five apply on Return, the attractor off resets its
    /// countdown; Prev/Next; backdrop Sell confirms, refuses the last one
    /// and pays a fixed 10000, silently.
    #[test]
    fn tank_setup_screen() {
        let mut t = VirtualTank::new(1);
        let mut s = VirtualScreen::new(&mut t, MtRand::new(2), DAY);
        s.dialog = None;
        let mut shells = 0;
        s.step(&mut t, &mut shells, &[VtInput::Bar(VtButton::Tank)], DAY);
        assert_eq!(s.view, VtView::Setup);
        assert_eq!(s.music, Some(VtMusic::Menu));
        for (k, r) in [(1, Refusal::NoBubbulator), (2, Refusal::NoAttractor)] {
            assert!(SETUP_CHECKS[k].enabled(&t), "never greyed");
            s.step(&mut t, &mut shells, &[VtInput::SetupCheck(k)], DAY);
            assert_eq!(s.dialog, Some(VtDialog::Refusal(r)));
            assert!(!s.setup_boxes[k], "unchecked again");
            s.step(&mut t, &mut shells, &[VtInput::DialogOk], DAY);
        }
        t.upgrades.bubbulator = true;
        t.upgrades.alien_attractor = true;
        let before = t.settings;
        let was = SETUP_CHECKS.map(|c| c.get(&t));
        for k in 0..5 {
            s.step(&mut t, &mut shells, &[VtInput::SetupCheck(k)], DAY);
        }
        assert_eq!(t.settings, before, "nothing applies before Return");
        assert!(s.board.sounds.iter().any(|p| p.sound == Sound::ButtonClick));
        // Prev / Next wrap through the owned backdrops.
        t.owned_backdrops = vec![0, 2, 4];
        t.selected_backdrop = 2;
        let mut seen = Vec::new();
        for _ in 0..4 {
            s.step(&mut t, &mut shells, &[VtInput::SetupNext], DAY);
            seen.push(t.selected_backdrop);
        }
        assert_eq!(seen, [4, 0, 2, 4]);
        seen.clear();
        for _ in 0..4 {
            s.step(&mut t, &mut shells, &[VtInput::SetupPrev], DAY);
            seen.push(t.selected_backdrop);
        }
        assert_eq!(seen, [2, 0, 4, 2]);
        // Sell asks first; yes pays 10000 and shows the next owned one
        // going forward, with wrap (Deluxe `0x00519470`).
        s.step(&mut t, &mut shells, &[VtInput::SetupSell], DAY);
        assert_eq!(s.dialog, Some(VtDialog::SellBackdrop));
        s.step(&mut t, &mut shells, &[VtInput::DialogOk], DAY);
        assert_eq!((shells, t.selected_backdrop), (10_000, 4));
        assert_eq!(t.owned_backdrops, vec![0, 4]);
        assert!(!s.board.sounds.iter().any(|p| p.sound == Sound::Buy));
        t.owned_backdrops = vec![4];
        s.step(&mut t, &mut shells, &[VtInput::SetupSell], DAY);
        assert_eq!(s.dialog, Some(VtDialog::Refusal(Refusal::OnlyBackdrop)));
        s.step(&mut t, &mut shells, &[VtInput::DialogOk], DAY);
        assert_eq!((shells, t.owned_backdrops.clone()), (10_000, vec![4]));
        // Help lines by pointer spot.
        for (spot, help) in [
            (None, SetupHelp::Welcome),
            (
                Some(SetupSpot::Check(0)),
                SetupHelp::Check(SetupCheck::ShowNames),
            ),
            (Some(SetupSpot::Screensaver), SetupHelp::Screensaver),
            (Some(SetupSpot::Sell), SetupHelp::Sell),
            (Some(SetupSpot::Next), SetupHelp::Backdrop),
        ] {
            s.step(&mut t, &mut shells, &[VtInput::SetupHover(spot)], DAY);
            assert_eq!(s.setup_help(), help);
        }
        // Return applies all five: every box flipped from its start.
        t.alien_countdown = 17;
        let ticks = s.board.tick;
        s.step(&mut t, &mut shells, &[VtInput::SetupReturn], DAY);
        assert_eq!(s.view, VtView::Tank);
        assert_eq!(s.board.tick, ticks + 1, "the tank runs again");
        for (k, c) in SETUP_CHECKS.into_iter().enumerate() {
            assert_ne!(c.get(&t), was[k], "{c:?}");
        }
        // The attractor started off and was switched on: no reset.
        assert_ne!(t.alien_countdown, ATTRACTOR_RESET);
        s.step(&mut t, &mut shells, &[VtInput::Bar(VtButton::Tank)], DAY);
        s.step(
            &mut t,
            &mut shells,
            &[VtInput::SetupCheck(2), VtInput::SetupReturn],
            DAY,
        );
        assert!(!t.settings.alien_attractor);
        assert_eq!(t.alien_countdown, ATTRACTOR_RESET);
        let back = VirtualTank::from_text(&t.to_text(), 0);
        assert_eq!(back.settings, t.settings);
    }

    /// The VT board setup: weapon 8, pellets clamp(guppies + breeders,
    /// 5, 9), free; the Bubbulator's bursts; hidden fish off the board.
    #[test]
    fn board_setup_pellets_bubbulator_and_hidden_fish() {
        let mut t = VirtualTank::new(1);
        let ids: Vec<u32> = (0..7).map(|_| buy(&mut t, Species::Guppy)).collect();
        let mut s = VirtualScreen::new(&mut t, MtRand::new(3), DAY);
        let mut shells = 0;
        s.step(&mut t, &mut shells, &[], DAY);
        assert_eq!((s.board.laser, s.board.max_food), (8, 7));
        let clicks: Vec<VtInput> = (0..12)
            .map(|k| VtInput::Click { x: 100 + k * 30, y: 150 })
            .collect();
        s.step(&mut t, &mut shells, &clicks, DAY);
        assert_eq!(s.board.foods.len(), 7, "at most 7 with 7 guppies");
        // The Bubbulator: bursts at 13, 33 and 53 of each 500, BUBBLES once.
        t.upgrades.bubbulator = true;
        t.settings.show_bubbulator = true;
        s.board.vt.bubbulator_counter = 0;
        let mut bursts = Vec::new();
        let mut sounds = 0;
        for k in 0..500 {
            s.step(&mut t, &mut shells, &[], DAY);
            if !s.board.vt.bubbles.is_empty() {
                assert!((5..=9).contains(&s.board.vt.bubbles.len()));
                bursts.push(k);
            }
            sounds += s.board.sounds.iter().filter(|p| p.sound == Sound::Bubbles).count();
        }
        assert_eq!(bursts, [13, 33, 53]);
        assert_eq!(sounds, 1);
        assert_eq!(t.bubbulator_counter, 500, "saved with the record");
        // Hide a fish: it leaves the board on return, and keeps reconciling.
        s.step(&mut t, &mut shells, &[VtInput::Bar(VtButton::Fish)], DAY);
        assert_eq!(s.fish_slots[0], Some(ids[0]));
        s.step(&mut t, &mut shells, &[VtInput::FishSelect(0), VtInput::FishHide], DAY);
        s.step(&mut t, &mut shells, &[VtInput::FishReturn], DAY);
        assert!(s.body(ids[0]).is_none() && s.body(ids[1]).is_some());
        assert_eq!(t.food_census(), [0; 8]);
        let mood = t.fish(ids[0]).unwrap().mood;
        s.step(&mut t, &mut shells, &[VtInput::Bar(VtButton::Fish)], DAY + 3);
        s.step(&mut t, &mut shells, &[VtInput::FishReturn], DAY + 3);
        assert!(t.fish(ids[0]).unwrap().mood < mood, "hidden fish lose mood too");
    }

    /// The Alien Attractor: AWOOGA and the alien music at 275, UNLEASH at
    /// 33, the alien at A at 0; it never eats owned fish; a click shoots.
    #[test]
    fn attractor_calls_aliens_that_skip_owned_fish() {
        let mut t = VirtualTank::new(1);
        let gid = buy(&mut t, Species::Guppy);
        t.upgrades.alien_attractor = true;
        t.settings.alien_attractor = true;
        t.alien_countdown = 300;
        t.active_alien = Some(2);
        let mut s = VirtualScreen::new(&mut t, MtRand::new(3), DAY);
        let mut shells = 0;
        let mut heard = Vec::new();
        for k in 1..=300 {
            s.step(&mut t, &mut shells, &[], DAY);
            for p in &s.board.sounds {
                if matches!(p.sound, Sound::Awooga | Sound::Unleash) {
                    heard.push((k, p.sound));
                }
            }
            if k == 25 {
                assert_eq!(s.board.music, Some(crate::sound::Music::Alien));
            }
        }
        assert_eq!(heard, [(25, Sound::Awooga), (267, Sound::Unleash)]);
        assert_eq!(s.board.aliens.len(), 1);
        assert_eq!(s.board.aliens[0].kind, 2);
        let (ax, ay) = crate::board::attractor_anchor(1);
        assert_eq!((s.board.aliens[0].widget_x, s.board.aliens[0].widget_y), (ax - 39, ay - 180));
        assert_eq!((t.alien_countdown, t.alien_effect), (3000, 35));
        assert!(crate::board::VT_ALIEN_KINDS.contains(&t.active_alien.unwrap()));
        for _ in 0..3000 {
            s.board.guppies[0].hunger = 900;
            s.step(&mut t, &mut shells, &[], DAY);
        }
        assert!(s.body(gid).is_some(), "aliens skip owned fish");
        // Shoot it down: weapon 8.
        let mut n = 0;
        while !s.board.aliens.is_empty() && n < 2000 {
            let a = &s.board.aliens[0];
            let (x, y) = (a.widget_x + 80, a.widget_y + 80);
            s.step(&mut t, &mut shells, &[VtInput::Click { x, y }], DAY);
            n += 1;
        }
        assert!(s.board.aliens.is_empty(), "shot down");
    }

    /// The 120-s away rule: shells and feeders on the floor survive a short
    /// absence, not a long one.
    #[test]
    fn transients_survive_only_a_short_absence() {
        let mut t = VirtualTank::new(1);
        buy(&mut t, Species::Carnivore);
        let now = DAY * 86_400 + 5000;
        let mut s = VirtualScreen::new_at(&mut t, MtRand::new(3), DAY, now);
        let mut shells = 0;
        s.step_at(&mut t, &mut shells, &[VtInput::Bar(VtButton::Feed)], DAY, now);
        s.drops.push(VtDrop { x: 100.0, y: 372.0, shells: 5, larva: false, age: 0, kind: 4 });
        s.step_at(&mut t, &mut shells, &[VtInput::Bar(VtButton::Back)], DAY, now);
        assert_eq!((t.saved_at, t.transients.drops.len(), t.transients.feeders.len()), (now, 1, 1));
        let text = t.to_text();
        let mut back = VirtualTank::from_text(&text, 1);
        let s2 = VirtualScreen::new_at(&mut back, MtRand::new(4), DAY, now + 120);
        assert_eq!((s2.drops.len(), s2.board.feeders.len()), (1, 1));
        let mut back = VirtualTank::from_text(&text, 1);
        let s3 = VirtualScreen::new_at(&mut back, MtRand::new(4), DAY, now + 121);
        assert_eq!((s3.drops.len(), s3.board.feeders.len()), (0, 0));
        let mut back = VirtualTank::from_text(&text, 1);
        let s4 = VirtualScreen::new_at(&mut back, MtRand::new(4), DAY, now - 1);
        assert_eq!(s4.drops.len(), 0, "the clock went back");
    }

    /// FEED with more than one category needed opens the strip; a pick
    /// drops only what the census still needs.
    #[test]
    fn feed_strip_follows_the_census() {
        let mut t = VirtualTank::new(1);
        buy(&mut t, Species::Carnivore);
        buy(&mut t, Species::Starcatcher);
        let mut s = VirtualScreen::new(&mut t, MtRand::new(3), DAY);
        let mut shells = 0;
        s.step(&mut t, &mut shells, &[VtInput::Bar(VtButton::Feed)], DAY);
        assert!(s.feed_bar);
        s.step(&mut t, &mut shells, &[VtInput::Feed(1), VtInput::Feed(1)], DAY);
        assert_eq!(s.foods.len(), 1, "one star for one Starcatcher");
        s.step(&mut t, &mut shells, &[VtInput::Feed(2)], DAY);
        assert_eq!(s.foods.len(), 1, "nobody eats larvae");
        assert_eq!(s.food_short(&t), vec![0]);
        s.step(&mut t, &mut shells, &[VtInput::Bar(VtButton::Feed)], DAY);
        assert!(!s.feed_bar, "FEED again closes it");
    }

    /// Random play for several thousand ticks: clicks everywhere, every
    /// button, store purchases and sales, day changes. Nothing panics, the
    /// records and bodies stay in step, and the save text round-trips.
    #[test]
    fn random_play_smoke() {
        let mut t = VirtualTank::new(31337);
        let mut s = VirtualScreen::new(&mut t, MtRand::new(4), DAY);
        s.set_pets(&t, [true; PET_COUNT], 7);
        let mut r = MtRand::new(99);
        let mut shells = 60_000;
        let mut day = DAY;
        for tick in 0..12_000 {
            let mut inputs = Vec::new();
            let roll = r.next_range(100);
            let (x, y) = (r.next_range(640) as i32, r.next_range(480) as i32);
            match roll {
                0..=29 => inputs.push(VtInput::Click { x, y }),
                30..=32 => inputs.push(VtInput::Bar(VtButton::ALL[r.next_range(6) as usize])),
                33..=36 => inputs.push(VtInput::Feed(r.next_range(5) as i32)),
                37..=40 => inputs.push(VtInput::StoreBuy(r.next_range(9) as usize)),
                41..=43 => inputs.push(VtInput::StoreHover(Some(r.next_range(8) as usize))),
                44 => inputs.push(VtInput::StoreBack),
                45..=46 => inputs.push(VtInput::FishSelect(r.next_range(21) as usize)),
                47 => inputs.push(
                    [VtInput::FishHide, VtInput::FishSellHover(true), VtInput::ButtonDown]
                        [r.next_range(3) as usize],
                ),
                48 => inputs.push(VtInput::FishSell),
                49 => inputs.push(VtInput::FishHideAll),
                50 => inputs.push(VtInput::FishReturn),
                51..=60 => inputs.push(VtInput::DialogOk),
                61..=63 => inputs.push(VtInput::DialogCancel),
                64 => inputs.push(VtInput::FeedClose),
                65 => inputs.push(VtInput::PetToggle(r.next_range(25) as i32)),
                66 => inputs.push(VtInput::PetsReturn),
                67 => inputs.push(VtInput::SetupCheck(r.next_range(6) as usize)),
                68 => inputs.push(
                    [
                        VtInput::SetupPrev,
                        VtInput::SetupNext,
                        VtInput::SetupSell,
                        VtInput::SetupScreensaver,
                        VtInput::SetupReturn,
                        VtInput::FishRename,
                        VtInput::Enter,
                        VtInput::Backspace,
                    ][r.next_range(8) as usize],
                ),
                69..=72 => inputs.push(VtInput::Char(char::from(b'a' + r.next_range(26) as u8))),
                _ => {}
            }
            if tick % 3000 == 2999 {
                day += 1;
            }
            if s.step(&mut t, &mut shells, &inputs, day) == VtOut::Leave {
                // Back at the menu; come straight back in.
                s = VirtualScreen::new(&mut t, MtRand::new(tick), day);
                s.set_pets(&t, [true; PET_COUNT], 7);
                s.dialog = None;
            }
            assert!(t.fish.len() <= t.capacity());
            assert!(shells >= 0);
            assert!(t.pets.len() <= 7);
            assert!(s.text.chars().count() <= NAME_MAX);
            assert!(t.fish.iter().all(|f| !f.name.trim().is_empty()));
            for f in &t.fish {
                // Bodies follow the hide flags once the tank runs again.
                if !s.was_paused {
                    assert_eq!(s.body(f.id).is_some(), !f.hidden, "fish {}", f.id);
                }
                assert!((0..=6).contains(&f.mood) && (0..=3).contains(&f.feeds_today));
            }
            assert!(s.board.foods.len() <= 9);
        }
        assert!(!t.fish.is_empty(), "random play bought something");
        assert_eq!(VirtualTank::from_text(&t.to_text(), 0), t);
    }
}
