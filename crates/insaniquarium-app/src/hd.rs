//! Optional HD art packs (a presentation-only mod layer; nothing here
//! touches the sim).
//!
//! A pack is a folder holding:
//! - `pack.txt` with `scale=N` (N ≥ 1);
//! - `<ID>.png`: a replacement for manifest image `<ID>` (`IMAGE_…`), exactly
//!   N × the original image's size, with its alpha already applied (no mask
//!   files);
//! - `wide/<ID>.png`: a widescreen variant, 1120 × h logical pixels (× N),
//!   drawn centred on the original 640-wide image (240 extra each side) so
//!   it fills the side margins in widescreen.
//!
//! Packs ship no original game content in this repository; users build
//! them from art they own.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use sexy_core::image::{Rgba, decode_file};

/// Logical width of a `wide/` image (the original's 640 + 240 per side).
pub const WIDE_W: u32 = 1120;

#[derive(Default)]
pub struct HdPack {
    pub scale: u32,
    pub images: HashMap<String, Arc<Rgba>>,
    pub wide: HashMap<String, Arc<Rgba>>,
}

impl HdPack {
    /// Load a pack; images whose size isn't a whole multiple of the scale
    /// are skipped with a warning.
    pub fn load(dir: &Path) -> Result<Self, String> {
        let meta = std::fs::read_to_string(dir.join("pack.txt"))
            .map_err(|e| format!("{}: {e}", dir.join("pack.txt").display()))?;
        let scale = meta
            .lines()
            .find_map(|l| l.trim().strip_prefix("scale="))
            .and_then(|s| s.trim().parse::<u32>().ok())
            .filter(|&s| (1..=8).contains(&s))
            .ok_or("pack.txt: missing or bad `scale=N`")?;
        let mut pack = HdPack {
            scale,
            ..Default::default()
        };
        for (sub, map) in [("", &mut pack.images), ("wide", &mut pack.wide)] {
            let Ok(entries) = std::fs::read_dir(dir.join(sub)) else {
                continue;
            };
            for e in entries.flatten() {
                let p = e.path();
                if !p.extension().is_some_and(|x| x.eq_ignore_ascii_case("png")) {
                    continue;
                }
                let Some(id) = p.file_stem().and_then(|s| s.to_str()) else {
                    continue;
                };
                match decode_file(&p) {
                    Ok(img) if img.width % scale == 0 && img.height % scale == 0 => {
                        map.insert(id.to_owned(), Arc::new(img));
                    }
                    Ok(img) => eprintln!(
                        "hd pack: {} is {}x{}, not a multiple of scale {scale}; skipped",
                        p.display(),
                        img.width,
                        img.height
                    ),
                    Err(e) => eprintln!("hd pack: {}: {e}", p.display()),
                }
            }
        }
        Ok(pack)
    }

    /// The HD image for `id` if it's exactly `scale` × the original
    /// (`orig_w` × `orig_h`); a mismatched one would misplace every cel.
    pub fn image_for(&self, id: &str, orig_w: u32, orig_h: u32) -> Option<Arc<Rgba>> {
        let img = self.images.get(id)?;
        if (img.width, img.height) == (orig_w * self.scale, orig_h * self.scale) {
            Some(img.clone())
        } else {
            eprintln!(
                "hd pack: {id} is {}x{}, expected {}x{}; using the original",
                img.width,
                img.height,
                orig_w * self.scale,
                orig_h * self.scale
            );
            None
        }
    }
}

/// Carry the see-through parts of a sheet over to its `wide/` variant: in
/// the variant's centre 640 columns each pixel becomes the sheet's own (its
/// HD image if attached). A wide backdrop made from a full-screen capture is
/// opaque where the original has windows that cels drawn underneath show
/// through (the Virtual Tank store's item windows under `IMAGE_STORESCREEN`).
/// Variants whose sheet is fully opaque are left as they are.
pub fn punch_wide(wide: &mut HashMap<String, Arc<Rgba>>, sheets: &crate::scene::Sheets) {
    for (id, w) in wide.iter_mut() {
        let Some(sheet) = sheets.get(id.as_str()) else {
            continue;
        };
        let base = sheet.hd.as_deref().unwrap_or(&sheet.image);
        if base.width == 0 || base.height == 0 || base.pixels.iter().all(|p| p[3] == 255) {
            continue;
        }
        // The variant's pixels per logical pixel and its centre columns.
        let per = f64::from(w.width) / f64::from(WIDE_W);
        let x0 = ((f64::from(WIDE_W) - 640.0) / 2.0 * per).round() as u32;
        let cw = (640.0 * per).round() as u32;
        let img = Arc::make_mut(w);
        for y in 0..img.height {
            let by = (u64::from(y) * u64::from(base.height) / u64::from(img.height)) as u32;
            for x in x0..(x0 + cw).min(img.width) {
                let bx = (u64::from(x - x0) * u64::from(base.width) / u64::from(cw)) as u32;
                img.pixels[(y * img.width + x) as usize] =
                    base.pixels[(by * base.width + bx.min(base.width - 1)) as usize];
            }
        }
    }
}

/// Give every sheet its HD image from `pack`, where the pack has one of
/// the right size.
pub fn attach(sheets: &mut crate::scene::Sheets, pack: &HdPack) {
    for (id, sheet) in sheets.iter_mut() {
        sheet.hd = pack.image_for(id, sheet.image.width, sheet.image.height);
    }
}
