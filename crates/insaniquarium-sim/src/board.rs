//! The tank (`Sexy::Board`). Spec: `docs/re/sim/board.md`.
//!
//! Objects live in typed, insertion-ordered vectors that mirror the
//! original's Board vectors; update order follows `Board::RebuildZOrder`.

use sexy_core::rand::MtRand;

use crate::alien::{Alien, AlienOut, DeadAlien, Shot, Warp};
use crate::coin::{Coin, CoinStep};
use crate::event::{Event, Val, alien_event};
use crate::fish::{DeadFish, Fish, FishEnv, World};
use crate::food::{Food, FoodStep};
use crate::message::{self, HINT_BATTLE_TIP, HINT_DANGER, HINT_NEW_BREED, HINTS, Message};
use crate::pet::{NIKO, Pet, PetOut, STINKY};
use crate::shop::{EGG_DONE, Shop, Slot};
use crate::sound::{Music, Played, Sound};

// Tank 5, the final battle (remaster port): a child module, so it can use
// the board's private helpers.
#[path = "final_battle.rs"]
mod final_battle;
pub use final_battle::{FINAL_PETS, FINAL_PETS_T6};

// The Virtual Tank's board update (remaster port,
// `docs/remaster-port/virtual-tank.md`): a child module, gated on
// `Board::virtual_mode`.
#[path = "virtual_board.rs"]
mod virtual_board;
pub use virtual_board::{VT_ALIEN_KINDS, VtBoard, attractor_anchor, bubbulator_anchor};

// The remaster's update order (remaster port, cause C03): a child module,
// gated on `Rules::remaster`.
#[path = "remaster_update.rs"]
mod remaster_update;
pub use remaster_update::FishList;

// The remaster's core-loop counters and hooks (remaster port, t_10).
#[path = "remaster_core.rs"]
mod remaster_core;
// remaster: tank 6's Abyss Jaw and pets 24-28 (docs/remaster-port/tank6-jaw-pets.md).
#[path = "abyss_jaw.rs"]
pub mod abyss_jaw;
#[path = "pets_t6.rs"]
pub mod pets_t6;
pub use remaster_core::RemasterState;

#[path = "tank6_board.rs"]
mod tank6_board;
pub use tank6_board::steer as tank6_steer;

/// Player input, applied at the start of a tick.
/// A board dialog's button stays disabled until the dialog has updated this
/// many times (`MoneyDialog` slot 76 @ `0x00530a30` with 30 from
/// `WinFishApp::DoDialog`; dialog.md#button-delay).
pub const DIALOG_BUTTON_DELAY: i32 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    /// Mouse-down at board coordinates.
    Click { x: i32, y: i32 },
    /// Right-button down at board coordinates (pet-presto.md).
    RightClick { x: i32, y: i32 },
    /// Left-button up at board coordinates: closes a board dialog through
    /// its button, or picks in the PRESTO CHANGE-O dialog.
    Release { x: i32, y: i32 },
    /// Right-button up: only the PRESTO CHANGE-O dialog takes it.
    RightRelease { x: i32, y: i32 },
    /// Dismiss the current modal dialog (its default button).
    DismissDialog,
    /// Press a shop button directly (same as clicking it).
    Buy(Slot),
    /// Pause / unpause the board (focus loss or the menu; no dialog).
    SetPaused(bool),
    /// Drop food directly at `(x, y)` with delay 0, bypassing widget
    /// routing.  Used by the replay harness when a food pellet was eaten
    /// in the same tick it was dropped (instant-eat): the click position
    /// is unknown, but the food position can be recovered from the
    /// velocity change.
    DropFood { x: i32, y: i32 },
    /// The left button is still down at board coordinates (sent every
    /// tick it stays down after a `Click`): auto-feed follows it
    /// (`docs/remaster-port/story-and-autofeed.md` §2).
    Hold { x: i32, y: i32 },
    /// The left button went up: auto-feed stops.
    HoldEnd,
}

/// Modal dialogs the board can raise. While one is up the board is paused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialog {
    /// Dialog 0x10: "Your last fish has died!" (tutorial level only).
    /// Continuing adds a random guppy.
    LastFishDied,
    /// Dialog 0x11: game over.
    GameOver,
    /// Dialog 0x0e "DANGER! A vicious alien is about to enter your tank!"
    /// (tank 1-2, first wave, countdown 276).
    AlienWarning,
    /// Dialog 0x0e "BATTLE TIP" (tank 1-2, second wave).
    BattleTip,
    /// Dialog 0x0e "WARNING! A new breed of alien…" (tank 2-3).
    NewBreed,
    /// Dialog 0x13 "OUT OF MONEY!" (tutorial, money 0).
    /// TODO(spec): the loan it offers.
    OutOfMoney,
}

/// What a click did (for UI feedback).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickResult {
    Ignored,
    Bought(Slot),
    CantAfford,
    CoinCollected,
    FoodDropped,
    TooPoor,
    FoodLimit,
}

/// Behaviour switches. Defaults are the engine's: original gameplay bugs
/// fixed. `classic` restores every original behaviour that has a fix (and is
/// what trace verification runs with). See CLAUDE.md, "Bugs".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rules {
    pub classic: bool,
    /// Play like the Insaniquarium Remaster where it differs from Deluxe
    /// (its RNG draw order, update order, shop and pet rules). Off for the
    /// Deluxe replay/trace tests; the app turns it on by default. Code gated
    /// by it is marked `// remaster:` (docs/remaster-port/remaster-rules.md).
    pub remaster: bool,
}

impl Rules {
    /// Play exactly like the original (bugs included).
    pub const CLASSIC: Rules = Rules {
        classic: true,
        remaster: false,
    };
    /// Play like the remaster (its own behaviour where it differs from
    /// Deluxe; Deluxe bug fixes it shares stay on).
    pub const REMASTER: Rules = Rules {
        classic: false,
        remaster: true,
    };
}

/// Which sample Prego's births play (`0x005382c0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PregoSound {
    /// `SOUND_BABY` (0x108): the default.
    #[default]
    Baby,
    /// `SOUND_FART` (0x120): profile bit 1, "Original Prego Sound".
    Fart,
    /// `SOUND_FART2` (0x121): profile bit 6, "Ultra Prego Sound".
    Fart2,
}

#[derive(Debug, Clone)]
pub struct Board {
    pub rules: Rules,
    /// remaster: C06, how hard the board plays (alien health, egg prices).
    /// Set with [`Board::set_difficulty`]; the original's values by default.
    pub difficulty: crate::difficulty::Difficulty,
    /// Replay-only: which of this tick's effect shots draw the original's
    /// stale start delay (`alien::ArtifactPlan`). Empty in play.
    pub artifacts: crate::alien::ArtifactPlan,
    /// Profile flags `+0x84` bits 1 and 6 (cheat toggles "Original Prego
    /// Sound" and "Ultra Prego Sound"): Prego's birth sound
    /// (`0x005382c0`, pet-prego.md#update). Off by default.
    pub prego_sound: PregoSound,
    /// `board+0x3f0`
    pub money: i32,
    /// `board+0x4ac`: price of one food drop.
    pub food_price: i32,
    /// Global `0x005df58c`: pellets allowed at once (food-quantity upgrade).
    pub max_food: i32,
    /// Global `0x005e89dc`: food level for new pellets.
    pub food_level: i32,
    /// `board+0x94`
    pub paused: bool,
    /// `board+0x3c8`, `+0x3cc`
    pub tank: i32,
    pub level: i32,
    pub shop: Shop,
    /// `board+0x43c`: egg pieces + 1; the level completes at 4.
    pub egg_count: i32,
    /// Set when the last egg piece is bought (hatch screen next).
    pub level_complete: bool,
    /// `board+0x450`: money-flash countdown after a failed purchase.
    pub money_flash: i32,
    /// `board+0x444`: running-tick counter (animates button icons).
    pub level_ticks: i32,
    /// remaster: Blip has scanned this level (`blip_done`): one sonar a level.
    pub blip_done: bool,
    /// Tutorial help arrows: `+0x4b2` (buy fish), `+0x4d8` (buy egg).
    pub arrow_buy_fish: bool,
    pub arrow_buy_egg: bool,
    /// `+0x4bf`: "upgrade food quality" hint on 1-2.
    pub arrow_food_quality: bool,
    /// The modal dialog raised by the board, if any.
    pub dialog: Option<Dialog>,
    /// Board updates since the dialog opened: its button ignores clicks
    /// until [`DIALOG_BUTTON_DELAY`] (dialog.md#button-delay).
    pub dialog_age: i32,
    /// The PRESTO CHANGE-O dialog (id `0x1f`), if open. The board keeps
    /// running under it (pet-presto.md#the-petdialog-0x005355c0).
    pub pet_dialog: Option<crate::presto::PetDialog>,
    /// The profile's owned pets (`[app+0x8b8] + id`): the dialog's
    /// enabled buttons.
    pub owned: [bool; crate::profile::PET_COUNT],
    /// Paused by focus loss or the menu ("Game Paused", dialog 18): board
    /// clicks are swallowed until it's resumed.
    pub focus_paused: bool,
    /// `+0x4ee`: a fish has eaten this level ("level in progress"); Back to
    /// Main Menu asks to confirm only then (screens/options-dialog.md).
    pub fed: bool,
    /// One-time hint bytes `+0x4b0..` (message.rs): each hint dialog or
    /// one-time message is shown once per level.
    pub hints: [bool; HINTS],
    /// The message line (`board+0x118`, board.md#message-line).
    pub message: Message,
    /// `board+0xa0`: guppies in insertion order.
    pub guppies: Vec<Fish>,
    /// `board+0xa4`: carnivores (`Sexy::Oscar`), updated right after the
    /// guppies (carnivore.md).
    pub carnivores: Vec<Fish>,
    /// `+0xb4`: fish-shaped pets (`FishTypePet`); Itchy only for now.
    pub fish_pets: Vec<Fish>,
    /// `board+0xac`: food in insertion order.
    pub foods: Vec<Food>,
    /// `board+0xa8`: coins in insertion order.
    pub coins: Vec<Coin>,
    /// `board+0xec`: pearls (coin kind 15). Last in z-order, so in front of
    /// everything and updated after the other coins (pet-niko.md#the-pearl).
    pub pearls: Vec<Coin>,
    /// Meryl's rising music notes (`Coin` kind 16, list `+0xe8`).
    pub notes: Vec<Coin>,
    /// Meryl's song flag (global `0x005e89cc`): guppies drop coins every
    /// 35 ticks while it is set (pet-meryl.md).
    pub song: bool,
    /// Wadsworth's shelter (globals `0x005e89d0..d8`): his widget position
    /// as of his last update, while sheltering (pet-wadsworth.md).
    pub shelter: Option<(i32, i32)>,
    /// Guppies Angie revived this tick (indices): they join the end of the
    /// widget list and update after the pets.
    pub revived: Vec<usize>,
    /// `board+0xb0`: `OtherTypePet` pets (Stinky) in insertion order.
    pub pets: Vec<Pet>,
    /// Tutorial level (`board+0x3c8 == 1 && +0x3cc == 1`): coins rest
    /// 150 ticks instead of 20.
    pub tutorial: bool,
    /// Aliens present (`board+0xb8`/`+0xf4` non-empty); kept in sync with
    /// `aliens`.
    pub has_aliens: bool,
    /// Kind 7 inv→normal transition roar deferred to next tick.  The
    /// original's `PlaySample` runs in `Alien::Update`, one tick before
    /// the board's main loop processes sounds, so the roar appears in
    /// captures on the tick *after* the state flip.
    pub kind7_roar_pending: bool,
    /// `board+0xb8`: aliens.
    pub aliens: Vec<Alien>,
    /// `board+0xf4`: Bilateruses (wave kind 8, tank 4;
    /// remaster-port/tank4.md §4), updated after the aliens.
    pub bilaterus: Vec<crate::bilaterus::Bilaterus>,
    /// `board+0xd4`: Ultravores (`Sexy::Ultra`, tank4.md §3).
    pub ultravores: Vec<Fish>,
    /// `board+0xc0`: Breeders (`Sexy::Breeder`, tank4.md §2).
    pub breeders: Vec<Fish>,
    /// The next missile id (for a fish's `+0x98` link).
    pub next_missile_id: u32,
    /// `board+0xc4`: Guppycrunchers (`Sexy::Grubber`, guppycruncher.md).
    pub guppycrunchers: Vec<crate::guppycruncher::Guppycruncher>,
    /// `board+0xc8`: Larvæ/Beetles (`Sexy::Beetle`, type `0x1d`).
    pub larvae: Vec<crate::larva::Larva>,
    /// `board+0xcc`: Beetlemunchers (`Sexy::Gekko`, beetlemuncher.md).
    pub beetlemunchers: Vec<Fish>,
    /// `board+0xd0`: Starcatchers (`Sexy::Penta`, starcatcher.md).
    pub starcatchers: Vec<crate::starcatcher::Starcatcher>,
    /// `board+0xdc`: missiles (Stanley's balls for now).
    pub missiles: Vec<crate::missile::Missile>,
    /// `board+0xd8`: shots (click flashes, effect sparks).
    pub shots: Vec<Shot>,
    /// `board+0x9c`: dead aliens.
    pub dead_aliens: Vec<DeadAlien>,
    /// Alien waves (`alien-sylvester.md#1`): `+0x2bc` kind, `+0x2c0`
    /// countdown, `+0x2c4`, `+0x2c8` food lockout, spawn positions, count.
    pub wave_kind: i32,
    pub wave_countdown: i32,
    pub wave_2c4: i32,
    pub food_lockout: i32,
    /// Auto-feed (`+0x4ec` armed, `+0x3c0` press time): the level tick of
    /// the press that reached the feeding path, while the button is held.
    pub feed_hold: Option<i32>,
    /// Where the held button is (the last `Input::Hold`).
    pub hold_pos: (i32, i32),
    /// An `Input::Hold` came with this step's inputs: only then does the
    /// held button feed (replays, which send none, never auto-feed).
    pub hold_now: bool,
    pub wave_a: (i32, i32),
    pub wave_b: (i32, i32),
    pub waves: i32,
    /// `+0x3e4`: laser level (damage 3 × laser per hit).
    pub laser: i32,
    /// `+0x3d0`, `+0x3d4`: last shot click position.
    pub last_shot: (i32, i32),
    /// App RNG (`[app+0x7b0]`) — almost all gameplay randomness.
    pub rng: MtRand,
    /// Global RNG (`0x005eb928`).
    pub global_rng: MtRand,
    /// Logic ticks executed (`app+0x47c`).
    pub tick: u32,
    /// `board+0x28`: board update counter, the sound-throttle clock.
    pub clock: i32,
    /// `board+0x1a4`: per-sample last-played clock (sound throttling,
    /// which gates some RNG draws).
    pub sample_last: [i32; 64],
    /// Sample ids whose `sample_last` slot was stamped this tick
    /// (`sample_ready` returned true). `sim_sounds` uses this instead of
    /// `Sound::throttle_slot` so that sounds going through the board's
    /// `PlaySample` (e.g. the kind-7 transition roar) are reported even
    /// when they have no throttle slot on the enum.
    pub sample_stamps: Vec<usize>,
    /// Sounds started during the last `step` (presentation only; cleared
    /// at the start of each step).
    pub sounds: Vec<Played>,
    /// remaster: C11, one entry per fighter-pet hit this step (the
    /// remaster's per-hit "itchy" event): the length of `sounds` at the hit
    /// and whether its throttled PUNCH was played. Observation only.
    pub punch_marks: Vec<(usize, bool)>,
    /// remaster: the remaster's board event queue (`board["events"]`,
    /// event.rs). Filled only under `rules.remaster`; never cleared by the
    /// sim (the reader takes it with [`Self::take_events`]).
    pub events: Vec<crate::event::Event>,
    /// remaster: C30, Seymours that Presto changed away from: the
    /// remaster never takes them off its coin-slowing count.
    pub seymour_left: u32,
    /// Music change requested during the last `step` (presentation only).
    pub music: Option<Music>,
    /// `board+0xf0`: warp-in holes (cosmetic, no RNG).
    pub warps: Vec<Warp>,
    /// `board+0x98`: dead guppies sinking (cosmetic, no RNG).
    pub dead_fish: Vec<DeadFish>,
    /// `board+0x440`: a star potion is armed (the next tank click drops
    /// it, free); `+0x441`: its first-buy hint was shown.
    pub potion_armed: bool,
    pub potion_hint_shown: bool,
    /// `board+0x2b4`: screen-shake timer (−1 per update while non-zero).
    pub shake: i32,
    /// `+0x3d8..+0x3e0`: x of the three tank-light bands (cosmetic;
    /// board.md#tank-lighting).
    pub light_x: [f32; 3],
    /// Tank 5: Cyrax (alien kind 21, `alien-sylvester.md` `+0x110`), once
    /// he has arrived (remaster port, tank5-and-bonus.md §2.5).
    pub boss: Option<Alien>,
    /// Cyrax's summon counters (`+0x1dc`: clear ticks toward a summoned
    /// wave, `+0x1e0`: ticks toward the next mini).
    pub boss_summon: i32,
    pub boss_mini: i32,
    /// Tank 5: ids of the pets lost (remaster `pets_lost`).
    pub pets_lost: Vec<i32>,
    /// remaster: C43 Tank 5: the profile's boss relief points; Cyrax
    /// arrives with `5000 − clamp(relief − 1, 0, 20) × 125` HP (0: 5000).
    pub boss_relief: i32,
    /// Tank 5: kind-0/1 missiles homing on a pet, as (missile id, pet id).
    pub pet_targets: Vec<(u32, i32)>,
    /// Profile `+0x50` (times beaten), for tank 5's warning line.
    pub times_beaten: i32,
    /// Virtual Tank mode (the original's `app+0x87c == 5`): the board runs
    /// `virtual_board.rs`'s update instead of the Adventure one. Off for
    /// every Adventure board.
    pub virtual_mode: bool,
    /// Virtual Tank: feeder guppies (food for carnivores and
    /// Guppycrunchers; never saved).
    pub feeders: Vec<Fish>,
    /// Virtual Tank: feeder carnivores (food for Ultravores; never saved).
    pub feeder_carnivores: Vec<Fish>,
    /// Virtual Tank: the `vt_id`s of owned fish that ate during the last
    /// update, in update order.
    pub vt_meals: Vec<u32>,
    /// Virtual Tank: the board's VT fields (Bubbulator, Attractor).
    pub vt: VtBoard,
    /// remaster: C03, the last insertion number given out
    /// (`Board::stamp_new`).
    pub next_seq: u64,
    /// remaster: C03, fish eaten during the running fish pass, still due
    /// their update this tick (`None` outside the pass).
    pub ghosts: Option<Vec<(FishList, Fish)>>,
    /// remaster: the counters only the remaster's board keeps (earned
    /// money, the last click, potion kills).
    pub remaster_state: RemasterState,
    /// remaster: tank 6's board state (`board["t6"]`; `tank6.rs`). `None`
    /// on every other tank.
    pub t6: Option<Box<crate::tank6::T6Board>>,
    /// remaster: the tank-6 pets with their cores and traps, and the
    /// alien tags (`t6_world.rs`). Empty unless tank-6 pets play.
    pub t6w: crate::t6_world::T6World,
}

impl Board {
    pub fn new(rng: MtRand, global_rng: MtRand) -> Self {
        Self {
            rules: Rules::default(),
            difficulty: Default::default(),
            artifacts: Default::default(),
            prego_sound: PregoSound::Baby,
            money: 0,
            food_price: 5,
            max_food: 1,
            food_level: 0,
            paused: false,
            tank: 1,
            level: 1,
            shop: Shop::adventure(1, 1),
            egg_count: 1,
            level_complete: false,
            money_flash: 0,
            level_ticks: 0,
            blip_done: false,
            arrow_buy_fish: false,
            arrow_buy_egg: false,
            arrow_food_quality: false,
            dialog: None,
            dialog_age: 0,
            pet_dialog: None,
            owned: [false; crate::profile::PET_COUNT],
            focus_paused: false,
            fed: false,
            hints: [false; HINTS],
            message: Message::default(),
            guppies: Vec::new(),
            carnivores: Vec::new(),
            fish_pets: Vec::new(),
            foods: Vec::new(),
            coins: Vec::new(),
            pearls: Vec::new(),
            notes: Vec::new(),
            song: false,
            shelter: None,
            revived: Vec::new(),
            pets: Vec::new(),
            tutorial: false,
            has_aliens: false,
            kind7_roar_pending: false,
            aliens: Vec::new(),
            bilaterus: Vec::new(),
            ultravores: Vec::new(),
            breeders: Vec::new(),
            shots: Vec::new(),
            dead_aliens: Vec::new(),
            wave_kind: 0,
            wave_countdown: 3000,
            wave_2c4: 0,
            food_lockout: 0,
            feed_hold: None,
            hold_pos: (0, 0),
            hold_now: false,
            wave_a: (0, 0),
            wave_b: (0, 0),
            waves: 0,
            laser: 2,
            last_shot: (0, 0),
            rng,
            global_rng,
            tick: 0,
            clock: 0,
            sample_last: [i32::MIN / 2; 64],
            sample_stamps: Vec::new(),
            sounds: Vec::new(),
            punch_marks: Vec::new(),
            events: Vec::new(),
            seymour_left: 0,
            music: None,
            warps: Vec::new(),
            dead_fish: Vec::new(),
            shake: 0,
            potion_armed: false,
            potion_hint_shown: false,
            missiles: Vec::new(),
            guppycrunchers: Vec::new(),
            larvae: Vec::new(),
            beetlemunchers: Vec::new(),
            starcatchers: Vec::new(),
            next_missile_id: 1,
            light_x: [0.0; 3],
            boss: None,
            boss_summon: 0,
            boss_mini: 0,
            pets_lost: Vec::new(),
            boss_relief: 0,
            pet_targets: Vec::new(),
            times_beaten: 0,
            virtual_mode: false,
            feeders: Vec::new(),
            feeder_carnivores: Vec::new(),
            vt_meals: Vec::new(),
            vt: VtBoard::default(),
            next_seq: 0,
            ghosts: None,
            remaster_state: RemasterState::default(),
            t6: None,
            t6w: Default::default(),
        }
    }

    /// remaster: record `e` in the event queue (no effect under Deluxe).
    pub(crate) fn log(&mut self, e: crate::event::Event) {
        crate::event::log(&mut self.events, self.rules.remaster, e);
    }

    /// The queued remaster events, oldest first; the queue is left empty
    /// (`take_events`).
    pub fn take_events(&mut self) -> Vec<crate::event::Event> {
        std::mem::take(&mut self.events)
    }

    /// `Board::AddRandomGuppy` (`0x00546d70`): x, y, then the 6 ctor draws,
    /// then two more.
    pub fn add_random_guppy(&mut self) {
        let x = self.rng.next_range(520) as i32 + 20;
        let y = self.rng.next_range(265) as i32 + 105;
        let mut f = Fish::new(x, y, &mut self.rng);
        // Fish ctor: `+0x228` = tutorial level (`0x00537b80`).
        f.announces = self.tutorial;
        // The new guppy splashes in from the top: it starts at y = 30 moving
        // down fast, and the vy damping (×0.9 per tick) slows it over
        // 45..54 ticks, emitting bubbles while vy > 0 (fish-guppy.md#spawn).
        // `y` from the first draw only matters to the constructor.
        f.vy = f64::from(self.rng.next_range(5) + 18);
        f.y = 30.0;
        f.widget_y = 30;
        f.vy_damp_timer = self.rng.next_range(10) as i32 + 45;
        f.stage = 0;
        self.guppies.push(f);
        // `0x00544800` gives it a floor shadow; `Shadow::Shadow` (`0x004ec4f0`)
        // draws its y as `410 + r % 5`. Shadows are cosmetic otherwise.
        // TODO(spec): Shadow::Update, if it ever draws.
        self.shadow_draw();
    }

    /// A board at the start of an Adventure level: `Board::InitLevel` then
    /// `Board::PopulateLevel` (`sim/level-start.md`). `pets` are the owned
    /// pet ids, added in id order. TODO(spec): pets other than none.
    pub fn start_level(
        rng: MtRand,
        global_rng: MtRand,
        tank: i32,
        level: i32,
        pets: &[i32],
    ) -> Self {
        Self::start_level_with(Rules::default(), rng, global_rng, tank, level, pets)
    }

    /// [`Self::start_level`] under `rules` (the level start's draws depend
    /// on them, so they are set before it runs).
    pub fn start_level_with(
        rules: Rules,
        rng: MtRand,
        global_rng: MtRand,
        tank: i32,
        level: i32,
        pets: &[i32],
    ) -> Self {
        let mut b = Board::new(rng, global_rng);
        b.rules = rules;
        b.tank = tank;
        b.level = level;
        b.money = 200;
        b.shop = Shop::adventure(tank, level);
        b.tutorial = tank == 1 && level == 1;
        if rules.remaster {
            // remaster: C05, the guppy slot is unlocked from creation.
            b.shop.unlock_at_creation();
            // remaster: C07, the message line starts empty and idle
            // (`hint_t` 0; Deluxe's widget starts at 185).
            b.message.timer = 0;
        }
        // SetupShop's alien table, tank 1 (`alien-sylvester.md#level-setup`).
        if tank == 1 {
            (b.wave_kind, b.wave_countdown) = match level {
                1 => (0, 3000),
                2 => (1, 1750),
                3 => (2, 3000),
                _ => (3, 3000),
            };
        }
        // `Board::Board` (`0x00542150`): the three light-band x positions,
        // `r % 640` each (cosmetic, board.md#tank-lighting).
        // remaster: C01, no light-band draws (the bands start at x 0).
        if !rules.remaster {
            for x in &mut b.light_x {
                *x = b.rng.next_range(640) as f32;
            }
            b.tank_2_3_wave_table();
        }
        // Tank 4 (shop-bar.md#shop-setup, remaster-port/tank4.md §1.3): no
        // draw.
        if tank == 4 {
            b.wave_countdown = 3000;
            b.wave_kind = [3, 8, 4, 8, 8][(level.clamp(1, 5) - 1) as usize];
        }
        // Start bubble burst: (r & 3) + 3 bubbles, two draws each.
        let n = (b.rng.next_u31() & 3) + 3;
        for _ in 0..n {
            b.rng.next_range(22);
            b.rng.next_range(6);
        }
        if tank == 5 {
            b.populate_final_battle();
            // remaster: the start pets have their ids (`next_id`).
            b.stamp_new();
            return b;
        }
        // Owned pets in id order (`AddPet`), before the fish.
        for &id in pets {
            b.add_pet(id);
        }
        if tank == 6 && rules.remaster {
            // remaster: tank 6's two Bubblefin, its shop and waves.
            b.start_tank6();
            b.stamp_new();
            return b;
        }
        if tank == 4 {
            // One Breeder instead of two guppies (level-start.md step 4,
            // tank4.md §1.2): position, 6 ctor draws, its shadow; growth 2.
            let x = b.rng.next_range(520) as i32 + 20;
            let y = b.rng.next_range(265) as i32 + 105;
            let mut f = Fish::new_breeder(x, y, &mut b.rng);
            f.growth = 2;
            b.breeders.push(f);
            b.shadow_draw();
            // remaster: the Breeder button shows from tick 0 (how the
            // original reveals it is not in docs/re).
            b.shop.reveal(Slot::Breeder, false);
        } else {
            for _ in 0..2 {
                let x = b.rng.next_range(520) as i32 + 20;
                let y = b.rng.next_range(265) as i32 + 105;
                b.add_guppy_at(x, y);
            }
        }
        for g in &mut b.guppies {
            g.growth = 2;
        }
        // remaster: C01, the 2-5 / 3-2 / 3-5 wave-kind draw comes after the
        // start fish (`start_level`'s alien-type pick).
        if rules.remaster {
            b.tank_2_3_wave_table();
        }
        // The welcome line (`PopulateLevel` @ `0x00549be1`, Adventure).
        // TODO(spec): `profile+0x59` (replays after beating the game).
        let welcome = match (tank, level) {
            (1, 1) => Some(("Welcome to the Insaniquarium!", 0)),
            (1, 2) => Some(("Welcome to the next level!", 0x10)),
            (2, 1) => Some(("Welcome to the second tank! Now things get tricky!", 0x13)),
            _ => None,
        };
        // remaster: C07, no welcome line.
        if let Some((text, id)) = welcome
            && !rules.remaster
        {
            b.show_message(text, false, id);
        }
        // remaster: the start pets and fish have their ids (`next_id`).
        b.stamp_new();
        b
    }

    /// `InitLevel` → `SetupShop`, after the ctor's draws: the tank-2 and
    /// tank-3 wave tables (shop-bar.md#shop-setup). 2-5, 3-2 and 3-5 draw
    /// their kind (one app draw each); the rest are direct.
    fn tank_2_3_wave_table(&mut self) {
        let level = self.level;
        if self.tank == 2 {
            self.wave_countdown = 3000;
            self.wave_kind = match level {
                1 => 2,
                2 => 3,
                3 => 4,
                4 => 5,
                _ => (self.rng.next_u31() & 1) as i32 | 4,
            };
        }
        // Tank 3 wave table (`0x00541200`, tank-3 branch at `0x5415BE`).
        if self.tank == 3 {
            self.wave_countdown = 3000;
            self.wave_kind = match level {
                1 => 3,
                2 => (self.rng.next_u31() & 1) as i32 | 4,
                3 => 7,
                4 => 6,
                _ => (self.rng.next_u31() & 1) as i32 | 6,
            };
        }
    }

    /// The floor-shadow ctor draw (`Shadow::Shadow` @ `0x004ec4f0`: y =
    /// `410 + r % 5`) every created fish and pet but Niko makes. remaster:
    /// C02, the remaster has no shadows, so no draw (returns 410).
    fn shadow_draw(&mut self) -> i32 {
        if self.rules.remaster {
            return 410;
        }
        self.rng.next_range(5) as i32 + 410
    }

    /// A purchase's splash sound (`0x00538360`: the variant from one
    /// unthrottled draw). remaster: C02, no draw (`spawn_bought_*` makes
    /// none); the first variant plays.
    fn play_splash(&mut self) {
        let r = if self.rules.remaster {
            0
        } else {
            self.rng.next_range(3)
        };
        self.sounds.push(Sound::splash(r).into());
    }

    /// remaster: C06, play at `d`: stores it and prices the egg piece
    /// (remaster `_egg_scaled`, from this level's table price). Aliens made
    /// with [`Self::new_alien`] from now on get its health scale.
    pub fn set_difficulty(&mut self, d: crate::difficulty::Difficulty) {
        self.difficulty = d;
        let egg = Slot::EggPiece as usize;
        if self.tank <= 4 || (self.tank == 6 && self.rules.remaster) {
            let base = Shop::adventure(self.tank, self.level).price[egg];
            self.shop.price[egg] = d.egg_price(base);
        }
    }

    /// An alien of `kind` at (`x`, `y`): `Alien::new` with the
    /// difficulty's health scale (remaster `new_alien`; C06). Cyrax
    /// (kind 21) keeps his health.
    pub fn new_alien(&mut self, x: i32, y: i32, kind: i32) -> Alien {
        let mut a = Alien::new(x, y, kind, &mut self.rng);
        // remaster: every alien carries the psychosquid's heal timer
        // (`ptimer` 200, `pthr` 400); only kind 7 runs it.
        if self.rules.remaster && kind != 7 {
            (a.state_timer, a.state_period) = (200, 400);
        }
        let k = self.difficulty.hp_scale();
        if kind != 21 && k != 1.0 {
            a.health *= k;
            a.max_health *= k;
        }
        // remaster: the Abyss Jaw's skill state (`Tank6Jaw.init`), and on
        // tank 6 the alien's object id (docs/remaster-port/tank6-jaw-pets.md).
        if self.rules.remaster {
            self.t6_new_alien(&mut a);
        }
        a
    }

    /// `Board::ShowMessage` (`0x0053e950`, board.md#message-line).
    pub fn show_message(&mut self, text: &str, flash: bool, id: i32) {
        message::show(&mut self.message, &mut self.hints, text, flash, id);
    }

    /// `Board::AddPet(id, -1, -1)` (`0x00544a90`): 2 position draws, the
    /// pet ctor, then the shadow draw. Presto (19) is always flagged.
    pub fn add_pet(&mut self, id: i32) {
        self.add_pet_at(id, None, id == crate::presto::PRESTO);
    }

    /// `Board::AddPet(id, x, y, presto)`: with a position there are no
    /// position draws (Presto's change, pet-presto.md#the-change). A
    /// flagged pet keeps its position (no floor or fixed spot), starts with
    /// the 360-tick recharge (0 for Presto) and the smoke puff.
    pub fn add_pet_at(&mut self, id: i32, at: Option<(i32, i32)>, presto: bool) {
        self.add_pet_at_inner(id, at, presto);
        // remaster: the new pet takes its object id now (`Board::take_id`).
        self.stamp_new();
    }

    fn add_pet_at_inner(&mut self, id: i32, at: Option<(i32, i32)>, presto: bool) {
        use crate::presto::{PRESTO, RECHARGE};
        let (a, _b) = at.unwrap_or_else(|| {
            let a = self.rng.next_range(265) as i32 + 105;
            let b = self.rng.next_range(520) as i32 + 20;
            (a, b)
        });
        let recharge = if presto && id != PRESTO { RECHARGE } else { 0 };
        // remaster: the tank-6 pets (ids 24-28, `Tank6Pets.make`).
        if self.rules.remaster && crate::pets_t6::is_new(id) {
            let mut p = self.t6_make_pet(id, a, _b);
            p.presto = presto;
            p.c1ac = recharge;
            self.t6w.pets.push(p);
            return;
        }
        if matches!(
            id,
            STINKY | NIKO | crate::pet::CLYDE | crate::pet::RUFUS | crate::pet::RHUBARB
        ) {
            let mut p = match id {
                // The backdrop `+0x3e8` SetupShop picks per tank (`0x00541200`).
                NIKO => {
                    let backdrop = match self.tank {
                        3 => 4,
                        4 => 5,
                        5 => 6,
                        t => t,
                    };
                    let mut p = Pet::niko(a, _b, backdrop, &mut self.rng);
                    // remaster: C26, the ctor keeps its position; only a
                    // spawn moves him to the tank's home spot (NIKO_HOME).
                    if self.rules.remaster {
                        let home = match self.tank {
                            1 => Some((96, 250)),
                            2 => Some((175, 163)),
                            3 => Some((145, 260)),
                            4 => Some((67, 185)),
                            5 => Some((160, 176)),
                            // remaster: tank 6.
                            6 => Some((40, 300)),
                            _ => None,
                        };
                        let (x, y) = home.filter(|_| at.is_none()).unwrap_or((a, _b));
                        (p.x, p.y, p.widget_x, p.widget_y) = (f64::from(x), f64::from(y), x, y);
                    }
                    p
                }
                crate::pet::CLYDE => Pet::clyde(a, _b, &mut self.rng),
                crate::pet::RUFUS => Pet::rufus(a, _b, &mut self.rng),
                crate::pet::RHUBARB => Pet::rhubarb(a, _b, &mut self.rng),
                _ => Pet::stinky(a, _b, &mut self.rng),
            };
            p.remaster = self.rules.remaster;
            if presto {
                // The ctor's floor y and Niko's fixed spot (`0x004d89f0`)
                // only apply to unflagged pets. remaster: C30, the ctor's
                // floor y applies to Presto's forms too.
                if !self.rules.remaster {
                    (p.x, p.y) = (f64::from(a), f64::from(_b));
                    (p.widget_x, p.widget_y) = (a, _b);
                }
                p.presto = true;
                p.countdown_1ac = recharge;
            }
            // Niko gets no shadow (`0x00544800` skips pet id 1), so no draw:
            // `tank1-3_full_01` starts with 3 shadows for 2 guppies + Stinky.
            // The others' type-1 Shadow ctor draws its floor y (`board.md#shadows`).
            if id != NIKO {
                p.shadow_y = self.shadow_draw();
            }
            self.pets.push(p);
            return;
        }
        // `FishTypePet` (pet-itchy.md#construction): `Fish::Init`'s 6 draws,
        // the id's ctor branch, then the shadow (one draw for every type).
        let rng = &mut self.rng;
        let mut f = match id {
            crate::itchy::PREGO => Fish::new_prego(a, _b, rng),
            crate::itchy::VERT => Fish::new_vert(a, _b, rng),
            crate::itchy::ZORF => Fish::new_zorf(a, _b, rng),
            crate::itchy::AMP => Fish::new_amp(a, _b, rng),
            crate::itchy::GASH => Fish::new_gash(a, _b, rng, presto),
            crate::itchy::ANGIE => Fish::new_angie(a, _b, rng),
            crate::itchy::BLIP => Fish::new_blip(a, _b, rng),
            crate::itchy::NIMBUS => Fish::new_nimbus(a, _b, rng),
            crate::itchy::SEYMOUR => Fish::new_seymour(a, _b, rng),
            crate::itchy::SHRAPNEL => Fish::new_shrapnel(a, _b, rng),
            crate::itchy::GUMBO => Fish::new_gumbo(a, _b, rng),
            crate::itchy::WADSWORTH => Fish::new_wadsworth(a, _b, rng),
            crate::itchy::MERYL => Fish::new_meryl(a, _b, rng),
            PRESTO => Fish::new_presto(a, _b, rng),
            crate::itchy::ITCHY => Fish::new_itchy(a, _b, rng),
            crate::itchy::BRINKLEY => Fish::new_brinkley(a, _b, rng),
            crate::itchy::NOSTRADAMUS => Fish::new_nostradamus(a, _b, rng),
            crate::itchy::STANLEY => Fish::new_stanley(a, _b, rng),
            crate::itchy::WALTER => Fish::new_walter(a, _b, rng),
            // TODO(spec): pets 20–23 (bonus-pets-plan.md).
            _ => {
                self.shadow_draw();
                return;
            }
        };
        f.presto = presto;
        f.recharge = recharge;
        if self.rules.remaster && id == crate::itchy::MERYL {
            // remaster: C34, `new_fish_pet` clears Meryl's blink flag, so
            // her first cel-0 tick draws the blink roll.
            f.blink = false;
        }
        self.fish_pets.push(f);
        self.shadow_draw();
    }

    /// The pet id of fish pet `f` (`+0x234`).
    pub fn fish_pet_id(f: &Fish) -> i32 {
        use crate::fish::FishKind as K;
        use crate::itchy::*;
        match f.kind {
            K::Prego => PREGO,
            K::Vert => VERT,
            K::Zorf => ZORF,
            K::Meryl => MERYL,
            K::Wadsworth => WADSWORTH,
            K::Seymour => SEYMOUR,
            K::Shrapnel => SHRAPNEL,
            K::Gumbo => GUMBO,
            K::Blip => BLIP,
            K::Nimbus => NIMBUS,
            K::Amp => AMP,
            K::Gash => GASH,
            K::Angie => ANGIE,
            K::Presto => crate::presto::PRESTO,
            K::Brinkley => BRINKLEY,
            K::Nostradamus => NOSTRADAMUS,
            K::Stanley => STANLEY,
            K::Walter => WALTER,
            _ => ITCHY,
        }
    }

    /// `0x004f2650`: false (and BUZZER + "Recharging..." over the widget)
    /// while a Presto pet is recharging.
    fn presto_ready(&mut self, recharge: i32, wx: i32, wy: i32, w: i32) -> bool {
        if recharge < 1 {
            return true;
        }
        self.play(0x112, Sound::Buzzer);
        // `0x005444e0`: a kind-16 rising `Coin` carrying the text in
        // colour 2, which puts it on the `+0xec` list (`AddGameObject`
        // @ `0x00543182`). It isn't mouse-visible.
        let mut c = Coin::new(wx + w / 2 - 20, wy - 10, 16);
        c.text = Some("Recharging...");
        c.colour = 2;
        self.pearls.push(c);
        false
    }

    /// A right-click in the tank (`0x0053bfb0`, pet-presto.md#how-a-right-
    /// click-reaches-him): the first Presto-flagged pet under the point
    /// gets it, else the glass is tapped.
    fn right_click(&mut self, x: i32, y: i32) {
        // TODO(spec): a right-click on a shop button.
        if self.shop.hit(x, y).is_some() {
            return;
        }
        // remaster: C43, Presto's menu lists the owned pets other than
        // Presto (id 19); with none it does not open (`_presto_menu`).
        let no_menu =
            self.rules.remaster && !(0..self.owned.len()).any(|id| id != 19 && self.owned[id]);
        let hit =
            |wx: i32, wy: i32, w: i32| (wx..wx + w).contains(&x) && (wy..wy + 80).contains(&y);
        if let Some(i) = self
            .fish_pets
            .iter()
            .position(|f| f.presto && hit(f.widget_x, f.widget_y, f.widget_w()))
        {
            let f = &self.fish_pets[i];
            let (r, wx, wy, w) = (f.recharge, f.widget_x, f.widget_y, f.widget_w());
            if no_menu {
                return;
            }
            if self.presto_ready(r, wx, wy, w) {
                self.pet_dialog = Some(crate::presto::PetDialog::new());
            }
            return;
        }
        if let Some(i) = self
            .pets
            .iter()
            .position(|p| p.presto && hit(p.widget_x, p.widget_y, 80))
        {
            let p = &self.pets[i];
            let (r, wx, wy) = (p.countdown_1ac, p.widget_x, p.widget_y);
            if no_menu {
                return;
            }
            if self.presto_ready(r, wx, wy, 80) {
                self.pet_dialog = Some(crate::presto::PetDialog::new());
            }
            return;
        }
        // The board itself only passes right-clicks below y 40
        // (`0x00543f00`); objects pass theirs wherever they are.
        if y > 40 {
            self.sounds.push(Sound::TapGlass.into());
        }
    }

    /// A pick in the PRESTO CHANGE-O dialog (`0x0054b450` → slot 73,
    /// pet-presto.md#the-change): the first Presto pet (`0x00539540`) is
    /// replaced by a new, flagged pet `n` at its widget position.
    pub fn presto_change(&mut self, n: i32) {
        let fish = self.fish_pets.iter().position(|f| f.presto);
        let (old_id, recharge, wx, wy, w, at) = if let Some(i) = fish {
            let f = &self.fish_pets[i];
            (
                Self::fish_pet_id(f),
                f.recharge,
                f.widget_x,
                f.widget_y,
                f.widget_w(),
                (f.x, f.y),
            )
        } else if let Some(i) = self.pets.iter().position(|p| p.presto) {
            let p = &self.pets[i];
            (p.id, p.countdown_1ac, p.widget_x, p.widget_y, 80, (p.x, p.y))
        } else {
            // remaster: Presto in a tank-6 pet's form (`presto_morph`).
            if self.rules.remaster
                && let Some(k) = self.t6w.pets.iter().position(|p| p.presto)
                && n != self.t6w.pets[k].pet
            {
                self.t6_presto_morph(k, n);
            }
            return;
        };
        if n == old_id {
            return;
        }
        if recharge >= 1 {
            // remaster: `presto_morph` queues "recharging" at the pet.
            self.log(Event::at("recharging", at.0, at.1));
        }
        if !self.presto_ready(recharge, wx, wy, w) {
            return;
        }
        self.play(0x122, Sound::Grow);
        let (nf, np, n6) = (self.fish_pets.len(), self.pets.len(), self.t6w.pets.len());
        self.add_pet_at(n, Some((wx, wy)), true);
        // remaster: "presto" at the new pet.
        let new_at = if self.fish_pets.len() > nf {
            self.fish_pets.last().map(|f| (f.x, f.y))
        } else if self.pets.len() > np {
            self.pets.last().map(|p| (p.x, p.y))
        } else if self.t6w.pets.len() > n6 {
            self.t6w.pets.last().map(|p| (p.x, p.y))
        } else {
            None
        };
        if let Some((x, y)) = new_at {
            self.log(Event::at("presto", x, y));
        }
        // remaster: the new pet is marked as made by a change (`c230`).
        if self.rules.remaster
            && self.fish_pets.len() > nf
            && let Some(f) = self.fish_pets.last_mut()
        {
            f.changed = true;
        }
        // Remove the old pet (`0x00541d90`); its shadow goes with it.
        if let Some(i) = fish {
            let old = self.fish_pets.remove(i);
            // Between Presto and Walter the punch count and tired timer
            // carry over (`0x004f8a56`, pet-walter.md#construction).
            use crate::fish::FishKind as K;
            if matches!(
                (old.kind, n),
                (K::Walter, crate::presto::PRESTO) | (K::Presto, crate::itchy::WALTER)
            ) && let Some(new) = self.fish_pets.last_mut()
            {
                new.punches = old.punches;
                new.tired = old.tired;
            }
            // `0x004d6250`: a sheltering Wadsworth releases his guppies,
            // Meryl's song stops.
            // remaster: C30, a change undoes neither the shelter nor the
            // Seymour count.
            match old.kind {
                crate::fish::FishKind::Wadsworth if self.rules.remaster => {}
                crate::fish::FishKind::Seymour if self.rules.remaster => self.seymour_left += 1,
                crate::fish::FishKind::Wadsworth if old.blink => self.shelter = None,
                crate::fish::FishKind::Meryl => self.song = false,
                _ => {}
            }
        } else if let Some(i) = self.pets.iter().position(|p| p.presto) {
            self.pets.remove(i);
        }
    }

    /// Amp's zap (`0x004fb680`, pet-amp.md#the-zap): every live guppy dies
    /// (a corpse that updates this tick) and drops a $200 kind-5 coin (up
    /// to the cap), with a spark each; a free guppy if the tank is empty.
    fn amp_zap(&mut self, amp: usize) {
        let n = self.guppies.len() as i32;
        let cap = ((n - 20) / 2 + 20).max(20);
        let victims = std::mem::take(&mut self.guppies);
        for (i, g) in victims.iter().enumerate() {
            // Made in input handling, before the object pass: the pass gives
            // it its first update this tick.
            self.dead_fish.push(DeadFish::from_fish(g));
            if (i as i32) < cap {
                // remaster: C33, the diamond sits at the guppy's own corner.
                let (dx, dy) = if self.rules.remaster { (0.0, 0.0) } else { (15.0, 10.0) };
                self.coins
                    .push(Coin::new((g.x + dx) as i32, (g.y + dy) as i32, 5));
            }
            if self.rules.remaster {
                // remaster: C04, three bare draws per victim; they make
                // its spark here.
                let kind = self.rng.next_range(3) as i32 + 3;
                let delay = self.rng.next_range(3) as i32;
                let r = self.rng.next_range(200) as i32 + 50;
                if self.shots.len() < 20 {
                    self.shots.push(Shot {
                        kind,
                        delay,
                        age: 0,
                        frame: 0,
                        r,
                        widget_x: g.x as i32,
                        widget_y: g.y as i32,
                    });
                }
                continue;
            }
            let s = self.rng.next_range(3) as i32 + 3;
            self.add_effect_shot(g.x as i32, g.y as i32, s);
        }
        // remaster: C04, the free guppy comes only when no fish of any
        // kind is left.
        let empty = if self.rules.remaster {
            self.no_fish()
        } else {
            self.guppies.is_empty() && self.carnivores.is_empty()
        };
        // TODO(spec): id-21 pets the zap also takes.
        if empty {
            self.add_random_guppy();
        }
        self.play(0x119, Sound::Eel1);
        // remaster: C41, the zap plays no death sound.
        if !victims.is_empty() && !self.rules.remaster {
            self.play(0x117, Sound::Die);
        }
        let f = &mut self.fish_pets[amp];
        f.coin_interval += 200;
        f.coin_timer = -20;
        f.clicks = 0;
        // remaster: the zap queues "amp_boom" at Amp (the view's boom).
        let (x, y) = (f.x, f.y);
        self.log(Event::at("amp_boom", x, y));
    }

    /// `Board::AddGuppyAt` (`0x00546ef0`): constructed in place, plus shadow.
    pub fn add_guppy_at(&mut self, x: i32, y: i32) {
        let mut f = Fish::new(x, y, &mut self.rng);
        f.announces = self.tutorial;
        self.guppies.push(f);
        self.shadow_draw();
    }

    /// No fish of any kind is left (the remaster's `has_fish` is false):
    /// guppies, carnivores, Breeders, Ultravores, Starcatchers,
    /// Guppycrunchers and Beetlemunchers. Pets don't count.
    pub fn no_fish(&self) -> bool {
        self.guppies.is_empty()
            && self.carnivores.is_empty()
            && self.breeders.is_empty()
            && self.ultravores.is_empty()
            && self.starcatchers.is_empty()
            && self.guppycrunchers.is_empty()
            && self.beetlemunchers.is_empty()
    }

    /// Any alien or Bilaterus is in (`0x004da780`: `+0xb8`/`+0xf4`).
    pub fn aliens_in(&self) -> bool {
        !self.aliens.is_empty() || !self.bilaterus.is_empty()
    }

    /// Fish list `l` (missile targets etc.): 0 guppies, 1 carnivores, 2
    /// Ultravores, 3 Breeders.
    fn fish_list(&self, l: u8) -> &Vec<Fish> {
        match l {
            0 => &self.guppies,
            1 => &self.carnivores,
            2 => &self.ultravores,
            _ => &self.breeders,
        }
    }

    fn fish_list_mut(&mut self, l: u8) -> &mut Vec<Fish> {
        match l {
            0 => &mut self.guppies,
            1 => &mut self.carnivores,
            2 => &mut self.ultravores,
            _ => &mut self.breeders,
        }
    }

    /// Every fish that can be prey (guppies, carnivores, Ultravores,
    /// Breeders), mutably.
    fn all_fish_mut(&mut self) -> impl Iterator<Item = &mut Fish> {
        self.guppies
            .iter_mut()
            .chain(self.carnivores.iter_mut())
            .chain(self.ultravores.iter_mut())
            .chain(self.breeders.iter_mut())
    }

    /// Board mouse-down, normal food-drop path. Spec: food.md#dropping-food.
    pub fn click(&mut self, x: i32, y: i32) -> ClickResult {
        self.click_touch(x, y, 0)
    }

    /// remaster: [`Self::click`] from a touch screen (the view's
    /// `TOUCH_SLOP`): coin and pearl hit boxes grow by `slop` pixels on
    /// every side (`mouse_down`'s `slop`). Nothing else changes.
    pub fn click_touch(&mut self, x: i32, y: i32, slop: i32) -> ClickResult {
        // A new press re-arms auto-feed only if it reaches the feeding path.
        self.feed_hold = None;
        // Shop buttons are top-level widgets: they take the click first and
        // purchase on mouse-down (shop-bar.md#input-path). remaster: C43,
        // they are the view's, not the board's (`Self::apply_inputs`).
        if !self.rules.remaster
            && !self.virtual_mode
            && let Some(slot) = self.shop.hit(x, y)
        {
            return self.purchase(slot);
        }
        // remaster: a Virtual Tank board feeds in tank 5 too (`mouse_down`).
        if self.tank == 5 && !(self.rules.remaster && self.virtual_mode) {
            return self.final_battle_click(x, y, slop);
        }
        // Coins are above the pets in z-order: a coin under the cursor takes
        // the click before a charged Amp does.
        let coin_on_top = self.coins.iter().any(|c| !c.collected && c.hit_slop(x, y, slop));
        // remaster: on tank 6 a click no coin takes may harvest a pearl
        // (`mouse_down` → `click_pearl`), before pets and the laser.
        if !coin_on_top && self.tank == 6 && self.rules.remaster && self.t6_click_pearl(x, y, slop) {
            return ClickResult::CoinCollected;
        }
        if !coin_on_top {
            // A charged Amp is mouse-visible and sits above the guppies
            // (`+0xb4`; pet-amp.md#clicks): clicks 1 and 2 crackle, the third
            // zaps the tank.
            if let Some(i) = self
                .fish_pets
                .iter()
                .rposition(|f| f.amp_charged() && f.amp_hit(x, y))
            {
                if self.fish_pets[i].clicks < 2 {
                    self.fish_pets[i].clicks += 1;
                    if self.rules.remaster {
                        // remaster: C41, the crackle is not throttled.
                        self.sounds.push(Sound::Eel3.into());
                    } else {
                        self.play(0x11b, Sound::Eel3);
                    }
                } else {
                    self.amp_zap(i);
                }
                return ClickResult::Ignored;
            }
            // remaster: C29, the remaster's `_pet_click` for Walter.
            if self.rules.remaster {
                if let Some(r) = self.walter_click_remaster(x, y) {
                    return r;
                }
            } else
            // Walter is mouse-visible: a click on him punches, unless he's
            // busy, turning or tired, when it falls through to the tank
            // (pet-walter.md#clicks-slot-54-0x004fbe20--0x004fb680).
            if let Some(i) = self
                .fish_pets
                .iter()
                .rposition(|f| f.kind == crate::fish::FishKind::Walter && f.walter_hit(x, y))
                && let Some(punched) = self.fish_pets[i].walter_punch()
            {
                if punched {
                    self.play(0x136, Sound::Sfx);
                }
                return ClickResult::Ignored;
            }
        }
        // With aliens present, a click on a coin collects it, and is also a
        // shot if it lands inside an alien (`alien-sylvester.md#41`). With
        // only missiles left (the Destructor dead), clicks stay shots
        // (alien-kind5.md#41).
        // A Bilaterus-only wave fires the laser too (tank4.md §4.5).
        if self.aliens_in() || self.missiles.iter().any(|m| m.kind <= 1) {
            // Pearls are front-most widgets: checked before regular coins
            // (pet-niko.md#the-pearl). The pearl collect sound fires before
            // the shot sound (observed in tank3-5_full_01 tick 5404).
            if let Some(i) = self
                .pearls
                .iter()
                .rposition(|c| !c.collected && c.kind != 16 && c.hit_slop(x, y, slop))
            {
                if !self.pearls[i].collected {
                    self.pearls[i].collect();
                    for p in self.pets.iter_mut().filter(|p| p.id == NIKO) {
                        p.pearl_taken = true;
                    }
                    let n = self.sounds.len();
                    self.play(Sound::Pearl.sample_id(), Sound::Pearl);
                    let (kind, cx, cy) = (self.pearls[i].kind, self.pearls[i].x, self.pearls[i].y);
                    self.log_coin(kind, cx, cy, n);
                }
                let in_missile = self.missiles.iter().any(|m| {
                    m.kind <= 1
                        && (m.widget_x..m.widget_x + 80).contains(&x)
                        && (m.widget_y..m.widget_y + 80).contains(&y)
                });
                if in_missile || self.aliens.iter().any(|a| a.contains(x, y)) {
                    self.shoot(x, y);
                }
                return ClickResult::CoinCollected;
            }
            if let Some(i) = self.coins.iter().rposition(|c| !c.collected && c.hit_slop(x, y, slop)) {
                // A click inside an alien's or a missile's widget is also a
                // shot (`0x00539d40`, alien-kind5.md#41).
                let in_missile = self.missiles.iter().any(|m| {
                    m.kind <= 1
                        && (m.widget_x..m.widget_x + 80).contains(&x)
                        && (m.widget_y..m.widget_y + 80).contains(&y)
                });
                if in_missile || self.aliens.iter().any(|a| a.contains(x, y)) {
                    self.shoot(x, y);
                }
                let c = &mut self.coins[i];
                if !c.collected {
                    c.collect();
                    let (kind, cx, cy) = (c.kind, c.x, c.y);
                    self.collect_coin_sound(kind, cx, cy);
                }
                return ClickResult::CoinCollected;
            }
            // remaster: while an Abyss Jaw sucks, clicks drop free food
            // (`Tank6Jaw.suction_active` in `mouse_down`).
            if self.rules.remaster && self.boss.is_none() && self.jaw_suction_active() {
                if (31..587).contains(&x) && (61..400).contains(&y) {
                    self.spawn_food(x - 10, y - 10, 0);
                    self.note_click();
                }
                return ClickResult::Ignored;
            }
            return self.shoot(x, y);
        }
        // Pearls are the front-most widgets (pet-niko.md#the-pearl).
        if let Some(i) = self
            .pearls
            .iter()
            .rposition(|c| !c.collected && c.kind != 16 && c.hit_slop(x, y, slop))
        {
            if !self.pearls[i].collected {
                self.pearls[i].collect();
                for p in self.pets.iter_mut().filter(|p| p.id == NIKO) {
                    p.pearl_taken = true;
                }
                let n = self.sounds.len();
                self.play(Sound::Pearl.sample_id(), Sound::Pearl);
                let (kind, cx, cy) = (self.pearls[i].kind, self.pearls[i].x, self.pearls[i].y);
                self.log_coin(kind, cx, cy, n);
            }
            return ClickResult::CoinCollected;
        }
        // Widgets on top get the click first: coins are in front of fish
        // and food (z-order), last-added on top. A collected coin no longer
        // takes clicks (`0x004e51f0` clears its widget's mouse flag `+0x55`;
        // `zoo_e_01` tick 5383: a click on a flying coin fed the guppy
        // under it).
        // TODO(spec): pets, fish clicks.
        if let Some(i) = self.coins.iter().rposition(|c| !c.collected && c.hit_slop(x, y, slop)) {
            let c = &mut self.coins[i];
            if !c.collected {
                c.collect();
                let (kind, cx, cy) = (c.kind, c.x, c.y);
                self.collect_coin_sound(kind, cx, cy);
            }
            return ClickResult::CoinCollected;
        }
        // A potion (food kind 2) is mouse-visible: in front of the board,
        // behind the guppies in z-order; a guppy click over it also picks
        // it up first (`0x00539f30`). Either way the first potion in list
        // order under the point (pet-nostradamus.md#the-potion-food-kind-2).
        if let Some(i) = self
            .foods
            .iter()
            .position(|f| f.kind == 2 && !f.carried && f.hit(x, y))
        {
            self.foods[i].carried = true;
            self.play_collect_sound(1);
            return ClickResult::CoinCollected;
        }
        // Food lockout after a kill only covers clicks within 50 px of the
        // last shot; a click elsewhere ends it (`0x00543972`). This is in the
        // board's own handler: clicks a coin or pearl takes don't reach it.
        // TODO(spec): whether a guppy's own handler checks it.
        if self.food_lockout > 0 {
            // 32-bit ints that wrap (`IMUL` at `0x0054398e`): the last shot
            // can still hold its uninitialised value (seen in a 2-3 capture).
            let dx = self.last_shot.0.wrapping_sub(x);
            let dy = self.last_shot.1.wrapping_sub(y);
            if dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy)) > 2500 {
                self.food_lockout = 0;
            }
        }
        // The press reached the feeding path (the board's or a guppy's):
        // holding the button now auto-feeds (`+0x4ec = 1`, `+0x3c0` = now;
        // food.md#clicking-on-a-guppy step 6).
        self.feed_hold = Some(self.level_ticks);
        self.hold_pos = (x, y);
        // remaster: the press is held (`mouse_down`); its time is stamped.
        self.note_click();
        // Guppies are next in z-order (the last one on top): a click on one
        // drops food through its own handler (food.md#clicking-on-a-guppy).
        if let Some(i) = self.guppies.iter().rposition(|f| {
            (0..80).contains(&(x - f.widget_x)) && (0..80).contains(&(y - f.widget_y))
        }) {
            return self.click_guppy(i, x, y);
        }
        if !(31..=586).contains(&x) || !(61..=399).contains(&y) || self.food_lockout > 0 {
            return ClickResult::Ignored;
        }
        // An armed star potion drops for free (`0x00543b68`); so does every
        // Virtual Tank pellet (`0x00540b30` in mode 5).
        if !self.potion_armed && !self.virtual_mode {
            if self.money < self.food_price {
                // TODO(spec): buzzer, money flash and "out of money" handling.
                return ClickResult::TooPoor;
            }
            self.money -= self.food_price;
        }
        self.add_food_delay(x - 10, y - 10, 0)
    }

    /// Hold-to-auto-feed (`docs/remaster-port/story-and-autofeed.md` §2).
    /// remaster: `NativeTank.update_board`'s held-mouse drop — every
    /// `16 − max_food` level ticks, once 200 ms (more than 7 ticks) have
    /// passed since the press, inside the tank, paid silently (coins in
    /// flight count), one pellet with edible delay 20. docs/re has the
    /// original's state (`+0x4ec`, `+0x3c0`) but not its timing.
    fn auto_feed(&mut self) {
        let Some(pressed) = self.feed_hold.filter(|_| self.hold_now) else {
            return;
        };
        let (x, y) = self.hold_pos;
        let period = (16 - self.max_food).max(1);
        if self.level_ticks % period != 0
            || (self.level_ticks - pressed) * 28 <= 200
            || !(31..=586).contains(&x)
            || !(61..=399).contains(&y)
        {
            return;
        }
        if !self.potion_armed {
            if self.money < self.food_price
                && self.money + self.pending_coin_value() < self.food_price
            {
                return;
            }
            self.money -= self.food_price;
        }
        self.add_food_delay(x - 10, y - 10, 20);
    }

    /// `Fish` mouse-down (slot 55 @ `0x004e4c10`, food.md#clicking-on-a-
    /// guppy): drop food where the guppy was clicked; a click on its body
    /// makes the pellet inedible for a while.
    fn click_guppy(&mut self, i: usize, x: i32, y: i32) -> ClickResult {
        // No pellet while a missile (a Stanley ball) is in the tank
        // (`food.md#clicking-on-a-guppy-fish-mouse-down-slot-55-0x004e4c10`).
        if !self.missiles.is_empty() {
            return ClickResult::Ignored;
        }
        let f = &self.guppies[i];
        let (lx, ly) = (x - f.widget_x, y - f.widget_y);
        let (ax, ay) = (f64::from(lx) + f.x, f64::from(ly) + f.y);
        if !(ax < 587.0 && ax > 30.0 && ay < 400.0 && ay > 60.0) {
            return ClickResult::Ignored;
        }
        let (fx, fy) = ((ax - 10.0) as i32, (ay - 10.0) as i32);
        let delay = if (10..=70).contains(&lx) && (10..=70).contains(&ly) {
            (70 - ly) / 2
        } else {
            0
        };
        // The Virtual Tank's pellets are free (`0x00540b30` returns at once
        // in mode 5, virtual-tank-screens.md#clicks-on-the-tank).
        if !self.virtual_mode {
            if self.money < self.food_price {
                // TODO(spec): buzzer, money flash and "out of money" handling.
                return ClickResult::TooPoor;
            }
            self.money -= self.food_price;
        }
        self.add_food_delay(fx, fy, delay)
    }

    /// A click with Gus first: no price, a pellet at (x − 10, y − 10),
    /// edible after 20 ticks if dropped near his middle (`0x004d46f0`).
    fn feed_gus(&mut self, x: i32, y: i32) -> ClickResult {
        if !(31..=586).contains(&x) || !(61..=379).contains(&y) {
            return ClickResult::Ignored;
        }
        let (acx, acy) = (self.aliens[0].widget_x.wrapping_add(80), self.aliens[0].widget_y.wrapping_add(80));
        let near = x - 35 < acx && acx < x + 75 && y - 35 < acy && acy < y + 75;
        // remaster: Gus's free food stamps the click time.
        self.note_click();
        self.add_food_delay(x - 10, y - 10, if near { 20 } else { 0 })
    }

    /// Board mouse-down with aliens present.
    pub fn shoot(&mut self, x: i32, y: i32) -> ClickResult {
        // Gus first in the list: the click drops a free pellet instead
        // (alien-kind4.md#41-input-routing-board-mouse-down--0x00543920).
        if self.boss.is_none() && self.aliens.first().is_some_and(|a| a.kind == 4) {
            return self.feed_gus(x, y);
        }
        // remaster: the records this click queues start here (`fire_laser`).
        let first_event = self.events.len();
        let (fx, fy) = (f64::from(x), f64::from(y));
        if y > 40 {
            // remaster: a click on a charging Jaw's core (`core_click`).
            if self.rules.remaster {
                for k in 0..self.aliens.len() {
                    self.jaw_core_click(k, x, y);
                }
            }
            // Cyrax first (remaster `fire_laser`, tank5-and-bonus.md §2.7):
            // 3·laser, the 9-zone knockback, 10 ticks of cooldown.
            if let Some(boss) = &mut self.boss
                && let Some(killed) = boss.hit(x, y, self.laser, &mut self.rng)
            {
                self.log(Event::at("laser", fx, fy));
                self.add_effect_shot(x - 40, y - 40, 2);
                self.play(0x126, Sound::Hit);
                if killed {
                    self.boss_death();
                }
            }
            for i in 0..self.aliens.len() {
                // The invulnerable check is against the state BEFORE the
                // hit: a panic dive that fires during this hit still gets
                // the effect shot and hit sound; only hits on an already-
                // submerged alien show the warning and heal.
                let was_inv = self.aliens[i].kind == 7 && self.aliens[i].invulnerable;
                if let Some(killed) = self.aliens[i].hit(x, y, self.laser, &mut self.rng) {
                    // remaster: `hit_alien` from a click queues "laser".
                    self.log(Event::at("laser", fx, fy));
                    if was_inv {
                        // Kind 7 already invulnerable: no effect shot, no
                        // hit sound; just the warning message.
                        self.show_message(
                            "Stop shooting! Alien regains health!",
                            true,
                            -1,
                        );
                    } else {
                        // `EffectShot(x − 40, y − 40, 2)` and the hit sound.
                        // remaster: `hit_alien` makes no effect draw (the
                        // view draws its spark from the "laser" event).
                        if !self.rules.remaster {
                            self.add_effect_shot(x - 40, y - 40, 2);
                        }
                        self.play(0x126, Sound::Hit);
                        if killed {
                            self.kill_alien(i);
                            break;
                        }
                    }
                }
            }
            // Then the Bilateruses' leading heads (`bilaterus_hit`,
            // tank4.md §4.5): the first hit stops the walk.
            for k in 0..self.bilaterus.len() {
                if self.bilaterus_hit(k, x, y) {
                    break;
                }
            }
            // The missile walk (`0x004d82a0`): kind 0 → explode, kind 1 →
            // redirect (alien-kind5.md#64, alien-kind6.md#64).
            let mut handled = false;
            for mi in 0..self.missiles.len() {
                if handled {
                    break;
                }
                handled = self.click_missile(mi, x, y);
            }
        }
        // Click flash `Shot` (no RNG), then the shot sound (2 draws).
        self.last_shot = (x, y);
        self.shots.push(Shot {
            kind: 0,
            delay: 0,
            age: 0,
            frame: 0,
            r: 255,
            widget_x: x - 40,
            widget_y: y - 40,
        });
        // `0x00538ae0`: zap, maybe zzam, maybe a ricochet.
        let zz = self.rng.next_u31() & 1 != 0;
        if zz {
            self.play(0x144, Sound::Zap);
            self.play(0x145, Sound::Zzam);
        } else {
            self.play(0x144, Sound::Zap);
        }
        let rico = self.rng.next_range(10) == 0;
        if rico {
            self.play(0x132, Sound::Ricochet);
        }
        // remaster: a click that hit no alien queues "zap"; one that did
        // carries the shot's samples on its "laser" records (the remaster
        // draws them per hit; we draw once per click).
        if self.rules.remaster && y > 40 {
            let flags = [("zz", Val::B(zz)), ("rico", Val::B(rico))];
            let mut lasers = false;
            for e in self.events[first_event..].iter_mut().filter(|e| e.kind == "laser") {
                e.fields.extend(flags);
                lasers = true;
            }
            if !lasers {
                self.log(Event::at("zap", fx, fy).with("zz", flags[0].1).with("rico", flags[1].1));
            }
            // remaster: `fire_laser` stamps the click time.
            self.note_click();
        }
        ClickResult::Ignored
    }

    /// A laser shot at (`x`, `y`) on Bilaterus `k` (`bilaterus_hit`):
    /// true if its leading head took it. As an alien hit: the effect shot
    /// and HIT; then the hit's effects (a head's death).
    pub fn bilaterus_hit(&mut self, k: usize, x: i32, y: i32) -> bool {
        let mut out = crate::bilaterus::BilOut::default();
        if !self.bilaterus[k].hit(x, y, self.laser, &mut out) {
            return false;
        }
        self.add_effect_shot(x - 40, y - 40, 2);
        self.play(0x126, Sound::Hit);
        // remaster: `bilaterus_hit` queues "hit".
        self.log(Event::at("hit", f64::from(x), f64::from(y)));
        self.bilaterus_out(k, out);
        true
    }

    /// The first fish a bomb centred at (`cx`, `cy`) touches: guppies, then
    /// carnivores (the other fish lists aren't modelled yet). Index into
    /// guppies, then carnivores.
    fn bomb_victim(&self, cx: f64, cy: f64) -> Option<usize> {
        let touches = |f: &Fish| {
            let (fx, fy) = (f64::from(f.widget_x), f64::from(f.widget_y));
            !f.dead && fx + 10.0 < cx && cx < fx + 70.0 && fy + 10.0 < cy && cy < fy + 70.0
        };
        self.guppies
            .iter()
            .chain(&self.carnivores)
            .position(touches)
    }

    /// The bomb's victim dies the starvation death (slot 88, argument 1):
    /// DIE (gap 3) and a corpse that updates this tick (board.md).
    fn bomb_kill(&mut self, victim: usize) {
        let n = self.guppies.len();
        let f = if victim < n {
            &mut self.guppies[victim]
        } else {
            &mut self.carnivores[victim - n]
        };
        f.dead = true;
        let corpse = DeadFish::from_fish(f);
        let e = Event::starved(corpse.kind, f.x, f.y);
        self.log(e);
        if victim >= n {
            self.carnivore_died();
        }
        if self.sample_ready(0x117, 3) {
            self.sounds.push(Sound::Die.into());
        }
        self.add_fresh_corpse(corpse);
    }

    /// The click walk's step for missile `mi` (`0x004d82a0`): kind 0 →
    /// explode, kind 1 → redirect (alien-kind5.md#64, alien-kind6.md#64).
    /// True when the click was taken (the walk stops).
    pub(crate) fn click_missile(&mut self, mi: usize, x: i32, y: i32) -> bool {
        let (fx, fy) = (f64::from(x), f64::from(y));
        // remaster: C39, a click on a kind-1 ball always lands and
        // bats it (`click_missile`); its fish keeps the link.
        if self.rules.remaster && self.missiles[mi].kind == 1 {
            if self.missiles[mi].click_bat(x, y) {
                // remaster: `click_missile` queues "hit".
                self.log(Event::at("hit", fx, fy));
                return true;
            }
            return false;
        }
        if self.missiles[mi].click_redirect(x, y) {
            // Kind 1: redirect; clear both the target fish's link
            // and the missile's target field.
            let id = self.missiles[mi].id;
            self.missiles[mi].target = None;
            for f in self.all_fish_mut() {
                if f.missile == Some(id) {
                    f.missile = None;
                }
            }
            self.pet_targets.retain(|&(m, _)| m != id);
            true
        } else if self.missiles[mi].clicked(x, y) {
            self.explode_missile(mi);
            // remaster: `click_missile` queues "hit" after the
            // missile's "explode".
            self.log(Event::at("hit", fx, fy));
            self.add_effect_shot(x - 40, y - 40, 2);
            true
        } else {
            false
        }
    }

    /// A bomb removed without being banked (`0x004d5510`): EXPLODE, then
    /// `r % 3 + 2` effect shots, each with its kind, y and x drawn.
    fn explode_bomb(&mut self, c: &Coin) {
        self.play(0x11d, Sound::Explode);
        let n = self.rng.next_range(3) + 2;
        for _ in 0..n {
            let s = self.rng.next_range(3) as i32 + 3;
            let y = self.rng.next_range(30) as i32 - 10 + c.widget_y;
            let x = self.rng.next_range(30) as i32 - 10 + c.widget_x;
            self.add_effect_shot(x, y, s);
        }
    }

    /// `EffectShot` (`0x005436f0`, see `alien::add_effect_shot`).
    fn add_effect_shot(&mut self, x: i32, y: i32, kind: i32) {
        // remaster: C04, the remaster's effects are drawn without board
        // draws: the shot's own draws go to the cosmetic global stream.
        let rng = if self.rules.remaster {
            &mut self.global_rng
        } else {
            &mut self.rng
        };
        crate::alien::add_effect_shot_with(
            &mut self.shots,
            rng,
            x,
            y,
            kind,
            &mut self.artifacts,
        );
    }

    /// The Starcatchers (`+0xd0`, after the warps, before food and the
    /// guppies; starcatcher.md#per-tick-update-slot-22--0x004f94e0).
    fn update_starcatchers(&mut self) {
        let mut i = 0;
        while i < self.starcatchers.len() {
            if self.update_starcatcher_at(i) {
                i += 1;
            }
        }
    }

    /// Starcatcher `i`'s update and its effects; false when it died (and
    /// was removed).
    fn update_starcatcher_at(&mut self, i: usize) -> bool {
        let out = if self.rules.remaster {
            // remaster: C14/C25, the remaster's update; Bilateruses count
            // as aliens.
            let has_aliens = self.aliens_in();
            self.starcatchers[i].update_remaster(has_aliens, &self.coins, &mut self.rng)
        } else {
            let has_aliens = !self.aliens.is_empty();
            self.starcatchers[i].update(has_aliens, &self.coins, &mut self.rng)
        };
        if let Some((ci, x, y)) = out.ate {
            // The star goes unbanked; a rising $200 coin (kind 5) and BUY.
            self.coins.remove(ci);
            self.coins.push(Coin::new(x, y, 5));
            self.play(0x111, Sound::Buy);
            // remaster: `_penta_seek` queues "eat" at the Starcatcher.
            let (sx, sy) = (self.starcatchers[i].x, self.starcatchers[i].y);
            self.log(Event::at("eat", sx, sy));
        }
        if out.died {
            // remaster: a body already dead in the list (`_kill_fish`
            // returns at once for it).
            if self.starcatchers[i].ghost {
                return true;
            }
            // Starved (`0x004f3c60`): DIE (pitch +4), a kind-8 corpse
            // with vy 0, the 2-2 message chain. The rest of the update
            // already ran this tick (its reroll draw is real).
            // remaster: a body listed twice loses one entry; the other
            // stays, dead (`ghost`).
            let mut s = if self.starcatchers[i].entries > 1 {
                let s = &mut self.starcatchers[i];
                (s.entries, s.ghost) = (1, true);
                s.clone()
            } else {
                self.starcatchers.remove(i)
            };
            (s.x, s.y, s.vx) = out.died_at;
            self.play(0x117, Sound::Die);
            // remaster: C16, the corpse starts from the body's own vy.
            let d = crate::fish::DeadFish::starcatcher(&s, self.rules.remaster);
            self.log(Event::starved(d.kind, s.x, s.y));
            self.add_fresh_corpse(d);
            if (self.tank, self.level) == (2, 2) {
                self.starcatcher_died_messages();
            }
            return s.ghost;
        }
        true
    }

    /// A corpse made during the object pass. Deluxe: it joins the end of
    /// the update list and updates this tick. remaster: C03, it waits for
    /// the dead-fish pass (later this tick, or next tick when that pass
    /// already ran).
    fn add_fresh_corpse(&mut self, mut d: DeadFish) {
        if !self.rules.remaster {
            d.update();
        }
        self.dead_fish.push(d);
    }

    /// The 2-2 chain when a starving Starcatcher is lost (`0x004f3ad0`):
    /// each line shows if its one-time byte is clear, in this order, the
    /// later ones only once the earlier ones were shown.
    fn starcatcher_died_messages(&mut self) {
        if self.hints[0x23] {
            self.show_message(
                "Hint: Star potions allow guppies to produce stars!",
                false,
                0x24,
            );
        }
        if self.hints[0x22] {
            self.show_message("Hint: Starcatchers need stars to stay alive!", false, 0x23);
        }
        self.show_message("Warning! Your starcatcher has died!", false, 0x22);
    }

    /// The Guppycrunchers (`+0xc4`, after Starcatchers in z-order;
    /// guppycruncher.md#per-tick-update).
    fn update_guppycrunchers(&mut self) {
        let mut i = 0;
        while i < self.guppycrunchers.len() {
            if self.update_guppycruncher_at(i) {
                i += 1;
            }
        }
    }

    /// Guppycruncher `i`'s update and its effects; false when it died
    /// (and was removed).
    fn update_guppycruncher_at(&mut self, i: usize) -> bool {
        let remaster = self.rules.remaster;
        let out = if remaster {
            // remaster: C13, the remaster's grubber update.
            let has_aliens = self.aliens_in();
            self.guppycrunchers[i].update_remaster(has_aliens, &self.guppies, &mut self.rng)
        } else {
            let has_aliens = !self.aliens.is_empty();
            self.guppycrunchers[i].update(has_aliens, &self.guppies, &mut self.rng)
        };
        if let Some(gi) = out.ate {
            let g = self.guppies.remove(gi);
            // remaster: `_grubber_contact` queues "eaten" at the guppy.
            self.log(Event::at("eaten", g.x, g.y));
            if remaster {
                // remaster: C13, the guppy takes its missile with it.
                self.release_missile(g.missile);
            }
            self.keep_ghost(FishList::Guppy, g);
            // TODO(spec): gore draws (r%3+2 sprites, each with RNG).
            // TODO(spec): eat sound.
        }
        if let Some((lx, ly)) = out.drop_larva {
            if remaster {
                // remaster: C22, the Beetle is a rising kind-20 coin.
                let c = Coin::new_bug(lx, ly);
                // remaster: `update_grubber` queues "larva" at the Beetle.
                self.log(Event::at("larva", c.x, c.y));
                self.coins.push(c);
            } else {
                // TODO(spec): Beetle ctor draws and full update.
                self.larvae.push(crate::larva::Larva::new(lx, ly));
            }
        }
        if out.died {
            // remaster: as a Starcatcher's (`update_starcatcher_at`).
            if self.guppycrunchers[i].ghost {
                return true;
            }
            let mut g = if self.guppycrunchers[i].entries > 1 {
                let g = &mut self.guppycrunchers[i];
                (g.entries, g.ghost) = (1, true);
                g.clone()
            } else {
                self.guppycrunchers.remove(i)
            };
            (g.x, g.y, g.vx) = out.died_at;
            self.play(0x117, Sound::Die);
            // remaster: C16, the corpse starts from the body's own vy.
            let d = crate::fish::DeadFish::guppycruncher(&g, remaster);
            self.log(Event::starved(d.kind, g.x, g.y));
            self.dead_fish.push(d);
            // remaster: C19, the 3-1 chain (`_die_hint`).
            if self.rules.remaster && (self.tank, self.level) == (3, 1) {
                message::show_chain_desc(
                    &mut self.message,
                    &mut self.hints,
                    &message::CRUNCHER_DIED,
                );
            }
            return g.ghost;
        }
        true
    }

    /// A star potion exploding (at the bottom, or in a small/medium
    /// guppy, food.md): EXPLODE, then 2..4 sparks at (wx ± 10.., wy ± 10..).
    fn star_explosion(&mut self, wx: i32, wy: i32) {
        self.play(0x11d, Sound::Explode);
        let n = self.rng.next_range(3) + 2;
        for _ in 0..n {
            let k = self.rng.next_range(3) as i32 + 3;
            let y = wy + self.rng.next_range(30) as i32 - 10;
            let x = wx + self.rng.next_range(30) as i32 - 10;
            if self.rules.remaster {
                // remaster: `update_food`'s burst makes three bare draws per
                // spark, nothing more.
                crate::alien::push_spark(&mut self.shots, x, y, k);
            } else {
                self.add_effect_shot(x, y, k);
            }
        }
    }

    /// The missile pass (`+0xdc`, right after the fish pets in z-order).
    /// Stanley's ball: a hit does 15 HP; at 0 the alien dies inside the
    /// ball's update (pet-stanley.md#the-ball-missle-kind-2).
    /// The missile pass alone (the remaster tests' `update_missile` on each
    /// missile), with its effects: hits, sweeps, deaths and removals.
    pub fn update_missiles_only(&mut self) {
        self.update_missiles();
    }

    fn update_missiles(&mut self) {
        let mut i = 0;
        while i < self.missiles.len() {
            if self.rules.remaster && self.missiles[i].kind <= 1 {
                if self.update_missile_remaster(i) {
                    i += 1;
                }
                continue;
            }
            if self.missiles[i].kind == 0 {
                if self.update_missile_kind0(i) {
                    i += 1;
                }
                continue;
            }
            if self.missiles[i].kind == 1 {
                if self.update_missile_kind1(i) {
                    i += 1;
                }
                continue;
            }
            let target = self.missiles[i]
                .target
                .and_then(|t| self.aliens.get(t))
                .map(|a| (a.widget_x, a.widget_y));
            let aliens = self.aliens_in();
            match self.missiles[i].update(target, aliens) {
                crate::missile::MissileStep::HitFish | crate::missile::MissileStep::Explode => {
                    i += 1;
                }
                crate::missile::MissileStep::Keep => i += 1,
                crate::missile::MissileStep::Remove => {
                    self.missiles.remove(i);
                    self.end_of_wave_check();
                }
                crate::missile::MissileStep::Hit { target, damage } => {
                    // remaster: the ball's "hit" at its centre.
                    let (bx, by) = (self.missiles[i].x + 25.0, self.missiles[i].y + 25.0);
                    self.log(Event::at("hit", bx, by));
                    i += 1;
                    self.play(0x136, Sound::Sfx);
                    self.aliens[target].health -= f64::from(damage);
                    if self.aliens[target].health <= 0.0 {
                        let n = self.dead_aliens.len();
                        self.kill_alien(target);
                        self.update_new_dead_aliens(n);
                    }
                }
            }
        }
    }

    /// A punched Presto pet `i` turns back into Presto (slot 73 with 19,
    /// pet-presto.md#the-change): GROW, a new flagged Presto at its widget
    /// spot (no position draws), the old pet removed.
    fn presto_revert(&mut self, i: usize) {
        let (wx, wy) = (self.fish_pets[i].widget_x, self.fish_pets[i].widget_y);
        self.play(0x122, Sound::Grow);
        self.add_pet_at(crate::presto::PRESTO, Some((wx, wy)), true);
        let old = self.fish_pets.remove(i);
        // remaster: C30, as in `presto_change`.
        match old.kind {
            crate::fish::FishKind::Wadsworth if self.rules.remaster => {}
            crate::fish::FishKind::Seymour if self.rules.remaster => self.seymour_left += 1,
            crate::fish::FishKind::Wadsworth if old.blink => self.shelter = None,
            crate::fish::FishKind::Meryl => self.song = false,
            _ => {}
        }
    }

    /// remaster: C29, the remaster's `_glove_update` hit pass: every fish
    /// in insertion order (guppies, carnivores, ultravores and
    /// beetlemunchers; not breeders, starcatchers or guppycrunchers), then
    /// the fish pets (but Prego and Walter `w`), by their widget centre
    /// (an ultravore's is +80). The knock-back draw is the board's.
    fn glove_hits_remaster(&mut self, w: usize, px: i32, py: i32, s: f64) {
        use crate::fish::FishKind as K;
        let (px, py) = (f64::from(px), f64::from(py));
        // By widget centre: an ultravore's widget is 160 × 160, Amp's 160 × 80.
        let hit_at = |f: &Fish, w: i32, h: i32| {
            let cx = f64::from(f.widget_x) + f64::from(w) / 2.0;
            let cy = f64::from(f.widget_y) + f64::from(h) / 2.0;
            f.push_timer < 1 && px - 40.0 < cx && cx < px + 40.0 && py - 40.0 < cy && cy < py + 40.0
        };
        // Candidates: (list, index, power).
        let mut hits: Vec<(Option<FishList>, usize, i32)> = Vec::new();
        let lists = [
            (FishList::Guppy, &self.guppies),
            (FishList::Carnivore, &self.carnivores),
            (FishList::Ultravore, &self.ultravores),
            (FishList::Beetlemuncher, &self.beetlemunchers),
        ];
        let mut fish: Vec<(u64, FishList, usize)> = Vec::new();
        for (l, v) in lists {
            for (j, f) in v.iter().enumerate() {
                if hit_at(f, f.size(), f.size()) {
                    fish.push((f.seq, l, j));
                }
            }
        }
        // Insertion order (stable: unstamped fish keep list order).
        fish.sort_by_key(|&(seq, _, _)| seq);
        hits.extend(fish.into_iter().map(|(_, l, j)| (Some(l), j, 5)));
        for (j, f) in self.fish_pets.iter().enumerate() {
            if j == w || f.kind == K::Prego || !hit_at(f, f.widget_w(), 80) {
                continue;
            }
            let k = match f.kind {
                K::Vert | K::Shrapnel | K::Amp => 5,
                K::Nostradamus => 10,
                _ => -1,
            };
            hits.push((None, j, k));
        }
        let hit = !hits.is_empty();
        for (list, j, k) in hits {
            let flip = self.rng.next_u31() & 1 == 0;
            let f = match list {
                Some(FishList::Guppy) => &mut self.guppies[j],
                Some(FishList::Carnivore) => &mut self.carnivores[j],
                Some(FishList::Ultravore) => &mut self.ultravores[j],
                Some(_) => &mut self.beetlemunchers[j],
                None => &mut self.fish_pets[j],
            };
            if k > 0 {
                f.coin_timer = f.coin_interval - k;
            }
            f.push_timer = 50;
            f.misc_timer = 180;
            f.push = s * if flip { 15.0 } else { 10.0 };
        }
        let glove = self.fish_pets[w].glove.as_mut().expect("glove");
        if hit && glove.sound_cooldown == 0 {
            glove.sound_cooldown = 5;
            self.play(0x130, Sound::Punch);
        }
    }

    /// The glove's hit pass (`0x004e9a60` → `0x004e0ed0`, pet-walter.md):
    /// every guppy, carnivore and fish pet (but Prego and Walter `w`
    /// himself) whose centre is within 40 px of the fist, not already
    /// pushed, is knocked aside: push timer 50, push ±15 or ±10 (one global
    /// draw each), its coin clock put k ticks short of its interval.
    ///
    /// Deviation: the original walks its master set in heap-address order
    /// (`pet-walter.md#deviations`); this walks guppies, carnivores, then
    /// the fish pets.
    fn glove_hits(&mut self, w: usize, px: i32, py: i32) {
        use crate::fish::FishKind as K;
        let Some(g) = self.fish_pets[w].glove else {
            return;
        };
        let s = if g.right { 1.0 } else { -1.0 };
        if self.rules.remaster {
            return self.glove_hits_remaster(w, px, py, s);
        }
        let hit_by = |f: &Fish| {
            let (cx, cy) = (f.widget_x + 40, f.widget_y + 40);
            f.push_timer <= 0 && px - 40 < cx && cx < px + 40 && py - 40 < cy && cy < py + 40
        };
        // Candidates: (list, index, k): 0 guppies, 1 carnivores, 2 fish pets.
        let mut hits: Vec<(u8, usize, i32)> = Vec::new();
        for (j, f) in self.guppies.iter().enumerate() {
            if hit_by(f) {
                hits.push((0, j, 5));
            }
        }
        for (j, f) in self.carnivores.iter().enumerate() {
            if hit_by(f) {
                hits.push((1, j, 5));
            }
        }
        // Ultravores too, not Breeders (remaster `_glove_update`).
        for (j, f) in self.ultravores.iter().enumerate() {
            if hit_by(f) {
                hits.push((3, j, 5));
            }
        }
        for (j, f) in self.fish_pets.iter().enumerate() {
            if j == w || f.kind == K::Prego || !hit_by(f) {
                continue;
            }
            // A Presto-flagged pet (including Presto himself) with fewer
            // than 30 widget updates can't be hit (pet-walter.md, `+0x28`).
            if f.presto && f.age < 30 {
                continue;
            }
            let k = match f.kind {
                K::Vert | K::Shrapnel | K::Amp => 5,
                K::Nostradamus => 10,
                _ => -1,
            };
            hits.push((2, j, k));
        }
        if self.artifacts.glove_reversed {
            hits.reverse();
        }
        let hit = !hits.is_empty();
        for (list, j, k) in hits {
            let f = match list {
                0 => &mut self.guppies[j],
                1 => &mut self.carnivores[j],
                3 => &mut self.ultravores[j],
                _ => &mut self.fish_pets[j],
            };
            if k > 0 {
                f.coin_timer = f.coin_interval - k;
            }
            f.push_timer = 50;
            f.misc_timer = 180;
            f.push = if self.global_rng.next_u31() & 1 == 0 {
                s * 15.0
            } else {
                s * 10.0
            };
        }
        let glove = self.fish_pets[w].glove.as_mut().expect("glove");
        if hit && glove.sound_cooldown == 0 {
            glove.sound_cooldown = 5;
            self.play(0x130, Sound::Punch);
        }
    }

    /// The fish a kind-0/1 missile homes on: (list, index), lists as
    /// [`Self::fish_list`].
    /// Tank 5's pets are lists 4 (fish pets) and 5 (pets), linked through
    /// [`Self::pet_targets`].
    fn missile_target(&self, id: u32) -> Option<(u8, usize)> {
        (0..4)
            .find_map(|l| {
                self.fish_list(l)
                    .iter()
                    .position(|f| f.missile == Some(id))
                    .map(|j| (l, j))
            })
            .or_else(|| {
                let &(_, pid) = self.pet_targets.iter().find(|&&(m, _)| m == id)?;
                self.pet_at(pid)
            })
    }

    /// The widget position of missile target (`l`, `j`).
    fn target_pos(&self, (l, j): (u8, usize)) -> (i32, i32) {
        match l {
            4 => (self.fish_pets[j].widget_x, self.fish_pets[j].widget_y),
            5 => (self.pets[j].widget_x, self.pets[j].widget_y),
            // remaster: a tank-6 pet in the final battle.
            6 => (self.t6w.pets[j].ix, self.t6w.pets[j].iy),
            _ => {
                let f = &self.fish_list(l)[j];
                (f.widget_x, f.widget_y)
            }
        }
    }

    /// The float position of missile target (`l`, `j`).
    fn target_xy(&self, (l, j): (u8, usize)) -> (f64, f64) {
        match l {
            4 => (self.fish_pets[j].x, self.fish_pets[j].y),
            5 => (self.pets[j].x, self.pets[j].y),
            6 => (self.t6w.pets[j].x, self.t6w.pets[j].y),
            _ => {
                let f = &self.fish_list(l)[j];
                (f.x, f.y)
            }
        }
    }

    /// A fish a missile hit dies: DIE, a corpse that updates this tick,
    /// removal (and the 1-3 carnivore chain).
    fn missile_kill(&mut self, (l, j): (u8, usize)) {
        if l >= 4 {
            // remaster: a pet a missile hits is lost (`_lose_pet`).
            self.lose_pet(l, j, false);
            return;
        }
        let f = &mut self.fish_list_mut(l)[j];
        f.missile = None;
        f.dead = true;
        let corpse = crate::fish::DeadFish::from_fish(f);
        let e = Event::starved(corpse.kind, f.x, f.y);
        self.log(e);
        if self.sample_ready(0x117, 3) {
            self.sounds.push(Sound::Die.into());
        }
        self.add_fresh_corpse(corpse);
        self.fish_list_mut(l).remove(j);
        if l == 1 {
            self.carnivore_died();
        }
    }

    /// remaster: C39, a kind-0/1 missile's update (`_update_missile_core`):
    /// its target must still hold it; a batted kind 1 hits the first alien
    /// it is over (30 HP) and kills every fish it passes over; an unbatted
    /// one kills every fish it passes over but its target, then hits its
    /// target (the missile goes first, then the fish), else trails smoke
    /// (`r % 3`, two more draws on 0). Returns false if it was removed.
    fn update_missile_remaster(&mut self, i: usize) -> bool {
        use crate::missile::MissileStep;
        let id = self.missiles[i].id;
        let Some(target) = self.missile_target(id) else {
            self.explode_missile(i);
            return false;
        };
        let batted = self.missiles[i].kind == 1 && self.missiles[i].bounced;
        let mut i = i;
        if self.missiles[i].shot_progress == 0 {
            if batted {
                let (mx, my) = (self.missiles[i].x + 40.0, self.missiles[i].y + 40.0);
                let hit = self.aliens.iter().position(|a| {
                    let (ax, ay) = (f64::from(a.widget_x), f64::from(a.widget_y));
                    ax + 30.0 < mx && mx < ax + 140.0 && ay + 10.0 < my && my < ay + 150.0
                });
                if let Some(a) = hit {
                    self.aliens[a].health -= 30.0;
                    self.aliens[a].cooldown = 10;
                    self.explode_missile(i);
                    if self.aliens[a].health <= 0.0 {
                        let n = self.dead_aliens.len();
                        self.kill_alien(a);
                        self.update_new_dead_aliens(n);
                    }
                    return false;
                }
            }
            let skip = (!batted).then_some(target);
            match self.missile_sweep(i, skip) {
                Some(k) => i = k,
                None => return false,
            }
        }
        // The sweep may have moved the target in its list.
        let Some(target) = self.missile_target(id) else {
            self.explode_missile(i);
            return false;
        };
        let pos = self.target_pos(target);
        let m = &mut self.missiles[i];
        let step = if m.kind == 0 {
            m.update_missile(Some(pos))
        } else {
            m.update_missile_k1(Some(pos), false)
        };
        match step {
            MissileStep::HitFish => {
                self.explode_missile(i);
                if let Some(t) = self.missile_target_after(target) {
                    // remaster: "explosion" at the target, then its death.
                    let (x, y) = self.target_xy(t);
                    self.log(Event::at("explosion", x, y));
                    self.missile_kill(t);
                }
                false
            }
            MissileStep::Explode | MissileStep::Remove => {
                self.explode_missile(i);
                false
            }
            _ => {
                if !batted && self.missiles[i].shot_progress == 0 && self.rng.next_range(3) == 0 {
                    let a = self.rng.next_range(5) as i32;
                    let b = self.rng.next_range(5) as i32;
                    let m = &self.missiles[i];
                    let x = m.widget_x - 20 * (m.vx as i32) + 17 + a;
                    let y = m.widget_y - 16 * (m.vy as i32) + 17 + b;
                    self.add_effect_shot(x, y, 8);
                }
                true
            }
        }
    }

    /// The target (`l`, `j`) of a missile that was just removed, if it is
    /// still there (removing the missile only unlinks it).
    fn missile_target_after(&self, (l, j): (u8, usize)) -> Option<(u8, usize)> {
        let n = match l {
            4 => self.fish_pets.len(),
            5 => self.pets.len(),
            _ => self.fish_list(l).len(),
        };
        (j < n).then_some((l, j))
    }

    /// remaster: C39, `_missile_sweep`: every fish (but `skip`) whose box
    /// holds missile `i`'s centre dies, in insertion order, its own missile
    /// removed first. Deviation: only guppies, carnivores, ultravores and
    /// breeders (not beetlemunchers, starcatchers or guppycrunchers).
    /// Returns missile `i`'s index afterwards, `None` if it was removed.
    fn missile_sweep(&mut self, i: usize, skip: Option<(u8, usize)>) -> Option<usize> {
        let (cx, cy) = (self.missiles[i].x + 40.0, self.missiles[i].y + 40.0);
        let mut victims: Vec<(u64, u8, usize)> = Vec::new();
        for l in 0..4u8 {
            for (j, f) in self.fish_list(l).iter().enumerate() {
                if skip == Some((l, j)) || f.dead {
                    continue;
                }
                let big = f.is_ultravore();
                let (lo, hi) = if big { (8.0, 140.0) } else { (10.0, 70.0) };
                let (fx, fy) = (f64::from(f.widget_x), f64::from(f.widget_y));
                if fx + lo < cx && cx < fx + hi && fy + lo < cy && cy < fy + hi {
                    victims.push((f.seq, l, j));
                }
            }
        }
        victims.sort_by_key(|&(seq, _, _)| seq);
        let mut cur = Some(i);
        let mut gone: Vec<(u8, usize)> = Vec::new();
        for (_, l, j0) in victims {
            let j = j0 - gone.iter().filter(|&&(gl, gj)| gl == l && gj < j0).count();
            if let Some(mid) = self.fish_list(l)[j].missile
                && let Some(k) = self.missiles.iter().position(|m| m.id == mid)
            {
                self.explode_missile(k);
                cur = match cur {
                    Some(c) if c == k => None,
                    Some(c) if k < c => Some(c - 1),
                    c => c,
                };
            }
            self.missile_kill((l, j));
            gone.push((l, j0));
        }
        cur
    }

    /// One kind-0 missile's update (alien-kind5.md#52). Returns false if it
    /// was removed.
    fn update_missile_kind0(&mut self, i: usize) -> bool {
        let id = self.missiles[i].id;
        let target = self.missile_target(id);
        let pos = target.map(|t| self.target_pos(t));
        match self.missiles[i].update_missile(pos) {
            crate::missile::MissileStep::HitFish => {
                // The fish dies (DIE, a corpse), then the missile explodes.
                self.missile_kill(target.expect("target"));
                self.explode_missile(i);
                false
            }
            crate::missile::MissileStep::Explode => {
                self.explode_missile(i);
                false
            }
            _ => {
                // Smoke (kind 0): `r % 3`; on 0 two `r % 5` and a puff.
                // Suppressed during launch phase (launch > 0).
                if self.missiles[i].launch == 0 && self.rng.next_range(3) == 0 {
                    let a = self.rng.next_range(5) as i32;
                    let b = self.rng.next_range(5) as i32;
                    let m = &self.missiles[i];
                    let x = m.widget_x - 20 * (m.vx as i32) + 17 + a;
                    let y = m.widget_y - 16 * (m.vy as i32) + 17 + b;
                    self.add_effect_shot(x, y, 8);
                }
                true
            }
        }
    }

    /// One kind-1 missile's update (`alien-kind6.md#52`). Same as kind 0
    /// but with Wadsworth shelter check and redirect handling. Returns
    /// false if the missile was removed.
    fn update_missile_kind1(&mut self, i: usize) -> bool {
        let id = self.missiles[i].id;
        let target = self.missile_target(id);
        let pos = target.map(|t| self.target_pos(t));
        // Wadsworth shelter check: a stage 0/1 guppy under shelter blocks
        // the hit (`alien-kind6.md#62`).
        let sheltered = self.shelter.is_some()
            && target
                .filter(|&(l, _)| l == 0)
                .is_some_and(|(_, j)| self.guppies[j].stage < 2);
        match self.missiles[i].update_missile_k1(pos, sheltered) {
            crate::missile::MissileStep::HitFish => {
                self.missile_kill(target.expect("target"));
                self.explode_missile(i);
                false
            }
            crate::missile::MissileStep::Explode => {
                self.explode_missile(i);
                false
            }
            crate::missile::MissileStep::Remove => {
                // Out-of-bounds after redirect: just remove, same explosion.
                self.explode_missile(i);
                false
            }
            _ => {
                // Kind-1 missiles have NO smoke trail: the per-tick draw
                // counts at launch+0 match the baseline (no extra draws).
                // Confirmed by tank3-4 capture: at tick 2222 (launch=0),
                // expected mti advances by the baseline 3 (laser hit cycle),
                // not 3 + smoke.  The `static` claim in alien-kind6.md §5.2
                // was wrong.
                true
            }
        }
    }

    /// Missile removal (slot 76, alien-kind5.md#63, alien-kind6.md#63):
    /// unlink its fish, the end-of-wave check, EXPLODE, 2..4 sparks.
    /// Kind 1 also plays `0x11f` before EXPLODE.
    fn explode_missile(&mut self, i: usize) {
        let m = self.missiles.remove(i);
        for f in self.all_fish_mut() {
            if f.missile == Some(m.id) {
                f.missile = None;
            }
        }
        self.pet_targets.retain(|&(id, _)| id != m.id);
        self.end_of_wave_check();
        // remaster: `_remove_missile` queues "explode" (kinds 0 and 1).
        self.log(Event::at("explode", m.x, m.y).with("kind", Val::I(i64::from(m.kind))));
        // Kind 1 plays `0x11f` before EXPLODE (alien-kind6.md#63).
        if m.kind == 1 {
            self.play(0x11f, Sound::Sfx);
        }
        self.play(0x11d, Sound::Explode);
        let n = self.rng.next_range(3) + 2;
        for _ in 0..n {
            let k = self.rng.next_range(3) as i32 + 3;
            let y = m.widget_y + self.rng.next_range(30) as i32 - 10;
            let x = m.widget_x + self.rng.next_range(30) as i32 - 10;
            self.add_effect_shot(x, y, k);
        }
    }

    /// The Destructor's volley (alien-kind5.md#32): up to three missiles,
    /// each at the farthest eligible fish without one; MISSLE once.
    fn fire_volley(&mut self, a: usize, points: [(i32, i32); 3]) -> bool {
        let (acx, acy) = (self.aliens[a].widget_x.wrapping_add(80), self.aliens[a].widget_y.wrapping_add(80));
        let mut fired = false;
        for (n, &(x, y)) in points.iter().enumerate() {
            // PickTarget (`0x004e8df0`): the farthest, list order on ties.
            let sheltered = self.shelter.is_some();
            let mut best = 0;
            let mut pick: Option<(u8, usize)> = None;
            // Guppies, carnivores, then (tank 4) Ultravores and Breeders.
            let cands = (0..4u8).flat_map(|l| {
                self.fish_list(l)
                    .iter()
                    .enumerate()
                    .map(move |(j, f)| (l, j, f))
            });
            for (c, j, f) in cands {
                // Virtual Tank: owned fish are never targets (`0x004fc070`).
                if f.missile.is_some()
                    || (c == 0 && sheltered && f.stage < 2)
                    || (self.virtual_mode && f.state_ac >= 0)
                {
                    continue;
                }
                let dx = acx.wrapping_sub(f.widget_x.wrapping_add(40));
                let dy = acy.wrapping_sub(f.widget_y.wrapping_add(40));
                let d = dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy));
                let ties_last = self.artifacts.volley_ties_last;
                if best < d || (ties_last && best == d && pick.is_some()) {
                    best = d;
                    pick = Some((c, j));
                }
            }
            // With Cyrax in, the pets after the fish (remaster
            // `_missile_target`, tank5-and-bonus.md §2.6).
            if self.boss.is_some()
                && let Some(t) = self.farthest_free_pet(acx, acy, best)
            {
                pick = Some(t);
            }
            let Some((c, j)) = pick else { break };
            let id = self.next_missile_id;
            self.next_missile_id += 1;
            // remaster: C37, the row comes from the board stream.
            let mut m = if self.rules.remaster {
                crate::missile::Missile::new_missile(x, y, id, &mut self.rng).remastered()
            } else {
                crate::missile::Missile::new_missile(x, y, id, &mut self.global_rng)
            };
            m.seq = self.take_id();
            self.missiles.push(m);
            // remaster: `create_missile`'s record.
            self.log(Event::at("missile", f64::from(x), f64::from(y)));
            self.link_missile(c, j, id);
            fired = true;
            if n == 0 {
                self.play(0x128, Sound::Missle);
            }
        }
        fired
    }

    /// Kind 6's volley (`alien-kind6.md#32`): up to 2 kind-1 missiles,
    /// each at the farthest eligible fish; sound `0x143` once.
    fn fire_volley_k1(&mut self, a: usize, points: [(i32, i32); 3]) -> bool {
        let (acx, acy) = (self.aliens[a].widget_x.wrapping_add(80), self.aliens[a].widget_y.wrapping_add(80));
        let mut fired = false;
        let mut slot = 0;
        for _ in 0..2 {
            let (x, y) = points[slot];
            let sheltered = self.shelter.is_some();
            let mut best = 0;
            let mut pick: Option<(u8, usize)> = None;
            // Guppies, carnivores, then (tank 4) Ultravores and Breeders.
            let cands = (0..4u8).flat_map(|l| {
                self.fish_list(l)
                    .iter()
                    .enumerate()
                    .map(move |(j, f)| (l, j, f))
            });
            for (c, j, f) in cands {
                // Virtual Tank: owned fish are never targets (`0x004fc070`).
                if f.missile.is_some()
                    || (c == 0 && sheltered && f.stage < 2)
                    || (self.virtual_mode && f.state_ac >= 0)
                {
                    continue;
                }
                let dx = acx.wrapping_sub(f.widget_x.wrapping_add(40));
                let dy = acy.wrapping_sub(f.widget_y.wrapping_add(40));
                let d = dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy));
                let ties_last = self.artifacts.volley_ties_last;
                if best < d || (ties_last && best == d && pick.is_some()) {
                    best = d;
                    pick = Some((c, j));
                }
            }
            // With Cyrax in, the pets after the fish (remaster
            // `_missile_target`, tank5-and-bonus.md §2.6).
            if self.boss.is_some()
                && let Some(t) = self.farthest_free_pet(acx, acy, best)
            {
                pick = Some(t);
            }
            let Some((c, j)) = pick else { break };
            let id = self.next_missile_id;
            self.next_missile_id += 1;
            // remaster: C37, the row comes from the board stream.
            let mut m = if self.rules.remaster {
                crate::missile::Missile::new_missile_k1(x, y, id, &mut self.rng).remastered()
            } else {
                crate::missile::Missile::new_missile_k1(x, y, id, &mut self.global_rng)
            };
            m.target = Some(0); // original stores fish ptr; we just need non-None for snapshot
            m.seq = self.take_id();
            self.missiles.push(m);
            // remaster: `create_missile`'s record.
            self.log(Event::at("unleash", f64::from(x), f64::from(y)));
            self.link_missile(c, j, id);
            if !fired {
                self.play(0x143, Sound::Unleash);
            }
            fired = true;
            slot += 1;
        }
        fired
    }

    /// `0x00539c90`: with no missile, alien or Bilaterus left, the wave is
    /// over (food lockout 36, tank music, guppies mouse-visible again).
    fn end_of_wave_check(&mut self) {
        // With Cyrax in, the fight goes on (tank 5).
        if self.missiles.is_empty() && !self.aliens_in() && self.boss.is_none() {
            self.food_lockout = 36;
            self.music = Some(Music::Tank);
        }
    }

    /// Wave kind 8 (`create_bilaterus`, tank4.md §4.1): 11 draws, RATTLE,
    /// the warp at (x − 10, y − 70). remaster: no shadow and no arrival
    /// roar (the original's are unknown).
    fn spawn_bilaterus(&mut self, x: i32, y: i32) {
        let mut out = crate::bilaterus::BilOut::default();
        let bil = crate::bilaterus::Bilaterus::new(x, y, &mut self.rng, &mut out);
        // remaster: it takes an object id (`create_bilaterus`).
        self.take_id();
        self.bilaterus.push(bil);
        self.warps.push(Warp {
            counter: 36,
            widget_x: x - 10,
            widget_y: y - 70,
        });
        self.bilaterus_out(self.bilaterus.len() - 1, out);
    }

    /// Apply what Bilaterus `k` asked for (sounds, explosion, death). Fish
    /// it ate are handled by the caller. Returns false if it was removed.
    fn bilaterus_out(&mut self, k: usize, out: crate::bilaterus::BilOut) -> bool {
        // remaster: its event records (prey it ate are logged by the caller).
        for e in out.events.iter().filter_map(|e| e.record(None)) {
            self.log(e);
        }
        for _ in 0..out.rattles {
            self.play(0x131, Sound::Rattle);
        }
        let explosion = |b: &mut Board, (x, y): (i32, i32)| {
            if b.rules.remaster {
                // remaster: each head's "explosion" event plays, with no
                // sample gate (`_bil_head_dies`), so a second head killed a
                // tick later still booms.
                b.sounds.push(Sound::Explode.into());
                b.sounds.push(Sound::Explosion1.into());
            } else {
                b.play(0x11d, Sound::Explode);
                b.play(0x11e, Sound::Explosion1);
            }
            // A cosmetic boom (no draw; tank4.md §4.6 has no debris).
            if b.shots.len() < 20 {
                b.shots.push(Shot {
                    kind: 3,
                    delay: 0,
                    age: 0,
                    frame: 0,
                    r: 255,
                    widget_x: x,
                    widget_y: y,
                });
            }
        };
        if let Some(p) = out.explosion {
            explosion(self, p);
        }
        if let Some((x, y)) = out.died {
            explosion(self, (x - 25, y - 25));
            // A $200 coin (kind 4) at the head + 25; no corpse.
            // As an alien's diamond (vy −1).
            let mut c = Coin::new(x, y, crate::coin::kind::DIAMOND);
            c.vy = -1.0;
            self.coins.push(c);
            self.bilaterus.remove(k);
            self.has_aliens = self.aliens_in();
            self.end_of_wave_check();
            return false;
        }
        true
    }

    /// A fish eaten by an alien or a Bilaterus: the eat sound
    /// (`0x00538560`, one draw when not throttled), then the gore burst
    /// (`app+0x882`, on by default): 2..4 kind-1 shots around the victim.
    /// TODO(options): the original's option that clears 0x882.
    fn eat_gore(&mut self, wx: i32, wy: i32) {
        if self.sample_ready(0x113, 3) {
            let chomp = if self.rng.next_range(3) == 0 {
                Sound::Chomp2
            } else {
                Sound::Chomp
            };
            self.sounds.push(chomp.into());
        }
        let n = self.rng.next_range(3) + 2;
        for _ in 0..n {
            let y = self.rng.next_range(20) as i32 + 15 + wy;
            let x = self.rng.next_range(20) as i32 + 15 + wx;
            self.add_effect_shot(x, y, 1);
        }
    }

    /// The Bilateruses' pass (`+0xf4`, right after the aliens; tank4.md
    /// §4.2). Fish a part touches are eaten whole (no corpse), with the
    /// alien's eat sound and gore (remaster: only an "eaten" event).
    fn update_bilateruses(&mut self) {
        let mut k = 0;
        while k < self.bilaterus.len() {
            let (refs, n_fish, pets, mut prey) = self.bilaterus_prey();
            let mut out = crate::bilaterus::BilOut::default();
            self.bilaterus[k].update(&mut prey, &mut self.rng, &mut out);
            if self.bilaterus_meals(k, out, &refs, n_fish, &pets) {
                k += 1;
            }
        }
    }

    /// What a Bilaterus can eat: every fish (refs into the four fish lists),
    /// then, with Cyrax in, every pet.
    #[allow(clippy::type_complexity)]
    fn bilaterus_prey(
        &self,
    ) -> (
        Vec<(u8, usize)>,
        usize,
        Vec<final_battle::PetView>,
        Vec<crate::bilaterus::Prey>,
    ) {
        let shelter = self.shelter.is_some();
        let mut refs: Vec<(u8, usize)> = (0..4u8)
            .flat_map(|l| (0..self.fish_list(l).len()).map(move |j| (l, j)))
            .collect();
        // remaster: C03, one fish list in insertion order.
        if self.rules.remaster {
            refs.sort_by_key(|&(l, j)| self.fish_list(l)[j].seq);
        }
        let mut prey: Vec<crate::bilaterus::Prey> = refs
            .iter()
            .map(|&(l, j)| &self.fish_list(l)[j])
            .map(|f| crate::bilaterus::Prey {
                widget_x: f.widget_x,
                widget_y: f.widget_y,
                size: f.size(),
                ultravore: f.is_ultravore(),
                // Virtual Tank: owned fish are never prey (`0x004fc070`).
                sheltered: (shelter && f.kind == crate::fish::FishKind::Guppy && f.stage < 2)
                    || (self.virtual_mode && f.state_ac >= 0),
                gone: f.dead,
            })
            .collect();
        // With Cyrax in, it hunts the pets too (tank5-and-bonus.md §2.6).
        let n_fish = prey.len();
        let pets = if self.boss.is_some() {
            self.pet_views()
        } else {
            Vec::new()
        };
        prey.extend(pets.iter().map(|v| crate::bilaterus::Prey {
            widget_x: v.widget_x,
            widget_y: v.widget_y,
            size: 80,
            ultravore: false,
            sheltered: false,
            gone: false,
        }));
        (refs, n_fish, pets, prey)
    }

    /// Bilaterus `k`'s update results: its records, the pets and fish it
    /// ate, then [`Self::bilaterus_out`]. False when it is gone.
    fn bilaterus_meals(
        &mut self,
        k: usize,
        mut out: crate::bilaterus::BilOut,
        refs: &[(u8, usize)],
        n_fish: usize,
        pets: &[final_battle::PetView],
    ) -> bool {
        // remaster: its event records in order, "eaten" at the fish (a
        // pet's comes from `lose_pet`).
        let events: Vec<Event> = std::mem::take(&mut out.events)
            .into_iter()
            .filter_map(|e| {
                let at = match e {
                    crate::bilaterus::BilEvent::Ate(i) if i < n_fish => {
                        let f = &self.fish_list(refs[i].0)[refs[i].1];
                        Some((f.x, f.y))
                    }
                    _ => None,
                };
                e.record(at)
            })
            .collect();
        for e in events {
            self.log(e);
        }
        let mut ate = std::mem::take(&mut out.ate);
        let mut lost: Vec<(u8, usize)> = ate
            .iter()
            .filter(|&&i| i >= n_fish)
            .map(|&i| pets[i - n_fish].at)
            .collect();
        ate.retain(|&i| i < n_fish);
        lost.sort_unstable_by(|a, b| b.cmp(a));
        for (l, j) in lost {
            self.lose_pet(l, j, true);
        }
        if !ate.is_empty() {
            let mut victims: Vec<(u8, usize)> = ate.iter().map(|&i| refs[i]).collect();
            for &(l, j) in &victims {
                let f = &self.fish_list(l)[j];
                let (wx, wy) = (f.widget_x, f.widget_y);
                self.eat_gore(wx, wy);
            }
            victims.sort_unstable_by(|a, b| b.cmp(a));
            for (l, j) in victims {
                self.fish_list_mut(l).remove(j);
                if l == 1 {
                    self.carnivore_died();
                }
            }
        }
        self.bilaterus_out(k, out)
    }

    /// `Alien` death (`0x004f9c70`), kind 1.
    fn kill_alien(&mut self, i: usize) {
        let a = self.aliens.remove(i);
        // `has_aliens` is "an alien is in" (`0x004da780`: `+0xb8`/`+0xf4`
        // only): fish resume hunger and coins at once, even while missiles
        // still fly (`destructor_missiles`).
        self.has_aliens = self.aliens_in();
        // Stanley's ball (kind 2) targeting this alien goes with it
        // (slot 76); later alien indices shift down. Kind 0/1 missiles
        // keep flying after the alien dies (alien-kind6.md#44).
        self.missiles.retain(|m| m.kind != 2 || m.target != Some(i));
        for m in &mut self.missiles {
            if m.kind == 2 {
                if let Some(t) = &mut m.target
                    && *t > i
                {
                    *t -= 1;
                }
            }
        }
        let (ix, iy) = (a.widget_x, a.widget_y);
        // remaster: Puck's core drop comes first (`Tank6Pets.on_alien_death`;
        // docs/remaster-port/tank6-jaw-pets.md §3.5). No-op without a Puck.
        self.t6_on_alien_death(&a);
        // Diamond drop; none while Cyrax lives (remaster `_alien_death`).
        if self.boss.is_none() {
            let mut c = Coin::new(ix + 25, iy + 25, crate::coin::kind::DIAMOND);
            c.vy = -1.0;
            self.coins.push(c);
        }
        // `0x00539c90`: the wave ends once no alien and no missile is left.
        self.end_of_wave_check();
        // Gus (kind 4) bursts bigger: 2–3, 4–6 and 2–3 rounds
        // (alien-kind4.md#43-death-0x004f9c701-kind-4); so does a mini
        // (remaster `_alien_death_effects`, `big` for type 20).
        let big = matches!(a.kind, 4 | 20);
        self.death_debris(ix, iy, big);
        if a.kind == 20 {
            // remaster: EXPLOSION4 and no corpse.
            self.log(Event::at("snd_explosion4", a.x, a.y));
            self.play(0x11f, Sound::Explosion4);
            return;
        }
        // remaster: the death's event, after the debris draws.
        self.log(Event::at("explosion", a.x, a.y));
        // Death sounds (`0x004fa01e`, `0x004fa03e`).
        self.play(0x11d, Sound::Explode);
        self.play(0x11e, Sound::Explosion1);
        // Gus leaves no corpse.
        if big {
            return;
        }
        // AddDeadAlien gets trunc(x, y) (`0x004fa6ae`): the stroke animation
        // can move the alien after its widget position was set.
        // remaster: the Abyss Jaw's wreck faces its facing (`flip`).
        let right = if a.kind == abyss_jaw::KIND {
            a.last_vx >= 0.0
        } else {
            a.vx > 0.0
        };
        self.dead_aliens.push(DeadAlien::new(
            a.x as i32,
            a.y as i32,
            a.cel,
            a.kind,
            right,
        ));
    }

    /// An alien's death debris (§4.3 step 5): three bursts of effect
    /// shots, bigger for `big` (Gus, minis). Bubbles draw the global
    /// stream (not modelled).
    fn death_debris(&mut self, ix: i32, iy: i32, big: bool) {
        let gus = big;
        let n = (self.rng.next_u31() & 1) + if gus { 2 } else { 0 };
        for _ in 0..n {
            self.rng.next_range(70);
            self.rng.next_range(70);
            self.rng.next_range(50);
            self.rng.next_range(50);
        }
        let n = self.rng.next_range(3) + if gus { 4 } else { 0 };
        for _ in 0..n {
            let k = self.rng.next_range(3) as i32 + 3;
            let y = self.rng.next_range(50) as i32 + 20 + iy;
            let x = self.rng.next_range(50) as i32 + 20 + ix;
            self.add_effect_shot(x, y, k);
            let k = self.rng.next_range(3) as i32 + 3;
            let y = self.rng.next_range(30) as i32 + 40 + iy;
            let x = self.rng.next_range(30) as i32 + 40 + ix;
            self.add_effect_shot(x, y, k);
        }
        let n = (self.rng.next_u31() & 1) + if gus { 2 } else { 0 };
        for _ in 0..n {
            let k = (self.rng.next_u31() & 1) as i32 + 6;
            let y = self.rng.next_range(50) as i32 + 20 + iy;
            let x = self.rng.next_range(50) as i32 + 20 + ix;
            self.add_effect_shot(x, y, k);
            let k = (self.rng.next_u31() & 1) as i32 + 6;
            let y = self.rng.next_range(30) as i32 + 40 + iy;
            let x = self.rng.next_range(30) as i32 + 40 + ix;
            self.add_effect_shot(x, y, k);
        }
    }

    /// `DeadAlien::Update` (`0x004f6050`): debris bursts every 7 ticks.
    fn update_dead_aliens(&mut self) {
        self.update_dead_aliens_from(0);
    }

    /// Corpses from index `n` on, made during the object pass. Deluxe:
    /// they join the end of the update list and update this tick.
    /// remaster: C03, they wait for the dead-alien pass (after the aliens
    /// and missiles this tick, or next tick).
    fn update_new_dead_aliens(&mut self, n: usize) {
        if !self.rules.remaster {
            self.update_dead_aliens_from(n);
        }
    }

    /// [`Self::update_dead_aliens`] for the corpses from index `start` on.
    fn update_dead_aliens_from(&mut self, start: usize) {
        let mut i = start;
        while i < self.dead_aliens.len() {
            let d = &mut self.dead_aliens[i];
            if d.life < 1 {
                self.dead_aliens.remove(i);
                continue;
            }
            d.life -= 1;
            let (life, ix, iy) = (d.life, d.widget_x, d.widget_y);
            // remaster: every corpse queues its rumble (`_update_dead_alien`).
            if life % 5 == 0 && life > 50 {
                self.log(Event::new("snd_explode"));
            }
            // Rumble every 5th tick above 50, from the freshest corpse only
            // (`0x004e54f0`), louder while fresh. No RNG.
            if life % 5 == 0
                && life > 50
                && self.dead_aliens.iter().all(|o| o.life <= life)
                && self.sample_ready(0x11d, 3)
            {
                let t = life - 50;
                let v = if t < 75 {
                    ((75 - t) * 25 + 100 * t) / 75
                } else {
                    100
                };
                self.sounds.push(Played {
                    sound: Sound::Explode,
                    volume: f64::from(v.clamp(25, 100)) / 100.0,
                });
            }
            if life % 7 == 0 && life > 50 {
                // Two bubbles (positions only; bubbles draw global RNG).
                self.rng.next_range(70);
                self.rng.next_range(70);
                self.rng.next_range(50);
                self.rng.next_range(50);
                for (k6, wide) in [(false, true), (false, false), (true, true), (true, false)] {
                    let k = if k6 {
                        (self.rng.next_u31() & 1) as i32 + 6
                    } else {
                        self.rng.next_range(3) as i32 + 3
                    };
                    let (m, o) = if wide { (50, 20) } else { (30, 40) };
                    let y = self.rng.next_range(m) as i32 + o + iy;
                    let x = self.rng.next_range(m) as i32 + o + ix;
                    self.add_effect_shot(x, y, k);
                }
            }
            let floor_after = self.rules.remaster;
            self.dead_aliens[i].drift_with(floor_after);
            i += 1;
        }
    }

    /// The Sneeze of Power (`0x00543f40`, pet-nostradamus.md#sneeze-of-power-0x00543f40).
    /// All draws on the global stream; the bubbles are cosmetic (their own
    /// draws aren't modelled, as for every board bubble).
    fn sneeze(&mut self) {
        if self.global_rng.next_range(100) >= 50 {
            return;
        }
        let mut noses = 0;
        for f in self
            .fish_pets
            .iter()
            .filter(|f| f.kind == crate::fish::FishKind::Nostradamus)
        {
            noses += 1;
            let _ = (f.widget_x, f.widget_y);
            for _ in 0..5 {
                self.global_rng.next_range(21);
                self.global_rng.next_range(21);
            }
        }
        self.shake = 30;
        self.play(0x110, Sound::Bubbles);
        for _ in 0..noses.min(5) {
            // A queued SOUND_SNEEZE, delay `r % 150 + 100` (not modelled).
            self.global_rng.next_range(150);
        }
        self.wave_countdown = 635;
        self.music = Some(Music::Tank);
        self.show_message("Attack Postponed by Sneeze of Power!", false, -1);
    }

    /// Wave countdown (`Board::Update` `0x005481c4`..`0x00548e05`), tank 1.
    /// The wave kind's re-roll after a wave spawns (the remaster's
    /// `_reroll_selector`): 1-5, 2-5, 3-2, 3-5 and tank 4 draw the next
    /// wave's kind; the other levels keep theirs.
    pub fn reroll_wave_kind(&mut self) {
        // remaster: tank 6 (`Tank6Waves.reroll`).
        if self.tank == 6 && self.rules.remaster {
            let rng = &mut self.rng;
            self.wave_kind = crate::tank6::reroll(self.level, self.wave_kind, || rng.next_u31());
            return;
        }
        if self.tank == 1 && self.level == 5 {
            self.wave_kind = if self.rng.next_u31() & 1 != 0 { 3 } else { 9 };
        }
        // 2-5's re-roll (alien-kind4.md#1-wave-timing): a pair
        // becomes 4 or 5, then 1 in 10 swaps 4 ↔ 5, else 1 in 20
        // makes the next wave the pair.
        if self.tank == 2 && self.level == 5 {
            if self.wave_kind == 9 {
                self.wave_kind = (!self.rng.next_u31() & 1) as i32 | 4;
            }
            if self.rng.next_u31().is_multiple_of(10) {
                self.wave_kind = if self.wave_kind != 5 { 5 } else { 4 };
            } else if self.rng.next_u31().is_multiple_of(20) {
                self.wave_kind = 9;
            }
        }
        // Tank 3 re-rolls (`0x00548cb0`): 3-2 has a 1-in-10
        // 4↔5 swap (1 draw); 3-5 re-draws between 6 and 7
        // (1 draw, always applied).
        if self.tank == 3 && self.level == 2 {
            if self.rng.next_u31().is_multiple_of(10) {
                self.wave_kind = if self.wave_kind != 5 { 5 } else { 4 };
            }
        }
        if self.tank == 3 && self.level == 5 {
            // remaster: C38, the polarity is the other way round (6 on an
            // even draw).
            let odd = self.rng.next_u31() & 1;
            self.wave_kind = if self.rules.remaster {
                odd as i32 | 6
            } else {
                (!odd & 1) as i32 | 6
            };
        }
        // Tank 4 re-rolls (remaster `_reroll_selector`, tank4.md
        // §1.6; not in docs/re): 4-3 4 or 10, 4-4 8 or 11, 4-5
        // `r % 5`: 0–1 → 10, 2–3 → 11, 4 → 8.
        if self.tank == 4 {
            match self.level {
                3 => self.wave_kind = if self.rng.next_u31() & 1 != 0 { 4 } else { 10 },
                4 => self.wave_kind = if self.rng.next_u31() & 1 != 0 { 8 } else { 11 },
                5 => {
                    self.wave_kind = match self.rng.next_range(5) {
                        0 | 1 => 10,
                        2 | 3 => 11,
                        _ => 8,
                    }
                }
                _ => {}
            }
        }
    }

    fn update_waves(&mut self) {
        if self.wave_2c4 != 0 {
            self.wave_2c4 -= 1;
        }
        // Skipped while any alien or missile (Stanley's balls) exists
        // (`alien-sylvester.md#per-tick-countdown`, step 2).
        // remaster: C38, the countdown pauses for the boss but not for
        // missiles (`_step_wave`).
        let paused = if self.rules.remaster {
            self.aliens_in() || self.boss.is_some()
        } else {
            self.aliens_in() || !self.missiles.is_empty()
        };
        if paused || self.wave_kind == 0 {
            return;
        }
        self.wave_countdown -= 1;
        // remaster: C38, a 30-tick shake before every wave but on tank 5,
        // and no Sneeze of Power.
        let remaster_30 = self.rules.remaster && self.wave_countdown == 30;
        if remaster_30 && self.tank != 5 {
            self.shake = 30;
        }
        match self.wave_countdown {
            // One-time hints (`0x005483e0`): each pauses the board until
            // dismissed, then is marked shown (`+0x4b3`, `+0x4b4`, `+0x4c1`).
            // TODO(spec): the virtual-tank/mode checks on this path.
            276 => {
                let hint = match (self.tank, self.level) {
                    (1, 2) if !self.hints[HINT_DANGER] => Some((HINT_DANGER, Dialog::AlienWarning)),
                    (1, 2) if !self.hints[HINT_BATTLE_TIP] => {
                        Some((HINT_BATTLE_TIP, Dialog::BattleTip))
                    }
                    (2, 3) if !self.hints[HINT_NEW_BREED] => {
                        Some((HINT_NEW_BREED, Dialog::NewBreed))
                    }
                    _ => None,
                };
                if let Some((i, d)) = hint {
                    self.hints[i] = true;
                    self.paused = true;
                    self.dialog = Some(d);
                }
            }
            275 => {
                // The warning line (board.md#the-alien-warning-line).
                // TODO(spec): kinds 4–8 and 0x15 (tanks 2–5), and 4-4's
                // "FOURTEEN ALIEN SIGNATURES".
                let text = match self.wave_kind {
                    9..=12 => "MULTIPLE ALIEN SIGNATURES DETECTED",
                    4 => "ALIEN SIGNATURE TYPE-G DETECTED",
                    5 => "ALIEN SIGNATURE TYPE-D DETECTED",
                    6 => "ALIEN SIGNATURE TYPE-U DETECTED",
                    7 => "ALIEN SIGNATURE TYPE-P DETECTED",
                    _ => "ENEMY APPROACHING",
                };
                // remaster: the "warning" event only flashes the tank red
                // and sounds; no warning line.
                if !self.rules.remaster {
                    message::show_warning(&mut self.message, text);
                }
                self.music = Some(Music::Alien);
                self.log(Event::new("warning"));
                self.play(0x106, Sound::Awooga);
                self.wave_a = (
                    self.rng.next_range(450) as i32 + 20,
                    self.rng.next_range(195) as i32 + 105,
                );
                self.wave_b = (
                    self.rng.next_range(450) as i32 + 20,
                    self.rng.next_range(195) as i32 + 105,
                );
            }
            // Sneeze of Power (`0x00543f40`, pet-nostradamus.md): with a
            // nose in, a 50 % chance (global stream) to postpone the wave.
            30 if !remaster_30
                && self.tank != 5
                && self
                    .fish_pets
                    .iter()
                    .any(|f| f.kind == crate::fish::FishKind::Nostradamus) =>
            {
                self.sneeze();
            }
            // `0x0054b1a0(1, 1, 0)`: the alien song moves on to its fight
            // section as the alien arrives.
            1 => self.music = Some(Music::AlienFight),
            c if c <= 0 => {
                self.wave_2c4 = 35;
                // `AddAlien` (`0x00545620`): wave kind 9 is two aliens,
                // Sylvester at A then Balrog at B, each added in full. The
                // tank-4 pairs (remaster-port/tank4.md §1.6): 10 = kind 7 at
                // A + 3 at B, 11 = 5 at A + 6 at B, 12 = 3 at A + 8 at B.
                let spawns: &[(i32, (i32, i32))] = match self.wave_kind {
                    9 => &[(1, self.wave_a), (3, self.wave_b)],
                    10 => &[(7, self.wave_a), (3, self.wave_b)],
                    11 => &[(5, self.wave_a), (6, self.wave_b)],
                    12 => &[(3, self.wave_a), (8, self.wave_b)],
                    // remaster: tank 6's pairs (`Tank6Waves.spawn`).
                    29 if self.rules.remaster => &[(28, self.wave_a), (3, self.wave_b)],
                    30 if self.rules.remaster => &[(28, self.wave_a), (5, self.wave_b)],
                    k => &[(k, self.wave_a)],
                };
                for &(kind, (x, y)) in spawns {
                    if kind == 8 {
                        self.spawn_bilaterus(x, y);
                        self.log(alien_event(8, f64::from(x), f64::from(y)));
                        continue;
                    }
                    let a = self.new_alien(x, y, kind); // C06
                    self.log(alien_event(kind, f64::from(x), f64::from(y)));
                    self.warps.push(Warp::for_alien(&a));
                    self.aliens.push(a);
                    // Its shadow (remaster: C02, none).
                    self.shadow_draw();
                    // Arrival roar (kinds 1–3) or Gus's guffaw, played
                    // directly.
                    let arrival = match kind {
                        4 => Sound::Guffaw,
                        5 => Sound::Interfer,
                        6 => Sound::Roar2,
                        7 => Sound::Roar3,
                        _ => Sound::Roar,
                    };
                    self.sounds.push(arrival.into());
                }
                self.has_aliens = true;
                self.reroll_wave_kind();
                self.waves += 1;
                self.wave_countdown = 3000;
            }
            _ => {}
        }
    }

    /// Coin-collect sounds (`0x004e51f0`); silver/gold pick a variant with
    /// one draw when the sample isn't throttled (`0x005383d0`).
    /// Diamonds and pearls play a fixed sample (`0x00538470`, no RNG).
    /// TODO(spec): treasure chests and the other kinds' samples.
    /// [`Self::play_collect_sound`] for a coin of `kind` at (`x`, `y`)
    /// just collected; remaster: queues its "coin" record.
    fn collect_coin_sound(&mut self, kind: i32, x: f64, y: f64) {
        let n = self.sounds.len();
        self.play_collect_sound(kind);
        self.log_coin(kind, x, y, n);
    }

    /// remaster: the "coin" record (`collect_coin`): `snd` names the
    /// sample started since `sounds[n]` ("" when it was throttled).
    fn log_coin(&mut self, kind: i32, x: f64, y: f64, n: usize) {
        let snd = match self.sounds.get(n).map(|p| p.sound) {
            Some(Sound::Points) => "points",
            Some(Sound::Points2) => "points2",
            Some(Sound::Points3) => "points3",
            Some(Sound::Points4) => "points4",
            Some(Sound::Diamond) => "diamond",
            Some(Sound::Pearl) => "pearl",
            Some(Sound::Treasure) => "chest",
            Some(Sound::BonusCollect) => "bonuscollect",
            _ => "",
        };
        self.log(
            Event::at("coin", x, y)
                .with("kind", Val::I(i64::from(kind)))
                .with("snd", Val::S(snd)),
        );
    }

    fn play_collect_sound(&mut self, kind: i32) {
        // `0x005383d0` (POINTS family) also for Shrapnel's bomb (0x11).
        // remaster: C04, `_coin_snd` plays the points family (gate, then
        // the `r & 3` variant draw) for every kind but 4-7, 11-14 and 21.
        let points = if self.rules.remaster {
            !matches!(kind, 4..=7 | 11..=14 | 21)
        } else {
            matches!(kind, 1 | 2 | 3 | 8 | 9 | 10 | 0x11)
        };
        // remaster: on a Virtual Tank board `_coin_snd` plays the plain
        // points sample (after the variant draw) and the bonus collect for
        // a chest.
        let quiet = self.rules.remaster && self.virtual_mode;
        if points && self.sample_ready(0x12c, 3) {
            let r = self.rng.next_u31() & 3;
            let r = if quiet { 0 } else { r };
            self.sounds.push(Sound::points(r).into());
        } else if matches!(kind, 4 | 5 | 11 | 12) {
            self.play(0x116, Sound::Diamond);
        } else if matches!(kind, 6 | 13) {
            // The chest plays the pearl sample (`0x004e51f0`).
            self.play(0x12b, Sound::Pearl);
        } else if quiet && matches!(kind, 7 | 14) {
            self.play(0x10f, Sound::BonusCollect);
        } else if matches!(kind, 7 | 14) {
            // TREASURE (BONUSCOLLECT in the Virtual Tank and with
            // `board+0x2a5`, not modelled).
            self.play(0x142, Sound::Treasure);
        }
    }

    /// `0x005381f0`: may sample `id` play now (≥ `gap` ticks since last)?
    /// Records the play when it may.
    fn sample_ready(&mut self, id: usize, gap: i32) -> bool {
        let slot = &mut self.sample_last[id - 0x106];
        if self.clock.wrapping_sub(*slot) >= gap {
            *slot = self.clock;
            self.sample_stamps.push(id);
            true
        } else {
            false
        }
    }

    /// `0x00538230(id, 3, 1.0)`: play a throttled sample (no RNG).
    fn play(&mut self, id: usize, sound: Sound) {
        self.play_throttled(id, 3, sound);
    }

    /// `0x00538230(id, gap, 1.0)`.
    /// remaster: C29, a click on Walter's whole widget always lands: he
    /// punches if he can (`walter_click`; not counted on tank 5).
    pub(super) fn walter_click_remaster(&mut self, x: i32, y: i32) -> Option<ClickResult> {
        let i = self.fish_pets.iter().position(|f| {
            f.kind == crate::fish::FishKind::Walter
                && (f.widget_x..f.widget_x + 80).contains(&x)
                && (f.widget_y..f.widget_y + 80).contains(&y)
        })?;
        let tank5 = self.tank == 5;
        if self.fish_pets[i].walter_click(tank5) {
            self.play(0x136, Sound::Sfx);
        }
        Some(ClickResult::Ignored)
    }

    /// A fighter pet's hit (Rufus, Itchy, Gash): PUNCH with the pet's own
    /// gap, and the hit logged in `punch_marks` whether it played or not.
    /// remaster: `(x, y)` is the alien (or head) punched, for the
    /// "itchy" record (`_pet_punch`); `snd` says the PUNCH played.
    fn pet_punch(&mut self, gap: i32, (x, y): (f64, f64)) {
        let at = self.sounds.len();
        self.play_throttled(0x130, gap, Sound::Punch);
        let played = self.sounds.len() > at;
        self.punch_marks.push((at, played));
        self.log(Event::at("itchy", x, y).with("snd", Val::B(played)));
    }

    /// Alien `a`'s float position.
    fn alien_xy(&self, a: usize) -> (f64, f64) {
        (self.aliens[a].x, self.aliens[a].y)
    }

    fn play_throttled(&mut self, id: usize, gap: i32, sound: Sound) {
        if self.sample_ready(id, gap) {
            self.sounds.push(sound.into());
        }
    }

    /// `Board::AddFood` (`0x00543280`) for a player pellet.
    /// `Board::AddFood(x, y, 0, 0, delay, −1)` for a player drop. With a
    /// star potion armed the pellet is the potion: level 3, disarmed, no
    /// DROPFOOD (`0x00543469`). A guppy click pays the price even then.
    fn add_food_delay(&mut self, x: i32, y: i32, delay: i32) -> ClickResult {
        let extra = self
            .foods
            .iter()
            .filter(|f| f.motion != 0 || f.kind != 0)
            .count() as i32;
        if self.foods.len() as i32 >= self.max_food + extra {
            // The refund `0x0053c280`: not with aliens in, nor while a star
            // potion is armed (a guppy click still paid; food.md#dropping-food).
            if !self.has_aliens && !self.potion_armed && !self.virtual_mode {
                self.money += self.food_price;
            }
            // `AddFood` (`0x00543386`): on 1-1 the one-pellet hint; on 1-2,
            // once food quantity is for sale, the upgrade hint (id 0xd).
            if self.message.idle() {
                if self.tutorial {
                    self.show_message(
                        "You can only drop 1 food pellet at a time for now",
                        false,
                        6,
                    );
                } else if (self.tank, self.level) == (1, 2)
                    && self.shop.revealed[Slot::FoodQuantity as usize]
                {
                    self.show_message(
                        "Upgrade Food Quantity to drop more food at once!",
                        false,
                        0xd,
                    );
                }
            }
            return ClickResult::FoodLimit;
        }
        let mut food = Food::new_pellet(x, y, self.food_level, &mut self.rng);
        food.delay = delay;
        if self.potion_armed {
            food.level = 3;
            self.potion_armed = false;
        } else if self.sample_ready(0x118, 3) {
            self.sounds.push(Sound::DropFood.into());
        }
        self.foods.push(food);
        // remaster: `spawn_food` queues "drop" at the pellet's point.
        self.log(Event::at("drop", f64::from(x), f64::from(y)));
        ClickResult::FoodDropped
    }

    /// `AddFood(x, y, 0, tossed 1, 0, level)` for Nimbus: the player's drop
    /// path (limit check, one draw, DROPFOOD) with the tossed flag.
    fn add_tossed_food(&mut self, x: i32, y: i32, level: i32) {
        let extra = self
            .foods
            .iter()
            .filter(|f| f.motion != 0 || f.kind != 0)
            .count() as i32;
        if self.foods.len() as i32 >= self.max_food + extra {
            // TODO(spec): the limit path's refund and hint (pet-nimbus.md
            // open question).
            return;
        }
        let mut food = Food::new_pellet(x, y, level, &mut self.rng);
        food.tossed = true;
        // Made during the object pass: it updates this tick (board.md;
        // `zoo_d_02` tick 2665 shows anim 1 and y − 8 on its first read).
        food.update();
        self.foods.push(food);
        if self.sample_ready(0x118, 3) {
            self.sounds.push(Sound::DropFood.into());
        }
    }

    /// One logic tick (28 ms) with this tick's inputs.
    pub fn step(&mut self, inputs: &[Input]) {
        self.apply_inputs(inputs);
        self.update();
    }

    /// The input half of [`Self::step`]: clears this step's sounds and
    /// music request, then applies `inputs`. [`Self::update`] is the rest.
    pub fn apply_inputs(&mut self, inputs: &[Input]) {
        self.artifacts.made = 0;
        self.sounds.clear();
        self.punch_marks.clear();
        self.sample_stamps.clear();
        self.music = None;
        self.hold_now = false;
        for i in inputs {
            // remaster: C03, objects the last input made get their
            // insertion numbers in order.
            self.stamp_new();
            // The PRESTO CHANGE-O dialog covers the screen: it takes every
            // mouse event while it is up (pet-presto.md#the-petdialog-0x005355c0).
            if let Some(d) = &mut self.pet_dialog {
                match *i {
                    Input::Click { x, y } | Input::RightClick { x, y } => d.down(&self.owned, x, y),
                    Input::Release { x, y } | Input::RightRelease { x, y } => {
                        use crate::presto::DialogPick;
                        match d.up(&self.owned, x, y) {
                            DialogPick::None => {}
                            DialogPick::Cancel => self.pet_dialog = None,
                            DialogPick::Pet(n) => {
                                self.pet_dialog = None;
                                self.presto_change(n);
                            }
                        }
                    }
                    Input::SetPaused(p) => {
                        self.paused = p;
                        self.focus_paused = p;
                    }
                    Input::DismissDialog | Input::Buy(_) | Input::DropFood { .. } => {}
                    Input::Hold { .. } => {}
                    Input::HoldEnd => self.feed_hold = None,
                }
                continue;
            }
            match *i {
                // remaster: C43, the view passes presses on the menu bar
                // (y ≤ 75) only to the shop buttons, and those not while
                // paused (`_on_shop`); the board never sees them.
                Input::Click { x, y } if self.rules.remaster && y <= 75 => {
                    if let Some(slot) = self.shop.hit(x, y)
                        && self.dialog.is_none()
                        && !self.paused
                    {
                        self.purchase(slot);
                    }
                }
                Input::Buy(_) if self.rules.remaster && self.paused => {}
                // The focus-loss pause is the "Game Paused" dialog (id 18,
                // `zoo_b_01`): clicks go to it, not the board.
                Input::Click { x, y } if self.dialog.is_none() && !self.focus_paused => {
                    self.click(x, y);
                }
                Input::RightClick { x, y } if self.dialog.is_none() && !self.focus_paused => {
                    self.right_click(x, y);
                }
                Input::Click { .. } | Input::RightClick { .. } => {}
                // The "Game Paused" dialog's button resumes the board.
                // Only SetPaused(false) or DismissDialog can unpause;
                // a raw Release that missed the dialog's OK button is
                // a no-op (the replay injects SetPaused(false) when the
                // capture shows the transition).
                Input::DismissDialog if self.focus_paused && self.dialog.is_none() => {
                    self.paused = false;
                    self.focus_paused = false;
                }
                Input::DismissDialog | Input::Release { .. } => self.dismiss_dialog(),
                Input::RightRelease { .. } => {}
                Input::Buy(slot) if self.dialog.is_none() => {
                    self.purchase(slot);
                }
                Input::Buy(_) => {}
                Input::SetPaused(p) => {
                    if self.dialog.is_none() {
                        self.paused = p;
                        self.focus_paused = p;
                    }
                }
                Input::DropFood { x, y } if self.dialog.is_none() && !self.focus_paused => {
                    if !self.potion_armed {
                        if self.money < self.food_price {
                            continue;
                        }
                        self.money -= self.food_price;
                    }
                    self.add_food_delay(x, y, 0);
                }
                Input::DropFood { .. } => {}
                Input::Hold { x, y } => {
                    self.hold_pos = (x, y);
                    self.hold_now = true;
                }
                Input::HoldEnd => self.feed_hold = None,
            }
        }
        self.stamp_new();
    }

    /// Value of collected coins still flying to the counter
    /// (`PendingCollectValue` @ `0x0053a0b0`).
    pub fn pending_coin_value(&self) -> i32 {
        self.coins
            .iter()
            .filter(|c| c.collected)
            .map(|c| c.value() * c.multiplier)
            .sum()
    }

    /// `Board::TrySpend(price, buzz = 1)` (`0x00540b30`). Money may go
    /// negative when coins in flight cover the gap.
    fn try_spend(&mut self, price: i32) -> bool {
        // Virtual Tank: everything the board sells is free (`0x00540b65`).
        if self.virtual_mode {
            return true;
        }
        if self.money < price && self.money + self.pending_coin_value() < price {
            // remaster: C40, a failed buy gives no feedback (`try_pay`).
            if self.rules.remaster {
                return false;
            }
            if self.sample_ready(0x112, 3) {
                self.sounds.push(Sound::Buzzer.into());
            }
            self.money_flash = 70;
            if self.money == 0 && self.tutorial && self.dialog.is_none() {
                self.paused = true;
                self.dialog = Some(Dialog::OutOfMoney);
            }
            return false;
        }
        self.money -= price;
        true
    }

    /// `Board::Purchase(slot)` (`0x00549380`).
    pub fn purchase(&mut self, slot: Slot) -> ClickResult {
        let i = slot as usize;
        if !self.shop.revealed[i] {
            return ClickResult::Ignored;
        }
        // remaster: C40, nothing sells once the level is won or lost, and
        // the egg piece stops at 4 (`_buy` / `shop_available`).
        if self.rules.remaster
            && (self.level_complete
                || self.dialog == Some(Dialog::GameOver)
                || (slot == Slot::EggPiece && self.egg_count >= EGG_DONE))
        {
            return ClickResult::Ignored;
        }
        let price = self.shop.price[i];
        let ok = match slot {
            Slot::Guppy => self.buy_guppy(price),
            Slot::EggPiece => self.buy_egg_piece(price),
            Slot::FoodQuality => self.buy_food_quality(price),
            Slot::FoodQuantity => self.buy_food_quantity(price),
            Slot::Carnivore => self.buy_carnivore(price),
            Slot::Weapon => self.buy_weapon(price),
            Slot::StarPotion => self.buy_star_potion(price),
            Slot::Starcatcher => self.buy_starcatcher(price),
            Slot::Guppycruncher => self.buy_guppycruncher(price),
            Slot::Breeder => self.buy_breeder(price),
            Slot::Ultravore => self.buy_ultravore(price),
            Slot::Beetlemuncher => self.buy_beetlemuncher(price),
            Slot::Bubblefin | Slot::Coralback | Slot::BellConch => self.buy_t6(slot, price),
        };
        if ok && self.rules.remaster {
            self.remaster_bought(slot);
        }
        if ok {
            ClickResult::Bought(slot)
        } else {
            ClickResult::CantAfford
        }
    }

    /// remaster: C21/C41, after a purchase (`buy`): the slots it unlocks
    /// (`purchase_unlock`), then its sounds: BUY for every item, GROW for
    /// a creature, SPLASHBIG for a carnivore, HATCH for the winning egg
    /// piece. Not throttled.
    fn remaster_bought(&mut self, slot: Slot) {
        let (tank, level) = (self.tank, self.level);
        let unlock: &[Slot] = match slot {
            Slot::FoodQuality if (tank, level) == (1, 2) => &[Slot::FoodQuantity, Slot::EggPiece],
            Slot::Carnivore if tank == 4 && level > 1 => {
                &[Slot::Ultravore, Slot::Weapon, Slot::EggPiece]
            }
            Slot::Carnivore if tank == 4 => &[Slot::EggPiece],
            Slot::Carnivore | Slot::Starcatcher | Slot::Beetlemuncher | Slot::Ultravore => {
                &[Slot::Weapon, Slot::EggPiece]
            }
            Slot::Guppycruncher if level == 1 => &[Slot::EggPiece],
            Slot::Guppycruncher => &[Slot::Beetlemuncher],
            // remaster: tank 6 (`purchase_unlock` 13).
            Slot::Coralback if tank == 6 && level >= 2 => {
                &[Slot::EggPiece, Slot::BellConch, Slot::Weapon]
            }
            Slot::Coralback => &[Slot::EggPiece],
            _ => &[],
        };
        for &u in unlock {
            self.shop.reveal(u, true);
        }
        self.sounds.push(Sound::Buy.into());
        // remaster: the queue records the purchase, then its sounds.
        self.log(Event::new("buy").with("action", Val::I(slot as i64)));
        let creature = !matches!(
            slot,
            Slot::FoodQuality
                | Slot::FoodQuantity
                | Slot::StarPotion
                | Slot::Weapon
                | Slot::EggPiece
        );
        if creature {
            self.sounds.push(Sound::Grow.into());
            self.log(Event::new("snd_grow"));
        }
        if slot == Slot::Carnivore {
            self.sounds.push(Sound::SplashBig.into());
            self.log(Event::new("splashbig"));
        }
        // The win plays the hatch sample at once (`won`; the remaster's
        // applause 0.6 s later is not ported).
        if slot == Slot::EggPiece && self.level_complete {
            self.sounds.push(Sound::Hatch.into());
        }
    }

    /// Slot 0: spend, then `AddRandomGuppy` (12 draws with the splash).
    fn buy_guppy(&mut self, price: i32) -> bool {
        // Shown before TrySpend, even when pending coins then cover it.
        if self.tutorial && self.money < price {
            self.show_message(
                "You can't afford new fish yet! Collect more money!",
                false,
                0xe,
            );
        }
        if !self.try_spend(price) {
            return false;
        }
        self.add_random_guppy();
        self.arrow_buy_fish = false;
        // Purchase sounds: a throttled `SOUND_GROW` (`0x0054941c`), then a
        // splash variant picked with one unthrottled draw (`0x00538360`).
        // remaster: C41, `remaster_bought` plays them.
        if !self.rules.remaster {
            self.play(0x122, Sound::Grow);
            self.play_splash();
        }
        true
    }

    /// Slot 4 (`0x00549380` case 4): spend, `BuyCarnivore`, reveal 10 and
    /// 11 (tank 1), `SOUND_GROW`, then the splash draw.
    fn buy_carnivore(&mut self, price: i32) -> bool {
        if !self.try_spend(price) {
            return false;
        }
        self.add_carnivore();
        // remaster: C21/C41, `remaster_bought` unlocks and plays.
        if self.rules.remaster {
            return true;
        }
        // Tank 4 past level 1 reveals the Ultravore first (shop-bar.md).
        if self.tank == 4 && self.level > 1 {
            self.shop.reveal(Slot::Ultravore, true);
        }
        self.shop.reveal(Slot::Weapon, true);
        self.shop.reveal(Slot::EggPiece, true);
        self.play(0x122, Sound::Grow);
        self.play_splash();
        true
    }

    /// Slot 1 (shop-bar.md#per-slot-behaviour, tank4.md §1.5): spend,
    /// `0x005470a0` (a bought Breeder: 10 draws + shadow), GROW, the splash
    /// draw. No reveal.
    fn buy_breeder(&mut self, price: i32) -> bool {
        if !self.try_spend(price) {
            return false;
        }
        let x = self.rng.next_range(520) as i32 + 20;
        let y = self.rng.next_range(265) as i32 + 105;
        let mut f = Fish::new_breeder(x, y, &mut self.rng);
        f.vy = f64::from(self.rng.next_range(5) + 18);
        f.y = 30.0;
        f.widget_y = 30;
        f.vy_damp_timer = self.rng.next_range(10) as i32 + 45;
        self.breeders.push(f);
        self.shadow_draw();
        // remaster: C41, `remaster_bought` plays.
        if !self.rules.remaster {
            self.play(0x122, Sound::Grow);
            self.play_splash();
        }
        true
    }

    /// Slot 9 (shop-bar.md#per-slot-behaviour, tank4.md §1.5): spend,
    /// `0x00544e60` (12 draws + shadow), reveal 10 and 11, GROW, SPLASHBIG
    /// (no draw).
    fn buy_ultravore(&mut self, price: i32) -> bool {
        if !self.try_spend(price) {
            return false;
        }
        let x = self.rng.next_range(520) as i32 + 20;
        let y = self.rng.next_range(265) as i32 + 105;
        let mut f = Fish::new_ultravore(x, y, &mut self.rng);
        f.vy = f64::from(self.rng.next_range(5) + 25);
        f.y = 40.0;
        f.widget_y = 40;
        f.vy_damp_timer = self.rng.next_range(10) as i32 + 45;
        self.ultravores.push(f);
        self.shadow_draw();
        // remaster: C21/C41, `remaster_bought` unlocks and plays.
        if self.rules.remaster {
            return true;
        }
        self.shop.reveal(Slot::Weapon, true);
        self.shop.reveal(Slot::EggPiece, true);
        self.play(0x122, Sound::Grow);
        self.play(0x140, Sound::SplashBig);
        true
    }

    /// Slot 5 (`0x00549380` case 5, shop-bar.md#per-slot-behaviour): arms
    /// the potion (`+0x440`); the next tank click drops it. The first buy
    /// on 2-1/2-2 shows a hint. No RNG.
    fn buy_star_potion(&mut self, price: i32) -> bool {
        if self.potion_armed || !self.try_spend(price) {
            return false;
        }
        if !self.potion_hint_shown {
            self.potion_hint_shown = true;
            if self.level < 3 {
                self.show_message("Click on tank to drop star potion!", false, -1);
                self.message.timer = 180;
            }
        }
        self.potion_armed = true;
        // remaster: C41, `remaster_bought` plays BUY.
        if !self.rules.remaster && self.sample_ready(0x111, 3) {
            self.sounds.push(Sound::Buy.into());
        }
        true
    }

    /// Slot 6 (`0x00549380` case 6): spend, `BuyStarcatcher` (x, 4 ctor
    /// draws, shadow), reveal 10 and 11, GROW, the splash draw.
    fn buy_starcatcher(&mut self, price: i32) -> bool {
        if !self.try_spend(price) {
            return false;
        }
        let mut s = crate::starcatcher::Starcatcher::bought(&mut self.rng);
        s.shadow_y = self.shadow_draw();
        self.starcatchers.push(s);
        // remaster: C21/C41, `remaster_bought` unlocks and plays.
        if self.rules.remaster {
            return true;
        }
        self.shop.reveal(Slot::Weapon, true);
        self.shop.reveal(Slot::EggPiece, true);
        self.play(0x122, Sound::Grow);
        self.play_splash();
        true
    }

    /// Slot 7 (`0x00549380` case 7): spend, `BuyGuppycruncher` (x, 4 ctor
    /// draws, shadow), SOUND_GROW, splash draw; reveal 11 (level 1) or
    /// reveal 8 (level ≠ 1). guppycruncher.md#spawn.
    fn buy_guppycruncher(&mut self, price: i32) -> bool {
        if !self.try_spend(price) {
            return false;
        }
        let mut g = crate::guppycruncher::Guppycruncher::bought(&mut self.rng);
        g.shadow_y = self.shadow_draw();
        self.guppycrunchers.push(g);
        // remaster: C21/C41, `remaster_bought` unlocks and plays.
        if self.rules.remaster {
            return true;
        }
        self.play(0x122, Sound::Grow);
        self.play_splash();
        if self.level == 1 {
            self.shop.reveal(Slot::EggPiece, true);
        } else {
            self.shop.reveal(Slot::Beetlemuncher, true);
        }
        true
    }

    /// Slot 8 (`0x00549380` case 8, beetlemuncher.md#construction):
    /// spend, `BuyBeetlemuncher` (x, y, 7 ctor draws, vy, damp, shadow),
    /// reveal 10 and 11, GROW, the splash draw. C23.
    fn buy_beetlemuncher(&mut self, price: i32) -> bool {
        if !self.try_spend(price) {
            return false;
        }
        let x = self.rng.next_range(520) as i32 + 20;
        let y = self.rng.next_range(265) as i32 + 105;
        let mut f = Fish::new_beetlemuncher(x, y, &mut self.rng);
        f.vy = f64::from(self.rng.next_range(5) + 23);
        f.y = 40.0;
        f.widget_y = 40;
        f.vy_damp_timer = self.rng.next_range(10) as i32 + 45;
        self.beetlemunchers.push(f);
        self.shadow_draw();
        // remaster: C21/C41, `remaster_bought` unlocks and plays.
        if self.rules.remaster {
            return true;
        }
        self.shop.reveal(Slot::Weapon, true);
        self.shop.reveal(Slot::EggPiece, true);
        self.play(0x122, Sound::Grow);
        self.play_splash();
        true
    }

    /// Slot 10: laser +1, cap 12 (`shop-bar.md#per-slot-behaviour`). No
    /// RNG. At 12 the original also shows "Hold down mouse button for Rapid
    /// Fire!" (static; not reached in a capture yet).
    fn buy_weapon(&mut self, price: i32) -> bool {
        if self.laser >= 12 || !self.try_spend(price) {
            return false;
        }
        self.laser += 1;
        if self.laser == 12 {
            self.show_message("Hold down mouse button for Rapid Fire!", false, -1);
        }
        // remaster: C41, `remaster_bought` plays BUY.
        if !self.rules.remaster && self.sample_ready(0x111, 3) {
            self.sounds.push(Sound::Buy.into());
        }
        true
    }

    /// Slot 2: food quality +1 (cap 2). On 1-2 it reveals quantity and
    /// the egg (`shop-bar.md#per-slot-behaviour`). No RNG.
    fn buy_food_quality(&mut self, price: i32) -> bool {
        if self.food_level >= 2 || !self.try_spend(price) {
            return false;
        }
        self.arrow_food_quality = false;
        self.food_level += 1;
        if self.rules.remaster {
            // remaster: C21, the 1-2 hint on every buy (one-time);
            // `remaster_bought` unlocks.
            if (self.tank, self.level) == (1, 2) {
                self.show_message(
                    "Upgrade Food Quantity to drop more food at once!",
                    false,
                    0xc,
                );
            }
        } else if self.tank == 1 && self.level == 2 && !self.shop.revealed[Slot::EggPiece as usize]
        {
            self.shop.reveal(Slot::FoodQuantity, true);
            self.shop.reveal(Slot::EggPiece, true);
            self.show_message(
                "Upgrade Food Quantity to drop more food at once!",
                false,
                0xc,
            );
        }
        // remaster: C41, `remaster_bought` plays BUY.
        if !self.rules.remaster && self.sample_ready(0x111, 3) {
            self.sounds.push(Sound::Buy.into());
        }
        true
    }

    /// Slot 3: food quantity +1 (cap 9). No RNG.
    fn buy_food_quantity(&mut self, price: i32) -> bool {
        if self.max_food >= 9 || !self.try_spend(price) {
            return false;
        }
        if self.tank == 1 && self.max_food == 1 {
            self.show_message("Hold down mouse button to Auto-Feed!", false, -1);
        }
        self.max_food += 1;
        // remaster: C41, `remaster_bought` plays BUY.
        if !self.rules.remaster && self.sample_ready(0x111, 3) {
            self.sounds.push(Sound::Buy.into());
        }
        true
    }

    /// Slot 11: `Board::BuyEggPiece` (`0x00545960`). No RNG.
    fn buy_egg_piece(&mut self, price: i32) -> bool {
        if !self.try_spend(price) {
            return false;
        }
        self.arrow_buy_egg = false;
        if self.tutorial && self.egg_count == 1 && self.message.idle() {
            self.show_message("Collect 2 more egg pieces to finish level!", false, 0xa);
        }
        self.egg_count += 1;
        // remaster: C41, `remaster_bought` plays BUY.
        if !self.rules.remaster && self.sample_ready(0x111, 3) {
            self.sounds.push(Sound::Buy.into());
        }
        if self.egg_count >= EGG_DONE {
            self.complete_level();
        }
        true
    }

    /// The last egg piece is bought: SettlePendingCoins (`0x0053c2d0`),
    /// then the hatch screen.
    pub fn complete_level(&mut self) {
        self.money = (self.money + self.pending_coin_value()).clamp(0, 9_999_999);
        self.level_complete = true;
        self.paused = true;
        // remaster: `_complete_level` queues "won" (before the "buy").
        self.log(Event::new("won"));
    }

    /// `Fish::OnStageUp` (`0x004f1840`) shop reveals for tank 1-1.
    fn on_stage_up(&mut self, stage: i32) {
        if self.rules.remaster {
            self.remaster_stage_up(stage);
            return;
        }
        let first_level = self.tank == 1 && self.level == 1;
        match stage {
            // Tank 4 maps no guppy slot: stage 1 reveals the Breeder
            // (remaster `growth_unlock`, tank4.md §1.4).
            1 if self.tank == 4 => self.shop.reveal(Slot::Breeder, true),
            1 if !self.shop.revealed[Slot::Guppy as usize] => {
                self.shop.reveal(Slot::Guppy, true);
                if self.tutorial {
                    self.arrow_buy_fish = true;
                    if self.message.idle() {
                        self.show_message("Your fish has grown! Good work!", false, 9);
                    }
                }
            }
            2 if first_level && !self.shop.revealed[Slot::EggPiece as usize] => {
                self.shop.reveal(Slot::EggPiece, true);
                self.arrow_buy_fish = false;
                self.arrow_buy_egg = true;
                if self.tutorial && self.message.idle() {
                    self.show_message("Buy 3 egg pieces to complete level!", false, 7);
                }
            }
            2 if self.tank == 1 && self.level == 2 => {
                if !self.shop.revealed[Slot::FoodQuality as usize] {
                    self.arrow_food_quality = true;
                    self.shop.reveal(Slot::FoodQuality, true);
                    self.show_message(
                        "Upgrade Food Quality to make food more nourishing!",
                        false,
                        0xb,
                    );
                }
            }
            2 if self.tank == 1 && self.level >= 3 => {
                self.shop.reveal(Slot::FoodQuality, true);
                self.shop.reveal(Slot::FoodQuantity, true);
                self.shop.reveal(Slot::Carnivore, true);
            }
            // Tank 2 (`0x004f1840`, shop-bar.md#reveal): quality, quantity,
            // star potion, then the egg on 2-1 or the Starcatcher after.
            2 if self.tank == 2 => {
                self.shop.reveal(Slot::FoodQuality, true);
                self.shop.reveal(Slot::FoodQuantity, true);
                self.shop.reveal(Slot::StarPotion, true);
                if self.level == 1 {
                    self.shop.reveal(Slot::EggPiece, true);
                } else {
                    self.shop.reveal(Slot::Starcatcher, true);
                }
            }
            // Tank 3 (`0x004f1840` at `0x4f1afe`): quality, quantity,
            // guppycruncher. No level check; the egg/Beetlemuncher reveal
            // comes from the purchase chain (shop-bar.md#per-slot-behaviour).
            2 if self.tank == 3 => {
                self.shop.reveal(Slot::FoodQuality, true);
                self.shop.reveal(Slot::FoodQuantity, true);
                self.shop.reveal(Slot::Guppycruncher, true);
            }
            // Tank 4 (`0x004f1840` at `0x4f1b48`): quality, quantity,
            // carnivore.
            2 if self.tank == 4 => {
                self.shop.reveal(Slot::FoodQuality, true);
                self.shop.reveal(Slot::FoodQuantity, true);
                self.shop.reveal(Slot::Carnivore, true);
            }
            _ => {}
        }
    }

    /// remaster: C05/C19/C21, a guppy growing to `stage`
    /// (`growth_unlock`, then `_after_growth_check`'s hints): the slots it
    /// unlocks, bay or not, then the tutorial lines, each shown once and
    /// only while no other message is up.
    fn remaster_stage_up(&mut self, stage: i32) {
        use Slot as S;
        let (tank, level) = (self.tank, self.level);
        let unlock: &[Slot] = match (stage, tank) {
            (crate::fish::BREEDER_GREW, _) => {
                self.shop.reveal(S::Breeder, true);
                return;
            }
            (1, 4) => &[S::Guppy, S::Breeder],
            (1, _) => &[S::Guppy],
            (2, 1) if level == 1 => &[S::EggPiece],
            (2, 1) if level == 2 => &[S::FoodQuality],
            (2, 1) | (2, 4) => &[S::FoodQuality, S::FoodQuantity, S::Carnivore],
            (2, 2) if level == 1 => &[S::FoodQuality, S::FoodQuantity, S::StarPotion, S::EggPiece],
            (2, 2) => &[
                S::FoodQuality,
                S::FoodQuantity,
                S::StarPotion,
                S::Starcatcher,
            ],
            (2, 3) => &[S::FoodQuality, S::FoodQuantity, S::Guppycruncher],
            _ => &[],
        };
        // The Deluxe bar's arrows, the first time each slot shows.
        if self.tutorial && stage == 1 && !self.hints[9] {
            self.arrow_buy_fish = true;
        }
        if self.tutorial && stage == 2 && !self.shop.revealed[S::EggPiece as usize] {
            self.arrow_buy_fish = false;
            self.arrow_buy_egg = true;
        }
        if (tank, level, stage) == (1, 2, 2) && !self.shop.revealed[S::FoodQuality as usize] {
            self.arrow_food_quality = true;
        }
        for &u in unlock {
            self.shop.reveal(u, true);
        }
        if !self.message.idle() {
            return;
        }
        if self.tutorial && stage == 1 {
            self.show_message("Your fish has grown! Good work!", false, 9);
        } else if self.tutorial && stage == 2 {
            self.show_message("Buy 3 egg pieces to complete level!", false, 7);
        } else if (tank, level, stage) == (1, 2, 2) {
            self.show_message(
                "Upgrade Food Quality to make food more nourishing!",
                false,
                0xb,
            );
        }
    }

    /// `WinFishApp` dialog-button handler (vtable slot 3 @ `0x00552a8a`).
    fn dismiss_dialog(&mut self) {
        // Game over has no "continue": the board stays paused under it.
        // A new dialog's button is disabled for its first updates.
        if self.dialog == Some(Dialog::GameOver) || self.dialog_age < DIALOG_BUTTON_DELAY {
            return;
        }
        self.dialog_age = 0;
        match self.dialog.take() {
            Some(Dialog::LastFishDied) => {
                self.paused = false;
                self.add_random_guppy();
            }
            Some(
                Dialog::OutOfMoney | Dialog::AlienWarning | Dialog::BattleTip | Dialog::NewBreed,
            ) => self.paused = false,
            Some(Dialog::GameOver) | None => {}
        }
    }

    /// The light bands drift by −1.6, +1.8 and +2.2 px per tick (f32), then
    /// wrap: past 640 → 0, below 0 → 640 (`Board::Update` @ `0x0054805d`;
    /// board.md#tank-lighting).
    fn move_lights(&mut self) {
        self.light_x[0] = (f64::from(self.light_x[0]) - 1.6) as f32;
        self.light_x[1] = (f64::from(self.light_x[1]) + 1.8) as f32;
        self.light_x[2] = (f64::from(self.light_x[2]) + 2.2) as f32;
        for x in &mut self.light_x {
            if *x > 640.0 {
                *x = 0.0;
            } else if *x < 0.0 {
                *x = 640.0;
            }
        }
    }

    /// Carnivore remove (slot 87 @ `0x004f2d30`): the 1-3 hint chain
    /// (carnivore.md#carnivore-remove), for starving and being eaten alike.
    fn carnivore_died(&mut self) {
        if (self.tank, self.level) != (1, 3) {
            return;
        }
        if self.hints[0x1c] {
            self.show_message("Try feeding small guppies to your carnivores!", false, 0x1d);
        }
        if self.hints[0x1b] {
            self.show_message("Hint: Carnivores won't eat fish food!", false, 0x1c);
        }
        self.show_message("Warning! Your carnivore has died!", false, 0x1b);
    }

    /// `Board::BuyCarnivore` (`0x00544c00`, carnivore.md#spawn): 12 draws.
    pub fn add_carnivore(&mut self) {
        let x = self.rng.next_range(520) as i32 + 20;
        let y = self.rng.next_range(265) as i32 + 105;
        let mut f = Fish::new_carnivore(x, y, &mut self.rng);
        f.vy = f64::from(self.rng.next_range(5) + 23);
        f.y = 40.0;
        f.widget_y = 40;
        f.vy_damp_timer = self.rng.next_range(10) as i32 + 45;
        self.carnivores.push(f);
        // Shadow ctor draw.
        self.shadow_draw();
    }

    /// One pet's update and what it asks the board to do.
    fn update_pet(&mut self, i: usize) {
        let mut out = PetOut::default();
        let fish: Vec<(i32, i32)> = if self.pets[i].id == crate::pet::RHUBARB {
            self.guppies
                .iter()
                .chain(&self.carnivores)
                .chain(&self.ultravores)
                .chain(&self.breeders)
                .map(|f| (f.widget_x, f.widget_y))
                .collect()
        } else {
            Vec::new()
        };
        self.pets[i].boss = self.rules.remaster && self.boss.is_some();
        self.pets[i].update(
            self.has_aliens,
            &self.aliens,
            &self.coins,
            &fish,
            &mut self.rng,
            &mut out,
        );
        self.pets[i].boss = false;
        // Rhubarb's flings (`0x004e7e5a`): vy and the damp timer.
        for &(f, vy) in &out.flings {
            let Some(fish) = self.all_fish_mut().nth(f) else {
                continue;
            };
            fish.vy = vy;
            fish.vy_damp_timer = 50;
        }
        // TODO(spec): Rhubarb's snap click (`out.click`, SOUND_BUTTONCLICK
        // through the app, no board throttle) isn't in the sound list yet.
        // Rufus's hits (`0x004e7c30`): health only; the alien dies in its
        // own update.
        for &(a, damage) in &out.hits {
            // remaster: C28, while the boss exists Rufus still punches but
            // deals no damage.
            if !(self.rules.remaster && self.boss.is_some()) {
                self.aliens[a].health -= damage;
            }
            self.pet_punch(10, self.alien_xy(a));
        }
        if let Some(ci) = out.picked {
            // `0x004ddc40`: bank the coin, remove it, play its sound.
            let c = self.coins.remove(ci);
            self.money = (self.money + c.value() * c.multiplier).min(9_999_999);
            // remaster: a pet's pickup is earned money too (`_pet_pickup`).
            self.note_earned(c.value() * c.multiplier);
            self.collect_coin_sound(c.kind, c.x, c.y);
        }
        if let Some(sound) = out.sound {
            self.play(sound.sample_id(), sound);
        }
        if let Some((x, y)) = out.pearl {
            // remaster: C04, four bare draws when the pearl appears (the
            // remaster's `_pet_counters`; Niko makes no draw after it).
            if self.rules.remaster {
                for _ in 0..4 {
                    self.rng.next_u31();
                }
            }
            // The pearl list updates later this tick (Niko is first).
            self.pearls.push(Coin::new_pearl(x, y));
        }
    }

    /// A `Fish::Update` pass over guppies made during this tick's object
    /// pass (Prego's births), in order.
    fn update_newborns(&mut self, born: &[usize]) {
        let env = FishEnv {
            paused: self.paused,
            // `0x004da780`: the alien lists only. Missiles still flying after
            // the last alien died don't count (alien-kind5.md#8); the
            // end-of-wave flag `has_aliens` waits for them.
            has_aliens: self.aliens_in(),
            gus_first: self.aliens.first().is_some_and(|a| a.kind == 4),
        };
        let mut stage_ups = Vec::new();
        let mut new_dead = Vec::new();
        let mut noses = Vec::new();
        let mut world = World {
            foods: &mut self.foods,
            coins: &mut self.coins,
            rng: &mut self.rng,
            global: &mut self.global_rng,
            clock: self.clock,
            sample_last: &mut self.sample_last,
            sample_stamps: &mut self.sample_stamps,
            sounds: &mut self.sounds,
            events: &mut self.events,
            stage_ups: &mut stage_ups,
            message: &mut self.message,
            hints: &mut self.hints,
            tutorial: self.tutorial,
            dead_fish: &mut new_dead,
            guppies: &[],
            eaten: &mut Vec::new(),
            larvae: &[],
            larvae_eaten: &mut Vec::new(),
            potions: &mut noses,
            star_hints: self.tank == 2 && self.level < 3,
            shots: &mut self.shots,
            artifacts: &mut self.artifacts,
            song: self.song,
            shelter: self.shelter,
            lure: self
                .fish_pets
                .iter()
                .find(|f| f.kind == crate::fish::FishKind::Gumbo)
                .map(|f| (f.widget_x, f.widget_y)),
            fed: false,
            potion_kills: 0,
            babies: &mut Vec::new(),
            remaster: self.rules.remaster,
        };
        for &i in born {
            self.guppies[i].update(env, &mut world);
        }
        self.fed |= world.fed;
        for s in stage_ups {
            self.on_stage_up(s);
        }
        self.fish_pets.append(&mut noses);
        self.dead_fish.extend(new_dead);
    }

    /// Alien `i`'s volley: the missiles at its targets, then the next
    /// interval.
    pub(super) fn fire_alien_volley(&mut self, i: usize, points: [(i32, i32); 3]) {
        let fired = if self.aliens[i].kind == 6 {
            self.fire_volley_k1(i, points)
        } else {
            self.fire_volley(i, points)
        };
        self.aliens[i].finish_volley(fired, &mut self.rng);
    }

    /// Alien `i`'s update (`+0xb8`, pass 1) and what it does to the board;
    /// false when it died (and was removed).
    fn update_alien_at(&mut self, i: usize) -> bool {
        // remaster: the Abyss Jaw runs its own update; a paralysed alien
        // (Riff, Puck's traps) skips its turn (docs/remaster-port/tank6-jaw-pets.md).
        if self.aliens[i].t6.jaw.is_some() {
            return self.update_jaw(i);
        }
        if self.aliens[i].t6.par_t > 0 {
            return self.t6_paralysed_turn(i);
        }
        self.update_alien_with(i, |a, prey, mask, prefer, foods, rng, out| {
            a.update_with_food(prey, mask, prefer, foods, rng, out);
        })
    }

    /// [`Self::update_alien_at`] with `step` in place of the alien's own
    /// update (remaster: C10, `alien_contact_only` runs the bite alone).
    #[allow(clippy::type_complexity)]
    pub(crate) fn update_alien_with(
        &mut self,
        i: usize,
        step: impl FnOnce(
            &mut Alien,
            &[&Fish],
            &[bool],
            Option<usize>,
            &[crate::alien::FoodView],
            &mut MtRand,
            &mut AlienOut,
        ),
    ) -> bool {
        let mut out = AlienOut::default();
        // Wadsworth's shelter hides small and medium guppies from every
        // alien (`0x00500ff0`). Indices stay those of the full list.
        // Guppies only: not Breeders (tank4.md §5).
        let sheltered = |f: &Fish| {
            self.shelter.is_some() && f.kind == crate::fish::FishKind::Guppy && f.stage < 2
        };
        // Starcatchers are prey too (types 5..10,
        // alien-sylvester.md#31-nearest-prey-0x004e8b60); the alien only
        // reads a prey's widget position, so they go in as stand-ins.
        let stand_ins: Vec<Fish> = self
            .starcatchers
            .iter()
            .map(|s| {
                let mut f = Fish::new(s.widget_x, s.widget_y, &mut MtRand::new(0));
                (f.widget_x, f.widget_y, f.stage) = (s.widget_x, s.widget_y, 5);
                // Virtual Tank: every Starcatcher is an owned fish.
                if self.virtual_mode {
                    f.state_ac = 0;
                }
                f
            })
            .collect();
        let prey: Vec<&Fish> = self
            .guppies
            .iter()
            .chain(&self.carnivores)
            .chain(&self.beetlemunchers)
            .chain(&stand_ins)
            .chain(&self.ultravores)
            .chain(&self.breeders)
            .collect();
        // Virtual Tank: aliens skip owned fish (`0x004fc070`: `+0xac >= 0`).
        let prey_mask: Vec<bool> = prey
            .iter()
            .map(|f| sheltered(f) || (self.virtual_mode && f.state_ac >= 0))
            .collect();
        // Replay-only: the original's address-order tie break
        // (`ArtifactPlan::eat_choice`); `None` in play.
        let prefer = self.artifacts.eat_choice;
        let foods: Vec<crate::alien::FoodView> = self
            .foods
            .iter()
            .map(|f| crate::alien::FoodView {
                widget_x: f.widget_x,
                widget_y: f.widget_y,
                delay: f.delay,
                kind: f.kind,
                level: f.level,
            })
            .collect();
        self.aliens[i].remaster = self.rules.remaster;
        step(
            &mut self.aliens[i],
            &prey,
            &prey_mask,
            prefer,
            &foods,
            &mut self.rng,
            &mut out,
        );
        // Kind 7 inv→normal: clear the "Stop shooting!" message
        // and play the transition roar.  The original's PlaySample
        // fires inside Alien::Update, so the sound lands on the
        // same tick as the flip (not deferred).
        if let Some((x, y)) = out.toggled {
            self.log(alien_event(7, x, y));
        }
        if out.became_normal {
            self.message.timer = 0;
            self.play(0x135, Sound::Roar3);
        }
        if let Some(points) = out.volley {
            self.fire_alien_volley(i, points);
            out.died = self.aliens[i].health <= 0.0;
        }
        if let Some(fi) = out.ate_food {
            // Gus ate a pellet: a star potion explodes first, then the
            // slurp, then the pellet is removed (alien-kind4.md#32).
            if self.foods[fi].level == 3 {
                self.play(0x11d, Sound::Explode);
                let (ix, iy) = (self.aliens[i].widget_x, self.aliens[i].widget_y);
                let n = self.rng.next_range(3) + 1;
                for _ in 0..n {
                    let k = self.rng.next_range(3) as i32 + 3;
                    let y = self.rng.next_range(40) as i32 + 10 + iy;
                    let x = self.rng.next_range(40) as i32 + 10 + ix;
                    self.add_effect_shot(x, y, k);
                    let k = self.rng.next_range(3) as i32 + 3;
                    let y = self.rng.next_range(20) as i32 + 20 + iy;
                    let x = self.rng.next_range(20) as i32 + 20 + ix;
                    self.add_effect_shot(x, y, k);
                }
            }
            // remaster: Gus's "gus_eat" record, after the potion's draws.
            let (ax, ay) = (self.aliens[i].x, self.aliens[i].y);
            self.log(Event::at("gus_eat", ax, ay));
            if self.sample_ready(0x138, 3) {
                // remaster: C04, the remaster's view plays the slurp; the
                // board makes no variant draw (variant 0).
                let v = if self.rules.remaster {
                    0
                } else {
                    self.rng.next_range(5)
                };
                let s = Sound::slurp(v);
                self.sounds.push(s.into());
            }
            self.foods.remove(fi);
        }
        if let Some(g) = out.ate {
            let (ng, nc, nb) = (
                self.guppies.len(),
                self.carnivores.len(),
                self.beetlemunchers.len(),
            );
            let (ns, nu) = (stand_ins.len(), self.ultravores.len());
            let victim = if g < ng {
                self.guppies.remove(g)
            } else if g < ng + nc {
                let c = self.carnivores.remove(g - ng);
                self.carnivore_died();
                c
            } else if g < ng + nc + nb {
                self.beetlemunchers.remove(g - ng - nc)
            } else if g < ng + nc + nb + ns {
                // A Starcatcher eaten (slot 75 → remove(true): no
                // corpse; messages only if it was starving).
                let k = g - ng - nc - nb;
                // remaster: a body listed twice loses one entry; the other
                // stays in the tank, dead (`ghost`).
                let s = if self.starcatchers[k].entries > 1 {
                    let s = &mut self.starcatchers[k];
                    (s.entries, s.ghost) = (1, true);
                    s.clone()
                } else {
                    self.starcatchers.remove(k)
                };
                if s.hunger <= 0 && (self.tank, self.level) == (2, 2) {
                    self.starcatcher_died_messages();
                }
                let mut f = stand_ins[k].clone();
                (f.x, f.y) = (s.x, s.y);
                f
            } else if g < ng + nc + nb + ns + nu {
                self.ultravores.remove(g - ng - nc - nb - ns)
            } else {
                self.breeders.remove(g - ng - nc - nb - ns - nu)
            };
            // remaster: `_alien_contact` drops the missile homing on the
            // fish (`_drop_missile`) before its "eaten".
            if self.rules.remaster
                && let Some(mi) = victim
                    .missile
                    .and_then(|id| self.missiles.iter().position(|m| m.id == id))
            {
                self.explode_missile(mi);
            }
            // remaster: `_alien_contact` queues "eaten" at the fish.
            self.log(Event::at("eaten", victim.x, victim.y));
            self.eat_gore(victim.widget_x, victim.widget_y);
        }
        if out.died {
            // A corpse made during the object pass joins the end of the
            // update list and updates this tick (`tank1-4_full_01`: life
            // 124 on the kill tick when Itchy's stab finished the alien).
            let n = self.dead_aliens.len();
            self.kill_alien(i);
            self.update_new_dead_aliens(n);
            return false;
        }
        true
    }

    /// Fish-shaped pet `i`'s update (`+0xb4`) and its effects; false when
    /// it was replaced (Presto's revert adds the new pet at the end). Guppies
    /// Prego gives birth to are added to `born` (indices into `guppies`).
    fn update_fish_pet_at(&mut self, i: usize, born: &mut Vec<usize>) -> bool {
        // Zorf's hungry check (`0x004e5b8e`): guppies, then breeders,
        // with hunger below 300.
        let hungry = self
            .guppies
            .iter()
            .chain(&self.breeders)
            // remaster: Coralbacks and BellConchs (tank 6) don't count.
            .filter(|g| !matches!(g.kind, crate::fish::FishKind::Coralback | crate::fish::FishKind::BellConch))
            .any(|g| g.hunger < 300);
        let heads: Vec<(i32, i32)> = self.bilaterus.iter().filter_map(|b| b.head()).collect();
        let hidden = self
            .shop
            .position
            .iter()
            .zip(&self.shop.revealed)
            .any(|(p, &r)| p.is_some() && !r);
        let balled: Vec<usize> = self.missiles.iter().filter_map(|m| m.target).collect();
        let missile_views: Vec<crate::itchy::MissileView> = self
            .missiles
            .iter()
            .enumerate()
            .map(|(k, m)| crate::itchy::MissileView {
                index: k,
                kind: m.kind,
                launch: m.launch,
                shot: m.shot_progress >= 1,
                bounced: m.bounced,
                widget_x: m.widget_x,
                widget_y: m.widget_y,
                // remaster: C32, Stanley also sees kind-1 missiles' fish.
                target: if m.kind == 0 || (self.rules.remaster && m.kind == 1) {
                    self.missile_target(m.id).map(|t| self.target_pos(t))
                } else {
                    None
                },
            })
            .collect();
        // remaster: Nimbus sees pearls and notes too (the remaster keeps
        // them in its one coin list): ours are behind the coins, in order.
        let nimbus_coins: Option<Vec<Coin>> = (self.rules.remaster
            && self.fish_pets[i].kind == crate::fish::FishKind::Nimbus)
            .then(|| {
                self.coins
                    .iter()
                    .chain(self.pearls.iter().filter(|c| c.text.is_none()))
                    .chain(&self.notes)
                    .cloned()
                    .collect()
            });
        let ctx = crate::itchy::PetCtx {
            aliens: &self.aliens,
            hungry,
            guppies: &self.guppies,
            coins: nimbus_coins.as_deref().unwrap_or(&self.coins),
            foods: &self.foods,
            // remaster: Blip scans once a level past tick 200, hidden
            // bays or not (`blip_done`).
            reveal_due: if self.rules.remaster {
                !self.blip_done && self.level_ticks > 200
            } else {
                hidden && self.level_ticks > 200
            },
            corpses: &self.dead_fish,
            brinkley: self
                .fish_pets
                .iter()
                .any(|f| f.kind == crate::fish::FishKind::Brinkley),
            balled: &balled,
            missiles: &missile_views,
            heads: &heads,
            remaster: self.rules.remaster,
            level_ticks: self.level_ticks,
        };
        // The gate publishes the position from before his move.
        let (pre_wx, pre_wy) = (self.fish_pets[i].widget_x, self.fish_pets[i].widget_y);
        let out = self.fish_pets[i].update_fish_pet(ctx, &mut self.rng);
        if out.revert {
            // Slot 73 with 19: Presto is added at the end of `+0xb4`
            // (he updates later in this pass) and this pet is removed.
            self.presto_revert(i);
            return false;
        }
        if let Some((x, y, motion)) = out.food {
            // Food made in the object pass updates in it (board.md).
            let mut f = crate::food::Food::new_thrown(x, y, motion, &mut self.rng);
            // remaster: C33, its food pass ran before the pets: the pellet
            // first moves next tick.
            if !self.rules.remaster {
                f.update();
            }
            self.foods.push(f);
        }
        match out.shelter {
            Some(true) => self.shelter = Some((pre_wx, pre_wy)),
            Some(false) => {
                // Release: two bubbles (global stream, not modelled).
                self.shelter = None;
            }
            None => {}
        }
        if let Some(on) = out.song {
            self.song = on;
            if on {
                let (wx, wy) = (self.fish_pets[i].widget_x, self.fish_pets[i].widget_y);
                self.notes.push(Coin::new(wx + 15, wy - 5, 16));
                self.play(0x137, Sound::Sing);
            }
        }
        // remaster: C28, Itchy and Gash neither hit nor punch while the
        // boss exists.
        let boss_guard = self.rules.remaster && self.boss.is_some();
        if let Some(a) = out.stabbed.filter(|_| !boss_guard) {
            crate::itchy::stab(&mut self.aliens[a]);
            // `0x00538340(11)`: PUNCH, throttled to one per 11 ticks.
            self.pet_punch(11, self.alien_xy(a));
        }
        if let Some((x, y)) = out.coin {
            // Coins come after `+0xb4` in z-order: it updates this tick.
            self.coins.push(Coin::new(x, y, crate::coin::kind::GOLD));
        }
        if let Some(a) = out.bite.filter(|_| !boss_guard) {
            // Gash (`0x004fb5b0`): 3 HP (0.5 for kinds 4/5), PUNCH gap
            // 9; at 0 the alien dies on the spot.
            let dmg = if matches!(self.aliens[a].kind, 4 | 5) {
                0.5
            } else {
                3.0
            };
            self.aliens[a].health -= dmg;
            // remaster: C11, the punch comes before the death.
            if self.rules.remaster {
                self.pet_punch(9, self.alien_xy(a));
            }
            if self.aliens[a].health <= 0.0 {
                let n = self.dead_aliens.len();
                self.kill_alien(a);
                self.update_new_dead_aliens(n);
            }
            if !self.rules.remaster {
                self.pet_punch(9, (0.0, 0.0));
            }
        }
        if let Some(k) = out.bite_head {
            // Gash bites a Bilaterus's leading head (tank4.md §4.5):
            // 3 HP, PUNCH gap 9.
            // remaster: C11, the punch comes before the head's death.
            if self.rules.remaster {
                let h = self.bilaterus[k].head_a.as_ref().map_or((0.0, 0.0), |h| (h.x, h.y));
                self.pet_punch(9, h);
            }
            let mut bo = crate::bilaterus::BilOut::default();
            self.bilaterus[k].bite(&mut bo);
            self.bilaterus_out(k, bo);
            if !self.rules.remaster {
                self.pet_punch(9, (0.0, 0.0));
            }
        }
        if let Some(g) = out.swallow {
            // Gash swallows a guppy: removed, no corpse; the chomp
            // sound draws `r % 3` unless throttled.
            self.guppies.remove(g);
            if self.sample_ready(0x113, 3) {
                let s = if self.rng.next_range(3) == 0 {
                    Sound::Chomp2
                } else {
                    Sound::Chomp
                };
                self.sounds.push(s.into());
            }
        }
        if let Some(c) = out.revive
            && self.dead_fish[c].turn == 100
        {
            // Angie (`0x004d5630`): the countdown starts.
            self.dead_fish[c].turn = 10;
        }
        if out.reveal_shop {
            self.blip_done = true;
            // Blip (`0x004f7b01`): SONAR, then every slot revealed.
            self.play(0x13c, Sound::Sonar);
            // remaster: the tank-6 slots (12-14) aren't among them.
            for slot in Slot::ALL.into_iter().take(12) {
                self.shop.reveal(slot, true);
            }
        }
        if let Some((ci, _)) = out.toss_coin
            && self.rules.remaster
            && ci >= self.coins.len()
        {
            // remaster: a tossed pearl or note is made anew where it was
            // (its life starts over), moving up.
            let mut k = ci - self.coins.len();
            let pearls: Vec<usize> = (0..self.pearls.len())
                .filter(|&j| self.pearls[j].text.is_none())
                .collect();
            let list = if k < pearls.len() {
                k = pearls[k];
                &mut self.pearls
            } else {
                k -= pearls.len();
                &mut self.notes
            };
            let c = list.remove(k);
            let mut n = Coin::new(c.widget_x, c.widget_y, c.kind);
            n.vy = -1.0;
            list.push(n);
        } else if let Some((ci, y)) = out.toss_coin {
            // Nimbus: the coin is replaced by its rising kind.
            let c = self.coins.remove(ci);
            let kind = if c.kind <= 7 { c.kind + 7 } else { c.kind };
            if self.rules.remaster {
                // remaster: C33, the new coin starts where the old one was,
                // moving up.
                let mut n = Coin::new(c.widget_x, c.widget_y, kind);
                n.vy = -1.0;
                self.coins.push(n);
            } else {
                self.coins.push(Coin::new(c.widget_x, y, kind));
            }
        }
        if let Some((fi, _)) = out.toss_food
            && self.rules.remaster
        {
            // remaster: C33, a tossed pellet in the old one's place (one
            // draw); no limit or sound, and food has already moved this tick.
            let f = self.foods.remove(fi);
            let mut n = Food::new_pellet(f.widget_x, f.widget_y, f.level, &mut self.rng);
            n.tossed = true;
            self.foods.push(n);
        } else if let Some((fi, y)) = out.toss_food {
            // Nimbus: the pellet is removed and dropped again, tossed
            // (the normal drop path: limit check, 1 draw, DROPFOOD).
            let f = self.foods.remove(fi);
            self.add_tossed_food(f.widget_x, y, f.level);
        }
        if out.charged {
            self.play(0x11a, Sound::Eel2);
        }
        if let Some(fi) = out.eat {
            // Brinkley (`0x004fe740`, pet-brinkley.md#eat): slurp (one
            // draw unless throttled), the pellet goes, every 3rd is a
            // rising coin. Coins come after `+0xb4`: it updates this tick.
            if self.sample_ready(0x138, 3) {
                let s = Sound::slurp(self.rng.next_range(5));
                self.sounds.push(s.into());
            }
            self.foods.remove(fi);
            if let Some((x, y, kind)) = self.fish_pets[i].brinkley_ate_with(pre_wx, pre_wy, self.rules.remaster) {
                self.coins.push(Coin::new(x, y, kind));
            }
        }
        if let Some((x, y)) = out.potion {
            // Straight onto `+0xac` (no AddFood limit or sound). Made in
            // the object pass, it joins the end of the widget list and
            // updates this tick (`nostradamus_01`).
            let mut f = crate::food::Food::new_potion(x, y, &mut self.rng);
            // remaster: C33, made after its food pass: it first moves next
            // tick.
            if !self.rules.remaster {
                f.update();
            } else {
                // remaster: `_fpet_ability` id 21 clears the new pellet's
                // `blocked`: it is edible at once.
                f.delay = 0;
            }
            self.foods.push(f);
        }
        if let Some((mi, from)) = out.shoot_missile {
            // Stanley's shot (`0x004e55d0`): the cooldown from a global
            // `% 100`, GROW, and the missile's shoot-down timeline: from
            // his widget centre-top, 1 tick per 16 px.
            // remaster: C37, the board stream.
            let r = if self.rules.remaster {
                self.rng.next_range(100)
            } else {
                self.global_rng.next_range(100)
            };
            self.fish_pets[i].timer_23c = if r < 10 {
                30
            } else if r < 60 {
                60
            } else {
                90
            };
            self.play(0x122, Sound::Grow);
            let m = &mut self.missiles[mi];
            let dx = from.0 - (m.widget_x + 40);
            let dy = from.1 - (m.widget_y + 40);
            let d2 = dx * dx + dy * dy;
            m.shot_from = from;
            m.shot_progress = 1;
            m.shot_duration = ((d2 as f32).sqrt() * 0.0625) as i32;
        }
        if let Some((x, y, t)) = out.ball {
            // `0x00544130`: onto `+0xdc` (after `+0xb4` in z-order, so it
            // updates this tick), the alien's `+0x98` set; GROW gap 3.
            // remaster: C37, the row comes from the board stream.
            let mut ball = if self.rules.remaster {
                crate::missile::Missile::new_ball(x, y, t, &mut self.rng).remastered()
            } else {
                crate::missile::Missile::new_ball(x, y, t, &mut self.global_rng)
            };
            ball.seq = self.take_id();
            self.missiles.push(ball);
            // remaster: `create_missile`'s record (a ball).
            self.log(Event::at("snd_grow", f64::from(x), f64::from(y)));
            self.play(0x122, Sound::Grow);
        }
        if let Some((px, py)) = out.fist {
            self.glove_hits(i, px, py);
        }
        if let Some((x, y)) = out.bomb {
            self.coins.push(Coin::new(x, y, crate::coin::kind::BOMB));
            self.play(0x143, Sound::Unleash);
        }
        if self.fish_pets[i].is_prego() {
            // Slot 81, id 3: the newborn (`AddGuppyAt`, pet-prego.md),
            // then the birth sound (`0x005382c0`: BABY by default).
            if let Some((x, y)) = out.birth {
                self.add_guppy_at(x, y);
                match self.prego_sound {
                    PregoSound::Baby => self.play(0x108, Sound::Baby),
                    PregoSound::Fart => self.play(0x120, Sound::Fart),
                    PregoSound::Fart2 => self.play(0x121, Sound::Fart2),
                }
                born.push(self.guppies.len() - 1);
            }
            let n = self.guppies.len();
            self.fish_pets[i].finish_prego_rules(out.birth.is_some(), n, self.rules.remaster);
        }
        true
    }

    /// The food pass (`+0xac`, list order): pellets fall, potions bank or
    /// explode.
    fn update_foods(&mut self) {
        let mut potion_money = 0;
        let mut i = 0;
        while i < self.foods.len() {
            match self.foods[i].update_with(self.rules.remaster) {
                FoodStep::Keep => i += 1,
                FoodStep::Remove => {
                    self.foods.remove(i);
                }
                FoodStep::Bank => {
                    potion_money += 1;
                    self.foods.remove(i);
                }
                FoodStep::Explode => {
                    let f = self.foods.remove(i);
                    self.star_explosion(f.widget_x, f.widget_y);
                }
            }
        }
        self.money = (self.money + potion_money).min(9_999_999);
    }

    /// The dead-fish pass (`+0x98`): corpses sink; one Angie revived
    /// (`DeadFish::Update` `0x004f64e0`) plays HEAL and comes back as a fish.
    /// Returns the indices of the guppies revived.
    fn update_dead_fish(&mut self) -> Vec<usize> {
        // A corpse Angie revived (`DeadFish::Update` `0x004f64e0`): HEAL,
        // remove it, and re-create the fish, which updates this tick.
        let mut revived = Vec::new();
        let remaster = self.rules.remaster;
        self.dead_fish.retain_mut(|d| {
            let keep = d.update_with(remaster);
            if !keep && d.revive_due() {
                revived.push((d.widget_x, d.widget_y, d.kind, d.facing_right, d.x, d.y));
            }
            keep
        });
        let mut reborn = Vec::new();
        for (x, y, kind, right, fx, fy) in revived {
            self.play(0x125, Sound::Heal);
            if (0..=4).contains(&kind) {
                // `0x00546fc0`: `Fish::Init` (6 draws), the stage and facing,
                // then its shadow (1 draw).
                let mut f = Fish::new(x, y, &mut self.rng);
                f.stage = kind;
                // remaster: C17, a revived guppy keeps the ctor's vx and
                // facing (only classes 5-7 take the corpse's).
                if !remaster {
                    f.vx = if right { 1.0 } else { -1.0 };
                    f.facing = f.vx;
                }
                f.announces = self.tutorial;
                self.guppies.push(f);
                self.shadow_draw();
                reborn.push(self.guppies.len() - 1);
            } else if kind == 6 {
                // An Ultravore (remaster `_revive_fish`, tank4.md §3.4):
                // the ctor (8 draws), vx ±1 by facing; + its shadow.
                let mut f = Fish::new_ultravore(x, y, &mut self.rng);
                f.vx = if right { 1.0 } else { -1.0 };
                f.facing = f.vx;
                self.ultravores.push(f);
                self.shadow_draw();
            } else if (10..=12).contains(&kind) {
                // A Breeder of stage kind − 10 (tank4.md §2.5): fresh ctor
                // (6 draws), no vx change; + its shadow.
                let mut f = Fish::new_breeder(x, y, &mut self.rng);
                f.stage = kind - 10;
                self.breeders.push(f);
                self.shadow_draw();
            } else if remaster && kind == 5 {
                // remaster: C17, a Carnivore (its ctor), vx ±1 by facing.
                let mut f = Fish::new_carnivore(x, y, &mut self.rng);
                f.vx = if right { 1.0 } else { -1.0 };
                f.facing = f.vx;
                self.carnivores.push(f);
            } else if remaster && kind == 7 {
                // remaster: C17, a Beetlemuncher (its ctor, 7 draws), vx ±1.
                let mut f = Fish::new_beetlemuncher(x, y, &mut self.rng);
                f.vx = if right { 1.0 } else { -1.0 };
                f.facing = f.vx;
                self.beetlemunchers.push(f);
            } else if remaster && kind == 8 {
                // remaster: C17, a Starcatcher from its ctor: x kept, y on
                // the floor (starcatcher.md#re-creation).
                let mut s = crate::starcatcher::Starcatcher::new(x, &mut self.rng);
                // remaster: `_make_penta` lists it and `_revive_fish` lists
                // it again (T0328).
                s.entries = 2;
                self.starcatchers.push(s);
            } else if remaster && kind == 9 {
                // remaster: C17, a Guppycruncher from its ctor, as kind 8.
                let mut g = crate::guppycruncher::Guppycruncher::new(x, &mut self.rng);
                // remaster: listed twice, as kind 8 (T0329).
                g.entries = 2;
                self.guppycrunchers.push(g);
            }
            // TODO(spec): other fish kinds under Deluxe rules.
            // remaster: revived Ultravores/Breeders update in this tick's
            // normal pass (their lists run after the revival).
            // remaster: `_revive_fish` queues "revive" at the corpse.
            self.log(Event::at("revive", fx, fy));
        }
        reborn
    }

    /// The coin pass (`+0xa8`, list order); the value banked.
    fn update_coins(&mut self) -> i32 {
        let mut banked = 0;
        let long_rest = self.tutorial;
        let seymour = self
            .fish_pets
            .iter()
            .any(|f| f.kind == crate::fish::FishKind::Seymour)
            || self.seymour_left > 0;
        // Coins in list order; a bomb (kind 0x11) can kill a fish and
        // explode inside its update (pet-shrapnel.md#coinupdate-0x004f5050-kind-0x11-normal-game).
        let mut i = 0;
        while i < self.coins.len() {
            let step = self.coins[i].update_with(long_rest, seymour);
            match step {
                CoinStep::Keep => {
                    let c = &self.coins[i];
                    if c.kind == crate::coin::kind::BOMB
                        && !c.collected
                        && c.age >= 31
                        && let Some(victim) = self.bomb_victim(c.x + 36.0, c.y + 36.0)
                    {
                        self.bomb_kill(victim);
                        let c = self.coins.remove(i);
                        self.explode_bomb(&c);
                        let s = self.rng.next_range(3) as i32 + 3;
                        self.add_effect_shot(c.x as i32, c.y as i32, s);
                        continue;
                    }
                    i += 1;
                }
                CoinStep::Remove => {
                    self.coins.remove(i);
                }
                CoinStep::Explode => {
                    let c = self.coins.remove(i);
                    self.explode_bomb(&c);
                }
                CoinStep::Bank(v) => {
                    banked += v;
                    self.coins.remove(i);
                }
            }
        }
        banked
    }

    /// The pearl list (`+0xec`, after the coins); the value banked.
    fn update_pearls(&mut self) -> i32 {
        let mut banked = 0;
        let long_rest = self.tutorial;
        self.pearls.retain_mut(|c| match c.update(long_rest) {
            CoinStep::Keep => true,
            CoinStep::Remove => false,
            CoinStep::Bank(v) => {
                banked += v;
                false
            }
            CoinStep::Explode => false,
        });
        banked
    }

    /// Blip's reticle (pet-blip.md, board draw `0x0053ffaa`): while the
    /// countdown is 1..225 the alien will appear at y 280. The original
    /// does this in its draw; the sim applies it once per tick.
    fn blip_reticle(&mut self) {
        if (1..=225).contains(&self.wave_countdown)
            && self.tank != 5
            && self
                .fish_pets
                .iter()
                .any(|f| f.kind == crate::fish::FishKind::Blip)
        {
            self.wave_a.1 = 280;
            // remaster: tank 6's pairs end on a floor walker too.
            if self.wave_kind == 11
                || (self.rules.remaster && matches!(self.wave_kind, 29 | 30))
            {
                self.wave_b.1 = 280;
            }
            if self.wave_countdown == 225 {
                self.log(Event::new("sonar"));
                self.play(0x13c, Sound::Sonar);
            }
        }
    }

    /// No fish left → pause and raise the tutorial's second-chance dialog,
    /// or game over. (Coins still on the board are banked first in the
    /// original via `0x0053c2d0`; that only matters once coin values
    /// on-screen are tracked separately.) remaster: C40, every fish kind
    /// counts (`has_fish`), and the board checks at the end of its update.
    /// TODO(spec): other fish kinds and pets count as fish (`0x005392a0`).
    fn check_last_fish(&mut self) {
        let none = if self.rules.remaster {
            // remaster: tank 6 is also over at a dead end (`Tank6.dead_end`).
            self.no_fish() || (self.tank == 6 && self.t6_dead_end())
        } else {
            self.guppies.is_empty()
                && self.carnivores.is_empty()
                && self.starcatchers.is_empty()
                && self.breeders.is_empty()
                && self.ultravores.is_empty()
        };
        if none && self.dialog.is_none() {
            self.paused = true;
            // remaster: the board is over ("over" queued).
            self.log(Event::new("over"));
            self.dialog = Some(if self.tutorial {
                Dialog::LastFishDied
            } else {
                Dialog::GameOver
            });
        }
    }

    /// Meryl's notes (`+0xe8`, `Coin::Update` kind 16): rise 1 px a tick;
    /// gone after 100 ticks or above y 50.
    fn update_notes(&mut self) {
        self.notes.retain_mut(|n| {
            n.floor_time += 1;
            if n.floor_time > 100 || n.y < 50.0 {
                return false;
            }
            n.y -= 1.0;
            n.widget_y = n.y as i32;
            true
        });
    }

    /// One logic tick (28 ms).
    pub fn update(&mut self) {
        // `tick` mirrors the app's update counter, which runs while the
        // board is paused; the board clock (`+0x28`) does not.
        // The board clock `+0x28` (widget update count) runs while paused.
        self.clock += 1;
        if self.dialog.is_some() {
            self.dialog_age += 1;
        }
        // The food lockout timer decrements every tick, even while the
        // board is paused (confirmed by the `tank_2_3_stanley_gus` capture:
        // lockout 36 → 35 → 34 while ticks stays at 4285).
        if self.food_lockout > 0 {
            self.food_lockout -= 1;
        }
        if self.paused {
            // remaster: C40, `update_board` stops (no tick) once the game
            // is over.
            let over = self.rules.remaster
                && matches!(self.dialog, Some(Dialog::GameOver | Dialog::LastFishDied));
            if !over {
                self.tick += 1;
            }
            return;
        }
        if self.tank == 5 {
            self.update_final_battle();
            return;
        }
        if self.virtual_mode {
            self.update_virtual();
            return;
        }
        // remaster: C03, the remaster's `update_board` order.
        if self.rules.remaster {
            self.update_remaster();
            return;
        }
        // Kind 7 transition roar is played inline (same tick as flip),
        // in the alien update loop when `became_normal` fires.
        self.level_ticks += 1;
        self.auto_feed();
        // Level-tick-150 line (`Board::Update` @ `0x0054913b`, Adventure).
        if self.level_ticks == 150 {
            match (self.tank, self.level) {
                (1, 1) => self.show_message(
                    "Here are your first fish! Take good care of them!",
                    false,
                    1,
                ),
                (1, 2) => self.show_message(
                    "On this level you will meet your 1st alien opponent!",
                    false,
                    0x14,
                ),
                _ => {}
            }
        }
        if self.money_flash > 0 {
            self.money_flash -= 1;
        }
        // TODO(spec): the shake decrement (`0x0054786c`) runs earlier in
        // the update than the flash; no RNG either way.
        if self.shake != 0 {
            self.shake -= 1;
        }
        self.move_lights();
        self.shop.tick();
        // Board::Update ambient bubbles (`0x0054815e`): one draw per tick;
        // on `% 1000 == 0`, a burst of `(r & 3) + 3` bubbles, each placed with
        // two draws (`0x00538a50`: x `150 + r % 22`, y `400 + r % 6`).
        // TODO(spec): the emitter skips a bubble when it already holds ≥ 50
        // (the bubble system isn't modelled; tank 1-1 never gets close).
        if self.rng.next_range(1000) == 0 {
            let n = (self.rng.next_u31() & 3) + 3;
            for _ in 0..n {
                self.rng.next_range(22);
                self.rng.next_range(6);
            }
            self.play(0x110, Sound::Bubbles);
        }
        // After the ambient check: `+0x2c4`, then the wave countdown.
        self.update_waves();
        self.blip_reticle();
        // Board::Update (`0x00548e29`, right after the waves and before the
        // objects update).
        self.check_last_fish();
        // A dialog raised by Board::Update pauses the board before the
        // objects run this tick (they're separate widgets updated after).
        if self.paused {
            self.tick += 1;
            return;
        }
        // Objects update in RebuildZOrder order: dead aliens, food, guppies,
        // aliens, pets, shots, coins.
        // Niko is put behind the board overlay, not brought to the front
        // with the other pets (`RebuildZOrder` @ `0x0053b604`): he is the
        // back-most object and updates first (pet-niko.md#update-order).
        for i in 0..self.pets.len() {
            if self.pets[i].id == NIKO {
                self.update_pet(i);
            }
        }
        // Dead fish come right after shadows (cosmetic, no RNG).
        self.revived = self.update_dead_fish();
        self.update_notes();
        self.update_dead_aliens();
        // Warps sit between the coin sub-list and food in z-order.
        self.warps.retain_mut(Warp::update);
        self.update_starcatchers();
        self.update_guppycrunchers();
        self.update_foods();
        let env = FishEnv {
            paused: self.paused,
            // `0x004da780`: the alien lists only. Missiles still flying after
            // the last alien died don't count (alien-kind5.md#8); the
            // end-of-wave flag `has_aliens` waits for them.
            has_aliens: self.aliens_in(),
            gus_first: self.aliens.first().is_some_and(|a| a.kind == 4),
        };
        let mut stage_ups = Vec::new();
        let mut new_dead = Vec::new();
        let mut noses = Vec::new();
        let mut world = World {
            foods: &mut self.foods,
            coins: &mut self.coins,
            rng: &mut self.rng,
            global: &mut self.global_rng,
            clock: self.clock,
            sample_last: &mut self.sample_last,
            sample_stamps: &mut self.sample_stamps,
            sounds: &mut self.sounds,
            events: &mut self.events,
            stage_ups: &mut stage_ups,
            message: &mut self.message,
            hints: &mut self.hints,
            tutorial: self.tutorial,
            dead_fish: &mut new_dead,
            guppies: &[],
            eaten: &mut Vec::new(),
            larvae: &[],
            larvae_eaten: &mut Vec::new(),
            potions: &mut noses,
            star_hints: self.tank == 2 && self.level < 3,
            shots: &mut self.shots,
            artifacts: &mut self.artifacts,
            song: self.song,
            shelter: self.shelter,
            lure: self
                .fish_pets
                .iter()
                .find(|f| f.kind == crate::fish::FishKind::Gumbo)
                .map(|f| (f.widget_x, f.widget_y)),
            fed: false,
            potion_kills: 0,
            babies: &mut Vec::new(),
            remaster: self.rules.remaster,
        };
        // Guppies Angie revived this tick sit at the end of the widget
        // list: they update after the pets (with the newborns).
        let n_old = self.guppies.len() - self.revived.len();
        for f in &mut self.guppies[..n_old] {
            f.update(env, &mut world);
        }
        // Carnivores (`+0xa4`) right after the guppies. They read the guppy
        // list for prey; a guppy eaten here is gone for the next carnivore.
        let mut eaten = Vec::new();
        world.guppies = &self.guppies;
        world.eaten = &mut eaten;
        let mut carnivore_died = 0;
        for f in &mut self.carnivores {
            f.update(env, &mut world);
            if f.dead {
                carnivore_died += 1;
            }
        }
        let fed_carnivore = world.fed;
        // End the borrow on `self.guppies` before mutating them.
        #[allow(clippy::drop_non_drop)]
        drop(world);
        self.fed |= fed_carnivore;
        for i in eaten {
            // Fish slot 87 (`true`): removed, no corpse; `board+0x488 += 1`.
            self.guppies[i].dead = true;
            self.guppies[i].eaten = true;
        }
        // Beetlemunchers (`+0xcc`) after carnivores. They read the Larva
        // list for prey (beetlemuncher.md#per-tick-update).
        {
            let mut larvae_eaten = Vec::new();
            let mut beetle_world = World {
                foods: &mut self.foods,
                coins: &mut self.coins,
                rng: &mut self.rng,
                global: &mut self.global_rng,
                clock: self.clock,
                sample_last: &mut self.sample_last,
                sample_stamps: &mut self.sample_stamps,
                sounds: &mut self.sounds,
                events: &mut self.events,
                stage_ups: &mut stage_ups,
                message: &mut self.message,
                hints: &mut self.hints,
                tutorial: self.tutorial,
                dead_fish: &mut new_dead,
                guppies: &[],
                eaten: &mut Vec::new(),
                larvae: &self.larvae,
                larvae_eaten: &mut larvae_eaten,
                potions: &mut noses,
                star_hints: false,
                shots: &mut self.shots,
                artifacts: &mut self.artifacts,
                song: self.song,
                shelter: self.shelter,
                lure: None,
                fed: false,
                potion_kills: 0,
                babies: &mut Vec::new(),
                remaster: self.rules.remaster,
            };
            for f in &mut self.beetlemunchers {
                f.update(env, &mut beetle_world);
            }
            self.fed |= beetle_world.fed;
            // End the borrow on `self.larvae` before mutating them.
            #[allow(clippy::drop_non_drop)]
            drop(beetle_world);
            // Mark eaten Larvæ.
            for i in larvae_eaten {
                self.larvae[i].dead = true;
            }
            self.larvae.retain(|l| !l.dead);
        }
        // Dead beetlemunchers leave a kind-7 corpse (beetlemuncher.md#death).
        self.beetlemunchers.retain(|f| !f.dead);
        // Ultravores (`+0xd4`), then Breeders (`+0xc0`) (RebuildZOrder,
        // remaster-port/tank4.md §0). Ultravores hunt the carnivore list.
        let mut babies = Vec::new();
        if !self.ultravores.is_empty() || !self.breeders.is_empty() {
            let mut ultra_eaten = Vec::new();
            let lure = self
                .fish_pets
                .iter()
                .find(|f| f.kind == crate::fish::FishKind::Gumbo)
                .map(|f| (f.widget_x, f.widget_y));
            let mut w = World {
                foods: &mut self.foods,
                coins: &mut self.coins,
                rng: &mut self.rng,
                global: &mut self.global_rng,
                clock: self.clock,
                sample_last: &mut self.sample_last,
                sample_stamps: &mut self.sample_stamps,
                sounds: &mut self.sounds,
                events: &mut self.events,
                stage_ups: &mut stage_ups,
                message: &mut self.message,
                hints: &mut self.hints,
                tutorial: self.tutorial,
                dead_fish: &mut new_dead,
                guppies: &self.carnivores,
                eaten: &mut ultra_eaten,
                larvae: &[],
                larvae_eaten: &mut Vec::new(),
                potions: &mut noses,
                star_hints: false,
                shots: &mut self.shots,
                artifacts: &mut self.artifacts,
                song: self.song,
                shelter: self.shelter,
                lure,
                fed: false,
                potion_kills: 0,
                babies: &mut babies,
                remaster: self.rules.remaster,
            };
            for f in &mut self.ultravores {
                f.update(env, &mut w);
            }
            for f in &mut self.breeders {
                f.update(env, &mut w);
            }
            self.fed |= w.fed;
            #[allow(clippy::drop_non_drop)]
            drop(w);
            for i in ultra_eaten {
                // Eaten whole: removed, no corpse (tank4.md §3.2 step 4).
                self.carnivores[i].dead = true;
                self.carnivores[i].eaten = true;
                carnivore_died += 1;
            }
        }
        for s in stage_ups {
            self.on_stage_up(s);
        }
        // Noses made from guppies join `+0xb4` and update in this pass
        // (pet-nostradamus.md#the-potion-food-kind-2). If no fish is left,
        // a random guppy is added (`0x005392a0`).
        let made_nose = !noses.is_empty();
        self.fish_pets.append(&mut noses);
        if made_nose {
            let left = self.guppies.iter().filter(|f| !f.dead).count()
                + self.carnivores.len()
                + self.ultravores.len()
                + self.breeders.len();
            if left == 0 {
                self.add_random_guppy();
            }
        }
        // Starved guppies leave a corpse (`Fish::Die` → `AddDeadFish`).
        // New corpses join the end of the update list, so they also update
        // this tick (confirmed: life 124 on the first snapshot).
        for mut d in new_dead {
            d.update();
            self.dead_fish.push(d);
        }
        // A fish leaving with a missile on it takes the missile with it
        // (`Fish` slot 87 releases its `+0x98`: the missile explodes).
        let orphans: Vec<u32> = self
            .guppies
            .iter()
            .chain(&self.carnivores)
            .chain(&self.ultravores)
            .chain(&self.breeders)
            .filter(|f| f.dead)
            .filter_map(|f| f.missile)
            .collect();
        self.guppies.retain(|f| !f.dead);
        self.carnivores.retain(|f| !f.dead);
        self.ultravores.retain(|f| !f.dead);
        self.breeders.retain(|f| !f.dead);
        for id in orphans {
            if let Some(m) = self.missiles.iter().position(|m| m.kind == 0 && m.id == id) {
                self.explode_missile(m);
            }
        }
        for _ in 0..carnivore_died {
            self.carnivore_died();
        }
        // Aliens (`+0xb8`, pass 1).
        let mut i = 0;
        while i < self.aliens.len() {
            if self.update_alien_at(i) {
                i += 1;
            }
        }
        self.update_bilateruses();
        // Pets (`+0xb0`) update after aliens and before coins (z-order).
        for i in 0..self.pets.len() {
            if self.pets[i].id != NIKO {
                self.update_pet(i);
            }
        }
        // Fish-shaped pets (`+0xb4`) right after (pet-itchy.md#update-order).
        // Guppies born this tick: they join the end of the widget list and
        // update after the pets in the same pass (`tank1-5_full_01`: a
        // newborn's hunger is already one down on its first snapshot).
        let mut born = Vec::new();
        // Breeders' babies (`AddFish` in the Breeder's update) join the end
        // of the guppy list and update late, with the other newborns.
        // Deviation: they join after the aliens' pass, so no alien can eat
        // them on their birth tick.
        for f in babies {
            self.guppies.push(f);
            born.push(self.guppies.len() - 1);
        }
        let mut i = 0;
        while i < self.fish_pets.len() {
            if self.paused {
                break;
            }
            if self.update_fish_pet_at(i, &mut born) {
                i += 1;
            }
        }
        self.update_missiles();
        // Revived guppies are the last ones before this tick's births.
        let n_rev = std::mem::take(&mut self.revived).len();
        let first_born = born.first().copied().unwrap_or(self.guppies.len());
        let mut late: Vec<usize> = (first_born.saturating_sub(n_rev)..first_born).collect();
        late.extend(born);
        if !late.is_empty() {
            self.update_newborns(&late);
        }
        self.shots.retain_mut(Shot::update);
        let mut banked = self.update_coins();
        self.guppies.retain(|f| !f.dead);
        self.carnivores.retain(|f| !f.dead);
        self.ultravores.retain(|f| !f.dead);
        self.breeders.retain(|f| !f.dead);
        banked += self.update_pearls();
        // `0x0053c1e0`: add money, capped at 9,999,999.
        self.money = (self.money + banked).min(9_999_999);
        // The message widget updates after the board and its objects (it
        // is later in the widget list), so a message shown this tick counts
        // down once already (captures show 184 on the first tick).
        self.message.update();
        self.tick += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tank() -> Board {
        let mut b = Board::new(MtRand::new(1), MtRand::new(2));
        b.money = 200;
        b.tutorial = true;
        b.add_random_guppy();
        b
    }

    /// A tank with $200, one full guppy far from (300, 100), and `cap` pellets
    /// allowed; the button pressed at (300, 100) and held for 100 ticks, then
    /// released for 40. Returns the auto-drops as (level tick, delay after
    /// that tick's update), the pellets dropped in all, and the money.
    fn hold_to_feed(cap: i32) -> (Vec<(i32, i32)>, usize, i32) {
        let mut b = Board::new(MtRand::new(1), MtRand::new(2));
        b.money = 200;
        b.max_food = cap;
        b.add_random_guppy();
        let g = &mut b.guppies[0];
        g.hunger = 5000;
        (g.x, g.y, g.widget_x, g.widget_y) = (60.0, 300.0, 60, 300);
        b.step(&[Input::Click { x: 300, y: 100 }]);
        assert_eq!(b.foods.len(), 1, "the press drops one");
        let mut drops = Vec::new();
        for _ in 0..100 {
            let n = b.foods.len();
            b.step(&[Input::Hold { x: 300, y: 100 }]);
            if b.foods.len() > n {
                drops.push((b.level_ticks, b.foods.last().unwrap().delay));
            }
        }
        let total = b.foods.len();
        b.step(&[Input::HoldEnd]);
        for _ in 0..40 {
            b.step(&[]);
        }
        assert_eq!(b.foods.len(), total, "nothing after the release");
        (drops, total, b.money)
    }

    /// T0530-T0533 (the remaster's expected drop ticks, edible delays and
    /// cost; `docs/remaster-port/story-and-autofeed.md` §2).
    #[test]
    fn holding_the_button_auto_feeds_at_the_remasters_rate() {
        assert_eq!(hold_to_feed(1), (vec![], 1, 195));
        assert_eq!(hold_to_feed(3), (vec![(13, 19), (26, 19)], 3, 185));
        let six: Vec<_> = (1..=5).map(|k| (10 * k, 19)).collect();
        assert_eq!(hold_to_feed(6), (six, 6, 170));
        let nine: Vec<_> = (2..=10).map(|k| (6 * k, 19)).collect();
        assert_eq!(hold_to_feed(10), (nine, 10, 150));
    }

    /// T0534: held outside the tank, or with no money, nothing drops.
    #[test]
    fn auto_feed_needs_the_tank_and_money() {
        let mut b = Board::new(MtRand::new(1), MtRand::new(2));
        b.money = 200;
        b.max_food = 5;
        b.add_random_guppy();
        b.guppies[0].hunger = 5000;
        (b.guppies[0].widget_x, b.guppies[0].widget_y) = (60, 300);
        b.step(&[Input::Click { x: 300, y: 100 }]);
        for _ in 0..60 {
            b.step(&[Input::Hold { x: 5, y: 5 }]);
        }
        assert_eq!(b.foods.len(), 1);
        b.money = 3;
        for _ in 0..60 {
            b.step(&[Input::Hold { x: 300, y: 100 }]);
        }
        assert_eq!((b.foods.len(), b.money), (1, 3));
        // A press that a coin or a shot takes doesn't arm it; replays that
        // never send `Hold` never auto-feed.
        b.money = 200;
        b.step(&[Input::HoldEnd]);
        for _ in 0..60 {
            b.step(&[Input::Hold { x: 300, y: 100 }]);
        }
        assert_eq!(b.foods.len(), 1);
    }

    #[test]
    fn walter_punches_a_guppy_and_tires_after_five() {
        let mut b = Board::new(MtRand::new(1), MtRand::new(2));
        b.add_pet(crate::itchy::WALTER);
        b.add_random_guppy();
        let w = 0;
        // Facing right, a guppy just right of him, both at rest.
        b.fish_pets[w].vx = 0.0;
        b.fish_pets[w].facing = 1.0;
        let (wx, wy) = (b.fish_pets[w].widget_x, b.fish_pets[w].widget_y);
        let g = &mut b.guppies[0];
        (g.x, g.y, g.vy, g.vy_damp_timer) = (f64::from(wx + 40), f64::from(wy), 0.0, 0);
        (g.widget_x, g.widget_y) = (wx + 40, wy);
        b.step(&[Input::Click {
            x: wx + 40,
            y: wy + 40,
        }]);
        assert!(b.fish_pets[w].glove.is_some());
        for _ in 0..40 {
            b.step(&[]);
        }
        assert!(b.fish_pets[w].glove.is_none());
        assert!(
            b.guppies[0].push_timer > 0 || b.guppies[0].push != 0.0,
            "guppy knocked"
        );
        for _ in 0..4 {
            let (wx, wy) = (b.fish_pets[w].widget_x, b.fish_pets[w].widget_y);
            b.fish_pets[w].turn_timer = 0;
            b.step(&[Input::Click {
                x: wx + 40,
                y: wy + 40,
            }]);
            for _ in 0..41 {
                b.step(&[]);
            }
        }
        assert!(b.fish_pets[w].tired > 0 && b.fish_pets[w].punches == 0);
    }

    #[test]
    fn presto_changes_into_an_owned_pet_and_recharges() {
        use crate::presto::{PRESTO, button_pos};
        let mut b = Board::new(MtRand::new(1), MtRand::new(2));
        b.owned[PRESTO as usize] = true;
        b.owned[crate::itchy::VERT as usize] = true;
        b.add_pet(PRESTO);
        b.add_random_guppy();
        let p = &b.fish_pets[0];
        assert!(p.presto && p.recharge == 0);
        let (x, y) = (p.widget_x + 40, p.widget_y + 40);
        b.step(&[Input::RightClick { x, y }]);
        assert!(b.pet_dialog.is_some());
        // The board keeps running under the dialog.
        let clock = b.clock;
        b.step(&[]);
        assert!(!b.paused && b.clock == clock + 1);
        let (bx, by) = button_pos(crate::itchy::VERT as usize);
        let draws = b.rng.state().1;
        b.step(&[
            Input::Click {
                x: bx + 5,
                y: by + 5,
            },
            Input::Release {
                x: bx + 5,
                y: by + 5,
            },
        ]);
        assert!(b.pet_dialog.is_none());
        assert_eq!(b.fish_pets.len(), 1);
        let v = &b.fish_pets[0];
        assert!(v.is_vert() && v.presto);
        // `Fish::Init`'s 6 draws and the shadow's, no position draws.
        assert_ne!(b.rng.state().1, draws);
        assert_eq!(v.recharge, crate::presto::RECHARGE - 1);
        // Too early: BUZZER and "Recharging...", no dialog.
        let (x, y) = (v.widget_x + 40, v.widget_y + 40);
        b.step(&[Input::RightClick { x, y }]);
        assert!(b.pet_dialog.is_none());
        assert_eq!(b.pearls.last().and_then(|n| n.text), Some("Recharging..."));
    }

    #[test]
    fn starving_guppy_dies_and_tutorial_offers_another() {
        let mut b = tank();
        let mut ticks = 0;
        while b.dialog.is_none() {
            b.step(&[]);
            ticks += 1;
            assert!(ticks < 2000, "guppy should starve within ~1100 ticks");
        }
        // Hunger starts at 400..599 and death is below −499.
        assert!((900..1100).contains(&ticks), "{ticks}");
        assert_eq!(b.dialog, Some(Dialog::LastFishDied));
        assert!(b.paused && b.guppies.is_empty());
        // Paused: clicks do nothing and nothing moves (only the clock runs).
        let before = b.clock;
        b.step(&[Input::Click { x: 300, y: 200 }]);
        assert_eq!((b.clock, b.money, b.foods.len()), (before + 1, 200, 0));
        // The button ignores clicks until the dialog has updated 30 times.
        b.step(&[Input::DismissDialog]);
        assert!(b.dialog.is_some());
        while b.dialog_age < DIALOG_BUTTON_DELAY {
            b.step(&[]);
        }
        b.step(&[Input::DismissDialog]);
        assert!(b.dialog.is_none() && !b.paused);
        assert_eq!(b.guppies.len(), 1);
    }

    /// Feed every guppy-ish 150 ticks and collect every coin; returns
    /// once `until` holds or panics after `limit` ticks.
    fn play(b: &mut Board, limit: u32, until: impl Fn(&Board) -> bool) {
        for t in 0..limit {
            if until(b) {
                return;
            }
            let mut inputs = Vec::new();
            if let Some(c) = b.coins.iter().find(|c| !c.collected) {
                inputs.push(Input::Click {
                    x: c.widget_x + 36,
                    y: c.widget_y + 36,
                });
            } else if t % 150 == 0 {
                let f = &b.guppies[0];
                inputs.push(Input::Click {
                    x: (f.widget_x + 40).clamp(31, 586),
                    y: (f.widget_y - 10).clamp(70, 399),
                });
            }
            b.step(&inputs);
            assert!(b.dialog.is_none(), "dialog at tick {t}: {:?}", b.dialog);
        }
        panic!("condition not reached in {limit} ticks");
    }

    #[test]
    fn tank_1_1_can_be_completed() {
        let mut b = tank();
        assert!(!b.shop.revealed.iter().any(|&r| r), "no buttons at start");
        play(&mut b, 20_000, |b| b.shop.revealed[Slot::Guppy as usize]);
        assert!(b.arrow_buy_fish);
        // The guppy button is at bar position 0: (18..76, 3..63).
        play(&mut b, 20_000, |b| b.money >= 100);
        let n = b.guppies.len();
        b.step(&[Input::Click { x: 40, y: 30 }]);
        assert_eq!(b.guppies.len(), n + 1, "bought a guppy");
        assert!(!b.arrow_buy_fish);
        play(&mut b, 40_000, |b| b.shop.revealed[Slot::EggPiece as usize]);
        for piece in 0..3 {
            play(&mut b, 40_000, |b| b.money >= 150);
            b.step(&[Input::Click { x: 460, y: 30 }]);
            assert_eq!(b.egg_count, 2 + piece);
        }
        assert!(b.level_complete && b.paused);
    }

    #[test]
    fn failed_purchase_flashes_money() {
        let mut b = tank();
        b.shop.reveal(Slot::Guppy, false);
        b.money = 50;
        assert_eq!(b.purchase(Slot::Guppy), ClickResult::CantAfford);
        assert_eq!((b.money_flash, b.money, b.guppies.len()), (70, 50, 1));
        assert_eq!(b.sounds, vec![Sound::Buzzer.into()]);
        // Unrevealed slots can't be bought at all.
        assert_eq!(b.purchase(Slot::EggPiece), ClickResult::Ignored);
    }

    /// A calm tank-4 board (no waves) with plenty of money.
    fn tank4(level: i32) -> Board {
        let mut b = Board::start_level(MtRand::new(11), MtRand::new(12), 4, level, &[]);
        b.wave_kind = 0;
        b.money = 1_000_000;
        b
    }

    #[test]
    fn tank_4_starts_with_one_breeder() {
        for level in 1..=5 {
            let b = Board::start_level(MtRand::new(5), MtRand::new(6), 4, level, &[]);
            assert_eq!((b.breeders.len(), b.guppies.len()), (1, 0));
            assert_eq!(b.breeders[0].growth, 2);
            assert!(b.shop.revealed[Slot::Breeder as usize]);
            assert!(b.shop.position[Slot::Guppy as usize].is_none());
            assert_eq!(b.wave_kind, [3, 8, 4, 8, 8][level as usize - 1]);
        }
        let b = Board::start_level(MtRand::new(5), MtRand::new(6), 4, 1, &[]);
        assert!(b.shop.position[Slot::Ultravore as usize].is_none());
    }

    #[test]
    fn breeder_grows_and_gives_birth() {
        let mut b = tank4(1);
        let mut born_at = None;
        for t in 0..20_000 {
            b.money = 1_000_000;
            let mut inputs = Vec::new();
            if b.foods.is_empty() && b.breeders[0].hunger < 500 {
                let f = &b.breeders[0];
                inputs.push(Input::DropFood {
                    x: (f.widget_x + 20).clamp(31, 560),
                    y: (f.widget_y + 15).clamp(61, 360),
                });
            }
            b.step(&inputs);
            assert!(b.dialog.is_none(), "breeder died at tick {t}");
            if !b.guppies.is_empty() {
                born_at = Some(t);
                break;
            }
        }
        assert!(born_at.is_some(), "no baby");
        assert!(b.breeders[0].stage >= 1);
        // The baby is a small guppy where the Breeder is.
        let g = &b.guppies[0];
        assert_eq!((g.kind, g.stage), (crate::fish::FishKind::Guppy, 0));
    }

    #[test]
    fn bought_breeder_and_ultravore() {
        let mut b = tank4(2);
        assert_eq!(
            b.purchase(Slot::Breeder),
            ClickResult::Bought(Slot::Breeder)
        );
        assert_eq!(b.breeders.len(), 2);
        // The Ultravore appears with the carnivore purchase on 4-2.
        b.shop.reveal(Slot::Carnivore, false);
        assert_eq!(
            b.purchase(Slot::Carnivore),
            ClickResult::Bought(Slot::Carnivore)
        );
        assert!(b.shop.revealed[Slot::Ultravore as usize]);
        let money = b.money;
        assert_eq!(
            b.purchase(Slot::Ultravore),
            ClickResult::Bought(Slot::Ultravore)
        );
        assert_eq!((b.ultravores.len(), money - b.money), (1, 10_000));
        assert_eq!(b.ultravores[0].stage, 6);
        assert!(b.sounds.contains(&Sound::SplashBig.into()));
    }

    #[test]
    fn ultravore_eats_a_carnivore() {
        let mut b = tank4(2);
        b.add_carnivore();
        let mut u = Fish::new_ultravore(200, 150, &mut b.rng);
        u.hunger = 400;
        b.ultravores.push(u);
        let before = b.ultravores[0].hunger;
        for _ in 0..600 {
            // Keep the carnivore fed and parked at the Ultravore's mouth.
            let (ux, uy) = (b.ultravores[0].x, b.ultravores[0].y);
            if let Some(c) = b.carnivores.first_mut() {
                c.hunger = 1000;
                (c.x, c.y, c.vx, c.vy) = (ux + 40.0, uy + 50.0, 0.0, 0.0);
                (c.widget_x, c.widget_y) = (c.x as i32, c.y as i32);
            }
            b.step(&[]);
            if b.carnivores.is_empty() {
                break;
            }
        }
        assert!(b.carnivores.is_empty(), "the carnivore was eaten");
        assert!(b.ultravores[0].hunger > before);
        // Eaten whole: no corpse.
        assert!(b.dead_fish.is_empty());
    }

    #[test]
    fn ultravore_drops_a_chest() {
        let mut b = tank4(2);
        let mut u = Fish::new_ultravore(200, 150, &mut b.rng);
        u.hunger = 1300;
        u.coin_timer = u.coin_interval - 1;
        b.ultravores.push(u);
        b.step(&[]);
        assert!(b.coins.iter().any(|c| c.kind == 7 && c.value() == 2000));
    }

    #[test]
    fn bilaterus_spawns_from_wave_8_and_can_be_killed() {
        let mut b = Board::start_level(MtRand::new(21), MtRand::new(22), 4, 2, &[]);
        b.money = 1_000_000;
        b.wave_countdown = 300;
        b.breeders[0].hunger = 1400;
        for _ in 0..300 {
            b.step(&[]);
            if !b.bilaterus.is_empty() {
                break;
            }
        }
        assert_eq!(b.bilaterus.len(), 1, "wave kind 8 spawns a Bilaterus");
        assert!(b.aliens.is_empty() && b.has_aliens);
        assert_eq!((b.waves, b.wave_kind), (1, 8));
        // Keep it from eating the Breeder (game over would pause the board).
        let bil = &mut b.bilaterus[0];
        for p in bil
            .head_a
            .iter_mut()
            .chain(bil.head_b.iter_mut())
            .chain(bil.bones.iter_mut())
        {
            p.contact_cd = 100_000;
        }
        // The wave countdown holds while it is in.
        let countdown = b.wave_countdown;
        let mut ticks = 0;
        while !b.bilaterus.is_empty() {
            let (hx, hy) = b.bilaterus[0].head().expect("a head");
            b.breeders[0].hunger = 1400;
            b.step(&[Input::Click {
                x: hx + 40,
                y: hy + 40,
            }]);
            ticks += 1;
            assert!(ticks < 2000, "Bilaterus survives the laser");
            assert!(b.dialog.is_none());
        }
        // (The kill tick itself already counts down once.)
        assert!(b.wave_countdown >= countdown - 1);
        assert!(!b.has_aliens);
        assert!(b.coins.iter().any(|c| c.kind == crate::coin::kind::DIAMOND));
        assert!(b.food_lockout > 0);
    }

    #[test]
    fn tank_4_5_rerolls_into_pairs_and_bilaterus() {
        let mut seen = std::collections::BTreeSet::new();
        for seed in 0..20 {
            let mut b = Board::start_level(MtRand::new(seed), MtRand::new(seed + 1), 4, 5, &[]);
            b.wave_countdown = 1;
            b.step(&[]);
            seen.insert(b.wave_kind);
        }
        assert!(seen.iter().all(|k| matches!(k, 8 | 10 | 11)), "{seen:?}");
        // Kind 11: Destructor at A, kind 6 at B; kind 10: kind 7 + Balrog.
        let mut b = tank4(5);
        b.wave_kind = 11;
        b.wave_countdown = 1;
        b.step(&[]);
        assert_eq!(
            b.aliens.iter().map(|a| a.kind).collect::<Vec<_>>(),
            vec![5, 6]
        );
        let mut b = tank4(5);
        b.wave_kind = 10;
        b.wave_countdown = 1;
        b.step(&[]);
        assert_eq!(
            b.aliens.iter().map(|a| a.kind).collect::<Vec<_>>(),
            vec![7, 3]
        );
    }

    #[test]
    fn feeding_keeps_a_guppy_alive_and_grows_it() {
        let mut b = tank();
        for t in 0..6000 {
            let mut inputs = Vec::new();
            if t % 150 == 0 {
                let f = &b.guppies[0];
                inputs.push(Input::Click {
                    x: (f.widget_x + 40).clamp(31, 586),
                    y: (f.widget_y - 10).clamp(61, 399),
                });
            }
            b.step(&inputs);
            assert!(b.dialog.is_none(), "starved at tick {t}");
        }
        assert!(b.guppies[0].stage >= 1);
    }

    /// After the Destructor dies, clicks stay shots until its last missile
    /// is gone (alien-kind5.md#41), under remaster rules too: the remaster's
    /// `mouse_down` only looks at aliens and feeds instead, a bug the port
    /// deliberately does not copy (remaster-rules.md §3.2).
    #[test]
    fn clicks_shoot_missiles_after_the_destructor_dies() {
        for rules in [Rules::default(), Rules::REMASTER] {
            let mut b = Board::start_level(MtRand::new(11), MtRand::new(12), 4, 2, &[]);
            b.rules = rules;
            b.aliens.clear();
            let a = b.new_alien(300, 200, 5);
            b.aliens.push(a);
            for _ in 0..3000 {
                if b.missiles.iter().any(|m| m.kind == 0) {
                    break;
                }
                b.update();
            }
            assert!(b.missiles.iter().any(|m| m.kind == 0), "no missile fired");
            b.aliens[0].health = 1.0;
            let (ax, ay) = (b.aliens[0].x as i32 + 80, b.aliens[0].y as i32 + 80);
            b.click(ax, ay);
            assert!(b.aliens.is_empty(), "the Destructor died");
            while b.missiles.iter().all(|m| m.kind != 0 || m.launch >= 1) {
                b.update();
            }
            // A click on empty water is a shot, not a pellet.
            let (foods, money) = (b.foods.len(), b.money);
            b.click(40, 70);
            assert_eq!((b.foods.len(), b.money), (foods, money), "{rules:?}: fed");
            // A click on the missile shoots it down.
            let m = b.missiles.iter().find(|m| m.kind == 0 && m.launch < 1).unwrap();
            let (mx, my) = ((m.x + 40.0) as i32, (m.y + 40.0) as i32);
            let n = b.missiles.len();
            b.click(mx, my);
            assert_eq!(b.missiles.len(), n - 1, "{rules:?}: missile not shot");
        }
    }
}
