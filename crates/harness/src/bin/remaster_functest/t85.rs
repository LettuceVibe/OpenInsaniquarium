//! Remaster modules t_85*: the root scene's screen flow (t_85_a_main), the options
//! menus (t_85_b_options) and the remaster's widget kit (t_85_c_uikit).
//!
//! Our counterpart for the flow is `insaniquarium_sim::game::Game`. Remaster screen
//! names (its script file names) are mapped onto our `Screen` variants:
//! title_screen = Title, main_menu = Menu, native_view = Tank and BonusRound,
//! pet_select = Pets, hatch_screen = Hatch, bonus_results = Bonus,
//! ending_screen = Ending, virtual_view = Virtual. Overlays: options_menu = the Options
//! dialog opened from the menu, game_options = the tank's Options dialog, dlg = any
//! modal dialog (board dialogs, Leave Game?, Stop the insanity?).
//! The remaster's "6-x" stages (its own tank 5) are RemasterOnly; its 5-1 is our 5-1.

mod save;

use crate::reg::{Reg, Skip};
use insaniquarium_sim::board::{Board, DIALOG_BUTTON_DELAY, Dialog, Input};
use insaniquarium_sim::bonus::{BonusInput, bonus_price};
use insaniquarium_sim::game::{
    Game, HatchInput, MenuButton, MenuInput, MenuOut, Notice, Options, OptionsInput, SaveEvent,
    Screen, StoreDialog,
};
use insaniquarium_sim::level_save::LevelLog;
use insaniquarium_sim::pet_screen::PetInput;
use insaniquarium_sim::profile::{PET_COUNT, PRESTO, Profile, ticks_to_seconds};
use insaniquarium_sim::shop::Slot;
use insaniquarium_sim::virtual_screen::{VtButton, VtInput};
use serde_json::{Map, Value, json};
use sexy_core::rand::MtRand;

/// Remaster pet keys by our profile pet id (the id tables of both games agree).
const PET_KEYS: [&str; PET_COUNT] = [
    "stinky",
    "niko",
    "itchy",
    "prego",
    "zorf",
    "clyde",
    "vert",
    "rufus",
    "meryl",
    "wadsworth",
    "seymour",
    "shrapnel",
    "gumbo",
    "blip",
    "rhubarb",
    "nimbus",
    "amp",
    "gash",
    "angie",
    "presto",
    "brinkley",
    "nostradamus",
    "stanley",
    "walter",
    "momo",
    "iris",
    "taro",
    "riff",
    "puck",
];

/// Local day for the Virtual Tank (fixed: no wall clock).
const VT_DAY: i64 = 20_000;

fn pet_key(id: i32) -> &'static str {
    usize::try_from(id)
        .ok()
        .and_then(|i| PET_KEYS.get(i))
        .copied()
        .unwrap_or("")
}

fn keys(flags: &[bool; PET_COUNT]) -> Value {
    json!(
        (0..PET_COUNT)
            .filter(|&i| flags[i])
            .map(|i| PET_KEYS[i])
            .collect::<Vec<_>>()
    )
}

fn rngs() -> (MtRand, MtRand) {
    (MtRand::new(1), MtRand::new(2))
}

/// A profile that has played everything before `tank`-`level` (the remaster's `p_before`;
/// `before(1, 3)` is its `p_pets`). Like the remaster's, it starts as a new player
/// (200 shells, `players::new_profile`) and plays tank 4's bonus round.
fn before(tank: i32, level: i32) -> Profile {
    let mut p = insaniquarium_sim::players::new_profile();
    // remaster: tank 6 is played before the final battle.
    let order = insaniquarium_sim::profile::play_order;
    while order(p.tank, p.level) < order(tank, level) {
        if p.is_bonus_round() {
            p.finish_bonus_round(0, true);
        } else {
            let (t, l) = (p.tank, p.level);
            p.finish_level_rules(t, l, true);
        }
    }
    p
}

/// The profile's next level as the remaster names it: our level 6 (the bonus round
/// is next) is its "t-5" with `pending_bonus` = t.
fn level_now(p: &Profile) -> (String, i32) {
    if p.is_bonus_round() {
        (format!("{}-5", p.tank), p.tank)
    } else {
        (format!("{}-{}", p.tank, p.level), 0)
    }
}

fn screen_name(s: &Screen) -> &'static str {
    match s {
        Screen::Title { .. } => "title_screen",
        Screen::Menu(_) => "main_menu",
        Screen::Tank(_) | Screen::BonusRound(_) => "native_view",
        Screen::Pets(_) => "pet_select",
        Screen::Hatch(_) => "hatch_screen",
        Screen::Bonus(_) => "bonus_results",
        Screen::Ending(_) => "ending_screen",
        Screen::Virtual(_) => "virtual_view",
        Screen::PreviewEnd => "preview_end",
        Screen::Story(_) => "story_screen",
        // The remaster's empty `Control` behind its final-battle dialogs.
        Screen::Notice(_) => "blank",
    }
}

/// `H.dlg_info` for the final battle's dialogs and the main-menu store. The texts are
/// the app's (`menus.rs` `notice_text`, `store_text`), repeated here by dialog kind.
fn sim_dlg(g: &Game) -> Option<Value> {
    match &g.screen {
        Screen::Notice(Notice::Congratulations { saved, total }) => Some(json!({
            "title": "CONGRATULATIONS!",
            "text": format!("You saved {saved} of {total} pets and earned 5000 shells.\nPresto the Tadpole is now unlocked."),
            "buttons": ["Main menu"]})),
        Screen::Notice(Notice::PetsDevoured { hp_left }) => Some(json!({
            "title": "THE PETS WERE DEVOURED!",
            "text": format!("Cyrax had {hp_left} hit points left."),
            "buttons": ["Try again", "Main menu"]})),
        Screen::Menu(m) => {
            let d = m.store?;
            let n = g.profile.bonus_purchases;
            Some(match d {
                StoreDialog::Offer => json!({"title": "BONUS PET STORE",
                    "text": format!("{}\r\nPrice: {} shells\r\nYou have: {} shells",
                        STORE_NAMES[n as usize], bonus_price(n), g.profile.shells),
                    "buttons": ["Buy", "Close"]}),
                StoreDialog::NotEnough => json!({"title": "BONUS PET STORE",
                    "text": "Not enough shells.", "buttons": ["Close"]}),
                StoreDialog::SoldOut => json!({"title": "BONUS PET STORE",
                    "text": "You have bought everything the store offers.", "buttons": ["Close"]}),
            })
        }
        _ => None,
    }
}

/// The store's offers in order (`bonus::Offer::for_purchase` 0..6), as the app names them.
const STORE_NAMES: [&str; 6] = [
    "Brinkley",
    "Nostradamus",
    "Stanley",
    "Walter",
    "4 Pet Limit",
    "7 Pet Virtual Tank Limit",
];

/// The game plus what the remaster's root scene remembers about the running level.
struct S {
    g: Game,
    /// The last level started directly (the remaster's `m._level`).
    label: String,
}

impl S {
    fn new(mut g: Game) -> S {
        g.rules = crate::reg::RULES;
        let mut s = S {
            g,
            label: String::new(),
        };
        s.classic();
        s
    }

    fn menu(p: Profile) -> S {
        S::new(Game::menu(p))
    }

    fn classic(&mut self) {
        match &mut self.g.screen {
            Screen::Tank(b) => b.rules = crate::reg::RULES,
            Screen::Virtual(v) => v.board.rules = crate::reg::RULES,
            _ => {}
        }
    }

    /// Main menu → Adventure.
    fn adventure(&mut self) {
        if self.g.step_menu(&[MenuInput::Press(MenuButton::Adventure)]) == MenuOut::StartAdventure {
            let (a, b) = rngs();
            self.g.start_adventure(a, b);
        }
        self.classic();
    }

    /// Main menu → Adventure, starting the level with no pets: past the pet screen (the
    /// remaster rules open it with any pet earned) with Continue pressed twice (the
    /// warning, then start anyway). The remaster tests' `_play(level, [])`.
    fn adventure_no_pets(&mut self) {
        self.adventure();
        for _ in 0..2 {
            if matches!(self.g.screen, Screen::Pets(_)) {
                self.pets(PetInput::Continue);
            }
        }
    }

    /// The remaster's `_play(level, pets)`: start that level directly with those pets.
    fn play(&mut self, tank: i32, level: i32, pets: &[i32]) {
        let (a, b) = rngs();
        let mut board = Board::start_level_with(crate::reg::RULES, a, b, tank, level, pets);
        board.rules = crate::reg::RULES;
        board.owned = self.g.profile.pets;
        board.times_beaten = self.g.profile.times_beaten;
        self.g.options = None;
        self.g.screen = Screen::Tank(Box::new(board));
        self.g.running_pets = pets.to_vec();
        self.g.music.tank(tank, false);
        self.label = format!("{tank}-{level}");
    }

    fn board(&mut self) -> &mut Board {
        match &mut self.g.screen {
            Screen::Tank(b) => b,
            _ => panic!("not in a tank"),
        }
    }

    fn pets(&mut self, i: PetInput) {
        self.g.step_pets(&[i]);
        self.classic();
    }

    /// Win the running level: the last egg piece (the final battle: its egg).
    fn win(&mut self) {
        let b = self.board();
        if b.tank != 5 {
            b.money = 100_000;
            b.egg_count = 3;
        }
        b.shop.reveal(Slot::EggPiece, false);
        self.g.step_tank(&[Input::Buy(Slot::EggPiece)]);
        self.classic();
    }

    /// Lose the running level: every fish and pet gone, then GAME OVER's button.
    fn lose(&mut self) {
        if self.board().tank == 5 {
            // As our final-battle tests do: let the boss arrive first.
            for _ in 0..300 {
                self.g.step_tank(&[]);
            }
        }
        let b = self.board();
        b.guppies.clear();
        b.pets.clear();
        b.fish_pets.clear();
        b.t6w.pets.clear();
        self.g.step_tank(&[]);
        for _ in 0..DIALOG_BUTTON_DELAY {
            self.g.step_tank(&[]);
        }
        self.g.step_tank(&[Input::DismissDialog]);
        self.classic();
    }

    /// Wait for the hatch screen's Continue, then press it.
    fn hatch_through(&mut self) {
        for _ in 0..100_000 {
            match &self.g.screen {
                Screen::Hatch(h) if h.hatch.can_continue() => {
                    self.g.step_hatch(&[HatchInput::Continue]);
                    break;
                }
                Screen::Hatch(_) => {
                    self.g.step_hatch(&[]);
                }
                _ => break,
            }
        }
        self.classic();
    }

    fn play_obs(&self) -> Option<Value> {
        let g = &self.g;
        match &g.screen {
            Screen::Tank(b) => {
                // The pets the running level started with (`v.selected_pets`).
                let pets = g.running_pets.clone();
                Some(
                    json!({"level": format!("{}-{}", b.tank, b.level), "mode": "adventure",
                    "paused": g.options.is_some() || b.focus_paused, "pets": pets, "stage": b.level, "tank": b.tank}),
                )
            }
            Screen::BonusRound(r) => Some(
                json!({"level": self.label, "mode": "adventure", "paused": g.options.is_some(),
                "pets": Vec::<i32>::new(), "stage": g.profile.level, "tank": r.round.tank}),
            ),
            _ => None,
        }
    }

    /// The remaster's `H.st`: screen, overlay and the running level (no dialog text).
    fn st(&self) -> Value {
        let g = &self.g;
        let overlay = match (g.options, &g.screen) {
            (Some(Options::FromMenu), _) => "options_menu",
            (Some(Options::Open), _) => "game_options",
            (Some(Options::LeaveConfirm), _) => "dlg",
            (None, Screen::Tank(b)) if b.dialog.is_some() => "dlg",
            (None, Screen::Menu(m)) if m.quit_confirm || m.store.is_some() => "dlg",
            (None, Screen::Notice(_)) => "dlg",
            _ => "none",
        };
        let mut o = Map::new();
        o.insert("screen".into(), json!(screen_name(&g.screen)));
        o.insert("overlay".into(), json!(overlay));
        if let Some(d) = sim_dlg(g) {
            o.insert("dlg".into(), d);
        }
        if let Some(p) = self.play_obs() {
            o.insert("play".into(), p);
        }
        Value::Object(o)
    }

    fn music(&self) -> String {
        match self.g.music.requested {
            (2, 0x2d) => "title".into(),
            (2, 0) => "menu".into(),
            (t, o) => format!("{t}:{o:#x}"),
        }
    }
}

fn set(v: &mut Value, k: &str, x: Value) {
    v.as_object_mut().unwrap().insert(k.into(), x);
}

// ---- tests ------------------------------------------------------------------------------

fn title_click() -> Value {
    let mut s = S::new(Game::title(Profile::default()));
    for _ in 0..1000 {
        if !matches!(s.g.screen, Screen::Title { .. }) {
            break;
        }
        s.g.step_menu(&[MenuInput::Click]);
    }
    let mut o = s.st();
    set(&mut o, "music", json!(s.music()));
    o
}

/// Shell store offer `idx` (0-based) bought with exactly its price; the earlier offers
/// bought first, so the profile is in the state `idx` purchases leave.
fn store_buy(idx: i32) -> Value {
    let p = Profile {
        bonus_purchases: idx,
        shells: bonus_price(idx),
        // The earlier purchases' effects (the remaster's profile holds only the count).
        pets: std::array::from_fn(|i| (20..20 + idx.min(4) as usize).contains(&i)),
        pet_slots: if idx >= 5 { 4 } else { 3 },
        ..Profile::default()
    };
    let mut s = store_open(p);
    let offer = sim_dlg(&s.g);
    s.g.step_menu(&[MenuInput::StoreBuy]);
    let p = &s.g.profile;
    json!({"offer": offer, "after": sim_dlg(&s.g), "pets": keys(&p.pets), "shells": p.shells,
        "pet_limit": p.adventure_pet_limit(), "store": p.bonus_purchases})
}

fn win_level(tank: i32, level: i32) -> Value {
    let mut s = S::menu(before(tank, level));
    s.play(tank, level, &[]);
    let mut o = json!({"start": s.play_obs()});
    // The remaster test sets the level clock to 1000 ticks before winning.
    s.board().level_ticks = 1000;
    set(&mut o, "secs", json!(ticks_to_seconds(s.board().level_ticks)));
    s.win();
    if let Some(&t) = s.g.profile.best_ticks.get(&(tank, level)) {
        set(&mut o, "best", json!(ticks_to_seconds(t)));
    }
    set(&mut o, "hatch", json!(screen_name(&s.g.screen)));
    if let Screen::Hatch(h) = &s.g.screen {
        set(&mut o, "pet", json!(pet_key(h.hatch.pet)));
    }
    let (lv, pending) = level_now(&s.g.profile);
    set(&mut o, "level_now", json!(lv));
    set(&mut o, "pending_bonus", json!(pending));
    set(
        &mut o,
        "done",
        json!((s.g.profile.tank, s.g.profile.level) > (tank, level)),
    );
    s.hatch_through();
    let mut next = s.st();
    if let Screen::Pets(p) = &s.g.screen {
        set(
            &mut next,
            "bg",
            json!(format!("aquarium{}", s.g.profile.tank)),
        );
        set(
            &mut next,
            "available",
            json!(p.screen.owned.iter().filter(|&&x| x).count()),
        );
    }
    set(&mut o, "next", next);
    o
}

fn bonus_round(tank: i32) -> Value {
    let mut p = before(tank, 5);
    // The remaster test marks t-5 done and plays tank t's bonus round.
    p.finish_level_rules(tank, 5, true);
    let mut s = S::menu(p);
    s.adventure();
    let mut o = json!({"start": s.play_obs(), "can_save": s.g.can_save()});
    let shells0 = s.g.profile.shells;
    if let Screen::BonusRound(b) = &mut s.g.screen {
        b.round.shells = 123;
        for _ in 0..100_000 {
            if !matches!(s.g.screen, Screen::BonusRound(_)) {
                break;
            }
            s.g.step_bonus_round(&[]);
        }
        set(&mut o, "results", json!(screen_name(&s.g.screen)));
        set(&mut o, "collected", json!(s.g.profile.shells - shells0));
        set(&mut o, "shells", json!(s.g.profile.shells));
        set(&mut o, "level_now", json!(level_now(&s.g.profile).0));
        set(&mut o, "story_tank", json!(s.g.story_tank));
        set(&mut o, "bonuses", json!(s.g.profile.bonuses()));
        s.g.step_bonus(&[BonusInput::Continue]);
        s.classic();
        set(&mut o, "story", json!(screen_name(&s.g.screen)));
        if let Screen::Story(st) = &s.g.screen {
            set(&mut o, "page", json!(st.page));
        }
        set(&mut o, "story_mask", json!(s.g.profile.story.mask));
        s.g.step_story(&[insaniquarium_sim::story::StoryInput::Close]);
        set(&mut o, "end", json!(screen_name(&s.g.screen)));
    } else {
        set(&mut o, "results", json!(screen_name(&s.g.screen)));
        set(&mut o, "level_now", json!(level_now(&s.g.profile).0));
    }
    o
}

/// The tank-6 pets' keys (`GameData.T6_REWARDS`), ids 24-28.
fn t6_pet_key(id: i32) -> &'static str {
    match id {
        24 => "momo",
        25 => "iris",
        26 => "taro",
        27 => "riff",
        28 => "puck",
        _ => pet_key(id),
    }
}

/// T3752: tank 6's bonus round from 6-5 with every stage cleared, 50 shells.
fn t6_bonus_round() -> Value {
    let mut p = before(6, 5);
    p.finish_level_rules(6, 5, true);
    let mut s = S::menu(p);
    s.adventure();
    s.label = "6-5".into();
    if let Screen::BonusRound(b) = &mut s.g.screen {
        b.round.shells = 50;
        b.round.won = true;
    }
    for _ in 0..100_000 {
        if !matches!(s.g.screen, Screen::BonusRound(_)) {
            break;
        }
        s.g.step_bonus_round(&[]);
    }
    let p = &s.g.profile;
    let run = p
        .t6_bonus_run
        .map_or(json!({}), |(t, paid)| json!({"token": t, "paid": paid}));
    let mut o = json!({"results": screen_name(&s.g.screen), "story_tank": s.g.story_tank, "shells": p.shells,
        "level_now": level_now(p).0, "pending_final_boss": p.pending_final_boss, "pending_story": p.pending_story,
        "run": run});
    s.g.step_bonus(&[BonusInput::Continue]);
    s.classic();
    set(&mut o, "story", json!(screen_name(&s.g.screen)));
    if let Screen::Story(st) = &s.g.screen {
        set(&mut o, "page", json!(st.page));
    }
    set(&mut o, "pending_story_after", json!(s.g.profile.pending_story));
    o
}

/// T3753-T3757: the first win of 6-`stage`.
fn t6_first_clear(stage: i32) -> Value {
    let mut s = S::menu(before(6, stage));
    s.play(6, stage, &[]);
    let mut o = json!({"start": s.play_obs()});
    s.win();
    set(&mut o, "hatch", json!(screen_name(&s.g.screen)));
    if let Screen::Hatch(h) = &s.g.screen {
        set(&mut o, "pet", json!(t6_pet_key(h.hatch.pet)));
    }
    let p = &s.g.profile;
    set(&mut o, "pending_hatch", json!(p.pending_hatch.map_or("", t6_pet_key)));
    let (lv, pending) = level_now(p);
    set(&mut o, "level_now", json!(lv));
    set(&mut o, "pending_bonus", json!(pending));
    s.hatch_through();
    set(&mut o, "pending_hatch_after", json!(s.g.profile.pending_hatch.map_or("", t6_pet_key)));
    set(&mut o, "next", s.st());
    o
}

fn final_won(lost: i32) -> Value {
    let mut s = S::menu(before(5, 1));
    s.play(5, 1, &[]);
    s.board().pets_lost = (0..lost).collect();
    s.win();
    let p = &s.g.profile;
    let mut o = json!({"ending": screen_name(&s.g.screen), "shells": p.shells, "presto": p.pets[PRESTO as usize],
        "final_boss_done": p.completed, "final_boss_pets": p.final_boss_pets});
    if let Screen::Ending(e) = &s.g.screen {
        set(&mut o, "pets_lost", json!(e.pets_lost));
        s.g.step_ending(true);
    }
    set(&mut o, "after_credits", s.st());
    let (a, b) = rngs();
    s.g.step_notice(Some(0), a, b);
    set(&mut o, "end", json!(screen_name(&s.g.screen)));
    o
}

/// The final battle lost with Cyrax at `hp` of `hp0` (`None`: before he came).
fn boss_lost(boss: Option<(f64, f64)>) -> S {
    let mut s = S::menu(before(5, 1));
    s.play(5, 1, &[]);
    let b = s.board();
    b.boss = boss.map(|(hp0, hp)| {
        let mut a = insaniquarium_sim::alien::Alien::new(300, 200, 21, &mut MtRand::new(5));
        a.max_health = hp0;
        a.health = hp;
        a
    });
    if b.boss.is_none() {
        // Our board can't be lost before Cyrax comes (pets die only to him): the
        // remaster test ends the level by hand, so he leaves once the level is lost.
        b.boss = Some(insaniquarium_sim::alien::Alien::new(300, 200, 21, &mut MtRand::new(5)));
    }
    let gone = boss.is_none();
    b.guppies.clear();
    b.pets.clear();
    b.fish_pets.clear();
    b.t6w.pets.clear();
    s.g.step_tank(&[]);
    if gone {
        s.board().boss = None;
    }
    for _ in 0..DIALOG_BUTTON_DELAY {
        s.g.step_tank(&[]);
    }
    s.g.step_tank(&[Input::DismissDialog]);
    s
}

/// The main menu's BONUS PET STORE (the "N SHELLS" label).
fn store_open(p: Profile) -> S {
    let mut s = S::menu(p);
    s.g.step_menu(&[MenuInput::Press(MenuButton::Store)]);
    s
}

fn in_level_menu() -> S {
    let mut s = S::menu(Profile::default());
    s.play(1, 1, &[]);
    s.g.options_input(OptionsInput::Open);
    s
}

pub fn register(r: &mut Reg) {
    // Players, saved levels and leaving a bonus round (t85/save.rs).
    save::register(r);
    // ---- t_85_a_main: boot and title
    r.partial(3661, || {
        let s = S::new(Game::title(Profile::default()));
        let mut o = s.st();
        set(&mut o, "music", json!(s.music()));
        o
    });
    r.run(3662, title_click);

    // ---- main menu entries
    r.skip(
        3667,
        Skip::NotInPort,
        "Hall of Fame (menu button drawn by the app, no screen behind it)",
    );
    r.run(3668, || {
        let mut s = S::menu(Profile::default());
        if s.g.step_menu(&[MenuInput::Press(MenuButton::VirtualTank)]) == MenuOut::StartVirtual {
            s.g.open_virtual(MtRand::new(1), VT_DAY);
            s.classic();
        }
        let a = s.st();
        // The remaster's second element is its "the app runs as a screensaver" flag. The
        // sim's Virtual Tank opened from the menu is never the screensaver (that is an app
        // launch mode, `--screensaver`), so it is false here as there.
        let screensaver = json!(false);
        s.g.step_virtual(&[VtInput::DialogOk], VT_DAY);
        s.g.step_virtual(&[VtInput::Bar(VtButton::Back)], VT_DAY);
        json!([a, screensaver, screen_name(&s.g.screen)])
    });
    r.skip(
        3669,
        Skip::NotInPort,
        "Help pages (menu button drawn by the app, no screen behind it)",
    );
    r.run(3670, || {
        let mut s = S::menu(Profile::default());
        s.g.step_menu(&[MenuInput::Press(MenuButton::Options)]);
        let a = s.st();
        s.g.options_input(OptionsInput::Ok);
        let b = s.st();
        json!([a, b, matches!(s.g.screen, Screen::Menu(_))])
    });
    r.skip(
        3671,
        Skip::RemasterOnly,
        "language switch (Vietnamese) in the remaster's options",
    );

    // ---- bonus pet store: the main menu's "N SHELLS" label (remaster rules; the
    // same offers as the bonus screen, bonus.rs).
    for idx in 0..6 {
        r.run(3674 + idx as u32, move || store_buy(idx));
    }
    r.run(3680, || {
        let mut s = store_open(Profile {
            shells: 19_999,
            ..Profile::default()
        });
        s.g.step_menu(&[MenuInput::StoreBuy]);
        let a = s.st();
        s.g.step_menu(&[MenuInput::StoreClose]);
        json!([a, s.st(), s.g.profile.bonus_purchases])
    });
    r.run(3681, || {
        let mut s = store_open(Profile {
            shells: 50_000,
            ..Profile::default()
        });
        s.g.step_menu(&[MenuInput::StoreClose]);
        json!([s.st(), s.g.profile.shells, s.g.profile.bonus_purchases])
    });
    r.run(3682, || {
        let mut s = store_open(Profile {
            shells: 99_999,
            bonus_purchases: 6,
            ..Profile::default()
        });
        let a = s.st();
        s.g.step_menu(&[MenuInput::StoreClose]);
        json!([a, s.st()])
    });

    // ---- adventure start
    r.run(3683, || {
        let mut s = S::menu(Profile::default());
        s.adventure();
        let mut o = s.st();
        set(&mut o, "can_save", json!(s.g.can_save()));
        if let Some(b) = s.g.board() {
            set(&mut o, "relief", json!(b.boss_relief));
        }
        o
    });
    r.run(3684, || {
        let mut s = S::menu(before(1, 3));
        s.adventure();
        let mut o = s.st();
        if let Screen::Pets(p) = &s.g.screen {
            set(&mut o, "available", keys(&p.screen.owned));
            set(&mut o, "limit", json!(p.screen.max));
            set(&mut o, "selected", keys(&p.screen.chosen));
            set(&mut o, "bg", json!(format!("aquarium{}", s.g.profile.tank)));
        }
        o
    });
    r.run(3685, || {
        let mut s = S::menu(before(1, 3));
        s.adventure();
        if matches!(s.g.screen, Screen::Pets(_)) {
            for i in [
                PetInput::Toggle(1),
                PetInput::Toggle(0),
                PetInput::Continue,
                PetInput::ConfirmYes,
            ] {
                s.pets(i);
            }
        }
        let mut o = s.st();
        let picks: Vec<&str> = s.g.profile.picks.iter().map(|&i| pet_key(i)).collect();
        set(&mut o, "remembered", json!(picks));
        o
    });
    r.run(3686, || {
        let mut s = S::menu(before(1, 3));
        s.adventure();
        if matches!(s.g.screen, Screen::Pets(_)) {
            s.pets(PetInput::Menu);
        }
        s.st()
    });
    r.run(3687, || {
        let mut s = S::menu(before(5, 1));
        s.adventure();
        s.st()
    });
    r.skip_range(
        3688,
        3690,
        Skip::NotInPort,
        "replay level chooser after beating the game (ours restarts at 1-1)",
    );
    r.skip(
        3697,
        Skip::RemasterOnly,
        "remaster tank 5 (6-x) save format",
    );
    r.skip_range(
        3698,
        3701,
        Skip::RemasterOnly,
        "remaster tank 5 (6-x) pending hatch / bonus / story",
    );

    // ---- time trial and challenge
    r.skip_range(
        3702,
        3724,
        Skip::NotInPort,
        "Time Trial and Challenge modes (menu buttons drawn, no modes in the sim)",
    );

    // ---- adventure level flow
    for tank in 1..=4 {
        for level in 1..=5 {
            let n = 3725 + ((tank - 1) * 5 + level - 1) as u32;
            r.run(n, move || win_level(tank, level));
        }
    }
    r.run(3745, || {
        let mut s = S::menu(before(1, 3));
        s.play(1, 3, &[0, 1]);
        // The remaster test saves the level first (`BoardSave.write`): ours is
        // saveable once it has a log, and writes the save.
        s.g.level_log = Some(LevelLog::new(&s.g.profile, &MtRand::new(1), &MtRand::new(2)));
        for _ in 0..5 {
            s.g.step_tank(&[]);
        }
        let saved = s.g.level_save().is_some();
        let ticks0 = s.board().level_ticks;
        s.g.save_events.clear();
        s.lose();
        let mut o = s.st();
        // A new board: restarted from its first tick.
        let fresh = s.g.board().is_some_and(|b| b.level_ticks < ticks0);
        set(&mut o, "new_view", json!(fresh));
        let deleted = saved && s.g.save_events.last() == Some(&SaveEvent::Delete);
        set(&mut o, "save_deleted", json!(deleted));
        set(&mut o, "progress_level", json!(level_now(&s.g.profile).0));
        o
    });
    r.skip(
        3746,
        Skip::NoEquivalent,
        "remaster _after_hatch with nothing next; our post-game path is T3768",
    );
    r.skip(
        3747,
        Skip::RemasterOnly,
        "'not ported' notice for unknown levels",
    );

    // ---- bonus round and story (T3751: the remaster goes on to its tank 6)
    for tank in 1..=4 {
        r.run(3747 + tank as u32, move || bonus_round(tank));
    }
    // remaster: tank 6 (the remaster's "Tank 5", levels "6-x").
    r.run(3752, t6_bonus_round);
    for stage in 1..=5 {
        r.run(3752 + stage as u32, move || t6_first_clear(stage));
    }
    r.skip_range(
        3758,
        3760,
        Skip::NotInPort,
        "the remaster's 'Stage 5-x complete!' dialog after replaying a cleared tank-6 stage (ours shows the hatch screen again)",
    );
    r.run(3761, || {
        let mut s = S::menu(before(6, 1));
        s.play(6, 1, &[]);
        s.lose();
        let st = s.st();
        // A new board: restarted from its first tick.
        let fresh = s.g.board().is_some_and(|b| b.level_ticks == 0);
        json!([st, fresh, s.g.profile.done.contains(&(6, 1))])
    });

    // ---- final battle
    r.run(3762, || {
        let mut p = before(5, 1);
        p.relief = 4;
        let mut s = S::menu(p);
        s.adventure();
        let mut o = s.st();
        set(&mut o, "relief", json!(s.g.profile.relief));
        set(&mut o, "board_relief", json!(s.board().boss_relief));
        set(&mut o, "can_save", json!(s.g.can_save()));
        o
    });
    for (n, boss) in [(3763, Some((6000.0, 4321.9))), (3764, Some((6000.0, 5000.0)))] {
        r.run(n, move || {
            let s = boss_lost(boss);
            let mut o = s.st();
            set(&mut o, "relief", json!(s.g.profile.relief));
            o
        });
    }
    r.run(3765, || boss_lost(None).st());
    r.run(3766, || {
        let mut s = S::menu(before(5, 1));
        s.play(5, 1, &[]);
        s.lose();
        let (a, b) = rngs();
        s.g.step_notice(Some(0), a, b);
        s.classic();
        s.st()
    });
    r.run(3767, || {
        let mut s = S::menu(before(5, 1));
        s.play(5, 1, &[]);
        s.lose();
        let (a, b) = rngs();
        s.g.step_notice(Some(1), a, b);
        s.st()
    });
    r.partial(3768, || final_won(0));
    r.partial(3769, || final_won(3));

    // ---- in-game menu, pause and saving
    r.partial(3770, || in_level_menu().st()); // no game speed in our port
    r.run(3771, || {
        let mut s = in_level_menu();
        s.g.options_input(OptionsInput::Ok);
        s.st()
    });
    r.skip(3772, Skip::RemasterOnly, "game speed slider");
    r.skip(3773, Skip::NotInPort, "Help pages from the Options dialog");
    r.skip(
        3774,
        Skip::RemasterOnly,
        "graphics options from the in-game menu",
    );
    r.skip(3779, Skip::NotInPort, "Time Trial mode");
    r.partial(3781, || {
        let mut s = S::menu(Profile::default());
        s.play(1, 1, &[]);
        s.board().dialog = Some(Dialog::AlienWarning);
        let before = s.g.options;
        s.g.options_input(OptionsInput::Open);
        json!([s.st(), s.g.options == before])
    });
    r.skip_range(
        3782,
        3785,
        Skip::AppLevel,
        "keyboard handling (Escape, F11) in insaniquarium-app",
    );

    // ---- screens, overlays and layout
    r.skip_range(
        3792,
        3793,
        Skip::RemasterOnly,
        "remaster placeholder notices and its dialog stack",
    );
    r.skip(
        3794,
        Skip::GodotOnly,
        "Godot scene-tree parenting of screens",
    );
    r.skip_range(
        3795,
        3798,
        Skip::RemasterOnly,
        "remaster responsive / wide-screen / portrait layout",
    );
    r.skip(3799, Skip::RemasterOnly, "bloom setting");
    r.skip(
        3800,
        Skip::AppLevel,
        "screensaver mode (--screensaver) in insaniquarium-app",
    );

    // ---- t_85_b_options
    r.skip_range(
        3801,
        3851,
        Skip::RemasterOnly,
        "the remaster's graphics options dialog",
    );
    r.skip_range(
        3852,
        3862,
        Skip::AppLevel,
        "Options dialog widgets in insaniquarium-app (sim side: T3770-T3778)",
    );
    r.skip(3863, Skip::RemasterOnly, "game speed slider");
    r.skip(3864, Skip::RemasterOnly, "check for updates notice");

    // ---- t_85_c_uikit
    r.skip_range(
        3865,
        3941,
        Skip::GodotOnly,
        "the remaster's Godot widget kit (dialogs, bitmap fonts, frames, layout)",
    );
}
