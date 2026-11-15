//! CPU rendering of the Virtual Tank's screens from the game data (skipped
//! without it): the tank, the store with the shopkeeper speaking, a
//! purchase dialog, the "Name Your Fish" dialog, the tank with bought fish
//! and the feed bar, the fish screen with Rename, the pets screen and Tank
//! Setup. Set `VT_RENDER_OUT=<dir>` to also write the frames there.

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
    texts: insaniquarium_app::vt_text::VtTexts,
    out: Option<std::path::PathBuf>,
}

impl Shot {
    /// Render the game as the app would (scene + the dialog layer).
    fn frame(&mut self, game: &Game, cursor: Option<(i32, i32)>) -> Frame {
        let mut frame = scene::frame(game, None, cursor, false, &mut self.fonts, &self.images);
        if let Screen::Virtual(v) = &game.screen
            && let Some(d) = &v.dialog
        {
            let (header, body, labels) = vt_scene::dialog_text(d, v, &game.virtual_tank, &self.texts);
            let (panel, buttons) = vt_scene::dialog_frame(d);
            let l = Layer::VtDialog {
                header,
                body,
                labels,
                hot: None,
                frame: Some((panel, buttons.iter().map(|&(_, r)| r).collect())),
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
        texts: insaniquarium_app::vt_text::VtTexts::load(data.root()),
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

    let mut profile = Profile::default();
    for id in [0, 2, 3, 4, 19] {
        profile.pets[id] = true;
    }
    let mut game = Game::menu(profile);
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
    // With an HD pack in widescreen (INSANIQUARIUM_HD_PACK): the wide store
    // screen keeps its item windows see-through (`hd::punch_wide`).
    if let (Some(dir), Some(out)) = (std::env::var_os("INSANIQUARIUM_HD_PACK"), &shot.out) {
        let pack = insaniquarium_app::hd::HdPack::load(std::path::Path::new(&dir)).unwrap();
        let mut sheets = scene::sheets(&shot.images, &Manifest::parse(&src).unwrap());
        insaniquarium_app::hd::attach(&mut sheets, &pack);
        let mut wide = pack.wide.clone();
        for (punch, name) in [(false, "03_store_wide_before"), (true, "03_store_wide")] {
            if punch {
                insaniquarium_app::hd::punch_wide(&mut wide, &sheets);
            }
            let view = insaniquarium_app::render::View {
                scale: pack.scale,
                extra: 107,
                wide: &wide,
            };
            let img = insaniquarium_app::render::render_view(&store, &sheets, &view);
            image::save_buffer(
                out.join(format!("{name}.png")),
                img.as_bytes(),
                img.width,
                img.height,
                image::ExtendedColorType::Rgba8,
            )
            .unwrap();
        }
    }
    assert!(has_cel(&store, "IMAGE_STORESCREEN"));
    assert!(has_cel(&store, "IMAGE_SPEECHBUBBLE"));
    // Deluxe's store art: the plates (slot 3 lit), animated item art.
    assert!(has_cel(&store, "IMAGE_STORELEFTBUTTON"));
    assert!(
        store
            .cels
            .iter()
            .any(|c| c.sheet == "IMAGE_STORETOPBUTTON" && c.col == 1 && c.x == 193),
        "the hovered top plate uses its over cel"
    );
    assert!(has_cel(&store, "IMAGE_STORETOPHILIGHT"));
    assert!(
        store
            .cels
            .iter()
            .any(|c| c.sheet == "IMAGE_STOREBACKDROPS" && (c.x, c.y) == (489, 339) && c.size.is_none()),
        "the backdrop thumbnail, unscaled at the button"
    );
    for s in 0..8 {
        game.step_virtual(&[VtInput::StoreBuy(s)], DAY);
        let naming = matches!(&game.screen, Screen::Virtual(v)
            if matches!(v.dialog, Some(insaniquarium_sim::virtual_screen::VtDialog::NameFish(_))));
        if naming {
            let name = if s == 0 { "Bubbles".to_string() } else { format!("Fish {s}") };
            let chars: Vec<VtInput> = name.chars().map(VtInput::Char).collect();
            game.step_virtual(&chars, DAY);
            if s == 0 {
                let named = shot.save(&game, "04_name_your_fish", None);
                assert!(named.texts.iter().any(|t| t.z == 100.0), "name dialog");
            }
        }
        game.step_virtual(&[VtInput::DialogOk], DAY);
    }
    shot.save(&game, "05_store_sold", None);
    let bought = game.virtual_tank.fish.len();
    assert!(bought >= 5, "bought {bought} fish");
    assert_eq!(game.virtual_tank.fish[0].name, "Bubbles");

    // Back in the tank: pellets, the food strip's foods, time to eat.
    game.step_virtual(&[VtInput::StoreBack], DAY);
    let cells = |game: &Game| match &game.screen {
        Screen::Virtual(v) => v.feed_cells(&game.virtual_tank),
        _ => Vec::new(),
    };
    let strip = |game: &Game| matches!(&game.screen, Screen::Virtual(v) if v.feed_bar);
    assert!(cells(&game).len() > 1, "the bought fish eat more than one diet");
    game.step_virtual(&[VtInput::Bar(VtButton::Feed)], DAY);
    assert!(strip(&game), "Feed opens the strip");
    for t in 0..400 {
        let mut inputs = Vec::new();
        if t % 40 == 0 {
            inputs.push(VtInput::Click {
                x: 150 + t % 300,
                y: 200,
            });
            inputs.extend(cells(&game).into_iter().map(VtInput::Feed));
        }
        game.step_virtual(&inputs, DAY);
    }
    // A fresh food of each special kind, drawn as it enters.
    let specials: Vec<VtInput> = cells(&game)
        .into_iter()
        .filter(|&o| o > 0)
        .map(VtInput::Feed)
        .collect();
    assert!(!specials.is_empty(), "the bought fish eat special foods");
    game.step_virtual(&specials, DAY);
    let tank = shot.save(&game, "06_tank_fish", None);
    assert!(
        tank.cels
            .iter()
            .any(|c| c.sheet == "IMAGE_FOOD" && c.size == Some((17, 17))),
        "special foods"
    );
    assert!(has_cel(&tank, "IMAGE_TROPHYBAR"));
    assert!(!has_cel(&tank, "IMAGE_MENUBAR"));
    assert!(has_cel(&tank, "IMAGE_TROPHYBUTTONS"));
    assert!(has_cel(&tank, "IMAGE_PETBTNU"), "food strip cells");
    // Feed again closes the strip.
    game.step_virtual(&[VtInput::Bar(VtButton::Feed)], DAY);
    assert!(!strip(&game));

    game.step_virtual(&[VtInput::Bar(VtButton::Fish)], DAY);
    assert_eq!(view(&game), VtView::Fish);
    game.step_virtual(&[VtInput::FishSelect(1)], DAY);
    let fish = shot.save(&game, "07_fish_screen", Some((68, 81)));
    assert!(has_cel(&fish, "IMAGE_PETBUTTON"));
    // The card's preview (z 5.3, at (280, 85)) and the slot icons (z 1.1)
    // swim: their cels change as the screen ticks.
    let cols = |f: &Frame, z: f32| -> Vec<i32> {
        f.cels.iter().filter(|c| c.z == z).map(|c| c.col).collect()
    };
    let (before, slots) = (cols(&fish, 5.3), cols(&fish, 1.1));
    assert!(!before.is_empty(), "preview drawn");
    assert!(!slots.is_empty(), "slot icons drawn");
    game.step_virtual(&[], DAY);
    game.step_virtual(&[], DAY);
    let later = shot.frame(&game, Some((68, 81)));
    assert_ne!(before, cols(&later, 5.3), "preview animates");
    assert_ne!(slots, cols(&later, 1.1), "slot icons animate");
    game.step_virtual(&[VtInput::FishSell], DAY);
    shot.save(&game, "08_sell", None);
    game.step_virtual(&[VtInput::DialogOk], DAY);
    assert_eq!(game.virtual_tank.fish.len(), bought - 1);
    game.step_virtual(&[VtInput::FishSelect(0), VtInput::FishRename], DAY);
    shot.save(&game, "09_rename", None);
    game.step_virtual(&[VtInput::Char('!'), VtInput::Enter], DAY);
    assert_eq!(game.virtual_tank.fish[0].name, "Bubbles!");
    game.step_virtual(&[VtInput::FishReturn], DAY);

    // Pets: three in, back to the tank.
    game.step_virtual(&[VtInput::Bar(VtButton::Pets)], DAY);
    assert_eq!(view(&game), VtView::Pets);
    shot.save(&game, "10_pets_empty", None);
    let (cx, cy) = vt_scene::pet_slot_centre(2);
    let Screen::Virtual(v) = &game.screen else {
        unreachable!()
    };
    let click = vt_scene::button_at(v, &game.virtual_tank, cx, cy);
    assert_eq!(click, Some(VtInput::PetToggle(2)));
    let (ux, uy) = vt_scene::pet_slot_centre(1);
    let none = vt_scene::button_at(v, &game.virtual_tank, ux, uy);
    assert_eq!(none, None, "an unearned pet isn't clickable");
    game.step_virtual(
        &[
            VtInput::PetToggle(0),
            VtInput::PetToggle(2),
            VtInput::PetToggle(3),
        ],
        DAY,
    );
    let pets = shot.save(&game, "11_pets_chosen", Some((cx, cy)));
    assert!(has_cel(&pets, "IMAGE_SCL_ITCHY"));
    game.step_virtual(&[VtInput::PetsReturn], DAY);
    for _ in 0..50 {
        game.step_virtual(&[], DAY);
    }
    let tank = shot.save(&game, "12_tank_pets", None);
    assert!(has_cel(&tank, "IMAGE_STINKY"));

    // Tank Setup, pointing at the first checkbox.
    game.step_virtual(&[VtInput::Bar(VtButton::Tank)], DAY);
    assert_eq!(view(&game), VtView::Setup);
    let spot = vt_scene::setup_spot_at(400, 159);
    game.step_virtual(&[VtInput::SetupHover(spot), VtInput::SetupCheck(0)], DAY);
    let setup = shot.save(&game, "13_setup", Some((400, 159)));
    assert!(has_cel(&setup, "IMAGE_UNCHECKED") && has_cel(&setup, "IMAGE_CHECKED"));
    assert!(setup.cels.iter().any(|c| c.sheet.starts_with("IMAGE_TANKBACKDROP")));
    assert!(game.virtual_tank.settings.show_names, "applies on Return");
    game.step_virtual(&[VtInput::SetupReturn], DAY);
    assert_eq!(view(&game), VtView::Tank);
    assert!(!game.virtual_tank.settings.show_names);

    // Same state, same frame.
    let a = render(&shot.frame(&game, None), &shot.sheets);
    let b = render(&shot.frame(&game, None), &shot.sheets);
    assert_eq!(a.as_bytes(), b.as_bytes());
}
