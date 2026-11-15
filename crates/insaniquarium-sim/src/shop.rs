//! The shop/control bar. Spec: `docs/re/sim/shop-bar.md`.
//!
//! Only what tank 1 uses is modelled: guppy, food upgrades, weapon and egg
//! piece slots. Other slots exist in the table so level setup is complete.

/// What a slot sells (the slot index is the original's button id).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Slot {
    Guppy = 0,
    Breeder = 1,
    FoodQuality = 2,
    FoodQuantity = 3,
    Carnivore = 4,
    StarPotion = 5,
    Starcatcher = 6,
    Guppycruncher = 7,
    Beetlemuncher = 8,
    Ultravore = 9,
    Weapon = 10,
    EggPiece = 11,
    /// remaster: tank 6's Bubblefin (`tank6.rs`).
    Bubblefin = 12,
    /// remaster: tank 6's Coralback.
    Coralback = 13,
    /// remaster: tank 6's BellConch.
    BellConch = 14,
}

pub const SLOTS: usize = 15;
/// Button x positions on the bar (`RevealSlotButton`); all 58×60 at y = 3.
pub const BUTTON_X: [i32; 7] = [18, 87, 144, 217, 290, 363, 436];
pub const BUTTON_Y: i32 = 3;
pub const BUTTON_W: i32 = 58;
pub const BUTTON_H: i32 = 60;
/// Egg counter value at which the level completes.
pub const EGG_DONE: i32 = 4;

impl Slot {
    pub const ALL: [Slot; SLOTS] = [
        Slot::Guppy,
        Slot::Breeder,
        Slot::FoodQuality,
        Slot::FoodQuantity,
        Slot::Carnivore,
        Slot::StarPotion,
        Slot::Starcatcher,
        Slot::Guppycruncher,
        Slot::Beetlemuncher,
        Slot::Ultravore,
        Slot::Weapon,
        Slot::EggPiece,
        Slot::Bubblefin,
        Slot::Coralback,
        Slot::BellConch,
    ];
}

/// Per-level shop state (`board+0x2e4..+0x404`).
#[derive(Debug, Clone, PartialEq)]
pub struct Shop {
    /// Bar position per slot, or `None` if unused on this level.
    pub position: [Option<usize>; SLOTS],
    pub price: [i32; SLOTS],
    /// Button shown (it appears on stage-up triggers, with a pop-in).
    pub revealed: [bool; SLOTS],
    /// Pop-in countdown per slot (8 → 0, one per running tick).
    pub pop: [i32; SLOTS],
    /// remaster: C21, every slot ever revealed, with a bay on this level or
    /// not (the remaster's `unlocked` set). Deluxe rules never read it.
    pub unlocked: [bool; SLOTS],
}

impl Shop {
    /// `Board::SetupShop` (`0x00541200`), Adventure. No RNG on tank 1.
    /// TODO(spec): tanks 2–4 layouts and their level-2+ RNG draw.
    pub fn adventure(tank: i32, level: i32) -> Self {
        let mut s = Shop {
            position: [None; SLOTS],
            price: [0; SLOTS],
            revealed: [false; SLOTS],
            pop: [0; SLOTS],
            unlocked: [false; SLOTS],
        };
        if tank == 1 {
            let mut set = |slot: Slot, pos: usize, price: i32| {
                s.position[slot as usize] = Some(pos);
                s.price[slot as usize] = price;
            };
            set(Slot::Guppy, 0, 100);
            set(Slot::FoodQuality, 1, 200);
            set(Slot::FoodQuantity, 2, 300);
            set(Slot::Carnivore, 3, 1000);
            set(Slot::Weapon, 5, 1000);
            let egg = match level {
                1 => 150,
                2 => 500,
                3 => 2000,
                4 => 3000,
                _ => 5000,
            };
            set(Slot::EggPiece, 6, egg);
            let unused: &[Slot] = match level {
                1 => &[
                    Slot::FoodQuality,
                    Slot::FoodQuantity,
                    Slot::Carnivore,
                    Slot::Weapon,
                ],
                2 => &[Slot::Carnivore, Slot::Weapon],
                _ => &[],
            };
            for &u in unused {
                s.position[u as usize] = None;
            }
        } else if tank == 2 {
            // `SetupShop` tank 2 (shop-bar.md#shop-setup).
            let mut set = |slot: Slot, pos: usize, price: i32| {
                s.position[slot as usize] = Some(pos);
                s.price[slot as usize] = price;
            };
            set(Slot::Guppy, 0, 100);
            set(Slot::FoodQuality, 1, 200);
            set(Slot::FoodQuantity, 2, 300);
            set(Slot::StarPotion, 3, 250);
            set(Slot::Starcatcher, 4, 750);
            set(Slot::Weapon, 5, 1000);
            let egg = match level {
                1 => 750,
                2 => 3000,
                3 => 5000,
                4 => 7500,
                _ => 10000,
            };
            set(Slot::EggPiece, 6, egg);
            if level == 1 {
                s.position[Slot::Starcatcher as usize] = None;
                s.position[Slot::Weapon as usize] = None;
            }
        } else if tank == 3 {
            // `SetupShop` tank 3 (`0x00541200`, tank-3 branch).
            let mut set = |slot: Slot, pos: usize, price: i32| {
                s.position[slot as usize] = Some(pos);
                s.price[slot as usize] = price;
            };
            set(Slot::Guppy, 0, 100);
            set(Slot::FoodQuality, 1, 200);
            set(Slot::FoodQuantity, 2, 300);
            set(Slot::Guppycruncher, 3, 750);
            set(Slot::Beetlemuncher, 4, 2000);
            set(Slot::Weapon, 5, 2000);
            let egg = match level {
                1 => 1000,
                2 => 5000,
                3 => 7500,
                4 => 10000,
                _ => 15000,
            };
            set(Slot::EggPiece, 6, egg);
            // 3-1: Beetlemuncher and weapon unmapped (set to -1).
            if level == 1 {
                s.position[Slot::Beetlemuncher as usize] = None;
                s.position[Slot::Weapon as usize] = None;
            }
        } else if tank == 4 {
            // `SetupShop` tank 4 (shop-bar.md#shop-setup, remaster-port/
            // tank4.md §1.3): no guppy slot; 4-1 unmaps Ultravore and weapon.
            let mut set = |slot: Slot, pos: usize, price: i32| {
                s.position[slot as usize] = Some(pos);
                s.price[slot as usize] = price;
            };
            set(Slot::Breeder, 0, 200);
            set(Slot::FoodQuality, 1, 200);
            set(Slot::FoodQuantity, 2, 300);
            set(Slot::Carnivore, 3, 1000);
            set(Slot::Ultravore, 4, 10000);
            set(Slot::Weapon, 5, 5000);
            let egg = match level {
                1 => 3000,
                2 => 25000,
                3 => 50000,
                4 => 75000,
                _ => 99999,
            };
            set(Slot::EggPiece, 6, egg);
            if level == 1 {
                s.position[Slot::Ultravore as usize] = None;
                s.position[Slot::Weapon as usize] = None;
            }
        } else if tank == 6 {
            // remaster: tank 6 (`SHOP[6]`, `BAY_ITEM[6]`; tank6.md §2):
            // Bubblefin, food upgrades, Coralback, BellConch, weapon, egg;
            // 6-1 has no BellConch or weapon bay.
            let mut set = |slot: Slot, pos: usize, price: i32| {
                s.position[slot as usize] = Some(pos);
                s.price[slot as usize] = price;
            };
            set(Slot::Bubblefin, 0, 200);
            set(Slot::FoodQuality, 1, 200);
            set(Slot::FoodQuantity, 2, 300);
            set(Slot::Coralback, 3, 1000);
            set(Slot::BellConch, 4, 10000);
            set(Slot::Weapon, 5, 5000);
            let egg = match level {
                1 => 3000,
                2 => 25000,
                3 => 50000,
                4 => 75000,
                _ => 99999,
            };
            set(Slot::EggPiece, 6, egg);
            if level == 1 {
                s.position[Slot::BellConch as usize] = None;
                s.position[Slot::Weapon as usize] = None;
            }
        } else if tank == 5 {
            // The final battle (remaster `SHOP[5]`, tank5-and-bonus.md
            // §2.2): only the egg piece, free, in slot 6; hidden until
            // Cyrax dies.
            s.position[Slot::EggPiece as usize] = Some(6);
            s.price[Slot::EggPiece as usize] = 0;
        }
        s
    }

    /// `RevealSlotButton` (`0x005409b0`): show the button if the slot is used.
    /// The slot joins [`Self::unlocked`] either way.
    pub fn reveal(&mut self, slot: Slot, pop: bool) {
        let i = slot as usize;
        self.unlocked[i] = true;
        if self.position[i].is_some() && !self.revealed[i] {
            self.revealed[i] = true;
            self.pop[i] = if pop { 8 } else { 0 };
        }
    }

    /// remaster: C05, `new_board` unlocks the guppy slot on every level
    /// (shown at once where the level has a guppy bay).
    pub fn unlock_at_creation(&mut self) {
        self.reveal(Slot::Guppy, false);
    }

    /// Hide every button and forget every unlock (tests).
    pub fn lock_all(&mut self) {
        self.revealed = [false; SLOTS];
        self.unlocked = [false; SLOTS];
        self.pop = [0; SLOTS];
    }

    /// The unlocked slots in slot order (the remaster's `unlocked` keys).
    pub fn unlocked_slots(&self) -> Vec<usize> {
        (0..SLOTS).filter(|&i| self.unlocked[i]).collect()
    }

    /// The revealed slot whose button rect contains (`x`, `y`).
    pub fn hit(&self, x: i32, y: i32) -> Option<Slot> {
        Slot::ALL.into_iter().find(|&s| {
            let i = s as usize;
            self.revealed[i]
                && self.position[i].is_some_and(|p| {
                    let bx = BUTTON_X[p];
                    (bx..bx + BUTTON_W).contains(&x) && (BUTTON_Y..BUTTON_Y + BUTTON_H).contains(&y)
                })
        })
    }

    /// `MenuButtonWidget::Update`: pop-in countdowns (skipped while paused).
    pub fn tick(&mut self) {
        for p in &mut self.pop {
            if *p > 0 {
                *p -= 1;
            }
        }
    }
}
