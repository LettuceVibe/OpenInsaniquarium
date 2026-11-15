//! The Virtual Tank's save file and clock (remaster port,
//! `docs/remaster-port/virtual-tank.md` §2): `<config dir>/openinsaniquarium/
//! virtual-tank.txt` (next to `settings.txt`), written atomically; and the
//! local day number the sim's day logic runs on (the sim never reads the
//! clock).

use std::io::Write;
use std::path::{Path, PathBuf};

use insaniquarium_sim::virtual_tank::{VirtualTank, day_number};

pub const VT_FILE: &str = "virtual-tank.txt";
/// The last day the game saw (Deluxe's registry value `ldinfo`), shared
/// by every player: `<config dir>/openinsaniquarium/vt-last-day.txt`.
pub const LAST_DAY_FILE: &str = "vt-last-day.txt";

/// `<config dir>/openinsaniquarium/vt-last-day.txt`.
pub fn last_day_file() -> Option<PathBuf> {
    crate::setup::config_file().map(|p| p.with_file_name(LAST_DAY_FILE))
}

fn read_last_day(path: &Path) -> Option<i64> {
    std::fs::read_to_string(path).ok()?.trim().parse().ok()
}

/// Record that `today` was seen: the file keeps the latest day.
pub fn note_last_day(path: Option<&Path>, today: i64) {
    let Some(p) = path else { return };
    if read_last_day(p).is_some_and(|d| d >= today) {
        return;
    }
    if let Err(e) = save_atomic(p, &format!("{today}\n")) {
        eprintln!("couldn't save {}: {e}", p.display());
    }
}

/// The store's stock day for this run (Deluxe `app+0x748`, written once
/// at launch as `max(real day, ldinfo)`; `virtual-tank-store.md` "Stock
/// day and seed"): winding the clock back never brings back an old
/// stock. Records the day seen.
pub fn store_day_at_launch(path: Option<&Path>, today: i64) -> i64 {
    let day = path.and_then(read_last_day).map_or(today, |d| d.max(today));
    note_last_day(path, day);
    day
}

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
    fn store_day_never_goes_back() {
        let dir = std::env::temp_dir().join(format!("oi-vt-day-{}", std::process::id()));
        let path = dir.join(LAST_DAY_FILE);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(store_day_at_launch(Some(&path), 100), 100);
        // The clock wound back: still day 100.
        assert_eq!(store_day_at_launch(Some(&path), 90), 100);
        // A later day moves it on, and noting an earlier one doesn't.
        note_last_day(Some(&path), 120);
        note_last_day(Some(&path), 110);
        assert_eq!(store_day_at_launch(Some(&path), 105), 120);
        assert_eq!(store_day_at_launch(None, 7), 7);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn today_is_near_the_utc_day() {
        let utc = unix_now().div_euclid(86_400);
        assert!((today() - utc).abs() <= 1);
    }
}
