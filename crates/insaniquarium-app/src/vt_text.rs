//! Virtual Tank texts read from the player's own install
//! (`docs/re/screens/virtual-tank-screens.md`): the dialogs' bodies, Tank
//! Setup's help lines, Fish Setup's card and the other game strings the
//! screens show. They are the original's strings, which this repository
//! doesn't carry: each is read from `Insaniquarium.exe` at the address the
//! spec cites (the game image is the exe itself or, in the DRM-wrapped
//! build, the PE stored in its overlay, `framework/drm-wrapper.md`). Only
//! the addresses are committed, plus a hash of one string that tells the
//! 1.1 build apart. A missing exe (or another build) leaves the long texts
//! empty; short labels fall back to the captions the app already uses.
//! The Fish Emporium's lines (`docs/re/screens/virtual-tank-store.md`) are
//! read the same way, at the addresses in [`insaniquarium_sim::vt_store::text`].
//!
//! `std` + `insaniquarium_sim` only: the remaster functest harness includes
//! this file by path.

use std::collections::HashMap;
use std::path::Path;

use insaniquarium_sim::virtual_screen::{SetupCheck, SetupHelp};
use insaniquarium_sim::virtual_tank::MoodLabel;
use insaniquarium_sim::vt_store::{StoreText, text};

/// A Virtual Tank game string, by the use the spec gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VtStr {
    // The welcome dialog (0x27) and the help arrow.
    WelcomeTitle,
    WelcomeIntro,
    WelcomeStore,
    WelcomeShells,
    WelcomeTank,
    CaptionStore,
    CaptionShells,
    CaptionTank,
    Ok,
    HelpArrow1,
    HelpArrow2,
    // The top bar: labels and tooltips.
    LabelFish,
    LabelPets,
    LabelFeed,
    LabelBack,
    TipStore,
    TipFish,
    TipPets,
    TipFeed,
    TipTank,
    TipBack,
    // The food strip.
    FoodLine1,
    FoodLine2,
    FoodClose,
    // Fish Setup.
    FishTitle,
    Hidden,
    HideAll,
    ShowAll,
    Show,
    Hide,
    Rename,
    Sell,
    ReturnToTank,
    PurchaseDate,
    BirthDate,
    DateFormat,
    Unknown,
    Hometown,
    MentalState,
    Notes,
    PurchasePrice,
    NotApplicable,
    ResaleValue,
    FullRefund,
    ShellsFormat,
    SelectFish,
    Junior,
    RenamePrompt,
    SellFishText,
    SellBreederNote,
    SureTitle,
    // Add/Remove Pets.
    PetsLine2,
    // Tank Setup.
    SetupTitle,
    CurrentBackdrop,
    HungryLine1,
    HungryLine2,
    Prev,
    Next,
    Screensaver,
    ScreensaverIs,
    SellBackdropText,
    NotAllowedTitle,
    OnlyBackdrop,
    UnavailableTitle,
    NeedBubbulator,
    NeedAttractor,
    HelpWelcome,
    HelpNames,
    HelpBubbulator,
    HelpAttractor,
    HelpDrops,
    HelpHungry,
    HelpScreensaver,
    HelpSell,
    HelpBackdrop,
    // Fish Setup's mental state (`0x004d65f0`): moods 0..5, the five
    // mood-6 labels; the breeder baby's name suffix (`virtual-tank-sim.md`).
    Mood0,
    Mood1,
    Mood2,
    Mood3,
    Mood4,
    Mood5,
    Top0,
    Top1,
    Top2,
    Top3,
    Top4,
    BabySuffix,
    NotesFormat,
}

impl VtStr {
    pub const ALL: [VtStr; 88] = {
        use VtStr::*;
        [
            WelcomeTitle,
            WelcomeIntro,
            WelcomeStore,
            WelcomeShells,
            WelcomeTank,
            CaptionStore,
            CaptionShells,
            CaptionTank,
            Ok,
            HelpArrow1,
            HelpArrow2,
            LabelFish,
            LabelPets,
            LabelFeed,
            LabelBack,
            TipStore,
            TipFish,
            TipPets,
            TipFeed,
            TipTank,
            TipBack,
            FoodLine1,
            FoodLine2,
            FoodClose,
            FishTitle,
            Hidden,
            HideAll,
            ShowAll,
            Show,
            Hide,
            Rename,
            Sell,
            ReturnToTank,
            PurchaseDate,
            BirthDate,
            DateFormat,
            Unknown,
            Hometown,
            MentalState,
            Notes,
            PurchasePrice,
            NotApplicable,
            ResaleValue,
            FullRefund,
            ShellsFormat,
            SelectFish,
            Junior,
            RenamePrompt,
            SellFishText,
            SellBreederNote,
            SureTitle,
            PetsLine2,
            SetupTitle,
            CurrentBackdrop,
            HungryLine1,
            HungryLine2,
            Prev,
            Next,
            Screensaver,
            ScreensaverIs,
            SellBackdropText,
            NotAllowedTitle,
            OnlyBackdrop,
            UnavailableTitle,
            NeedBubbulator,
            NeedAttractor,
            HelpWelcome,
            HelpNames,
            HelpBubbulator,
            HelpAttractor,
            HelpDrops,
            HelpHungry,
            HelpScreensaver,
            HelpSell,
            HelpBackdrop,
            Mood0,
            Mood1,
            Mood2,
            Mood3,
            Mood4,
            Mood5,
            Top0,
            Top1,
            Top2,
            Top3,
            Top4,
            BabySuffix,
            NotesFormat,
        ]
    };

    /// The string's VA in the 1.1 game image (the spec's citations).
    pub fn addr(self) -> u32 {
        use VtStr::*;
        match self {
            WelcomeTitle => 0x5a7b4c,
            WelcomeIntro => 0x5a7c78,
            WelcomeStore => 0x5a7c18,
            WelcomeShells => 0x5a7bd0,
            WelcomeTank => 0x5a7b80,
            CaptionStore => 0x5a7b78,
            CaptionShells => 0x5a7b70,
            CaptionTank => 0x5a7b68,
            Ok => 0x5b161c,
            HelpArrow1 => 0x5a80f8,
            HelpArrow2 => 0x5a80ec,
            LabelFish => 0x5a8014,
            LabelPets => 0x5a4788,
            LabelFeed => 0x5a7fec,
            LabelBack => 0x5a7fe4,
            TipStore => 0x5a802c,
            TipFish => 0x5a801c,
            TipPets => 0x5a4f88,
            TipFeed => 0x5a7ff4,
            TipTank => 0x5a8004,
            TipBack => 0x5a74a8,
            FoodLine1 => 0x5a7464,
            FoodLine2 => 0x5a745c,
            FoodClose => 0x5a7454,
            FishTitle => 0x5a510c,
            Hidden => 0x5a5104,
            HideAll => 0x5a5128,
            ShowAll => 0x5a5134,
            Show => 0x5a5118,
            Hide => 0x5a5120,
            Rename => 0x5a5c1c,
            Sell => 0x5a51d0,
            ReturnToTank => 0x5a4ea4,
            PurchaseDate => 0x5a50d4,
            BirthDate => 0x5a50e4,
            DateFormat => 0x5a50c8,
            Unknown => 0x5965e8,
            Hometown => 0x5a50bc,
            MentalState => 0x5a50ac,
            Notes => 0x5a5098,
            PurchasePrice => 0x5a5088,
            NotApplicable => 0x5a5084,
            ResaleValue => 0x5a5068,
            FullRefund => 0x5a5078,
            ShellsFormat => 0x5a2a0c,
            SelectFish => 0x5a5058,
            Junior => 0x5a5100,
            RenamePrompt => 0x5a5140,
            SellFishText => 0x5a51a4,
            SellBreederNote => 0x5a5164,
            SureTitle => 0x5a92e0,
            PetsLine2 => 0x5a4f5c,
            SetupTitle => 0x5a562c,
            CurrentBackdrop => 0x5a5618,
            HungryLine1 => 0x5a55b0,
            HungryLine2 => 0x5a55a0,
            Prev => 0x5a51d8,
            Next => 0x5a3440,
            Screensaver => 0x5a51e0,
            ScreensaverIs => 0x5a51fc,
            SellBackdropText => 0x5a5638,
            NotAllowedTitle => 0x5a5684,
            OnlyBackdrop => 0x5a5690,
            UnavailableTitle => 0x5a56fc,
            NeedBubbulator => 0x5a56c0,
            NeedAttractor => 0x5a5708,
            HelpWelcome => 0x5a5388,
            HelpNames => 0x5a5540,
            HelpBubbulator => 0x5a54e8,
            HelpAttractor => 0x5a5488,
            HelpDrops => 0x5a5438,
            HelpHungry => 0x5a53b8,
            HelpScreensaver => 0x5a5228,
            HelpSell => 0x5a52c0,
            HelpBackdrop => 0x5a5308,
            Mood0 => 0x59667c,
            Mood1 => 0x596668,
            Mood2 => 0x596658,
            Mood3 => 0x59664c,
            Mood4 => 0x596644,
            Mood5 => 0x59663c,
            Top0 => 0x59662c,
            Top1 => 0x596620,
            Top2 => 0x596610,
            Top3 => 0x596600,
            Top4 => 0x5965f0,
            BabySuffix => 0x59910c,
            NotesFormat => 0x59d664,
        }
    }

    /// The caption used without the exe: the short labels only (the
    /// app's own button captions); every longer text is left empty.
    fn fallback(self) -> &'static str {
        use VtStr::*;
        match self {
            CaptionStore => "STORE",
            CaptionShells => "SHELLS",
            CaptionTank => "TANK",
            Ok => "OK",
            LabelFish => "FISH",
            LabelPets => "PETS",
            LabelFeed => "FEED",
            LabelBack => "BACK",
            FoodClose => "CLOSE",
            HideAll => "Hide All",
            ShowAll => "Show All",
            Show => "Show",
            Hide => "Hide",
            Rename => "Rename",
            Sell => "Sell",
            ReturnToTank => "Return to Tank",
            PurchaseDate => "Purchase Date",
            BirthDate => "Date of Birth",
            DateFormat => "%b %d %Y",
            Unknown => "Unknown",
            Hometown => "Hometown",
            MentalState => "Mental State",
            Notes => "Additional Notes",
            PurchasePrice => "Purchase Price",
            NotApplicable => "N/A",
            ResaleValue => "Resale Value",
            FullRefund => "Full Refund",
            ShellsFormat => "%d Shells",
            Prev => "Prev",
            Next => "Next",
            Screensaver => "Screensaver...",
            _ => "",
        }
    }
}

/// The 1.1 image's `.rdata` VA, and the FNV-1a hash of the welcome title
/// (the build check).
const RDATA_VA: u32 = 0x596000;
const CHECK_HASH: u64 = 0x3a74_b8e8_1208_1794;

/// The DRM wrapper's overlay marker; the game PE follows it.
const DRM_MARKER: &[u8] = b"!popcapdrmprotect!";

/// Executable names tried in the data dir (byte-identical builds).
const EXES: [&str; 2] = ["Insaniquarium.exe", "InsaniquariumDeluxe.exe"];

#[derive(Debug, Clone, Default)]
pub struct VtTexts {
    strs: HashMap<VtStr, String>,
    /// The fish bios' tables (`vt_bio`'s sizes): hometowns, the named
    /// specials' hometowns, interests.
    hometowns: Vec<String>,
    special_hometowns: Vec<String>,
    interests: Vec<String>,
    /// The store's strings by address (`vt_store::text::ALL`).
    store: HashMap<u32, String>,
}

/// The bio tables: (pointer table VA, entry count).
const HOMETOWN_TABLE: (u32, usize) = (0x5e0430, insaniquarium_sim::vt_bio::HOMETOWN_COUNT);
const SPECIAL_HOMETOWN_TABLE: (u32, usize) =
    (0x5e0414, insaniquarium_sim::vt_bio::SPECIAL_HOMETOWN_COUNT);
const INTEREST_TABLE: (u32, usize) = (0x5dfee8, insaniquarium_sim::vt_bio::INTEREST_COUNT);

pub fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// A PE32 image's sections: (VA, size, file offset, raw size), and its
/// image base.
struct Pe<'a> {
    bin: &'a [u8],
    sections: Vec<(u32, u32, u32, u32)>,
}

impl<'a> Pe<'a> {
    fn parse(bin: &'a [u8]) -> Option<Self> {
        let u16_at = |o: usize| Some(u16::from_le_bytes(bin.get(o..o + 2)?.try_into().ok()?));
        let u32_at = |o: usize| Some(u32::from_le_bytes(bin.get(o..o + 4)?.try_into().ok()?));
        if bin.get(..2)? != b"MZ" {
            return None;
        }
        let pe = u32_at(0x3c)? as usize;
        if bin.get(pe..pe + 4)? != b"PE\0\0" {
            return None;
        }
        let n = u16_at(pe + 6)? as usize;
        let opt = u16_at(pe + 20)? as usize;
        let base = u32_at(pe + 24 + 28)?;
        let mut sections = Vec::new();
        for i in 0..n {
            let o = pe + 24 + opt + 40 * i;
            let (vs, va, rs, ro) = (u32_at(o + 8)?, u32_at(o + 12)?, u32_at(o + 16)?, u32_at(o + 20)?);
            sections.push((base.wrapping_add(va), vs.max(rs), ro, rs));
        }
        Some(Pe { bin, sections })
    }

    /// The NUL-terminated string at `va`.
    fn cstr(&self, va: u32) -> Option<&'a [u8]> {
        let &(sva, _, ro, rs) = self
            .sections
            .iter()
            .find(|&&(sva, size, ..)| (sva..sva.wrapping_add(size)).contains(&va))?;
        let off = va - sva;
        if off >= rs {
            return None;
        }
        let start = (ro + off) as usize;
        let rest = self.bin.get(start..)?;
        Some(&rest[..rest.iter().position(|&b| b == 0)?])
    }

    /// The little-endian u32 at `va`.
    fn u32_at(&self, va: u32) -> Option<u32> {
        let &(sva, _, ro, rs) = self
            .sections
            .iter()
            .find(|&&(sva, size, ..)| (sva..sva.wrapping_add(size)).contains(&va))?;
        let off = va - sva;
        if off + 4 > rs {
            return None;
        }
        let o = (ro + off) as usize;
        Some(u32::from_le_bytes(self.bin.get(o..o + 4)?.try_into().ok()?))
    }

    /// The `n` strings a pointer table at `va` points to (empty if any is
    /// missing).
    fn table(&self, (va, n): (u32, usize)) -> Vec<String> {
        (0..n)
            .map(|i| {
                let p = self.u32_at(va + 4 * i as u32)?;
                Some(String::from_utf8_lossy(self.cstr(p)?).into_owned())
            })
            .collect::<Option<Vec<_>>>()
            .unwrap_or_default()
    }

    fn is_game_11(&self) -> bool {
        self.sections.iter().any(|s| s.0 == RDATA_VA)
            && self
                .cstr(VtStr::WelcomeTitle.addr())
                .is_some_and(|s| fnv1a(s) == CHECK_HASH)
    }
}

/// The 1.1 game image in `bin`: the file itself, or the PE in the DRM
/// wrapper's overlay.
fn game_image(bin: &[u8]) -> Option<Pe<'_>> {
    if let Some(pe) = Pe::parse(bin).filter(Pe::is_game_11) {
        return Some(pe);
    }
    let m = bin.windows(DRM_MARKER.len()).position(|w| w == DRM_MARKER)?;
    let rest = &bin[m..];
    let mz = rest.windows(2).position(|w| w == b"MZ")?;
    Pe::parse(&rest[mz..]).filter(Pe::is_game_11)
}

impl VtTexts {
    /// Read the texts from an executable's bytes (nothing if it isn't the
    /// 1.1 game).
    pub fn from_exe(bin: &[u8]) -> Self {
        let mut t = VtTexts::default();
        if let Some(pe) = game_image(bin) {
            for s in VtStr::ALL {
                if let Some(b) = pe.cstr(s.addr()) {
                    t.strs.insert(s, String::from_utf8_lossy(b).into_owned());
                }
            }
            t.hometowns = pe.table(HOMETOWN_TABLE);
            t.special_hometowns = pe.table(SPECIAL_HOMETOWN_TABLE);
            t.interests = pe.table(INTEREST_TABLE);
            for &a in text::ALL {
                if let Some(b) = pe.cstr(a) {
                    t.store.insert(a, String::from_utf8_lossy(b).into_owned());
                }
            }
        }
        t
    }

    /// The store string at `addr` ("" when not found).
    pub fn at(&self, addr: u32) -> &str {
        self.store.get(&addr).map_or("", String::as_str)
    }

    /// A store line, formatted (`%s` → the fish's name).
    pub fn store_text(&self, t: &StoreText) -> String {
        match t {
            StoreText::At(a) => self.at(*a).to_string(),
            StoreText::Format(a, name) => self.at(*a).replacen("%s", name, 1),
        }
    }

    /// The specials' preset names (ids 0..=4).
    pub fn special_names(&self) -> [String; 5] {
        text::SPECIAL_NAMES.map(|a| self.at(a).to_string())
    }

    /// From the install at `root`; empty when there's no exe.
    pub fn load(root: &Path) -> Self {
        EXES.iter()
            .find_map(|e| std::fs::read(root.join(e)).ok())
            .map(|b| Self::from_exe(&b))
            .unwrap_or_default()
    }

    /// Whether the texts were found.
    pub fn found(&self) -> bool {
        !self.strs.is_empty()
    }

    /// A string, or its short-label fallback (else "").
    pub fn get(&self, s: VtStr) -> &str {
        self.strs.get(&s).map_or(s.fallback(), String::as_str)
    }

    /// `fmt` (a `%d` / `%s` format string) with its first conversion
    /// replaced by `v`.
    pub fn format(&self, s: VtStr, v: impl std::fmt::Display) -> String {
        let f = self.get(s);
        match f.find("%d").or_else(|| f.find("%s")) {
            Some(i) => format!("{}{v}{}", &f[..i], &f[i + 2..]),
            None => f.to_string(),
        }
    }

    /// A fish's mood label (Fish Setup's mental state), or "".
    pub fn mood(&self, m: MoodLabel) -> &str {
        use VtStr::*;
        let s = match m {
            MoodLabel::State(k) => [Mood0, Mood1, Mood2, Mood3, Mood4, Mood5].get(k as usize),
            MoodLabel::Top(k) => [Top0, Top1, Top2, Top3, Top4].get(k as usize),
            MoodLabel::Other => Some(&Unknown),
        };
        s.map_or("", |&s| self.get(s))
    }

    /// Hometown `i` (table `0x5e0430`), or "".
    pub fn hometown(&self, i: i32) -> &str {
        usize::try_from(i)
            .ok()
            .and_then(|i| self.hometowns.get(i))
            .map_or("", String::as_str)
    }

    /// A named special's hometown `i` (table `0x5e0414`), or "".
    pub fn special_hometown(&self, i: i32) -> &str {
        usize::try_from(i)
            .ok()
            .and_then(|i| self.special_hometowns.get(i))
            .map_or("", String::as_str)
    }

    /// Interest `i` (table `0x5dfee8`), or "".
    pub fn interest(&self, i: i32) -> &str {
        usize::try_from(i)
            .ok()
            .and_then(|i| self.interests.get(i))
            .map_or("", String::as_str)
    }

    /// Fish Setup's notes (`0x506b40`): the format `0x59d664` with the
    /// three interests; "" without the exe.
    pub fn likes(&self, interests: [i32; 3]) -> String {
        let mut out = self.get(VtStr::NotesFormat).to_string();
        for i in interests {
            if let Some(k) = out.find("%s") {
                out.replace_range(k..k + 2, self.interest(i));
            }
        }
        out
    }

    /// The breeder baby's 4-character name suffix (`0x59910c`), or "".
    pub fn baby_suffix(&self) -> &str {
        self.get(VtStr::BabySuffix)
    }

    /// Tank Setup's help line (may hold a newline), or "" if not found.
    pub fn help(&self, h: SetupHelp) -> &str {
        self.get(match h {
            SetupHelp::Welcome => VtStr::HelpWelcome,
            SetupHelp::Check(SetupCheck::ShowNames) => VtStr::HelpNames,
            SetupHelp::Check(SetupCheck::ShowBubbulator) => VtStr::HelpBubbulator,
            SetupHelp::Check(SetupCheck::AlienAttractor) => VtStr::HelpAttractor,
            SetupHelp::Check(SetupCheck::AllowShellDrops) => VtStr::HelpDrops,
            SetupHelp::Check(SetupCheck::AlwaysShowHungry) => VtStr::HelpHungry,
            SetupHelp::Screensaver => VtStr::HelpScreensaver,
            SetupHelp::Sell => VtStr::HelpSell,
            SetupHelp::Backdrop => VtStr::HelpBackdrop,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tiny synthetic PE32: one `.rdata` section at the 1.1 VA holding
    /// a string at the welcome title's address.
    fn fake_pe(title: &[u8]) -> Vec<u8> {
        let mut b = vec![0u8; 0x400];
        b[..2].copy_from_slice(b"MZ");
        b[0x3c..0x40].copy_from_slice(&0x40u32.to_le_bytes());
        b[0x40..0x44].copy_from_slice(b"PE\0\0");
        b[0x46..0x48].copy_from_slice(&1u16.to_le_bytes());
        b[0x54..0x56].copy_from_slice(&0xe0u16.to_le_bytes());
        b[0x58 + 28..0x58 + 32].copy_from_slice(&0x400000u32.to_le_bytes());
        let sec = 0x58 + 0xe0;
        let va = RDATA_VA - 0x400000;
        let rva = VtStr::WelcomeTitle.addr() - RDATA_VA;
        b[sec + 8..sec + 12].copy_from_slice(&0x20000u32.to_le_bytes());
        b[sec + 12..sec + 16].copy_from_slice(&va.to_le_bytes());
        b[sec + 16..sec + 20].copy_from_slice(&0x20000u32.to_le_bytes());
        b[sec + 20..sec + 24].copy_from_slice(&0x400u32.to_le_bytes());
        b.resize(0x400 + 0x20000, 0);
        let at = 0x400 + rva as usize;
        b[at..at + title.len()].copy_from_slice(title);
        b
    }

    #[test]
    fn reads_strings_by_address_and_checks_the_build() {
        assert_eq!(fnv1a(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a(b"a"), 0xaf63_dc4c_8601_ec8c);
        // Another build's string at that address: nothing is read.
        let other = VtTexts::from_exe(&fake_pe(b"Something else"));
        assert!(!other.found());
        assert_eq!(other.get(VtStr::WelcomeIntro), "");
        assert_eq!(other.get(VtStr::HideAll), "Hide All", "short fallback");
        assert_eq!(other.format(VtStr::ShellsFormat, 25), "25 Shells");
        // The DRM wrapper: the game PE after the marker in the overlay.
        let mut wrapped = vec![0u8; 64];
        wrapped.extend_from_slice(DRM_MARKER);
        wrapped.extend_from_slice(&[0; 7]);
        wrapped.extend_from_slice(&fake_pe(b"x"));
        assert!(game_image(&wrapped).is_none(), "wrong build");
    }

    /// With the install present every text is found.
    #[test]
    fn install_has_every_text() {
        let Some(data) = sexy_core::data_dir::test_data_dir() else {
            return;
        };
        let t = VtTexts::load(data.root());
        if !t.found() {
            return; // another build of the game
        }
        for s in VtStr::ALL {
            assert!(!t.get(s).is_empty(), "{s:?}");
        }
        assert!(t.help(SetupHelp::Screensaver).contains('\n'));
        assert!(t.get(VtStr::SellBackdropText).contains("%d"));
        assert_eq!(fnv1a(t.get(VtStr::WelcomeTitle).as_bytes()), CHECK_HASH);
        // The mood labels and the baby suffix are the strings vti-sim
        // identified by hash.
        assert_eq!(fnv1a(t.mood(MoodLabel::State(0)).as_bytes()), 0x7ad0_bc60_e455_f313);
        assert_eq!(fnv1a(t.mood(MoodLabel::Top(4)).as_bytes()), 0x28d6_5d45_6b6e_c581);
        assert_eq!(fnv1a(t.baby_suffix().as_bytes()), 0xcddb_9d73_6ce8_54ab);
        // The bio tables, full.
        assert!(!t.hometown(0).is_empty() && !t.hometown(374).is_empty());
        assert!(t.hometown(375).is_empty());
        assert!(!t.special_hometown(5).is_empty() && !t.interest(330).is_empty());
        let notes = t.likes([0, 1, 2]);
        assert!(!notes.contains('%') && notes.contains(t.interest(1)), "{notes}");
    }

    /// With the reference install every store string is found, the
    /// naming eggs match their names case-insensitively, and the formats
    /// take a name.
    #[test]
    fn install_has_every_store_line() {
        use insaniquarium_sim::vt_store::{NameEgg, name_egg};
        let Some(data) = sexy_core::data_dir::test_data_dir() else {
            return;
        };
        let t = VtTexts::load(data.root());
        if t.store.is_empty() {
            return; // another build of the game
        }
        for &a in text::ALL {
            assert!(!t.at(a).is_empty(), "{a:#x}");
        }
        let musical = t.at(text::EGG_MUSICAL_NAME).to_string();
        let five = t.at(text::EGG_SPECIAL5_NAME).to_string();
        assert_eq!(musical.len(), 12);
        assert_eq!(five.len(), 5);
        assert_eq!(name_egg(&musical), NameEgg::Musical);
        assert_eq!(name_egg(&musical.to_ascii_uppercase()), NameEgg::Musical);
        assert_eq!(name_egg(&five), NameEgg::Special5);
        assert_eq!(name_egg(&five.to_ascii_uppercase()), NameEgg::Special5);
        let named = t.store_text(&StoreText::Format(text::NAMED, "Zed".into()));
        assert!(named.contains("Zed") && !named.contains("%s"));
        assert!(t.special_names().iter().all(|n| !n.is_empty()));
        assert!(t.at(text::NOT_ENOUGH).contains("%s"));
    }
}
