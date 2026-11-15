//! Adventure progress (the parts of the player profile the game flow needs).
//! Spec: `docs/re/screens/hatch-screen.md#1-from-the-last-egg-piece-to-the-hatch-screen`.
//! Saved as `key=value` text ([`Profile::to_text`] / [`Profile::parse`]);
//! TODO(M4): the original's `.dat` importer.

/// Pets in profile order (id = index). Ids 20–23 aren't won from eggs.
/// remaster: ids 24-28 are tank 6's pets (Momo, Iris, Taro, Riff, Puck),
/// earned by a first win of 6-1 … 6-5; Deluxe never owns them.
pub const PET_COUNT: usize = 29;

/// The Deluxe pets (ids 0-23); a save without a tank-6 pet lists only
/// these, as before tank 6.
pub const DELUXE_PET_COUNT: usize = 24;

/// Hatch id for the tank 4-5 boss reveal (no pet).
pub const BOSS_REVEAL: i32 = 999;

/// One logic tick, ms (`docs/re/framework/timing.md`).
pub const TICK_MS: i32 = 28;

/// Board ticks as seconds (the remaster's `elapsed_seconds`).
pub fn ticks_to_seconds(ticks: i32) -> f64 {
    f64::from(ticks) * f64::from(TICK_MS) / 1000.0
}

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
    /// Storybook pages owned and the last one read (remaster port,
    /// `docs/remaster-port/story-and-autofeed.md`). Save key `story`.
    pub story: crate::story::StoryBook,
    /// remaster: C51 the pets chosen on the remaster's pet screen, in the
    /// order they were picked (its `selected_pets`); the level adds them in
    /// this order. Empty under the Deluxe rules (they use `chosen`).
    pub picks: Vec<i32>,
    /// remaster: C43 final-boss relief points (0–21): one per loss after
    /// dealing more than 1000 damage; each point past the first takes
    /// 125 HP off Cyrax (`docs/remaster-port/remaster-rules-screens.md`).
    pub relief: i32,
    /// remaster: C50 the best winning time of each Adventure level, in
    /// board ticks (`best_time`, seconds = ticks · 28 ms): (tank, level) →
    /// ticks. Save key `best`.
    pub best_ticks: std::collections::BTreeMap<(i32, i32), i32>,
    /// remaster: C50 the tanks whose bonus round has been played, bit
    /// `tank − 1` (`bonuses`). Save key `bonuses`.
    pub bonus_rounds: u8,
    /// remaster: the Adventure stages won at least once (`done`), tank 6's
    /// included (the final battle isn't one). Save key `done`.
    pub done: std::collections::BTreeSet<(i32, i32)>,
    /// remaster: tank 6's bonus round is over and the final battle (5-1) is
    /// next (`pending_final_boss`).
    pub pending_final_boss: bool,
    /// remaster: the tank-6 pet a first win of 6-x earned, waiting for its
    /// hatch screen (`pending_hatch`: Momo 24 … Puck 28).
    pub pending_hatch: Option<i32>,
    /// remaster: the tank whose Story Time comes next (`pending_story`; 6
    /// after tank 6's bonus round).
    pub pending_story: i32,
    /// remaster: tank 6's story pages read (`t6_story`).
    pub t6_story: i32,
    /// remaster: tank-6 bonus rounds begun (`t6_bonus_count`), and the
    /// current one's token and whether its shells were banked
    /// (`t6_bonus_run`).
    pub t6_bonus_count: i32,
    pub t6_bonus_run: Option<(i32, bool)>,
    /// remaster: the most pets saved in a won final battle
    /// (`final_boss_pets`, of 23). Save key `final_boss_pets`.
    pub final_boss_pets: i32,
}

/// remaster: the save layout version with tank 6 (`t6_ver`).
pub const T6_VER: i32 = 1;

/// remaster: the pet a first win of 6-`level` earns (`GameData.T6_REWARDS`:
/// pets 24-28 in stage order).
pub fn t6_reward(level: i32) -> Option<i32> {
    (1..=5).contains(&level).then_some(23 + level)
}

/// The order levels are played in: the remaster plays tank 6 after tank 4
/// and its bonus round, before the final battle (5-1).
pub fn play_order(tank: i32, level: i32) -> (i32, i32) {
    if tank == 6 { (4, 10 + level) } else { (tank, level) }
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
            story: Default::default(),
            picks: Vec::new(),
            relief: 0,
            best_ticks: Default::default(),
            bonus_rounds: 0,
            done: Default::default(),
            pending_final_boss: false,
            pending_hatch: None,
            pending_story: 0,
            t6_story: 0,
            t6_bonus_count: 0,
            t6_bonus_run: None,
            final_boss_pets: 0,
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

    /// How many pets a level can take: `pet_slots`, which the pet screen
    /// caps at 4 (`PetsScreen` ctor; the remaster's `pet_limit`). The 6th
    /// bonus purchase raises `pet_slots` to 7 for the Virtual Tank only.
    pub fn adventure_pet_limit(&self) -> i32 {
        self.pet_slots.min(4)
    }

    /// remaster: C50 the pet screen opens whenever a pet is earned, except
    /// for the final battle (`main.gd _choose_pets_then_play`).
    pub fn needs_pet_screen_remaster(&self) -> bool {
        self.pet_count() > 0 && self.tank != 5
    }

    /// The pets the next level starts with: Deluxe's [`Profile::level_pets`],
    /// or (remaster) the picks in order, the final battle taking none.
    pub fn level_pets_for(&self, remaster: bool) -> Vec<i32> {
        if !remaster {
            return self.level_pets();
        }
        if self.tank == 5 {
            return Vec::new();
        }
        self.picks
            .iter()
            .copied()
            .filter(|&id| (0..PET_COUNT as i32).contains(&id) && self.pets[id as usize])
            .collect()
    }

    /// [`Profile::finish_level`] under `remaster` rules: the same, except
    /// that 4-5 leads to tank 4's bonus round before the final battle
    /// (remaster `Profiles.complete_stage`: `bonus_tank` 4).
    pub fn finish_level_rules(&mut self, tank: i32, level: i32, remaster: bool) -> i32 {
        if remaster && tank == 6 {
            return self.complete_remaster_stage(level);
        }
        if remaster && tank != 5 {
            self.done.insert((tank, level));
        }
        if remaster && tank == 5 {
            // remaster: `complete_final_boss`.
            self.pending_final_boss = false;
        }
        let id = self.finish_level(tank, level);
        if remaster && (tank, level) == (4, 5) {
            // remaster: C50 the tank-4 bonus round (level 6), then 5-1.
            (self.tank, self.level) = (4, 6);
        }
        id
    }

    /// remaster: `Profiles.complete_remaster_stage`, a won 6-`level`: a
    /// first win earns its pet (waiting for the hatch screen) and opens the
    /// next stage; 6-5 leads to tank 6's bonus round. The hatch-screen id.
    fn complete_remaster_stage(&mut self, level: i32) -> i32 {
        let first = self.done.insert((6, level));
        let reward = t6_reward(level).filter(|_| first);
        if let Some(id) = reward {
            self.pending_hatch = reward;
            // The pet is owned from now on (`earned_pets`: a done 6-x).
            self.pets[id as usize] = true;
        }
        if level >= 5 {
            (self.tank, self.level) = (6, 6);
        } else if first && !self.completed {
            (self.tank, self.level) = (6, level + 1);
        }
        t6_reward(level).unwrap_or(-1)
    }

    /// remaster: `begin_bonus_t6`, tank 6's bonus round starts: a new
    /// token whose shells are not banked yet. The token.
    pub fn begin_bonus_t6(&mut self) -> i32 {
        self.t6_bonus_count += 1;
        self.t6_bonus_run = Some((self.t6_bonus_count, false));
        self.t6_bonus_count
    }

    /// remaster: `complete_bonus_t6(token, shells)`: the shells are banked
    /// once per run; then Story Time for tank 6 and, until the game is
    /// beaten, the final battle. True when the shells were banked.
    pub fn complete_bonus_t6(&mut self, token: i32, shells: i32) -> bool {
        let paid = self.t6_bonus_run == Some((token, false));
        if paid {
            self.shells += shells;
            self.t6_bonus_run = Some((token, true));
        }
        self.pending_story = 6;
        if self.completed {
            (self.tank, self.level) = (6, 5);
        } else {
            (self.tank, self.level) = (5, 1);
            self.pending_final_boss = true;
        }
        paid
    }

    /// remaster: C43 the final battle was lost after dealing `damage` to
    /// Cyrax: more than 1000 earns a relief point, up to 21
    /// (`Profiles.record_final_boss_loss`).
    pub fn record_final_boss_loss(&mut self, damage: f64) {
        if damage > 1000.0 {
            self.relief = (self.relief + 1).min(21);
        }
    }

    /// remaster: C50 a won Adventure level's time (`Profiles.complete_stage`):
    /// kept when it beats the best so far. 0 ticks isn't a time.
    pub fn record_level_time(&mut self, tank: i32, level: i32, ticks: i32) {
        if ticks <= 0 {
            return;
        }
        let best = self.best_ticks.entry((tank, level)).or_insert(ticks);
        *best = (*best).min(ticks);
    }

    /// The bonus round of the profile's tank is over with `shells`
    /// collected: bank them and advance. remaster: C50 the round is also
    /// recorded as played (`Profiles.complete_bonus`'s `bonuses`).
    pub fn finish_bonus_round(&mut self, shells: i32, remaster: bool) {
        if remaster && self.tank == 6 {
            let token = match self.t6_bonus_run {
                Some((t, false)) => t,
                _ => self.begin_bonus_t6(),
            };
            self.complete_bonus_t6(token, shells);
            return;
        }
        if remaster && self.complete_bonus(self.tank, shells).is_some() {
            return;
        }
        if remaster && (1..=8).contains(&self.tank) {
            self.bonus_rounds |= 1 << (self.tank - 1);
        }
        self.shells += shells;
        self.advance();
    }

    /// remaster: C50 `Profiles.complete_bonus(tank, shells)`: tank `tank`'s
    /// bonus round is over. It is recorded as played (once), the shells
    /// are banked, and the next level is set to the first of the next tank
    /// whatever the level was, so finishing it again changes nothing but
    /// the shells. Returns that level. Tanks 4 and 5 lead to tank 6 ("6-1",
    /// the remaster's Tank 5); other tanks have no bonus round here (`None`,
    /// nothing changes; tank 6's is [`Self::complete_bonus_t6`]).
    pub fn complete_bonus(&mut self, tank: i32, shells: i32) -> Option<(i32, i32)> {
        if !(1..=5).contains(&tank) {
            return None;
        }
        self.bonus_rounds |= 1 << (tank - 1);
        self.shells += shells;
        // No stage of tank `tank + 1` after tank 3: "6-1".
        (self.tank, self.level) = if tank >= 4 { (6, 1) } else { (tank + 1, 1) };
        Some((self.tank, self.level))
    }

    /// remaster: C50 `pending_bonus`, the tank whose bonus round is next
    /// (0 for none). Our profile marks it by sitting at level 6; the
    /// remaster keeps the level at "t-5" and sets this instead.
    pub fn pending_bonus(&self) -> i32 {
        if self.is_bonus_round() { self.tank } else { 0 }
    }

    /// remaster: C50 the tanks whose bonus round was played, in order.
    pub fn bonuses(&self) -> Vec<i32> {
        (1..=8).filter(|t| self.bonus_rounds & (1 << (t - 1)) != 0).collect()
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
        // remaster: the tank-6 pets' flags only once one is owned or
        // chosen, so a save without them is as before.
        let n = if self.pets[DELUXE_PET_COUNT..].iter().chain(&self.chosen[DELUXE_PET_COUNT..]).any(|&b| b) {
            PET_COUNT
        } else {
            DELUXE_PET_COUNT
        };
        let bits = |a: &[bool; PET_COUNT]| a[..n].iter().map(|&b| if b { '1' } else { '0' }).collect::<String>();
        format!(
            "# OpenInsaniquarium adventure save.\n\
             tank={}\nlevel={}\npets={}\nshells={}\ntimes_beaten={}\ncompleted={}\n\
             chosen={}\nbonus_purchases={}\npet_slots={}\nstory={}\npicks={}\nrelief={}\n\
             best={}\nbonuses={}\n",
            self.tank,
            self.level,
            bits(&self.pets),
            self.shells,
            self.times_beaten,
            self.completed as u8,
            bits(&self.chosen),
            self.bonus_purchases,
            self.pet_slots,
            self.story.to_text(),
            self.picks.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(","),
            self.relief,
            self.best_ticks
                .iter()
                .map(|((t, l), n)| format!("{t}-{l}:{n}"))
                .collect::<Vec<_>>()
                .join(","),
            self.bonus_rounds,
        ) + &self.t6_text()
    }

    /// remaster: the tank-6 save keys, only once any is set (so a save
    /// without tank-6 progress is unchanged).
    fn t6_text(&self) -> String {
        let mut out = String::new();
        if !self.done.is_empty() {
            let d: Vec<String> = self.done.iter().map(|(t, l)| format!("{t}-{l}")).collect();
            out += &format!("done={}\n", d.join(","));
        }
        if self.pending_final_boss {
            out += "pending_final_boss=1\n";
        }
        if let Some(h) = self.pending_hatch {
            out += &format!("pending_hatch={h}\n");
        }
        if self.pending_story != 0 {
            out += &format!("pending_story={}\n", self.pending_story);
        }
        if self.t6_story != 0 {
            out += &format!("t6_story={}\n", self.t6_story);
        }
        if self.t6_bonus_count != 0 {
            out += &format!("t6_bonus_count={}\n", self.t6_bonus_count);
        }
        if let Some((t, paid)) = self.t6_bonus_run {
            out += &format!("t6_bonus_run={t}:{}\n", paid as u8);
        }
        if self.final_boss_pets != 0 {
            out += &format!("final_boss_pets={}\n", self.final_boss_pets);
        }
        out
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
                "pet_slots" => p.pet_slots = int.unwrap_or(3).clamp(3, DELUXE_PET_COUNT as i32),
                "story" => p.story = crate::story::StoryBook::parse(v),
                "picks" => {
                    p.picks = v
                        .split(',')
                        .filter_map(|x| x.trim().parse().ok())
                        .filter(|id| (0..PET_COUNT as i32).contains(id))
                        .collect()
                }
                "relief" => p.relief = int.unwrap_or(0).clamp(0, 21),
                "best" => {
                    for e in v.split(',') {
                        let parsed = e.split_once(':').and_then(|(lv, n)| {
                            let (t, l) = lv.split_once('-')?;
                            Some((t.parse().ok()?, l.parse().ok()?, n.parse().ok()?))
                        });
                        if let Some((t, l, n)) = parsed {
                            p.record_level_time(t, l, n);
                        }
                    }
                }
                "bonuses" => p.bonus_rounds = v.parse().unwrap_or(0),
                "done" => {
                    p.done = v
                        .split(',')
                        .filter_map(|e| {
                            let (t, l) = e.trim().split_once('-')?;
                            Some((t.parse().ok()?, l.parse().ok()?))
                        })
                        .collect()
                }
                "pending_final_boss" => p.pending_final_boss = v == "1",
                "pending_hatch" => p.pending_hatch = int.filter(|id| (24..=28).contains(id)),
                "pending_story" => p.pending_story = int.unwrap_or(0),
                "t6_story" => p.t6_story = int.unwrap_or(0),
                "t6_bonus_count" => p.t6_bonus_count = int.unwrap_or(0).max(0),
                "t6_bonus_run" => {
                    p.t6_bonus_run = v.split_once(':').and_then(|(t, paid)| Some((t.parse().ok()?, paid == "1")))
                }
                "final_boss_pets" => p.final_boss_pets = int.unwrap_or(0).clamp(0, 23),
                _ => {}
            }
        }
        // remaster: a won 6-x owns its pet (`earned_pets`), also in a save
        // whose pet flags predate it.
        for l in 1..=5 {
            if let Some(id) = t6_reward(l).filter(|_| p.done.contains(&(6, l))) {
                p.pets[id as usize] = true;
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
        p.story.mask = 0x21;
        p.story.last = 5;
        p.picks = vec![4, 0, 2];
        p.relief = 3;
        p.record_level_time(1, 2, 1000);
        p.record_level_time(1, 2, 1200);
        p.record_level_time(3, 5, 77);
        p.bonus_rounds = 0b101;
        assert_eq!(p.best_ticks[&(1, 2)], 1000);
        assert_eq!(p.bonuses(), vec![1, 3]);
        assert_eq!(Profile::parse(&p.to_text()), Some(p));
        assert_eq!(Profile::parse("junk"), None);
    }

    #[test]
    fn tank6_pets_are_owned_and_saved_without_changing_older_saves() {
        // A save without tank-6 pets lists the 24 Deluxe pets, as before.
        let mut p = Profile::default();
        p.pets[3] = true;
        let text = p.to_text();
        assert!(text.contains(&format!("pets={}\n", "000100000000000000000000")));
        // A 24-pet save reads as before (pets 24-28 not owned).
        assert_eq!(Profile::parse(&text), Some(p.clone()));
        // A first win of 6-2 owns Iris (25) and waits for her hatch.
        p.complete_remaster_stage(1);
        p.complete_remaster_stage(2);
        assert!(p.pets[25] && p.pending_hatch == Some(25));
        p.picks = vec![25, 3];
        assert_eq!(p.level_pets_for(true), vec![25, 3]);
        let text = p.to_text();
        assert!(text.contains("pets=00010000000000000000000011000\n"));
        assert_eq!(Profile::parse(&text), Some(p));
        // An older save with 6-1 won (and no pet flag for it) owns Momo.
        let old = "tank=6\nlevel=2\npets=000000000000000000000000\ndone=6-1\n";
        assert!(Profile::parse(old).is_some_and(|p| p.pets[24] && !p.pets[25]));
    }

    #[test]
    fn remaster_bonus_round_sets_the_next_tank_once() {
        let mut p = Profile {
            tank: 2,
            level: 6,
            shells: 200,
            ..Profile::default()
        };
        assert_eq!(p.pending_bonus(), 2);
        p.finish_bonus_round(250, true);
        assert_eq!((p.tank, p.level, p.shells, p.pending_bonus()), (3, 1, 450, 0));
        assert_eq!(p.complete_bonus(2, 0), Some((3, 1)), "again: same level");
        assert_eq!(p.bonuses(), vec![2]);
        assert_eq!(p.complete_bonus(6, 10), None);
        let mut q = Profile {
            tank: 4,
            level: 6,
            ..Profile::default()
        };
        q.finish_bonus_round(0, true);
        assert_eq!((q.tank, q.level), (6, 1), "the remaster's tank 6");
    }

    #[test]
    fn remaster_tank_6_stages_bonus_then_the_final_battle() {
        let mut p = Profile {
            tank: 6,
            level: 1,
            ..Profile::default()
        };
        for level in 1..=4 {
            assert_eq!(p.finish_level_rules(6, level, true), 23 + level);
            assert_eq!((p.tank, p.level, p.pending_hatch), (6, level + 1, Some(23 + level)));
        }
        p.finish_level_rules(6, 5, true);
        assert_eq!((p.pending_bonus(), p.done.len()), (6, 5));
        p.finish_bonus_round(50, true);
        assert_eq!((p.tank, p.level, p.shells), (5, 1, 50));
        assert!(p.pending_final_boss);
        assert_eq!((p.pending_story, p.t6_bonus_run), (6, Some((1, true))));
        assert!(!p.complete_bonus_t6(1, 50), "paid once");
        assert_eq!(p.shells, 50);
        let q = Profile::parse(&p.to_text()).unwrap();
        assert_eq!(q, p, "the tank-6 keys round-trip");
        assert!(!Profile::default().to_text().contains("done="), "no tank-6 keys until set");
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

    #[test]
    fn remaster_tank_4_has_its_bonus_round() {
        let mut p = Profile {
            tank: 4,
            level: 5,
            ..Profile::default()
        };
        assert_eq!(p.finish_level_rules(4, 5, true), BOSS_REVEAL);
        assert_eq!((p.tank, p.level), (4, 6));
        assert!(p.is_bonus_round());
        p.advance();
        assert_eq!((p.tank, p.level), (5, 1));
        let mut d = Profile { tank: 4, level: 5, ..Profile::default() };
        d.finish_level_rules(4, 5, false);
        assert_eq!((d.tank, d.level), (5, 1));
    }
}
