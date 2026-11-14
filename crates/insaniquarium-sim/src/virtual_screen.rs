//! The Virtual Tank screen (`virtual_view.gd`, spec §1.2, §3, §5): the
//! tank (a [`Board`] in Virtual Tank mode), its menubar and feed bar, the
//! store, the fish screen and their dialogs, and the bridge from board
//! meals to the persistent [`VirtualTank`].
//!
//! Flow: the tank screen runs the board each tick; STORE and FISH open
//! sub-screens that pause it (`VV 779`); BACK leaves (the app saves). The
//! day number comes from the app every tick; on a new day every fish is
//! reconciled (`VV 765–767`). Away time is not simulated (spec §2.3).

use sexy_core::rand::MtRand;

use crate::board::Board;
use crate::fish::Fish;
use crate::guppycruncher::Guppycruncher;
use crate::sound::{Played, Sound};
use crate::starcatcher::Starcatcher;
use crate::virtual_tank::{BuyError, MAX_FEEDERS, MAX_PELLETS, Species, VirtualTank, VtFish};
use crate::vt_store::{self, OfferKind, Stock};

/// Feed-bar stars / larvæ allowed at once (like the feeders, `VV 300`).
pub const MAX_FEED_ITEMS: usize = 4;
/// Feeder carnivores at once. remaster: the remaster has no such food.
pub const MAX_FEEDER_CARNIVORES: usize = 2;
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
}

/// The menubar's six bays (`VV BAY_X`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VtButton {
    Store,
    Fish,
    /// Phase 5: not built yet (no-op).
    Pets,
    Feed,
    /// Phase 5: not built yet (no-op).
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

    /// Built yet?
    pub fn enabled(self) -> bool {
        !matches!(self, VtButton::Pets | VtButton::Tank)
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
    /// "Confirm Purchase" for a store slot (fish too: no name entry yet).
    ConfirmBuy(usize),
    /// "Sell Fish?" for a fish id.
    SellFish(u32),
}

impl VtDialog {
    /// Two buttons (OK/Cancel-style) or one.
    pub fn two_buttons(&self) -> bool {
        matches!(self, VtDialog::ConfirmBuy(_) | VtDialog::SellFish(_))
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
    /// The dialog's OK / Yes (first button) and Cancel / No.
    DialogOk,
    DialogCancel,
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

/// A rising "+N" after collecting shells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Popup {
    pub x: i32,
    pub y: i32,
    pub shells: i32,
    pub age: i32,
}

/// How long a "+N" shows (1.2 s at 28 ms, `VV` messages).
pub const POPUP_TICKS: i32 = 43;

#[derive(Debug, Clone)]
pub struct VirtualScreen {
    pub board: Board,
    /// The VT's own stream: shell-drop baselines, bios, feed-bar x.
    pub rng: MtRand,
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
    pub hint: i32,
    /// Persistent state changed: the app should save.
    pub dirty: bool,
}

impl VirtualScreen {
    /// Enter the Virtual Tank on `day` (`VV _ready`): reconcile every
    /// fish, build the board with each owned fish, and the welcome dialog
    /// when the tank is empty.
    pub fn new(tank: &mut VirtualTank, mut rng: MtRand, day: i64) -> Self {
        tank.reconcile_all(day);
        let mut board = Board::new(MtRand::new(rng.next_u31()), MtRand::new(rng.next_u31()));
        board.virtual_mode = true;
        board.max_food = MAX_PELLETS as i32;
        board.wave_kind = 0;
        for x in &mut board.light_x {
            *x = board.rng.next_range(640) as f32;
        }
        let mut s = VirtualScreen {
            board,
            rng,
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
            hint: 0,
            dirty: true,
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
                let mut fish = match sp {
                    Species::Carnivore => Fish::new_carnivore(x, y, &mut b.rng),
                    Species::Ultravore => Fish::new_ultravore(x, y, &mut b.rng),
                    Species::Breeder => Fish::new_breeder(x, y, &mut b.rng),
                    Species::Beetlemuncher => Fish::new_beetlemuncher(x, y, &mut b.rng),
                    // Guppies, and the virtual-only species on placeholder
                    // guppy bodies (spec §3.9).
                    _ => Fish::new(x, y, &mut b.rng),
                };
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
        if self.thanks > 0 {
            self.thanks -= 1;
        }
        if self.view == VtView::Store {
            self.hover_ticks += 1;
        }
        // Sub-screens and dialogs pause the tank (`VV 779`).
        if self.view != VtView::Tank || self.dialog.is_some() {
            return out;
        }
        if self.ticks == HINT_AT && *shells == 0 {
            self.hint = HINT_TICKS;
        }
        if self.hint > 0 {
            self.hint -= 1;
        }
        self.board.update();
        // Meals → the records (`VV _nb_meals`): credited up to 3 a day.
        let nutrition = i32::from(tank.upgrades.food_upgrade);
        for id in std::mem::take(&mut self.board.vt_meals) {
            let Some(f) = tank.fish_mut(id) else { continue };
            let stage = f.stage;
            if let Some(reward) = f.feed(self.day, nutrition) {
                self.dirty = true;
                let (x, y, grew) = (f.x, f.y, f.stage != stage);
                if reward > 0 {
                    // The Starcatcher's 5 shells drop at (x + 5, y − 12).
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
        // The records follow their bodies.
        for f in &mut tank.fish {
            if let Some((x, y)) = body_of(&self.board, f.id) {
                (f.x, f.y) = (x, y);
            }
        }
        for e in tank.tick_drops(&mut self.rng) {
            self.drops.push(VtDrop {
                x: f64::from(e.x),
                y: f64::from(e.y),
                shells: e.shells,
                larva: e.larva,
                age: 0,
            });
        }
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
        self.popups.retain_mut(|p| {
            p.age += 1;
            p.age < POPUP_TICKS
        });
        out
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
            match i {
                VtInput::DialogOk => {
                    self.dialog = None;
                    match d {
                        VtDialog::ConfirmBuy(slot) => self.buy(tank, shells, slot),
                        VtDialog::SellFish(id) if tank.sell(id, shells) => {
                            self.despawn(id);
                            self.sound(Sound::Buy);
                            self.dirty = true;
                        }
                        _ => {}
                    }
                }
                VtInput::DialogCancel => self.dialog = None,
                _ => {}
            }
            return VtOut::Stay;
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
                VtButton::Pets | VtButton::Tank => {}
            },
            (VtView::Tank, VtInput::Click { x, y }) => self.click(tank, shells, x, y),
            (VtView::Tank, VtInput::Feed(o)) if self.feed_bar => self.feed(o),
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
            (VtView::Fish, VtInput::FishSelect(k)) if k < FISH_SLOTS => self.selected = k,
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
            self.popups.push(Popup {
                x: d.x as i32 + 16,
                y: d.y as i32,
                shells: d.shells,
                age: 0,
            });
            // remaster: picking up a shell is silent in the remaster; the
            // Adventure's collect sound for a shell-sized coin.
            self.sound(Sound::Points);
            self.dirty = true;
            return;
        }
        if !tank.fish.is_empty() {
            let level = i32::from(tank.upgrades.food_upgrade);
            self.board.vt_drop_pellet(x, y, level, MAX_PELLETS);
        }
    }

    /// A feed-bar food (`VV _drop_special`), at `x = 60 + r·440`.
    fn feed(&mut self, option: i32) {
        let x = 60 + self.rng.next_range(440) as i32;
        let b = &mut self.board;
        match option {
            0 if b.feeders.len() < MAX_FEEDERS => b.vt_add_feeder(x),
            1 if b.coins.len() < MAX_FEED_ITEMS => b.vt_add_star(x),
            2 if b.larvae.len() < MAX_FEED_ITEMS => b.vt_add_larva(x),
            3 if b.feeder_carnivores.len() < MAX_FEEDER_CARNIVORES => b.vt_add_feeder_carnivore(x),
            _ => {}
        }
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
        } else {
            self.dialog = Some(VtDialog::ConfirmBuy(slot));
        }
    }

    fn buy(&mut self, tank: &mut VirtualTank, shells: &mut i32, slot: usize) {
        let Some(offer) = self.stock.as_ref().and_then(|s| s.slots.get(slot)).cloned() else {
            return;
        };
        match tank.buy(&offer, shells, self.day, &mut self.rng) {
            Ok(id) => {
                tank.mark_sold(self.day, slot);
                if let Some(f) = id.and_then(|id| tank.fish(id)).cloned() {
                    self.spawn(&f);
                }
                self.sound(Sound::Buy);
                self.thanks = vt_store::THANKS_TICKS;
                self.dirty = true;
            }
            Err(BuyError::NotEnoughShells) => {
                self.sound(Sound::Buzzer);
                self.dialog = Some(VtDialog::NotEnoughShells(slot));
            }
            Err(BuyError::TankFull) => {
                self.sound(Sound::Buzzer);
                self.dialog = Some(VtDialog::TankFull);
            }
            Err(BuyError::AlreadyOwned) => self.sound(Sound::Buzzer),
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
        assert_eq!(s.dialog, Some(VtDialog::ConfirmBuy(0)));
        s.step(&mut t, &mut shells, &[VtInput::DialogOk], DAY);
        assert_eq!((t.fish.len(), shells), (1, 100));
        assert!(t.sold(DAY, 0));
        assert_eq!(s.speech(&t).as_deref(), Some(vt_store::THANKS));
        // A sold slot ignores clicks until tomorrow.
        s.step(&mut t, &mut shells, &[VtInput::StoreBuy(0)], DAY);
        assert!(s.dialog.is_none());
        s.step(&mut t, &mut shells, &[VtInput::StoreBuy(0)], DAY + 1);
        assert_eq!(s.dialog, Some(VtDialog::ConfirmBuy(0)));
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

    /// Random play for several thousand ticks: clicks everywhere, every
    /// button, store purchases and sales, day changes. Nothing panics, the
    /// records and bodies stay in step, and the save text round-trips.
    #[test]
    fn random_play_smoke() {
        let mut t = VirtualTank::new(31337);
        let mut s = VirtualScreen::new(&mut t, MtRand::new(4), DAY);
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
                _ => {}
            }
            if tick % 3000 == 2999 {
                day += 1;
            }
            if s.step(&mut t, &mut shells, &inputs, day) == VtOut::Leave {
                // Back at the menu; come straight back in.
                s = VirtualScreen::new(&mut t, MtRand::new(tick), day);
                s.dialog = None;
            }
            assert!(t.fish.len() <= t.capacity());
            assert!(shells >= 0);
            for f in &t.fish {
                assert!(s.body(f.id).is_some(), "fish {} has no body", f.id);
                assert!((0..=6).contains(&f.mood) && (0..=3).contains(&f.feeds_today));
            }
        }
        assert!(!t.fish.is_empty(), "random play bought something");
        assert_eq!(VirtualTank::from_text(&t.to_text(), 0), t);
    }
}
