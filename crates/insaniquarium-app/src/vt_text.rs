//! Virtual Tank texts read from the player's own install (remaster port,
//! `docs/remaster-port/virtual-tank.md` §5.6): Tank Setup's help lines are
//! the original's strings, which this repository doesn't carry. They are
//! found in `Insaniquarium.exe` by a 64-bit FNV-1a hash of each whole
//! string, so only the hashes are committed. A missing exe (or another
//! build) leaves the help line empty.

use std::collections::HashMap;
use std::path::Path;

use insaniquarium_sim::virtual_screen::{SetupCheck, SetupHelp};

/// The help lines' hashes, in [`HELP_ORDER`] order.
const HELP_HASHES: [u64; 9] = [
    0xfcfa_8ce7_9d90_8126, // welcome
    0x0462_5051_52d8_cfc2, // show names
    0x0033_632e_690a_8c4c, // show bubbulator
    0xfa8e_cecd_8552_a535, // alien attractor
    0x36c1_11c4_cd84_2aa4, // shell drops
    0x9ef9_510c_0ae2_4ba8, // always show hungry
    0xb0f6_a0c9_77b6_d053, // screensaver (two lines)
    0xc148_8847_959c_99b0, // sell backdrop
    0xc232_ad06_96ca_a623, // choose backdrop
];

const HELP_ORDER: [SetupHelp; 9] = [
    SetupHelp::Welcome,
    SetupHelp::Check(SetupCheck::ShowNames),
    SetupHelp::Check(SetupCheck::ShowBubbulator),
    SetupHelp::Check(SetupCheck::AlienAttractor),
    SetupHelp::Check(SetupCheck::AllowShellDrops),
    SetupHelp::Check(SetupCheck::AlwaysShowHungry),
    SetupHelp::Screensaver,
    SetupHelp::Sell,
    SetupHelp::Backdrop,
];

/// Executable names tried in the data dir (byte-identical builds).
const EXES: [&str; 2] = ["Insaniquarium.exe", "InsaniquariumDeluxe.exe"];

#[derive(Debug, Clone, Default)]
pub struct VtTexts {
    help: HashMap<SetupHelp, String>,
}

pub fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// NUL-terminated runs of printable ASCII (and newlines), 8+ bytes long.
fn strings(bin: &[u8]) -> impl Iterator<Item = &[u8]> {
    bin.split(|&b| b == 0).filter_map(|s| {
        let start = s
            .iter()
            .rposition(|&b| !(b == b'\n' || (0x20..0x7f).contains(&b)))
            .map_or(0, |i| i + 1);
        let s = &s[start..];
        (s.len() >= 8).then_some(s)
    })
}

impl VtTexts {
    /// Look the texts up in an executable's bytes.
    pub fn from_exe(bin: &[u8]) -> Self {
        let mut help = HashMap::new();
        for s in strings(bin) {
            let h = fnv1a(s);
            if let Some(k) = HELP_HASHES.iter().position(|&x| x == h) {
                help.insert(HELP_ORDER[k], String::from_utf8_lossy(s).into_owned());
            }
        }
        VtTexts { help }
    }

    /// From the install at `root`; empty when there's no exe.
    pub fn load(root: &Path) -> Self {
        EXES.iter()
            .find_map(|e| std::fs::read(root.join(e)).ok())
            .map(|b| Self::from_exe(&b))
            .unwrap_or_default()
    }

    /// Tank Setup's help line (may hold a newline), or "" if not found.
    pub fn help(&self, h: SetupHelp) -> &str {
        self.help.get(&h).map_or("", String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_strings_by_hash() {
        let bin = b"\x01\x02junk\0Some text here\0\x7fAnother one!\0tiny\0";
        let found: Vec<&[u8]> = strings(bin).collect();
        assert_eq!(found, [&b"Some text here"[..], b"Another one!"]);
        assert_eq!(fnv1a(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(VtTexts::from_exe(bin).help(SetupHelp::Welcome), "");
    }

    /// With the install present every help line is found.
    #[test]
    fn install_has_every_help_line() {
        let Some(data) = sexy_core::data_dir::test_data_dir() else {
            return;
        };
        let t = VtTexts::load(data.root());
        if t.help.is_empty() {
            return; // another build of the game
        }
        for h in HELP_ORDER {
            assert!(!t.help(h).is_empty(), "{h:?}");
        }
        assert!(t.help(SetupHelp::Screensaver).contains('\n'));
    }
}
