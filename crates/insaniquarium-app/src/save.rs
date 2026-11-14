//! Adventure progress on disk: `<config dir>/openinsaniquarium/profile.txt`
//! (the text of `Profile::to_text`). Written whenever the profile changes
//! (level won, bonus bought, pets chosen), so quitting never loses progress.

use std::path::{Path, PathBuf};

use insaniquarium_sim::profile::Profile;

pub const SAVE_FILE: &str = "profile.txt";

/// `<config dir>/openinsaniquarium/profile.txt`.
pub fn file() -> Option<PathBuf> {
    crate::setup::config_file().map(|f| f.with_file_name(SAVE_FILE))
}

/// The saved profile, or `None` (no save yet, or unreadable).
pub fn load_from(path: &Path) -> Option<Profile> {
    Profile::parse(&std::fs::read_to_string(path).ok()?)
}

/// Write through a temporary file and rename, so a crash mid-write can't
/// leave a half-written save.
pub fn save_to(profile: &Profile, path: &Path) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("txt.tmp");
    std::fs::write(&tmp, profile.to_text())?;
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_and_loads() {
        let dir = std::env::temp_dir().join(format!("oi-save-{}", std::process::id()));
        let f = dir.join(SAVE_FILE);
        assert_eq!(load_from(&f), None);
        let mut p = Profile::default();
        p.finish_level(1, 1);
        save_to(&p, &f).unwrap();
        assert_eq!(load_from(&f), Some(p));
        let _ = std::fs::remove_dir_all(dir);
    }
}
