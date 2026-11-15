//! Tank 5, the final battle (5-1): no fish and no feeding; the 18 pets are
//! bait. Cyrax (alien kind 21) warps in at tick 300, wanders, and summons a
//! mini (kind 20) every 75 ticks and a random wave (kinds 4–9) after 300
//! ticks of a clear tank. Only the laser hurts him (3·laser = 30 a hit,
//! at most one hit per 10 ticks). Every pet eaten loses; killing him
//! reveals the free egg piece, which wins.
//!
//! Spec: `docs/remaster-port/tank5-and-bonus.md` §2 (`remaster`: read from
//! the Godot remaster's decompiled GDScript, not replay-tested). A child
//! module of `board`, so it uses the board's private helpers.

use sexy_core::rand::MtRand;

use super::{Board, ClickResult, Dialog};
use crate::alien::{Alien, AlienOut, DeadAlien, Shot, Warp};
use crate::coin::CoinStep;
use crate::event::{Event, alien_event};
use crate::fish::Fish;
use crate::pet::{NIKO, PetOut};
use crate::shop::Slot;
use crate::sound::{Music, Sound};

/// The pets of the final battle, in id order: Stinky … Gash. Angie (18)
/// sits out (the ending says so). remaster: the tank-6 pets
/// ([`FINAL_PETS_T6`]) come after them.
pub const FINAL_PETS: std::ops::RangeInclusive<i32> = 0..=17;
/// remaster: the tank-6 pets in the final battle (`FINAL_PETS` 24-28;
/// docs/remaster-port/tank6-jaw-pets.md §3.7).
pub const FINAL_PETS_T6: std::ops::RangeInclusive<i32> = 24..=28;
/// Cyrax's alien kind (`0x15`).
pub const BOSS: i32 = 21;
/// A mini's alien kind (`0x14`).
pub const MINI: i32 = 20;
/// Wave countdown at the start of 5-1 (`sim/level-start.md`): Cyrax
/// arrives on tick 300.
pub const BOSS_COUNTDOWN: i32 = 300;
/// Clear-tank ticks before Cyrax summons a wave, and ticks per mini.
pub const SUMMON_TICKS: i32 = 300;
pub const MINI_TICKS: i32 = 75;

/// A pet as the aliens see it on tank 5: its widget position, its id and
/// where it lives (list 4 = `fish_pets`, 5 = `pets`, and the index).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct PetView {
    pub widget_x: i32,
    pub widget_y: i32,
    pub id: i32,
    pub at: (u8, usize),
}

/// "%s OF DOOM APPROACHING" (board.md#the-alien-warning-line) with the
/// exe's "FINAL BOSS" / "%d%s FINAL BOSS". remaster: guess that the count
/// is times beaten + 1 with an upper-case English suffix.
pub fn doom_warning(times_beaten: i32) -> String {
    let name = if times_beaten < 1 {
        "FINAL BOSS".to_string()
    } else {
        let n = times_beaten + 1;
        let suffix = match (n % 10, n % 100) {
            (_, 11..=13) => "TH",
            (1, _) => "ST",
            (2, _) => "ND",
            (3, _) => "RD",
            _ => "TH",
        };
        format!("{n}{suffix} FINAL BOSS")
    };
    format!("{name} OF DOOM APPROACHING")
}

impl Board {
    /// `PopulateLevel` for 5-1 (§2.1), after the start bubbles: the wave
    /// countdown, 3 egg pieces already, pets 0..=17 in id order (each with
    /// its position and ctor draws), and no fish.
    pub(super) fn populate_final_battle(&mut self) {
        self.wave_countdown = BOSS_COUNTDOWN;
        self.wave_kind = BOSS;
        self.egg_count = 3;
        for id in FINAL_PETS {
            self.add_pet(id);
        }
        if self.rules.remaster {
            for id in FINAL_PETS_T6 {
                self.add_pet(id);
            }
        }
    }

    /// `Board::Update` on tank 5 (§2.3), after the clock and pause checks.
    pub(super) fn update_final_battle(&mut self) {
        self.level_ticks += 1;
        if self.money_flash > 0 {
            self.money_flash -= 1;
        }
        if self.shake != 0 {
            self.shake -= 1;
        }
        self.move_lights();
        self.shop.tick();
        // The ambient bubble draw, as on the other tanks. remaster: C03,
        // the remaster makes no ambient draws at all.
        if !self.rules.remaster && self.rng.next_range(1000) == 0 {
            let n = (self.rng.next_u31() & 3) + 3;
            for _ in 0..n {
                self.rng.next_range(22);
                self.rng.next_range(6);
            }
            self.play(0x110, Sound::Bubbles);
        }
        self.final_wave();
        self.update_dead_aliens();
        self.warps.retain_mut(Warp::update);
        self.update_boss();
        self.final_aliens();
        self.update_bilateruses();
        self.final_pets();
        self.update_missiles();
        self.has_aliens = self.aliens_in();
        self.shots.retain_mut(Shot::update);
        let mut banked = 0;
        let mut i = 0;
        while i < self.coins.len() {
            match self.coins[i].update_with(false, false) {
                CoinStep::Keep => i += 1,
                CoinStep::Bank(v) => {
                    banked += v;
                    self.coins.remove(i);
                }
                CoinStep::Remove | CoinStep::Explode => {
                    self.coins.remove(i);
                }
            }
        }
        self.money = (self.money + banked).min(9_999_999);
        // remaster: coins reaching the counter are earned (`_credit`).
        self.note_earned(banked);
        // Every pet gone while Cyrax lives: game over (§2.10). There's no
        // "no fish" check on tank 5.
        if self.boss.is_some()
            && self.pets.is_empty()
            && self.fish_pets.is_empty()
            && self.t6w.pets.is_empty()
            && self.dialog.is_none()
        {
            self.paused = true;
            self.dialog = Some(Dialog::GameOver);
            // remaster: the board is over ("over" queued).
            self.log(crate::event::Event::new("over"));
        }
        self.message.update();
        self.tick += 1;
    }

    /// The wave countdown until Cyrax arrives (§2.4): the warning at 275,
    /// the fight music at 1, and at 0 Cyrax at the first drawn spot, the
    /// laser at level 10 and no more waves.
    fn final_wave(&mut self) {
        if self.wave_2c4 != 0 {
            self.wave_2c4 -= 1;
        }
        if self.boss.is_some()
            || self.aliens_in()
            || !self.missiles.is_empty()
            || self.wave_kind == 0
        {
            return;
        }
        self.wave_countdown -= 1;
        match self.wave_countdown {
            275 => {
                // remaster: no warning line (its "warning" event only
                // flashes the tank and sounds).
                if !self.rules.remaster {
                    let text = doom_warning(self.times_beaten);
                    crate::message::show_warning(&mut self.message, &text);
                }
                self.music = Some(Music::Alien);
                // remaster: its own "warning" sound; the original's AWOOGA.
                self.log(Event::new("warning"));
                self.play(0x106, Sound::Awooga);
                self.wave_a = (
                    self.rng.next_range(450) as i32 + 20,
                    self.rng.next_range(195) as i32 + 105,
                );
                self.wave_b = (
                    self.rng.next_range(450) as i32 + 20,
                    self.rng.next_range(195) as i32 + 105,
                );
            }
            1 => self.music = Some(Music::AlienFight),
            c if c <= 0 => {
                let (x, y) = self.wave_a;
                let mut boss = Alien::new(x, y, BOSS, &mut self.rng);
                // remaster: C43 boss relief (NT `_new_alien` type 21).
                let relief = (self.boss_relief - 1).clamp(0, 20);
                if relief > 0 {
                    boss.health = f64::from(5000 - relief * 2500 / 20);
                    boss.max_health = boss.health;
                }
                self.log(alien_event(BOSS, f64::from(x), f64::from(y)));
                self.warps.push(Warp::for_alien(&boss));
                self.boss = Some(boss);
                self.boss_summon = 0;
                self.boss_mini = 0;
                self.laser = 10;
                self.wave_kind = 0;
                // remaster: no shadow draw for him.
                self.sounds.push(Sound::EvilLaff.into());
                self.waves += 1;
                self.wave_countdown = 3000;
            }
            _ => {}
        }
    }

    /// remaster: C10, Cyrax's update alone (the remaster's alien update
    /// called on the boss).
    pub fn update_boss_only(&mut self) {
        self.update_boss();
    }

    /// remaster: C10, Cyrax's death alone (the remaster's alien death
    /// called on the boss), without the laser shot that kills him.
    pub fn boss_death_only(&mut self) {
        self.boss_death();
    }

    /// Cyrax's update (§2.5): the warp-in freeze, his summons while pets
    /// are left, then wander, move and animate. He dies only to the laser.
    fn update_boss(&mut self) {
        let Some(mut boss) = self.boss.take() else {
            return;
        };
        let Some(lunge) = boss.warp_step() else {
            self.boss = Some(boss);
            return;
        };
        if !self.pets.is_empty() || !self.fish_pets.is_empty() || !self.t6w.pets.is_empty() {
            self.boss_counters(boss.widget_x, boss.widget_y);
        }
        boss.boss_tail(lunge, &mut self.rng);
        let dead = boss.health <= 0.0;
        self.boss = Some(boss);
        if dead {
            self.boss_death();
        }
    }

    /// `_boss_counters` (§2.5): a summoned wave after 300 clear ticks (the
    /// count holds while anything is in), a mini at his top-left every 75.
    pub(super) fn boss_counters(&mut self, ix: i32, iy: i32) {
        if !self.aliens_in() {
            self.boss_summon += 1;
            if self.boss_summon >= SUMMON_TICKS {
                self.boss_summon = 0;
                let sel = self.rng.next_range(6) as i32 + 4;
                let x = self.rng.next_range(450) as i32 + 20;
                let y = self.rng.next_range(195) as i32 + 105;
                // remaster: a 4th draw, `r % 5 == 0`, swaps in the tank-6
                // Abyss Jaw (docs/remaster-port/tank6-jaw-pets.md §2.5).
                let sel = if self.rules.remaster && self.rng.next_range(5) == 0 {
                    crate::abyss_jaw::KIND
                } else {
                    sel
                };
                self.summon(sel, x, y);
            }
        }
        self.boss_mini += 1;
        if self.boss_mini >= MINI_TICKS {
            self.boss_mini = 0;
            // No sound, no warp (remaster).
            let m = self.new_alien(ix, iy, MINI); // C06
            self.aliens.push(m);
            self.has_aliens = true;
        }
    }

    /// `_spawn_selector`: 4 Gus, 5 Destructor, 6 Ulysses, 7 Psychosquid,
    /// 8 a Bilaterus, 9 Sylvester and Balrog 120 px to his right; each
    /// with its warp and arrival sound. remaster: no shadow draws.
    fn summon(&mut self, sel: i32, x: i32, y: i32) {
        let spawns: &[(i32, i32)] = if sel == 9 {
            &[(1, x), (3, (x + 120).clamp(20, 469))]
        } else {
            &[(sel, x)]
        };
        for &(kind, x) in spawns {
            if kind == 8 {
                self.spawn_bilaterus(x, y);
                self.log(alien_event(8, f64::from(x), f64::from(y)));
                continue;
            }
            let a = self.new_alien(x, y, kind); // C06
            self.log(alien_event(kind, f64::from(x), f64::from(y)));
            self.warps.push(Warp::for_alien(&a));
            self.aliens.push(a);
            let arrival = match kind {
                4 => Sound::Guffaw,
                5 => Sound::Interfer,
                6 => Sound::Roar2,
                7 => Sound::Roar3,
                _ => Sound::Roar,
            };
            self.sounds.push(arrival.into());
        }
        self.has_aliens = true;
    }

    /// `_boss_death` (§2.10): the minis, summoned aliens and Bilateruses
    /// vanish silently; his debris, explosion and corpse; the egg piece is
    /// revealed; the music fades to silence. Missiles in flight keep going.
    pub(super) fn boss_death(&mut self) {
        let Some(boss) = self.boss.take() else {
            return;
        };
        self.aliens.clear();
        self.bilaterus.clear();
        self.has_aliens = false;
        // Stanley's balls (kind 2) aimed at the aliens go with them.
        self.missiles.retain(|m| m.kind != 2);
        self.death_debris(boss.widget_x, boss.widget_y, false);
        // remaster: `_alien_death_effects` queues the explosion.
        self.log(Event::at("explosion", boss.x, boss.y));
        self.play(0x11d, Sound::Explode);
        self.play(0x11e, Sound::Explosion1);
        // remaster: a 150-px explosion at his centre (a cosmetic boom).
        if self.shots.len() < 20 {
            self.shots.push(Shot {
                kind: 3,
                delay: 0,
                age: 0,
                frame: 0,
                r: 255,
                widget_x: boss.widget_x + 40,
                widget_y: boss.widget_y + 40,
            });
        }
        self.dead_aliens.push(DeadAlien::new(
            boss.x as i32,
            boss.y as i32,
            boss.cel,
            BOSS,
            boss.last_vx >= 0.0,
        ));
        self.shop.reveal(Slot::EggPiece, true);
        self.music = Some(Music::Tank);
    }

    /// The aliens' pass on tank 5 (§2.6): minis and summoned aliens hunt
    /// the nearest pet; a pet they touch is lost.
    fn final_aliens(&mut self) {
        let template = Fish::new(0, 0, &mut MtRand::new(0));
        let mut i = 0;
        while i < self.aliens.len() {
            // remaster: a summoned Abyss Jaw hunts the pets with its own
            // update (docs/remaster-port/tank6-jaw-pets.md §2.5); a
            // paralysed alien skips its turn.
            if self.aliens[i].t6.jaw.is_some() || self.aliens[i].t6.par_t > 0 {
                let n = self.dead_aliens.len();
                let alive = if self.aliens[i].t6.jaw.is_some() {
                    self.update_jaw(i)
                } else {
                    self.t6_paralysed_turn(i)
                };
                if alive {
                    i += 1;
                } else {
                    self.update_dead_aliens_from(n);
                }
                continue;
            }
            let views = if self.boss.is_some() {
                self.pet_views()
            } else {
                Vec::new()
            };
            let stand_ins: Vec<Fish> = views
                .iter()
                .map(|v| {
                    let mut f = template.clone();
                    // Marks a pet for the mini's eat box (`Alien::eat_test`).
                    f.kind = crate::fish::FishKind::Itchy;
                    (f.widget_x, f.widget_y) = (v.widget_x, v.widget_y);
                    (f.x, f.y) = (f64::from(v.widget_x), f64::from(v.widget_y));
                    f.missile = self
                        .pet_targets
                        .iter()
                        .find(|&&(_, p)| p == v.id)
                        .map(|&(m, _)| m);
                    f
                })
                .collect();
            let prey: Vec<&Fish> = stand_ins.iter().collect();
            let mut out = AlienOut::default();
            self.aliens[i].remaster = self.rules.remaster;
            self.aliens[i].update_with_food(&prey, &[], None, &[], &mut self.rng, &mut out);
            if let Some((x, y)) = out.toggled {
                self.log(alien_event(7, x, y));
            }
            if out.became_normal {
                self.message.timer = 0;
                self.play(0x135, Sound::Roar3);
            }
            if let Some(points) = out.volley {
                let fired = if self.aliens[i].kind == 6 {
                    self.fire_volley_k1(i, points)
                } else {
                    self.fire_volley(i, points)
                };
                self.aliens[i].finish_volley(fired, &mut self.rng);
                out.died = self.aliens[i].health <= 0.0;
            }
            if let Some(g) = out.ate {
                let (l, j) = views[g].at;
                self.lose_pet(l, j, true);
            }
            if out.died {
                let n = self.dead_aliens.len();
                self.kill_alien(i);
                self.update_dead_aliens_from(n);
                continue;
            }
            i += 1;
        }
    }

    /// Pets on tank 5 (§2.8) only swim: no coin chase (Stinky, Clyde), no
    /// pearl (Niko), no alien chase (Rufus: the original's behaviour; the
    /// remaster lets him punch for no damage), no snap (Rhubarb).
    /// remaster: Stinky and Rhubarb skip their move step there; here they
    /// still wander.
    /// remaster: C28, Stinky and Rhubarb skip their move step, Stinky's
    /// shell and Rufus's chase see the minis, and Rufus punches them (no
    /// damage while the boss exists).
    pub(super) fn final_pets(&mut self) {
        for i in 0..self.pets.len() {
            self.final_pet(i);
        }
        let remaster = self.rules.remaster;
        for f in &mut self.fish_pets {
            f.update_final_pet(&mut self.rng, remaster);
        }
        // remaster: the tank-6 pets keep their abilities on tank 5.
        let mut k = 0;
        while k < self.t6w.pets.len() {
            self.t6_update_pet(k);
            k += 1;
        }
    }

    /// Walking pet `i`'s update on tank 5.
    pub(super) fn final_pet(&mut self, i: usize) {
        let mut out = PetOut::default();
        if self.rules.remaster {
            let has_aliens = self.aliens_in();
            self.pets[i].tank5 = true;
            self.pets[i].boss = self.boss.is_some();
            self.pets[i].update(has_aliens, &self.aliens, &[], &[], &mut self.rng, &mut out);
            self.pets[i].tank5 = false;
            self.pets[i].boss = false;
            for &(a, damage) in &out.hits {
                if self.boss.is_none() {
                    self.aliens[a].health -= damage;
                }
                let at = (self.aliens[a].x, self.aliens[a].y);
                self.pet_punch(10, at);
            }
        } else {
            self.pets[i].update(false, &[], &[], &[], &mut self.rng, &mut out);
        }
        if self.pets[i].id == NIKO {
            self.pets[i].shell = 0;
        }
    }

    /// A click on tank 5 (`mouse_down`, §2.7), after the shop: a coin
    /// first (and a shot if it's over an alien), else the laser while
    /// anything can be shot. No feeding.
    pub(super) fn final_battle_click(&mut self, x: i32, y: i32, slop: i32) -> ClickResult {
        if let Some(i) = self.coins.iter().rposition(|c| !c.collected && c.hit_slop(x, y, slop)) {
            if self.aliens.iter().any(|a| a.contains(x, y)) {
                self.shoot(x, y);
            }
            let c = &mut self.coins[i];
            if !c.collected {
                c.collect();
                let (kind, cx, cy) = (c.kind, c.x, c.y);
                self.collect_coin_sound(kind, cx, cy);
            }
            return ClickResult::CoinCollected;
        }
        // remaster: C28, pet clicks (Walter) come before the laser here too.
        if self.rules.remaster
            && let Some(r) = self.walter_click_remaster(x, y)
        {
            return r;
        }
        if self.boss.is_some() || self.aliens_in() || self.missiles.iter().any(|m| m.kind <= 1) {
            return self.shoot(x, y);
        }
        // remaster: the press is held (`mouse_down`) and stamped, but tank 5
        // drops no food.
        if self.rules.remaster {
            self.feed_hold = Some(self.level_ticks);
            self.hold_pos = (x, y);
            self.note_click();
        }
        ClickResult::Ignored
    }

    /// Every pet, sorted by id (the remaster keeps one pet list in id
    /// order; here they're split between `fish_pets` and `pets`).
    pub(super) fn pet_views(&self) -> Vec<PetView> {
        let mut v: Vec<PetView> = self
            .fish_pets
            .iter()
            .enumerate()
            .map(|(j, f)| PetView {
                widget_x: f.widget_x,
                widget_y: f.widget_y,
                id: Self::fish_pet_id(f),
                at: (4, j),
            })
            .chain(self.pets.iter().enumerate().map(|(j, p)| PetView {
                widget_x: p.widget_x,
                widget_y: p.widget_y,
                id: p.id,
                at: (5, j),
            }))
            // remaster: the tank-6 pets (list 6).
            .chain(self.t6w.pets.iter().enumerate().map(|(j, p)| PetView {
                widget_x: p.ix,
                widget_y: p.iy,
                id: p.pet,
                at: (6, j),
            }))
            .collect();
        v.sort_by_key(|p| p.id);
        v
    }

    /// Pet `id`'s widget position, if it's in the tank.
    pub fn pet_position(&self, id: i32) -> Option<(i32, i32)> {
        self.pet_views()
            .into_iter()
            .find(|v| v.id == id)
            .map(|v| (v.widget_x, v.widget_y))
    }

    /// Where pet `id` lives now, as (list, index).
    pub(super) fn pet_at(&self, id: i32) -> Option<(u8, usize)> {
        self.pet_views().into_iter().find(|v| v.id == id).map(|v| v.at)
    }

    /// The farthest pet from (`cx`, `cy`) with no missile on it, if it's
    /// farther than `best` (the farthest fish's squared distance).
    pub(super) fn farthest_free_pet(&self, cx: i32, cy: i32, mut best: i32) -> Option<(u8, usize)> {
        let mut pick = None;
        for v in self.pet_views() {
            if self.pet_targets.iter().any(|&(_, p)| p == v.id) {
                continue;
            }
            let dx = cx.wrapping_sub(v.widget_x + 40);
            let dy = cy.wrapping_sub(v.widget_y + 40);
            let d = dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy));
            if best < d {
                best = d;
                pick = Some(v.at);
            }
        }
        pick
    }

    /// Link missile `id` to its target (`c`, `j`): a fish's `+0x98`, or a
    /// tank-5 pet through [`Board::pet_targets`].
    pub(super) fn link_missile(&mut self, c: u8, j: usize, id: u32) {
        let pid = match c {
            4 => Self::fish_pet_id(&self.fish_pets[j]),
            5 => self.pets[j].id,
            6 => self.t6w.pets[j].pet,
            _ => {
                self.fish_list_mut(c)[j].missile = Some(id);
                return;
            }
        };
        self.pet_targets.push((id, pid));
    }

    /// `_lose_pet` (§2.6): the pet (list `l` 4 or 5, index `j`) is gone and
    /// counted lost, with the eat sound and gore. With `drop_missile`, a
    /// missile homing on it explodes (a missile hit removes its own).
    pub(super) fn lose_pet(&mut self, l: u8, j: usize, drop_missile: bool) {
        let (id, wx, wy, x, y) = if l == 4 {
            let f = self.fish_pets.remove(j);
            (Self::fish_pet_id(&f), f.widget_x, f.widget_y, f.x, f.y)
        } else if l == 6 {
            let p = self.t6w.pets.remove(j);
            (p.pet, p.ix, p.iy, p.x, p.y)
        } else {
            let p = self.pets.remove(j);
            (p.id, p.widget_x, p.widget_y, p.x, p.y)
        };
        if !self.pets_lost.contains(&id) {
            self.pets_lost.push(id);
        }
        let linked: Vec<u32> = self
            .pet_targets
            .iter()
            .filter(|&&(_, p)| p == id)
            .map(|&(m, _)| m)
            .collect();
        self.pet_targets.retain(|&(_, p)| p != id);
        if drop_missile {
            for m in linked {
                if let Some(mi) = self.missiles.iter().position(|x| x.id == m) {
                    self.explode_missile(mi);
                }
            }
        }
        // remaster: `_lose_pet` queues "eaten" at the pet.
        self.log(crate::event::Event::at("eaten", x, y));
        self.eat_gore(wx, wy);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::Input;

    fn final_board(seed: u32) -> Board {
        Board::start_level(MtRand::new(seed), MtRand::new(seed + 1), 5, 1, &[])
    }

    fn run_until(b: &mut Board, limit: u32, until: impl Fn(&Board) -> bool) {
        for _ in 0..limit {
            if until(b) {
                return;
            }
            b.step(&[]);
        }
        panic!("condition not reached in {limit} ticks");
    }

    #[test]
    fn setup_has_18_pets_no_fish_and_a_hidden_free_egg() {
        let b = final_board(1);
        let mut ids: Vec<i32> = b.pet_views().iter().map(|v| v.id).collect();
        ids.dedup();
        assert_eq!(ids, (0..=17).collect::<Vec<_>>());
        assert!(b.guppies.is_empty() && b.breeders.is_empty());
        assert_eq!((b.wave_countdown, b.egg_count), (BOSS_COUNTDOWN, 3));
        let egg = Slot::EggPiece as usize;
        assert_eq!((b.shop.position[egg], b.shop.price[egg]), (Some(6), 0));
        assert!(!b.shop.revealed[egg]);
        assert!(Slot::ALL.iter().all(|&s| s == Slot::EggPiece || b.shop.position[s as usize].is_none()));
    }

    #[test]
    fn boss_arrives_on_tick_300_with_5000_hp_and_laser_10() {
        let mut b = final_board(2);
        for _ in 0..299 {
            b.step(&[]);
        }
        assert!(b.boss.is_none());
        assert!(b.message.warning && b.message.text == "FINAL BOSS OF DOOM APPROACHING");
        b.step(&[]);
        let boss = b.boss.as_ref().expect("Cyrax on tick 300");
        assert_eq!((boss.kind, boss.health, b.laser), (BOSS, 5000.0, 10));
        assert!(b.sounds.iter().any(|p| p.sound == Sound::EvilLaff));
        // No feeding on tank 5: a click before he arrives does nothing.
        let mut c = final_board(2);
        c.step(&[Input::Click { x: 300, y: 250 }]);
        assert!(c.foods.is_empty());
        assert_eq!(c.money, 200);
    }

    #[test]
    fn laser_does_30_at_most_once_per_10_ticks() {
        let mut b = final_board(3);
        run_until(&mut b, 400, |b| b.boss.as_ref().is_some_and(|a| a.warp == 0));
        let mut hits = 0;
        for _ in 0..100 {
            let a = b.boss.as_ref().unwrap();
            let (x, y) = (a.widget_x + 80, a.widget_y + 80);
            let before = a.health;
            b.step(&[Input::Click { x, y }]);
            let after = b.boss.as_ref().unwrap().health;
            if after < before {
                assert_eq!(before - after, 30.0);
                hits += 1;
            }
        }
        // Clicking every tick: one hit, then 10 ticks of cooldown.
        assert!((9..=10).contains(&hits), "{hits} hits in 100 ticks");
    }

    #[test]
    fn minis_come_every_75_ticks_and_eat_pets() {
        let mut b = final_board(4);
        run_until(&mut b, 400, |b| b.boss.is_some());
        let t0 = b.tick;
        run_until(&mut b, 200, |b| b.aliens.iter().any(|a| a.kind == MINI));
        let dt = b.tick - t0;
        // 6 frozen warp ticks, then 75 counted ones.
        assert!((75..=85).contains(&dt), "first mini after {dt} ticks");
        let m = b.aliens.iter().find(|a| a.kind == MINI).unwrap();
        assert_eq!((m.health, m.size()), (1.0, 80));
        let n = b.pets.len() + b.fish_pets.len();
        run_until(&mut b, 3000, |b| !b.pets_lost.is_empty());
        assert!(b.pets.len() + b.fish_pets.len() < n);
    }

    #[test]
    fn killing_him_reveals_the_free_egg_and_buying_it_wins() {
        let mut b = final_board(5);
        run_until(&mut b, 400, |b| b.boss.is_some());
        b.step(&[]);
        b.boss.as_mut().unwrap().health = 30.0;
        b.boss.as_mut().unwrap().warp = 0;
        let a = b.boss.as_ref().unwrap();
        let (x, y) = (a.widget_x + 80, a.widget_y + 80);
        b.step(&[Input::Click { x, y }]);
        assert!(b.boss.is_none());
        assert!(b.aliens.is_empty() && b.bilaterus.is_empty());
        assert_eq!(b.dead_aliens.last().map(|d| d.kind), Some(BOSS));
        assert!(b.shop.revealed[Slot::EggPiece as usize]);
        b.money = 0;
        b.step(&[Input::Buy(Slot::EggPiece)]);
        assert!(b.level_complete);
    }

    #[test]
    fn losing_every_pet_is_game_over() {
        let mut b = final_board(6);
        run_until(&mut b, 400, |b| b.boss.is_some());
        b.pets.clear();
        b.fish_pets.clear();
        b.t6w.pets.clear();
        b.step(&[]);
        assert_eq!(b.dialog, Some(Dialog::GameOver));
        assert!(b.paused);
    }

    #[test]
    fn a_clear_tank_summons_a_wave_after_300_ticks() {
        let mut b = final_board(7);
        run_until(&mut b, 400, |b| b.boss.is_some());
        // Keep the tank clear of minis so only the summon counter runs.
        for _ in 0..400 {
            b.aliens.retain(|a| a.kind != MINI);
            b.step(&[]);
            if b.aliens.iter().any(|a| a.kind != MINI) || !b.bilaterus.is_empty() {
                assert!(b.aliens.iter().all(|a| (1..=7).contains(&a.kind) || a.kind == MINI));
                return;
            }
        }
        panic!("no summoned wave");
    }

    #[test]
    fn doom_warning_counts_the_times_beaten() {
        assert_eq!(doom_warning(0), "FINAL BOSS OF DOOM APPROACHING");
        assert_eq!(doom_warning(1), "2ND FINAL BOSS OF DOOM APPROACHING");
        assert_eq!(doom_warning(10), "11TH FINAL BOSS OF DOOM APPROACHING");
    }
}
