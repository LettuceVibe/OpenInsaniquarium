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
    assert_ne!(full.2, quiet.2, "slider thumbs move");
    assert_ne!(full.2, checks.2, "checkboxes redraw");
    assert!(menu.1 < full.1, "from the menu: no Back to Main Menu row");
}
