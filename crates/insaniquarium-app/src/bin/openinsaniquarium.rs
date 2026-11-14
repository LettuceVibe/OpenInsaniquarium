//! OpenInsaniquarium: the game. Starts at the main menu; Adventure runs
//! `insaniquarium-sim` at the original's 28 ms tick and draws its state
//! (progress is saved in `<config dir>/openinsaniquarium/profile.txt`).
//!
//! Usage: `cargo run --bin openinsaniquarium -- --data <install> [--level N] [--seed N] [--no-music] [--finish]`
//! `[--hd-pack <dir>] [--wide] [--music original|remaster]` (HD art pack, `hd.rs`;
//! 16:9 widescreen margins; how songs loop).
//! Either can also come from `INSANIQUARIUM_HD_PACK` / `INSANIQUARIUM_WIDE=1`. F11: fullscreen.
//! The Options dialog's settings persist in `<config dir>/openinsaniquarium/settings.txt`,
//! the Virtual Tank in `virtual-tank.txt` beside it (`vt_save.rs`).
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
use insaniquarium_app::save;
use insaniquarium_app::scene::{self, Fonts, HATCH_CONTINUE};
use insaniquarium_app::settings::Settings;
use insaniquarium_app::vt_save;
use insaniquarium_app::song::Song;
use insaniquarium_sim::Board;
use insaniquarium_sim::board::Input;
use insaniquarium_sim::bonus::BonusInput;
use insaniquarium_sim::game::{
    Game, HatchInput, MenuButton, MenuInput, MenuOut, Options, OptionsInput, Screen,
};
use insaniquarium_sim::pet_screen::{self, PetInput};
use insaniquarium_sim::profile::Profile;
use insaniquarium_sim::shop::Slot;
use insaniquarium_sim::sound::{Played, Sound};
use insaniquarium_sim::virtual_screen::{VtInput, VtView};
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
    let layout = Layout {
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
    let (canvas_w, canvas_h) = layout.view().canvas_size();
    // Window: the canvas at up to 2× the game's size, shrunk for HD scales above 2.
    let win_k = 2.0_f32.min(layout.scale as f32).max(1.0) / layout.scale as f32;
    let sounds: HashMap<&'static str, Vec<u8>> = ALL_SOUNDS
        .iter()
        .filter_map(|s| Some((s.id(), load_sound_bytes(&data, &manifest, s.id())?)))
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
    // Without a dev flag, progress loads from (and saves to) `save::file()`.
    let dev_start = arg("--level").is_some()
        || arg("--start").is_some()
        || args.iter().any(|a| a == "--finish" || a == "--no-save");
    let save_path = if dev_start { None } else { save::file() };
    let level: i32 = arg("--level").and_then(|s| s.parse().ok()).unwrap_or(1);
    let mut profile = save_path
        .as_deref()
        .and_then(save::load_from)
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
    // The main menu first; `--level N` / `--finish` (dev) go straight in.
    let direct =
        arg("--level").is_some() || start.is_some() || args.iter().any(|a| a == "--finish");
    let mut game = if direct {
        Game::new(profile, app_rng, global.clone())
    } else {
        if args.iter().any(|a| a == "--menu") {
            // Dev: skip the title screen.
            Game::menu(profile)
        } else {
            Game::title(profile)
        }
    };
    if args.iter().any(|a| a == "--finish") {
        // Dev shortcut: the last egg piece is up and affordable (buy it to
        // reach the hatch screen).
        if let Screen::Tank(b) = &mut game.screen {
            b.money = 10_000;
            b.egg_count = 3;
            b.shop.reveal(Slot::EggPiece, false);
        }
    }

    // The Virtual Tank. Its shells are the profile's, saved by `autosave`.
    if let Some(n) = arg("--shells").and_then(|s| s.parse().ok()) {
        game.profile.shells = n;
    }
    let vt_path = vt_save::file();
    game.virtual_tank = vt_save::load(vt_path.as_deref(), global.next_u31());
    if args.iter().any(|a| a == "--virtual") {
        let rng = MtRand::new(global.next_u31());
        game.open_virtual(rng, vt_save::today());
    }

    let settings_path = Settings::file();
    let settings = settings_path
        .as_deref()
        .map(Settings::load_from)
        .unwrap_or_default();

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
            vt_path,
            vt_save_wait: 0,
            global,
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
        })
        .insert_resource(SaveFile(save_path))
        .insert_resource(SoundBytes(sounds))
        .insert_resource(songs)
        .insert_resource(Hud(Fonts::load(&data)))
        .add_systems(Startup, setup)
        .add_systems(Update, (focus, fullscreen, fit, mouse, apply_settings, draw, title).chain())
        .add_systems(FixedUpdate, (step, autosave, play_sounds, play_music).chain())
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
    /// `virtual-tank.txt`, and ticks until the next save is allowed (saves
    /// are throttled to one a second while in the tank).
    vt_path: Option<PathBuf>,
    vt_save_wait: u32,
    /// The app's global stream; Adventure from the menu seeds a level's
    /// streams from it (the sim never reads the clock).
    global: MtRand,
}

#[derive(Resource)]
struct Menus(MenuArt);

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
        // The ending crawl's blue fills the 640×480 frame only.
        Screen::Ending(_) => None,
        Screen::Virtual(_) => Some(
            scene::vt_scene::vt_backdrop_images(game.virtual_tank.selected_backdrop).0,
        ),
        _ => Some(scene::backdrop_images(game.profile.tank).0),
    }
}

/// Where Adventure progress is saved (`None`: dev starts don't touch it).
#[derive(Resource)]
struct SaveFile(Option<PathBuf>);

/// Save the profile whenever it changes (a level won, a bonus bought,
/// pets chosen), so leaving or quitting at any point keeps progress.
fn autosave(sim: Res<Sim>, file: Res<SaveFile>, mut saved: Local<Option<Profile>>) {
    let Some(path) = file.0.as_deref() else { return };
    let p = &sim.game.profile;
    match saved.as_ref() {
        None => *saved = Some(p.clone()),
        Some(s) if s == p => {}
        Some(_) => {
            if let Err(e) = save::save_to(p, path) {
                eprintln!("couldn't save progress to {}: {e}", path.display());
            }
            *saved = Some(p.clone());
        }
    }
}

/// The Options dialog's settings (`settings.rs`), where they're saved,
/// and the volume slider being dragged (0 music, 1 sound).
#[derive(Resource)]
struct Prefs {
    s: Settings,
    path: Option<PathBuf>,
    dragging: Option<usize>,
}

/// F11 toggles borderless fullscreen (the Options checkbox follows).
fn fullscreen(keys: Res<ButtonInput<KeyCode>>, mut prefs: ResMut<Prefs>) {
    if keys.just_pressed(KeyCode::F11) {
        prefs.s.fullscreen ^= true;
    }
}

/// Apply changed settings to the window (fullscreen, system cursor) and
/// save them. Volumes are read where sounds and songs play. Saving waits
/// for the end of a slider drag.
fn apply_settings(
    prefs: Res<Prefs>,
    mut window: Query<(&mut Window, &mut CursorOptions), With<PrimaryWindow>>,
    mut saved: Local<Option<Settings>>,
) {
    let s = prefs.s;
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
    Sound::Roar2,
    Sound::Roar3,
    Sound::Guffaw,
    Sound::Interfer,
    Sound::Missle,
    Sound::Unleash,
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
    save_virtual(&mut sim);
}

fn step_screen(sim: &mut Sim, exit: &mut MessageWriter<AppExit>, auto_pets: &AutoPets) {
    for i in std::mem::take(&mut sim.options_inputs) {
        sim.game.options_input(i);
    }
    let inputs = std::mem::take(&mut sim.pending);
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
        Screen::Ending(_) => {
            let click = std::mem::take(&mut sim.menu_inputs).contains(&MenuInput::Click);
            sim.game.step_ending(click);
        }
        Screen::Virtual(_) => {
            let inputs = std::mem::take(&mut sim.vt_inputs);
            sim.game.step_virtual(&inputs, vt_save::today());
        }
        Screen::Menu(_) | Screen::PreviewEnd | Screen::Title { .. } => {
            let inputs = std::mem::take(&mut sim.menu_inputs);
            match sim.game.step_menu(&inputs) {
                MenuOut::StartAdventure => {
                    let rng = MtRand::new(sim.global.next_u31());
                    let global = sim.global.clone();
                    sim.game.start_adventure(rng, global);
                }
                MenuOut::StartVirtual => {
                    let rng = MtRand::new(sim.global.next_u31());
                    sim.game.open_virtual(rng, vt_save::today());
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
    for p in sounds.iter().chain(&hatch) {
        let id = p.sound.id();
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
                .with_volume(Volume::Linear(p.volume as f32 * prefs.s.sound_volume())),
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
fn focus(mut events: MessageReader<WindowFocused>, mut sim: ResMut<Sim>) {
    for e in events.read() {
        if !e.focused && sim.game.options.is_none() {
            sim.pending.push(Input::SetPaused(true));
        }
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
) {
    if !buttons.pressed(MouseButton::Left) {
        prefs.dragging = None;
    }
    let Ok(w) = window.single() else { return };
    let (k, ox, oy) = canvas_fit(&layout, w);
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
                Options::LeaveConfirm => menus
                    .0
                    .two_button_screen_rects(&src.0, menus::LEAVE_BODY)
                    .and_then(|[leave, cancel]| {
                        if on(leave) {
                            Some(OptionsInput::Leave)
                        } else if on(cancel) {
                            Some(OptionsInput::Cancel)
                        } else {
                            None
                        }
                    }),
            };
            sim.options_inputs.extend(input);
        }
        return;
    }
    // Buttons act on release over them (ButtonWidget).
    match &sim.game.screen {
        Screen::Menu(m) => {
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
                    match menus::menu_widget_at((x, y)) {
                        Some(menus::MenuWidget::Adventure) => {
                            Some(MenuInput::Press(MenuButton::Adventure))
                        }
                        Some(menus::MenuWidget::Quit) => Some(MenuInput::Press(MenuButton::Quit)),
                        Some(menus::MenuWidget::VirtualTank) => {
                            Some(MenuInput::Press(MenuButton::VirtualTank))
                        }
                        Some(menus::MenuWidget::Options) => {
                            Some(MenuInput::Press(MenuButton::Options))
                        }
                        _ => None,
                    }
                };
                sim.menu_inputs.extend(input);
            }
            return;
        }
        Screen::Virtual(v) => {
            let tank = &sim.game.virtual_tank;
            let mut inputs = Vec::new();
            if let Some(d) = &v.dialog {
                // Dialog buttons act on release (`dialog.md`).
                if released {
                    let (_, body, labels) = scene::vt_scene::dialog_text(d, v, tank);
                    let rects = menus.0.vt_dialog_rects(&src.0, &body, labels.len());
                    match rects.iter().position(|&r| on(r)) {
                        Some(0) => inputs.push(VtInput::DialogOk),
                        Some(_) => inputs.push(VtInput::DialogCancel),
                        None => {}
                    }
                }
            } else {
                if v.view == VtView::Store {
                    let h = scene::vt_scene::store_slot_at(x, y);
                    if h != v.hover {
                        inputs.push(VtInput::StoreHover(h));
                    }
                }
                let button = scene::vt_scene::button_at(v, tank, x, y);
                if released && let Some(b) = button {
                    inputs.push(b);
                }
                // The tank takes presses off the buttons (drops, pellets).
                let on_bar = y < 68 || (v.feed_bar && y < 114);
                if pressed && button.is_none() && !on_bar && v.view == VtView::Tank {
                    inputs.push(VtInput::Click { x, y });
                }
            }
            sim.vt_inputs.extend(inputs);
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
        let under = pet_screen::bubble_at(x, y).filter(|_| !confirm);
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
            } else if inside(pet_screen::CONTINUE) {
                inputs.push(PetInput::Continue);
            } else if inside(pet_screen::MENU) {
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
            let hot = hot.filter(|_| sim.game.options.is_none());
            layers.push(Layer::Menu {
                hot,
                shells: sim.game.profile.shells,
            });
            if sim.game.options == Some(Options::FromMenu) {
                layers.push(options_layer(cursor, settings, true));
            }
            if m.quit_confirm {
                let r = menus.two_button_screen_rects(img, menus::QUIT_BODY);
                layers.push(Layer::QuitConfirm { hot: hot2(r) });
            }
        }
        Screen::PreviewEnd => layers.push(Layer::PreviewEnd),
        Screen::Virtual(v) => {
            if let Some(d) = &v.dialog {
                let (header, body, labels) =
                    scene::vt_scene::dialog_text(d, v, &sim.game.virtual_tank);
                let rects = menus.vt_dialog_rects(img, &body, labels.len());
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
                let r = menus.two_button_screen_rects(img, menus::LEAVE_BODY);
                layers.push(Layer::Leave { hot: hot2(r) });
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
) {
    let mut frame = scene::frame(&sim.game, cursor.pos, cursor.down, &mut hud.0, &src.0);
    if matches!(sim.game.screen, Screen::Menu(_)) {
        frame.cels.extend(mermaid.cels());
    }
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
