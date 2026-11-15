//! The Options dialog draws the settings it's given (skipped without the
//! game data). `OI_DUMP_OPTIONS=<dir>` saves each state as a PNG.

use insaniquarium_app::assets::GameImages;
use insaniquarium_app::menus::{Layer, MenuArt};
use insaniquarium_app::settings::Settings;
use sexy_core::data_dir::test_data_dir;
use sexy_core::resources::Manifest;

#[test]
fn options_dialog_shows_its_settings() {
    let Some(data) = test_data_dir() else { return };
    let src = std::fs::read_to_string(data.join("properties/resources.xml")).unwrap();
    let images = GameImages::load(&data, &Manifest::parse(&src).unwrap()).unwrap();
    let mut art = MenuArt::load(&data);
    let dump = std::env::var_os("OI_DUMP_OPTIONS").map(std::path::PathBuf::from);
    let mut render = |name: &str, s: Settings, from_menu: bool| {
        let layer = Layer::Options {
            hot: None,
            view: s.view(from_menu),
        };
        let (img, _) = art.layer(&images, &layer).expect("options layer");
        if let Some(d) = &dump {
            let _ = std::fs::create_dir_all(d);
            insaniquarium_app::framediff::save_png(&img, &d.join(format!("{name}.png"))).unwrap();
        }
        (img.width, img.height, img.as_bytes().to_vec())
    };
    let base = Settings::default();
    let full = render("default", base, false);
    let quiet = render(
        "volumes",
        Settings {
            music: 0,
            sound: 50,
            ..base
        },
        false,
    );
    let mut checked = base;
    checked.toggle(0);
    checked.toggle(1);
    let checks = render("checks", checked, false);
    let menu = render("from_menu", base, true);
    let mut deluxe = base;
    deluxe.toggle(3);
    let deluxe = render("deluxe_rules", deluxe, false);
    assert_ne!(full.2, quiet.2, "slider thumbs move");
    assert_ne!(full.2, checks.2, "checkboxes redraw");
    assert_ne!(full.2, deluxe.2, "the Remastered checkbox redraws");
    assert!(menu.1 < full.1, "from the menu: no Back to Main Menu row");
}

#[test]
fn custom_cursor_art_is_found_and_has_a_visible_tip() {
    let Some(data) = test_data_dir() else { return };
    let src = std::fs::read_to_string(data.join("properties/resources.xml")).unwrap();
    let images = GameImages::load(&data, &Manifest::parse(&src).unwrap()).unwrap();
    let t = insaniquarium_app::menus::custom_cursor(&images, (100, 80))
        .expect("the pointer image loads under its prefixed id");
    let (w, h) = (t.image.width, t.image.height);
    assert_eq!((t.x as i32, t.y as i32), (100 - w as i32 / 2, 80 - h as i32 / 2));
    let px = t.image.as_bytes();
    let opaque = px.chunks(4).filter(|p| p[3] > 128).count();
    assert!(opaque > 50, "pointer has opaque pixels ({opaque})");
    assert!(opaque < (w * h) as usize / 2, "mask applied: background is transparent");
}

#[test]
fn custom_cursor_shows_in_hd_widescreen_frames() {
    let Some(data) = test_data_dir() else { return };
    let src = std::fs::read_to_string(data.join("properties/resources.xml")).unwrap();
    let images = GameImages::load(&data, &Manifest::parse(&src).unwrap()).unwrap();
    let wide = std::collections::HashMap::new();
    for (scale, extra) in [(1, 0), (2, 107)] {
        let view = insaniquarium_app::render::View {
            scale,
            extra,
            wide: &wide,
        };
        let mut frame = insaniquarium_app::scene::Frame::default();
        let blank = insaniquarium_app::render::render_view(&frame, &Default::default(), &view);
        frame
            .texts
            .extend(insaniquarium_app::menus::custom_cursor(&images, (320, 240)));
        let with = insaniquarium_app::render::render_view(&frame, &Default::default(), &view);
        let changed = blank
            .pixels
            .iter()
            .zip(&with.pixels)
            .filter(|(a, b)| a != b)
            .count();
        assert!(changed > 50, "cursor visible at scale {scale} ({changed} px)");
    }
}
