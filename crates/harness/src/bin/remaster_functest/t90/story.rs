//! t_90c story screen (T4059–T4111): `story::StoryScreen` (opening, page
//! turning, closing). The page's title, text, picture, counter, the button
//! rects and hover are drawn and hit-tested by the app (insaniquarium-app
//! `story.rs`), which turns presses into `StoryInput`s.

use super::screen_layout;
use crate::reg::{Reg, Skip};
use insaniquarium_sim::story::{StoryBook, StoryInput, StoryScreen};
use serde_json::json;

/// The remaster test's `ALL` progress, without its tank-6 pages.
fn all() -> StoryBook {
    StoryBook {
        mask: u32::MAX,
        extra: true,
        last: 0,
    }
}

pub fn register(r: &mut Reg) {
    r.skip_range(
        4059,
        4091,
        Skip::AppLevel,
        "page title/text (loaded at runtime), picture and 'N of 33' counter are the app's (insaniquarium-app story.rs); the sim holds only the page number",
    );
    r.skip(
        4099,
        Skip::AppLevel,
        "button rects come from the ContinuumBold14 font metrics (insaniquarium-app story.rs button_rect)",
    );
    r.skip_range(
        4100,
        4102,
        Skip::RemasterOnly,
        "the walk goes through the tank-6 pages 33-39; the 33-page walk is story::tests::story_screen_opens_turns_and_closes",
    );
    for (n, req, last) in [(4103, -1, 12), (4104, 40, 5), (4106, -1, 0)] {
        r.run(n, move || {
            let mut b = StoryBook { last, ..all() };
            json!(StoryScreen::open(&mut b, req).page)
        });
    }
    r.skip(
        4105,
        Skip::RemasterOnly,
        "the last page read is tank-6 page 33",
    );
    // "hits": the app's hit test (`screen_layout::story_button_at`) at each button's
    // centre, with the button font's metrics from the install.
    for (n, mask) in [(4107, 0u32), (4108, 1 << 5)] {
        r.run(n, move || {
            let mut b = StoryBook {
                mask,
                ..StoryBook::default()
            };
            let mut s = StoryScreen::open(&mut b, 0);
            let page0 = s.page;
            let closed = s.step(&mut b, &[StoryInput::Next, StoryInput::Back]);
            assert!(!closed && s.page == page0, "no Back/Next");
            let font = super::install().and_then(|i| i.c14.as_ref());
            let rect = |i: usize| {
                let size = font.map(|f| (f.width(screen_layout::STORY_BUTTONS[i].as_bytes()), f.height()));
                screen_layout::story_button_rect(i, size)
            };
            let hits: Vec<i32> = (0..3)
                .map(|i| {
                    let at = screen_layout::centre(rect(i));
                    screen_layout::story_button_at(s.browse, at, rect).map_or(-1, |k| k as i32)
                })
                .collect();
            json!({"page": page0, "browse": s.browse, "hits": hits})
        });
    }
    // The ignored press elsewhere, release and right click never become a
    // `StoryInput` (the app's decoding); then Back To Main Menu closes.
    r.run(4109, || {
        let mut b = all();
        let mut s = StoryScreen::open(&mut b, 3);
        let mut signals = Vec::new();
        if s.step(&mut b, &[]) {
            signals.push("done");
        }
        if s.step(&mut b, &[StoryInput::Close]) {
            signals.push("done");
        }
        json!({"page": s.page, "signals": signals})
    });
    r.skip(
        4110,
        Skip::AppLevel,
        "hover highlight is the app's hit test",
    );
    r.skip(4111, Skip::RemasterOnly, "widescreen layout");
}
