//! Story Time: the story pages' text and pictures (game content, loaded at
//! runtime from the user's files), the story screen's layout, drawing and
//! button hit-testing.
//! Spec: `docs/remaster-port/story-and-autofeed.md` §1.
//!
//! Text comes from the Deluxe executable in the data dir (its two string
//! tables), else from the remaster's decrypted project
//! (`--remaster-project <dir>` / `INSANIQUARIUM_REMASTER_PROJECT`,
//! `<dir>/data/story.json`). Without either, the screen shows only its
//! frame, the page number and the picture.

use std::path::Path;
use std::sync::Arc;

use insaniquarium_sim::story::{LAST, PAGES, StoryScreen};
use sexy_core::data_dir::DataDir;
use sexy_core::image::{Rgba, get_image};
use sexy_core::resources::{Manifest, Resource};

use crate::assets::GameImages;
use crate::menus::Rect;
use crate::text::ImageFont;

/// Env var naming the remaster's decrypted project directory.
pub const REMASTER_PROJECT_ENV: &str = "INSANIQUARIUM_REMASTER_PROJECT";

/// The 33 page titles and texts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoryText {
    pub names: Vec<String>,
    pub texts: Vec<String>,
}

/// Where the reference executable (`CLAUDE.md`, "Reference target") keeps
/// the StoryScreen's two pointer tables, 33 `char*` each: texts, then names
/// (virtual addresses).
const EXE_TEXTS_VA: u32 = 0x005e_1610;
const EXE_NAMES_VA: u32 = 0x005e_1698;

impl StoryText {
    /// The Deluxe executable's tables, else the remaster's `story.json`.
    pub fn load(data: &DataDir, remaster: Option<&Path>) -> Option<Self> {
        let exe = ["Insaniquarium.exe", "InsaniquariumDeluxe.exe"]
            .iter()
            .find_map(|n| data.find(n))
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| Self::from_exe(&b));
        exe.or_else(|| {
            let dir = remaster?;
            Self::from_json(&std::fs::read_to_string(dir.join("data/story.json")).ok()?)
        })
    }

    /// Read the tables through the PE section headers. Anything that
    /// doesn't look like the reference build's tables gives `None`.
    pub fn from_exe(b: &[u8]) -> Option<Self> {
        let u16_at = |o: usize| Some(u16::from_le_bytes(b.get(o..o + 2)?.try_into().ok()?));
        let u32_at = |o: usize| Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?));
        let pe = u32_at(0x3c)? as usize;
        if b.get(pe..pe + 4)? != b"PE\0\0" {
            return None;
        }
        let nsec = u16_at(pe + 6)? as usize;
        let opt = u16_at(pe + 20)? as usize;
        let base = u32_at(pe + 24 + 28)?;
        let secs: Vec<(u32, u32, u32)> = (0..nsec)
            .filter_map(|i| {
                let o = pe + 24 + opt + 40 * i;
                Some((u32_at(o + 12)?, u32_at(o + 16)?, u32_at(o + 20)?))
            })
            .collect();
        let off = |va: u32| {
            let rva = va.checked_sub(base)?;
            secs.iter()
                .find(|&&(v, size, _)| (v..v + size).contains(&rva))
                .map(|&(v, _, raw)| (rva - v + raw) as usize)
        };
        let cstr = |va: u32| -> Option<String> {
            let o = off(va)?;
            let end = o + b.get(o..)?.iter().position(|&c| c == 0)?;
            let s = &b[o..end];
            // Printable ASCII only (the tables are plain English).
            s.iter()
                .all(|&c| (0x20..0x7f).contains(&c) || c == b'\n')
                .then(|| String::from_utf8_lossy(s).into_owned())
        };
        let table = |va: u32| -> Option<Vec<String>> {
            (0..PAGES as u32)
                .map(|i| cstr(u32_at(off(va + 4 * i)?)?))
                .collect()
        };
        let t = StoryText {
            names: table(EXE_NAMES_VA)?,
            texts: table(EXE_TEXTS_VA)?,
        };
        t.plausible().then_some(t)
    }

    /// The remaster's `data/story.json` (`{"names": [...], "texts": [...]}`).
    pub fn from_json(src: &str) -> Option<Self> {
        let v: serde_json::Value = serde_json::from_str(src).ok()?;
        let list = |k: &str| -> Option<Vec<String>> {
            v.get(k)?
                .as_array()?
                .iter()
                .map(|s| s.as_str().map(str::to_string))
                .collect()
        };
        let t = StoryText {
            names: list("names")?,
            texts: list("texts")?,
        };
        t.plausible().then_some(t)
    }

    fn plausible(&self) -> bool {
        self.names.len() == PAGES as usize
            && self.texts.len() == PAGES as usize
            && self.names.iter().all(|n| (1..64).contains(&n.len()))
            && self.texts.iter().all(|t| t.len() > 20)
    }
}

/// Each page's picture: resource id and sheet row (remaster
/// `Story.SHEETS`, mapped to the Deluxe ids), and whether it is drawn
/// mirrored (Deluxe draws BILATERUS mirrored, `sprite-variants.md`).
pub fn picture(page: i32) -> Option<(&'static str, u32, bool)> {
    const IDS: [&str; PAGES as usize] = [
        "IMAGE_SCL_STINKY",
        "IMAGE_SCL_NIKO",
        "IMAGE_SCL_ITCHY",
        "IMAGE_SCL_PREGO",
        "IMAGE_SCL_ZORF",
        "IMAGE_SCL_CLYDE",
        "IMAGE_SCL_VERT",
        "IMAGE_SCL_RUFUS",
        "IMAGE_SCL_MERYL",
        "IMAGE_SCL_WADSWORTH",
        "IMAGE_SCL_SEYMOUR",
        "IMAGE_SCL_SHRAPNEL",
        "IMAGE_SCL_GUMBO",
        "IMAGE_SCL_BLIP",
        "IMAGE_SCL_RHUBARB",
        "IMAGE_SCL_NIMBUS",
        "IMAGE_SCL_AMP",
        "IMAGE_SCL_GASH",
        "IMAGE_SCL_ANGIE",
        "IMAGE_SCL_PRESTO",
        "IMAGE_SCL_BRINKLEY",
        "IMAGE_SCL_NOSTRADAMUS",
        "IMAGE_SCL_STANLEY",
        "IMAGE_SCL_WALTER",
        "IMAGE_SYLV",
        "IMAGE_BALROG",
        "IMAGE_GUS",
        "IMAGE_DESTRUCTOR",
        "IMAGE_ULYSSES",
        "IMAGE_PSYCHOSQUID",
        "IMAGE_BILATERUS",
        "IMAGE_MINISYLV",
        "IMAGE_BOSS",
    ];
    let id = *IDS.get(usize::try_from(page).ok()?)?;
    let bilaterus = page == 30;
    Some((id, if bilaterus { 3 } else { 0 }, bilaterus))
}

/// The buttons (remaster `StoryScreen.BUTTONS`): Back To Main Menu, Back, Next.
pub const BUTTONS: [&str; 3] = ["Back To Main Menu", "Back", "Next"];

/// The background blue (remaster `StoryScreen._draw`).
const BLUE: [u8; 3] = [25, 105, 195];

/// The story screen's art: fonts, the talk-show picture, the page text and
/// the pictures' grids, rendered text cached by page.
pub struct StoryArt {
    pub text: Option<StoryText>,
    /// Buttons and the page counter (`ContinuumBold14`).
    button_font: Option<ImageFont>,
    /// "THE STORY OF" and the page title.
    title_fonts: Option<[ImageFont; 2]>,
    /// The page text.
    body_font: Option<ImageFont>,
    talkshow: Option<Rgba>,
    /// Sheet grids (cols, rows) by resource id, for the pictures.
    grids: Vec<(&'static str, (u32, u32))>,
    /// The page's title and text layer (640×480), for one page.
    page_layer: Option<(i32, Arc<Rgba>)>,
}

impl StoryArt {
    pub fn load(data: &DataDir, manifest: &Manifest, remaster: Option<&Path>) -> Self {
        let font = |p: &str| ImageFont::load(data, p).ok();
        let grids = (0..PAGES)
            .filter_map(picture)
            .filter_map(|(id, ..)| match manifest.get(id) {
                Some(Resource::Image(i)) => Some((id, (i.cols.max(1), i.rows.max(1)))),
                _ => None,
            })
            .collect();
        StoryArt {
            text: StoryText::load(data, remaster),
            button_font: font("data/ContinuumBold14.txt"),
            title_fonts: font("data/JungleFever17outline.txt")
                .zip(font("data/JungleFever15outline.txt"))
                .map(|(a, b)| [a, b]),
            body_font: font("data/ContinuumBold14.txt"),
            talkshow: get_image(data, "images/talkshow").ok(),
            grids,
            page_layer: None,
        }
    }

    /// Nothing loaded (tests).
    pub fn empty() -> Self {
        StoryArt {
            text: None,
            button_font: None,
            title_fonts: None,
            body_font: None,
            talkshow: None,
            grids: Vec::new(),
            page_layer: None,
        }
    }

    /// Button `i`'s rect (remaster `StoryScreen._button_rect`): the label
    /// width + 20 by the font height; Back To Main Menu bottom-right, Back
    /// right-aligned at x 220 and Next at x 420 in the top bar.
    pub fn button_rect(&self, i: usize) -> Rect {
        let (w, h) = match &self.button_font {
            Some(f) => (f.width(BUTTONS[i].as_bytes()) + 20, f.height()),
            None => (100, 16),
        };
        match i {
            0 => (630 - w, 460 - h / 2, w, h),
            1 => (220 - w, 15, w, h),
            _ => (420, 15, w, h),
        }
    }

    /// The visible button under `p` (Back/Next only when browsing).
    pub fn button_at(&self, s: &StoryScreen, (x, y): (i32, i32)) -> Option<usize> {
        (0..3).filter(|&i| i == 0 || s.browse).find(|&i| {
            let (rx, ry, rw, rh) = self.button_rect(i);
            (rx..rx + rw).contains(&x) && (ry..ry + rh).contains(&y)
        })
    }

    /// The whole 640×480 story screen with button `hover` lit.
    pub fn render(&mut self, s: &StoryScreen, images: &GameImages, hover: Option<usize>) -> Rgba {
        let talk = s.page == LAST && self.talkshow.is_some();
        let mut out = Rgba::new_transparent(640, 480);
        let t = s.ticks as f64 * 0.028;
        if let (true, Some(bg)) = (talk, &self.talkshow) {
            out.pixels.fill([0, 0, 0, 255]);
            out.blit(
                bg,
                (0, 0, bg.width as i32, bg.height as i32),
                (0, 0),
                [255; 3],
                full(&out),
            );
        } else {
            out.pixels.fill([BLUE[0], BLUE[1], BLUE[2], 255]);
            bubbles(&mut out, t);
            self.draw_picture(&mut out, s.page, images, t);
        }
        let layer = self.page_layer(s.page, talk);
        out.blit(&layer, (0, 0, 640, 480), (0, 0), [255; 3], full(&out));
        // The black bars, the page counter and the buttons.
        for y in (0..40).chain(440..480) {
            for x in 0..640 {
                out.pixels[(y * 640 + x) as usize] = [0, 0, 0, 255];
            }
        }
        if let Some(f) = &self.button_font {
            let label = format!("{} of {}", s.page + 1, PAGES);
            centred(&mut out, f, &label, 21 - f.ascent() / 2, [255; 3]);
            for i in (0..3).filter(|&i| i == 0 || s.browse) {
                let (rx, ry, rw, _) = self.button_rect(i);
                let w = f.width(BUTTONS[i].as_bytes());
                let colour = if hover == Some(i) { [255; 3] } else { [128; 3] };
                f.draw(
                    &mut out,
                    BUTTONS[i].as_bytes(),
                    rx + (rw - w) / 2,
                    ry + f.ascent(),
                    colour,
                );
            }
        }
        out
    }

    /// The picture, animated at 12 frames a second, fitted into a box of
    /// min(cel width, 140) centred on (320, 190).
    fn draw_picture(&self, out: &mut Rgba, page: i32, images: &GameImages, t: f64) {
        let Some((id, row, mirror)) = picture(page) else {
            return;
        };
        let Some(img) = images.get(id) else { return };
        let (cols, rows) = self
            .grids
            .iter()
            .find(|g| g.0 == id)
            .map_or((1, 1), |g| g.1);
        let (cw, ch) = (img.width / cols, img.height / rows);
        let col = (t * 12.0) as u32 % cols;
        let cel = img.crop(col * cw, row.min(rows - 1) * ch, cw, ch);
        let side = cw.min(140) as f64;
        let k = (side / cw.max(ch) as f64).min(1.0);
        let (w, h) = (
            (cw as f64 * k).round() as u32,
            (ch as f64 * k).round() as u32,
        );
        let (x0, y0) = (320 - w as i32 / 2, 190 - h as i32 / 2);
        let mut fitted = Rgba::new_transparent(w.max(1), h.max(1));
        for y in 0..fitted.height {
            for x in 0..fitted.width {
                let sx = ((x as f64 + 0.5) / k) as u32;
                let sx = if mirror {
                    cw - 1 - sx.min(cw - 1)
                } else {
                    sx.min(cw - 1)
                };
                let sy = (((y as f64 + 0.5) / k) as u32).min(ch - 1);
                fitted.pixels[(y * fitted.width + x) as usize] =
                    cel.pixels[(sy * cw + sx) as usize];
            }
        }
        out.blit(
            &fitted,
            (0, 0, w as i32, h as i32),
            (x0, y0),
            [255; 3],
            full(out),
        );
    }

    /// "THE STORY OF", the page title and its text, cached for the page.
    fn page_layer(&mut self, page: i32, talk: bool) -> Arc<Rgba> {
        if let Some((p, l)) = &self.page_layer
            && *p == page
        {
            return l.clone();
        }
        let mut l = Rgba::new_transparent(640, 480);
        let (title, name) = if talk {
            ([255; 3], [255; 3])
        } else {
            ([215, 255, 255], [150, 250, 250])
        };
        if let Some([f17, f15]) = &self.title_fonts {
            centred(&mut l, f17, "THE STORY OF", 72 - f17.ascent() / 2, title);
            if let Some(t) = &self.text {
                let n = t.names[page as usize].to_uppercase();
                centred(&mut l, f15, &n, 102 - f15.ascent() / 2, name);
            }
        }
        if let (Some(t), Some(f)) = (&self.text, &self.body_font) {
            // Paragraphs wrapped at 540 px from x 50; up to 28 px a line,
            // squeezed to end by y 436 (remaster `_paragraph`).
            let y0 = if page == LAST { 330 } else { 280 };
            let lines: Vec<String> = t.texts[page as usize]
                .split('\n')
                .flat_map(|p| f.wrap(p, 540))
                .collect();
            let lh = (28.0f64).min((436 - y0) as f64 / lines.len().max(1) as f64);
            for (k, line) in lines.iter().enumerate() {
                let y = y0 + 13 + (lh * k as f64) as i32;
                f.draw(&mut l, line.as_bytes(), 50, y, [255; 3]);
            }
        }
        let l = Arc::new(l);
        self.page_layer = Some((page, l.clone()));
        l
    }
}

fn full(img: &Rgba) -> (i32, i32, i32, i32) {
    (0, 0, img.width as i32, img.height as i32)
}

/// `text` centred on x 320 with its glyph tops at `top`.
fn centred(dst: &mut Rgba, f: &ImageFont, text: &str, top: i32, colour: [u8; 3]) {
    let w = f.width(text.as_bytes());
    f.draw(dst, text.as_bytes(), 320 - w / 2, top + f.ascent(), colour);
}

/// Seven rising bubble rings (remaster `StoryScreen._bubbles`).
fn bubbles(out: &mut Rgba, t: f64) {
    for k in 0..7 {
        let kf = k as f64;
        let seed_x = (kf * 97.0 + 41.0) % 600.0 + 20.0;
        let cy = 440.0 - (t * (14.0 + kf * 3.0) + kf * 63.0) % 400.0;
        let cx = seed_x + (t * 0.7 + kf).sin() * 6.0;
        let r = 3.0 + (k % 3) as f64;
        let (x0, x1) = ((cx - r - 2.0) as i32, (cx + r + 2.0) as i32);
        let (y0, y1) = ((cy - r - 2.0) as i32, (cy + r + 2.0) as i32);
        for y in y0.max(0)..=y1.min(479) {
            for x in x0.max(0)..=x1.min(639) {
                let d = ((x as f64 + 0.5 - cx).powi(2) + (y as f64 + 0.5 - cy).powi(2)).sqrt();
                let cover = (1.0 - ((d - r).abs() - 0.25).max(0.0)).clamp(0.0, 1.0) * 0.8;
                if cover > 0.0 {
                    let p = &mut out.pixels[(y * 640 + x) as usize];
                    for (c, v) in p[..3].iter_mut().zip([204.0, 235.0, 255.0]) {
                        *c = (*c as f64 * (1.0 - cover) + v * cover) as u8;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use insaniquarium_sim::story::StoryBook;

    #[test]
    fn json_needs_33_names_and_texts() {
        let names: Vec<String> = (0..33).map(|i| format!("\"Page {i}\"")).collect();
        let texts: Vec<String> = (0..33)
            .map(|i| format!("\"Text of page {i}, long enough.\""))
            .collect();
        let src = format!(
            "{{\"names\":[{}],\"texts\":[{}]}}",
            names.join(","),
            texts.join(",")
        );
        let t = StoryText::from_json(&src).unwrap();
        assert_eq!(t.names[32], "Page 32");
        assert_eq!(StoryText::from_json("{\"names\":[],\"texts\":[]}"), None);
        assert_eq!(StoryText::from_json("not json"), None);
    }

    #[test]
    fn not_an_exe_is_no_text() {
        assert_eq!(StoryText::from_exe(b"MZ junk"), None);
        assert_eq!(StoryText::from_exe(&[]), None);
    }

    /// With the user's install: the executable's tables read in full.
    #[test]
    fn deluxe_exe_tables_when_installed() {
        let Some(data) = sexy_core::data_dir::test_data_dir() else {
            eprintln!("no game data; skipped");
            return;
        };
        let Some(t) = StoryText::load(&data, None) else {
            eprintln!("not the reference executable; skipped");
            return;
        };
        assert_eq!((t.names.len(), t.texts.len()), (33, 33));
    }

    /// T4099, T4107/T4108: button rects and which are shown.
    #[test]
    fn buttons_and_browsing() {
        let art = StoryArt::empty();
        assert_eq!(art.button_rect(0), (530, 452, 100, 16));
        assert_eq!(art.button_rect(1), (120, 15, 100, 16));
        assert_eq!(art.button_rect(2), (420, 15, 100, 16));
        let mut one = StoryBook {
            mask: 1,
            ..StoryBook::default()
        };
        let s = StoryScreen::open(&mut one, 0);
        assert_eq!(art.button_at(&s, (440, 20)), None, "no Next with one page");
        assert_eq!(art.button_at(&s, (600, 460)), Some(0));
        let mut two = StoryBook {
            mask: 3,
            ..StoryBook::default()
        };
        let s = StoryScreen::open(&mut two, 0);
        assert_eq!(art.button_at(&s, (440, 20)), Some(2));
        assert_eq!(art.button_at(&s, (200, 20)), Some(1));
        assert_eq!(art.button_at(&s, (320, 240)), None);
    }

    /// Without any content the screen still draws its frame (T4059-T4091
    /// degrade gracefully).
    #[test]
    fn renders_without_content() {
        let mut art = StoryArt::empty();
        let mut b = StoryBook {
            mask: u32::MAX,
            extra: true,
            last: 0,
        };
        for page in 0..PAGES {
            let s = StoryScreen::open(&mut b, page);
            let img = art.render(&s, &GameImages::default(), None);
            assert_eq!((img.width, img.height), (640, 480));
            assert_eq!(img.pixels[0], [0, 0, 0, 255], "top bar");
            assert_eq!(img.pixels[200 * 640 + 5], [25, 105, 195, 255], "blue");
        }
    }
}
