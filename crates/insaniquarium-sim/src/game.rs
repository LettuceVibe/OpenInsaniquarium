//! The Adventure flow across screens: a tank level, then the hatch screen,
//! then the next level. Owns the profile and carries the RNG streams from
//! one screen to the next (`docs/re/screens/hatch-screen.md`).

use sexy_core::rand::MtRand;

use crate::board::{Board, Input, Rules};
use crate::bonus::{BonusInput, BonusOutcome, BonusScreen};
use crate::difficulty::Difficulty;
use crate::hatch::{Hatch, HatchOut};
use crate::level_save::{AUTOSAVE_TICKS, LevelLog, LevelSave};
use crate::music::MusicState;
use crate::players::{Roster, UserDialog, UserInput, UserOut};
use crate::pet_screen::{PetInput, PetOutcome, PetScreen};
use crate::profile::Profile;
use crate::virtual_screen::{VirtualScreen, VtInput, VtOut};
use crate::virtual_tank::VirtualTank;

/// The last Adventure level this build plays; past it, the preview end card.
/// Tanks 2 and 3 are built and replay-tested upstream; the remaster port
/// adds tank 4 and the final battle (5-1), so the whole Adventure is in.
pub const LAST_BUILT_LEVEL: (i32, i32) = (5, 1);

/// Ticks for the title screen's loader bar to fill (the remaster fills it
/// at 0.9/s; the original fills it as resources load).
pub const TITLE_LOAD_TICKS: u32 = 40;

/// The title screen's play button (the loader bar), x, y, w, h.
pub const TITLE_PLAY_RECT: (i32, i32, i32, i32) = (180, 415, 250, 31);

#[derive(Debug, Clone)]
pub enum Screen {
    Tank(Box<Board>),
    /// The hatch screen and the streams it keeps drawing from.
    Hatch(Box<HatchScreen>),
    /// The bonus screen after a bonus round (`bonus-screen.md`). No RNG:
    /// the streams wait here.
    Bonus(Box<BonusScreenState>),
    /// The bonus round board (level 6 after tanks 1–3; remaster port,
    /// `docs/remaster-port/tank5-and-bonus.md` §1).
    BonusRound(Box<BonusRoundState>),
    /// Choosing pets for the next level (`pet-screen.md`). No RNG: the
    /// streams wait here for `StartLevel`.
    Pets(Box<PetsScreen>),
    /// The main menu (`screens/game-selector.md`).
    Menu(MenuScreen),
    /// The title screen before the menu: the loader bar fills, then "Click
    /// here to play!" (remaster port; layout from the remaster's title
    /// screen, music measured from Deluxe: Insaniq2 from order 37).
    Title {
        ticks: u32,
    },
    /// The v0.1.0 preview's end card, after the last built level's hatch
    /// screen (not in the original; any click returns to the menu).
    PreviewEnd,
    /// The ending crawl after the final battle's hatch screen (remaster
    /// port, `tank5-and-bonus.md` §2.10; the original's InterludeScreen).
    /// A click or the end of the text returns to the menu.
    Ending(Box<crate::ending::Ending>),
    /// The Virtual Tank (remaster port, `docs/remaster-port/virtual-tank.md`):
    /// its tank, store and fish screens.
    Virtual(Box<VirtualScreen>),
    /// A storybook page (remaster port, `docs/remaster-port/story-and-autofeed.md`):
    /// after a bonus round. Back To Main Menu returns to the menu.
    Story(Box<crate::story::StoryScreen>),
    /// remaster: C50 a message dialog over a blank screen, the remaster's
    /// `_set_screen(Control.new())` + `Dlg` after the final battle
    /// (`docs/remaster-port/remaster-rules-screens.md`). The app draws the
    /// text; [`Game::step_notice`] takes its buttons.
    Notice(Notice),
}

/// remaster: C50 the final battle's closing dialogs (`main.gd _finish_boss`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    /// "CONGRATULATIONS!" after the ending crawl: `saved` of `total` pets
    /// saved, 5000 shells and Presto. Button 0: Main menu.
    Congratulations { saved: i32, total: i32 },
    /// "THE PETS WERE DEVOURED!" after losing 5-1: Cyrax's HP left (0 when
    /// he hadn't come). Buttons 0: Try again (5-1 again), 1: Main menu.
    PetsDevoured { hp_left: i32 },
}

impl Notice {
    /// Number of buttons.
    pub fn buttons(self) -> usize {
        match self {
            Notice::Congratulations { .. } => 1,
            Notice::PetsDevoured { .. } => 2,
        }
    }
}

/// Main-menu buttons the preview acts on (`game-selector.md#buttons`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuButton {
    Adventure,
    /// "Virtual Tank" (`game-selector.md`; always available).
    VirtualTank,
    Options,
    Quit,
    /// remaster: C49 the "N SHELLS" label opens the BONUS PET STORE
    /// (`main.gd _show_store`). Ignored under the Deluxe rules.
    Store,
}

/// remaster: C49 the main menu's BONUS PET STORE dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreDialog {
    /// The next offer (`bonus::Offer::for_purchase`), its price and the
    /// shells owned: Buy / Close.
    Offer,
    /// "Not enough shells.": Close.
    NotEnough,
    /// Everything bought: Close.
    SoldOut,
}

/// Main-menu state. The menu draws nothing from the sim's RNG streams
/// (game-selector.md#deviations).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MenuScreen {
    /// "Stop the insanity?" is up (dialog 0x0b).
    pub quit_confirm: bool,
    /// The player dialogs ("WHO ARE YOU?" and its prompts), when up
    /// (`players.rs`, `docs/remaster-port/players.md`).
    pub users: Option<UserDialog>,
    /// "CONTINUE GAME?" for a saved level (remaster `_start_adventure`).
    pub continue_offer: Option<Box<ContinueOffer>>,
    /// remaster: C49 the BONUS PET STORE dialog, when up.
    pub store: Option<StoreDialog>,
}

/// A saved level waiting on Continue / Restart Level / Cancel, with the
/// streams a restart would use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContinueOffer {
    pub save: LevelSave,
    pub rng: MtRand,
    pub global_rng: MtRand,
}

/// What the app should do with the active player's level save file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveEvent {
    Write(Box<LevelSave>),
    Delete,
}

/// Roster changes the app acts on (files, the Virtual Tank).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerEvent {
    /// The active player changed (player ids).
    Switched { from: u32, to: u32 },
    /// This player was deleted.
    Deleted(u32),
}

/// Inputs to the main menu and the end card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuInput {
    Press(MenuButton),
    /// QUIT / CANCEL on the quit confirm.
    QuitYes,
    QuitNo,
    /// Any click on the preview end card.
    Click,
    /// "If this is not you, click here." in the speech bubble.
    SwitchUser,
    /// Input to the open player dialog.
    User(UserInput),
    /// "CONTINUE GAME?": 0 Continue, 1 Restart Level, 2 Cancel.
    Continue(usize),
    /// BONUS PET STORE's Buy and Close.
    StoreBuy,
    StoreClose,
}

/// The tank's Options dialog (`screens/options-dialog.md`): opened by the
/// Menu button, it freezes the board; Leave Game? sits on top of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Options {
    Open,
    /// "SAVE YOUR GAME?" (remaster; Deluxe asks "Leave Game?" and always
    /// saves): Save / Don't save / Cancel.
    LeaveConfirm,
    /// Opened from the main menu's Options button (`App::ShowOptions(1)`):
    /// no Back to Main Menu.
    FromMenu,
}

/// Options-dialog inputs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionsInput {
    /// The tank's Menu button (id 0x7b).
    Open,
    Ok,
    BackToMainMenu,
    /// "Save" on SAVE YOUR GAME?: save the level, then the menu.
    Leave,
    /// "Don't save": delete any save, then the menu.
    DontSave,
    /// Back to the game (the remaster's Cancel resumes play).
    Cancel,
}

/// What a menu step asks the app to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuOut {
    Stay,
    /// Adventure was pressed: the app supplies fresh RNG streams
    /// ([`Game::start_adventure`]).
    StartAdventure,
    /// Virtual Tank was pressed: the app supplies an RNG stream and the
    /// local day ([`Game::open_virtual`]).
    StartVirtual,
    Quit,
}

#[derive(Debug, Clone)]
pub struct PetsScreen {
    pub screen: PetScreen,
    pub rng: MtRand,
    pub global_rng: MtRand,
}

#[derive(Debug, Clone)]
pub struct BonusRoundState {
    pub round: crate::bonus_round::BonusRound,
    pub rng: MtRand,
    pub global_rng: MtRand,
}

#[derive(Debug, Clone)]
pub struct BonusScreenState {
    pub screen: BonusScreen,
    pub rng: MtRand,
    pub global_rng: MtRand,
}

#[derive(Debug, Clone)]
pub struct HatchScreen {
    pub hatch: Hatch,
    pub rng: MtRand,
    pub global_rng: MtRand,
}

/// Hatch-screen inputs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HatchInput {
    /// The mouse button is held down on the screen (skips the egg).
    Held,
    /// Continue button released (`ButtonDepress(99)`).
    Continue,
}

#[derive(Debug, Clone)]
pub struct Game {
    /// Behaviour switches for the flow (`board::Rules`): with `remaster`,
    /// the screens follow the Insaniquarium Remaster where they differ from
    /// Deluxe (`// remaster:` code; `docs/remaster-port/remaster-rules-screens.md`).
    /// Default: Deluxe's flow. The app turns `remaster` on. Every board this
    /// game creates plays by them too (Adventure, bonus rounds, the final
    /// battle, the Virtual Tank); a resumed level uses the rules it was
    /// saved with.
    pub rules: Rules,
    pub profile: Profile,
    pub screen: Screen,
    /// The tank's Options dialog, when open (the board doesn't run).
    pub options: Option<Options>,
    /// The last level this build plays (tank, level): finishing it ends
    /// the preview instead of starting the next level.
    pub last_level: (i32, i32),
    /// The music interface's state (`music.rs`); presentation, but kept
    /// here so it's deterministic and comparable with captures.
    pub music: MusicState,
    /// Pets lost in the final battle just won: the hatch screen's Continue
    /// opens the ending with it.
    pub final_pets_lost: Option<i32>,
    /// The Virtual Tank's persistent state (the app loads and saves it;
    /// `virtual_tank.rs`). Its shells are `profile.shells`.
    pub virtual_tank: VirtualTank,
    /// The breeder baby's name suffix, read by the app from the install
    /// (the exe's string `0x59910c`; empty without it).
    pub vt_baby_suffix: String,
    /// The Virtual Tank changed since the app last saved it.
    pub vt_dirty: bool,
    /// The Virtual Tank store's stock day for this run (Deluxe
    /// `app+0x748`: the app sets it once at launch to `max(real day, last
    /// day seen)`); `None` uses the entry day.
    pub vt_store_day: Option<i64>,
    /// The store specials' preset names, read from the install by the app.
    pub vt_special_names: [String; 5],
    /// The tank whose bonus round just ended: leaving its bonus screen
    /// opens Story Time (remaster `_open_story`).
    pub story_tank: Option<i32>,
    /// Every player (`players.rs`); the active one's profile is `profile`
    /// (see [`Game::roster_synced`]).
    pub roster: Roster,
    /// The first-run name prompt has been shown this session.
    pub asked_name: bool,
    /// The running level's start and inputs (what a save holds).
    pub level_log: Option<LevelLog>,
    /// Unpaused ticks since the last autosave.
    pub autosave_ticks: u32,
    /// Level-save writes/deletes for the app to carry out, in order.
    pub save_events: Vec<SaveEvent>,
    /// Roster changes for the app to carry out.
    pub player_events: Vec<PlayerEvent>,
    /// The pets the running level started with (remaster: a lost level
    /// restarts with them, `main.gd _on_level_done`).
    pub running_pets: Vec<i32>,
    /// remaster: C06, the difficulty new Adventure boards play at
    /// ([`Difficulty::for_rules`] unless set; a resumed level keeps its own).
    pub difficulty: Difficulty,
}

impl Game {
    /// Start Adventure at the profile's level.
    /// Starting Adventure from the menu goes through `NextLevel` too, so
    /// with more than 3 pets it opens on the pet screen.
    pub fn new(profile: Profile, rng: MtRand, global_rng: MtRand) -> Self {
        Self::new_with(Rules::default(), profile, rng, global_rng)
    }

    /// [`Game::new`] under `rules`.
    pub fn new_with(rules: Rules, profile: Profile, rng: MtRand, global_rng: MtRand) -> Self {
        let mut g = Game::menu(profile);
        g.rules = rules;
        g.difficulty = Difficulty::for_rules(rules);
        g.next_level(rng, global_rng);
        g
    }

    /// remaster: C06, play new levels at `d`. A level that has not run a
    /// tick yet starts over at `d` too.
    pub fn set_difficulty(&mut self, d: Difficulty) {
        self.difficulty = d;
        if let Screen::Tank(b) = &mut self.screen
            && b.level_ticks == 0
        {
            b.set_difficulty(d);
            if let Some(log) = &mut self.level_log {
                log.difficulty = d;
            }
        }
    }

    /// At the main menu, with the menu music (`game-selector.md#music`).
    pub fn menu(profile: Profile) -> Self {
        // A one-player session roster until the app sets the real one.
        let roster = Roster {
            placeholder: false,
            ..Roster::fresh(profile.clone())
        };
        let mut g = Game {
            rules: Rules::default(),
            profile,
            screen: Screen::Menu(MenuScreen::default()),
            options: None,
            last_level: LAST_BUILT_LEVEL,
            music: MusicState::default(),
            final_pets_lost: None,
            virtual_tank: VirtualTank::new(0),
            vt_baby_suffix: String::new(),
            vt_dirty: false,
            vt_store_day: None,
            vt_special_names: Default::default(),
            story_tank: None,
            roster,
            asked_name: false,
            level_log: None,
            autosave_ticks: 0,
            save_events: Vec::new(),
            player_events: Vec::new(),
            running_pets: Vec::new(),
            difficulty: Difficulty::default(),
        };
        g.show_menu();
        g
    }

    /// The title screen, with its music: requested (2, 0x2d), remapped to
    /// track 4 order 37 (measured from a Deluxe recording: orders 37–44
    /// loop on the title screen; `docs/remaster-port/music-fixes.md`).
    pub fn title(profile: Profile) -> Self {
        let mut g = Game::menu(profile);
        g.screen = Screen::Title { ticks: 0 };
        g.music.stop_all();
        g.music.play(2, 0x2d, 1.0);
        g
    }

    fn show_menu(&mut self) {
        self.options = None;
        self.level_log = None;
        self.screen = Screen::Menu(MenuScreen::default());
        self.ask_name();
        self.music.stop_all();
        self.music.play(2, 0, 1.0);
    }

    /// Adventure from the menu: the profile's level, through `NextLevel`.
    /// Past the last built level (the preview's end), Adventure starts over
    /// at 1-1 with a fresh session profile.
    pub fn start_adventure(&mut self, rng: MtRand, global_rng: MtRand) {
        // remaster: tank 6 is played before the final battle.
        let at = crate::profile::play_order(self.profile.tank, self.profile.level);
        if at > self.last_level {
            if self.profile.completed {
                // remaster: after the game is beaten, Adventure starts over
                // at 1-1 keeping pets, shells and the completed flag (the
                // original's replay mode isn't in docs/re).
                (self.profile.tank, self.profile.level) = (1, 1);
            } else {
                self.profile = Profile::default();
            }
        }
        self.next_level(rng, global_rng);
    }

    /// One tick of the main menu or the end card.
    pub fn step_menu(&mut self, inputs: &[MenuInput]) -> MenuOut {
        // No level runs here: the autosave count starts over (remaster `_process`).
        self.autosave_ticks = 0;
        if self.options.is_none()
            && let Screen::Menu(m) = &mut self.screen
            && (m.users.is_some() || m.continue_offer.is_some())
        {
            // The player and continue dialogs take the menu's input.
            self.step_menu_dialogs(inputs);
            self.music.update();
            return MenuOut::Stay;
        }
        if self.options.is_none()
            && let Screen::Menu(m) = &mut self.screen
            && m.store.is_some()
        {
            // remaster: C49 the store dialog is modal.
            for &i in inputs {
                let Some(d) = m.store else { break };
                match (d, i) {
                    (StoreDialog::Offer, MenuInput::StoreBuy) => {
                        let mut offer = crate::bonus::BonusScreen::new(&self.profile);
                        m.store = Some(if offer.buy(&mut self.profile) {
                            Self::store_dialog(&self.profile)
                        } else {
                            StoreDialog::NotEnough
                        });
                    }
                    (_, MenuInput::StoreClose) => m.store = None,
                    _ => {}
                }
            }
            self.music.update();
            return MenuOut::Stay;
        }
        let mut out = MenuOut::Stay;
        match &mut self.screen {
            // The Options dialog takes the menu's input while it's up.
            Screen::Menu(_) if self.options.is_some() => {}
            Screen::Menu(m) => {
                for &i in inputs {
                    match (m.quit_confirm, i) {
                        (false, MenuInput::Press(MenuButton::Adventure)) => {
                            out = MenuOut::StartAdventure;
                        }
                        (false, MenuInput::Press(MenuButton::VirtualTank)) => {
                            out = MenuOut::StartVirtual;
                        }
                        (false, MenuInput::Press(MenuButton::Quit)) => m.quit_confirm = true,
                        (false, MenuInput::Press(MenuButton::Store)) if self.rules.remaster => {
                            m.store = Some(Self::store_dialog(&self.profile));
                            break;
                        }
                        (false, MenuInput::Press(MenuButton::Options)) => {
                            self.options = Some(Options::FromMenu);
                            break;
                        }
                        (false, MenuInput::SwitchUser) => {
                            m.users = Some(UserDialog::list(&self.roster));
                            break;
                        }
                        (true, MenuInput::QuitYes) => out = MenuOut::Quit,
                        (true, MenuInput::QuitNo) => m.quit_confirm = false,
                        _ => {}
                    }
                }
            }
            Screen::PreviewEnd if inputs.contains(&MenuInput::Click) => self.show_menu(),
            Screen::Title { ticks } => {
                *ticks += 1;
                if *ticks >= TITLE_LOAD_TICKS && inputs.contains(&MenuInput::Click) {
                    self.show_menu();
                }
            }
            _ => {}
        }
        self.music.update();
        out
    }

    /// remaster: C49 the store dialog for the profile's next offer.
    fn store_dialog(p: &Profile) -> StoreDialog {
        match crate::bonus::Offer::for_purchase(p.bonus_purchases) {
            crate::bonus::Offer::None => StoreDialog::SoldOut,
            _ => StoreDialog::Offer,
        }
    }

    /// The tank's Menu button and the Options dialog
    /// (`options-dialog.md#buttons`). Applied before the tick's board step.
    pub fn options_input(&mut self, i: OptionsInput) {
        if let (Some(Options::FromMenu), OptionsInput::Ok) = (self.options, i) {
            self.options = None;
            return;
        }
        if let Screen::BonusRound(_) = &self.screen {
            // remaster: C50 the bonus round has the in-game menu too; Back
            // to Main Menu leaves at once (nothing to save). The app has no
            // Menu button on the bonus round yet.
            match (self.options, i) {
                (None, OptionsInput::Open) => self.options = Some(Options::Open),
                (Some(Options::Open), OptionsInput::Ok) => self.options = None,
                (Some(Options::Open), OptionsInput::BackToMainMenu) => self.show_menu(),
                _ => {}
            }
            return;
        }
        if let Screen::Virtual(v) = &self.screen {
            // The VT's Menu (`board+0x114`) opens the Options dialog and
            // stays in the tank; Back to Main Menu leaves at once in mode
            // 5 (`options-dialog.md#buttons`), saving as BACK does.
            match (self.options, i) {
                (None, OptionsInput::Open) if v.dialog.is_none() => {
                    self.options = Some(Options::Open);
                }
                (Some(Options::Open), OptionsInput::Ok) => self.options = None,
                (Some(Options::Open), OptionsInput::BackToMainMenu) => {
                    self.vt_dirty = true;
                    self.show_menu();
                }
                _ => {}
            }
            return;
        }
        let Screen::Tank(b) = &self.screen else {
            return;
        };
        match (self.options, i) {
            // The Menu button is a board widget: dialogs and the pause
            // cover it.
            (None, OptionsInput::Open) if b.dialog.is_none() && !b.focus_paused => {
                self.options = Some(Options::Open);
            }
            (Some(Options::Open), OptionsInput::Ok) => self.options = None,
            // remaster `_leave_level_to_menu`: a level that can be saved
            // asks first (Deluxe: "Leave Game?" once fed, and always saves).
            (Some(Options::Open), OptionsInput::BackToMainMenu) => {
                if self.can_save() {
                    self.options = Some(Options::LeaveConfirm);
                } else {
                    self.show_menu();
                }
            }
            (Some(Options::LeaveConfirm), OptionsInput::Leave) => {
                if let Some(save) = self.level_save() {
                    self.save_events.push(SaveEvent::Write(Box::new(save)));
                }
                self.show_menu();
            }
            (Some(Options::LeaveConfirm), OptionsInput::DontSave) => {
                self.save_events.push(SaveEvent::Delete);
                self.show_menu();
            }
            (Some(Options::LeaveConfirm), OptionsInput::Cancel) => self.options = None,
            _ => {}
        }
    }

    /// GAME OVER's button: back to the main menu, after the dialog's button
    /// delay (`framework/dialog.md#game-over-button`).
    fn game_over_continue(&self, inputs: &[Input]) -> bool {
        let Screen::Tank(b) = &self.screen else {
            return false;
        };
        b.dialog == Some(crate::board::Dialog::GameOver)
            && b.dialog_age >= crate::board::DIALOG_BUTTON_DELAY
            && inputs.contains(&Input::DismissDialog)
    }

    fn level_board(
        rules: Rules,
        difficulty: Difficulty,
        p: &Profile,
        rng: MtRand,
        global_rng: MtRand,
    ) -> Board {
        let pets = p.level_pets_for(rules.remaster);
        Self::board_with_pets(rules, difficulty, p, rng, global_rng, &pets)
    }

    fn board_with_pets(
        rules: Rules,
        difficulty: Difficulty,
        p: &Profile,
        rng: MtRand,
        global_rng: MtRand,
        pets: &[i32],
    ) -> Board {
        let mut b = Board::start_level_with(rules, rng, global_rng, p.tank, p.level, pets);
        b.set_difficulty(difficulty);
        b.owned = p.pets;
        b.times_beaten = p.times_beaten;
        // remaster: C43 relief weakens Cyrax (0 under Deluxe: never raised).
        b.boss_relief = p.relief;
        b
    }

    /// `App::NextLevel` (`hatch-screen.md`): clear the chosen pets, then the
    /// pet screen when more than 3 are owned, else straight into the level.
    fn next_level(&mut self, rng: MtRand, global_rng: MtRand) {
        if self.profile.is_bonus_round() {
            // The bonus round board (remaster port), with Insaniq2 order 58
            // (requested (0, 0x0d)).
            let mut round = crate::bonus_round::BonusRound::new(self.profile.tank, MtRand::new(rng.clone().next_u31()));
            round.rules = self.rules;
            if self.rules.remaster && self.profile.tank == 6 {
                // remaster: `begin_bonus_t6`, the run's token.
                self.profile.begin_bonus_t6();
            }
            self.screen = Screen::BonusRound(Box::new(BonusRoundState {
                round,
                rng,
                global_rng,
            }));
            self.music.stop_all();
            self.music.play(0, 0x0d, 1.0);
            return;
        }
        self.profile.chosen = Default::default();
        if self.rules.remaster {
            // remaster: C50/C51 the pet screen opens with any pet earned
            // (not the final battle), starting from no picks.
            self.profile.picks.clear();
            if self.profile.needs_pet_screen_remaster() {
                self.screen = Screen::Pets(Box::new(PetsScreen {
                    screen: PetScreen::new_remaster(&self.profile),
                    rng,
                    global_rng,
                }));
                return;
            }
            self.start_level(rng, global_rng);
            return;
        }
        if self.profile.needs_pet_screen() {
            self.screen = Screen::Pets(Box::new(PetsScreen {
                screen: PetScreen::new(&self.profile),
                rng,
                global_rng,
            }));
        } else {
            self.start_level(rng, global_rng);
        }
    }

    fn start_level(&mut self, rng: MtRand, global_rng: MtRand) {
        let pets = self.profile.level_pets_for(self.rules.remaster);
        self.start_level_with(rng, global_rng, pets);
    }

    fn start_level_with(&mut self, rng: MtRand, global_rng: MtRand, pets: Vec<i32>) {
        self.options = None;
        let mut log = LevelLog::new(&self.profile, &rng, &global_rng);
        log.rules = self.rules;
        log.difficulty = self.difficulty;
        self.level_log = Some(log);
        self.autosave_ticks = 0;
        let board = Self::board_with_pets(
            self.rules,
            self.difficulty,
            &self.profile,
            rng,
            global_rng,
            &pets,
        );
        self.running_pets = pets;
        self.screen = Screen::Tank(Box::new(board));
        self.music.tank(self.profile.tank, false);
    }

    /// remaster: C50 a lost level (GAME OVER's button): 5-1 shows THE PETS
    /// WERE DEVOURED! (and earns a relief point after more than 1000
    /// damage); any other level restarts at once with the same pets
    /// (`main.gd _on_level_done`, `_finish_boss`). Deluxe: the main menu.
    fn lost_level(&mut self) {
        let Screen::Tank(b) = &self.screen else {
            return;
        };
        if !self.rules.remaster {
            self.show_menu();
            return;
        }
        let (rng, global_rng) = (b.rng.clone(), b.global_rng.clone());
        if b.tank == 5 {
            let (hp_left, damage) = b
                .boss
                .as_ref()
                .map_or((0, 0.0), |a| (a.health as i32, a.max_health - a.health));
            self.profile.record_final_boss_loss(damage);
            self.level_log = None;
            self.screen = Screen::Notice(Notice::PetsDevoured { hp_left });
            return;
        }
        let pets = self.running_pets.clone();
        self.start_level_with(rng, global_rng, pets);
    }

    /// remaster: C50 one button of the notice dialog (`None`: no press).
    /// `rng`/`global_rng` start the level Try again restarts.
    pub fn step_notice(&mut self, button: Option<usize>, rng: MtRand, global_rng: MtRand) {
        let Screen::Notice(n) = self.screen else {
            return;
        };
        match (n, button) {
            (Notice::PetsDevoured { .. }, Some(0)) => {
                // `_play("5-1", [])`: the final battle again, no pets chosen.
                self.start_level_with(rng, global_rng, Vec::new());
            }
            (Notice::PetsDevoured { .. }, Some(1)) | (Notice::Congratulations { .. }, Some(0)) => {
                self.show_menu();
            }
            _ => self.music.update(),
        }
    }

    /// One tick of the pet screen. Its music isn't touched.
    pub fn step_pets(&mut self, inputs: &[PetInput]) {
        let Screen::Pets(p) = &mut self.screen else {
            return;
        };
        match p.screen.step(inputs, &mut self.profile) {
            PetOutcome::Stay => self.music.update(),
            PetOutcome::StartLevel => {
                let (rng, global_rng) = (p.rng.clone(), p.global_rng.clone());
                self.start_level(rng, global_rng);
            }
            PetOutcome::Menu => self.show_menu(),
        }
    }

    /// One tick of the bonus round; `clicks` are game-frame presses. When
    /// it is over, the shells go to the profile and the bonus screen opens
    /// (`bonus-screen.md`). In the original, the profile is already
    /// advanced by the time the screen opens.
    pub fn step_bonus_round(&mut self, clicks: &[(i32, i32)]) {
        if self.options.is_some() {
            // Frozen under the Options dialog (remaster: C50).
            return;
        }
        let Screen::BonusRound(b) = &mut self.screen else {
            return;
        };
        for &(x, y) in clicks {
            b.round.click(x, y);
        }
        let held = std::mem::take(&mut b.round.sounds);
        b.round.step();
        b.round.sounds.splice(0..0, held);
        if b.round.done() {
            let (shells, rng, global_rng) = (b.round.shells, b.rng.clone(), b.global_rng.clone());
            self.story_tank = Some(self.profile.tank);
            self.profile
                .finish_bonus_round(shells, self.rules.remaster);
            let screen = if self.rules.remaster {
                // remaster: C50 the remaster's results screen; Continue
                // leads to Story Time.
                BonusScreen::new_remaster(&self.profile, shells, true)
            } else {
                BonusScreen::new(&self.profile)
            };
            self.screen = Screen::Bonus(Box::new(BonusScreenState {
                screen,
                rng,
                global_rng,
            }));
            self.music.bonus();
        }
        self.music.update();
    }

    /// One tick of the bonus screen. No RNG. Continue removes the screen
    /// and starts the next level (`App::NextLevel(1, 1)`); Menu goes back.
    pub fn step_bonus(&mut self, inputs: &[BonusInput]) {
        let Screen::Bonus(b) = &mut self.screen else {
            return;
        };
        let mut outcome = BonusOutcome::Stay;
        for &i in inputs {
            match i {
                // remaster: C50 a dialog is modal, and there is no Menu button.
                BonusInput::Continue | BonusInput::Menu
                    if b.screen.remaster && b.screen.dialog.is_some() => {}
                BonusInput::Menu if b.screen.remaster => {}
                BonusInput::Continue => outcome = BonusOutcome::NextLevel,
                BonusInput::Menu => outcome = BonusOutcome::Menu,
                BonusInput::Buy => {
                    b.screen.buy(&mut self.profile);
                    // The buy action restops and restarts the same track.
                    self.music.bonus();
                }
                BonusInput::Held => {}
                BonusInput::AskBuy | BonusInput::DialogOk | BonusInput::Yes | BonusInput::No => {
                    if b.screen.dialog_input(i, &mut self.profile) {
                        self.music.bonus();
                    }
                }
            }
        }
        b.screen.update(inputs.contains(&BonusInput::Held));
        self.music.update();
        // remaster: either way out of the bonus screen is Story Time, then
        // the menu (Deluxe goes on to the next tank; story pages are its
        // Challenge mode's). The page is earned after any purchase here.
        if outcome != BonusOutcome::Stay
            && let Some(tank) = self.story_tank.take()
        {
            // remaster: an unseeded roll; here one derived from the app
            // stream without advancing it.
            let mut roll = MtRand::new(b.rng.clone().next_u31() ^ 0x5354_4f52);
            let purchases = self.profile.bonus_purchases;
            if let Some(page) = self
                .profile
                .story
                .unlock_for_tank(tank, purchases, &mut roll)
            {
                self.open_story(page);
                return;
            }
            if self.rules.remaster && tank == 6 {
                // remaster: tank 6's Story Time (`_open_story(6)`, pages
                // 33-39) isn't ported: its pending story is dropped and the
                // menu follows, as after the story.
                self.profile.pending_story = 0;
                self.show_menu();
                return;
            }
        }
        match outcome {
            BonusOutcome::Stay => {}
            BonusOutcome::NextLevel => {
                let (rng, global_rng) = (b.rng.clone(), b.global_rng.clone());
                let (t, l) = self.last_level;
                // remaster: tank 6 is played before the final battle.
                if crate::profile::play_order(self.profile.tank, self.profile.level) > (t, l) {
                    self.screen = Screen::PreviewEnd;
                    return;
                }
                self.next_level(rng, global_rng);
            }
            BonusOutcome::Menu => self.show_menu(),
        }
    }

    /// One tick of the tank. After the last egg piece, the board is
    /// replaced by the hatch screen (`Board::BuyEggPiece` → `ShowHatchScreen`,
    /// within the same click; no RNG).
    pub fn step_tank(&mut self, inputs: &[Input]) {
        if self.game_over_continue(inputs) {
            self.lost_level();
            return;
        }
        if self.options.is_some() {
            // Frozen under the Options dialog (`options-dialog.md#dialog`).
            self.autosave_ticks = 0;
            return;
        }
        let Screen::Tank(board) = &mut self.screen else {
            return;
        };
        if let Some(log) = &mut self.level_log {
            log.record(inputs);
        }
        // The level clock when this step's inputs land (a winning egg piece
        // is bought then, before the update).
        let ticks0 = board.level_ticks;
        // The board updates, then the music fades (seen in captures: a cue's
        // tick already shows one fade step).
        board.step(inputs);
        self.after_tank_step();
        let Screen::Tank(board) = &mut self.screen else {
            return;
        };
        self.music.cue(board.music, board.tank);
        if self.rules.remaster && board.music.is_none() {
            // remaster: the view picks its song from the board every frame
            // (`NativeTank.music_state`): with a threat in the tank it is
            // the alien fight, however the threat came in. Our cues give
            // the same song in play; this covers a threat that arrived
            // without one.
            let threat =
                !board.aliens.is_empty() || !board.bilaterus.is_empty() || board.boss.is_some();
            let a = &self.music.tracks[crate::music::ALIEN as usize];
            let fighting = a.playing && a.fade >= 0.0 && a.order != 0;
            if threat && !fighting {
                self.music.cue(Some(crate::sound::Music::AlienFight), board.tank);
            }
        }
        self.music.update();
        if board.level_complete {
            if board.tank == 5 {
                self.final_pets_lost = Some(board.pets_lost.len() as i32);
                if self.rules.remaster {
                    // remaster: `complete_final_boss(saved)` keeps the best.
                    let all = crate::board::FINAL_PETS.count()
                        + crate::board::FINAL_PETS_T6.count();
                    let saved = all as i32 - board.pets_lost.len() as i32;
                    self.profile.final_boss_pets = self.profile.final_boss_pets.max(saved);
                }
            }
            // A won level's save is gone (remaster `_on_level_done`).
            self.level_log = None;
            self.save_events.push(SaveEvent::Delete);
            if self.rules.remaster {
                // remaster: C50 the level's time is kept as its best (`complete_stage`).
                self.profile.record_level_time(board.tank, board.level, ticks0);
            }
            let pet = self
                .profile
                .finish_level_rules(board.tank, board.level, self.rules.remaster);
            let (rng, global_rng) = (board.rng.clone(), board.global_rng.clone());
            if self.rules.remaster && board.tank == 5 {
                // remaster: C50 no hatch screen after the final battle: the
                // ending, then CONGRATULATIONS! (`_finish_boss`). Presto and
                // the 5000 shells are already the profile's.
                let lost = self.final_pets_lost.unwrap_or(0);
                let p = &self.profile.pets;
                let store = [p[20], p[21], p[22], p[23]];
                self.screen = Screen::Ending(Box::new(crate::ending::Ending::new(lost, store)));
                return;
            }
            self.screen = Screen::Hatch(Box::new(HatchScreen {
                hatch: Hatch::new(pet),
                rng,
                global_rng,
            }));
            self.music.hatch();
        }
    }

    /// One tick of the hatch screen. Continue (once clickable) removes it
    /// and starts the next level (`App::NextLevel` → `StartLevel`).
    pub fn step_hatch(&mut self, inputs: &[HatchInput]) -> HatchOut {
        let Screen::Hatch(h) = &mut self.screen else {
            return HatchOut::default();
        };
        let HatchScreen {
            hatch,
            rng,
            global_rng,
        } = &mut **h;
        if inputs.contains(&HatchInput::Continue) && hatch.can_continue() {
            if self.rules.remaster {
                // remaster: `finish_hatch`.
                self.profile.pending_hatch = None;
            }
            if let Some(lost) = self.final_pets_lost.take() {
                // Presto's hatch screen after the final battle → the ending.
                let p = &self.profile.pets;
                let store = [p[20], p[21], p[22], p[23]];
                self.screen = Screen::Ending(Box::new(crate::ending::Ending::new(lost, store)));
                return HatchOut::default();
            }
            let (rng, global_rng) = (rng.clone(), global_rng.clone());
            let (t, l) = self.last_level;
            // A bonus round (level 6) is part of the tank's content: show
            // the bonus screen before checking the preview endpoint.
            // remaster: tank 6 is played before the final battle.
            let at = crate::profile::play_order(self.profile.tank, self.profile.level);
            if at > (t, l) && !self.profile.is_bonus_round() {
                self.screen = Screen::PreviewEnd;
                return HatchOut::default();
            }
            self.next_level(rng, global_rng);
            return HatchOut::default();
        }
        let out = hatch.update(rng, inputs.contains(&HatchInput::Held));
        self.music.update();
        out
    }

    /// One tick of the ending crawl; `click` skips it. Its music is the
    /// hatch screen's, left playing. Then the main menu.
    pub fn step_ending(&mut self, click: bool) {
        let Screen::Ending(e) = &mut self.screen else {
            return;
        };
        if e.step(click) {
            if self.rules.remaster
                && let Some(lost) = self.final_pets_lost.take()
            {
                // remaster: C50 the crawl ends on CONGRATULATIONS!, of the
                // final battle's 23 pets (`final_battle.rs` FINAL_PETS and
                // the tank-6 pets FINAL_PETS_T6).
                let total = crate::board::FINAL_PETS.count() as i32
                    + crate::board::FINAL_PETS_T6.count() as i32;
                self.screen = Screen::Notice(Notice::Congratulations {
                    saved: total - lost,
                    total,
                });
                return;
            }
            self.show_menu();
            return;
        }
        self.music.update();
    }

    /// Enter the Virtual Tank on local day `day`. Music: none (`0x54b2d0`
    /// stops all music in mode 5, `virtual-tank-screens.md`).
    pub fn open_virtual(&mut self, rng: MtRand, day: i64) {
        let now = self.virtual_tank.saved_at.max(day * 86_400);
        self.open_virtual_at(rng, day, now);
    }

    /// [`Self::open_virtual`] at Unix time `now` (the 120-s away rule,
    /// refunds).
    pub fn open_virtual_at(&mut self, rng: MtRand, day: i64, now: i64) {
        self.options = None;
        let mut s = VirtualScreen::new_at(&mut self.virtual_tank, rng, day, now);
        s.baby_suffix = self.vt_baby_suffix.clone();
        s.board.rules = self.rules;
        // The store's stock day (fixed per launch) and the specials' names.
        s.store_day = self.vt_store_day.unwrap_or(day);
        s.special_names = self.vt_special_names.clone();
        // The pets screen offers the profile's pets up to its pet limit
        // (`profile+0xb4`, `virtual-tank-screens.md#addremove-pets`).
        let limit = self.profile.pet_slots.max(0) as usize;
        s.set_pets(&self.virtual_tank, self.profile.pets, limit);
        self.screen = Screen::Virtual(Box::new(s));
        self.vt_dirty = true;
        self.music.stop_all();
    }

    /// One tick of the Virtual Tank on local day `day`. BACK returns to
    /// the main menu (the app saves on `vt_dirty`).
    pub fn step_virtual(&mut self, inputs: &[VtInput], day: i64) {
        let now = match &self.screen {
            Screen::Virtual(v) => v.now,
            _ => return,
        };
        self.step_virtual_at(inputs, day, now);
    }

    /// One tick of the Virtual Tank on local day `day` at Unix time `now`.
    pub fn step_virtual_at(&mut self, inputs: &[VtInput], day: i64, now: i64) {
        let Screen::Virtual(v) = &mut self.screen else {
            return;
        };
        // The Menu button's Options dialog covers the tank: it waits.
        if self.options.is_some() {
            self.music.update();
            return;
        }
        // Shells live in the Adventure profile (the app's autosave keeps them).
        let out = v.step_at(&mut self.virtual_tank, &mut self.profile.shells, inputs, day, now);
        // The Attractor's alien music (`0x0054c480`) and back to the VT's
        // song once the alien is gone.
        match v.board.music {
            Some(crate::sound::Music::Alien) => self.music.alien(),
            Some(crate::sound::Music::Tank) => {
                self.music.stop_all();
                self.music.play(2, 0x36, 1.0);
            }
            _ => {}
        }
        if std::mem::take(&mut v.dirty) {
            self.vt_dirty = true;
        }
        match v.music.take() {
            // A setup screen: stop all, then the menu song (2, 0).
            Some(crate::virtual_screen::VtMusic::Menu) => {
                self.music.stop_all();
                self.music.play(2, 0, 1.0);
            }
            // The board music (`0x538940`): in mode 5 it stops all music,
            // or plays the alien music while the Attractor's alien is due
            // (its countdown past the 275-tick AWOOGA) or in.
            Some(crate::virtual_screen::VtMusic::Board) => {
                let vt = &v.board.vt;
                if vt.attractor && (v.board.aliens_in() || vt.alien_countdown <= 275) {
                    self.music.alien();
                } else {
                    self.music.stop_all();
                }
            }
            None => {}
        }
        if out == VtOut::Leave {
            self.vt_dirty = true;
            self.show_menu();
            return;
        }
        self.music.update();
    }

    /// Open the story screen at `page` (outside the book: the last page
    /// read), with the title music as the remaster plays.
    fn open_story(&mut self, page: i32) {
        self.options = None;
        let s = crate::story::StoryScreen::open(&mut self.profile.story, page);
        self.screen = Screen::Story(Box::new(s));
        self.music.stop_all();
        self.music.play(2, 0x2d, 1.0);
    }

    /// One tick of the story screen; Back To Main Menu returns to the menu.
    pub fn step_story(&mut self, inputs: &[crate::story::StoryInput]) {
        let Screen::Story(s) = &mut self.screen else {
            return;
        };
        if s.step(&mut self.profile.story, inputs) {
            self.show_menu();
            return;
        }
        self.music.update();
    }

    /// The notice dialog up, if any.
    pub fn screen_notice(&self) -> Option<Notice> {
        match self.screen {
            Screen::Notice(n) => Some(n),
            _ => None,
        }
    }

    pub fn board(&self) -> Option<&Board> {
        match &self.screen {
            Screen::Tank(b) => Some(b),
            _ => None,
        }
    }
}

/// Players and saved levels (remaster port, `docs/remaster-port/players.md`).
impl Game {
    /// Set the roster the app loaded; the active player's profile becomes
    /// `profile`. At the menu, an unnamed first player is asked for a name.
    pub fn set_roster(&mut self, roster: Roster) {
        self.profile = roster.active_player().profile.clone();
        self.roster = roster;
        self.ask_name();
    }

    /// The roster with the active player's current profile in it.
    pub fn roster_synced(&self) -> Roster {
        let mut r = self.roster.clone();
        r.players[r.active].profile = self.profile.clone();
        r
    }

    /// The first-run prompt (remaster `_show_menu`): once a session, at the
    /// menu, while the only player is the unnamed placeholder.
    fn ask_name(&mut self) {
        if let Screen::Menu(m) = &mut self.screen
            && self.roster.placeholder
            && !self.asked_name
        {
            self.asked_name = true;
            m.users = Some(UserDialog::first_run());
        }
    }

    fn step_menu_dialogs(&mut self, inputs: &[MenuInput]) {
        for &i in inputs {
            let Screen::Menu(m) = &mut self.screen else {
                return;
            };
            if let Some(offer) = m.continue_offer.take() {
                match i {
                    MenuInput::Continue(0) => {
                        self.resume_level(&offer.save);
                        return;
                    }
                    MenuInput::Continue(1) => {
                        self.save_events.push(SaveEvent::Delete);
                        self.start_adventure(offer.rng, offer.global_rng);
                        return;
                    }
                    // Cancel keeps the save.
                    MenuInput::Continue(_) => {}
                    _ => m.continue_offer = Some(offer),
                }
                continue;
            }
            let MenuInput::User(u) = i else {
                continue;
            };
            let Some(mut d) = m.users.take() else {
                continue;
            };
            let mut r = self.roster.clone();
            r.players[r.active].profile = self.profile.clone();
            let from = r.active_player().id;
            let mut deleted = Vec::new();
            let out = d.step(&mut r, u, &mut deleted);
            let closed = matches!(out, UserOut::Close | UserOut::RefusedClose);
            self.profile = r.active_player().profile.clone();
            let to = r.active_player().id;
            self.roster = r;
            self.player_events
                .extend(deleted.into_iter().map(PlayerEvent::Deleted));
            if from != to {
                self.player_events.push(PlayerEvent::Switched { from, to });
            }
            if !closed {
                m.users = Some(d);
            }
        }
    }

    /// Adventure from the menu with the active player's saved level, if
    /// any (remaster `_start_adventure`): a save of the current level (any
    /// level once the game is beaten) asks CONTINUE GAME?; any other save
    /// is deleted and the level starts.
    pub fn start_adventure_with_save(
        &mut self,
        save: Option<LevelSave>,
        rng: MtRand,
        global_rng: MtRand,
    ) {
        if let Some(save) = save {
            let p = &self.profile;
            if ((save.tank, save.level) == (p.tank, p.level) || p.completed)
                && let Screen::Menu(m) = &mut self.screen
            {
                m.continue_offer = Some(Box::new(ContinueOffer {
                    save,
                    rng,
                    global_rng,
                }));
                return;
            }
            self.save_events.push(SaveEvent::Delete);
        }
        self.start_adventure(rng, global_rng);
    }

    /// Can the running level be saved (remaster `can_save`): a tank level
    /// that is neither won nor lost. Bonus rounds and other screens can't.
    pub fn can_save(&self) -> bool {
        match &self.screen {
            Screen::Tank(b) => {
                self.level_log.is_some()
                    && !b.level_complete
                    && b.dialog != Some(crate::board::Dialog::GameOver)
            }
            _ => false,
        }
    }

    /// The running level as a save, when it can be saved.
    pub fn level_save(&self) -> Option<LevelSave> {
        let (Screen::Tank(b), Some(log)) = (&self.screen, &self.level_log) else {
            return None;
        };
        self.can_save().then(|| LevelSave {
            tank: b.tank,
            level: b.level,
            log: log.clone(),
            digest: crate::level_save::digest(b),
        })
    }

    /// After each board step: a lost level's save is deleted; 30 s of
    /// unpaused play autosaves (remaster `_process`, timer reset while
    /// paused or under a dialog).
    fn after_tank_step(&mut self) {
        let Screen::Tank(b) = &self.screen else {
            return;
        };
        if b.dialog == Some(crate::board::Dialog::GameOver) {
            if self.level_log.take().is_some() {
                self.save_events.push(SaveEvent::Delete);
            }
            return;
        }
        if b.focus_paused || b.dialog.is_some() || !self.can_save() {
            self.autosave_ticks = 0;
            return;
        }
        self.autosave_ticks += 1;
        if self.autosave_ticks >= AUTOSAVE_TICKS {
            self.autosave_ticks = 0;
            if let Some(save) = self.level_save() {
                self.save_events.push(SaveEvent::Write(Box::new(save)));
            }
        }
    }

    /// Continue a saved level: rebuild its board from the saved start and
    /// replay its inputs. Returns whether the result matches the board
    /// that was saved (the digest); a mismatch means the sim changed since.
    pub fn resume_level(&mut self, save: &LevelSave) -> bool {
        let log = &save.log;
        if self.profile.completed {
            // remaster: after the game is beaten a save of any level
            // continues; the profile follows the level played.
            (self.profile.tank, self.profile.level) = (save.tank, save.level);
        }
        let board = Self::level_board(
            log.rules,
            log.difficulty,
            &log.profile,
            log.rng.clone(),
            log.global_rng.clone(),
        );
        self.running_pets = log.profile.level_pets_for(log.rules.remaster);
        self.options = None;
        self.screen = Screen::Tank(Box::new(board));
        self.music.tank(log.profile.tank, false);
        let mut new_log = LevelLog::new(&log.profile, &log.rng, &log.global_rng);
        new_log.rules = log.rules;
        new_log.difficulty = log.difficulty;
        self.level_log = Some(new_log);
        let events = self.save_events.len();
        for inputs in log.steps_inputs() {
            self.step_tank(inputs);
        }
        self.save_events.truncate(events);
        self.autosave_ticks = 0;
        match &mut self.screen {
            Screen::Tank(b) => {
                b.sounds.clear();
                crate::level_save::digest(b) == save.digest
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shop::Slot;

    #[test]
    fn finishing_1_1_hatches_stinky_then_starts_1_2_with_him() {
        let mut g = Game::new(Profile::default(), MtRand::new(1), MtRand::new(2));
        let Screen::Tank(b) = &mut g.screen else {
            unreachable!()
        };
        // Skip to the last egg piece.
        b.money = 1000;
        b.egg_count = 3;
        b.shop.reveal(Slot::EggPiece, false);
        g.step_tank(&[Input::Buy(Slot::EggPiece)]);
        let Screen::Hatch(h) = &g.screen else {
            panic!("expected the hatch screen")
        };
        assert_eq!(h.hatch.pet, 0);
        assert_eq!((g.profile.tank, g.profile.level), (1, 2));
        // Continue is ignored until it's clickable.
        g.step_hatch(&[HatchInput::Continue]);
        play_bonus_round(&mut g);
        assert!(g.board().is_none());
        while !matches!(&g.screen, Screen::Hatch(h) if h.hatch.can_continue()) {
            g.step_hatch(&[]);
        }
        g.step_hatch(&[HatchInput::Continue]);
        play_bonus_round(&mut g);
        let b = g.board().expect("level 1-2");
        assert_eq!((b.tank, b.level, b.money), (1, 2, 200));
        assert_eq!(b.pets.len(), 1);
    }

    fn feed_until_fed(g: &mut Game) {
        for _ in 0..3000 {
            if g.board().unwrap().fed {
                return;
            }
            g.step_tank(&[Input::Click { x: 300, y: 250 }]);
        }
        panic!("no fish ate");
    }

    #[test]
    fn menu_starts_adventure_and_quit_asks_first() {
        let mut g = Game::menu(Profile::default());
        assert_eq!(
            g.step_menu(&[MenuInput::Press(MenuButton::Quit)]),
            MenuOut::Stay
        );
        assert!(matches!(&g.screen, Screen::Menu(m) if m.quit_confirm));
        // Adventure is covered by the confirm.
        assert_eq!(
            g.step_menu(&[MenuInput::Press(MenuButton::Adventure)]),
            MenuOut::Stay
        );
        g.step_menu(&[MenuInput::QuitNo]);
        assert_eq!(
            g.step_menu(&[MenuInput::Press(MenuButton::Adventure)]),
            MenuOut::StartAdventure
        );
        g.start_adventure(MtRand::new(1), MtRand::new(2));
        assert_eq!(g.board().map(|b| (b.tank, b.level)), Some((1, 1)));
        g.show_menu();
        g.step_menu(&[MenuInput::Press(MenuButton::Quit)]);
        assert_eq!(g.step_menu(&[MenuInput::QuitYes]), MenuOut::Quit);
    }

    #[test]
    fn virtual_tank_from_the_menu_and_back() {
        let mut g = Game::menu(Profile::default());
        assert_eq!(
            g.step_menu(&[MenuInput::Press(MenuButton::VirtualTank)]),
            MenuOut::StartVirtual
        );
        g.open_virtual(MtRand::new(1), 20_000);
        assert!(matches!(g.screen, Screen::Virtual(_)));
        // The tank is silent (mode 5 stops all music).
        assert!(g.music.tracks.iter().all(|t| !t.playing), "no music");
        g.vt_dirty = false;
        use crate::virtual_screen::VtButton;
        g.step_virtual(&[VtInput::DialogOk], 20_000);
        // Tank Setup plays the menu song; Return stops it again.
        g.step_virtual(&[VtInput::Bar(VtButton::Tank)], 20_000);
        let menu = &g.music.tracks[crate::music::remap(2, 0).0 as usize];
        assert!(menu.playing, "menu song on Tank Setup");
        g.step_virtual(&[VtInput::SetupReturn], 20_000);
        assert!(g.music.tracks.iter().all(|t| !t.playing), "board music");
        // Menu opens Options over the tank, which waits; OK resumes.
        g.options_input(OptionsInput::Open);
        assert_eq!(g.options, Some(Options::Open));
        let ticks = |g: &Game| match &g.screen {
            Screen::Virtual(v) => v.board.tick,
            _ => 0,
        };
        let tick = ticks(&g);
        g.step_virtual(&[], 20_000);
        assert_eq!(ticks(&g), tick);
        g.options_input(OptionsInput::Ok);
        g.step_virtual(&[], 20_000);
        assert_eq!(ticks(&g), tick + 1);
        assert!(matches!(g.screen, Screen::Virtual(_)), "stays in the tank");
        g.step_virtual(&[VtInput::Bar(VtButton::Back)], 20_000);
        assert!(matches!(g.screen, Screen::Menu(_)));
        assert!(g.vt_dirty);
    }

    #[test]
    fn options_from_the_main_menu_take_its_input_until_ok() {
        let mut g = Game::menu(Profile::default());
        g.step_menu(&[MenuInput::Press(MenuButton::Options)]);
        assert_eq!(g.options, Some(Options::FromMenu));
        // Covered by the dialog: the menu's buttons don't act.
        assert_eq!(
            g.step_menu(&[MenuInput::Press(MenuButton::Adventure)]),
            MenuOut::Stay
        );
        g.options_input(OptionsInput::BackToMainMenu);
        assert_eq!(g.options, Some(Options::FromMenu), "hidden from the menu");
        g.options_input(OptionsInput::Ok);
        assert_eq!(g.options, None);
        assert_eq!(
            g.step_menu(&[MenuInput::Press(MenuButton::Adventure)]),
            MenuOut::StartAdventure
        );
    }

    #[test]
    fn options_freeze_the_board_and_leave_asks_only_once_fed() {
        let mut g = Game::new(Profile::default(), MtRand::new(1), MtRand::new(2));
        g.options_input(OptionsInput::Open);
        assert_eq!(g.options, Some(Options::Open));
        let tick = g.board().unwrap().tick;
        g.step_tank(&[]);
        assert_eq!(g.board().unwrap().tick, tick, "frozen under Options");
        g.options_input(OptionsInput::Ok);
        g.step_tank(&[]);
        assert_eq!(g.board().unwrap().tick, tick + 1);
        // A running level asks SAVE YOUR GAME? (remaster); Cancel resumes
        // play, Save writes the level and leaves (T3776), Don't save
        // deletes it (T3777).
        feed_until_fed(&mut g);
        g.options_input(OptionsInput::Open);
        g.options_input(OptionsInput::BackToMainMenu);
        assert_eq!(g.options, Some(Options::LeaveConfirm));
        g.options_input(OptionsInput::Cancel);
        assert_eq!(g.options, None, "back to the game");
        g.options_input(OptionsInput::Open);
        g.options_input(OptionsInput::BackToMainMenu);
        g.options_input(OptionsInput::Leave);
        assert!(matches!(g.screen, Screen::Menu(_)));
        assert!(matches!(g.save_events.as_slice(), [SaveEvent::Write(s)] if (s.tank, s.level) == (1, 1)));
        g.save_events.clear();
        g.start_adventure(MtRand::new(1), MtRand::new(2));
        g.options_input(OptionsInput::Open);
        g.options_input(OptionsInput::BackToMainMenu);
        g.options_input(OptionsInput::DontSave);
        assert!(matches!(g.screen, Screen::Menu(_)));
        assert_eq!(g.save_events, [SaveEvent::Delete]);
    }

    #[test]
    fn game_over_button_goes_to_the_menu_after_its_delay() {
        let mut p = Profile::default();
        p.finish_level(1, 1);
        let mut g = Game::new(p, MtRand::new(1), MtRand::new(2));
        if let Screen::Tank(b) = &mut g.screen {
            b.guppies.clear();
        }
        g.step_tank(&[]);
        assert_eq!(
            g.board().unwrap().dialog,
            Some(crate::board::Dialog::GameOver)
        );
        g.step_tank(&[Input::DismissDialog]);
        assert!(g.board().is_some(), "button delay");
        for _ in 0..crate::board::DIALOG_BUTTON_DELAY {
            g.step_tank(&[]);
        }
        g.step_tank(&[Input::DismissDialog]);
        assert!(matches!(g.screen, Screen::Menu(_)));
    }

    #[test]
    fn finishing_the_last_built_level_ends_the_preview() {
        let mut p = Profile::default();
        for l in 1..5 {
            p.finish_level(1, l);
        }
        let mut g = Game::new(p, MtRand::new(1), MtRand::new(2));
        // The mechanism under test, with the cut-off at 1-5.
        g.last_level = (1, 5);
        if let Screen::Pets(_) = g.screen {
            g.step_pets(&[PetInput::Continue]);
            g.step_pets(&[PetInput::ConfirmYes]);
        }
        let Screen::Tank(b) = &mut g.screen else {
            panic!("expected 1-5")
        };
        b.money = 100_000;
        b.egg_count = 3;
        b.shop.reveal(Slot::EggPiece, false);
        g.step_tank(&[Input::Buy(Slot::EggPiece)]);
        while !matches!(&g.screen, Screen::Hatch(h) if h.hatch.can_continue()) {
            g.step_hatch(&[]);
        }
        g.step_hatch(&[HatchInput::Continue]);
        play_bonus_round(&mut g);
        // After 1-5's hatch, the bonus screen appears (profile advanced to 2-1).
        assert!(matches!(g.screen, Screen::Bonus(_)));
        assert_eq!((g.profile.tank, g.profile.level), (2, 1));
        // The page story time shows is earned with the bonus round.
        g.story_tank = None;
        g.step_bonus(&[BonusInput::Continue]);
        assert!(matches!(g.screen, Screen::PreviewEnd));
        g.step_menu(&[MenuInput::Click]);
        assert!(matches!(g.screen, Screen::Menu(_)));
        // Adventure starts over at 1-1.
        g.start_adventure(MtRand::new(3), MtRand::new(4));
        assert_eq!(g.board().map(|b| (b.tank, b.level)), Some((1, 1)));
    }

    /// Wait out a bonus round (no clicks) if one is up.
    fn play_bonus_round(g: &mut Game) {
        while matches!(g.screen, Screen::BonusRound(_)) {
            g.step_bonus_round(&[]);
        }
    }

    #[test]
    fn bonus_screen_after_tank_1_offers_brinkley() {
        // Set up a profile that has finished levels 1-1 through 1-4.
        let mut p = Profile::default();
        for l in 1..5 {
            p.finish_level(1, l);
        }
        p.shells = 50_000;
        let mut g = Game::new(p, MtRand::new(1), MtRand::new(2));
        if let Screen::Pets(_) = g.screen {
            g.step_pets(&[PetInput::Continue]);
            g.step_pets(&[PetInput::ConfirmYes]);
        }
        // Complete 1-5 to trigger the hatch then bonus flow.
        let Screen::Tank(b) = &mut g.screen else {
            panic!("expected 1-5")
        };
        b.money = 100_000;
        b.egg_count = 3;
        b.shop.reveal(Slot::EggPiece, false);
        g.step_tank(&[Input::Buy(Slot::EggPiece)]);
        while !matches!(&g.screen, Screen::Hatch(h) if h.hatch.can_continue()) {
            g.step_hatch(&[]);
        }
        g.step_hatch(&[HatchInput::Continue]);
        play_bonus_round(&mut g);
        // The bonus screen is up, offering Brinkley for 20 000 shells.
        let Screen::Bonus(b) = &g.screen else {
            panic!("expected bonus screen")
        };
        assert_eq!(b.screen.offer, crate::bonus::Offer::Pet(20));
        assert_eq!(b.screen.price, 20_000);
        // Buy Brinkley.
        g.step_bonus(&[BonusInput::Buy]);
        assert!(g.profile.pets[20], "Brinkley owned");
        assert_eq!(g.profile.shells, 30_000);
        assert_eq!(g.profile.bonus_purchases, 1);
    }

    #[test]
    fn bonus_screen_continue_goes_to_next_tank() {
        let mut p = Profile::default();
        for l in 1..5 {
            p.finish_level(1, l);
        }
        // Raise the last level so we don't hit the preview end.
        let mut g = Game::new(p, MtRand::new(1), MtRand::new(2));
        g.last_level = (5, 5);
        if let Screen::Pets(_) = g.screen {
            g.step_pets(&[PetInput::Continue]);
            g.step_pets(&[PetInput::ConfirmYes]);
        }
        let Screen::Tank(b) = &mut g.screen else {
            panic!("expected 1-5")
        };
        b.money = 100_000;
        b.egg_count = 3;
        b.shop.reveal(Slot::EggPiece, false);
        g.step_tank(&[Input::Buy(Slot::EggPiece)]);
        while !matches!(&g.screen, Screen::Hatch(h) if h.hatch.can_continue()) {
            g.step_hatch(&[]);
        }
        g.step_hatch(&[HatchInput::Continue]);
        play_bonus_round(&mut g);
        assert!(matches!(g.screen, Screen::Bonus(_)));
        g.step_bonus(&[BonusInput::Continue]);
        // Story Time: tank 1's first page (Stinky), then the menu.
        let Screen::Story(s) = &g.screen else {
            panic!("expected the story screen")
        };
        assert_eq!((s.page, s.browse), (0, false));
        assert!(g.profile.story.has_page(0) && g.profile.story.last == 0);
        g.step_story(&[crate::story::StoryInput::Next]);
        g.step_story(&[crate::story::StoryInput::Close]);
        assert!(matches!(g.screen, Screen::Menu(_)));
        // Adventure resumes at the next tank. With 5 pets owned, the pet
        // screen appears first.
        g.start_adventure(MtRand::new(3), MtRand::new(4));
        if let Screen::Pets(_) = g.screen {
            g.step_pets(&[PetInput::Continue]);
            g.step_pets(&[PetInput::ConfirmYes]);
        }
        let b = g.board().expect("level 2-1");
        assert_eq!((b.tank, b.level), (2, 1));
    }

    /// A profile at 5-1, as after 4-5's boss reveal.
    fn final_battle_game() -> Game {
        let mut p = Profile::default();
        while (p.tank, p.level) < (5, 1) {
            if p.is_bonus_round() {
                p.advance();
            } else {
                let (t, l) = (p.tank, p.level);
                p.finish_level(t, l);
            }
        }
        Game::new(p, MtRand::new(1), MtRand::new(2))
    }

    #[test]
    fn after_4_5_comes_the_final_battle_without_a_pet_screen() {
        let g = final_battle_game();
        let b = g.board().expect("5-1 straight away");
        assert_eq!((b.tank, b.level, b.pets.len() + b.fish_pets.len()), (5, 1, 18));
        // No tank song on tank 5.
        assert!(g.music.tracks.iter().all(|t| !t.playing));
    }

    #[test]
    fn winning_5_1_unlocks_presto_then_the_ending_then_the_menu() {
        let mut g = final_battle_game();
        let shells = g.profile.shells;
        let Screen::Tank(b) = &mut g.screen else {
            unreachable!()
        };
        b.pets_lost = vec![3, 7];
        b.shop.reveal(Slot::EggPiece, false);
        g.step_tank(&[Input::Buy(Slot::EggPiece)]);
        let Screen::Hatch(h) = &g.screen else {
            panic!("expected the hatch screen")
        };
        assert_eq!(h.hatch.pet, crate::profile::PRESTO);
        assert!(g.profile.pets[crate::profile::PRESTO as usize]);
        assert_eq!(g.profile.shells, shells + 5000);
        assert!(g.profile.completed);
        assert_eq!(g.profile.times_beaten, 1);
        while !matches!(&g.screen, Screen::Hatch(h) if h.hatch.can_continue()) {
            g.step_hatch(&[]);
        }
        g.step_hatch(&[HatchInput::Continue]);
        let Screen::Ending(e) = &g.screen else {
            panic!("expected the ending")
        };
        assert_eq!(e.pets_lost, 2);
        g.step_ending(false);
        assert!(matches!(g.screen, Screen::Ending(_)));
        g.step_ending(true);
        assert!(matches!(g.screen, Screen::Menu(_)));
        // Adventure again: 1-1, keeping the pets and the completed flag.
        g.start_adventure(MtRand::new(3), MtRand::new(4));
        assert_eq!((g.profile.tank, g.profile.level), (1, 1));
        assert!(g.profile.completed && g.profile.pets[crate::profile::PRESTO as usize]);
    }

    #[test]
    fn losing_every_pet_in_5_1_is_game_over() {
        let mut g = final_battle_game();
        for _ in 0..300 {
            g.step_tank(&[]);
        }
        let Screen::Tank(b) = &mut g.screen else {
            unreachable!()
        };
        assert!(b.boss.is_some());
        b.pets.clear();
        b.fish_pets.clear();
        b.t6w.pets.clear();
        g.step_tank(&[]);
        assert_eq!(g.board().unwrap().dialog, Some(crate::board::Dialog::GameOver));
        for _ in 0..crate::board::DIALOG_BUTTON_DELAY {
            g.step_tank(&[]);
        }
        g.step_tank(&[Input::DismissDialog]);
        assert!(matches!(g.screen, Screen::Menu(_)));
    }

    #[test]
    fn bonus_screen_menu_goes_back() {
        let mut p = Profile::default();
        for l in 1..5 {
            p.finish_level(1, l);
        }
        let mut g = Game::new(p, MtRand::new(1), MtRand::new(2));
        g.last_level = (5, 5);
        if let Screen::Pets(_) = g.screen {
            g.step_pets(&[PetInput::Continue]);
            g.step_pets(&[PetInput::ConfirmYes]);
        }
        let Screen::Tank(b) = &mut g.screen else {
            panic!("expected 1-5")
        };
        b.money = 100_000;
        b.egg_count = 3;
        b.shop.reveal(Slot::EggPiece, false);
        g.step_tank(&[Input::Buy(Slot::EggPiece)]);
        while !matches!(&g.screen, Screen::Hatch(h) if h.hatch.can_continue()) {
            g.step_hatch(&[]);
        }
        g.step_hatch(&[HatchInput::Continue]);
        play_bonus_round(&mut g);
        assert!(matches!(g.screen, Screen::Bonus(_)));
        g.step_bonus(&[BonusInput::Menu]);
        assert!(
            matches!(g.screen, Screen::Story(_)),
            "story time either way"
        );
        g.step_story(&[crate::story::StoryInput::Close]);
        assert!(matches!(g.screen, Screen::Menu(_)));
        // Profile was already advanced to 2-1.
        assert_eq!((g.profile.tank, g.profile.level), (2, 1));
    }

    fn remaster_game(p: Profile) -> Game {
        let mut g = Game::menu(p);
        g.rules = Rules::REMASTER;
        g.start_adventure(MtRand::new(1), MtRand::new(2));
        g
    }

    fn lose(g: &mut Game) {
        let Screen::Tank(b) = &mut g.screen else {
            panic!("not in a tank")
        };
        b.guppies.clear();
        b.pets.clear();
        b.fish_pets.clear();
        b.t6w.pets.clear();
        g.step_tank(&[]);
        for _ in 0..crate::board::DIALOG_BUTTON_DELAY {
            g.step_tank(&[]);
        }
        g.step_tank(&[Input::DismissDialog]);
    }

    #[test]
    fn remaster_pet_screen_with_one_pet_and_a_lost_level_restarts() {
        let mut p = Profile::default();
        p.finish_level(1, 1);
        let mut g = remaster_game(p);
        assert!(matches!(&g.screen, Screen::Pets(s) if s.screen.remaster));
        g.step_pets(&[PetInput::Toggle(0)]);
        g.step_pets(&[PetInput::Continue]);
        assert_eq!(g.running_pets, vec![0]);
        assert_eq!(g.profile.picks, vec![0]);
        lose(&mut g);
        let b = g.board().expect("the level starts again");
        assert_eq!((b.tank, b.level), (1, 2));
        assert_eq!(g.running_pets, vec![0]);
    }

    #[test]
    fn remaster_tank_4_bonus_round_then_tank_6() {
        let mut g = Game::menu(Profile {
            tank: 4,
            level: 5,
            ..Profile::default()
        });
        g.rules = Rules::REMASTER;
        g.start_adventure(MtRand::new(1), MtRand::new(2));
        let Screen::Tank(b) = &mut g.screen else {
            panic!("4-5")
        };
        b.money = 100_000;
        b.egg_count = 3;
        b.shop.reveal(Slot::EggPiece, false);
        g.step_tank(&[Input::Buy(Slot::EggPiece)]);
        assert_eq!((g.profile.tank, g.profile.level), (4, 6));
        while !matches!(&g.screen, Screen::Hatch(h) if h.hatch.can_continue()) {
            g.step_hatch(&[]);
        }
        g.step_hatch(&[HatchInput::Continue]);
        assert!(matches!(&g.screen, Screen::BonusRound(r) if r.round.tank == 4));
        play_bonus_round(&mut g);
        assert_eq!((g.profile.tank, g.profile.level), (6, 1), "the remaster's tank 6");
        g.step_bonus(&[BonusInput::Continue]);
        assert!(matches!(g.screen, Screen::Story(_)), "tank 4's story page");
    }

    #[test]
    fn remaster_final_battle_ends_on_the_ending_then_congratulations() {
        let mut g = final_battle_game();
        g.rules = Rules::REMASTER;
        let Screen::Tank(b) = &mut g.screen else {
            unreachable!()
        };
        b.pets_lost = vec![1, 2];
        b.shop.reveal(Slot::EggPiece, false);
        g.step_tank(&[Input::Buy(Slot::EggPiece)]);
        assert!(matches!(g.screen, Screen::Ending(_)), "no hatch screen");
        assert!(g.profile.pets[crate::profile::PRESTO as usize]);
        g.step_ending(true);
        assert_eq!(
            g.screen_notice(),
            Some(Notice::Congratulations { saved: 21, total: 23 }),
            "the remaster's 23 pets, tank 6's included"
        );
        assert_eq!(g.profile.final_boss_pets, 21);
        g.step_notice(Some(0), MtRand::new(1), MtRand::new(2));
        assert!(matches!(g.screen, Screen::Menu(_)));
    }

    #[test]
    fn remaster_final_battle_lost_earns_relief_and_try_again_restarts() {
        let mut g = final_battle_game();
        g.rules = Rules::REMASTER;
        for _ in 0..300 {
            g.step_tank(&[]);
        }
        let Screen::Tank(b) = &mut g.screen else {
            unreachable!()
        };
        b.boss.as_mut().expect("Cyrax").health = 3000.0;
        lose(&mut g);
        assert_eq!(g.screen_notice(), Some(Notice::PetsDevoured { hp_left: 3000 }));
        assert_eq!(g.profile.relief, 1);
        g.step_notice(Some(0), MtRand::new(3), MtRand::new(4));
        let b = g.board().expect("5-1 again");
        assert_eq!((b.tank, b.boss_relief), (5, 1));
    }

    #[test]
    fn remaster_menu_store_sells_the_next_offer() {
        let mut g = Game::menu(Profile {
            shells: 20_000,
            ..Profile::default()
        });
        g.step_menu(&[MenuInput::Press(MenuButton::Store)]);
        assert!(matches!(&g.screen, Screen::Menu(m) if m.store.is_none()), "Deluxe: no store");
        g.rules = Rules::REMASTER;
        g.step_menu(&[MenuInput::Press(MenuButton::Store)]);
        g.step_menu(&[MenuInput::StoreBuy]);
        assert!(g.profile.pets[20] && g.profile.shells == 0);
        assert!(matches!(&g.screen, Screen::Menu(m) if m.store == Some(StoreDialog::Offer)));
        g.step_menu(&[MenuInput::StoreBuy]);
        assert!(matches!(&g.screen, Screen::Menu(m) if m.store == Some(StoreDialog::NotEnough)));
        g.step_menu(&[MenuInput::StoreClose]);
        assert!(matches!(&g.screen, Screen::Menu(m) if m.store.is_none()));
    }
}
