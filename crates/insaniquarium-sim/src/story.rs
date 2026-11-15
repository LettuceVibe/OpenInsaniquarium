//! Story Time: which storybook pages a profile owns, which page a bonus
//! round earns, and the story screen's page turning. Pages are numbers
//! only; their text and pictures are game content the app loads at runtime.
//! Spec: `docs/remaster-port/story-and-autofeed.md` §1 (remaster port;
//! the remaster's `shell/story.gd` and `ui/story_screen.gd`).

use sexy_core::rand::MtRand;

/// Pages in the book (Deluxe's "%d of 33"). The remaster's tank-6 pages
/// 33–39 are not part of this port.
pub const PAGES: i32 = 33;
/// The last page (Cyrax, over the talk-show picture): earned only once
/// every other page is owned and all six bonus-store items are bought.
pub const LAST: i32 = 32;

/// The pages each tank's bonus round hands out, in order (remaster
/// `Story.ROWS`). Pages 20–23 are the bonus-store pets.
pub const ROWS: [[i32; 8]; 4] = [
    [0, 1, 2, 3, 4, 20, 24, 25],
    [5, 6, 7, 8, 9, 21, 26, 27],
    [10, 11, 12, 13, 14, 22, 28, 29],
    [15, 16, 17, 18, 19, 23, 30, 31],
];

/// Whether a bonus-pet page (20 + k: Brinkley, Nostradamus, Stanley,
/// Walter) is earnable: more than k bonus-store purchases (remaster
/// `Story._owns_bonus_pet`).
pub fn owns_bonus_pet(bonus_purchases: i32, page: i32) -> bool {
    bonus_purchases > page - 20
}

/// The profile's storybook: pages 0–31 by bitmask, page 32 by `extra`, and
/// the last page read (`story_mask`, `story_extra`, `story_last`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StoryBook {
    pub mask: u32,
    pub extra: bool,
    pub last: i32,
}

impl StoryBook {
    pub fn has_page(&self, page: i32) -> bool {
        match page {
            LAST => self.extra,
            0..LAST => self.mask & (1 << page) != 0,
            _ => false,
        }
    }

    /// Pages owned, not counting the last page (remaster
    /// `Story.unlocked_count` counts 0–31 only).
    pub fn unlocked_count(&self) -> u32 {
        self.mask.count_ones()
    }

    /// Back / Next show once two pages are owned.
    pub fn can_browse(&self) -> bool {
        self.unlocked_count() >= 2
    }

    /// The page a finished bonus round of `tank` shows, recording it as
    /// owned (remaster `Story.unlock_for_tank`). `bonus_purchases` is the
    /// profile's bonus-store count: page 20 + k needs more than k bought.
    /// `None` for tanks outside 1–4. `roll` picks a page once the row (or
    /// the whole book) is owned.
    pub fn unlock_for_tank(
        &mut self,
        tank: i32,
        bonus_purchases: i32,
        roll: &mut MtRand,
    ) -> Option<i32> {
        self.unlock_for_tank_with(tank, bonus_purchases, &mut || roll.next_u31())
    }

    /// [`Self::unlock_for_tank`] with any dice: `roll` gives a raw value
    /// that is taken modulo the number of choices (the remaster's
    /// `rng.randi() % n`; the functest harness passes Godot's generator).
    pub fn unlock_for_tank_with(
        &mut self,
        tank: i32,
        bonus_purchases: i32,
        roll: &mut dyn FnMut() -> u32,
    ) -> Option<i32> {
        if !(1..=4).contains(&tank) {
            return None;
        }
        if self.mask == u32::MAX {
            if !self.extra && bonus_purchases > 5 {
                self.extra = true;
                return Some(LAST);
            }
            let n = if self.extra { PAGES } else { PAGES - 1 };
            return Some((roll() % n as u32) as i32);
        }
        let row = &ROWS[(tank - 1) as usize];
        let earns = |p: i32| !(20..=23).contains(&p) || owns_bonus_pet(bonus_purchases, p);
        if let Some(&p) = row.iter().find(|&&p| !self.has_page(p) && earns(p)) {
            self.mask |= 1 << p;
            return Some(p);
        }
        let seen: Vec<i32> = row.iter().copied().filter(|&p| self.has_page(p)).collect();
        if seen.is_empty() {
            return Some(0);
        }
        Some(seen[(roll() % seen.len() as u32) as usize])
    }

    /// The next owned page from `page` in direction `delta`, wrapping; with
    /// `delta` 0, `page` itself if owned, else the next owned one. Stays put
    /// when nothing else is owned (remaster `Story.step`).
    pub fn step(&self, page: i32, delta: i32) -> i32 {
        let delta = if delta == 0 {
            if self.has_page(page) {
                return page;
            }
            1
        } else {
            delta
        };
        let mut p = page;
        for _ in 0..PAGES {
            p = (p + delta).rem_euclid(PAGES);
            if self.has_page(p) {
                return p;
            }
        }
        page
    }

    /// The save-file value: `mask,extra,last` (mask in hex).
    pub fn to_text(&self) -> String {
        format!("{:x},{},{}", self.mask, self.extra as u8, self.last)
    }

    /// Read [`Self::to_text`]; bad parts keep their defaults.
    pub fn parse(v: &str) -> Self {
        let mut it = v.split(',').map(str::trim);
        let mut b = StoryBook::default();
        if let Some(m) = it.next().and_then(|m| u32::from_str_radix(m, 16).ok()) {
            b.mask = m;
        }
        b.extra = it.next() == Some("1");
        if let Some(l) = it.next().and_then(|l| l.parse().ok()) {
            b.last = if (0..PAGES).contains(&l) { l } else { 0 };
        }
        b
    }
}

/// The story screen's buttons (remaster `StoryScreen.BUTTONS`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoryInput {
    /// "Back To Main Menu".
    Close,
    /// "Back": the previous owned page.
    Back,
    /// "Next": the next owned page.
    Next,
}

/// The story screen (remaster `StoryScreen`). Draws nothing from the RNG
/// streams.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoryScreen {
    pub page: i32,
    /// Back / Next are shown (two or more pages owned).
    pub browse: bool,
    /// Ticks since it opened (the picture's animation and the bubbles).
    pub ticks: u32,
}

impl StoryScreen {
    /// Open at `page`; a page outside the book resumes the last one read,
    /// and a page not owned moves on to the next owned one. Remembers it.
    pub fn open(book: &mut StoryBook, page: i32) -> Self {
        let page = if (0..PAGES).contains(&page) {
            page
        } else {
            book.last
        };
        let page = book.step(page, 0);
        book.last = page;
        StoryScreen {
            page,
            browse: book.can_browse(),
            ticks: 0,
        }
    }

    /// One tick. Returns true when it closes.
    pub fn step(&mut self, book: &mut StoryBook, inputs: &[StoryInput]) -> bool {
        self.ticks += 1;
        for &i in inputs {
            let delta = match i {
                StoryInput::Close => return true,
                // Without browsing only Back To Main Menu is there.
                _ if !self.browse => continue,
                StoryInput::Back => -1,
                StoryInput::Next => 1,
            };
            self.page = book.step(self.page, delta);
            book.last = self.page;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rng() -> MtRand {
        MtRand::new(7)
    }

    /// T2810/T2812/T2813: owned pages, the count and browsing.
    #[test]
    fn owned_pages_count_and_browse() {
        let mut b = StoryBook::default();
        assert!(!b.has_page(0) && !b.can_browse());
        b.mask = 1 << 3;
        assert!(b.has_page(3) && !b.has_page(LAST) && !b.can_browse());
        b.extra = true;
        assert!(b.has_page(LAST));
        assert_eq!(b.unlocked_count(), 1, "page 32 is not counted");
        b.mask |= 1;
        assert!(b.can_browse());
        assert!(!b.has_page(33) && !b.has_page(-1));
    }

    /// T2815-T2818: ten bonus rounds of one tank, no bonus-store pets.
    #[test]
    fn a_tank_hands_out_its_row_in_order_skipping_store_pets() {
        for tank in 1..=4 {
            let mut b = StoryBook::default();
            let mut r = rng();
            let got: Vec<i32> = (0..10)
                .map(|_| b.unlock_for_tank(tank, 0, &mut r).unwrap())
                .collect();
            let row = ROWS[tank as usize - 1];
            let expect: Vec<i32> = row
                .iter()
                .copied()
                .filter(|p| !(20..=23).contains(p))
                .collect();
            assert_eq!(&got[..7], &expect[..], "tank {tank}");
            // Then random pages already owned from the row.
            for p in &got[7..] {
                assert!(expect.contains(p));
            }
        }
    }

    /// T2819, T2814: with the store pet bought, its page comes in row order.
    #[test]
    fn store_pet_page_needs_the_purchase() {
        let mut b = StoryBook::default();
        let mut r = rng();
        let got: Vec<i32> = (0..8)
            .map(|_| b.unlock_for_tank(1, 1, &mut r).unwrap())
            .collect();
        assert_eq!(got, ROWS[0]);
        let mut b = StoryBook::default();
        let got: Vec<i32> = (0..8)
            .map(|_| b.unlock_for_tank(2, 1, &mut r).unwrap())
            .collect();
        assert!(!got[..7].contains(&21), "Nostradamus needs two purchases");
    }

    /// T2820, T2822, T2823.
    #[test]
    fn other_tanks_and_the_last_page() {
        let mut b = StoryBook::default();
        let mut r = rng();
        assert_eq!(b.unlock_for_tank(5, 6, &mut r), None);
        assert_eq!(b.unlock_for_tank(0, 6, &mut r), None);
        b.mask = u32::MAX;
        for _ in 0..50 {
            let p = b.unlock_for_tank(2, 5, &mut r).unwrap();
            assert!((0..LAST).contains(&p), "store unfinished: one of the 32");
        }
        assert_eq!(b.unlock_for_tank(3, 6, &mut r), Some(LAST));
        assert!(b.extra);
        for _ in 0..50 {
            assert!((0..PAGES).contains(&b.unlock_for_tank(1, 6, &mut r).unwrap()));
        }
    }

    /// T2825/T2826: turning skips pages not owned and wraps.
    #[test]
    fn turning_pages_skips_and_wraps() {
        let b = StoryBook {
            mask: (1 << 2) | (1 << 9) | (1 << 30),
            ..StoryBook::default()
        };
        assert_eq!(b.step(2, 1), 9);
        assert_eq!(b.step(30, 1), 2);
        assert_eq!(b.step(2, -1), 30);
        assert_eq!(b.step(5, 0), 9);
        assert_eq!(b.step(9, 0), 9);
        let one = StoryBook {
            mask: 1 << 4,
            ..StoryBook::default()
        };
        assert_eq!(one.step(4, 1), 4);
        assert_eq!(StoryBook::default().step(6, -1), 6);
    }

    /// T4100-T4109: the screen's Next/Back, resuming and closing.
    #[test]
    fn story_screen_opens_turns_and_closes() {
        let mut b = StoryBook {
            mask: u32::MAX,
            extra: true,
            last: 12,
        };
        let mut s = StoryScreen::open(&mut b, -1);
        assert_eq!(s.page, 12, "resumes the last page read");
        for k in 1..=PAGES {
            s.step(&mut b, &[StoryInput::Next]);
            assert_eq!(s.page, (12 + k) % PAGES);
        }
        assert_eq!(b.last, 12);
        let mut s = StoryScreen::open(&mut b, 0);
        s.step(&mut b, &[StoryInput::Back]);
        assert_eq!(s.page, LAST, "wraps to the last page");
        b.last = 5;
        assert_eq!(StoryScreen::open(&mut b, 40).page, 5);
        // Skips pages not owned.
        let mut b = StoryBook {
            mask: (1 << 1) | (1 << 7),
            ..StoryBook::default()
        };
        let mut s = StoryScreen::open(&mut b, 3);
        assert_eq!(s.page, 7);
        s.step(&mut b, &[StoryInput::Next]);
        assert_eq!(s.page, 1);
        // One page: no Back/Next; only Back To Main Menu acts.
        let mut b = StoryBook {
            mask: 1 << 4,
            ..StoryBook::default()
        };
        let mut s = StoryScreen::open(&mut b, 4);
        assert!(!s.browse);
        assert!(!s.step(&mut b, &[StoryInput::Next, StoryInput::Back]));
        assert_eq!(s.page, 4);
        assert!(s.step(&mut b, &[StoryInput::Close]));
    }

    #[test]
    fn save_value_round_trips() {
        let b = StoryBook {
            mask: 0x8000_0013,
            extra: true,
            last: 31,
        };
        assert_eq!(StoryBook::parse(&b.to_text()), b);
        assert_eq!(StoryBook::parse("junk"), StoryBook::default());
        assert_eq!(StoryBook::parse("3,0,99").last, 0);
    }
}
