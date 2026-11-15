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

use sexy_core::rand::MtRand;

use crate::board::Board;
use crate::fish::Fish;
use crate::guppycruncher::Guppycruncher;
use crate::profile::PET_COUNT;
use crate::sound::{Played, Sound};
use crate::starcatcher::Starcatcher;
use crate::virtual_tank::{
    AWAY_CLEAR_SECONDS, DropEvent, FEEDS_PER_DAY, GodotRng, HUNGER_UNSET, NAME_MAX, PET_LIMIT,
    RECONCILE_TICKS, Species, VirtualTank, VtFish, clean_name, max_pellets, shells_of_kind,
};
use crate::vt_store::{self, OfferKind, Stock};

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
/// Clicks above this y aren't on the tank (`VV 820`; 113 with the feed bar).
pub const TANK_TOP: i32 = 68;
pub const TANK_TOP_FEED_BAR: i32 = 113;
/// Shells fall to here and stay (`VV 795`).
pub const SHELL_FLOOR: f64 = 372.0;
/// Ticks into the first visit for the hint line, and how long it shows
/// (`VV 782–785`).
pub const HINT_AT: u32 = 150;
pub const HINT_TICKS: i32 = 185;
pub const HINT: &str = "Here you'll be able to build your own custom fish tank!";
/// Fish-screen slots (`SLOT_X`/`SLOT_Y`, 20 = the Bubbulator capacity).
pub const FISH_SLOTS: usize = 20;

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

    /// Built yet? (All six are.)
    pub fn enabled(self) -> bool {
        true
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
    /// "Name Your Fish" for a store slot's fish (`VV _name_new_fish`): the
    /// typed name is [`VirtualScreen::text`]; OK buys.
    NameFish(usize),
    /// "Sell Fish?" for a fish id.
    SellFish(u32),
}

impl VtDialog {
    /// Two buttons (OK/Cancel-style) or one.
    pub fn two_buttons(&self) -> bool {
        matches!(
            self,
            VtDialog::ConfirmBuy(_) | VtDialog::NameFish(_) | VtDialog::SellFish(_)
        )
    }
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
    /// Fish screen: Rename (`VV _begin_rename`): edit the selected fish's
    /// name; Enter keeps it, any other fish-screen input drops the edit.
    FishRename,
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

    /// `VV _check_enabled`: the upgrade ones only once bought.
    pub fn enabled(self, tank: &VirtualTank) -> bool {
        match self {
            SetupCheck::ShowBubbulator => tank.upgrades.bubbulator,
            SetupCheck::AlienAttractor => tank.upgrades.alien_attractor,
            _ => true,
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

    fn flip(self, tank: &mut VirtualTank) {
        let s = &mut tank.settings;
        let v = match self {
            SetupCheck::ShowNames => &mut s.show_names,
            SetupCheck::ShowBubbulator => &mut s.show_bubbulator,
            SetupCheck::AlienAttractor => &mut s.alien_attractor,
            SetupCheck::AllowShellDrops => &mut s.allow_shell_drops,
            SetupCheck::AlwaysShowHungry => &mut s.always_show_hungry,
        };
        *v ^= true;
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
    /// "Thanks for shopping" countdown.
    pub thanks: i32,
    /// Fish screen: the selected slot.
    pub selected: usize,
    /// Ticks shown (all views).
    pub ticks: u32,
    /// The text being typed (the name dialog or a rename), at most
    /// [`NAME_MAX`] characters.
    pub text: String,
    /// Fish screen: the Rename line edit is open on the selected fish.
    pub renaming: bool,
    /// The profile's earned pets and the display limit ([`Self::set_pets`]).
    pub pets_owned: [bool; PET_COUNT],
    pub pet_limit: usize,
    /// Pets screen: the owned pet under the mouse.
    pub pet_hover: Option<i32>,
    /// Tank Setup: what the mouse is over.
    pub setup_hover: Option<SetupSpot>,
    pub hint: i32,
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
            selected: 0,
            ticks: 0,
            text: String::new(),
            renaming: false,
            pets_owned: [false; PET_COUNT],
            pet_limit: PET_LIMIT,
            pet_hover: None,
            setup_hover: None,
            hint: 0,
            dirty: true,
            twin_built: false,
            now,
            was_paused: false,
            baby_suffix: String::new(),
        };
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

    /// The profile's pets (`PR earned_pets`) and display limit
    /// ([`crate::virtual_tank::pet_limit`]); puts the displayed, owned pets
    /// in the tank. The game calls this on entering.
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

    pub fn owns_pet(&self, id: i32) -> bool {
        usize::try_from(id)
            .ok()
            .and_then(|i| self.pets_owned.get(i))
            .copied()
            .unwrap_or(false)
    }

    /// The pets screen's info card (`VV _draw_pets`): the hovered owned
    /// pet, else the first displayed one, else how many more may go in.
    pub fn pet_card(&self, tank: &VirtualTank) -> PetCard {
        if let Some(id) = self.pet_hover.filter(|&id| self.owns_pet(id)) {
            return PetCard::Pet(id);
        }
        if let Some(&id) = tank.pets.first() {
            return PetCard::Pet(id);
        }
        let left = self.pet_limit.saturating_sub(tank.pets.len());
        if left > 0 {
            PetCard::Choose(left)
        } else {
            PetCard::Full
        }
    }

    /// Tank Setup's help line for the current pointer spot.
    pub fn setup_help(&self) -> SetupHelp {
        setup_help(self.setup_hover)
    }

    /// Text entry into [`Self::text`] (a `LineEdit` with `max_length` 32:
    /// control characters are ignored).
    fn type_text(&mut self, i: VtInput) {
        match i {
            VtInput::Char(c) if !c.is_control() && self.text.chars().count() < NAME_MAX => {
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
        self.ticks += 1;
        self.now = now;
        if day != self.day {
            // The fish reconcile on their own cadence (every 2048 board
            // ticks, on unpause, at each meal), not at midnight.
            self.day = day;
            if let Some(s) = &mut self.stock {
                // The stock changes at midnight even with the store open.
                *s = Self::stock_for(tank, day);
            }
            self.dirty = true;
        }
        // The thank-you counts down before this tick's inputs, so a purchase
        // shows it for the full 108 ticks (`VV 755` runs ahead of the next
        // purchase; remaster: C47, T3551).
        if self.thanks > 0 {
            self.thanks -= 1;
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
            self.hover_ticks += 1;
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
        // The hint counts down on later ticks only (`VV 782–785`; remaster:
        // C20, T3519).
        if self.ticks == HINT_AT && *shells == 0 {
            self.hint = HINT_TICKS;
        } else if self.hint > 0 {
            self.hint -= 1;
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

    fn stock_for(tank: &VirtualTank, day: i64) -> Stock {
        vt_store::build(
            day,
            tank.store_seed,
            &tank.upgrades,
            &tank.owned_backdrops,
            &tank.owned_specials(),
        )
    }

    fn input(&mut self, tank: &mut VirtualTank, shells: &mut i32, i: VtInput) -> VtOut {
        if let Some(d) = self.dialog.clone() {
            let naming = matches!(d, VtDialog::NameFish(_));
            match i {
                VtInput::Char(_) | VtInput::Backspace if naming => self.type_text(i),
                VtInput::DialogOk | VtInput::Enter if naming || i == VtInput::DialogOk => {
                    self.dialog = None;
                    match d {
                        VtDialog::ConfirmBuy(slot) => self.buy(tank, shells, slot),
                        VtDialog::NameFish(slot) => {
                            // `VV _name_new_fish`: buy, then a non-blank
                            // typed name (trimmed) replaces the default.
                            let before = tank.fish.len();
                            self.buy(tank, shells, slot);
                            if tank.fish.len() > before
                                && let Some(name) = clean_name(&self.text)
                                && let Some(f) = tank.fish.last_mut()
                            {
                                f.name = name;
                            }
                            self.text.clear();
                        }
                        VtDialog::SellFish(id) if tank.sell(id, shells, self.now) => {
                            self.despawn(id);
                            self.sound(Sound::Buy);
                            self.dirty = true;
                        }
                        _ => {}
                    }
                }
                VtInput::DialogCancel => {
                    self.dialog = None;
                    self.text.clear();
                }
                _ => {}
            }
            return VtOut::Stay;
        }
        // The fish screen's Rename edit takes the keys; anything else on the
        // fish screen rebuilds it and drops the edit (`VV _show_screen`).
        if self.renaming {
            match i {
                VtInput::Char(_) | VtInput::Backspace => {
                    self.type_text(i);
                    return VtOut::Stay;
                }
                VtInput::Enter => {
                    // `text_submitted`: a non-blank name (trimmed) is kept.
                    self.renaming = false;
                    if let Some(name) = clean_name(&self.text)
                        && let Some(f) = tank.fish.get_mut(self.selected)
                    {
                        f.name = name;
                    }
                    self.text.clear();
                    self.dirty = true;
                    return VtOut::Stay;
                }
                VtInput::DialogCancel => {
                    self.renaming = false;
                    self.text.clear();
                    return VtOut::Stay;
                }
                VtInput::FishRename | VtInput::StoreHover(_) => return VtOut::Stay,
                _ => {
                    self.renaming = false;
                    self.text.clear();
                }
            }
        }
        match (self.view, i) {
            (VtView::Tank, VtInput::Bar(b)) => match b {
                VtButton::Store => {
                    self.view = VtView::Store;
                    self.stock = Some(Self::stock_for(tank, self.day));
                    self.hover = None;
                    self.hover_ticks = 0;
                    self.thanks = 0;
                }
                VtButton::Fish => {
                    self.view = VtView::Fish;
                    self.selected = 0;
                }
                VtButton::Feed => self.feed_press(tank),
                VtButton::Back => return VtOut::Leave,
                VtButton::Pets => {
                    self.view = VtView::Pets;
                    self.pet_hover = None;
                }
                VtButton::Tank => {
                    self.view = VtView::Setup;
                    self.setup_hover = None;
                }
            },
            (VtView::Tank, VtInput::Click { x, y }) => self.click(tank, shells, x, y),
            (VtView::Tank, VtInput::Feed(o)) if self.feed_bar => self.drop_special(tank, o),
            (VtView::Tank, VtInput::FeedClose) => self.feed_bar = false,
            (VtView::Store, VtInput::StoreHover(h)) => {
                if h != self.hover {
                    self.hover = h;
                    self.hover_ticks = 0;
                }
            }
            (VtView::Store, VtInput::StoreBuy(slot)) => self.try_buy(tank, shells, slot),
            (VtView::Store, VtInput::StoreBack) => {
                self.view = VtView::Tank;
                self.stock = None;
            }
            // An empty slot changes nothing (`VV _build_fish_setup`; remaster:
            // C48, T3589).
            (VtView::Fish, VtInput::FishSelect(k)) if k < tank.fish.len() => self.selected = k,
            (VtView::Fish, VtInput::FishHide) => {
                if let Some(f) = tank.fish.get_mut(self.selected) {
                    f.hidden ^= true;
                    self.dirty = true;
                }
            }
            (VtView::Fish, VtInput::FishSell) => {
                if let Some(f) = tank.fish.get(self.selected) {
                    self.dialog = Some(VtDialog::SellFish(f.id));
                }
            }
            (VtView::Fish, VtInput::FishHideAll) => {
                let any_shown = tank.fish.iter().any(|f| !f.hidden);
                for f in &mut tank.fish {
                    f.hidden = any_shown;
                }
                self.dirty = true;
            }
            (VtView::Fish, VtInput::FishReturn) => {
                self.view = VtView::Tank;
                self.dirty = true;
            }
            (VtView::Fish, VtInput::FishRename) => {
                if let Some(f) = tank.fish.get(self.selected) {
                    // The edit opens on the current name.
                    self.text = f.name.chars().take(NAME_MAX).collect();
                    self.renaming = true;
                }
            }
            (VtView::Pets, VtInput::PetHover(h)) => self.pet_hover = h,
            (VtView::Pets, VtInput::PetToggle(id)) if self.owns_pet(id) => {
                // remaster: a click when the tank is full of pets does
                // nothing (no sound).
                if tank.toggle_pet(id, self.pet_limit) {
                    self.dirty = true;
                }
            }
            (VtView::Pets, VtInput::PetsReturn) => {
                self.view = VtView::Tank;
                self.respawn_pets(tank);
                self.dirty = true;
            }
            (VtView::Setup, VtInput::SetupHover(h)) => self.setup_hover = h,
            (VtView::Setup, VtInput::SetupCheck(k)) => {
                if let Some(c) = SETUP_CHECKS.get(k).copied()
                    && c.enabled(tank)
                {
                    c.flip(tank);
                    self.dirty = true;
                }
            }
            (VtView::Setup, VtInput::SetupScreensaver) => {
                // remaster: only the flag (spec §1.2); no OS screensaver.
                tank.settings.screensaver ^= true;
                self.dirty = true;
            }
            (VtView::Setup, VtInput::SetupPrev) => {
                tank.cycle_backdrop(-1);
                self.dirty = true;
            }
            (VtView::Setup, VtInput::SetupNext) => {
                tank.cycle_backdrop(1);
                self.dirty = true;
            }
            (VtView::Setup, VtInput::SetupSell) => {
                // remaster: no confirmation, and the BUY sound plays even
                // when the sale is refused (`VV _build_setup`). Deluxe asks
                // "Are you sure that you want to sell this backdrop?" and
                // refuses the last one with "Not Allowed" (exe strings).
                let id = tank.selected_backdrop;
                tank.sell_backdrop(id, shells);
                self.sound(Sound::Buy);
                self.dirty = true;
            }
            (VtView::Setup, VtInput::SetupReturn) => {
                self.view = VtView::Tank;
                self.dirty = true;
            }
            _ => {}
        }
        VtOut::Stay
    }

    /// A click on the tank (`VV _gui_input`): a shell or larva within 26 px
    /// of its centre is collected; otherwise, with fish in the tank, a free
    /// pellet drops.
    fn click(&mut self, tank: &mut VirtualTank, shells: &mut i32, x: i32, y: i32) {
        let top = if self.feed_bar {
            TANK_TOP_FEED_BAR
        } else {
            TANK_TOP
        };
        if y < top {
            return;
        }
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
            // remaster: picking up a shell is silent in the remaster; the
            // Adventure's collect sound for a shell-sized coin.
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

    /// A store slot clicked (`VV _buy`): sold → nothing; too poor → buzzer
    /// and "Not Enough Shells"; a fish into a full tank → buzzer and
    /// "Fishtank is Full"; else "Confirm Purchase".
    fn try_buy(&mut self, tank: &VirtualTank, shells: &i32, slot: usize) {
        let Some(offer) = self.stock.as_ref().and_then(|s| s.slots.get(slot)) else {
            return;
        };
        if tank.sold(self.day, slot) {
            return;
        }
        if *shells < offer.price {
            self.sound(Sound::Buzzer);
            self.dialog = Some(VtDialog::NotEnoughShells(slot));
        } else if matches!(offer.kind, OfferKind::Fish(_)) && tank.fish.len() >= tank.capacity() {
            self.sound(Sound::Buzzer);
            self.dialog = Some(VtDialog::TankFull);
        } else if matches!(offer.kind, OfferKind::Fish(_)) {
            self.text.clear();
            self.dialog = Some(VtDialog::NameFish(slot));
        } else {
            self.dialog = Some(VtDialog::ConfirmBuy(slot));
        }
    }

    fn buy(&mut self, tank: &mut VirtualTank, shells: &mut i32, slot: usize) {
        let Some(offer) = self.stock.as_ref().and_then(|s| s.slots.get(slot)).cloned() else {
            return;
        };
        self.finish_buy(tank, shells, &offer, Some(slot));
    }

    /// Buy `offer` (`VV _finish_buy`): bought → the slot (if any) sold,
    /// BUY and the thanks line; refused → buzzer and the model's reason
    /// floating at (220, 300), no dialog.
    pub fn finish_buy(
        &mut self,
        tank: &mut VirtualTank,
        shells: &mut i32,
        offer: &vt_store::Offer,
        slot: Option<usize>,
    ) {
        match tank.buy_at(offer, shells, self.day, self.now, &mut self.board.global_rng) {
            Ok(id) => {
                if let Some(slot) = slot {
                    tank.mark_sold(self.day, slot);
                }
                if let Some(f) = id.and_then(|id| tank.fish(id)).cloned() {
                    self.spawn(&f);
                }
                self.sound(Sound::Buy);
                self.thanks = vt_store::THANKS_TICKS;
                self.dirty = true;
            }
            Err(e) => {
                self.sound(Sound::Buzzer);
                self.popups.push(Popup {
                    x: 220,
                    y: 300,
                    shells: 0,
                    age: 0,
                    reason: Some(e.reason()),
                });
            }
        }
    }

    /// The shopkeeper's current line, if she's speaking.
    pub fn speech(&self, tank: &VirtualTank) -> Option<String> {
        if self.thanks > 0 {
            return Some(vt_store::THANKS.into());
        }
        let slot = self.hover?;
        if self.hover_ticks < vt_store::HOVER_TICKS {
            return None;
        }
        let o = self.stock.as_ref()?.slots.get(slot)?;
        Some(vt_store::speech(o, tank.sold(self.day, slot)))
    }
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
        s.step(
            &mut t,
            &mut shells,
            &[VtInput::Click { x: 300, y: 200 }],
            DAY,
        );
        assert_eq!(s.board.foods.len(), 1, "a free pellet, fish or not");
        assert_eq!(shells, 0);
        assert_eq!(s.board.tick, 2);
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
        // One category needed (feeder guppies): FEED drops it directly.
        s.step(&mut t, &mut shells, &[VtInput::Bar(VtButton::Feed)], DAY);
        assert!(!s.feed_bar);
        assert_eq!(s.board.feeders.len(), 1);
        // The census is met: no second feeder.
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
        let mut shells = 20;
        s.step(&mut t, &mut shells, &[VtInput::Bar(VtButton::Store)], DAY);
        assert_eq!(s.view, VtView::Store);
        // 20 shells can't buy a 25-shell guppy.
        s.step(&mut t, &mut shells, &[VtInput::StoreBuy(0)], DAY);
        assert_eq!(s.dialog, Some(VtDialog::NotEnoughShells(0)));
        assert!(s.board.sounds.iter().any(|p| p.sound == Sound::Buzzer));
        s.step(&mut t, &mut shells, &[VtInput::DialogOk], DAY);
        shells = 125;
        s.step(&mut t, &mut shells, &[VtInput::StoreBuy(0)], DAY);
        assert_eq!(s.dialog, Some(VtDialog::NameFish(0)));
        s.step(&mut t, &mut shells, &[VtInput::DialogOk], DAY);
        assert_eq!((t.fish.len(), shells), (1, 100));
        assert!(t.sold(DAY, 0));
        assert_eq!(s.speech(&t).as_deref(), Some(vt_store::THANKS));
        // A sold slot ignores clicks until tomorrow.
        s.step(&mut t, &mut shells, &[VtInput::StoreBuy(0)], DAY);
        assert!(s.dialog.is_none());
        s.step(&mut t, &mut shells, &[VtInput::StoreBuy(0)], DAY + 1);
        assert_eq!(s.dialog, Some(VtDialog::NameFish(0)));
        s.step(&mut t, &mut shells, &[VtInput::DialogCancel], DAY + 1);
        // The fish is in the tank on return; selling refunds it.
        s.step(&mut t, &mut shells, &[VtInput::StoreBack], DAY + 1);
        let id = t.fish[0].id;
        assert!(s.body(id).is_some());
        s.step(
            &mut t,
            &mut shells,
            &[VtInput::Bar(VtButton::Fish)],
            DAY + 1,
        );
        s.step(&mut t, &mut shells, &[VtInput::FishHide], DAY + 1);
        assert!(t.fish[0].hidden);
        s.step(&mut t, &mut shells, &[VtInput::FishSell], DAY + 1);
        assert_eq!(s.dialog, Some(VtDialog::SellFish(id)));
        s.step(&mut t, &mut shells, &[VtInput::DialogOk], DAY + 1);
        assert_eq!((t.fish.len(), shells), (0, 125));
        assert!(s.body(id).is_none());
        assert_eq!(
            s.step(
                &mut t,
                &mut shells,
                &[VtInput::FishReturn, VtInput::Bar(VtButton::Back)],
                DAY + 1
            ),
            VtOut::Leave
        );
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

    /// T3551/T3561–T3564: buying a fish asks for its name; OK buys and a
    /// non-blank typed name, trimmed, replaces the default.
    #[test]
    fn naming_a_fish_when_buying_it() {
        for (input, want) in [
            ("Bubbles", "Bubbles"),
            ("  Finn  ", "Finn"),
            ("", "Guppy"),
            ("   ", "Guppy"),
        ] {
            let mut t = VirtualTank::new(12_345);
            let mut s = VirtualScreen::new(&mut t, MtRand::new(5), DAY);
            s.dialog = None;
            let mut shells = 1000;
            s.step(&mut t, &mut shells, &[VtInput::Bar(VtButton::Store)], DAY);
            s.step(&mut t, &mut shells, &[VtInput::StoreBuy(0)], DAY);
            assert_eq!(s.dialog, Some(VtDialog::NameFish(0)));
            // Keys typed while the dialog is up go into the name; the tank
            // and other inputs wait.
            s.step(&mut t, &mut shells, &typed(input), DAY);
            assert_eq!(s.text, input);
            s.step(&mut t, &mut shells, &[VtInput::DialogOk], DAY);
            assert_eq!((t.fish.len(), shells), (1, 975));
            assert_eq!(t.fish[0].name, want);
            assert!(t.sold(DAY, 0));
            assert!(s.thanks > 0, "thanks for shopping");
        }
        // Enter is OK; Backspace edits; Cancel buys nothing; 32 at most.
        let mut t = VirtualTank::new(12_345);
        let mut s = VirtualScreen::new(&mut t, MtRand::new(5), DAY);
        s.dialog = None;
        let mut shells = 1000;
        s.step(&mut t, &mut shells, &[VtInput::Bar(VtButton::Store)], DAY);
        s.step(&mut t, &mut shells, &[VtInput::StoreBuy(1)], DAY);
        s.step(&mut t, &mut shells, &[VtInput::DialogCancel], DAY);
        assert_eq!((t.fish.len(), shells), (0, 1000));
        s.step(&mut t, &mut shells, &[VtInput::StoreBuy(1)], DAY);
        assert!(s.text.is_empty(), "a new dialog starts empty");
        let mut keys = typed(&"x".repeat(40));
        keys.push(VtInput::Backspace);
        keys.extend(typed("yz"));
        keys.push(VtInput::Enter);
        s.step(&mut t, &mut shells, &keys, DAY);
        assert_eq!(t.fish[0].name, format!("{}y", "x".repeat(31)), "32 at most");
        assert_eq!(t.fish[0].species, Species::Carnivore);
        // Upgrades and backdrops still just confirm.
        s.step(&mut t, &mut shells, &[VtInput::StoreBuy(2)], DAY);
        assert!(matches!(
            s.dialog,
            Some(VtDialog::ConfirmBuy(2) | VtDialog::NotEnoughShells(2))
        ));
    }

    /// T3592–T3594: Rename on the fish screen; Enter keeps a non-blank,
    /// trimmed name; leaving the edit drops it.
    #[test]
    fn renaming_on_the_fish_screen() {
        for (input, want) in [
            (" Nemo ", "Nemo"),
            ("   ", "Guppy"),
            (
                "A name that is exactly 32 chars!",
                "A name that is exactly 32 chars!",
            ),
        ] {
            let mut t = VirtualTank::new(1);
            buy(&mut t, Species::Guppy);
            let mut s = VirtualScreen::new(&mut t, MtRand::new(2), DAY);
            let mut shells = 0;
            s.step(&mut t, &mut shells, &[VtInput::Bar(VtButton::Fish)], DAY);
            s.step(&mut t, &mut shells, &[VtInput::FishRename], DAY);
            assert!(s.renaming);
            assert_eq!(s.text, "Guppy", "the edit opens on the name");
            let mut keys = vec![VtInput::Backspace; 5];
            keys.extend(typed(input));
            keys.push(VtInput::Enter);
            s.step(&mut t, &mut shells, &keys, DAY);
            assert!(!s.renaming);
            assert_eq!(t.fish[0].name, want);
        }
        // Another button drops the edit unchanged.
        let mut t = VirtualTank::new(1);
        buy(&mut t, Species::Guppy);
        let mut s = VirtualScreen::new(&mut t, MtRand::new(2), DAY);
        let mut shells = 0;
        s.step(&mut t, &mut shells, &[VtInput::Bar(VtButton::Fish)], DAY);
        let mut keys = vec![VtInput::FishRename];
        keys.extend(typed("Zed"));
        keys.push(VtInput::FishHide);
        keys.push(VtInput::Enter);
        s.step(&mut t, &mut shells, &keys, DAY);
        assert_eq!(t.fish[0].name, "Guppy");
        assert!(t.fish[0].hidden, "the button still acts");
        // The name survives the save.
        t.fish[0].name = "Nemo".into();
        assert_eq!(VirtualTank::from_text(&t.to_text(), 0).fish[0].name, "Nemo");
    }

    fn owned(ids: &[i32]) -> [bool; PET_COUNT] {
        let mut o = [false; PET_COUNT];
        for &i in ids {
            o[i as usize] = true;
        }
        o
    }

    /// T3602–T3607, T2541: the pets screen toggles owned pets in and out
    /// up to the limit, the card follows the hover, and the chosen pets
    /// swim in the tank afterwards.
    #[test]
    fn pets_screen_and_pets_in_the_tank() {
        let mut t = VirtualTank::new(1);
        buy(&mut t, Species::Guppy);
        let mut s = VirtualScreen::new(&mut t, MtRand::new(2), DAY);
        s.set_pets(&t, owned(&[0, 2, 3, 4, 19]), 3);
        let mut shells = 0;
        s.step(&mut t, &mut shells, &[VtInput::Bar(VtButton::Pets)], DAY);
        assert_eq!(s.view, VtView::Pets);
        assert_eq!(s.pet_card(&t), PetCard::Choose(3));
        // An unowned pet can't be clicked in.
        s.step(&mut t, &mut shells, &[VtInput::PetToggle(1)], DAY);
        assert!(t.pets.is_empty());
        for id in [0, 2, 3, 4] {
            s.step(&mut t, &mut shells, &[VtInput::PetToggle(id)], DAY);
        }
        assert_eq!(t.pets, vec![0, 2, 3], "the limit is 3");
        assert_eq!(s.pet_card(&t), PetCard::Pet(0), "the first displayed");
        s.step(&mut t, &mut shells, &[VtInput::PetHover(Some(4))], DAY);
        assert_eq!(s.pet_card(&t), PetCard::Pet(4), "the hovered one");
        s.step(&mut t, &mut shells, &[VtInput::PetHover(Some(1))], DAY);
        assert_eq!(s.pet_card(&t), PetCard::Pet(0), "unowned isn't shown");
        s.step(&mut t, &mut shells, &[VtInput::PetToggle(2)], DAY);
        assert_eq!(t.pets, vec![0, 3]);
        s.step(&mut t, &mut shells, &[VtInput::PetToggle(19)], DAY);
        assert_eq!(t.pets, vec![0, 3, 19]);
        s.pet_hover = None;
        t.pets.clear();
        assert_eq!(s.pet_card(&t), PetCard::Choose(3));
        t.pets = vec![0, 3, 19];
        // The sim paused on this screen: no pets yet on the board.
        assert!(s.board.pets.is_empty() && s.board.fish_pets.is_empty());
        s.step(&mut t, &mut shells, &[VtInput::PetsReturn], DAY);
        assert_eq!(s.view, VtView::Tank);
        assert_eq!(s.board.pets.len(), 1, "Stinky");
        assert_eq!(s.board.fish_pets.len(), 2, "Prego, Presto");
        let x0 = s.board.pets[0].x;
        for _ in 0..600 {
            s.step(&mut t, &mut shells, &[], DAY);
        }
        assert_ne!(s.board.pets[0].x, x0, "Stinky moves");
        // The 7-pet limit.
        t.pets.clear();
        s.set_pets(&t, [true; PET_COUNT], crate::virtual_tank::pet_limit(6));
        s.step(&mut t, &mut shells, &[VtInput::Bar(VtButton::Pets)], DAY);
        let all: Vec<VtInput> = (0..10).map(VtInput::PetToggle).collect();
        s.step(&mut t, &mut shells, &all, DAY);
        assert_eq!(t.pets.len(), 7);
        assert_eq!(s.pet_card(&t), PetCard::Pet(0));
        s.pet_hover = None;
        assert_eq!(crate::virtual_tank::pet_limit(5), 3);
        s.step(&mut t, &mut shells, &[VtInput::PetsReturn], DAY);
        assert_eq!(s.board.pets.len() + s.board.fish_pets.len(), 7);
        // Saved and back.
        let back = VirtualTank::from_text(&t.to_text(), 0);
        assert_eq!(back.pets, t.pets);
    }

    /// T3608–T3616, T3619–T3629: Tank Setup's checkboxes, Screensaver,
    /// Prev/Next, Sell, Return and help lines.
    #[test]
    fn tank_setup_screen() {
        let mut t = VirtualTank::new(1);
        let mut s = VirtualScreen::new(&mut t, MtRand::new(2), DAY);
        s.dialog = None;
        let mut shells = 0;
        s.step(&mut t, &mut shells, &[VtInput::Bar(VtButton::Tank)], DAY);
        assert_eq!(s.view, VtView::Setup);
        // Greyed until bought: Show Bubbulator, Enable Alien Attractor.
        for k in [1, 2] {
            s.step(&mut t, &mut shells, &[VtInput::SetupCheck(k)], DAY);
            assert!(!SETUP_CHECKS[k].get(&t) && !SETUP_CHECKS[k].enabled(&t));
        }
        t.upgrades.bubbulator = true;
        t.upgrades.alien_attractor = true;
        for (k, c) in SETUP_CHECKS.into_iter().enumerate() {
            let v = c.get(&t);
            s.step(&mut t, &mut shells, &[VtInput::SetupCheck(k)], DAY);
            assert_eq!(c.get(&t), !v, "{c:?}");
            s.step(&mut t, &mut shells, &[VtInput::SetupCheck(k)], DAY);
            assert_eq!(c.get(&t), v, "{c:?}");
        }
        s.step(&mut t, &mut shells, &[VtInput::SetupScreensaver], DAY);
        assert!(t.settings.screensaver);
        s.step(&mut t, &mut shells, &[VtInput::SetupScreensaver], DAY);
        assert!(!t.settings.screensaver);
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
        // Sell the shown one: +10000, back to the first owned.
        s.step(&mut t, &mut shells, &[VtInput::SetupSell], DAY);
        assert_eq!((shells, t.selected_backdrop), (10_000, 0));
        assert_eq!(t.owned_backdrops, vec![0, 4]);
        assert!(s.board.sounds.iter().any(|p| p.sound == Sound::Buy));
        // Help lines by pointer spot.
        for (spot, help) in [
            (None, SetupHelp::Welcome),
            (
                Some(SetupSpot::Check(0)),
                SetupHelp::Check(SetupCheck::ShowNames),
            ),
            (
                Some(SetupSpot::Check(4)),
                SetupHelp::Check(SetupCheck::AlwaysShowHungry),
            ),
            (Some(SetupSpot::Screensaver), SetupHelp::Screensaver),
            (Some(SetupSpot::Sell), SetupHelp::Sell),
            (Some(SetupSpot::Prev), SetupHelp::Backdrop),
            (Some(SetupSpot::Next), SetupHelp::Backdrop),
        ] {
            s.step(&mut t, &mut shells, &[VtInput::SetupHover(spot)], DAY);
            assert_eq!(s.setup_help(), help);
        }
        let ticks = s.board.tick;
        s.step(&mut t, &mut shells, &[VtInput::SetupReturn], DAY);
        assert_eq!(s.view, VtView::Tank);
        assert_eq!(s.board.tick, ticks + 1, "the tank runs again");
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
        s.step(&mut t, &mut shells, &[VtInput::FishHide], DAY);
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
                47 => inputs.push(VtInput::FishHide),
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
