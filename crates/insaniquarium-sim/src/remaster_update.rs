//! The remaster's board update (remaster port, cause C03;
//! `docs/remaster-port/remaster-rules.md` §3): a child module of `board`,
//! used when `Board::rules.remaster` is on.
//!
//! The remaster keeps every fish kind in one list and every pet in another,
//! both in insertion order, and updates a copy of each list: objects made
//! during a pass wait for the next tick, and a fish eaten during the fish
//! pass still gets its update if its turn had not come yet. Our objects
//! stay in their typed lists; each carries an insertion number (`seq`,
//! given by [`Board::stamp_new`]) and the passes walk them in that order.

use super::*;

/// The typed lists that make up the remaster's one fish list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FishList {
    Guppy,
    Carnivore,
    Breeder,
    Ultravore,
    Beetlemuncher,
    Starcatcher,
    Guppycruncher,
}

/// [`Board::stamp_new`]'s order for objects made between two stamps.
const FISH_LISTS: [FishList; 7] = [
    FishList::Guppy,
    FishList::Carnivore,
    FishList::Breeder,
    FishList::Ultravore,
    FishList::Beetlemuncher,
    FishList::Starcatcher,
    FishList::Guppycruncher,
];

fn stamp(seq: &mut u64, next: &mut u64) {
    if *seq == 0 {
        *next += 1;
        *seq = *next;
    }
}

/// A pet in the remaster's one pet list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PetList {
    /// `Board::pets` (walking pets).
    Walker,
    /// `Board::fish_pets`.
    Fish,
}

impl Board {
    /// Give every fish and pet without an insertion number the next one
    /// (remaster rules only; a no-op otherwise). Objects made since the
    /// last stamp are numbered in list order (guppies, carnivores,
    /// Breeders, Ultravores, Beetlemunchers, Starcatchers,
    /// Guppycrunchers, walking pets, fish pets). The board stamps after
    /// every input and every object update; a test that adds objects of
    /// several kinds by hand calls this after each.
    pub fn stamp_new(&mut self) {
        if !self.rules.remaster {
            return;
        }
        let mut n = self.next_seq;
        for l in FISH_LISTS {
            match l {
                FishList::Starcatcher => {
                    for s in &mut self.starcatchers {
                        stamp(&mut s.seq, &mut n);
                    }
                }
                FishList::Guppycruncher => {
                    for g in &mut self.guppycrunchers {
                        stamp(&mut g.seq, &mut n);
                    }
                }
                _ => {
                    for f in self.fish_vec_mut(l) {
                        stamp(&mut f.seq, &mut n);
                    }
                }
            }
        }
        for p in &mut self.pets {
            stamp(&mut p.seq, &mut n);
        }
        for f in &mut self.fish_pets {
            stamp(&mut f.seq, &mut n);
        }
        // The other objects that take a remaster object id (`next_id`):
        // food, coins (pearls and notes are coins there) and corpses.
        for f in &mut self.foods {
            stamp(&mut f.seq, &mut n);
        }
        for c in self.coins.iter_mut().chain(&mut self.pearls).chain(&mut self.notes) {
            stamp(&mut c.seq, &mut n);
        }
        for d in &mut self.dead_fish {
            stamp(&mut d.seq, &mut n);
        }
        // remaster: tank 6's nutrient bubbles take ids too.
        if let Some(t6) = &mut self.t6 {
            for b in &mut t6.nuts {
                stamp(&mut b.id, &mut n);
            }
        }
        self.next_seq = n;
    }

    /// remaster: give a new Bilaterus or missile the next object id, after
    /// stamping the fish and pets made before it. 0 under Deluxe rules.
    pub(crate) fn take_id(&mut self) -> u64 {
        if !self.rules.remaster {
            return 0;
        }
        self.stamp_new();
        self.next_seq += 1;
        self.next_seq
    }

    /// The `Fish` list `l` (not Starcatchers or Guppycrunchers).
    fn fish_vec_mut(&mut self, l: FishList) -> &mut Vec<Fish> {
        match l {
            FishList::Guppy => &mut self.guppies,
            FishList::Carnivore => &mut self.carnivores,
            FishList::Breeder => &mut self.breeders,
            FishList::Ultravore => &mut self.ultravores,
            FishList::Beetlemuncher => &mut self.beetlemunchers,
            FishList::Starcatcher | FishList::Guppycruncher => {
                unreachable!("not a Fish list")
            }
        }
    }

    /// Every fish's insertion number, in the remaster's update order.
    pub fn fish_order(&self) -> Vec<u64> {
        let mut v: Vec<u64> = self
            .guppies
            .iter()
            .chain(&self.carnivores)
            .chain(&self.breeders)
            .chain(&self.ultravores)
            .chain(&self.beetlemunchers)
            .map(|f| f.seq)
            .chain(self.starcatchers.iter().map(|s| s.seq))
            .chain(self.guppycrunchers.iter().map(|g| g.seq))
            .collect();
        v.sort_unstable();
        v
    }

    /// Where the fish with insertion number `seq` is now.
    pub fn find_fish(&self, seq: u64) -> Option<(FishList, usize)> {
        let at = |v: &[Fish]| v.iter().position(|f| f.seq == seq);
        if let Some(i) = at(&self.guppies) {
            return Some((FishList::Guppy, i));
        }
        if let Some(i) = at(&self.carnivores) {
            return Some((FishList::Carnivore, i));
        }
        if let Some(i) = at(&self.breeders) {
            return Some((FishList::Breeder, i));
        }
        if let Some(i) = at(&self.ultravores) {
            return Some((FishList::Ultravore, i));
        }
        if let Some(i) = at(&self.beetlemunchers) {
            return Some((FishList::Beetlemuncher, i));
        }
        if let Some(i) = self.starcatchers.iter().position(|s| s.seq == seq) {
            return Some((FishList::Starcatcher, i));
        }
        self.guppycrunchers
            .iter()
            .position(|g| g.seq == seq)
            .map(|i| (FishList::Guppycruncher, i))
    }

    /// A fish removed during the fish pass (eaten): the remaster updates
    /// its copy of the list, so the fish still gets its turn this tick.
    pub(super) fn keep_ghost(&mut self, l: FishList, f: Fish) {
        if let Some(g) = &mut self.ghosts {
            g.push((l, f));
        }
    }

    /// The `FishEnv` the fish update reads, as the board is now.
    pub(super) fn fish_env(&self) -> FishEnv {
        FishEnv {
            paused: self.paused,
            has_aliens: self.aliens_in(),
            gus_first: self.aliens.first().is_some_and(|a| a.kind == 4),
        }
    }

    /// One fish's update (`update_fish` on one object) and its effects on
    /// the board, applied at once as the remaster does: prey eaten,
    /// stage-up reveals, Breeder births, corpses, the fish's own death.
    /// `ghost`: it was already eaten this tick (its own death and corpse
    /// are dropped).
    pub fn update_one_fish(&mut self, l: FishList, i: usize, ghost: bool) {
        match l {
            // remaster: a body listed twice (`entries`, a revived one)
            // updates twice, its entries being next to each other.
            FishList::Starcatcher => {
                let (twice, seq) = (self.starcatchers[i].entries > 1, self.starcatchers[i].seq);
                self.update_starcatcher_at(i);
                if twice && let Some(j) = self.starcatchers.iter().position(|s| s.seq == seq) {
                    self.update_starcatcher_at(j);
                }
                return;
            }
            FishList::Guppycruncher => {
                let (twice, seq) = (self.guppycrunchers[i].entries > 1, self.guppycrunchers[i].seq);
                self.update_guppycruncher_at(i);
                if twice && let Some(j) = self.guppycrunchers.iter().position(|g| g.seq == seq) {
                    self.update_guppycruncher_at(j);
                }
                return;
            }
            // remaster: a tank-6 creature (`tank6_board.rs`).
            FishList::Guppy if self.guppies[i].t6.is_some() => {
                self.update_t6_fish(i);
                return;
            }
            _ => {}
        }
        let env = self.fish_env();
        let mut stage_ups = Vec::new();
        let mut new_dead = Vec::new();
        let mut noses = Vec::new();
        let mut eaten = Vec::new();
        let mut larvae_eaten = Vec::new();
        let mut babies = Vec::new();
        let lure = match l {
            FishList::Beetlemuncher => None,
            _ => self
                .fish_pets
                .iter()
                .find(|f| f.kind == crate::fish::FishKind::Gumbo)
                .map(|f| (f.widget_x, f.widget_y)),
        };
        let star_hints =
            matches!(l, FishList::Guppy | FishList::Carnivore) && self.tank == 2 && self.level < 3;
        let mut fishes = std::mem::take(self.fish_vec_mut(l));
        let fed = {
            let prey: &[Fish] = match l {
                FishList::Carnivore => &self.guppies,
                FishList::Ultravore | FishList::Breeder => &self.carnivores,
                _ => &[],
            };
            let larvae: &[crate::larva::Larva] = if l == FishList::Beetlemuncher {
                &self.larvae
            } else {
                &[]
            };
            let mut w = World {
                foods: &mut self.foods,
                coins: &mut self.coins,
                rng: &mut self.rng,
                global: &mut self.global_rng,
                clock: self.clock,
                sample_last: &mut self.sample_last,
                sample_stamps: &mut self.sample_stamps,
                sounds: &mut self.sounds,
                events: &mut self.events,
                stage_ups: &mut stage_ups,
                message: &mut self.message,
                hints: &mut self.hints,
                tutorial: self.tutorial,
                dead_fish: &mut new_dead,
                guppies: prey,
                eaten: &mut eaten,
                larvae,
                larvae_eaten: &mut larvae_eaten,
                potions: &mut noses,
                star_hints,
                shots: &mut self.shots,
                artifacts: &mut self.artifacts,
                song: self.song,
                shelter: self.shelter,
                lure,
                fed: false,
                potion_kills: 0,
                babies: &mut babies,
                remaster: self.rules.remaster,
            };
            fishes[i].update(env, &mut w);
            (w.fed, w.potion_kills)
        };
        let (fed, potion_kills) = fed;
        let me = fishes[i].seq;
        *self.fish_vec_mut(l) = fishes;
        self.fed |= fed;
        self.remaster_state.potion_kills += potion_kills;
        // Prey eaten whole: removed at once, no corpse.
        eaten.sort_unstable();
        eaten.dedup();
        for &k in eaten.iter().rev() {
            match l {
                FishList::Carnivore => {
                    let g = self.guppies.remove(k);
                    self.release_missile(g.missile);
                    self.keep_ghost(FishList::Guppy, g);
                }
                FishList::Ultravore => {
                    let c = self.carnivores.remove(k);
                    self.release_missile(c.missile);
                    self.carnivore_died();
                    self.keep_ghost(FishList::Carnivore, c);
                }
                _ => {}
            }
        }
        if !larvae_eaten.is_empty() {
            for k in larvae_eaten {
                self.larvae[k].dead = true;
            }
            self.larvae.retain(|v| !v.dead);
        }
        for s in stage_ups {
            self.on_stage_up(s);
        }
        // The fish's own death (starved, or turned into a pet).
        let list = self.fish_vec_mut(l);
        if let Some(j) = list.iter().position(|f| f.seq == me)
            && list[j].dead
        {
            let f = list.remove(j);
            self.release_missile(f.missile);
            if l == FishList::Carnivore && !ghost {
                self.carnivore_died();
            }
        }
        if !ghost {
            // remaster: the corpse waits for the dead-fish pass.
            self.dead_fish.extend(new_dead);
        }
        let made_nose = !noses.is_empty();
        self.fish_pets.append(&mut noses);
        if made_nose && self.no_fish() {
            self.add_random_guppy();
        }
        // A Breeder's babies join the fish list; they update next tick.
        self.guppies.append(&mut babies);
    }

    /// A fish leaving with a missile on it takes the missile with it
    /// (`Fish` slot 87 releases its `+0x98`: the missile explodes).
    pub(super) fn release_missile(&mut self, id: Option<u32>) {
        if let Some(id) = id
            && let Some(m) = self.missiles.iter().position(|m| m.kind == 0 && m.id == id)
        {
            self.explode_missile(m);
        }
    }

    /// The fish pass: every fish in insertion order, over a copy of the
    /// list taken before the pass (fish made during it wait a tick).
    pub fn update_fish_pass(&mut self) {
        self.stamp_new();
        self.ghosts = Some(Vec::new());
        for seq in self.fish_order() {
            if let Some((l, i)) = self.find_fish(seq) {
                self.update_one_fish(l, i, false);
            } else if let Some(k) = self
                .ghosts
                .as_ref()
                .and_then(|g| g.iter().position(|(_, f)| f.seq == seq))
            {
                // Eaten earlier in this pass: its update still runs, on
                // a body no longer in the tank.
                let (l, mut f) = self.ghosts.as_mut().expect("in the pass").remove(k);
                f.dead = false;
                let list = self.fish_vec_mut(l);
                list.push(f);
                let i = list.len() - 1;
                self.update_one_fish(l, i, true);
                let list = self.fish_vec_mut(l);
                if let Some(j) = list.iter().position(|f| f.seq == seq) {
                    list.remove(j);
                }
            }
            self.stamp_new();
        }
        self.ghosts = None;
    }

    /// One pet's update by insertion number position: walking pet or fish
    /// pet. Fish pets' births wait a tick (they join the fish list).
    fn update_one_pet(&mut self, which: PetList, i: usize) {
        match which {
            PetList::Walker => self.update_pet(i),
            PetList::Fish => {
                self.update_fish_pet_at(i, &mut Vec::new());
            }
        }
    }

    /// The pet pass: walking and fish pets together, in insertion order,
    /// over a copy of the list.
    pub fn update_pet_pass(&mut self) {
        self.stamp_new();
        let mut order: Vec<u64> = self
            .pets
            .iter()
            .map(|p| p.seq)
            .chain(self.fish_pets.iter().map(|f| f.seq))
            // remaster: the tank-6 pets (ids 24-28) in the same pass.
            .chain(self.t6w.pets.iter().map(|p| p.id))
            .collect();
        order.sort_unstable();
        for seq in order {
            if self.paused {
                break;
            }
            if let Some(i) = self.pets.iter().position(|p| p.seq == seq) {
                self.update_one_pet(PetList::Walker, i);
            } else if let Some(i) = self.fish_pets.iter().position(|f| f.seq == seq) {
                self.update_one_pet(PetList::Fish, i);
            } else if let Some(k) = self.t6w.pets.iter().position(|p| p.id == seq) {
                self.t6_update_pet(k);
            }
            self.stamp_new();
        }
    }

    /// `update_board` (remaster rules), after the clock and pause checks
    /// in [`Board::update`]: the wave, food, the fish, the aliens and
    /// Bilateruses, missiles, dead aliens, dead fish, pets, coins, then
    /// the game-over check at the end of the same tick (C40).
    pub(super) fn update_remaster(&mut self) {
        self.stamp_new();
        self.level_ticks += 1;
        // remaster: C20, the message countdown runs first (`hint_t`), so
        // a line shown this tick still reads its full time at the end.
        self.message.update();
        self.auto_feed();
        // remaster: C07, no level-tick-150 lines.
        if self.money_flash > 0 {
            self.money_flash -= 1;
        }
        if self.shake != 0 {
            self.shake -= 1;
        }
        self.move_lights();
        self.shop.tick();
        // remaster: C03, no ambient-bubble draw.
        self.step_wave();
        self.stamp_new();
        self.update_foods();
        self.update_fish_pass();
        let mut i = 0;
        while i < self.aliens.len() {
            if self.update_alien_at(i) {
                i += 1;
            }
        }
        self.update_bilateruses();
        self.update_missiles();
        self.update_dead_aliens();
        self.warps.retain_mut(Warp::update);
        self.revived.clear();
        self.update_dead_fish();
        self.stamp_new();
        self.update_notes();
        self.update_pet_pass();
        self.shots.retain_mut(Shot::update);
        let mut banked = self.update_coins();
        banked += self.update_pearls();
        self.money = (self.money + banked).min(9_999_999);
        // remaster: coins reaching the counter are earned (`_credit`).
        self.note_earned(banked);
        // remaster: Puck's cores and traps (`Tank6Pets.update_cores`).
        self.t6_update_cores();
        self.stamp_new();
        // remaster: tank 6's bubbles, pearls and BellConchs
        // (`Tank6.update_board`), before the over check.
        if self.tank == 6 {
            self.t6_update_board();
            self.stamp_new();
        }
        // remaster: C40, game over in the tick the last fish goes.
        self.check_last_fish();
        self.tick += 1;
    }

    // ---- Single-step hooks (cause C10). The remaster's tests call one
    // object's or one helper's update; these run the same piece of our
    // update alone, with its effects on the board.

    /// The wave step alone (the remaster's `_step_wave`): the countdown,
    /// the warning, the spawn and the kind's re-roll, then Blip's reticle.
    pub fn step_wave(&mut self) {
        self.update_waves();
        self.blip_reticle();
    }

    /// The bookkeeping of one update without running any object (the
    /// remaster tests' `b["tick"] += 1`): this step's sounds cleared, and
    /// the board clock, tick and level tick advanced.
    pub fn advance_clock(&mut self) {
        self.apply_inputs(&[]);
        self.clock += 1;
        self.tick += 1;
        self.level_ticks += 1;
    }

    /// Walking pet `i`'s update alone (`update_pet` on an `OtherTypePet`),
    /// with its effects (pickups banked, Rufus's hits, Niko's pearl).
    pub fn update_pet_only(&mut self, i: usize) {
        if self.tank == 5 {
            // Tank 5's pets keep only their swim (§2.3).
            self.final_pet(i);
            return;
        }
        self.update_pet(i);
        self.stamp_new();
    }

    /// Fish pet `i`'s update alone (`update_pet` on a fish pet), with its
    /// effects; what it makes (coins, food, guppies) is not updated. False
    /// when the pet was replaced (Presto's revert).
    pub fn update_fish_pet_only(&mut self, i: usize) -> bool {
        if self.tank == 5 {
            let remaster = self.rules.remaster;
            self.fish_pets[i].update_final_pet(&mut self.rng, remaster);
            return true;
        }
        let kept = self.update_fish_pet_at(i, &mut Vec::new());
        self.stamp_new();
        kept
    }

    /// Every pet's update alone, walking and fish pets in insertion order
    /// (the pet pass of the remaster's update).
    pub fn update_pets_only(&mut self) {
        if self.tank == 5 {
            // Tank 5's pets keep only their swim (§2.3).
            self.final_pets();
            return;
        }
        self.update_pet_pass();
    }

    /// The dead-fish pass alone (`update_dead_fish` on every corpse):
    /// corpses sink and Angie's revivals come back as fish.
    pub fn update_dead_fish_only(&mut self) {
        self.update_dead_fish();
        self.stamp_new();
    }

    /// Bilaterus `k`'s leading head's bite alone (the remaster's
    /// `_bil_contact`): a fish or (with Cyrax in) a pet it touches is
    /// eaten, with the board's handling of the meal.
    pub fn bilaterus_contact_only(&mut self, k: usize) {
        let (refs, n_fish, pets, mut prey) = self.bilaterus_prey();
        let mut out = crate::bilaterus::BilOut::default();
        self.bilaterus[k].lead_contact(&mut prey, &mut out);
        self.bilaterus_meals(k, out, &refs, n_fish, &pets);
    }

    /// Cyrax's summon and mini counters alone (the remaster's
    /// `_boss_counters`), at his widget position.
    pub fn boss_counters_only(&mut self) {
        if let Some((x, y)) = self.boss.as_ref().map(|b| (b.widget_x, b.widget_y)) {
            self.boss_counters(x, y);
        }
    }

    /// The remaster's `create_missile` alone: a kind-`kind` missile at
    /// (`x`, `y`) with its record, aimed at `target`: (0..=3, j) fish `j`
    /// of the guppy, carnivore, Ultravore or Breeder list, (4, j) / (5, j)
    /// a fish or walking pet, (6, j) alien `j`. No sound. Returns its index.
    pub fn create_missile_only(&mut self, x: i32, y: i32, target: (u8, usize), kind: i32) -> usize {
        use crate::missile::Missile;
        let id = self.next_missile_id;
        self.next_missile_id += 1;
        let rng = if self.rules.remaster {
            &mut self.rng
        } else {
            &mut self.global_rng
        };
        let mut m = match kind {
            0 => Missile::new_missile(x, y, id, rng),
            1 => Missile::new_missile_k1(x, y, id, rng),
            _ => {
                let mut b = Missile::new_ball(x, y, 0, rng);
                b.id = id;
                b
            }
        };
        if self.rules.remaster {
            m = m.remastered();
        }
        m.target = match target {
            (6, j) => Some(j),
            _ if kind == 1 => Some(0),
            _ => None,
        };
        m.seq = self.take_id();
        self.missiles.push(m);
        let what = match kind {
            0 => "missile",
            1 => "unleash",
            _ => "snd_grow",
        };
        self.log(Event::at(what, f64::from(x), f64::from(y)));
        if target.0 != 6 {
            self.link_missile(target.0, target.1, id);
        }
        self.missiles.len() - 1
    }

    /// remaster: C10, a laser click on missile `mi` alone (the
    /// remaster's `click_missile`): true when the click was taken.
    pub fn click_missile_only(&mut self, mi: usize, x: i32, y: i32) -> bool {
        self.click_missile(mi, x, y)
    }

    /// remaster: C10, a Bilaterus made at (`x`, `y`) alone (the
    /// remaster's `create_bilaterus`); its index.
    pub fn spawn_bilaterus_only(&mut self, x: i32, y: i32) -> usize {
        self.spawn_bilaterus(x, y);
        self.bilaterus.len() - 1
    }

    /// Alien `i`'s bite alone (the remaster's `_alien_contact`): Gus's
    /// food bite; with Cyrax in, a pet in its eat box is lost first;
    /// otherwise the first fish in it is eaten, with the board's handling
    /// of the meal. Nothing moves.
    pub fn alien_contact_only(&mut self, i: usize) {
        self.aliens[i].remaster = self.rules.remaster;
        if self.boss.is_some() {
            let views = self.pet_views();
            let template = Fish::new(0, 0, &mut MtRand::new(0));
            let stand_ins: Vec<Fish> = views
                .iter()
                .map(|v| {
                    let mut f = template.clone();
                    // Marks a pet for the mini's eat box (`Alien::eat_test`).
                    f.kind = crate::fish::FishKind::Itchy;
                    (f.widget_x, f.widget_y) = (v.widget_x, v.widget_y);
                    f
                })
                .collect();
            let prey: Vec<&Fish> = stand_ins.iter().collect();
            let mut out = AlienOut::default();
            self.aliens[i].contact_only(&prey, &[], &[], &mut out);
            if let Some(g) = out.ate {
                let (l, j) = views[g].at;
                self.lose_pet(l, j, true);
                return;
            }
        }
        self.update_alien_with(i, |a, prey, mask, _, foods, _, out| {
            a.contact_only(prey, mask, foods, out);
        });
    }

    /// Alien `i`'s update alone, with its effects (meals, volleys, its
    /// death). False when it died.
    pub fn update_alien_only(&mut self, i: usize) -> bool {
        self.update_alien_at(i)
    }

    /// The dead aliens' update alone (the remaster's dead-alien step).
    pub fn update_dead_aliens_only(&mut self) {
        self.update_dead_aliens();
    }

    /// Alien `i`'s death alone (drop, effects, remains), as the
    /// remaster's alien-death helper.
    pub fn kill_alien_only(&mut self, i: usize) {
        self.kill_alien(i);
    }

    /// Alien `i`'s shot counter and volley alone (no move, no missile
    /// step), as the remaster's alien-shoot helper.
    pub fn alien_shoot_only(&mut self, i: usize) {
        let mut out = AlienOut::default();
        let stand_ins: Vec<Fish> = self
            .starcatchers
            .iter()
            .map(|s| {
                let mut f = Fish::new(s.widget_x, s.widget_y, &mut MtRand::new(0));
                (f.widget_x, f.widget_y, f.stage) = (s.widget_x, s.widget_y, 5);
                f
            })
            .collect();
        let prey: Vec<&Fish> = self
            .guppies
            .iter()
            .chain(&self.carnivores)
            .chain(&self.beetlemunchers)
            .chain(&stand_ins)
            .chain(&self.ultravores)
            .chain(&self.breeders)
            .collect();
        let sheltered = self.shelter.is_some();
        let mask: Vec<bool> = prey
            .iter()
            .map(|f| sheltered && f.kind == crate::fish::FishKind::Guppy && f.stage < 2)
            .collect();
        self.aliens[i].fire_step(&prey, &mask, &mut out);
        if let Some(points) = out.volley {
            // remaster: C10, the shoot helper alone leaves the animation
            // step to the update that calls it.
            let fired = if self.aliens[i].kind == 6 {
                self.fire_volley_k1(i, points)
            } else {
                self.fire_volley(i, points)
            };
            self.aliens[i].reset_volley(fired, &mut self.rng);
        }
    }
}
