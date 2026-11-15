//! Saving and resuming a level in progress, and the player dialogs from
//! the menu (remaster port, `docs/remaster-port/players.md`).

use insaniquarium_sim::board::Input;
use insaniquarium_sim::game::{
    Game, MenuButton, MenuInput, MenuOut, PlayerEvent, SaveEvent, Screen,
};
use insaniquarium_sim::level_save::{AUTOSAVE_TICKS, LevelSave, digest};
use insaniquarium_sim::pet_screen::PetInput;
use insaniquarium_sim::players::{Roster, UserDialog, UserInput};
use insaniquarium_sim::profile::Profile;
use insaniquarium_sim::shop::Slot;
use sexy_core::rand::MtRand;

/// A profile about to play `tank`-`level`, every earlier level won.
fn profile_at(tank: i32, level: i32) -> Profile {
    let mut p = Profile::default();
    while (p.tank, p.level) < (tank, level) {
        if p.is_bonus_round() {
            p.advance();
        } else {
            let (t, l) = (p.tank, p.level);
            p.finish_level(t, l);
        }
    }
    p
}

/// Into the level (through the pet screen when it's up).
fn enter(g: &mut Game) {
    if let Screen::Pets(_) = g.screen {
        g.step_pets(&[PetInput::Continue]);
        g.step_pets(&[PetInput::ConfirmYes]);
    }
    assert!(g.board().is_some(), "in a level");
}

/// A deterministic stream of player inputs: clicks all over the tank
/// (food, coins, aliens), shop buys, the odd dialog dismissal.
fn inputs(r: &mut MtRand) -> Vec<Input> {
    match r.next_range(10) {
        0..=2 => vec![Input::Click {
            x: 40 + r.next_range(560) as i32,
            y: 90 + r.next_range(360) as i32,
        }],
        3 => vec![Input::Buy(Slot::ALL[r.next_range(5) as usize])],
        4 if r.next_range(20) == 0 => vec![Input::DismissDialog],
        _ => Vec::new(),
    }
}

fn state(g: &Game) -> (String, u64) {
    let b = g.board().expect("still in the level");
    (format!("{b:?}"), digest(b))
}

/// T2799–T2801: a level played for `n` ticks survives save and load
/// unchanged (through the file text) and plays on identically.
fn round_trip(tank: i32, level: i32, n: u32, m: u32) {
    let mut g = Game::new(profile_at(tank, level), MtRand::new(11), MtRand::new(12));
    enter(&mut g);
    let mut r = MtRand::new(tank as u32 * 10 + level as u32);
    for _ in 0..n {
        let i = inputs(&mut r);
        g.step_tank(&i);
        if g.board()
            .is_none_or(|b| b.dialog == Some(insaniquarium_sim::board::Dialog::GameOver))
        {
            panic!("{tank}-{level} ended early");
        }
    }
    let save = g.level_save().expect("a running level saves");
    let text = save.to_text();
    let loaded = LevelSave::parse(&text).expect("the save reads back");
    assert_eq!(loaded, save);
    let mut h = Game::menu(profile_at(tank, level));
    assert!(h.resume_level(&loaded), "{tank}-{level}: digest matches");
    assert_eq!(state(&h), state(&g), "{tank}-{level}: same after load");
    assert_eq!(h.board().unwrap().rng, g.board().unwrap().rng);
    assert_eq!(h.board().unwrap().global_rng, g.board().unwrap().global_rng);
    assert_eq!(h.music, g.music);
    for _ in 0..m {
        let i = inputs(&mut r);
        g.step_tank(&i);
        h.step_tank(&i);
    }
    match (g.board(), h.board()) {
        (Some(_), Some(_)) => {
            assert_eq!(state(&h), state(&g), "{tank}-{level}: same after {m} more")
        }
        _ => assert_eq!(format!("{:?}", g.screen), format!("{:?}", h.screen)),
    }
    // Saving the loaded game again gives the same file.
    if let (Some(a), Some(b)) = (g.level_save(), h.level_save()) {
        assert_eq!(a.to_text(), b.to_text());
    }
}

#[test]
fn round_trip_1_1() {
    round_trip(1, 1, 400, 300);
}

#[test]
fn round_trip_2_3() {
    round_trip(2, 3, 2000, 1500);
}

#[test]
fn round_trip_4_5() {
    round_trip(4, 5, 1500, 1500);
}

#[test]
fn round_trip_final_battle() {
    round_trip(5, 1, 800, 800);
}

#[test]
fn a_tampered_save_is_noticed() {
    let mut g = Game::new(Profile::default(), MtRand::new(1), MtRand::new(2));
    for _ in 0..50 {
        g.step_tank(&[]);
    }
    let mut save = g.level_save().unwrap();
    save.digest ^= 1;
    let mut h = Game::menu(Profile::default());
    assert!(!h.resume_level(&save));
    assert!(h.board().is_some(), "still continues");
}

#[test]
fn autosave_after_30_seconds_of_unpaused_play() {
    // T3786, T3787.
    let mut g = Game::new(Profile::default(), MtRand::new(1), MtRand::new(2));
    g.step_tank(&[Input::SetPaused(true)]);
    for _ in 0..AUTOSAVE_TICKS + 5 {
        g.step_tank(&[]);
    }
    assert!(g.save_events.is_empty(), "nothing while paused");
    g.step_tank(&[Input::SetPaused(false)]);
    for t in 0..AUTOSAVE_TICKS - 2 {
        // Keep the guppies fed (and the board free of dialogs).
        let feed = [Input::Click { x: 300, y: 250 }];
        g.step_tank(if t % 60 == 0 { &feed } else { &[] });
    }
    let b = g.board().unwrap();
    assert!(g.save_events.is_empty(), "not before 30 s");
    assert!(b.dialog.is_none() && !b.focus_paused, "{:?}", b.dialog);
    for _ in 0..3 {
        g.step_tank(&[]);
    }
    assert!(matches!(g.save_events.as_slice(), [SaveEvent::Write(_)]));
}

#[test]
fn winning_or_losing_deletes_the_save() {
    let mut g = Game::new(Profile::default(), MtRand::new(1), MtRand::new(2));
    let Screen::Tank(b) = &mut g.screen else {
        unreachable!()
    };
    b.money = 1000;
    b.egg_count = 3;
    b.shop.reveal(Slot::EggPiece, false);
    g.step_tank(&[Input::Buy(Slot::EggPiece)]);
    assert_eq!(g.save_events, [SaveEvent::Delete]);
    assert!(!g.can_save(), "won");

    let mut g = Game::new(profile_at(1, 2), MtRand::new(1), MtRand::new(2));
    if let Screen::Tank(b) = &mut g.screen {
        b.guppies.clear();
    }
    g.step_tank(&[]);
    assert_eq!(g.save_events, [SaveEvent::Delete]);
    assert!(!g.can_save() && g.level_save().is_none(), "lost");
}

fn saved_game(tank: i32, level: i32) -> LevelSave {
    let mut g = Game::new(profile_at(tank, level), MtRand::new(5), MtRand::new(6));
    enter(&mut g);
    for _ in 0..30 {
        g.step_tank(&[]);
    }
    g.level_save().unwrap()
}

#[test]
fn adventure_with_a_save_offers_to_continue() {
    // T3691–T3696.
    let save = saved_game(1, 1);
    let mut g = Game::menu(Profile::default());
    assert_eq!(
        g.step_menu(&[MenuInput::Press(MenuButton::Adventure)]),
        MenuOut::StartAdventure
    );
    g.start_adventure_with_save(Some(save.clone()), MtRand::new(1), MtRand::new(2));
    assert!(matches!(&g.screen, Screen::Menu(m) if m.continue_offer.is_some()));
    // Cancel stays on the menu and keeps the save.
    g.step_menu(&[MenuInput::Continue(2)]);
    assert!(matches!(&g.screen, Screen::Menu(m) if m.continue_offer.is_none()));
    assert!(g.save_events.is_empty());
    // Continue resumes with the saved tank contents.
    g.start_adventure_with_save(Some(save.clone()), MtRand::new(1), MtRand::new(2));
    g.step_menu(&[MenuInput::Continue(0)]);
    let b = g.board().expect("resumed");
    assert_eq!((b.tick, digest(b)), (save.log.steps, save.digest));
    // Restart deletes the save and starts the level fresh.
    let mut g = Game::menu(Profile::default());
    g.start_adventure_with_save(Some(save.clone()), MtRand::new(1), MtRand::new(2));
    g.step_menu(&[MenuInput::Continue(1)]);
    assert_eq!(g.save_events, [SaveEvent::Delete]);
    assert_eq!(
        g.board().map(|b| (b.tank, b.level, b.tick)),
        Some((1, 1, 0))
    );
    // A save of another level is discarded.
    let mut g = Game::menu(profile_at(1, 2));
    g.start_adventure_with_save(Some(save.clone()), MtRand::new(1), MtRand::new(2));
    assert_eq!(g.save_events, [SaveEvent::Delete]);
    assert_eq!(g.board().map(|b| (b.tank, b.level)), Some((1, 2)));
    // After beating the game, any level's save is offered.
    let mut p = profile_at(1, 2);
    p.completed = true;
    let mut g = Game::menu(p);
    g.start_adventure_with_save(Some(save), MtRand::new(1), MtRand::new(2));
    assert!(matches!(&g.screen, Screen::Menu(m) if m.continue_offer.is_some()));
    g.step_menu(&[MenuInput::Continue(0)]);
    assert_eq!(g.board().map(|b| (b.tank, b.level)), Some((1, 1)));
    assert_eq!((g.profile.tank, g.profile.level), (1, 1));
}

#[test]
fn first_run_asks_for_a_name_once() {
    // T3663–T3666.
    let mut g = Game::title(Profile::default());
    g.set_roster(Roster::default());
    assert!(
        matches!(g.screen, Screen::Title { .. }),
        "not over the title"
    );
    for _ in 0..50 {
        g.step_menu(&[MenuInput::Click]);
    }
    let Screen::Menu(m) = &g.screen else {
        panic!("menu")
    };
    assert_eq!(m.users, Some(UserDialog::first_run()));
    for c in "Zed".chars() {
        g.step_menu(&[MenuInput::User(UserInput::Char(c))]);
    }
    g.step_menu(&[MenuInput::User(UserInput::Enter)]);
    assert!(matches!(&g.screen, Screen::Menu(m) if m.users.is_none()));
    assert_eq!(g.roster.active_name(), "Zed");
    assert!(!g.roster.placeholder);

    // An empty name creates nothing and isn't asked again.
    let mut g = Game::menu(Profile::default());
    g.set_roster(Roster::default());
    g.step_menu(&[MenuInput::User(UserInput::Enter)]);
    assert!(matches!(&g.screen, Screen::Menu(m) if m.users.is_none()));
    assert!(g.roster.placeholder);
    g.step_menu(&[MenuInput::Press(MenuButton::Options)]);
    g.options = None;
    assert!(matches!(&g.screen, Screen::Menu(m) if m.users.is_none()));

    // Cancel opens the player list.
    let mut g = Game::menu(Profile::default());
    g.set_roster(Roster::default());
    g.step_menu(&[MenuInput::User(UserInput::Escape)]);
    assert!(
        matches!(&g.screen, Screen::Menu(m) if matches!(m.users, Some(UserDialog::List { .. })))
    );
    // The dialog covers the menu's buttons.
    assert_eq!(
        g.step_menu(&[MenuInput::Press(MenuButton::Adventure)]),
        MenuOut::Stay
    );
}

#[test]
fn switching_players_swaps_their_progress() {
    // T3672, T3673, T4206: the bubble's link opens the list.
    let mut r = Roster::default();
    r.create("Ann");
    r.create("Bob");
    r.players[1].profile = profile_at(3, 2);
    r.select("Ann");
    let mut g = Game::menu(Profile::default());
    g.set_roster(r);
    g.profile.shells = 999;
    g.step_menu(&[MenuInput::SwitchUser]);
    // OK with the current player keeps it.
    g.step_menu(&[MenuInput::User(UserInput::Button(2))]);
    assert_eq!(g.roster.active_name(), "Ann");
    assert!(g.player_events.is_empty());
    g.step_menu(&[MenuInput::SwitchUser]);
    g.step_menu(&[
        MenuInput::User(UserInput::Row(2)),
        MenuInput::User(UserInput::Button(2)),
    ]);
    assert_eq!(g.roster.active_name(), "Bob");
    assert_eq!((g.profile.tank, g.profile.level), (3, 2));
    assert_eq!(g.player_events, [PlayerEvent::Switched { from: 1, to: 2 }]);
    assert_eq!(
        g.roster_synced().players[0].profile.shells,
        999,
        "Ann's kept"
    );
    // Delete Ann from the list.
    g.step_menu(&[MenuInput::SwitchUser]);
    g.step_menu(&[
        MenuInput::User(UserInput::Row(1)),
        MenuInput::User(UserInput::Button(1)),
        MenuInput::User(UserInput::Button(0)),
    ]);
    assert_eq!(g.roster.players.len(), 1);
    assert_eq!(g.player_events[1], PlayerEvent::Deleted(1));
}
