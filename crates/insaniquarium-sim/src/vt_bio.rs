//! Virtual Tank fish bios and colour palettes: the bio tables' sizes (their
//! strings are the exe's, read by the app) and the colour palettes taken
//! from the remaster's `data/fish_palettes.json`
//! (`docs/remaster-port/virtual-tank.md` §2.2, §5.3). The palettes are
//! generated; don't edit them by hand.

/// The fish bios' tables are game text: the app reads them from the
/// player's exe (`vt_text.rs`): the hometowns at `0x5e0430` (count at
/// `0x59bdc8`), the named specials' hometowns at `0x5e0414`, the interests
/// at `0x5dfee8` and the notes format `0x59d664`. The sim keeps only their
/// sizes (the rolls draw over them).
/// Hometowns; index 0 ("Virtual Tank") is never rolled.
pub const HOMETOWN_COUNT: usize = 375;
/// Interests ("Likes A, B, and C.").
pub const INTEREST_COUNT: usize = 331;
/// Hometowns of the named special fish (unused for now).
pub const SPECIAL_HOMETOWN_COUNT: usize = 6;

/// guppy colour layer A.
pub const GUPPY_A: &[[u8; 3]] = &[
    [130, 215, 255],
    [255, 245, 65],
    [140, 255, 250],
    [180, 240, 140],
    [200, 145, 95],
    [255, 255, 90],
    [255, 255, 255],
    [65, 65, 65],
    [255, 70, 70],
    [195, 65, 255],
    [195, 195, 195],
    [150, 150, 180],
    [245, 150, 240],
    [255, 255, 45],
    [215, 220, 180],
    [180, 245, 180],
    [255, 185, 115],
    [70, 75, 165],
    [245, 245, 245],
    [245, 230, 130],
    [255, 235, 5],
    [255, 45, 5],
    [180, 220, 115],
    [230, 180, 100],
    [135, 170, 150],
    [165, 235, 55],
    [210, 55, 185],
    [195, 145, 255],
    [245, 255, 245],
    [215, 255, 55],
];

/// guppy colour layer B.
pub const GUPPY_B: &[[u8; 3]] = &[
    [55, 115, 215],
    [50, 100, 200],
    [255, 5, 130],
    [55, 120, 215],
    [70, 125, 70],
    [255, 160, 5],
    [235, 135, 255],
    [5, 5, 5],
    [80, 80, 80],
    [255, 5, 130],
    [255, 255, 255],
    [35, 30, 230],
    [115, 15, 230],
    [215, 15, 5],
    [115, 100, 215],
    [35, 85, 130],
    [215, 15, 5],
    [245, 245, 245],
    [5, 10, 135],
    [245, 10, 245],
    [5, 130, 5],
    [255, 230, 5],
    [20, 35, 20],
    [70, 60, 195],
    [130, 20, 20],
    [150, 5, 215],
    [255, 150, 225],
    [255, 250, 180],
    [85, 255, 150],
    [115, 215, 5],
];

/// oscar colour layer A.
pub const CARNIVORE_A: &[[u8; 3]] = &[
    [170, 215, 220],
    [45, 45, 45],
    [35, 35, 35],
    [255, 160, 5],
    [150, 215, 150],
    [45, 45, 45],
    [155, 130, 90],
    [205, 130, 220],
    [135, 195, 90],
    [225, 195, 145],
    [190, 105, 245],
    [45, 45, 45],
];

/// oscar colour layer B.
pub const CARNIVORE_B: &[[u8; 3]] = &[
    [80, 80, 80],
    [25, 75, 115],
    [45, 45, 45],
    [255, 70, 5],
    [25, 80, 125],
    [80, 75, 75],
    [165, 70, 30],
    [155, 85, 180],
    [250, 175, 5],
    [185, 175, 160],
    [110, 20, 250],
    [80, 80, 80],
];

/// oscar colour layer C.
pub const CARNIVORE_C: &[[u8; 3]] = &[
    [45, 130, 135],
    [55, 155, 230],
    [80, 80, 80],
    [255, 255, 5],
    [40, 155, 35],
    [255, 255, 255],
    [95, 75, 45],
    [175, 255, 255],
    [250, 250, 145],
    [145, 125, 85],
    [45, 45, 45],
    [255, 115, 5],
];
