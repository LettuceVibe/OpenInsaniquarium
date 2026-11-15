//! The Virtual Tank's save file and clock (remaster port,
//! `docs/remaster-port/virtual-tank.md` §2): `<config dir>/openinsaniquarium/
//! virtual-tank.txt` (next to `settings.txt`), written atomically; and the
//! local day number the sim's day logic runs on (the sim never reads the
//! clock).

use std::io::Write;
use std::path::{Path, PathBuf};

use insaniquarium_sim::virtual_tank::{VirtualTank, day_number};

pub const VT_FILE: &str = "virtual-tank.txt";

/// `<config dir>/openinsaniquarium/virtual-tank.txt`.
pub fn file() -> Option<PathBuf> {
    crate::setup::config_file().map(|p| p.with_file_name(VT_FILE))
}

/// Load the tank, or a new one (store seed `default_seed`) when the file
/// is missing or unreadable.
pub fn load(path: Option<&Path>, default_seed: u32) -> VirtualTank {
    path.and_then(|p| std::fs::read_to_string(p).ok())
        .map_or_else(
            || VirtualTank::new(default_seed),
            |t| VirtualTank::from_text(&t, default_seed),
        )
}

/// Write `text` to `path` atomically: a temporary file in the same
/// folder, flushed, then renamed over the old one.
pub fn save_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path)
}

/// Seconds since the Unix epoch.
pub fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// The local time zone's offset from UTC at `unix`, in seconds (east
/// positive), DST included.
#[cfg(unix)]
#[allow(unsafe_code)] // localtime_r: the only way to the zone without a crate.
pub fn utc_offset(unix: i64) -> i64 {
    let t = unix as libc::time_t;
    // SAFETY: `localtime_r` writes only into `tm`, which outlives the call;
    // `t` is a valid time_t on the stack.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let ok = unsafe { !libc::localtime_r(&t, &mut tm).is_null() };
    if ok { tm.tm_gmtoff as i64 } else { 0 }
}

/// TODO(port): the local zone on non-Unix targets; days roll over at UTC
/// midnight there for now.
#[cfg(not(unix))]
pub fn utc_offset(_unix: i64) -> i64 {
    0
}

/// Today's local day number.
pub fn today() -> i64 {
    let now = unix_now();
    day_number(now, utc_offset(now))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_save_round_trips() {
        let dir = std::env::temp_dir().join(format!("oi-vt-save-{}", std::process::id()));
        let path = dir.join(VT_FILE);
        let mut t = VirtualTank::new(77);
        t.selected_backdrop = 0;
        save_atomic(&path, &t.to_text()).unwrap();
        // Overwrite in place; no temporary file stays behind.
        save_atomic(&path, &t.to_text()).unwrap();
        assert_eq!(load(Some(&path), 1), t);
        assert!(!dir.join("virtual-tank.txt.tmp").exists());
        assert_eq!(load(Some(&dir.join("missing.txt")), 5).store_seed, 5);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A version-1 file (before the Deluxe fields) loads with their Deluxe
    /// defaults and is rewritten as version 2.
    #[test]
    fn old_save_file_migrates() {
        let dir = std::env::temp_dir().join(format!("oi-vt-migrate-{}", std::process::id()));
        let path = dir.join(VT_FILE);
        let old = "version=1\nfish.3.species=guppy\nfish.3.born=20000\nfish.3.mood=5\n";
        save_atomic(&path, old).unwrap();
        let t = load(Some(&path), 1);
        let f = &t.fish[0];
        assert_eq!((f.mood, f.born_time, f.money_back), (5, 20_000 * 86_400, true));
        assert_eq!((t.saved_at, t.transients.feeders.len()), (0, 0));
        save_atomic(&path, &t.to_text()).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.lines().any(|l| l == "version=2"), "{text}");
        assert_eq!(load(Some(&path), 1), t);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn today_is_near_the_utc_day() {
        let utc = unix_now().div_euclid(86_400);
        assert!((today() - utc).abs() <= 1);
    }
}
