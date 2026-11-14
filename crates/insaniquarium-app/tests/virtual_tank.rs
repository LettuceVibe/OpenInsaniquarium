//! CPU rendering of the Virtual Tank's screens from the game data (skipped
//! without it): the tank, the store with the shopkeeper speaking, a
//! purchase dialog, the tank with bought fish and the feed bar, and the
//! fish screen. Set `VT_RENDER_OUT=<dir>` to also write the frames there.

use insaniquarium_app::assets::GameImages;
use insaniquarium_app::menus::{Layer, MenuArt};
use insaniquarium_app::render::render;
use insaniquarium_app::scene::{self, Fonts, Frame, Text, vt_scene};
use insaniquarium_sim::game::{Game, Screen};
use insaniquarium_sim::profile::Profile;
use insaniquarium_sim::virtual_screen::{VtButton, VtInput, VtView};
use insaniquarium_sim::virtual_tank::VirtualTank;
use sexy_core::data_dir::test_data_dir;
use sexy_core::rand::MtRand;
use sexy_core::resources::Manifest;

const DAY: i64 = 20_406;

struct Shot {
    images: GameImages,
    sheets: scene::Sheets,
    fonts: Fonts,
    menus: MenuArt,
    out: Option<std::path::PathBuf>,
}

impl Shot {
    /// Render the game as the app would (scene + the dialog layer).
    fn frame(&mut self, game: &Game, cursor: Option<(i32, i32)>) -> Frame {
        let mut frame = scene::frame(game, cursor, false, &mut self.fonts, &self.images);
        if let Screen::Virtual(v) = &game.screen
            && let Some(d) = &v.dialog
        {
            let (header, body, labels) = vt_scene::dialog_text(d, v, &game.virtual_tank);
            let l = Layer::VtDialog {
                header,
                body,
                labels,
                hot: None,
            };
            let (image, (x, y)) = self.menus.layer(&self.images, &l).expect("dialog layer");
            frame.texts.push(Text {
                image,
                x: x as f32,
                y: y as f32,
                z: 100.0,
                colour: [255; 3],
            });
        }
        frame
    }

    fn save(&mut self, game: &Game, name: &str, cursor: Option<(i32, i32)>) -> Frame {
        let frame = self.frame(game, cursor);
        let img = render(&frame, &self.sheets);
        assert_eq!((img.width, img.height), (640, 480));
        if let Some(dir) = &self.out {
            let _ = std::fs::create_dir_all(dir);
            image::save_buffer(
                dir.join(format!("{name}.png")),
                img.as_bytes(),
                img.width,
                img.height,
                image::ExtendedColorType::Rgba8,
            )
            .unwrap();
        }
        frame
    }
}

fn view(game: &Game) -> VtView {
    match &game.screen {
        Screen::Virtual(v) => v.view,
        _ => panic!("not in the virtual tank"),
    }
}

fn has_cel(f: &Frame, sheet: &str) -> bool {
    f.cels.iter().any(|c| c.sheet == sheet)
}

#[test]
fn renders_the_virtual_tank_screens() {
    let Some(data) = test_data_dir() else { return };
    let src = std::fs::read_to_string(data.join("properties/resources.xml")).unwrap();
    let manifest = Manifest::parse(&src).unwrap();
    let images = GameImages::load(&data, &manifest).unwrap();
    let mut shot = Shot {
        sheets: scene::sheets(&images, &manifest),
        images,
        fonts: Fonts::load(&data),
        menus: MenuArt::load(&data),
        out: std::env::var_os("VT_RENDER_OUT").map(std::path::PathBuf::from),
    };

    // The main menu's Virtual Tank button with "N Shells" under it.
    let (menu, _) = shot
        .menus
        .layer(
            &shot.images,
            &Layer::Menu {
                hot: None,
                shells: 200_000,
            },
        )
        .expect("menu layer");
    if let Some(dir) = &shot.out {
        let _ = std::fs::create_dir_all(dir);
        image::save_buffer(
            dir.join("00_menu.png"),
            menu.as_bytes(),
            menu.width,
            menu.height,
            image::ExtendedColorType::Rgba8,
        )
        .unwrap();
    }

    let mut game = Game::menu(Profile::default());
    game.profile.shells = 200_000;
    game.virtual_tank = VirtualTank::new(12_345);
    game.open_virtual(MtRand::new(7), DAY);
    let welcome = shot.save(&game, "01_welcome", None);
    assert!(welcome.texts.iter().any(|t| t.z == 100.0), "welcome dialog");
    game.step_virtual(&[VtInput::DialogOk], DAY);
    shot.save(&game, "02_tank_empty", None);

    // The store: every slot bought (dialogs confirmed).
    game.step_virtual(&[VtInput::Bar(VtButton::Store)], DAY);
    assert_eq!(view(&game), VtView::Store);
    game.step_virtual(&[VtInput::StoreHover(Some(3))], DAY);
    for _ in 0..20 {
        game.step_virtual(&[], DAY);
    }
    let store = shot.save(&game, "03_store_speech", Some((241, 93)));
    assert!(has_cel(&store, "IMAGE_STORESCREEN"));
    assert!(has_cel(&store, "IMAGE_SPEECHBUBBLE"));
    for s in 0..8 {
        game.step_virtual(&[VtInput::StoreBuy(s)], DAY);
        if s == 0 {
            shot.save(&game, "04_confirm", None);
        }
        game.step_virtual(&[VtInput::DialogOk], DAY);
    }
    shot.save(&game, "05_store_sold", None);
    let bought = game.virtual_tank.fish.len();
    assert!(bought >= 5, "bought {bought} fish");

    // Back in the tank: pellets, the feed bar's foods, time to eat.
    game.step_virtual(&[VtInput::StoreBack], DAY);
    game.step_virtual(&[VtInput::Bar(VtButton::Feed)], DAY);
    for t in 0..400 {
        let mut inputs = Vec::new();
        if t % 40 == 0 {
            inputs.push(VtInput::Click {
                x: 150 + t % 300,
                y: 200,
            });
            for o in game.virtual_tank.feed_options() {
                inputs.push(VtInput::Feed(o));
            }
        }
        game.step_virtual(&inputs, DAY);
    }
    let tank = shot.save(&game, "06_tank_fish", None);
    assert!(has_cel(&tank, "IMAGE_MENUBAR"));
    assert!(has_cel(&tank, "IMAGE_PETBTNU"), "feed bar options");

    game.step_virtual(&[VtInput::Bar(VtButton::Fish)], DAY);
    assert_eq!(view(&game), VtView::Fish);
    game.step_virtual(&[VtInput::FishSelect(1)], DAY);
    let fish = shot.save(&game, "07_fish_screen", Some((68, 81)));
    assert!(has_cel(&fish, "IMAGE_PETBUTTON"));
    game.step_virtual(&[VtInput::FishSell], DAY);
    shot.save(&game, "08_sell", None);
    game.step_virtual(&[VtInput::DialogOk], DAY);
    assert_eq!(game.virtual_tank.fish.len(), bought - 1);

    // Same state, same frame.
    let a = render(&shot.frame(&game, None), &shot.sheets);
    let b = render(&shot.frame(&game, None), &shot.sheets);
    assert_eq!(a.as_bytes(), b.as_bytes());
}
