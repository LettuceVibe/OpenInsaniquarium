//! Pet texts read from the player's own install: each pet's name and
//! description on the pet screen's info card and the hatch screen, and the
//! bonus pets' "You Have Bought" lines on the bonus results screen. They
//! are the original's strings, which this repository doesn't carry: they
//! are found in `Insaniquarium.exe` by a 64-bit FNV-1a hash of each whole
//! string (as `vt_text.rs` does), so only the hashes are committed. A
//! missing exe (or another build) leaves the texts empty.
//!
//! Bevy-free and `std`-only: the remaster functest harness includes this
//! file by path.

use std::collections::HashMap;
use std::path::Path;

/// Per pet (profile id 0..23): the hashes of its name line(s), then its
/// description lines. Brinkley and Stanley have two name lines.
const PET_HASHES: [&[u64]; 24] = [
    &[
        0x4eb1_aea4_07af_1457,
        0x62f4_dc02_1db3_f34f,
        0xfa71_c4ae_8258_f59b,
        0x7bb0_3da0_8f19_df9c,
    ],
    &[
        0xe22d_31b6_8e3b_fefb,
        0xfe2b_97b5_ebea_f2dd,
        0x29dc_60ea_10bd_1c0b,
        0x6bc7_b016_a6dc_74fd,
    ],
    &[
        0x8218_18aa_b53d_22f2,
        0xaef2_10a5_4fc0_4a5a,
        0x7af6_d193_f638_50d2,
    ],
    &[
        0xe2af_192c_5347_7ee0,
        0x7738_abdd_d6f7_6235,
        0x4d12_b42b_0812_8a7f,
        0x952c_be07_71f7_6355,
    ],
    &[
        0xa2fb_2b9a_b828_cdeb,
        0x8e37_b6a6_e915_b2e0,
        0xbb08_a017_79ce_821a,
    ],
    &[
        0xaf66_f1fe_32be_fbbf,
        0x51ce_4fc0_a96d_27ed,
        0x35e6_71d5_3a18_dcae,
        0x258d_8ff9_125a_271e,
    ],
    &[
        0x94f5_f63e_3bc8_b3f0,
        0x1790_c26e_7152_dde9,
        0xa5c2_fcb1_52d5_5fa7,
        0xa4ef_1aea_c5c6_edc6,
    ],
    &[
        0x758c_b5a1_399e_b8c5,
        0xe6aa_43ea_e899_2372,
        0xd50d_92fb_cf7b_d55c,
        0xa5f1_e9dc_64cf_c6f6,
    ],
    &[
        0x96c0_1812_631d_1212,
        0xd7fb_44ca_4a49_8ff6,
        0xed59_16b8_1eb6_5411,
        0x8415_a604_80b8_1d37,
    ],
    &[
        0x44d7_ac71_2c73_b5da,
        0x230e_2809_361b_3580,
        0xbae1_75c2_98d0_d169,
        0x6672_3030_a0de_6f14,
    ],
    &[
        0xf650_dbaa_f03f_dc12,
        0xa040_5639_0a28_f1ee,
        0x7e64_0757_e4a0_d46a,
        0x2a52_255b_f95b_7f87,
    ],
    &[
        0xc8c1_6b5b_fa29_2e5f,
        0x502a_29c5_89c8_a958,
        0x6134_7815_9d58_7b2a,
        0x1aca_871b_5e22_c415,
    ],
    &[
        0x7fb4_e32c_4ae6_4adf,
        0x9641_789f_5b5e_be60,
        0xebcc_e0cd_d305_2013,
        0xddc5_8c56_7bf4_65b2,
    ],
    &[
        0x549e_8490_848b_2384,
        0x6eb6_8d4c_d3cd_033b,
        0xc1e7_45e5_2e89_ea39,
        0xf775_32d2_42a7_2755,
    ],
    &[
        0xfbe6_226a_157c_f583,
        0xc54f_7426_4d8a_551f,
        0x7b09_d679_ce9f_2de2,
        0xc55e_2ba4_1bf0_16c0,
    ],
    &[
        0x38b8_0fa6_7b66_0377,
        0xf103_d766_665f_0513,
        0xa49c_1614_f74b_48bf,
        0x55dc_d6d8_9fa0_036e,
    ],
    &[
        0xc9b5_4dbf_253e_0417,
        0x0ca3_4e46_1733_1693,
        0x0287_7528_f1e5_efb7,
        0x45c8_f2ad_895b_0eb6,
    ],
    &[
        0x1946_ec91_9b98_3c18,
        0x4008_03f3_d713_92ee,
        0x24fe_56a0_a2bd_b290,
        0x68ff_2dc6_1466_b8b4,
    ],
    &[
        0x00ba_e09c_11ae_25a5,
        0x2bb6_2f4e_9778_40d9,
        0xdd23_0f0a_3e30_af56,
    ],
    &[
        0x45b7_28ff_5925_3fe6,
        0x0717_5d85_f28e_0864,
        0xe202_f943_ee42_7ae3,
        0x170b_2acb_39d4_8f1c,
    ],
    &[
        0x0295_a1ba_6da4_11a7,
        0x09ec_911f_adac_efae,
        0x389c_0e58_034a_e9e7,
        0x305e_344f_fb8a_bccc,
        0x73fe_e6a4_1618_7830,
    ],
    &[
        0xdf85_fe68_fc05_98b0,
        0x86ca_780e_7097_9f7f,
        0x891d_5a1f_447a_7826,
        0xef71_d553_3a0c_cacc,
    ],
    &[
        0x1af9_c666_6787_8515,
        0x830a_6ace_5d97_4378,
        0xdd1e_9449_5336_a107,
        0xfe86_09b2_7a2a_2b98,
        0x2cb7_d675_f7b7_02f6,
    ],
    &[
        0xb167_6c2d_17e8_525d,
        0x4092_6427_d65a_766b,
        0xb467_b9a4_c618_26d5,
        0x8456_99ea_e2e4_844a,
    ],
];

/// Pets whose name takes two lines (Brinkley, Stanley).
const TWO_LINE_NAMES: [i32; 2] = [20, 22];

/// The bonus pets 20..23 on the bonus results screen: the name line and
/// the description (one string, lines split by '\n').
const BOUGHT_HASHES: [(u64, u64); 4] = [
    (0xb733_6089_aaf0_cd3d, 0x43ac_f3e0_0605_4047),
    (0xd647_dd64_3d82_3e63, 0x82f6_4dea_64fc_6a29),
    (0x3d19_f722_9d2b_e8b1, 0x6a74_4847_755b_559d),
    (0x5b0f_4c9f_9fc4_28b4, 0x82c5_a98b_1f53_f564),
];

/// Executable names tried in the data dir (byte-identical builds).
const EXES: [&str; 2] = ["Insaniquarium.exe", "InsaniquariumDeluxe.exe"];

/// A pet's text: one or two name lines and its description lines.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PetText {
    pub name: Vec<String>,
    pub lines: Vec<String>,
}

impl PetText {
    /// The name on one line ("BRINKLEY the Scuba Diving Elephant").
    pub fn full_name(&self) -> String {
        self.name.join(" ")
    }
}

#[derive(Debug, Clone, Default)]
pub struct PetTexts {
    pets: Vec<Option<PetText>>,
    bought: Vec<Option<(String, Vec<String>)>>,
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

impl PetTexts {
    /// Look the texts up in an executable's bytes. A pet is known only
    /// when all its strings are found.
    pub fn from_exe(bin: &[u8]) -> Self {
        let mut found: HashMap<u64, String> = HashMap::new();
        for s in strings(bin) {
            found
                .entry(fnv1a(s))
                .or_insert_with(|| String::from_utf8_lossy(s).into_owned());
        }
        let pets = PET_HASHES
            .iter()
            .enumerate()
            .map(|(id, hs)| {
                let all: Option<Vec<String>> = hs.iter().map(|h| found.get(h).cloned()).collect();
                let mut all = all?;
                let names = if TWO_LINE_NAMES.contains(&(id as i32)) {
                    2
                } else {
                    1
                };
                let lines = all.split_off(names);
                Some(PetText { name: all, lines })
            })
            .collect();
        let bought = BOUGHT_HASHES
            .iter()
            .map(|(n, d)| {
                let name = found.get(n)?.clone();
                let lines = found.get(d)?.split('\n').map(str::to_string).collect();
                Some((name, lines))
            })
            .collect();
        PetTexts { pets, bought }
    }

    /// From the install at `root`; empty when there's no exe.
    pub fn load(root: &Path) -> Self {
        EXES.iter()
            .find_map(|e| std::fs::read(root.join(e)).ok())
            .map(|b| Self::from_exe(&b))
            .unwrap_or_default()
    }

    /// Pet `id`'s text, if found.
    pub fn pet(&self, id: i32) -> Option<&PetText> {
        usize::try_from(id)
            .ok()
            .and_then(|i| self.pets.get(i)?.as_ref())
    }

    /// Bonus pet `id`'s (20..23) bought-screen name line and description.
    pub fn bought(&self, id: i32) -> Option<(&str, &[String])> {
        let i = usize::try_from(id - 20).ok()?;
        self.bought
            .get(i)?
            .as_ref()
            .map(|(n, l)| (n.as_str(), l.as_slice()))
    }
}

/// Word wrap at spaces: a word goes on the next line once the line would
/// be wider than `max_w` (remaster `PetText.wrap`).
pub fn wrap_words(text: &str, max_w: i32, width: impl Fn(&str) -> i32) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for w in text.split(' ') {
        let t = if cur.is_empty() {
            w.to_string()
        } else {
            format!("{cur} {w}")
        };
        if !cur.is_empty() && width(&t) > max_w {
            out.push(std::mem::replace(&mut cur, w.to_string()));
        } else {
            cur = t;
        }
    }
    out.push(cur);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_without_an_exe() {
        let t = PetTexts::from_exe(b"\x01junk\0nothing here at all\0");
        assert!(t.pet(0).is_none() && t.bought(20).is_none());
        assert!(PetTexts::default().pet(3).is_none());
    }

    #[test]
    fn wraps_at_spaces() {
        let w = |s: &str| s.len() as i32;
        assert_eq!(wrap_words("aa bb cc", 5, w), ["aa bb", "cc"]);
        assert_eq!(wrap_words("aaaaaaa b", 3, w), ["aaaaaaa", "b"]);
    }

    /// With the install present every pet's text is found.
    #[test]
    fn install_has_every_pet() {
        let Some(data) = sexy_core::data_dir::test_data_dir() else {
            return;
        };
        let t = PetTexts::load(data.root());
        if t.pet(0).is_none() {
            return; // another build of the game
        }
        for id in 0..24 {
            let p = t.pet(id).expect("pet text");
            assert!(!p.name.is_empty() && !p.lines.is_empty(), "{id}");
        }
        assert_eq!(t.pet(20).unwrap().name.len(), 2);
        for id in 20..24 {
            assert!(t.bought(id).is_some(), "{id}");
        }
    }
}
