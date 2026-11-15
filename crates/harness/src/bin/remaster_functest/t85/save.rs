//! t_85_a_main: the first-run name prompt, the player list from the main menu, saved
//! levels (CONTINUE GAME?, SAVE YOUR GAME?, autosave, save on close / focus loss) and
//! leaving a bonus round, against `game.rs` ("Players and saved levels") and
//! `players.rs` (`docs/remaster-port/players.md`).
//!
//! The level save file is the app's: here a test's "disk" is the active player's save as
//! the game's `save_events` leave it. Dialog texts are the app's (`menus.rs`
//! `users_show`, `CONTINUE_*`, `SAVE_*`); they are repeated in [`dlg`] by dialog kind.

use super::{S, before, rngs, set};
use crate::reg::{Reg, Skip};
use insaniquarium_sim::board::{Dialog, Input};
use insaniquarium_sim::game::{
    Game, MenuButton, MenuInput, MenuOut, Options, OptionsInput, SaveEvent, Screen,
};
use insaniquarium_sim::level_save::{AUTOSAVE_TICKS, LevelSave};
use insaniquarium_sim::players::{Prompt, Roster, UserDialog, UserInput};
use insaniquarium_sim::profile::Profile;
use serde_json::{Value, json};

const LIST_BUTTONS: [&str; 5] = ["Rename", "Delete", "OK", "Cancel", "Transfer Shells"];

/// `H.dlg_info` for the player dialogs: title, body text, buttons.
pub fn user_dlg(d: &UserDialog, roster: &Roster) -> Value {
    let (title, text, buttons): (String, String, Vec<&str>) = match d {
        UserDialog::List { .. } => ("WHO ARE YOU?".into(), String::new(), LIST_BUTTONS.to_vec()),
        UserDialog::Prompt {
            kind: Prompt::NewUser { .. },
            ..
        } => (
            "(Create a New User)".into(),
            "Please enter your name.".into(),
            vec!["OK", "Cancel"],
        ),
        UserDialog::Prompt {
            kind: Prompt::Rename(i),
            ..
        } => (
            "Rename".into(),
            format!("Please enter a new name for '{}'.", roster.players[*i].name),
            vec!["OK", "Cancel"],
        ),
        UserDialog::ConfirmDelete(i) => (
            "Are You Sure?".into(),
            format!(
                "This will permanently remove '{}' from the player roster!",
                roster.players[*i].name
            ),
            vec!["Yes", "No"],
        ),
        UserDialog::Transfer { .. } => (
            "TRANSFER SHELLS".into(),
            "Transfer Shells to User".into(),
            vec!["OK", "Cancel"],
        ),
        UserDialog::NotAllowed => (
            "Not Allowed".into(),
            "You need to beat the first tank before you can transfer shells.".into(),
            vec!["OK"],
        ),
    };
    json!({"title": title, "text": text, "buttons": buttons})
}

/// The remaster's `H.st` with its `dlg` entry: the player dialogs (no overlay), CONTINUE
/// GAME? and SAVE YOUR GAME? (overlay "dlg").
fn st(s: &S) -> Value {
    let mut o = s.st();
    let g = &s.g;
    if let Screen::Menu(m) = &g.screen {
        if m.continue_offer.is_some() {
            set(&mut o, "overlay", json!("dlg"));
            set(
                &mut o,
                "dlg",
                json!({"title": "CONTINUE GAME?",
                "text": "Do you want to continue your current game or restart the level?",
                "buttons": ["Continue", "Restart Level", "Cancel"]}),
            );
        } else if let Some(d) = &m.users {
            set(&mut o, "dlg", user_dlg(d, &g.roster));
        }
    }
    if g.options == Some(Options::LeaveConfirm) {
        set(
            &mut o,
            "dlg",
            json!({"title": "SAVE YOUR GAME?",
            "text": "Do you want to save your progress in this level before returning to the main menu?",
            "buttons": ["Save", "Don't save", "Cancel"]}),
        );
    }
    o
}

/// The active player's level save as the game's save events leave it.
#[derive(Default)]
struct Disk(Option<LevelSave>);

impl Disk {
    fn sync(&mut self, g: &mut Game) {
        for e in std::mem::take(&mut g.save_events) {
            self.0 = match e {
                SaveEvent::Write(s) => Some(*s),
                SaveEvent::Delete => None,
            };
        }
    }
}

/// The remaster's `H.run_menu` player: one named player "Tester" at the menu.
fn tester(p: Profile) -> S {
    let mut s = S::menu(p);
    s.g.roster.players[0].name = "Tester".into();
    s
}

/// `H.run_ph`: the unnamed placeholder "AA" on its first run, at the menu.
fn first_run() -> S {
    let mut s = S::menu(Profile::default());
    s.g.set_roster(Roster::default());
    s
}

fn user(s: &mut S, u: UserInput) {
    s.g.step_menu(&[MenuInput::User(u)]);
}

fn type_text(s: &mut S, t: &str) {
    for c in t.chars() {
        user(s, UserInput::Char(c));
    }
}

/// A level save of `tank`-`level` (that level started fresh and played a little).
fn save_of(tank: i32, level: i32) -> LevelSave {
    // No pets owned, so no pet screen in between.
    let mut s = S::menu(Profile {
        tank,
        level,
        ..Profile::default()
    });
    s.adventure();
    for _ in 0..20 {
        s.g.step_tank(&[]);
    }
    s.g.level_save().expect("a running level saves")
}

/// Main menu → Adventure with the player's save (`main._start_adventure`).
fn adventure_with(s: &mut S, disk: &mut Disk) {
    if s.g.step_menu(&[MenuInput::Press(MenuButton::Adventure)]) == MenuOut::StartAdventure {
        let (a, b) = rngs();
        s.g.start_adventure_with_save(disk.0.clone(), a, b);
    }
    disk.sync(&mut s.g);
    s.classic();
}

fn continue_case(level: (i32, i32), p: Profile, answer: Option<usize>) -> Value {
    let mut s = tester(p);
    let mut disk = Disk(Some(save_of(level.0, level.1)));
    adventure_with(&mut s, &mut disk);
    if let Some(a) = answer {
        s.g.step_menu(&[MenuInput::Continue(a)]);
        disk.sync(&mut s.g);
        s.classic();
    }
    let mut o = st(&s);
    if answer.is_some() {
        set(&mut o, "save", json!(disk.0.is_some()));
    }
    o
}

/// Adventure at 1-1 from the menu (a level the game can save).
fn in_level() -> S {
    let mut s = tester(Profile::default());
    s.adventure();
    s
}

fn bonus_round(tank: i32) -> S {
    let mut p = before(tank, 5);
    p.finish_level(tank, 5);
    let mut s = tester(p);
    s.adventure();
    s
}

pub fn register(r: &mut Reg) {
    // ---- first run and the player list
    r.run(3663, || {
        let s = first_run();
        let mut o = st(&s);
        set(&mut o, "asked", json!(s.g.asked_name));
        o
    });
    r.run(3664, || {
        let mut s = first_run();
        type_text(&mut s, "Zed");
        user(&mut s, UserInput::Button(0));
        let mut o = st(&s);
        set(&mut o, "active", json!(s.g.roster.active_name()));
        set(&mut o, "placeholder", json!(s.g.roster.placeholder));
        set(&mut o, "profiles", json!(s.g.roster.players.len()));
        o
    });
    r.run(3665, || {
        let mut s = first_run();
        user(&mut s, UserInput::Button(0));
        let mut o = st(&s);
        set(&mut o, "active", json!(s.g.roster.active_name()));
        set(&mut o, "placeholder", json!(s.g.roster.placeholder));
        o
    });
    r.run(3666, || {
        let mut s = first_run();
        user(&mut s, UserInput::Button(1));
        let mut o = st(&s);
        user(&mut s, UserInput::Button(3));
        set(&mut o, "after_cancel", st(&s));
        let rebuilt = matches!(&s.g.screen, Screen::Menu(m) if m.users.is_none());
        set(&mut o, "menu_rebuilt", json!(rebuilt));
        o
    });
    r.run(3672, || {
        let mut s = tester(Profile::default());
        s.g.step_menu(&[MenuInput::SwitchUser]);
        let a = st(&s);
        user(&mut s, UserInput::Button(3));
        let rebuilt = matches!(&s.g.screen, Screen::Menu(m) if m.users.is_none());
        json!([a, st(&s), rebuilt])
    });
    r.run(3673, || {
        let mut s = tester(Profile::default());
        s.g.step_menu(&[MenuInput::SwitchUser]);
        user(&mut s, UserInput::Button(2));
        json!([st(&s), s.g.roster.active_name()])
    });

    // ---- saved game
    r.run(3691, || continue_case((1, 1), Profile::default(), None));
    // "money" and "tick" are set by hand on the remaster's board dictionary; our save is
    // the level's start plus its inputs, so a hand edit isn't part of it (players.md §2.3).
    r.partial(3692, || {
        let mut s = in_level();
        for _ in 0..50 {
            s.g.step_tank(&[]);
        }
        let mut disk = Disk::default();
        s.g.options_input(OptionsInput::Open);
        s.g.options_input(OptionsInput::BackToMainMenu);
        s.g.options_input(OptionsInput::Leave);
        disk.sync(&mut s.g);
        adventure_with(&mut s, &mut disk);
        s.g.step_menu(&[MenuInput::Continue(0)]);
        disk.sync(&mut s.g);
        s.classic();
        let mut o = st(&s);
        set(
            &mut o,
            "new_view",
            json!(matches!(s.g.screen, Screen::Tank(_))),
        );
        set(&mut o, "save_kept", json!(disk.0.is_some()));
        o
    });
    r.run(3693, || continue_case((1, 1), Profile::default(), Some(1)));
    r.run(3694, || continue_case((1, 1), Profile::default(), Some(2)));
    r.run(3695, || {
        let mut s = tester(Profile::default());
        let mut disk = Disk(Some(save_of(1, 4)));
        adventure_with(&mut s, &mut disk);
        let mut o = st(&s);
        set(&mut o, "save", json!(disk.0.is_some()));
        o
    });
    r.run(3696, || {
        let mut p = before(5, 1);
        p.finish_level(5, 1);
        continue_case((2, 2), p, None)
    });

    // ---- in-game menu
    r.run(3775, || {
        let mut s = in_level();
        s.g.options_input(OptionsInput::Open);
        s.g.options_input(OptionsInput::BackToMainMenu);
        st(&s)
    });
    // "money" is set by hand on the remaster's board (see T3692).
    r.partial(3776, || {
        let mut s = in_level();
        let mut disk = Disk::default();
        s.g.options_input(OptionsInput::Open);
        s.g.options_input(OptionsInput::BackToMainMenu);
        s.g.options_input(OptionsInput::Leave);
        disk.sync(&mut s.g);
        let level = disk.0.as_ref().map(|x| format!("{}-{}", x.tank, x.level));
        json!({"state": st(&s), "saved": disk.0.is_some(), "level": level})
    });
    r.run(3777, || {
        let mut s = in_level();
        let mut disk = Disk(s.g.level_save());
        let had = disk.0.is_some();
        s.g.options_input(OptionsInput::Open);
        s.g.options_input(OptionsInput::BackToMainMenu);
        s.g.options_input(OptionsInput::DontSave);
        disk.sync(&mut s.g);
        json!({"state": st(&s), "had_save": had, "saved": disk.0.is_some()})
    });
    r.run(3778, || {
        let mut s = in_level();
        s.g.options_input(OptionsInput::Open);
        s.g.options_input(OptionsInput::BackToMainMenu);
        s.g.options_input(OptionsInput::Cancel);
        st(&s)
    });
    r.run(3780, || {
        let mut s = bonus_round(1);
        let mut disk = Disk::default();
        s.g.options_input(OptionsInput::Open);
        s.g.options_input(OptionsInput::BackToMainMenu);
        disk.sync(&mut s.g);
        let mut o = st(&s);
        set(&mut o, "saved", json!(disk.0.is_some()));
        o
    });

    // ---- t_80a: what can be saved
    // "mode_blank" / "challenge": we have Adventure only. "empty": no board (the menu).
    r.partial(3099, || {
        let mut s = tester(Profile {
            tank: 3,
            level: 2,
            ..Profile::default()
        });
        s.adventure();
        let running = s.g.can_save();
        s.board().level_complete = true;
        let won = s.g.can_save();
        s.board().level_complete = false;
        s.board().dialog = Some(Dialog::GameOver);
        let over = s.g.can_save();
        let bonus = bonus_round(1).g.can_save();
        let empty = tester(Profile::default()).g.can_save();
        json!({"running": running, "won": won, "over": over, "bonus": bonus, "empty": empty})
    });
    r.skip(
        3100,
        Skip::NoEquivalent,
        "the view's snapshot dictionary and its effect clearing; our save is the level's start \
         plus its inputs (level_save.rs), checked by T2799-T2801 and T3692",
    );
    r.skip(
        3101,
        Skip::RemasterOnly,
        "rescaling a 640-wide snapshot into the remaster's wide (853) view (C42)",
    );

    // ---- autosave and saving on close / focus loss
    r.run(3786, || {
        let mut s = tester(before(1, 2));
        s.adventure_no_pets();
        let mut disk = Disk::default();
        // 30 s of unpaused play: the count restarts under 1-2's alien warning, so run
        // until one tick is left (the remaster drives its timer without the board).
        for _ in 0..20_000 {
            if s.g.autosave_ticks + 1 >= AUTOSAVE_TICKS {
                break;
            }
            // Its dialog waits for a click; the fish are fed now and then.
            let b = s.board();
            let inputs: &[Input] = if b.dialog.is_some() {
                &[Input::DismissDialog]
            } else if b.level_ticks % 40 == 0 {
                &[Input::Click { x: 300, y: 250 }]
            } else {
                &[]
            };
            s.g.step_tank(inputs);
            disk.sync(&mut s.g);
            if disk.0.is_some() {
                break;
            }
        }
        disk.sync(&mut s.g);
        let early = disk.0.is_some();
        s.g.step_tank(&[]);
        disk.sync(&mut s.g);
        let level = disk.0.as_ref().map(|x| format!("{}-{}", x.tank, x.level));
        json!({"before_30s": early, "at_30s": disk.0.is_some(),
            "timer": s.g.autosave_ticks as f64 * 0.028, "level": level})
    });
    // "running" (5 s) isn't a whole number of 28 ms ticks: our timer counts ticks.
    // "timetrial": no Time Trial mode.
    r.partial(3787, || {
        let secs = |g: &Game| g.autosave_ticks as f64 * 0.028;
        let mut s = tester(Profile::default());
        s.g.autosave_ticks = 428; // 12 s
        s.g.step_menu(&[]);
        let menu = secs(&s.g);
        s.adventure();
        let mut disk = Disk::default();
        for _ in 0..178 {
            s.g.step_tank(&[]);
        }
        s.g.step_tank(&[Input::SetPaused(true)]);
        for _ in 0..178 {
            s.g.step_tank(&[]);
        }
        let paused = secs(&s.g);
        s.g.step_tank(&[Input::SetPaused(false)]);
        for _ in 0..178 {
            s.g.step_tank(&[]);
        }
        // A board dialog (the remaster's `_soon` notice is a dialog over the level).
        s.board().dialog = Some(insaniquarium_sim::board::Dialog::AlienWarning);
        for _ in 0..178 {
            s.g.step_tank(&[]);
        }
        let dialog = secs(&s.g);
        disk.sync(&mut s.g);
        json!({"menu": menu, "paused": paused, "dialog": dialog, "saved": disk.0.is_some()})
    });
    // Closing the window, the app pausing or losing focus: the app saves `level_save()`
    // at once (bin/openinsaniquarium.rs `save_now`); the sim answers what it would save.
    for n in 3788..=3790 {
        r.run(n, || {
            let s = in_level();
            json!({"saved": s.g.level_save().is_some()})
        });
    }
    r.run(3791, || {
        let s = tester(Profile::default());
        let a = s.g.level_save().is_some();
        let s = bonus_round(2);
        json!([a, s.g.level_save().is_some()])
    });
}
