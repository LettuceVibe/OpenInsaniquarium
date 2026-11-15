//! Players on disk (remaster port, `docs/remaster-port/players.md` §1.4).
//!
//! ```text
//! <config dir>/openinsaniquarium/
//!   players.txt                    the roster (`Roster::to_text`)
//!   players/<id>/profile.txt       Adventure progress (`Profile::to_text`)
//!   players/<id>/virtual-tank.txt  the Virtual Tank (`VirtualTank::to_text`)
//!   players/<id>/level.txt         a level in progress (`LevelSave::to_text`)
//! ```
//!
//! The single-player saves from before (`profile.txt`, `virtual-tank.txt`
//! next to `players.txt`) are copied into the first player the first time
//! (the originals are left in place), so nothing is lost.

use std::path::{Path, PathBuf};

use insaniquarium_sim::level_save::LevelSave;
use insaniquarium_sim::players::Roster;

use crate::{save, vt_save};

pub const ROSTER_FILE: &str = "players.txt";
pub const LEVEL_FILE: &str = "level.txt";

/// Where the players live: a folder (normally `<config dir>/openinsaniquarium`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Store {
    pub dir: PathBuf,
}

impl Store {
    /// The store in the config folder.
    pub fn default_dir() -> Option<Store> {
        let f = crate::setup::config_file()?;
        Some(Store {
            dir: f.parent()?.to_path_buf(),
        })
    }

    pub fn roster_file(&self) -> PathBuf {
        self.dir.join(ROSTER_FILE)
    }

    pub fn player_dir(&self, id: u32) -> PathBuf {
        self.dir.join("players").join(id.to_string())
    }

    pub fn profile_file(&self, id: u32) -> PathBuf {
        self.player_dir(id).join(save::SAVE_FILE)
    }

    pub fn vt_file(&self, id: u32) -> PathBuf {
        self.player_dir(id).join(vt_save::VT_FILE)
    }

    pub fn level_file(&self, id: u32) -> PathBuf {
        self.player_dir(id).join(LEVEL_FILE)
    }

    /// Load the roster and every player's profile. With no roster yet:
    /// the old single-player saves become the first (unnamed) player, or
    /// a fresh placeholder is made. A fresh placeholder isn't written
    /// until something changes; a migrated one is, at once.
    pub fn load(&self) -> Roster {
        if let Some(mut r) = std::fs::read_to_string(self.roster_file())
            .ok()
            .and_then(|t| Roster::parse(&t))
        {
            for p in &mut r.players {
                // A missing profile is a player who hasn't won anything yet.
                p.profile = save::load_from(&self.profile_file(p.id))
                    .unwrap_or_else(insaniquarium_sim::players::new_profile);
            }
            return r;
        }
        self.migrate().unwrap_or_default()
    }

    /// Copy the pre-players saves into player 1.
    fn migrate(&self) -> Option<Roster> {
        let old_profile = self.dir.join(save::SAVE_FILE);
        let old_vt = self.dir.join(vt_save::VT_FILE);
        if !old_profile.exists() && !old_vt.exists() {
            return None;
        }
        let profile = save::load_from(&old_profile).unwrap_or_default();
        let r = Roster::fresh(profile);
        let id = r.players[0].id;
        let copy = |from: &Path, to: PathBuf| -> std::io::Result<()> {
            if from.exists() {
                let text = std::fs::read_to_string(from)?;
                vt_save::save_atomic(&to, &text)?;
            }
            Ok(())
        };
        if let Err(e) = copy(&old_profile, self.profile_file(id))
            .and_then(|()| copy(&old_vt, self.vt_file(id)))
            .and_then(|()| vt_save::save_atomic(&self.roster_file(), &r.to_text()))
        {
            eprintln!("couldn't move the old saves into the first player: {e}");
        }
        Some(r)
    }

    pub fn save_roster(&self, r: &Roster) -> std::io::Result<()> {
        vt_save::save_atomic(&self.roster_file(), &r.to_text())
    }

    pub fn save_profile(
        &self,
        id: u32,
        p: &insaniquarium_sim::profile::Profile,
    ) -> std::io::Result<()> {
        save::save_to(p, &self.profile_file(id))
    }

    /// The player's level in progress, if a readable one is saved.
    pub fn read_level(&self, id: u32) -> Option<LevelSave> {
        LevelSave::parse(&std::fs::read_to_string(self.level_file(id)).ok()?)
    }

    pub fn write_level(&self, id: u32, s: &LevelSave) -> std::io::Result<()> {
        vt_save::save_atomic(&self.level_file(id), &s.to_text())
    }

    pub fn delete_level(&self, id: u32) -> std::io::Result<()> {
        match std::fs::remove_file(self.level_file(id)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    /// A deleted player's folder (the player confirmed "Are You Sure?").
    pub fn delete_player(&self, id: u32) -> std::io::Result<()> {
        match std::fs::remove_dir_all(self.player_dir(id)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    /// Write what changed between `old` and `new` (the roster file, and
    /// each player's profile).
    pub fn save_changes(&self, old: Option<&Roster>, new: &Roster) -> std::io::Result<()> {
        let names = |r: &Roster| {
            (
                r.active,
                r.placeholder,
                r.next_id,
                r.players
                    .iter()
                    .map(|p| (p.id, p.name.clone()))
                    .collect::<Vec<_>>(),
            )
        };
        if old.is_none_or(|o| names(o) != names(new)) {
            self.save_roster(new)?;
        }
        for p in &new.players {
            let before = old.and_then(|o| o.players.iter().find(|q| q.id == p.id));
            if before.is_none_or(|b| b.profile != p.profile) {
                self.save_profile(p.id, &p.profile)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use insaniquarium_sim::level_save::LevelLog;
    use insaniquarium_sim::profile::Profile;
    use insaniquarium_sim::virtual_tank::VirtualTank;
    use sexy_core::rand::MtRand;

    fn temp(tag: &str) -> Store {
        let dir = std::env::temp_dir().join(format!("oi-players-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Store { dir }
    }

    #[test]
    fn fresh_store_is_one_unsaved_placeholder() {
        let s = temp("fresh");
        let r = s.load();
        assert!(r.placeholder && r.players.len() == 1);
        assert!(!s.roster_file().exists(), "nothing written yet");
    }

    #[test]
    fn old_saves_become_the_first_player() {
        let s = temp("migrate");
        let mut p = Profile::default();
        p.finish_level(1, 1);
        p.shells = 321;
        save::save_to(&p, &s.dir.join(save::SAVE_FILE)).unwrap();
        let vt = VirtualTank::new(42);
        vt_save::save_atomic(&s.dir.join(vt_save::VT_FILE), &vt.to_text()).unwrap();
        let r = s.load();
        assert!(r.placeholder, "asks for a name, keeping the progress");
        assert_eq!(r.players[0].profile, p);
        let id = r.players[0].id;
        assert_eq!(vt_save::load(Some(&s.vt_file(id)), 1), vt);
        assert!(s.dir.join(save::SAVE_FILE).exists(), "the original is kept");
        // Naming the player keeps the migrated progress.
        let mut r = s.load();
        assert!(r.create("Lettie"));
        s.save_changes(None, &r).unwrap();
        let back = s.load();
        assert_eq!(back.active_name(), "Lettie");
        assert_eq!(back.players[0].profile.shells, 321);
        assert!(!back.placeholder);
        let _ = std::fs::remove_dir_all(&s.dir);
    }

    #[test]
    fn players_save_and_load_with_their_own_files() {
        let s = temp("roster");
        let mut r = Roster::default();
        r.create("Al");
        r.create("Bea");
        r.players[1].profile.shells = 777;
        s.save_changes(None, &r).unwrap();
        let back = s.load();
        assert_eq!(back, r);
        // Only what changed is rewritten.
        let mut r2 = back.clone();
        r2.players[0].profile.level = 3;
        std::fs::remove_file(s.profile_file(r2.players[1].id)).unwrap();
        s.save_changes(Some(&back), &r2).unwrap();
        assert!(!s.profile_file(r2.players[1].id).exists());
        assert_eq!(s.load().players[0].profile.level, 3);
        // Each player has their own level save (T2802).
        let log = LevelLog::new(&Profile::default(), &MtRand::new(1), &MtRand::new(2));
        let save = LevelSave {
            tank: 1,
            level: 2,
            log,
            digest: 9,
        };
        assert_eq!(s.read_level(1), None);
        s.delete_level(1).unwrap();
        s.write_level(1, &save).unwrap();
        assert_eq!(s.read_level(1), Some(save));
        assert_eq!(s.read_level(2), None);
        s.delete_level(1).unwrap();
        assert_eq!(s.read_level(1), None);
        s.delete_player(1).unwrap();
        assert!(!s.player_dir(1).exists());
        let _ = std::fs::remove_dir_all(&s.dir);
    }
}
