//! Adventure progress (the parts of the player profile the game flow needs).
//! Spec: `docs/re/screens/hatch-screen.md#1-from-the-last-egg-piece-to-the-hatch-screen`.
//! Saved as `key=value` text ([`Profile::to_text`] / [`Profile::parse`]);
//! TODO(M4): the original's `.dat` importer.

/// Pets in profile order (id = index). Ids 20–23 aren't won from eggs.
pub const PET_COUNT: usize = 24;

/// Hatch id for the tank 4-5 boss reveal (no pet).
pub const BOSS_REVEAL: i32 = 999;

/// Pet 19 (PRESTO), awarded with 5000 shells for beating the final boss.
pub const PRESTO: i32 = 0x13;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    /// `+0x1c`, `+0x20`: the next Adventure level.
    pub tank: i32,
    pub level: i32,
    /// `+0x00 + id`: pets owned.
    pub pets: [bool; PET_COUNT],
    /// `+0x48`: Virtual Tank shells.
    pub shells: i32,
    /// `+0x50`: times the game was beaten.
    pub times_beaten: i32,
    /// `+0x59`: game completed.
    pub completed: bool,
    /// `+0x5a + id`: pets chosen on the pet screen for the next level.
    pub chosen: [bool; PET_COUNT],
    /// `+0xb0`: bonus purchases made (0 for a fresh profile). Each
    /// `ShowBonusScreen` visit offers one item; the order is fixed
    /// (`bonus-screen.md#the-offer`).
    pub bonus_purchases: i32,
    /// `+0xb4`: how many pets the pet screen lets you choose (3).
    pub pet_slots: i32,
}

impl Default for Profile {
    fn default() -> Self {
        Profile {
            tank: 1,
            level: 1,
            pets: [false; PET_COUNT],
            shells: 0,
            times_beaten: 0,
            completed: false,
            chosen: [false; PET_COUNT],
            bonus_purchases: 0,
            pet_slots: 3,
        }
    }
}

impl Profile {
    /// The pets `PopulateLevel` adds (`sim/level-start.md`, step 3): with
    /// at most 3 owned, every owned pet with id 0..=18; otherwise the ones
    /// chosen on the pet screen (ids 0..=23). In id order.
    pub fn level_pets(&self) -> Vec<i32> {
        if self.pet_count() <= 3 {
            (0..19).filter(|&id| self.pets[id as usize]).collect()
        } else {
            (0..PET_COUNT as i32)
                .filter(|&id| self.chosen[id as usize])
                .collect()
        }
    }

    /// Does `App::NextLevel` show the pet screen (`pet-screen.md#when-it-
    /// appears`)? TODO(spec): bonus rounds and Virtual Tank.
    pub fn needs_pet_screen(&self) -> bool {
        self.pet_count() > 3 && self.tank != 5
    }

    /// Number of owned pets (`+0x18`).
    pub fn pet_count(&self) -> usize {
        self.pets.iter().filter(|&&p| p).count()
    }

    /// The end of `Board::BuyEggPiece` (`0x00545960`) after the last egg
    /// piece of board level `tank`-`level`, normal Adventure path: advance
    /// the profile, then award the level's pet. Returns the hatch-screen id.
    /// No RNG.
    pub fn finish_level(&mut self, tank: i32, level: i32) -> i32 {
        self.advance();
        let id = if tank == 4 && level == 5 {
            BOSS_REVEAL
        } else if tank == 5 {
            PRESTO
        } else {
            tank * 5 + level - 6
        };
        if (0..PET_COUNT as i32).contains(&id) {
            self.pets[id as usize] = true;
            if id == PRESTO {
                self.shells = (self.shells + 5000).clamp(0, 9_999_999);
            }
        }
        id
    }

    /// `Profile::AdvanceLevel` (`0x00501370`).
    pub fn advance(&mut self) {
        self.level += 1;
        if self.tank == 4 && self.level == 6 {
            // No bonus round after tank 4: straight to the final boss.
            self.tank = 5;
            self.level = 1;
        }
        if self.tank == 5 && self.level >= 2 {
            self.times_beaten += 1;
            self.completed = true;
        }
        if self.level > 6 || (self.completed && self.level > 5) {
            self.tank += 1;
            self.level = 1;
        }
    }

    /// The save file's text: `key=value` lines; pet lists are 0/1 strings
    /// in id order.
    pub fn to_text(&self) -> String {
        let bits = |a: &[bool; PET_COUNT]| a.iter().map(|&b| if b { '1' } else { '0' }).collect::<String>();
        format!(
            "# OpenInsaniquarium adventure save.\n\
             tank={}\nlevel={}\npets={}\nshells={}\ntimes_beaten={}\ncompleted={}\n\
             chosen={}\nbonus_purchases={}\npet_slots={}\n",
            self.tank,
            self.level,
            bits(&self.pets),
            self.shells,
            self.times_beaten,
            self.completed as u8,
            bits(&self.chosen),
            self.bonus_purchases,
            self.pet_slots,
        )
    }

    /// Read [`Profile::to_text`]. Unknown or bad lines keep the defaults;
    /// `None` if there's no valid tank/level (not a save).
    pub fn parse(text: &str) -> Option<Self> {
        let mut p = Profile::default();
        let (mut tank, mut level) = (None, None);
        let bits = |v: &str, out: &mut [bool; PET_COUNT]| {
            for (o, c) in out.iter_mut().zip(v.chars()) {
                *o = c == '1';
            }
        };
        for line in text.lines() {
            let Some((k, v)) = line.trim().split_once('=') else { continue };
            let v = v.trim();
            let int = v.parse::<i32>().ok();
            match k.trim() {
                "tank" => tank = int.filter(|t| (1..=6).contains(t)),
                "level" => level = int.filter(|l| (1..=6).contains(l)),
                "pets" => bits(v, &mut p.pets),
                "shells" => p.shells = int.unwrap_or(0).clamp(0, 9_999_999),
                "times_beaten" => p.times_beaten = int.unwrap_or(0).max(0),
                "completed" => p.completed = v == "1",
                "chosen" => bits(v, &mut p.chosen),
                "bonus_purchases" => p.bonus_purchases = int.unwrap_or(0).max(0),
                "pet_slots" => p.pet_slots = int.unwrap_or(3).clamp(3, PET_COUNT as i32),
                _ => {}
            }
        }
        p.tank = tank?;
        p.level = level?;
        Some(p)
    }

    /// `App::IsBonusRound` (`0x0054b2a0`), Adventure.
    pub fn is_bonus_round(&self) -> bool {
        self.level == 6
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_text_round_trips() {
        let mut p = Profile::default();
        for l in 1..=5 {
            p.finish_level(1, l);
        }
        p.advance();
        p.shells = 1234;
        p.chosen[2] = true;
        p.bonus_purchases = 2;
        p.pet_slots = 4;
        assert_eq!(Profile::parse(&p.to_text()), Some(p));
        assert_eq!(Profile::parse("junk"), None);
    }

    #[test]
    fn tank_1_awards_and_advance() {
        let mut p = Profile::default();
        assert_eq!(p.finish_level(1, 1), 0, "Stinky");
        assert_eq!((p.tank, p.level), (1, 2));
        assert_eq!(p.level_pets(), vec![0]);
        assert_eq!(p.finish_level(1, 2), 1, "Niko");
        for l in 3..=5 {
            p.finish_level(1, l);
        }
        assert_eq!((p.tank, p.level), (1, 6));
        assert!(p.is_bonus_round());
        assert_eq!(p.pet_count(), 5);
    }

    #[test]
    fn tank_4_skips_its_bonus_round() {
        let mut p = Profile {
            tank: 4,
            level: 5,
            ..Profile::default()
        };
        assert_eq!(p.finish_level(4, 5), BOSS_REVEAL);
        assert_eq!((p.tank, p.level), (5, 1));
        assert_eq!(p.finish_level(5, 1), PRESTO);
        assert!(p.completed && p.shells == 5000);
    }
}
