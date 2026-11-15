//! The Options dialog's settings (`docs/re/screens/options-dialog.md`),
//! kept in `<config dir>/openinsaniquarium/settings.txt` as `key=value`
//! lines. Bevy-free so it can be tested on its own.

use std::path::{Path, PathBuf};

use crate::menus::{self, OptionsView};

pub const SETTINGS_FILE: &str = "settings.txt";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    /// Music and sound-effect volume, 0..=100.
    pub music: u8,
    pub sound: u8,
    pub fullscreen: bool,
    /// Draw the game's own cursor art instead of the system cursor.
    pub custom_cursors: bool,
    /// Stored and shown only: this engine always draws through the GPU.
    pub hardware_acceleration: bool,
    /// Play by the Insaniquarium Remaster's rules (`Rules::REMASTER` and
    /// its Normal difficulty) instead of Deluxe's. New levels and screens
    /// pick it up; a level already running keeps its rules.
    pub remastered: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            music: 100,
            sound: 100,
            fullscreen: false,
            custom_cursors: false,
            hardware_acceleration: true,
            remastered: true,
        }
    }
}

impl Settings {
    pub fn music_volume(&self) -> f32 {
        self.music as f32 / 100.0
    }

    pub fn sound_volume(&self) -> f32 {
        self.sound as f32 / 100.0
    }

    pub fn view(&self, from_menu: bool) -> OptionsView {
        OptionsView {
            music: self.music,
            sound: self.sound,
            checks: [
                self.fullscreen,
                self.custom_cursors,
                self.hardware_acceleration,
                self.remastered,
            ],
            from_menu,
        }
    }

    /// Flip checkbox `k` (Fullscreen, Custom Cursors, Hardware
    /// Acceleration, Remastered).
    pub fn toggle(&mut self, k: usize) {
        match k {
            0 => self.fullscreen ^= true,
            1 => self.custom_cursors ^= true,
            2 => self.hardware_acceleration ^= true,
            3 => self.remastered ^= true,
            _ => {}
        }
    }

    /// The Options dialog's sliders and checkboxes under the mouse at
    /// `(x, y)` (screen pixels): a press on a slider's track grabs it
    /// (`dragging`: 0 music, 1 sound) and a held grab follows the mouse; a
    /// press on a checkbox flips it. The caller clears `dragging` when the
    /// button is up. `thumb_w` is `IMAGE_SLIDERTHUMB`'s width.
    pub fn pointer(
        &mut self,
        dragging: &mut Option<usize>,
        (x, y): (i32, i32),
        pressed: bool,
        thumb_w: i32,
    ) {
        let on = |(rx, ry, rw, rh): menus::Rect| {
            (rx..rx + rw).contains(&x) && (ry..ry + rh).contains(&y)
        };
        if pressed {
            *dragging = menus::options_slider_rects().iter().position(|&r| on(r));
            if let Some(k) = menus::options_checkbox_rects().iter().position(|&r| on(r)) {
                self.toggle(k);
            }
        }
        if let Some(k) = *dragging {
            let v = menus::options_slider_value(x, thumb_w);
            *if k == 0 { &mut self.music } else { &mut self.sound } = v;
        }
    }

    /// Unknown keys and bad values are ignored (defaults kept).
    pub fn parse(text: &str) -> Self {
        let mut s = Settings::default();
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with('#') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let (k, v) = (k.trim(), v.trim());
            let vol = || v.parse::<u8>().ok().map(|n| n.min(100));
            let flag = || match v {
                "1" | "true" | "on" => Some(true),
                "0" | "false" | "off" => Some(false),
                _ => None,
            };
            match k {
                "music_volume" => s.music = vol().unwrap_or(s.music),
                "sound_volume" => s.sound = vol().unwrap_or(s.sound),
                "fullscreen" => s.fullscreen = flag().unwrap_or(s.fullscreen),
                "custom_cursors" => s.custom_cursors = flag().unwrap_or(s.custom_cursors),
                "hardware_acceleration" => {
                    s.hardware_acceleration = flag().unwrap_or(s.hardware_acceleration);
                }
                "remastered" => s.remastered = flag().unwrap_or(s.remastered),
                _ => {}
            }
        }
        s
    }

    pub fn to_text(&self) -> String {
        format!(
            "# OpenInsaniquarium settings (the Options dialog writes this file).\n\
             music_volume={}\nsound_volume={}\nfullscreen={}\ncustom_cursors={}\n\
             hardware_acceleration={}\nremastered={}\n",
            self.music,
            self.sound,
            self.fullscreen as u8,
            self.custom_cursors as u8,
            self.hardware_acceleration as u8,
            self.remastered as u8,
        )
    }

    /// `<config dir>/openinsaniquarium/settings.txt`.
    pub fn file() -> Option<PathBuf> {
        crate::setup::config_file().map(|f| f.with_file_name(SETTINGS_FILE))
    }

    pub fn load_from(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .map(|t| Settings::parse(&t))
            .unwrap_or_default()
    }

    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, self.to_text())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        let s = Settings {
            music: 35,
            sound: 0,
            fullscreen: true,
            custom_cursors: true,
            hardware_acceleration: false,
            remastered: false,
        };
        assert_eq!(Settings::parse(&s.to_text()), s);
    }

    #[test]
    fn bad_lines_keep_defaults() {
        let s = Settings::parse("music_volume=250\nsound_volume=abc\nfullscreen=maybe\njunk\n");
        assert_eq!(s.music, 100, "clamped");
        assert_eq!(s.sound, 100);
        assert!(!s.fullscreen);
    }

    #[test]
    fn sliders_grab_and_follow_checkboxes_flip() {
        let mut s = Settings::default();
        let mut drag = None;
        let [music, sound] = menus::options_slider_rects();
        let [full, cursors, _, remastered] = menus::options_checkbox_rects();
        let mid = |r: menus::Rect| (r.0 + r.2 / 2, r.1 + r.3 / 2);
        // Press near the music track's left end, then drag to its right end.
        s.pointer(&mut drag, (music.0, mid(music).1), true, 30);
        assert_eq!((drag, s.music), (Some(0), 0));
        s.pointer(&mut drag, (music.0 + music.2, 0), false, 30);
        assert_eq!(s.music, 100, "a held grab follows the mouse anywhere");
        drag = None;
        s.pointer(&mut drag, mid(sound), true, 30);
        assert!((45..=55).contains(&s.sound));
        assert_eq!(s.music, 100);
        drag = None;
        s.pointer(&mut drag, mid(full), true, 30);
        s.pointer(&mut drag, mid(cursors), true, 30);
        assert!(s.fullscreen && s.custom_cursors && drag.is_none());
        // Moving without a press changes nothing.
        s.pointer(&mut drag, mid(full), false, 30);
        assert!(s.fullscreen);
        assert!(s.remastered, "on by default");
        s.pointer(&mut drag, mid(remastered), true, 30);
        assert!(!s.remastered);
    }

    #[test]
    fn saves_and_loads() {
        let dir = std::env::temp_dir().join(format!("oi-settings-{}", std::process::id()));
        let f = dir.join("sub").join(SETTINGS_FILE);
        let mut s = Settings::default();
        s.toggle(1);
        s.music = 12;
        s.save_to(&f).unwrap();
        assert_eq!(Settings::load_from(&f), s);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
