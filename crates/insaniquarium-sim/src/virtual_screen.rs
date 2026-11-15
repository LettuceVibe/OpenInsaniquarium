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
    FEEDS_PER_DAY, GodotRng, MAX_FEEDERS, MAX_PELLETS, NAME_MAX, PET_LIMIT, Species,
    VirtualTank, VtFish, clean_name,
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
}

impl VirtualScreen {
    /// Enter the Virtual Tank on `day` (`VV _ready`): reconcile every
    /// fish, build the board with each owned fish, and the welcome dialog
    /// when the tank is empty.
    pub fn new(tank: &mut VirtualTank, mut rng: MtRand, day: i64) -> Self {
        tank.reconcile_all(day);
        let seed = rng.next_u31();
        let mut board = Board::new(MtRand::new(seed), MtRand::new(rng.next_u31()));
        board.virtual_mode = true;
        board.max_food = MAX_PELLETS as i32;
        board.wave_kind = 0;
        // No alien waves, and the weapon at level 2 (`VV _nb_ensure`).
        board.wave_countdown = 1 << 30;
        board.laser = 2;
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
        };
        for f in &tank.fish {
            s.spawn(f);
        }
        s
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
                    b.starcatchers.push(s);
                } else {
                    let mut g = Guppycruncher::bought(&mut b.rng);
                    (g.x, g.y, g.splash, g.vt_id) = (fx, fy, 0, f.id);
                    (g.widget_x, g.widget_y) = (x, y);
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
                if sp.grows() {
                    fish.stage = f.stage.clamp(0, 2);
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
        for f in &tank.fish {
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
    /// Adventure).
    pub fn step(
        &mut self,
        tank: &mut VirtualTank,
        shells: &mut i32,
        inputs: &[VtInput],
        day: i64,
    ) -> VtOut {
        // Clears last tick's sounds.
        self.board.apply_inputs(&[]);
        self.ticks += 1;
        if day != self.day {
            self.day = day;
            tank.reconcile_all(day);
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
        if self.view != VtView::Tank || self.dialog.is_some() {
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
        self.board.update();
        // Meals → the records (`VV _nb_meals`): credited up to 3 a day.
        let nutrition = i32::from(tank.upgrades.food_upgrade);
        for id in std::mem::take(&mut self.board.vt_meals) {
            let Some(f) = tank.fish_mut(id) else { continue };
            let stage = f.stage;
            if let Some(reward) = f.feed(self.day, nutrition) {
                self.dirty = true;
                let ((x, y), grew) = (f.centre(), f.stage != stage);
                if reward > 0 {
                    // The Starcatcher's 5 shells drop at (x + 5, y − 12) from
                    // its centre (`VV 1180`; remaster: C46).
                    self.drops.push(VtDrop {
                        x: f64::from(x + 5),
                        y: f64::from(y - 12),
                        shells: reward,
                        larva: false,
                        age: 0,
                    });
                }
                if grew {
                    self.grow_body(id, stage + 1);
                }
            }
        }
        // The records follow their bodies, and take their facing and
        // animation column (`VV _nb_step`'s `vx`, `frame`).
        for f in &mut tank.fish {
            if let Some((x, y)) = body_of(&self.board, f.id) {
                (f.x, f.y) = (x, y);
            }
            if let Some((vx, frame)) = motion_of(&self.board, f.id) {
                (f.vx, f.frame) = (vx, frame);
            }
        }
        for e in tank.tick_drops(&mut self.vt_rng) {
            self.drops.push(VtDrop {
                x: f64::from(e.x),
                y: f64::from(e.y),
                shells: e.shells,
                larva: e.larva,
                age: 0,
            });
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
        out
    }

    /// `VM step_feeding`: every record with meals left today and a food of
    /// its option in the water moves toward the nearest one (0.55 / 0.45
    /// px along the unit vector; the remaster moves the record and
    /// teleports its twin, here the body moves and the record follows),
    /// and eats it when it was within 24 px: the meal is credited with the
    /// food's nutrition and the Starcatcher's 5-shell reward drops at its
    /// centre + (5, −12). A food nobody accepts sinks on.
    fn step_feeding(&mut self, tank: &mut VirtualTank) {
        for k in 0..tank.fish.len() {
            if self.foods.is_empty() {
                break;
            }
            let f = &tank.fish[k];
            if f.feeds_today >= FEEDS_PER_DAY {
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
            let stage = f.stage;
            let Some(reward) = f.feed(self.day, fd.nutrition) else {
                continue;
            };
            let grew = f.stage != stage;
            self.foods.remove(t);
            self.dirty = true;
            if reward > 0 {
                self.drops.push(VtDrop {
                    x: nx + half + 5.0,
                    y: ny + half - 12.0,
                    shells: reward,
                    larva: false,
                    age: 0,
                });
            }
            if grew {
                self.grow_body(id, stage + 1);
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

    fn grow_body(&mut self, id: u32, stage: i32) {
        let b = &mut self.board;
        if let Some(f) = b
            .guppies
            .iter_mut()
            .chain(&mut b.breeders)
            .find(|f| f.vt_id == id)
        {
            f.stage = stage.clamp(0, 2);
            f.pulse_timer = 10;
        }
        self.sound(Sound::Grow);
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
                        VtDialog::SellFish(id) if tank.sell(id, shells) => {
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
                VtButton::Feed => self.feed_bar ^= true,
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
        if !tank.fish.is_empty() {
            // `VV 847`: `_nb_ensure`, then the pellet.
            self.twin_built = true;
            // The board's food quality follows the upgrade (`VV 848`).
            self.board.food_level = i32::from(tank.upgrades.food_upgrade);
            self.board.vt_drop_pellet(x, y, self.board.food_level, MAX_PELLETS);
        }
    }

    /// A feed-bar food (`VV _drop_special` 293–310): option 0 is a feeder
    /// guppy at `x = 60 + r·440` (at most 4); options 1–7 a [`VtFood`] at
    /// `x = 71 + r·475` (inside the tank with 40 px margins), y 120, with
    /// no limit. DROPFOOD either way.
    pub fn drop_special(&mut self, tank: &VirtualTank, option: i32) {
        if option == 0 {
            // `VV 296`: `_nb_ensure` before counting the feeders.
            self.twin_built = true;
            if self.board.feeders.len() < MAX_FEEDERS {
                let x = 60.0 + f64::from(self.vt_rng.randf()) * 440.0;
                self.board.vt_add_feeder(x);
            }
            return;
        }
        let x = 31.0 + 40.0 + f64::from(self.vt_rng.randf()) * (555.0 - 80.0);
        self.foods.push(VtFood {
            x,
            y: FOOD_TOP,
            nutrition: i32::from(tank.upgrades.food_upgrade),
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
        match tank.buy(offer, shells, self.day, &mut self.rng) {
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
    fn empty_tank_welcomes_and_pellets_need_fish() {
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
        assert!(s.board.foods.is_empty(), "no fish, no food");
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
        assert!(s.board.guppies[0].hunger >= 5);
    }

    #[test]
    fn carnivore_eats_feeders_only_and_owned_fish_never_die() {
        let mut t = VirtualTank::new(1);
        let gid = buy(&mut t, Species::Guppy);
        let cid = buy(&mut t, Species::Carnivore);
        let mut s = VirtualScreen::new(&mut t, MtRand::new(5), DAY);
        let mut shells = 0;
        s.board.carnivores[0].hunger = 50;
        s.step(&mut t, &mut shells, &[VtInput::Bar(VtButton::Feed)], DAY);
        assert!(s.feed_bar);
        s.step(&mut t, &mut shells, &[VtInput::Feed(0)], DAY);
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
        // Thousands of ticks without food: nobody starves.
        for _ in 0..5000 {
            s.step(&mut t, &mut shells, &[], DAY);
        }
        assert!(s.body(gid).is_some() && s.body(cid).is_some());
        assert_eq!(t.fish.len(), 2);
    }

    #[test]
    fn shells_drop_and_are_picked_up() {
        let mut t = VirtualTank::new(1);
        let id = buy(&mut t, Species::Beetlemuncher);
        t.fish_mut(id).unwrap().mood = 6;
        let mut s = VirtualScreen::new(&mut t, MtRand::new(5), DAY);
        let mut shells = 0;
        for _ in 0..1300 {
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
                assert!(s.body(f.id).is_some(), "fish {} has no body", f.id);
                assert!((0..=6).contains(&f.mood) && (0..=3).contains(&f.feeds_today));
            }
        }
        assert!(!t.fish.is_empty(), "random play bought something");
        assert_eq!(VirtualTank::from_text(&t.to_text(), 0), t);
    }
}
