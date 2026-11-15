//! The player dialogs, the welcome bubble and the three-button dialogs
//! draw (skipped without the game data). `OI_DUMP_PLAYERS=<dir>` saves
//! each as a PNG.

use insaniquarium_app::assets::GameImages;
use insaniquarium_app::menus::{
    self, Btn, CONTINUE_BODY, CONTINUE_HEADER, CONTINUE_LABELS, Layer, MenuArt, UsersShow,
};
use insaniquarium_sim::players::{Roster, UserDialog, UserInput};
use sexy_core::data_dir::test_data_dir;
use sexy_core::resources::Manifest;

#[test]
fn player_dialogs_draw() {
    let Some(data) = test_data_dir() else { return };
    let src = std::fs::read_to_string(data.join("properties/resources.xml")).unwrap();
    let images = GameImages::load(&data, &Manifest::parse(&src).unwrap()).unwrap();
    let mut art = MenuArt::load(&data);
    let dump = std::env::var_os("OI_DUMP_PLAYERS").map(std::path::PathBuf::from);
    let mut draw = |name: &str, l: &Layer| {
        let (img, at) = art.layer(&images, l).expect(name);
        if let Some(d) = &dump {
            let _ = std::fs::create_dir_all(d);
            insaniquarium_app::framediff::save_png(&img, &d.join(format!("{name}.png"))).unwrap();
        }
        (img.as_bytes().to_vec(), at)
    };
    let mut r = Roster::default();
    for n in ["Ann", "Bob", "Cid"] {
        r.create(n);
    }
    r.select("Ann");
    r.players[0].profile.tank = 2;
    let shows = |d: &UserDialog, r: &Roster| match menus::users_show(d, r) {
        UsersShow::Panel(v) => Layer::Users(v),
        UsersShow::Simple {
            header,
            body,
            labels,
        } => Layer::VtDialog {
            header,
            body,
            labels,
            hot: None,
            frame: None,
        },
    };
    let list = UserDialog::list(&r);
    let (a, at) = draw("list", &shows(&list, &r));
    assert_eq!(at, (130, 82), "centred");
    let (b, _) = draw("list_create_row", &shows(&UserDialog::List { selected: 0 }, &r));
    assert_ne!(a, b, "selection and greyed buttons");
    let mut d = UserDialog::List { selected: 0 };
    d.step(&mut r, UserInput::Button(2), &mut Vec::new());
    for c in "Dee".chars() {
        d.step(&mut r, UserInput::Char(c), &mut Vec::new());
    }
    draw("prompt", &shows(&d, &r));
    draw("confirm_delete", &shows(&UserDialog::ConfirmDelete(1), &r));
    let mut t = UserDialog::list(&r);
    t.step(&mut r, UserInput::Button(4), &mut Vec::new());
    t.step(&mut r, UserInput::Row(1), &mut Vec::new());
    t.step(&mut r, UserInput::Char('5'), &mut Vec::new());
    draw("transfer", &shows(&t, &r));
    draw("not_allowed", &shows(&UserDialog::NotAllowed, &r));
    let (w0, _) = draw(
        "welcome",
        &Layer::Welcome {
            name: "Ann".into(),
            link: Btn::Up,
        },
    );
    let (w1, _) = draw(
        "welcome_hover",
        &Layer::Welcome {
            name: "Ann".into(),
            link: Btn::Over,
        },
    );
    assert_ne!(w0, w1, "the link lights up");
    draw(
        "continue",
        &Layer::ThreeButton {
            header: CONTINUE_HEADER.into(),
            body: CONTINUE_BODY.into(),
            labels: CONTINUE_LABELS.map(String::from),
            hot: None,
        },
    );
    let r3 = art.three_button_screen_rects(&images, CONTINUE_BODY).unwrap();
    assert!(r3[0].0 + r3[0].2 <= r3[1].0 && r3[1].0 + r3[1].2 <= r3[2].0);
}
