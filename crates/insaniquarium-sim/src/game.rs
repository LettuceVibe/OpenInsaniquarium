//! The Adventure flow across screens: a tank level, then the hatch screen,
//! then the next level. Owns the profile and carries the RNG streams from
//! one screen to the next (`docs/re/screens/hatch-screen.md`).

use sexy_core::rand::MtRand;

use crate::board::{Board, Input};
use crate::bonus::{BonusInput, BonusOutcome, BonusScreen};
use crate::hatch::{Hatch, HatchOut};
use crate::music::MusicState;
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
}

/// Main-menu buttons the preview acts on (`game-selector.md#buttons`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuButton {
    Adventure,
    /// "Virtual Tank" (`game-selector.md`; always available).
    VirtualTank,
    Options,
    Quit,
}

/// Main-menu state. The menu draws nothing from the sim's RNG streams
/// (game-selector.md#deviations).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MenuScreen {
    /// "Stop the insanity?" is up (dialog 0x0b).
    pub quit_confirm: bool,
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
}

/// The tank's Options dialog (`screens/options-dialog.md`): opened by the
/// Menu button, it freezes the board; Leave Game? sits on top of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Options {
    Open,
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
    Leave,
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
    /// The Virtual Tank changed since the app last saved it.
    pub vt_dirty: bool,
}

impl Game {
    /// Start Adventure at the profile's level.
    /// Starting Adventure from the menu goes through `NextLevel` too, so
    /// with more than 3 pets it opens on the pet screen.
    pub fn new(profile: Profile, rng: MtRand, global_rng: MtRand) -> Self {
        let mut g = Game::menu(profile);
        g.next_level(rng, global_rng);
        g
    }

    /// At the main menu, with the menu music (`game-selector.md#music`).
    pub fn menu(profile: Profile) -> Self {
        let mut g = Game {
            profile,
            screen: Screen::Menu(MenuScreen::default()),
            options: None,
            last_level: LAST_BUILT_LEVEL,
            music: MusicState::default(),
            final_pets_lost: None,
            virtual_tank: VirtualTank::new(0),
            vt_dirty: false,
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
        self.screen = Screen::Menu(MenuScreen::default());
        self.music.stop_all();
        self.music.play(2, 0, 1.0);
    }

    /// Adventure from the menu: the profile's level, through `NextLevel`.
    /// Past the last built level (the preview's end), Adventure starts over
    /// at 1-1 with a fresh session profile.
    pub fn start_adventure(&mut self, rng: MtRand, global_rng: MtRand) {
        if (self.profile.tank, self.profile.level) > self.last_level {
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
                        (false, MenuInput::Press(MenuButton::Options)) => {
                            self.options = Some(Options::FromMenu);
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

    /// The tank's Menu button and the Options dialog
    /// (`options-dialog.md#buttons`). Applied before the tick's board step.
    pub fn options_input(&mut self, i: OptionsInput) {
        if let (Some(Options::FromMenu), OptionsInput::Ok) = (self.options, i) {
            self.options = None;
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
            (Some(Options::Open), OptionsInput::BackToMainMenu) => {
                if b.fed {
                    self.options = Some(Options::LeaveConfirm);
                } else {
                    self.show_menu();
                }
            }
            (Some(Options::LeaveConfirm), OptionsInput::Leave) => self.show_menu(),
            (Some(Options::LeaveConfirm), OptionsInput::Cancel) => {
                self.options = Some(Options::Open);
            }
            _ => {}
        }
    }

    /// GAME OVER's button: back to the main menu, after the dialog's button
    /// delay (`framework/dialog.md#game-over-button`).
    fn game_over_continue(&mut self, inputs: &[Input]) -> bool {
        let Screen::Tank(b) = &self.screen else {
            return false;
        };
        b.dialog == Some(crate::board::Dialog::GameOver)
            && b.dialog_age >= crate::board::DIALOG_BUTTON_DELAY
            && inputs.contains(&Input::DismissDialog)
    }

    fn level_board(p: &Profile, rng: MtRand, global_rng: MtRand) -> Board {
        // TODO(spec): bonus rounds (`0x00537e20`) after each tank's 5th level.
        let mut b = Board::start_level(rng, global_rng, p.tank, p.level, &p.level_pets());
        b.owned = p.pets;
        b.times_beaten = p.times_beaten;
        b
    }

    /// `App::NextLevel` (`hatch-screen.md`): clear the chosen pets, then the
    /// pet screen when more than 3 are owned, else straight into the level.
    fn next_level(&mut self, rng: MtRand, global_rng: MtRand) {
        if self.profile.is_bonus_round() {
            // The bonus round board (remaster port), with Insaniq2 order 58
            // (requested (0, 0x0d)).
            let round = crate::bonus_round::BonusRound::new(self.profile.tank, MtRand::new(rng.clone().next_u31()));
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
        let board = Self::level_board(&self.profile, rng, global_rng);
        self.screen = Screen::Tank(Box::new(board));
        self.music.tank(self.profile.tank, false);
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
            self.profile.shells += shells;
            self.profile.advance();
            self.screen = Screen::Bonus(Box::new(BonusScreenState {
                screen: BonusScreen::new(&self.profile),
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
                BonusInput::Continue => outcome = BonusOutcome::NextLevel,
                BonusInput::Menu => outcome = BonusOutcome::Menu,
                BonusInput::Buy => {
                    b.screen.buy(&mut self.profile);
                    // The buy action restops and restarts the same track.
                    self.music.bonus();
                }
                BonusInput::Held => {}
            }
        }
        b.screen.update(inputs.contains(&BonusInput::Held));
        self.music.update();
        match outcome {
            BonusOutcome::Stay => {}
            BonusOutcome::NextLevel => {
                let (rng, global_rng) = (b.rng.clone(), b.global_rng.clone());
                let (t, l) = self.last_level;
                if (self.profile.tank, self.profile.level) > (t, l) {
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
            self.show_menu();
            return;
        }
        if self.options.is_some() {
            // Frozen under the Options dialog (`options-dialog.md#dialog`).
            return;
        }
        let Screen::Tank(board) = &mut self.screen else {
            return;
        };
        // The board updates, then the music fades (seen in captures: a cue's
        // tick already shows one fade step).
        board.step(inputs);
        self.music.cue(board.music, board.tank);
        self.music.update();
        if board.level_complete {
            if board.tank == 5 {
                self.final_pets_lost = Some(board.pets_lost.len() as i32);
            }
            let pet = self.profile.finish_level(board.tank, board.level);
            let (rng, global_rng) = (board.rng.clone(), board.global_rng.clone());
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
            if (self.profile.tank, self.profile.level) > (t, l) && !self.profile.is_bonus_round() {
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
            self.show_menu();
            return;
        }
        self.music.update();
    }

    /// Enter the Virtual Tank on local day `day`. Music: none
    /// (`docs/re`: `PlayTankMusic` stops all music in mode 5; the remaster
    /// plays Insaniq2 49→50, spec §5.8).
    pub fn open_virtual(&mut self, rng: MtRand, day: i64) {
        self.options = None;
        let s = VirtualScreen::new(&mut self.virtual_tank, rng, day);
        self.screen = Screen::Virtual(Box::new(s));
        self.vt_dirty = true;
        // remaster: Insaniq2 from order 49 (running into 50), as the
        // remaster plays; docs/re has the original stop all music here.
        self.music.stop_all();
        self.music.play(2, 0x36, 1.0);
    }

    /// One tick of the Virtual Tank on local day `day`. BACK returns to
    /// the main menu (the app saves on `vt_dirty`).
    pub fn step_virtual(&mut self, inputs: &[VtInput], day: i64) {
        let Screen::Virtual(v) = &mut self.screen else {
            return;
        };
        // Shells live in the Adventure profile (the app's autosave keeps them).
        let out = v.step(&mut self.virtual_tank, &mut self.profile.shells, inputs, day);
        if std::mem::take(&mut v.dirty) {
            self.vt_dirty = true;
        }
        if out == VtOut::Leave {
            self.vt_dirty = true;
            self.show_menu();
            return;
        }
        self.music.update();
    }

    pub fn board(&self) -> Option<&Board> {
        match &self.screen {
            Screen::Tank(b) => Some(b),
            _ => None,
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
        // Insaniq2 from order 49 (request (2, 0x36)), as the remaster plays.
        let main = &g.music.tracks[crate::music::remap(2, 0x36).0 as usize];
        assert!(main.playing && main.order == 0x31, "virtual tank song");
        g.vt_dirty = false;
        use crate::virtual_screen::VtButton;
        g.step_virtual(&[VtInput::DialogOk], 20_000);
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
        // Nothing has eaten: Back to Main Menu leaves at once.
        g.options_input(OptionsInput::Open);
        g.options_input(OptionsInput::BackToMainMenu);
        assert!(matches!(g.screen, Screen::Menu(_)));
        assert_eq!(g.options, None);
        // Once fed, it asks; Cancel returns to Options, Leave to the menu.
        g.start_adventure(MtRand::new(1), MtRand::new(2));
        feed_until_fed(&mut g);
        g.options_input(OptionsInput::Open);
        g.options_input(OptionsInput::BackToMainMenu);
        assert_eq!(g.options, Some(Options::LeaveConfirm));
        g.options_input(OptionsInput::Cancel);
        assert_eq!(g.options, Some(Options::Open));
        g.options_input(OptionsInput::BackToMainMenu);
        g.options_input(OptionsInput::Leave);
        assert!(matches!(g.screen, Screen::Menu(_)));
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
        // With 5 pets owned, the pet screen appears first.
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
        assert!(matches!(g.screen, Screen::Menu(_)));
        // Profile was already advanced to 2-1.
        assert_eq!((g.profile.tank, g.profile.level), (2, 1));
    }
}
