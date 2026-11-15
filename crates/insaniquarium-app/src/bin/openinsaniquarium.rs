//! OpenInsaniquarium: the game. Starts at the main menu; Adventure runs
//! `insaniquarium-sim` at the original's 28 ms tick and draws its state
//! (players and their progress are saved under `<config dir>/openinsaniquarium/`,
//! `players_store.rs`).
//!
//! Usage: `cargo run --bin openinsaniquarium -- --data <install> [--level N] [--seed N] [--no-music] [--finish]`
//! `[--hd-pack <dir>] [--wide] [--music original|remaster]` (HD art pack, `hd.rs`;
//! 16:9 widescreen margins; how songs loop). `--rules deluxe|remaster` picks
//! the gameplay rules (default `remaster`, `docs/remaster-port/remaster-rules.md`);
//! `--difficulty normal|original` the remaster's difficulty (default: `normal` under
//! the remaster's rules, `original` under Deluxe's; `remaster-rules-shop.md`).
//! Either can also come from `INSANIQUARIUM_HD_PACK` / `INSANIQUARIUM_WIDE=1`. F11: fullscreen.
//! The Options dialog's settings persist in `<config dir>/openinsaniquarium/settings.txt`,
//! each player's Virtual Tank in `players/<id>/virtual-tank.txt` (`vt_save.rs`).
//! Dev: `--virtual` opens the Virtual Tank at start; `--shells N` sets the
//! profile's shells (they aren't saved yet).
//! (`--finish` puts the last egg piece up for sale, to reach the hatch screen.)
//!
//! What a frame shows comes from [`insaniquarium_app::scene`] (Bevy-free,
//! with the draw rules and their specs). It is composited on the CPU by
//! [`insaniquarium_app::render`], the same code the frame-diff tests check
//! against the original, and shown as one texture.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use bevy::asset::RenderAssetUsages;
use bevy::audio::AudioSource;
use bevy::audio::{AddAudioSource, Volume};
use bevy::image::Image;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::window::{CursorOptions, PrimaryWindow, WindowFocused, WindowMode};
use insaniquarium_app::assets::{ALIEN_SONG, GameImages, TANK1_SONG, load_sound_bytes};
use insaniquarium_app::hd::{self, HdPack};
use insaniquarium_app::menus::{self, Btn, Layer, MenuArt};
use insaniquarium_app::render::{View, render_view};
use insaniquarium_app::players_store::Store;
use insaniquarium_app::scene::{self, Fonts, HATCH_CONTINUE};
use insaniquarium_app::screen_layout;
use insaniquarium_app::settings::Settings;
use insaniquarium_app::view_fx::{self, Cue, ViewFx};
use insaniquarium_app::vt_save;
use insaniquarium_app::song::Song;
use insaniquarium_app::story::{REMASTER_PROJECT_ENV, StoryArt};
use insaniquarium_sim::Board;
use insaniquarium_sim::board::{Input, Rules};
use insaniquarium_sim::bonus::BonusInput;
use insaniquarium_sim::difficulty::Difficulty;
use insaniquarium_sim::game::{
    Game, HatchInput, MenuInput, MenuOut, Options, OptionsInput, PlayerEvent,
    SaveEvent, Screen,
};
use insaniquarium_sim::players::{Roster, UserInput};
use insaniquarium_sim::pet_screen::{self, PetInput};
use insaniquarium_sim::profile::Profile;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::window::WindowCloseRequested;
use insaniquarium_sim::shop::Slot;
use insaniquarium_sim::sound::{Played, Sound};
use insaniquarium_sim::story::StoryInput;
use insaniquarium_sim::virtual_screen::{VtDialog, VtInput, VtView};
use sexy_core::image::Rgba;
use sexy_core::music::Openmpt;
use sexy_core::rand::MtRand;
use sexy_core::resources::Manifest;

/// The original's logic tick (docs/re/framework/timing.md).
const TICK: Duration = Duration::from_millis(28);

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let arg = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
    };
    if args.iter().any(|a| a == "--version") {
        println!("openinsaniquarium {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    let data = match insaniquarium_app::setup::find_data(arg("--data").map(PathBuf::from)) {
        Ok(d) => d,
        Err(msg) => {
            insaniquarium_app::setup::report(&msg);
            std::process::exit(2);
        }
    };
    let src =
        std::fs::read_to_string(data.join("properties/resources.xml")).expect("read resources.xml");
    let manifest = Manifest::parse(&src).expect("parse resources.xml");
    let images = GameImages::load(&data, &manifest).expect("load images");
    // Story Time's text and pictures, from the install or the remaster's
    // decrypted project (`story.rs`); missing content just isn't drawn.
    let remaster_project = arg("--remaster-project")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os(REMASTER_PROJECT_ENV).map(PathBuf::from));
    let story_art = StoryArt::load(&data, &manifest, remaster_project.as_deref());
    // remaster: tank 6's geometry and hint lines, and the Abyss Jaw's and
    // the tank-6 pets' data (`t6_data.rs`).
    if let Some(dir) = remaster_project.as_deref() {
        insaniquarium_app::t6_data::install(dir);
    }
    // Presentation-only options: an HD art pack and widescreen margins.
    let hd_dir = arg("--hd-pack")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("INSANIQUARIUM_HD_PACK").map(PathBuf::from));
    let pack = hd_dir.and_then(|d| {
        HdPack::load(&d)
            .inspect_err(|e| eprintln!("hd pack not loaded: {e}"))
            .ok()
    });
    let wide = args.iter().any(|a| a == "--wide")
        || std::env::var("INSANIQUARIUM_WIDE").is_ok_and(|v| v == "1");
    let mut layout = Layout {
        scale: pack.as_ref().map_or(1, |p| p.scale),
        // 16:9 at 480 lines is 853⅓ wide: 107 game pixels each side.
        extra: if wide { 107 } else { 0 },
        wide: if wide {
            pack.as_ref().map(|p| p.wide.clone()).unwrap_or_default()
        } else {
            HashMap::new()
        },
    };
    let mut sheet_map = scene::sheets(&images, &manifest);
    // Backdrops for the widescreen margins of screens drawn without a
    // full-screen cel (the menu is composited in `menus.rs`).
    if !sheet_map.contains_key("IMAGE_SELECTORSCREEN")
        && let Some(img) = images.get("IMAGE_SELECTORSCREEN")
    {
        sheet_map.insert(
            "IMAGE_SELECTORSCREEN",
            scene::Sheet {
                image: Arc::new(img.clone()),
                cel: (img.width, img.height),
                grid: (1, 1),
                hd: None,
            },
        );
    }
    if let Some(p) = &pack {
        hd::attach(&mut sheet_map, p);
    }
    // A wide backdrop keeps the original's see-through windows (the
    // Virtual Tank store's items are drawn under its screen).
    hd::punch_wide(&mut layout.wide, &sheet_map);
    let (canvas_w, canvas_h) = layout.view().canvas_size();
    // Window: the canvas at up to 2× the game's size, shrunk for HD scales above 2.
    let win_k = 2.0_f32.min(layout.scale as f32).max(1.0) / layout.scale as f32;
    let sounds: HashMap<&'static str, Vec<u8>> = ALL_SOUNDS
        .iter()
        .map(|s| s.id())
        .chain([APPLAUSE])
        .filter_map(|id| Some((id, load_sound_bytes(&data, &manifest, id)?)))
        .collect();
    // Songs stream live through libopenmpt (`song.rs`); the sim decides
    // which track plays from which order at what volume.
    let lib = if args.iter().any(|a| a == "--no-music") {
        None
    } else {
        Openmpt::load()
            .inspect_err(|e| eprintln!("music disabled: {e}"))
            .ok()
    };
    let read =
        |path: &str| -> Option<Arc<[u8]>> { Some(std::fs::read(data.find(path)?).ok()?.into()) };
    let songs = Songs {
        bytes: [None, read(ALIEN_SONG.0), None, None, read(TANK1_SONG.0)],
        lib,
        players: [None; 5],
        // `--music remaster`: songs restart from their first order at the
        // loop (the Godot remaster's behaviour); default is the original's.
        restart_whole: arg("--music").is_some_and(|m| m == "remaster")
            || std::env::var("INSANIQUARIUM_MUSIC").is_ok_and(|m| m == "remaster"),
    };

    // The sim never reads the clock; the app picks the seed, as the
    // original seeds its global RNG from GetTickCount.
    let seed = arg("--seed")
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(4357, |d| d.subsec_nanos())
        });
    let mut global = MtRand::new(seed);
    let app_rng = MtRand::new(global.next_u31());
    // `--level N` starts at 1-N as if the earlier tank-1 levels were won;
    // 6 means all of tank 1 (five pets, so the pet screen comes first).
    // Without a dev flag, the players load from (and save to) the config
    // folder (`players_store.rs`); dev starts play a session-only player.
    let dev_start = arg("--level").is_some()
        || arg("--start").is_some()
        || args.iter().any(|a| a == "--finish" || a == "--no-save");
    let store = if dev_start { None } else { Store::default_dir() };
    let roster = store.as_ref().map(Store::load);
    let level: i32 = arg("--level").and_then(|s| s.parse().ok()).unwrap_or(1);
    let mut profile = roster
        .as_ref()
        .map(|r| r.active_player().profile.clone())
        .unwrap_or_default();
    for l in 1..level.clamp(1, 6) {
        profile.finish_level(1, l);
    }
    if arg("--level").is_some() && profile.is_bonus_round() {
        // TODO(spec): the bonus round; skip to the next tank.
        profile.advance();
    }
    // `--start T-L` (dev): jump to any level, as if every earlier level
    // (and its bonus round) was won.
    let start = arg("--start").and_then(|s| {
        let (t, l) = s.split_once('-')?;
        Some((t.parse::<i32>().ok()?, l.parse::<i32>().ok()?))
    });
    if let Some(target) = start {
        profile = Profile::default();
        while (profile.tank, profile.level) < target && profile.tank <= 5 {
            if profile.is_bonus_round() {
                profile.advance();
            } else {
                let (t, l) = (profile.tank, profile.level);
                profile.finish_level(t, l);
            }
        }
    }
    // Options → Remastered picks the rules (saved in settings.txt; on by
    // default). `--rules deluxe|remaster` overrides it for this session.
    let settings_path = Settings::file();
    let mut settings = settings_path
        .as_deref()
        .map(Settings::load_from)
        .unwrap_or_default();
    let rules = match arg("--rules").map(String::as_str) {
        None if settings.remastered => Rules::REMASTER,
        None => Rules::default(),
        Some("deluxe") => Rules::default(),
        Some("remaster") => Rules::REMASTER,
        Some(other) => {
            eprintln!("--rules {other}: expected deluxe or remaster");
            std::process::exit(2);
        }
    };
    // `--difficulty normal|original`: the remaster's difficulty (alien
    // health, egg prices). The default follows the rules: the remaster's
    // Normal under its rules, the original's values under Deluxe's.
    settings.remastered = rules.remaster;
    let difficulty_arg = match arg("--difficulty").map(String::as_str) {
        None => None,
        Some("normal") => Some(Difficulty::Normal),
        Some("original") => Some(Difficulty::Original),
        Some(other) => {
            eprintln!("--difficulty {other}: expected normal or original");
            std::process::exit(2);
        }
    };
    let difficulty = difficulty_arg.unwrap_or(Difficulty::for_rules(rules));
    // The main menu first; `--level N` / `--finish` (dev) go straight in.
    let direct =
        arg("--level").is_some() || start.is_some() || args.iter().any(|a| a == "--finish");
    // The flow plays by the remaster's rules (`Game::rules`,
    // docs/remaster-port/remaster-rules-screens.md).
    let mut game = if direct {
        Game::new_with(rules, profile, app_rng, global.clone())
    } else {
        let mut g = if args.iter().any(|a| a == "--menu") {
            // Dev: skip the title screen.
            Game::menu(profile)
        } else {
            Game::title(profile)
        };
        g.rules = rules;
        g
    };
    game.set_difficulty(difficulty);
    if args.iter().any(|a| a == "--finish") {
        // Dev shortcut: the last egg piece is up and affordable (buy it to
        // reach the hatch screen).
        if let Screen::Tank(b) = &mut game.screen {
            b.money = 10_000;
            b.egg_count = 3;
            b.shop.reveal(Slot::EggPiece, false);
        }
    }

    if let Some(r) = roster {
        game.set_roster(r);
    }
    // The Virtual Tank. Its shells are the profile's, saved by `autosave`.
    if let Some(n) = arg("--shells").and_then(|s| s.parse().ok()) {
        game.profile.shells = n;
    }
    // The breeder baby's name suffix is the install's text (`vt_text.rs`).
    game.vt_baby_suffix = insaniquarium_app::vt_text::VtTexts::load(data.root())
        .baby_suffix()
        .to_string();
    // Each player has their own tank; dev starts use the old shared file.
    let vt_path = match &store {
        Some(s) => Some(s.vt_file(game.roster.active_player().id)),
        None => vt_save::file(),
    };
    game.virtual_tank = vt_save::load(vt_path.as_deref(), global.next_u31());
    // The store's specials' names (from the exe) and its stock day, fixed
    // for this run (`virtual-tank-store.md` "Stock day and seed").
    let vt_texts = insaniquarium_app::vt_text::VtTexts::load(data.root());
    game.vt_special_names = vt_texts.special_names();
    game.vt_store_day = Some(vt_save::store_day_at_launch(
        vt_save::last_day_file().as_deref(),
        vt_save::today(),
    ));
    if args.iter().any(|a| a == "--virtual") {
        let rng = MtRand::new(global.next_u31());
        game.open_virtual_at(rng, vt_save::today(), vt_save::unix_now());
    }

    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "OpenInsaniquarium".into(),
                        resolution: (
                            (canvas_w as f32 * win_k) as u32,
                            (canvas_h as f32 * win_k) as u32,
                        )
                            .into(),
                        resizable: true,
                        mode: if settings.fullscreen {
                            WindowMode::BorderlessFullscreen(
                                bevy::window::MonitorSelection::Current,
                            )
                        } else {
                            WindowMode::Windowed
                        },
                        ..default()
                    }),
                    primary_cursor_options: Some(CursorOptions {
                        visible: !settings.custom_cursors,
                        ..default()
                    }),
                    ..default()
                })
                .set(if layout.scale > 1 {
                    ImagePlugin::default_linear()
                } else {
                    ImagePlugin::default_nearest()
                }),
        )
        .add_audio_source::<Song>()
        .insert_resource(Time::<Fixed>::from_duration(TICK))
        .insert_resource(Sim {
            game,
            pending: Vec::new(),
            hatch_inputs: Vec::new(),
            bonus_inputs: Vec::new(),
            round_clicks: Vec::new(),
            pet_inputs: Vec::new(),
            pet_hover: None,
            hatch_sound: false,
            menu_inputs: Vec::new(),
            options_inputs: Vec::new(),
            vt_inputs: Vec::new(),
            vt_texts,
            vt_press: None,
            vt_path,
            vt_save_wait: 0,
            held_at: None,
            story_inputs: Vec::new(),
            notice_button: None,
            global,
            store,
            fx: ViewFx::default(),
            fx_level: None,
            view_sounds: Vec::new(),
        })
        .insert_resource(Menus({
            let mut m = MenuArt::load(&data);
            // The selector backdrop is always a cel under the menu layer,
            // so the mermaid's blink and tail can sit between them.
            m.backdrop_below = true;
            m
        }))
        .insert_resource(Sheets(sheet_map))
        .insert_resource(layout)
        .insert_resource(Mermaid::new(MtRand::new(global_seed_for_mermaid())))
        .insert_resource(AutoPets(args.iter().any(|a| a == "--auto-pets")))
        .insert_resource(Sources(images))
        .insert_resource(DumpDir(arg("--dump-frames").map(PathBuf::from).inspect(
            |d| {
                let _ = std::fs::create_dir_all(d);
            },
        )))
        .init_resource::<Cursor>()
        .insert_resource(Prefs {
            s: settings,
            path: settings_path,
            dragging: None,
            difficulty_arg,
        })
        .insert_resource(SoundBytes(sounds))
        .insert_resource(songs)
        .insert_resource(Hud({
            let mut f = Fonts::load(&data);
            f.set_loss_texts(remaster_project.as_deref().and_then(view_fx::LossTexts::load));
            f
        }))
        .insert_resource(Story(story_art))
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (focus, fullscreen, vt_keys, fit, mouse, keys, apply_settings, draw, title).chain(),
        )
        .add_systems(FixedUpdate, (step, autosave, player_files, play_sounds, play_music).chain())
        .run();
}

#[derive(Resource)]
struct Sim {
    game: Game,
    /// Clicks since the last tick, applied before it (like the original's
    /// message pump running between updates).
    pending: Vec<Input>,
    hatch_inputs: Vec<HatchInput>,
    bonus_inputs: Vec<BonusInput>,
    /// Presses on the bonus round board (game pixels).
    round_clicks: Vec<(i32, i32)>,
    pet_inputs: Vec<PetInput>,
    /// The pet bubble under the mouse last frame (enter/leave events).
    pet_hover: Option<i32>,
    /// The hatch screen asked for its sound this tick.
    hatch_sound: bool,
    menu_inputs: Vec<MenuInput>,
    options_inputs: Vec<OptionsInput>,
    vt_inputs: Vec<VtInput>,
    /// The Virtual Tank's game texts, read from the install's exe
    /// (`vt_text.rs`), for its dialogs.
    vt_texts: insaniquarium_app::vt_text::VtTexts,
    /// The last press on a Fish Setup slot (when, which): a second press on
    /// it soon after is a double-click.
    vt_press: Option<(std::time::Instant, usize)>,
    /// `virtual-tank.txt`, and ticks until the next save is allowed (saves
    /// are throttled to one a second while in the tank).
    vt_path: Option<PathBuf>,
    vt_save_wait: u32,
    /// Where the left button is held over the tank (sent as `Input::Hold`
    /// every tick: the sim times hold-to-auto-feed).
    held_at: Option<(i32, i32)>,
    story_inputs: Vec<StoryInput>,
    /// The notice dialog's button released this frame.
    notice_button: Option<usize>,
    /// The app's global stream; Adventure from the menu seeds a level's
    /// streams from it (the sim never reads the clock).
    global: MtRand,
    /// Where the players are saved (`None`: dev starts save nothing).
    store: Option<Store>,
    /// remaster: the in-level view's own effects (`view_fx.rs`), and the
    /// level they belong to (tank, level, level ticks last step).
    fx: ViewFx,
    fx_level: Option<(i32, i32, i32)>,
    /// Sample ids the view plays this tick (the win's applause).
    view_sounds: Vec<&'static str>,
}

#[derive(Resource)]
struct Menus(MenuArt);

/// The story screen's art and text (`story.rs`).
#[derive(Resource)]
struct Story(StoryArt);

impl Sim {
    /// The tank, when it's the current screen.
    fn board(&self) -> Option<&Board> {
        self.game.board()
    }
}

#[derive(Resource)]
struct Sources(GameImages);

#[derive(Resource)]
struct DumpDir(Option<PathBuf>);

/// `--auto-pets` (dev): skip the pet screen with the first three owned pets.
#[derive(Resource)]
struct AutoPets(bool);

/// Presentation layout: HD scale, widescreen margin (game pixels per side)
/// and the widescreen art (`render::View`).
#[derive(Resource)]
struct Layout {
    scale: u32,
    extra: u32,
    wide: HashMap<String, Arc<Rgba>>,
}

impl Layout {
    fn view(&self) -> View<'_> {
        View {
            scale: self.scale,
            extra: self.extra,
            wide: &self.wide,
        }
    }
}

/// What fills the widescreen margins behind screens that don't draw a
/// full-screen cel of their own: the menu's backdrop, or the current tank.
fn margin_backdrop(game: &Game) -> Option<&'static str> {
    match game.screen {
        Screen::Menu(_) | Screen::PreviewEnd => Some("IMAGE_SELECTORSCREEN"),
        Screen::Title { .. } => None,
        Screen::Tank(_) | Screen::BonusRound(_) => None,
        // The ending crawl's blue fills the 640×480 frame only; so does
        // the story screen's.
        Screen::Ending(_) | Screen::Story(_) => None,
        // remaster: the blank screen behind the final battle's dialogs.
        Screen::Notice(_) => None,
        Screen::Virtual(_) => Some(
            scene::vt_scene::vt_backdrop_images(game.virtual_tank.selected_backdrop).0,
        ),
        _ => Some(scene::backdrop_images(game.profile.tank).0),
    }
}

/// Save the players whenever they change (a level won, a bonus bought,
/// pets chosen, a player added, renamed or given shells), so leaving or
/// quitting at any point keeps progress.
fn autosave(sim: Res<Sim>, mut saved: Local<Option<Roster>>) {
    let Some(store) = &sim.store else { return };
    let now = sim.game.roster_synced();
    match saved.as_ref() {
        None => *saved = Some(now),
        Some(s) if *s == now => {}
        Some(s) => {
            if let Err(e) = store.save_changes(Some(s), &now) {
                eprintln!("couldn't save the players to {}: {e}", store.dir.display());
            }
            *saved = Some(now);
        }
    }
}

/// Carry out the sim's level-save requests and roster changes on disk:
/// write or delete the active player's level in progress, remove a deleted
/// player's folder, and on a switch save the old player's Virtual Tank and
/// load the new one's.
fn player_files(mut sim: ResMut<Sim>) {
    let sim = &mut *sim;
    let saves = std::mem::take(&mut sim.game.save_events);
    let players = std::mem::take(&mut sim.game.player_events);
    let Some(store) = sim.store.clone() else { return };
    let id = sim.game.roster.active_player().id;
    for e in saves {
        let r = match e {
            SaveEvent::Write(s) => store.write_level(id, &s),
            SaveEvent::Delete => store.delete_level(id),
        };
        if let Err(e) = r {
            eprintln!("couldn't update the saved level: {e}");
        }
    }
    for e in players {
        match e {
            PlayerEvent::Deleted(gone) => {
                if let Err(e) = store.delete_player(gone) {
                    eprintln!("couldn't remove player {gone}'s files: {e}");
                }
            }
            PlayerEvent::Switched { from, to } => {
                if sim.game.vt_dirty
                    && let Err(e) =
                        vt_save::save_atomic(&store.vt_file(from), &sim.game.virtual_tank.to_text())
                {
                    eprintln!("couldn't save the virtual tank: {e}");
                }
                sim.game.vt_dirty = false;
                let path = store.vt_file(to);
                sim.game.virtual_tank = vt_save::load(Some(&path), sim.global.next_u31());
                sim.vt_path = Some(path);
            }
        }
    }
}

/// Save the running level now (window closed or focus lost; remaster
/// `_notification`).
fn save_level_now(sim: &Sim) {
    if let (Some(store), Some(save)) = (&sim.store, sim.game.level_save())
        && let Err(e) = store.write_level(sim.game.roster.active_player().id, &save)
    {
        eprintln!("couldn't save the level: {e}");
    }
}

/// The Options dialog's settings (`settings.rs`), where they're saved,
/// and the volume slider being dragged (0 music, 1 sound).
#[derive(Resource)]
struct Prefs {
    s: Settings,
    path: Option<PathBuf>,
    dragging: Option<usize>,
    /// `--difficulty`, which a Remastered toggle doesn't override.
    difficulty_arg: Option<Difficulty>,
}

/// Typing in the Virtual Tank's name fields ("Name Your Fish", Rename):
/// key presses become text inputs for the next tick, in order. Escape
/// cancels (the dialog's Cancel / leaves the edit).
fn vt_keys(
    mut keys: MessageReader<bevy::input::keyboard::KeyboardInput>,
    mut sim: ResMut<Sim>,
    hud: Res<Hud>,
) {
    use bevy::input::ButtonState;
    use bevy::input::keyboard::Key;
    let (typing, mut text) = match &sim.game.screen {
        Screen::Virtual(v) => (v.dialog.as_ref().is_some_and(VtDialog::takes_text), v.text.clone()),
        _ => (false, String::new()),
    };
    for k in keys.read() {
        if !typing || k.state != ButtonState::Pressed {
            continue;
        }
        let input = match &k.logical_key {
            Key::Enter => Some(VtInput::Enter),
            Key::Backspace => Some(VtInput::Backspace),
            Key::Escape => Some(VtInput::DialogCancel),
            _ => None,
        };
        if let Some(i) = input {
            if i == VtInput::Backspace {
                text.pop();
            }
            sim.vt_inputs.push(i);
        } else if let Some(t) = &k.text {
            // The edit box also stops at 170 px of its font (Deluxe
            // `+0xf4`); the sim checks the characters and the count.
            for c in t.chars() {
                let mut next = text.clone();
                next.push(c);
                if hud.0.vt_name_fits(&next) {
                    text = next;
                    sim.vt_inputs.push(VtInput::Char(c));
                }
            }
        }
    }
}

/// F11 toggles borderless fullscreen (the Options checkbox follows).
fn fullscreen(keys: Res<ButtonInput<KeyCode>>, mut prefs: ResMut<Prefs>) {
    if keys.just_pressed(KeyCode::F11) {
        prefs.s.fullscreen ^= true;
    }
}

/// Apply changed settings to the window (fullscreen, system cursor) and
/// the game (Remastered: the rules and difficulty new boards and screens
/// use; a running level keeps its own) and save them. Volumes are read
/// where sounds and songs play. Saving waits for the end of a slider drag.
fn apply_settings(
    prefs: Res<Prefs>,
    mut sim: ResMut<Sim>,
    mut window: Query<(&mut Window, &mut CursorOptions), With<PrimaryWindow>>,
    mut saved: Local<Option<Settings>>,
) {
    let s = prefs.s;
    // A level (or the Virtual Tank) in progress finishes under the rules
    // it started with; the switch lands once it's left.
    let playing = matches!(
        sim.game.screen,
        Screen::Tank(_) | Screen::BonusRound(_) | Screen::Virtual(_)
    );
    if sim.game.rules.remaster != s.remastered && !playing {
        let rules = if s.remastered { Rules::REMASTER } else { Rules::default() };
        sim.game.rules = rules;
        sim.game.difficulty = prefs.difficulty_arg.unwrap_or(Difficulty::for_rules(rules));
    }
    if let Ok((mut w, mut c)) = window.single_mut() {
        let full = !matches!(w.mode, WindowMode::Windowed);
        if full != s.fullscreen {
            w.mode = if s.fullscreen {
                WindowMode::BorderlessFullscreen(bevy::window::MonitorSelection::Current)
            } else {
                WindowMode::Windowed
            };
        }
        if c.visible == s.custom_cursors {
            c.visible = !s.custom_cursors;
        }
    }
    if saved.is_none() {
        *saved = Some(s);
    }
    if prefs.dragging.is_none() && *saved != Some(s) {
        if let Some(p) = prefs.path.as_deref()
            && let Err(e) = s.save_to(p)
        {
            eprintln!("couldn't save settings to {}: {e}", p.display());
        }
        *saved = Some(s);
    }
}

/// How the canvas sits in the window: scale to fit, centred (letterboxed).
fn canvas_fit(layout: &Layout, w: &Window) -> (f32, f32, f32) {
    let (cw, ch) = layout.view().canvas_size();
    let (ww, wh) = (w.width(), w.height());
    let k = (ww / cw as f32).min(wh / ch as f32);
    (k, (ww - cw as f32 * k) / 2.0, (wh - ch as f32 * k) / 2.0)
}

/// Keep the screen sprite scaled to the window.
fn fit(
    layout: Res<Layout>,
    window: Query<&Window, With<PrimaryWindow>>,
    mut sprite: Query<&mut Transform, With<Sprite>>,
) {
    let Ok(w) = window.single() else { return };
    let (k, _, _) = canvas_fit(&layout, w);
    for mut t in &mut sprite {
        t.scale = Vec3::new(k, k, 1.0);
    }
}

const ALL_SOUNDS: &[Sound] = &[
    Sound::BonusCollect,
    Sound::Rattle,
    Sound::SplashBig,
    Sound::Baby,
    Sound::Hatch,
    Sound::Bubbles,
    Sound::Awooga,
    Sound::Roar,
    Sound::Zap,
    Sound::Zzam,
    Sound::Ricochet,
    Sound::Hit,
    Sound::Chomp,
    Sound::Chomp2,
    Sound::Explode,
    Sound::Explosion1,
    Sound::Diamond,
    Sound::DropFood,
    Sound::Slurp,
    Sound::Slurp2,
    Sound::Slurp3,
    Sound::Points,
    Sound::Points2,
    Sound::Points3,
    Sound::Points4,
    Sound::Splash,
    Sound::Splash2,
    Sound::Splash3,
    Sound::Buy,
    Sound::Grow,
    Sound::Die,
    Sound::Buzzer,
    // The final battle (tank 5) and the waves Cyrax summons.
    Sound::EvilLaff,
    Sound::Explosion4,
    Sound::Crowned,
    Sound::Roar2,
    Sound::Roar3,
    Sound::Guffaw,
    Sound::Interfer,
    Sound::Missle,
    Sound::Unleash,
    // The Virtual Tank store's buttons.
    Sound::ButtonClick,
];

#[derive(Resource)]
struct SoundBytes(HashMap<&'static str, Vec<u8>>);

/// Song players mirroring the sim's music state (`insaniquarium_sim::music`):
/// a track restarts by spawning a new player from its order.
#[derive(Resource)]
struct Songs {
    lib: Option<Arc<Openmpt>>,
    bytes: [Option<Arc<[u8]>>; 5],
    players: [Option<(Entity, u32)>; 5],
    restart_whole: bool,
}

/// Uploaded audio, by sound id.
#[derive(Resource, Default)]
struct SoundHandles(HashMap<&'static str, Handle<AudioSource>>);

/// The sheets' cel size and grid (`scene::sheets`).
#[derive(Resource)]
struct Sheets(scene::Sheets);

/// The 640×480 screen texture the CPU compositor draws into, and where to
/// also save each new frame (`--dump-frames DIR`, for checking the window
/// against the compositor).
#[derive(Resource)]
struct ScreenImage(Handle<Image>, Option<PathBuf>);

/// Fonts and the text they've rendered (`scene::Fonts`).
#[derive(Resource)]
struct Hud(Fonts);

/// Mouse position in board pixels and whether the left button is held
/// (button hover/press art).
#[derive(Resource, Default)]
struct Cursor {
    pos: Option<(i32, i32)>,
    down: bool,
    /// The current press began on the hatch screen itself (not a button).
    hatch_press: bool,
}

fn to_bevy(img: &Rgba) -> Image {
    Image::new(
        Extent3d {
            width: img.width,
            height: img.height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        img.as_bytes().to_vec(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD,
    )
}

fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    dump: Res<DumpDir>,
    layout: Res<Layout>,
) {
    commands.spawn(Camera2d);
    let (cw, ch) = layout.view().canvas_size();
    let blank = Rgba::new_transparent(cw, ch);
    let handle = images.add(to_bevy(&blank));
    commands.spawn(Sprite::from_image(handle.clone()));
    commands.insert_resource(ScreenImage(handle, dump.0.clone()));
}

/// Save the Virtual Tank when it changed: at most once a second while in
/// it, at once after leaving it.
fn save_virtual(sim: &mut Sim) {
    sim.vt_save_wait = sim.vt_save_wait.saturating_sub(1);
    let in_tank = matches!(sim.game.screen, Screen::Virtual(_));
    if !sim.game.vt_dirty || (in_tank && sim.vt_save_wait > 0) {
        return;
    }
    sim.game.vt_dirty = false;
    sim.vt_save_wait = 36;
    vt_save::note_last_day(vt_save::last_day_file().as_deref(), vt_save::today());
    if let Some(p) = sim.vt_path.as_deref()
        && let Err(e) = vt_save::save_atomic(p, &sim.game.virtual_tank.to_text())
    {
        eprintln!("couldn't save the virtual tank to {}: {e}", p.display());
    }
}

/// The main menu mermaid's blink and tail flop (`game-selector.md#drawing`):
/// `IMAGE_MERYLBLINK` at (139, 196) and `IMAGE_MERYLTAIL` at (39, 301),
/// each an `anim="once"` restarted when its timer runs out. The original
/// reloads the timers from the app's level stream; here they have their own
/// stream, so menu time doesn't change a level's RNG.
#[derive(Resource)]
struct Mermaid {
    rng: MtRand,
    blink_timer: i32,
    tail_timer: i32,
    /// Ticks since each animation (re)started.
    blink_t: i32,
    tail_t: i32,
}

fn global_seed_for_mermaid() -> u32 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |d| d.subsec_nanos() | 1)
}

impl Mermaid {
    fn new(mut rng: MtRand) -> Self {
        let blink_timer = (rng.next_u31() % 150 + 100) as i32;
        let tail_timer = (rng.next_u31() % 500 + 200) as i32;
        Mermaid {
            rng,
            blink_timer,
            tail_timer,
            blink_t: i32::MAX / 2,
            tail_t: i32::MAX / 2,
        }
    }

    fn update(&mut self) {
        self.blink_t = self.blink_t.saturating_add(1);
        self.tail_t = self.tail_t.saturating_add(1);
        self.blink_timer -= 1;
        if self.blink_timer <= 0 {
            self.blink_t = 0;
            self.blink_timer = if self.rng.next_u31() % 7 == 0 {
                (self.rng.next_u31() % 15 + 15) as i32
            } else {
                (self.rng.next_u31() % 150 + 100) as i32
            };
        }
        self.tail_timer -= 1;
        if self.tail_timer <= 0 {
            self.tail_t = 0;
            self.tail_timer = (self.rng.next_u31() % 500 + 200) as i32;
        }
    }

    fn cels(&self) -> Vec<scene::Cel> {
        use sexy_core::anim::AnimInfo;
        use sexy_core::resources::{Anim, AnimType};
        static BLINK: std::sync::LazyLock<AnimInfo> = std::sync::LazyLock::new(|| {
            let anim = Anim {
                kind: AnimType::Once,
                frame_delay: 1,
                per_frame_delay: vec![3, 2, 3, 1, 1, 1],
                frame_map: vec![0, 1, 2, 1, 0, -1],
                ..Anim::default()
            };
            AnimInfo::compute(&anim, 3)
        });
        static TAIL: std::sync::LazyLock<AnimInfo> = std::sync::LazyLock::new(|| {
            let anim = Anim {
                kind: AnimType::Once,
                frame_delay: 2,
                begin_delay: 3,
                frame_map: vec![7, 6, 5, 4, 3, 2, 1, 0],
                ..Anim::default()
            };
            AnimInfo::compute(&anim, 8)
        });
        let mut out = Vec::new();
        let tail = TAIL.cel(self.tail_t);
        if tail >= 0 {
            out.push(scene::Cel::new("IMAGE_MERYLTAIL", tail, 0, 39, 301, -1.0));
        }
        let blink = BLINK.cel(self.blink_t);
        if blink >= 0 {
            out.push(scene::Cel::new("IMAGE_MERYLBLINK", blink, 0, 139, 196, -1.0));
        }
        out
    }
}

fn step(
    mut sim: ResMut<Sim>,
    mut exit: MessageWriter<AppExit>,
    auto_pets: Res<AutoPets>,
    mut mermaid: ResMut<Mermaid>,
) {
    if matches!(sim.game.screen, Screen::Menu(_)) {
        mermaid.update();
    }
    step_screen(&mut sim, &mut exit, &auto_pets);
    step_view_fx(&mut sim);
    drain_events(&mut sim);
    save_virtual(&mut sim);
}

/// remaster: the in-level view's effects (`view_fx.rs`) take the step's
/// event records, then age one tick. They restart with each level; the
/// pending timers (the win's applause) outlive the tank screen, as the
/// remaster's scene-tree timers outlive its view.
fn step_view_fx(sim: &mut Sim) {
    let sim = &mut *sim;
    sim.view_sounds.clear();
    match &sim.game.screen {
        Screen::Tank(b) if b.rules.remaster => {
            let key = (b.tank, b.level, b.level_ticks);
            if sim
                .fx_level
                .is_none_or(|(t, l, ticks)| (t, l) != (key.0, key.1) || key.2 < ticks)
            {
                sim.fx.restart();
            }
            sim.fx_level = Some(key);
            let over = b.dialog == Some(insaniquarium_sim::board::Dialog::GameOver);
            sim.fx.consume(&b.events, b.level_complete, over);
        }
        _ => {
            if sim.fx_level.take().is_some() {
                sim.fx.restart();
            }
        }
    }
    for cue in sim.fx.advance(view_fx::TICK) {
        if cue == Cue::Applause {
            sim.view_sounds.push(APPLAUSE);
        }
    }
}

/// The win's applause (`SOUND_APPLAUSE`, remaster only).
const APPLAUSE: &str = "SOUND_APPLAUSE";

/// remaster: the remaster's view drains its board's event queue every
/// frame (docs/remaster-port/remaster-rules.md#board-events). We play
/// sounds from `sounds`, so the queue is only emptied here.
fn drain_events(sim: &mut Sim) {
    match &mut sim.game.screen {
        Screen::Tank(b) => b.events.clear(),
        Screen::BonusRound(r) => r.round.events.clear(),
        Screen::Virtual(v) => v.board.events.clear(),
        _ => {}
    }
}

fn step_screen(sim: &mut Sim, exit: &mut MessageWriter<AppExit>, auto_pets: &AutoPets) {
    for i in std::mem::take(&mut sim.options_inputs) {
        sim.game.options_input(i);
    }
    let mut inputs = std::mem::take(&mut sim.pending);
    // Every tick the button stays down, the sim hears where (auto-feed).
    if let Some((x, y)) = sim.held_at {
        inputs.push(Input::Hold { x, y });
    }
    let hatch_inputs = std::mem::take(&mut sim.hatch_inputs);
    sim.hatch_sound = false;
    match sim.game.screen {
        Screen::Tank(_) => sim.game.step_tank(&inputs),
        Screen::Hatch(_) => sim.hatch_sound = sim.game.step_hatch(&hatch_inputs).sound,
        Screen::BonusRound(_) => {
            let clicks = std::mem::take(&mut sim.round_clicks);
            sim.game.step_bonus_round(&clicks);
        }
        Screen::Bonus(_) => {
            let inputs = std::mem::take(&mut sim.bonus_inputs);
            sim.game.step_bonus(&inputs);
        }
        Screen::Pets(_) => {
            let mut inputs = std::mem::take(&mut sim.pet_inputs);
            if auto_pets.0 {
                // `--auto-pets` (dev): take the first three owned pets.
                inputs = (0..24)
                    .filter(|&i| sim.game.profile.pets[i as usize])
                    .take(3)
                    .map(PetInput::Toggle)
                    .chain([PetInput::Continue, PetInput::ConfirmYes])
                    .collect();
            }
            sim.game.step_pets(&inputs);
        }
        Screen::Story(_) => {
            let inputs = std::mem::take(&mut sim.story_inputs);
            sim.game.step_story(&inputs);
        }
        Screen::Notice(_) => {
            let button = sim.notice_button.take();
            let rng = MtRand::new(sim.global.next_u31());
            let global = sim.global.clone();
            sim.game.step_notice(button, rng, global);
        }
        Screen::Ending(_) => {
            let click = std::mem::take(&mut sim.menu_inputs).contains(&MenuInput::Click);
            sim.game.step_ending(click);
        }
        Screen::Virtual(_) => {
            let inputs = std::mem::take(&mut sim.vt_inputs);
            sim.game
                .step_virtual_at(&inputs, vt_save::today(), vt_save::unix_now());
        }
        Screen::Menu(_) | Screen::PreviewEnd | Screen::Title { .. } => {
            let inputs = std::mem::take(&mut sim.menu_inputs);
            match sim.game.step_menu(&inputs) {
                MenuOut::StartAdventure => {
                    let rng = MtRand::new(sim.global.next_u31());
                    let global = sim.global.clone();
                    // The player's level in progress, if any, is offered.
                    let id = sim.game.roster.active_player().id;
                    let save = sim.store.as_ref().and_then(|s| s.read_level(id));
                    sim.game.start_adventure_with_save(save, rng, global);
                }
                MenuOut::StartVirtual => {
                    let rng = MtRand::new(sim.global.next_u31());
                    sim.game
                        .open_virtual_at(rng, vt_save::today(), vt_save::unix_now());
                }
                MenuOut::Quit => {
                    exit.write(AppExit::Success);
                }
                MenuOut::Stay => {}
            }
        }
    }
}

fn play_sounds(
    mut commands: Commands,
    sim: Res<Sim>,
    bytes: Res<SoundBytes>,
    prefs: Res<Prefs>,
    mut handles: Local<SoundHandles>,
    mut audio: ResMut<Assets<AudioSource>>,
) {
    if prefs.s.sound == 0 {
        return;
    }
    let hatch = sim.hatch_sound.then_some(Played {
        sound: Sound::Hatch,
        volume: 1.0,
    });
    let sounds = match &sim.game.screen {
        Screen::BonusRound(r) => &r.round.sounds[..],
        Screen::Virtual(v) => &v.board.sounds[..],
        _ => sim.board().map_or(&[][..], |b| &b.sounds[..]),
    };
    let view = sim.view_sounds.iter().map(|&id| (id, 1.0));
    for (id, volume) in sounds
        .iter()
        .chain(&hatch)
        .map(|p| (p.sound.id(), p.volume))
        .chain(view)
    {
        let h = match handles.0.get(id) {
            Some(h) => h.clone(),
            None => {
                let Some(b) = bytes.0.get(id) else { continue };
                let h = audio.add(AudioSource {
                    bytes: Arc::from(b.clone()),
                });
                handles.0.insert(id, h.clone());
                h
            }
        };
        commands.spawn((
            AudioPlayer::new(h),
            PlaybackSettings::DESPAWN
                .with_volume(Volume::Linear(volume as f32 * prefs.s.sound_volume())),
        ));
    }
}

/// Mirror the sim's music state onto song players: a playing track gets a
/// player started from its order (restarted when the sim restarts it) at
/// the track's volume; a stopped one loses its player.
fn play_music(
    mut commands: Commands,
    sim: Res<Sim>,
    mut songs: ResMut<Songs>,
    prefs: Res<Prefs>,
    mut assets: ResMut<Assets<Song>>,
    mut sinks: Query<&mut AudioSink>,
) {
    let Some(lib) = songs.lib.clone() else { return };
    for (i, t) in sim.game.music.tracks.iter().enumerate() {
        let current = songs.players[i];
        if !t.playing {
            if let Some((e, _)) = songs.players[i].take() {
                commands.entity(e).despawn();
            }
            continue;
        }
        let vol = Volume::Linear(t.volume as f32 * prefs.s.music_volume());
        match current {
            Some((e, start)) if start == t.start => {
                if let Ok(mut sink) = sinks.get_mut(e) {
                    sink.set_volume(vol);
                }
            }
            _ => {
                if let Some((e, _)) = current {
                    commands.entity(e).despawn();
                }
                let Some(song) = songs.bytes[i]
                    .clone()
                    .and_then(|b| Song::new(&lib, b, t.order))
                    .map(|s| s.restart_whole(songs.restart_whole))
                else {
                    continue;
                };
                let e = commands
                    .spawn((
                        AudioPlayer(assets.add(song)),
                        PlaybackSettings::ONCE.with_volume(vol),
                    ))
                    .id();
                songs.players[i] = Some((e, t.start));
            }
        }
    }
}

/// Focus loss pauses the tank ("Game Paused", dialog 0x12); regaining
/// focus doesn't resume it (framework/dialog.md#game-paused-dialog-0x12).
/// It also saves a running level at once, as does closing the window
/// (remaster port, `players.md` §2).
fn focus(
    mut events: MessageReader<WindowFocused>,
    mut close: MessageReader<WindowCloseRequested>,
    mut sim: ResMut<Sim>,
) {
    for e in events.read() {
        if !e.focused {
            save_level_now(&sim);
            if sim.game.options.is_none() {
                sim.pending.push(Input::SetPaused(true));
            }
        }
    }
    if close.read().count() > 0 {
        save_level_now(&sim);
    }
}

/// Typing into the player dialogs' name and amount fields.
fn keys(mut events: MessageReader<KeyboardInput>, mut sim: ResMut<Sim>) {
    let open = matches!(&sim.game.screen, Screen::Menu(m) if m.users.is_some());
    for e in events.read() {
        if !open || e.state != ButtonState::Pressed {
            continue;
        }
        let input = match &e.logical_key {
            Key::Character(c) => {
                for ch in c.chars() {
                    sim.menu_inputs.push(MenuInput::User(UserInput::Char(ch)));
                }
                continue;
            }
            Key::Space => UserInput::Char(' '),
            Key::Backspace => UserInput::Backspace,
            Key::Enter => UserInput::Enter,
            Key::Escape => UserInput::Escape,
            _ => continue,
        };
        sim.menu_inputs.push(MenuInput::User(input));
    }
}

#[allow(clippy::too_many_arguments)] // Bevy system parameters.
fn mouse(
    buttons: Res<ButtonInput<MouseButton>>,
    window: Query<&Window, With<PrimaryWindow>>,
    hud: Res<Hud>,
    menus: Res<Menus>,
    src: Res<Sources>,
    mut cursor: ResMut<Cursor>,
    mut sim: ResMut<Sim>,
    mut prefs: ResMut<Prefs>,
    layout: Res<Layout>,
    story: Res<Story>,
) {
    if !buttons.pressed(MouseButton::Left) {
        prefs.dragging = None;
        // The button is up (wherever it was released): auto-feed stops.
        sim.held_at = None;
        if sim.board().is_some_and(|b| b.feed_hold.is_some()) {
            sim.pending.push(Input::HoldEnd);
        }
    }
    let Ok(w) = window.single() else { return };
    let (k, ox, oy) = canvas_fit(&layout, w);
    let prev_pos = cursor.pos;
    cursor.pos = w
        .cursor_position()
        .map(|p| layout.view().to_game((p.x - ox) / k, (p.y - oy) / k));
    cursor.down = buttons.pressed(MouseButton::Left);
    let Some((x, y)) = cursor.pos else { return };
    let released = buttons.just_released(MouseButton::Left);
    let pressed = buttons.just_pressed(MouseButton::Left);
    let on =
        |(rx, ry, rw, rh): menus::Rect| (rx..rx + rw).contains(&x) && (ry..ry + rh).contains(&y);
    if let Some(o) = sim.game.options {
        // Options (`options-dialog.md#dialog`): sliders follow a press on
        // their track and the drag after it; checkboxes flip on press;
        // buttons act on release.
        if matches!(o, Options::Open | Options::FromMenu) {
            let thumb_w = src.0.get("IMAGE_SLIDERTHUMB").map_or(0, |t| t.width as i32);
            let Prefs { s, dragging, .. } = &mut *prefs;
            s.pointer(dragging, (x, y), pressed, thumb_w);
        }
        if released {
            let input = match o {
                Options::Open | Options::FromMenu => {
                    let [_help, back, ok] =
                        menus::options_screen_rects(matches!(o, Options::FromMenu));
                    if back.is_some_and(on) {
                        Some(OptionsInput::BackToMainMenu)
                    } else if ok.is_some_and(on) {
                        Some(OptionsInput::Ok)
                    } else {
                        None
                    }
                }
                // SAVE YOUR GAME? (remaster): Save / Don't save / Cancel.
                Options::LeaveConfirm => menus
                    .0
                    .three_button_screen_rects(&src.0, menus::SAVE_BODY)
                    .and_then(|r| r.iter().position(|&r| on(r)))
                    .map(|k| {
                        [OptionsInput::Leave, OptionsInput::DontSave, OptionsInput::Cancel][k]
                    }),
            };
            sim.options_inputs.extend(input);
        }
        return;
    }
    // Buttons act on release over them (ButtonWidget).
    match &sim.game.screen {
        Screen::Menu(m) => {
            if let Some(d) = &m.users {
                // Player dialogs: rows take presses, buttons releases.
                let input = match menus::users_show(d, &sim.game.roster) {
                    menus::UsersShow::Panel(v) => {
                        let row = menus::users_row_at(&v, (x, y)).filter(|_| pressed);
                        let button = users_buttons(&v)
                            .iter()
                            .position(|&r| on(r))
                            .filter(|_| released);
                        row.map(UserInput::Row).or(button.map(UserInput::Button))
                    }
                    menus::UsersShow::Simple { body, labels, .. } => menus
                        .0
                        .vt_dialog_rects(&src.0, &body, labels.len())
                        .iter()
                        .position(|&r| on(r))
                        .filter(|_| released)
                        .map(UserInput::Button),
                };
                sim.menu_inputs.extend(input.map(MenuInput::User));
                return;
            }
            if m.continue_offer.is_some() {
                if released {
                    let k = menus
                        .0
                        .three_button_screen_rects(&src.0, menus::CONTINUE_BODY)
                        .and_then(|r| r.iter().position(|&r| on(r)));
                    sim.menu_inputs.extend(k.map(MenuInput::Continue));
                }
                return;
            }
            if let Some(d) = m.store {
                // BONUS PET STORE: Buy / Close, or Close.
                if released {
                    let (_, body, labels) = menus::store_text(d, &sim.game.profile);
                    let k = menus
                        .0
                        .vt_dialog_rects(&src.0, &body, labels.len())
                        .iter()
                        .position(|&r| on(r));
                    let input = match (labels.len(), k) {
                        (2, Some(0)) => Some(MenuInput::StoreBuy),
                        (_, Some(_)) => Some(MenuInput::StoreClose),
                        _ => None,
                    };
                    sim.menu_inputs.extend(input);
                }
                return;
            }
            if released && !m.quit_confirm && on(menus::SWITCH_USER_RECT) {
                sim.menu_inputs.push(MenuInput::SwitchUser);
                return;
            }
            if released {
                let input = if m.quit_confirm {
                    menus
                        .0
                        .two_button_screen_rects(&src.0, menus::QUIT_BODY)
                        .and_then(|[yes, no]| {
                            if on(yes) {
                                Some(MenuInput::QuitYes)
                            } else if on(no) {
                                Some(MenuInput::QuitNo)
                            } else {
                                None
                            }
                        })
                } else {
                    menus::menu_button_at(sim.game.rules.remaster, (x, y)).map(MenuInput::Press)
                };
                sim.menu_inputs.extend(input);
            }
            return;
        }
        Screen::Virtual(v) => {
            use scene::vt_scene as vt;
            let tank = &sim.game.virtual_tank;
            let mut inputs = Vec::new();
            let mut options = false;
            let mut slot_press = None;
            if let Some(d) = &v.dialog {
                // Dialog buttons act on release (`dialog.md`).
                if released {
                    let (_, buttons) = vt::dialog_frame(d);
                    match buttons.iter().position(|&(_, r)| on(r)) {
                        Some(0) => inputs.push(VtInput::DialogOk),
                        Some(_) => inputs.push(VtInput::DialogCancel),
                        None => {}
                    }
                }
            } else {
                match v.view {
                    VtView::Store => {
                        // Every mouse move in the store (Deluxe: the buttons'
                        // enter/leave and the store's MouseMove, which speeds
                        // up the thank-you).
                        if prev_pos != cursor.pos {
                            inputs.push(VtInput::StoreHover(vt::store_slot_at(x, y)));
                        }
                    }
                    VtView::Pets => {
                        let h = vt::pet_at(x, y).filter(|&id| v.owns_pet(id));
                        if h != v.pet_hover {
                            inputs.push(VtInput::PetHover(h));
                        }
                    }
                    VtView::Setup => {
                        let h = vt::setup_spot_at(x, y);
                        if h != v.setup_hover {
                            inputs.push(VtInput::SetupHover(h));
                        }
                    }
                    VtView::Fish => {
                        // Entering / leaving Sell runs the price panel's
                        // cross-fade.
                        let over = on(vt::FISH_SELL) && v.selected_fish().is_some();
                        if over != v.sell_hover {
                            inputs.push(VtInput::FishSellHover(over));
                        }
                    }
                    VtView::Tank => {}
                }
                let button = vt::button_at(v, tank, x, y);
                match v.view {
                    // The tank (`Board::MouseDown`): the board's Menu opens
                    // Options on release; the top bar acts on the press
                    // (`0x54a370`); the food strip's cells and CLOSE act on
                    // release and the strip takes every press; anywhere
                    // else is the tank's (pickups, then a free pellet).
                    VtView::Tank => {
                        let on_strip = v.feed_bar && on(vt::FEED_STRIP);
                        if on(insaniquarium_app::vt_layout::MENU_BOX) {
                            options = released;
                        } else if let Some(b) = vt::bay_at(x, y) {
                            if pressed && v.bar_enabled(b, tank) {
                                inputs.push(VtInput::Bar(b));
                            }
                        } else if on_strip {
                            if released
                                && let Some(b) =
                                    button.filter(|b| matches!(b, VtInput::Feed(_) | VtInput::FeedClose))
                            {
                                inputs.push(b);
                            }
                        } else if pressed && y >= 68 {
                            inputs.push(VtInput::Click { x, y });
                        }
                    }
                    // The store is vti-store's: buttons on release.
                    VtView::Store => {
                        if released && let Some(b) = button {
                            inputs.push(b);
                        }
                    }
                    // The sub-screens' buttons click on the press
                    // (`ButtonPress`) and act on release (`ButtonDepress`);
                    // a checkbox acts on the press; a second press on a
                    // Fish Setup slot is a double-click: Hide/Show.
                    VtView::Fish | VtView::Pets | VtView::Setup => match button {
                        Some(VtInput::SetupCheck(i)) => {
                            if pressed {
                                inputs.push(VtInput::SetupCheck(i));
                            }
                        }
                        // A bubble clicks itself (the pet screen's toggle).
                        Some(b @ VtInput::PetToggle(_)) => {
                            if released {
                                inputs.push(b);
                            }
                        }
                        Some(b) => {
                            if pressed {
                                inputs.push(VtInput::ButtonDown);
                                if let VtInput::FishSelect(i) = b {
                                    slot_press = Some(i);
                                }
                            }
                            if released {
                                inputs.push(b);
                            }
                        }
                        None => {}
                    },
                }
            }
            if let Some(i) = slot_press {
                let now = std::time::Instant::now();
                let double = sim.vt_press.is_some_and(|(t, j)| {
                    j == i && now.duration_since(t) < std::time::Duration::from_millis(500)
                });
                if double {
                    inputs.push(VtInput::FishHide);
                    sim.vt_press = None;
                } else {
                    sim.vt_press = Some((now, i));
                }
            }
            if options {
                sim.options_inputs.push(OptionsInput::Open);
            }
            sim.vt_inputs.extend(inputs);
            return;
        }
        Screen::Notice(n) => {
            if released {
                let (_, body, labels) = menus::notice_text(*n);
                sim.notice_button = menus
                    .0
                    .vt_dialog_rects(&src.0, &body, labels.len())
                    .iter()
                    .position(|&r| on(r));
            }
            return;
        }
        Screen::Story(s) => {
            // Its buttons act on a left press (remaster `_gui_input`).
            if pressed {
                let input = match story.0.button_at(s, (x, y)) {
                    Some(0) => Some(StoryInput::Close),
                    Some(1) => Some(StoryInput::Back),
                    Some(_) => Some(StoryInput::Next),
                    None => None,
                };
                sim.story_inputs.extend(input);
            }
            return;
        }
        Screen::PreviewEnd | Screen::Title { .. } | Screen::Ending(_) => {
            if released {
                let (px, py, pw, ph) = insaniquarium_sim::game::TITLE_PLAY_RECT;
                let on_play = (px..px + pw).contains(&x) && (py..py + ph).contains(&y);
                if on_play || matches!(sim.game.screen, Screen::PreviewEnd | Screen::Ending(_)) {
                    sim.menu_inputs.push(MenuInput::Click);
                }
            }
            return;
        }
        _ => {}
    }
    // Hold-to-auto-feed: the sim decides when a held button drops food;
    // the app reports where it is held and when it goes up.
    sim.held_at = (sim.board().is_some() && cursor.down).then_some((x, y));
    // remaster: the view passes the pointer to the running tank (`mouse_move`).
    if sim.game.options.is_none()
        && sim
            .board()
            .is_some_and(|b| b.rules.remaster && view_fx::takes_input(b))
    {
        sim.fx.mouse = (x, y);
    }
    if let Some(b) = sim.board()
        && b.focus_paused
        && b.dialog.is_none()
    {
        // Only Resume Game closes it, on release.
        if released
            && menus
                .0
                .one_button_screen_rect(&src.0, menus::PAUSED_BODY)
                .is_some_and(on)
        {
            sim.pending.push(Input::DismissDialog);
        }
        return;
    }
    if let Some(b) = sim.board()
        && b.dialog.is_none()
        && b.pet_dialog.is_none()
        && on(menus::TANK_MENU_BUTTON)
    {
        // The Menu button takes the press; it opens Options on release.
        if released {
            sim.options_inputs.push(OptionsInput::Open);
        }
        return;
    }
    if let Screen::Pets(p) = &sim.game.screen {
        // Pet screen (`pet-screen.md#input`): enter/leave as the mouse
        // moves between bubbles, clicks act on release, the confirm
        // dialog's Yes/No take any click on their halves.
        let confirm = p.screen.confirm_open;
        let (continue_rect, menu_rect) = (p.screen.continue_rect(), p.screen.menu_rect());
        let under = pet_screen::bubble_at_rules(x, y, p.screen.remaster).filter(|_| !confirm);
        let released = buttons.just_released(MouseButton::Left);
        let inside = |(bx, by, bw, bh): (i32, i32, i32, i32)| {
            (bx..bx + bw).contains(&x) && (by..by + bh).contains(&y)
        };
        let mut inputs = Vec::new();
        if under != sim.pet_hover {
            if let Some(old) = sim.pet_hover {
                inputs.push(PetInput::Leave(old));
            }
            if let Some(new) = under {
                inputs.push(PetInput::Enter(new));
            }
            sim.pet_hover = under;
        }
        if released {
            if confirm {
                // "Select More Pets?" Yes / No, as laid out by the renderer.
                if let Some([yes, no]) = hud.0.pets_confirm_buttons() {
                    if inside(yes) {
                        inputs.push(PetInput::ConfirmYes);
                    } else if inside(no) {
                        inputs.push(PetInput::ConfirmNo);
                    }
                }
            } else if let Some(id) = under {
                inputs.push(PetInput::Toggle(id));
            } else if inside(continue_rect) {
                inputs.push(PetInput::Continue);
            } else if inside(menu_rect) {
                inputs.push(PetInput::Menu);
            }
        }
        sim.pet_inputs.extend(inputs);
        return;
    }
    if let Screen::BonusRound(_) = &sim.game.screen {
        if buttons.just_pressed(MouseButton::Left) {
            sim.round_clicks.push((x, y));
        }
        return;
    }
    if let Screen::Bonus(b) = &sim.game.screen
        && b.screen.remaster
    {
        // remaster: C50 the bonus results screen: the price pill opens a
        // dialog; Continue (no Menu button).
        let s = &b.screen;
        let on = |r: (i32, i32, i32, i32)| screen_layout::inside(r, (x, y));
        let input = if !released {
            None
        } else if let Some((_, body, labels)) = screen_layout::bonus_dialog(s) {
            let k = menus
                .0
                .vt_dialog_rects(&src.0, &body, labels.len())
                .iter()
                .position(|&r| on(r));
            match (labels.len(), k) {
                (1, Some(_)) => Some(BonusInput::DialogOk),
                (_, Some(0)) => Some(BonusInput::Yes),
                (_, Some(_)) => Some(BonusInput::No),
                _ => None,
            }
        } else {
            screen_layout::bonus_buttons(s)
                .into_iter()
                .find(|&r| on(r))
                .map(|r| {
                    if r == screen_layout::BONUS_BUY_RECT {
                        BonusInput::AskBuy
                    } else {
                        BonusInput::Continue
                    }
                })
        };
        sim.bonus_inputs.extend(input);
        return;
    }
    if let Screen::Bonus(b) = &sim.game.screen {
        // Copy the fields we need before mutably borrowing sim.
        let purchased = b.screen.purchased;
        let has_offer = b.screen.price > 0;
        let inside = |(bx, by, bw, bh): (i32, i32, i32, i32)| {
            (bx..bx + bw).contains(&x) && (by..by + bh).contains(&y)
        };
        // Bonus screen (`bonus-screen.md`): buttons act on release.
        let mut inputs = Vec::new();
        if buttons.pressed(MouseButton::Left) {
            inputs.push(BonusInput::Held);
        }
        if released {
            if inside(scene::BONUS_CONTINUE) {
                inputs.push(BonusInput::Continue);
            } else if inside(scene::BONUS_MENU) {
                inputs.push(BonusInput::Menu);
            } else if inside(scene::BONUS_BUY) && !purchased && has_offer {
                inputs.push(BonusInput::Buy);
            }
        }
        sim.bonus_inputs.extend(inputs);
        return;
    }
    let Some(board) = sim.board() else {
        // Hatch screen: holding the button down on the screen skips the
        // egg; the Continue button acts on release (`hatch-screen.md#6`).
        // A widget is "down" only for a press that began on it: the press
        // that bought the last egg piece (still held as the screen opens)
        // doesn't skip anything.
        let (bx, by, bw, bh) = HATCH_CONTINUE;
        let on_button = (bx..bx + bw).contains(&x) && (by..by + bh).contains(&y);
        if buttons.just_pressed(MouseButton::Left) {
            cursor.hatch_press = !on_button;
        } else if !buttons.pressed(MouseButton::Left) {
            cursor.hatch_press = false;
        }
        if on_button && buttons.just_released(MouseButton::Left) {
            sim.hatch_inputs.push(HatchInput::Continue);
        } else if cursor.hatch_press {
            sim.hatch_inputs.push(HatchInput::Held);
        }
        return;
    };
    if board.pet_dialog.is_some() {
        // PRESTO CHANGE-O: it takes every press and release
        // (pet-presto.md#the-petdialog-0x005355c0).
        if buttons.just_pressed(MouseButton::Left) || buttons.just_pressed(MouseButton::Right) {
            sim.pending.push(Input::Click { x, y });
        }
        if buttons.just_released(MouseButton::Left) || buttons.just_released(MouseButton::Right) {
            sim.pending.push(Input::Release { x, y });
        }
        return;
    }
    if board.dialog.is_some() {
        // Only the dialog's button closes it, on release (`dialog.md`).
        // Before its image exists, any click does.
        let on_button = hud.0.dialog_button().is_none_or(|(bx, by, bw, bh)| {
            (bx..bx + bw).contains(&x) && (by..by + bh).contains(&y)
        });
        if buttons.just_released(MouseButton::Left) && on_button {
            sim.pending.push(Input::DismissDialog);
        }
        return;
    }
    if buttons.just_pressed(MouseButton::Left) {
        sim.pending.push(Input::Click { x, y });
    }
    if buttons.just_pressed(MouseButton::Right) {
        sim.pending.push(Input::RightClick { x, y });
    }
}

fn title(sim: Res<Sim>, mut window: Query<&mut Window, With<PrimaryWindow>>) {
    let Ok(mut w) = window.single_mut() else {
        return;
    };
    let t = match sim.board() {
        Some(b) => format!("OpenInsaniquarium — tank {}-{}", b.tank, b.level),
        None => "OpenInsaniquarium".into(),
    };
    if w.title != t {
        w.title = t;
    }
}

/// Composite the frame on the CPU (`render.rs`, the same compositor the
/// frame-diff harness checks against the original's screenshots) into the
/// screen texture. Redrawn only when the frame changes.
/// The menus layers over the scene for the current state
/// (`menus.rs`): the main menu, Options / Leave Game?, Game Paused, the
/// tank's Menu button hover.
fn menu_layers(
    sim: &Sim,
    cursor: &Cursor,
    settings: &Settings,
    menus: &mut MenuArt,
    img: &GameImages,
) -> Vec<scene::Text> {
    let c = cursor.pos;
    let hot2 = |rects: Option<[menus::Rect; 2]>| {
        rects.and_then(|r| {
            (0..2).find_map(|k| match Btn::of(r[k], c, cursor.down) {
                Btn::Up => None,
                b => Some((k, b)),
            })
        })
    };
    let mut layers = Vec::new();
    match &sim.game.screen {
        Screen::Menu(m) => {
            let hot = if m.quit_confirm {
                None
            } else {
                c.and_then(menus::menu_widget_at).map(|w| {
                    let r = menus::MENU_WIDGETS.iter().find(|x| x.0 == w).unwrap().1;
                    (w, Btn::of(r, c, cursor.down))
                })
            };
            let dialog = m.users.is_some() || m.continue_offer.is_some() || m.store.is_some();
            let hot = hot.filter(|_| sim.game.options.is_none() && !dialog);
            layers.push(Layer::Menu {
                hot,
                shells: sim.game.profile.shells,
            });
            // The welcome sits in the bubble when no mode's hint does.
            let hint = matches!(
                hot,
                Some((
                    menus::MenuWidget::Adventure
                        | menus::MenuWidget::TimeTrial
                        | menus::MenuWidget::Challenge
                        | menus::MenuWidget::VirtualTank,
                    _
                ))
            );
            if !hint {
                let free = sim.game.options.is_none() && !dialog && !m.quit_confirm;
                layers.push(Layer::Welcome {
                    name: sim.game.roster.active_name().to_string(),
                    link: if free {
                        Btn::of(menus::SWITCH_USER_RECT, c, cursor.down)
                    } else {
                        Btn::Up
                    },
                });
            }
            if let Some(d) = &m.users {
                layers.push(match menus::users_show(d, &sim.game.roster) {
                    menus::UsersShow::Panel(mut v) => {
                        v.hot = users_buttons(&v).iter().enumerate().find_map(|(k, &r)| {
                            match Btn::of(r, c, cursor.down) {
                                Btn::Up => None,
                                b => Some((k, b)),
                            }
                        });
                        Layer::Users(v)
                    }
                    menus::UsersShow::Simple {
                        header,
                        body,
                        labels,
                    } => {
                        let rects = menus.vt_dialog_rects(img, &body, labels.len());
                        let hot = rects.iter().enumerate().find_map(|(k, &r)| {
                            match Btn::of(r, c, cursor.down) {
                                Btn::Up => None,
                                b => Some((k, b)),
                            }
                        });
                        Layer::VtDialog {
                            header,
                            body,
                            labels,
                            hot,
                            frame: None,
                        }
                    }
                });
            }
            if m.continue_offer.is_some() {
                let r = menus.three_button_screen_rects(img, menus::CONTINUE_BODY);
                layers.push(three_layer(
                    menus::CONTINUE_HEADER,
                    menus::CONTINUE_BODY,
                    menus::CONTINUE_LABELS,
                    r,
                    c,
                    cursor.down,
                ));
            }
            if let Some(d) = m.store {
                let (header, body, labels) = menus::store_text(d, &sim.game.profile);
                layers.push(dialog_layer(menus, img, header, body, labels, cursor));
            }
            if sim.game.options == Some(Options::FromMenu) {
                layers.push(options_layer(cursor, settings, true));
            }
            if m.quit_confirm {
                let r = menus.two_button_screen_rects(img, menus::QUIT_BODY);
                layers.push(Layer::QuitConfirm { hot: hot2(r) });
            }
        }
        Screen::PreviewEnd => layers.push(Layer::PreviewEnd),
        Screen::Bonus(b) => {
            if let Some((header, body, labels)) = screen_layout::bonus_dialog(&b.screen) {
                let labels = labels.into_iter().map(str::to_string).collect();
                layers.push(dialog_layer(menus, img, header, body, labels, cursor));
            }
        }
        Screen::Notice(n) => {
            let (header, body, labels) = menus::notice_text(*n);
            layers.push(dialog_layer(menus, img, header, body, labels, cursor));
        }
        Screen::Virtual(v) => {
            // The board's Menu (the TROPHYBAR's plate) and the Options
            // dialog it opens over the tank.
            match sim.game.options {
                Some(Options::Open | Options::FromMenu) => {
                    layers.push(options_layer(cursor, settings, false));
                }
                Some(Options::LeaveConfirm) => {}
                None if v.dialog.is_none() && v.view == VtView::Tank => {
                    let s = Btn::of(menus::TANK_MENU_BUTTON, c, cursor.down);
                    if s != Btn::Up {
                        layers.push(Layer::TankMenuButton(s));
                    }
                }
                None => {}
            }
            if let Some(d) = &v.dialog {
                let (header, body, labels) =
                    scene::vt_scene::dialog_text(d, v, &sim.game.virtual_tank, &sim.vt_texts);
                let (panel, buttons) = scene::vt_scene::dialog_frame(d);
                let rects: Vec<menus::Rect> = buttons.iter().map(|&(_, r)| r).collect();
                let hot = rects.iter().enumerate().find_map(|(k, &r)| {
                    match Btn::of(r, c, cursor.down) {
                        Btn::Up => None,
                        b => Some((k, b)),
                    }
                });
                layers.push(Layer::VtDialog {
                    header,
                    body,
                    labels,
                    hot,
                    frame: Some((panel, rects)),
                });
            }
        }
        Screen::Tank(b) => match sim.game.options {
            Some(Options::Open | Options::FromMenu) => {
                layers.push(options_layer(cursor, settings, false));
            }
            Some(Options::LeaveConfirm) => {
                layers.push(Layer::Options {
                    hot: None,
                    view: settings.view(false),
                });
                let r = menus.three_button_screen_rects(img, menus::SAVE_BODY);
                layers.push(three_layer(
                    menus::SAVE_HEADER,
                    menus::SAVE_BODY,
                    menus::SAVE_LABELS,
                    r,
                    c,
                    cursor.down,
                ));
            }
            None if b.focus_paused && b.dialog.is_none() => {
                let r = menus.one_button_screen_rect(img, menus::PAUSED_BODY);
                layers.push(Layer::Paused(
                    r.map_or(Btn::Up, |r| Btn::of(r, c, cursor.down)),
                ));
            }
            None if b.dialog.is_none() && b.pet_dialog.is_none() => {
                let s = Btn::of(menus::TANK_MENU_BUTTON, c, cursor.down);
                if s != Btn::Up {
                    layers.push(Layer::TankMenuButton(s));
                }
            }
            None => {}
        },
        _ => {}
    }
    layers
        .iter()
        .enumerate()
        .filter_map(|(i, l)| {
            let (image, (x, y)) = menus.layer(img, l)?;
            Some(scene::Text {
                image,
                x: x as f32,
                y: y as f32,
                z: 100.0 + i as f32,
                colour: [255; 3],
            })
        })
        .collect()
}

/// A dialog with N buttons laid out as the Virtual Tank's, its hovered button.
fn dialog_layer(
    menus: &MenuArt,
    img: &GameImages,
    header: String,
    body: String,
    labels: Vec<String>,
    cursor: &Cursor,
) -> Layer {
    let rects = menus.vt_dialog_rects(img, &body, labels.len());
    let hot = rects
        .iter()
        .enumerate()
        .find_map(|(k, &r)| match Btn::of(r, cursor.pos, cursor.down) {
            Btn::Up => None,
            b => Some((k, b)),
        });
    Layer::VtDialog {
        header,
        body,
        labels,
        hot,
        frame: None,
    }
}

/// The story screen (`story.rs`).
fn story_layers(
    game: &Game,
    cursor: &Cursor,
    story: &mut StoryArt,
    img: &GameImages,
) -> Vec<scene::Text> {
    let text = |image: Rgba, (x, y): (i32, i32), z: f32| scene::Text {
        image: Arc::new(image),
        x: x as f32,
        y: y as f32,
        z,
        colour: [255; 3],
    };
    match &game.screen {
        Screen::Story(s) => {
            let hover = cursor.pos.and_then(|p| story.button_at(s, p));
            vec![text(story.render(s, img, hover), (0, 0), 0.0)]
        }
        _ => Vec::new(),
    }
}

/// A player dialog's button rects.
fn users_buttons(v: &menus::UsersView) -> Vec<menus::Rect> {
    menus::users_layout(v.kind).buttons.iter().map(|b| b.0).collect()
}

/// A three-button dialog layer with its hovered button.
fn three_layer(
    header: &str,
    body: &str,
    labels: [&str; 3],
    rects: Option<[menus::Rect; 3]>,
    c: Option<(i32, i32)>,
    down: bool,
) -> Layer {
    let hot = rects.and_then(|r| {
        (0..3).find_map(|k| match Btn::of(r[k], c, down) {
            Btn::Up => None,
            b => Some((k, b)),
        })
    });
    Layer::ThreeButton {
        header: header.into(),
        body: body.into(),
        labels: labels.map(String::from),
        hot,
    }
}

/// The Options dialog layer with its hovered button and the settings.
fn options_layer(cursor: &Cursor, settings: &Settings, from_menu: bool) -> Layer {
    let r = menus::options_screen_rects(from_menu);
    let hot = (0..3).find_map(|k| match Btn::of(r[k]?, cursor.pos, cursor.down) {
        Btn::Up => None,
        s => Some((k, s)),
    });
    Layer::Options {
        hot,
        view: settings.view(from_menu),
    }
}

#[allow(clippy::too_many_arguments)] // Bevy system parameters.
fn draw(
    sim: Res<Sim>,
    src: Res<Sources>,
    sheets: Res<Sheets>,
    mut hud: ResMut<Hud>,
    mut menus: ResMut<Menus>,
    cursor: Res<Cursor>,
    prefs: Res<Prefs>,
    layout: Res<Layout>,
    screen: Res<ScreenImage>,
    mut images: ResMut<Assets<Image>>,
    mut last: Local<Option<Vec<u8>>>,
    mermaid: Res<Mermaid>,
    mut story: ResMut<Story>,
) {
    let mut frame = scene::frame(&sim.game, Some(&sim.fx), cursor.pos, cursor.down, &mut hud.0, &src.0);
    if matches!(sim.game.screen, Screen::Menu(_)) {
        frame.cels.extend(mermaid.cels());
    }
    frame
        .texts
        .extend(story_layers(&sim.game, &cursor, &mut story.0, &src.0));
    frame
        .texts
        .extend(menu_layers(&sim, &cursor, &prefs.s, &mut menus.0, &src.0));
    if prefs.s.custom_cursors {
        frame
            .texts
            .extend(cursor.pos.and_then(|p| menus::custom_cursor(&src.0, p)));
    }
    if let Some(id) = margin_backdrop(&sim.game)
        && (layout.extra > 0 || (menus.0.backdrop_below && id == "IMAGE_SELECTORSCREEN"))
    {
        frame.cels.push(scene::Cel::new(id, 0, 0, 0, 0, f32::MIN));
    }
    let rgba = render_view(&frame, &sheets.0, &layout.view());
    let bytes = rgba.as_bytes();
    if last.as_deref() == Some(bytes) {
        return;
    }
    if let Some(mut img) = images.get_mut(&screen.0)
        && let Some(data) = img.data.as_mut()
    {
        data.copy_from_slice(bytes);
    }
    if let Some(dir) = &screen.1 {
        let tick = match &sim.game.screen {
            Screen::Virtual(v) => v.ticks,
            _ => sim.board().map_or(0, |b| b.tick),
        };
        let _ = insaniquarium_app::framediff::save_png(&rgba, &dir.join(format!("{tick:08}.png")));
    }
    *last = Some(bytes.to_vec());
}
