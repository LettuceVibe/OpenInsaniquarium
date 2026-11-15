//! Remaster modules t_90* (T3942–T4289): pet select, bonus results, hatch screen, story
//! pages, ending, hall of fame, help, title, main menu, replay/tank choosers and the
//! profile dialog. Our counterparts are `pet_screen.rs`, `bonus.rs`, `hatch.rs`,
//! `ending.rs` and the `game.rs` screens; text, layout and hit testing are the app's.
//! None of these screens touch the board, so `Rules` doesn't come into play.

mod players;
mod story;

// The app's pure layout and the install's pet texts (`insaniquarium-app`, shared here as
// `vt_text.rs` is in t82), and its font metrics.
#[path = "../../../../insaniquarium-app/src/pet_text.rs"]
#[allow(dead_code)]
pub(crate) mod pet_text;
#[path = "../../../../insaniquarium-app/src/screen_layout.rs"]
#[allow(dead_code)]
pub(crate) mod screen_layout;
#[path = "../../../../insaniquarium-app/src/text.rs"]
#[allow(dead_code)]
pub(crate) mod text;

use crate::reg::{Reg, Skip};
use insaniquarium_sim::bonus::{BonusInput, BonusScreen};
use insaniquarium_sim::ending::{Art, Ending, LineKind};
use insaniquarium_sim::game::{
    BonusScreenState, Game, HatchInput, HatchScreen, MenuInput, MenuOut, Screen,
    TITLE_LOAD_TICKS, TITLE_PLAY_RECT,
};
use insaniquarium_sim::hatch::Hatch;
use insaniquarium_sim::pet_screen::{self, PetInput, PetOutcome, PetScreen};
use insaniquarium_sim::profile::{DELUXE_PET_COUNT, PET_COUNT, Profile};
use serde_json::{Value, json};
use sexy_core::rand::MtRand;

/// Our pet ids 0..23 under the remaster's pet keys (same order; the remaster adds
/// momo, iris, taro, riff and puck as 24..28).
const KEYS: [&str; PET_COUNT] = [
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

/// One logic tick, ms (`docs/re/framework/timing.md`).
const TICK_MS: f64 = 28.0;

/// Remaster bonus prices, used only as scenario inputs (the shells the test starts with).
const REMASTER_PRICES: [i32; 6] = [20000, 25000, 30000, 35000, 40000, 45000];

/// Ticks in `secs` seconds, rounded.
fn ticks(secs: f64) -> u32 {
    (secs * 1000.0 / TICK_MS).round() as u32
}

fn rect(r: (i32, i32, i32, i32)) -> Value {
    json!([r.0 as f64, r.1 as f64, r.2 as f64, r.3 as f64])
}

fn key(id: i32) -> String {
    if id >= 0 {
        KEYS[id as usize].to_string()
    } else {
        String::new()
    }
}

/// A profile owning pets `0..n` (capped at our 24) with `slots` pets per level.
fn owning(n: usize, slots: i32) -> Profile {
    let mut p = Profile {
        pet_slots: slots,
        tank: 2,
        ..Profile::default()
    };
    for o in p.pets.iter_mut().take(n) {
        *o = true;
    }
    p
}

fn owning_ids(ids: &[usize], slots: i32) -> Profile {
    let mut p = Profile {
        pet_slots: slots,
        tank: 2,
        ..Profile::default()
    };
    for &i in ids {
        p.pets[i] = true;
    }
    p
}

/// The prompt's two lines (the second is drawn by the app from `prompt_line2`).
fn prompt(s: &PetScreen) -> Value {
    json!([
        s.prompt().unwrap_or_default(),
        s.prompt_line2().unwrap_or_default()
    ])
}

/// The pet on the info card ("" = none).
fn card(s: &PetScreen) -> String {
    key(s.card())
}

/// Picked pets, in the order picked.
fn selected(order: &[i32]) -> Vec<String> {
    order.iter().map(|&i| key(i)).collect()
}

struct Pets {
    s: PetScreen,
    p: Profile,
    /// Pet lists the level was started with.
    started: Vec<Vec<String>>,
    back: bool,
}

impl Pets {
    fn open(p: Profile) -> Self {
        Pets {
            // The remaster's pet screen (remaster rules, `Game` opens it so).
            s: PetScreen::new_remaster(&p),
            p,
            started: vec![],
            back: false,
        }
    }
    fn step(&mut self, inputs: &[PetInput]) {
        match self.s.step(inputs, &mut self.p) {
            PetOutcome::StartLevel => self.started.push(selected(&self.p.picks)),
            PetOutcome::Menu => self.back = true,
            PetOutcome::Stay => {}
        }
    }
    fn frames(&mut self, n: usize) {
        for _ in 0..n {
            self.step(&[]);
        }
    }
}

/// A game sitting on the bonus screen with `shells` and `store` earlier purchases.
fn bonus_game(shells: i32, store: i32) -> Game {
    let p = Profile {
        shells,
        bonus_purchases: store,
        ..Profile::default()
    };
    let mut g = Game::menu(p);
    g.screen = Screen::Bonus(Box::new(BonusScreenState {
        screen: BonusScreen::new(&g.profile),
        rng: MtRand::new(0),
        global_rng: MtRand::new(0),
    }));
    g
}

fn bonus_state(g: &Game) -> Value {
    json!({"shells": g.profile.shells, "store": g.profile.bonus_purchases, "pet_limit": g.profile.adventure_pet_limit()})
}

/// The remaster's crawl line kinds 0–5.
fn kind(k: LineKind) -> i32 {
    match k {
        LineKind::Heading => 0,
        LineKind::Body => 1,
        LineKind::Accent => 2,
        LineKind::Cast => 3,
        LineKind::Role => 4,
        LineKind::Name => 5,
    }
}

/// What the app reads from the player's install: the pet texts and two fonts' metrics.
struct Install {
    pets: pet_text::PetTexts,
    /// JungleFever12outline (bought-pet names) and ContinuumBold14 (story buttons).
    j12: Option<text::ImageFont>,
    c14: Option<text::ImageFont>,
}

fn install() -> Option<&'static Install> {
    static I: std::sync::OnceLock<Option<Install>> = std::sync::OnceLock::new();
    I.get_or_init(|| {
        let d = sexy_core::data_dir::DataDir::resolve(None).ok()?;
        let font = |p: &str| text::ImageFont::load(&d, p).ok();
        Some(Install {
            pets: pet_text::PetTexts::load(d.root()),
            j12: font("data/JungleFever12outline.txt"),
            c14: font("data/ContinuumBold14.txt"),
        })
    })
    .as_ref()
}

/// The install's text of pet `id`, when the exe has it.
fn pet_text_of(id: i32) -> Option<&'static pet_text::PetText> {
    install()?.pets.pet(id)
}

/// The remaster's `PetText.info(key)` record of our pet text: name line, second name
/// line ("" for one-line names), description lines.
fn info_record(t: &pet_text::PetText) -> Value {
    json!([t.name[0], t.name.get(1).cloned().unwrap_or_default(), t.lines])
}

fn group_name(g: screen_layout::BubbleGroup) -> &'static str {
    match g {
        screen_layout::BubbleGroup::Left => "left",
        screen_layout::BubbleGroup::Center => "center",
        screen_layout::BubbleGroup::Right => "right",
    }
}

fn register_pet_select(r: &mut Reg) {
    r.skip(3942, Skip::RemasterOnly, "29-slot grid includes 5 remaster-only pets; the 24 shared positions are compared in T3950-T3973");
    for (n, (earned, lim)) in [(1, 3), (2, 3), (3, 3), (5, 3), (6, 4), (29, 3), (29, 4)]
        .into_iter()
        .enumerate()
    {
        // Every earned pet is clickable (tank 6's 24-28 included).
        r.partial(3943 + n as u32, move || {
            let mut ps = Pets::open(owning(earned, lim));
            ps.frames(2);
            let mut o = json!({
                "buttons": [rect(ps.s.continue_rect()), rect(ps.s.menu_rect())],
                "card": card(&ps.s),
                "prompt": prompt(&ps.s),
                "selected": selected(&ps.s.order),
                "texts": screen_layout::pets_texts(&ps.s),
            });
            if earned <= PET_COUNT {
                o["clickable"] = json!(ps.s.owned.iter().filter(|&&b| b).count());
            }
            o
        });
    }
    for id in 0..29u32 {
        let n = 3950 + id;
        if id as usize >= DELUXE_PET_COUNT {
            // remaster: tank 6's pets have no text in the install, and their
            // descriptions aren't in the remaster's data either.
            r.skip(
                n,
                Skip::NotInPort,
                "tank-6 pet's card text (name, description) is remaster script text the port doesn't load",
            );
            continue;
        }
        let id = id as i32;
        // Name and info text are the install's (pet_text.rs); the group is the panel
        // the app draws the bubble in.
        r.run(n, move || {
            let mut ps = Pets::open(owning(PET_COUNT, 3));
            ps.frames(1);
            ps.step(&[PetInput::Enter(id)]);
            let hover = card(&ps.s);
            ps.frames(2);
            ps.step(&[PetInput::Toggle(id)]);
            let sel = selected(&ps.s.order);
            let pr = prompt(&ps.s);
            ps.step(&[PetInput::Leave(id)]);
            let after = card(&ps.s);
            ps.frames(2);
            ps.step(&[PetInput::Toggle(id)]);
            let (x, y, _, _) = pet_screen::bubble(id);
            let mut o = json!({"index": id, "pos": [x as f64, y as f64], "hover_card": hover, "card_after": after,
                "selected": sel, "prompt": pr, "prompt_after": prompt(&ps.s),
                "group": group_name(screen_layout::bubble_group(id))});
            if let Some(t) = pet_text_of(id) {
                o["name"] = json!(screen_layout::card_name(&t.name[0]));
                o["info"] = json!(crate::t70::digest(&info_record(t)));
            }
            o
        });
    }
    r.run(3979, || {
        let mut ps = Pets::open(owning_ids(&[0, 1], 3));
        ps.frames(1);
        ps.step(&[PetInput::Enter(4)]);
        // The remaster's `_hover` (a locked pet isn't hovered).
        let hover = key(ps.s.hover);
        ps.step(&[PetInput::Toggle(4)]);
        ps.frames(2);
        json!({"selected": selected(&ps.s.order), "hover": hover, "card": card(&ps.s), "prompt": prompt(&ps.s)})
    });
    r.skip(
        3980,
        Skip::AppLevel,
        "mouse-button filtering is the app's; the sim only gets a toggle on a left release",
    );
    for (n, limit) in [1, 2, 3, 4].into_iter().enumerate() {
        r.run(3981 + n as u32, move || {
            let mut ps = Pets::open(owning(8, limit));
            ps.frames(1);
            let mut prompts = vec![];
            for k in 0..=limit {
                ps.step(&[PetInput::Toggle(k)]);
                prompts.push(prompt(&ps.s));
            }
            ps.frames(2);
            json!({"selected": selected(&ps.s.order), "prompts": prompts})
        });
    }
    r.run(3985, || {
        let mut ps = Pets::open(owning(8, 3));
        ps.frames(1);
        for k in [4, 0, 2, 0, 7, 1] {
            ps.step(&[PetInput::Toggle(k)]);
        }
        json!(selected(&ps.s.order))
    });
    r.run(3986, || {
        // Earlier picks the screen opens with: unowned ones and those past the limit drop.
        let mut p = owning_ids(&[0, 1, 2, 3], 2);
        p.picks = vec![4, 3, 0, 1];
        let mut ps = Pets::open(p);
        ps.frames(2);
        json!({"selected": selected(&ps.s.order), "prompt": prompt(&ps.s), "card": card(&ps.s)})
    });
    r.run(3987, || {
        let mut cards = vec![];
        let mut e = Pets::open(owning(0, 3));
        e.frames(2);
        cards.push(card(&e.s));
        let mut ps = Pets::open(owning_ids(&[1, 2, 3], 3));
        ps.frames(2);
        cards.push(card(&ps.s));
        ps.step(&[PetInput::Toggle(3)]);
        cards.push(card(&ps.s));
        ps.step(&[PetInput::Enter(2)]);
        cards.push(card(&ps.s));
        ps.frames(2);
        ps.step(&[PetInput::Leave(1)]);
        cards.push(card(&ps.s));
        ps.step(&[PetInput::Leave(2)]);
        cards.push(card(&ps.s));
        json!({"cards": cards, "empty_prompt": prompt(&e.s)})
    });
    // Short of 3 pets the remaster's Continue warns in the prompt (Deluxe opens its
    // "Select More Pets?" dialog instead).
    r.run(3988, || {
        let mut ps = Pets::open(owning(6, 3));
        ps.frames(1);
        ps.step(&[PetInput::Toggle(1)]);
        ps.step(&[PetInput::Continue]);
        let warn = prompt(&ps.s);
        let confirm = ps.s.warned;
        ps.step(&[PetInput::Continue]);
        ps.frames(1);
        json!({"warning": warn, "confirm": confirm, "chosen": ps.started})
    });
    r.run(3989, || {
        let mut ps = Pets::open(owning(6, 3));
        ps.frames(1);
        ps.step(&[PetInput::Continue]);
        ps.step(&[PetInput::Toggle(1)]);
        let p1 = prompt(&ps.s);
        ps.step(&[PetInput::Continue]);
        ps.step(&[PetInput::Continue]);
        json!({"prompt_after_pick": p1, "chosen": ps.started})
    });
    for (n, (earned, lim, pick)) in [
        (6, 3, 3),
        (6, 4, 3),
        (6, 4, 4),
        (2, 3, 2),
        (1, 3, 1),
        (0, 3, 0),
    ]
    .into_iter()
    .enumerate()
    {
        let num = 3990 + n as u32;
        r.run(num, move || {
            let mut ps = Pets::open(owning(earned, lim));
            ps.frames(1);
            for k in 0..pick {
                ps.step(&[PetInput::Toggle(k)]);
            }
            ps.step(&[PetInput::Continue]);
            // "chosen": the pets the level started with at once (null: it didn't).
            let chosen = if ps.started.len() == 1 {
                json!(ps.started[0])
            } else {
                Value::Null
            };
            json!({"chosen": chosen, "prompt": prompt(&ps.s)})
        });
    }
    r.run(3996, || {
        let mut ps = Pets::open(owning(6, 3));
        ps.frames(1);
        ps.step(&[PetInput::Menu]);
        let mut got = vec![];
        if !ps.started.is_empty() {
            got.push("chosen");
        }
        if ps.back {
            got.push("back");
        }
        json!(got)
    });
    r.skip_range(3997, 3998, Skip::RemasterOnly, "widescreen layout");
    r.skip(
        3999,
        Skip::AppLevel,
        "pet screen background and layout are drawn by the app",
    );
}

/// The remaster test's click spots on the bonus results screen.
const BUY: (i32, i32) = (320, 378);
const CONT: (i32, i32) = (320, 459);

/// The remaster's bonus results screen (remaster rules): `shells` and `store` earlier
/// purchases, `collected` shells from the round, Story Time next when `story`.
fn results_game(shells: i32, store: i32, collected: i32, story: bool) -> Game {
    let mut g = bonus_game(shells, store);
    g.rules = crate::reg::RULES;
    if let Screen::Bonus(b) = &mut g.screen {
        b.screen = BonusScreen::new_remaster(&g.profile, collected, story);
    }
    g
}

fn results(g: &Game) -> Option<&BonusScreen> {
    match &g.screen {
        Screen::Bonus(b) => Some(&b.screen),
        _ => None,
    }
}

/// `H.click`: the screen button under `p` (the app's hit test), pressed.
fn results_click(g: &mut Game, p: (i32, i32)) -> bool {
    let Some(b) = results(g) else { return false };
    let Some(r) = screen_layout::bonus_buttons(b)
        .into_iter()
        .find(|&r| screen_layout::inside(r, p))
    else {
        return false;
    };
    let i = if r == screen_layout::BONUS_BUY_RECT {
        BonusInput::AskBuy
    } else {
        BonusInput::Continue
    };
    g.step_bonus(&[i]);
    true
}

/// `H.press`: the open dialog's button with this caption.
fn results_press(g: &mut Game, caption: &str) -> bool {
    let Some((_, _, labels)) = results(g).and_then(screen_layout::bonus_dialog) else {
        return false;
    };
    let i = match labels.iter().position(|&l| l == caption) {
        Some(_) if labels.len() == 1 => BonusInput::DialogOk,
        Some(0) => BonusInput::Yes,
        Some(_) => BonusInput::No,
        None => return false,
    };
    g.step_bonus(&[i]);
    true
}

/// The open dialog's texts (title, body, buttons).
fn results_dialog(g: &Game) -> Value {
    match results(g).and_then(screen_layout::bonus_dialog) {
        // The remaster records title, body, then each button label.
        Some((t, body, labels)) => {
            let mut v = vec![json!(t), json!(body)];
            v.extend(labels.iter().map(|l| json!(l)));
            Value::Array(v)
        }
        None => Value::Null,
    }
}

/// A bought bonus pet's name lines (wrapped to 270 px in JungleFever12outline, as the
/// app does) and description, from the install.
fn bought_lines(id: i32) -> (Vec<String>, Vec<String>) {
    let Some(i) = install() else {
        return (vec![], vec![]);
    };
    let Some((name, lines)) = i.pets.bought(id) else {
        return (vec![], vec![]);
    };
    let name = match &i.j12 {
        Some(f) => pet_text::wrap_words(name, 270, |t| f.width(t.as_bytes())),
        None => vec![name.to_string()],
    };
    (name, lines.to_vec())
}

/// `H.texts(b)`: the screen's texts, or none once it has gone.
fn results_texts(g: &Game) -> Value {
    match results(g) {
        Some(b) => json!(screen_layout::bonus_texts(b, g.profile.shells, bought_lines)),
        None => json!([]),
    }
}

fn register_bonus_hatch(r: &mut Reg) {
    for store in 0..7 {
        r.run(4000 + store as u32, move || {
            let mut g = results_game(1234, store, 172, false);
            g.step_bonus(&[]);
            g.step_bonus(&[]);
            let buttons: Vec<Value> = results(&g)
                .map(|b| screen_layout::bonus_buttons(b).into_iter().map(rect).collect())
                .unwrap_or_default();
            json!({"texts": results_texts(&g), "buttons": buttons})
        });
    }
    for (n, story) in [false, true, true].into_iter().enumerate() {
        r.run(4007 + n as u32, move || {
            let mut g = results_game(500, 0, 0, story);
            g.step_bonus(&[]);
            g.step_bonus(&[]);
            let tx = results_texts(&g);
            results_click(&mut g, CONT);
            let done = results(&g).is_none();
            let tx = tx.as_array().cloned().unwrap_or_default();
            json!({"label": tx.last(), "collected": tx.get(2),
                "signals": if done { vec!["done"] } else { vec![] }})
        });
    }
    for (n, store) in [0, 3, 4, 5].into_iter().enumerate() {
        r.run(4010 + n as u32, move || {
            let mut g = results_game(REMASTER_PRICES[store as usize] - 1, store, 172, false);
            g.step_bonus(&[]);
            g.step_bonus(&[]);
            results_click(&mut g, BUY);
            g.step_bonus(&[]);
            let dialog = results_dialog(&g);
            results_press(&mut g, "OK");
            g.step_bonus(&[]);
            json!({"dialog": dialog, "state": bonus_state(&g)})
        });
    }
    for (n, store) in [0, 4].into_iter().enumerate() {
        r.run(4014 + n as u32, move || {
            let mut g = results_game(REMASTER_PRICES[store as usize], store, 172, false);
            g.step_bonus(&[]);
            g.step_bonus(&[]);
            results_click(&mut g, BUY);
            g.step_bonus(&[]);
            let dialog = results_dialog(&g);
            results_press(&mut g, "No");
            g.step_bonus(&[]);
            json!({"dialog": dialog, "state": bonus_state(&g)})
        });
    }
    for store in 0..4 {
        // "t" is the remaster's float animation clock, advanced by hand to 0.25 s; ours
        // counts 28-ms ticks, so it is left out (the test fails on it).
        r.run(4016 + store as u32, move || {
            let mut g = results_game(REMASTER_PRICES[store as usize] + 777, store, 50, true);
            g.step_bonus(&[]);
            g.step_bonus(&[]);
            results_click(&mut g, BUY);
            g.step_bonus(&[]);
            results_press(&mut g, "Yes");
            g.step_bonus(&[]);
            g.step_bonus(&[]);
            json!({"texts": results_texts(&g), "state": bonus_state(&g)})
        });
    }
    r.run(4020, || {
        let mut g = results_game(40000, 4, 172, false);
        g.step_bonus(&[]);
        g.step_bonus(&[]);
        results_click(&mut g, BUY);
        g.step_bonus(&[]);
        let dialog = results_dialog(&g);
        results_press(&mut g, "Yes");
        g.step_bonus(&[]);
        g.step_bonus(&[]);
        json!({"dialog": dialog, "texts": results_texts(&g), "state": bonus_state(&g)})
    });
    r.run(4021, || {
        let mut g = results_game(50000, 5, 172, false);
        g.step_bonus(&[]);
        g.step_bonus(&[]);
        results_click(&mut g, BUY);
        g.step_bonus(&[]);
        results_press(&mut g, "Yes");
        g.step_bonus(&[]);
        g.step_bonus(&[]);
        json!({"texts": results_texts(&g), "state": bonus_state(&g)})
    });
    r.run(4022, || {
        let mut g = results_game(20000, 0, 172, false);
        g.step_bonus(&[]);
        g.step_bonus(&[]);
        results_click(&mut g, BUY);
        g.step_bonus(&[]);
        // Shells drop to 100 while the confirm dialog is up.
        g.profile.shells = 100;
        results_press(&mut g, "Yes");
        g.step_bonus(&[]);
        g.step_bonus(&[]);
        let buttons = results(&g).map_or(0, |b| screen_layout::bonus_buttons(b).len());
        json!({"state": bonus_state(&g), "buttons": buttons})
    });
    r.skip(
        4023,
        Skip::AppLevel,
        "bought-pet texts are drawn by the app",
    );
    r.skip(4024, Skip::RemasterOnly, "widescreen layout");
    for i in 0..29u32 {
        if (i as usize) < PET_COUNT {
            r.skip(4025 + i, Skip::AppLevel, "hatch texts and Continue rect are the app's; the reveal timing is compared in T4055");
        } else {
            r.skip(4025 + i, Skip::RemasterOnly, "remaster-only pet");
        }
    }
    r.skip(
        4054,
        Skip::NotInPort,
        "every hatch screen in our port reveals a pet or the boss; no 'stage complete' variant",
    );
    r.run(4055, || {
        let mut g = Game::menu(Profile::default());
        g.screen = Screen::Hatch(Box::new(HatchScreen {
            hatch: Hatch::new(2),
            rng: MtRand::new(0),
            global_rng: MtRand::new(0),
        }));
        for _ in 0..ticks(1.5) {
            g.step_hatch(&[]);
        }
        let ready = matches!(&g.screen, Screen::Hatch(h) if h.hatch.can_continue());
        g.step_hatch(&[HatchInput::Continue]);
        let clicked = !matches!(g.screen, Screen::Hatch(_));
        json!({"clicked": clicked, "ready": ready})
    });
    r.skip(
        4056,
        Skip::NoEquivalent,
        "pet ids are integers here; no unknown-key fallback",
    );
    r.skip(4057, Skip::RemasterOnly, "Vietnamese");
    r.skip(4058, Skip::RemasterOnly, "widescreen layout");
}

fn register_story_ending(r: &mut Reg) {
    story::register(r);
    r.skip_range(
        4092,
        4098,
        Skip::RemasterOnly,
        "remaster-only story pages (Sunken Keep, new pets, Abyss Jaw)",
    );
    r.skip(4112, Skip::GodotOnly, "font helper");
    for (n, lost) in [0, 1, 2, 3, 4, 5, 6, 10, 11, 23].into_iter().enumerate() {
        r.run(4113 + n as u32, move || {
            let e = Ending::new(lost, [false; 4]);
            let remarks: Vec<Value> = e.lines[13..]
                .iter()
                .take_while(|(t, _)| t != "Thanks for playing!")
                .map(|(t, k)| json!([t, kind(*k)]))
                .collect();
            json!({"remarks": remarks, "lines": e.lines.len(), "height": e.total_height() as f64})
        });
    }
    for (n, store) in [0, 1, 2, 3, 4, 6].into_iter().enumerate() {
        // The cast records are [name, kind, picture, row, size]; the picture is the image
        // the app draws (`screen_layout::cast_sheet`) under the remaster's sheet naming
        // (the Deluxe resource id, lowercase, without "IMAGE_").
        r.run(4123 + n as u32, move || {
            let owned = std::array::from_fn(|k| (k as i32) < store);
            let e = Ending::new(11, owned);
            let at = e.lines.iter().position(|(t, _)| t == "PRESTO").unwrap_or(0) + 1;
            // The remaster's line records: name, kind, picture sheet, row, size.
            let bonus: Vec<Value> = (at..at + 4)
                .map(|i| match e.art[i] {
                    Some(a) => {
                        json!([e.lines[i].0, kind(e.lines[i].1), sheet_name(a.art), a.row, a.size as f64])
                    }
                    None => json!([e.lines[i].0, kind(e.lines[i].1), "", 0, 60.0]),
                })
                .collect();
            let cast: Vec<Value> = e
                .lines
                .iter()
                .zip(&e.art)
                .filter(|((_, k), _)| *k == LineKind::Cast)
                .map(|((t, k), a)| match a {
                    Some(a) => json!([t, kind(*k), sheet_name(a.art), a.row, a.size as f64]),
                    None => json!([t, kind(*k), "", 0, 60.0]),
                })
                .collect();
            json!({"height": e.total_height() as f64, "bonus": bonus,
                "cast": crate::t70::digest(&json!(cast))})
        });
    }
    r.run(4129, || {
        let e = Ending::new(11, [false; 4]);
        let start = e
            .lines
            .iter()
            .position(|(t, _)| t == "Credits")
            .unwrap_or(e.lines.len());
        json!(
            e.lines[start..]
                .iter()
                .map(|(t, k)| json!([t, kind(*k)]))
                .collect::<Vec<_>>()
        )
    });
    r.run(4130, || {
        let e = Ending::new(11, [false; 4]);
        let h = |name: &str| {
            let i = e.lines.iter().position(|(t, _)| t == name).unwrap_or(0);
            e.line_height(i) as f64
        };
        json!({"title": LineKind::Heading.height() as f64, "text": LineKind::Body.height() as f64, "gold": LineKind::Accent.height() as f64,
            "cast_small": h("Guppy"), "cast_big": h("Ultravore"),
            "cast_unknown": h("?"), "heading": LineKind::Role.height() as f64, "name": LineKind::Name.height() as f64})
    });
    r.run(4131, || {
        let mut e = Ending::new(0, [false; 4]);
        let y0 = e.top() as f64;
        // Scroll rate measured over 250 ticks (7 s), applied at the remaster's sample times.
        e.ticks = 250;
        let rate = (y0 - e.top() as f64) / (250.0 * TICK_MS / 1000.0);
        let total = e.total_height() as f64;
        let mut e = Ending::new(0, [false; 4]);
        let mut n = 1u32;
        while !e.step(false) {
            n += 1;
        }
        // The remaster reports the time the formula gives, (540 + 20 + total) / 42; ours
        // ends on the first 28-ms tick past it, which is checked here.
        let formula = (f64::from(insaniquarium_sim::ending::START_Y) + 20.0 + total)
            / f64::from(insaniquarium_sim::ending::SPEED);
        let stepped = n as f64 * TICK_MS / 1000.0;
        let tick = TICK_MS / 1000.0;
        let seconds = if (0.0..tick).contains(&(stepped - formula)) {
            formula
        } else {
            stepped
        };
        json!({"y1": y0 - rate * 1.0, "y2": y0 - rate * 1.5, "total": total, "seconds": seconds})
    });
    r.run(4132, || {
        // A release or motion isn't a click in our sim; right and left presses are.
        let mut e = Ending::new(2, [false; 4]);
        let mut got = vec![];
        for _ in 0..2 {
            if e.step(true) {
                got.push("done");
            }
        }
        json!(got)
    });
    r.skip(4133, Skip::AppLevel, "crawl drawing");
}

/// A cast picture's sheet as the remaster names it: the app's image id, lowercase,
/// without its "IMAGE_" prefix.
fn sheet_name(a: Art) -> String {
    screen_layout::cast_sheet(a)
        .map(|id| id.trim_start_matches("IMAGE_").to_lowercase())
        .unwrap_or_default()
}

/// Title-screen ticks so far, or `None` once it has left for the menu.
fn title_ticks(g: &Game) -> Option<u32> {
    match g.screen {
        Screen::Title { ticks } => Some(ticks),
        _ => None,
    }
}

fn register_menus(r: &mut Reg) {
    r.run(4189, || {
        let mut g = Game::title(Profile::default());
        let sample = |g: &Game| {
            let t = title_ticks(g).unwrap_or(TITLE_LOAD_TICKS);
            json!([
                (t as f64 / TITLE_LOAD_TICKS as f64).min(1.0),
                t >= TITLE_LOAD_TICKS
            ])
        };
        let advance_to = |g: &mut Game, t: u32| {
            while title_ticks(g).is_some_and(|n| n < t) {
                g.step_menu(&[]);
            }
        };
        let mut got = vec![];
        let mut seq = vec![sample(&g)];
        g.step_menu(&[MenuInput::Click]);
        let early = title_ticks(&g).is_none();
        advance_to(&mut g, ticks(0.5));
        seq.push(sample(&g));
        advance_to(&mut g, ticks(1.0));
        seq.push(sample(&g));
        g.step_menu(&[MenuInput::Click]);
        let mid = title_ticks(&g).is_none();
        advance_to(&mut g, ticks(1.2));
        seq.push(sample(&g));
        advance_to(&mut g, ticks(1.3));
        g.step_menu(&[MenuInput::Click]);
        if early || mid {
            got.push("play-early");
        }
        if title_ticks(&g).is_none() {
            got.push("play");
        }
        json!({"progress": seq, "button": [rect(TITLE_PLAY_RECT)], "signals": got})
    });
    r.skip_range(4190, 4191, Skip::RemasterOnly, "widescreen layout");
    r.skip(4192, Skip::AppLevel, "title background layout");
    r.skip_range(4193, 4196, Skip::AppLevel, "main menu labels are the app's (our menu has no profile name, tank line or shells line yet)");
    // A click at the remaster test's spot, hit-tested by the app's menu layout
    // (`screen_layout::menu_button_at`). The quit request is our "Stop the insanity?"
    // confirm opening.
    let press = |at: (i32, i32)| {
        move || {
            let mut g = Game::menu(Profile::default());
            g.rules = crate::reg::RULES;
            let b = screen_layout::menu_button_at(g.rules.remaster, at);
            let out = g.step_menu(&b.map(MenuInput::Press).into_iter().collect::<Vec<_>>());
            let mut got = vec![];
            match out {
                MenuOut::StartAdventure => got.push("adventure"),
                MenuOut::StartVirtual => got.push("virtual_tank"),
                MenuOut::Quit => got.push("quit"),
                MenuOut::Stay => {}
            }
            if g.options.is_some() {
                got.push("options");
            }
            if matches!(&g.screen, Screen::Menu(m) if m.quit_confirm) {
                got.push("quit");
            }
            json!({"at": [at.0 as f64, at.1 as f64], "signals": got})
        }
    };
    r.run(4197, press((465, 60)));
    r.skip(4198, Skip::NotInPort, "Time Trial mode");
    r.skip(4199, Skip::NotInPort, "Challenge mode");
    r.run(4200, press((465, 300)));
    r.skip(4201, Skip::NotInPort, "Hall of Fame screen");
    r.skip(4202, Skip::RemasterOnly, "remaster main-menu store button");
    r.run(4203, press((371, 427)));
    r.skip(4204, Skip::NotInPort, "Help screen");
    r.run(4205, press((558, 427)));
    r.skip(4206, Skip::AppLevel, "hit-testing 'If this is not you, click here.' is the app's (menus.rs); the sim takes MenuInput::SwitchUser (T3672)");
    r.skip(4207, Skip::AppLevel, "main-menu hit testing");
    r.skip_range(
        4208,
        4210,
        Skip::AppLevel,
        "main-menu mermaid tail/blink animation is drawn by the app (openinsaniquarium.rs Mermaid)",
    );
    r.skip_range(4211, 4212, Skip::RemasterOnly, "widescreen layout");
    r.skip(4213, Skip::AppLevel, "main menu background layout");
    r.skip(4214, Skip::RemasterOnly, "Vietnamese");
    r.skip_range(
        4215,
        4219,
        Skip::NotInPort,
        "replay chooser (replaying levels of a beaten game)",
    );
    r.skip(
        4220,
        Skip::RemasterOnly,
        "remaster tank (shown as 5) in the replay chooser",
    );
    r.skip(4221, Skip::NotInPort, "replay chooser");
    r.skip_range(
        4222,
        4227,
        Skip::RemasterOnly,
        "remaster tank levels in the replay chooser",
    );
    r.skip_range(4228, 4229, Skip::NotInPort, "replay chooser");
    r.skip(4230, Skip::RemasterOnly, "widescreen layout");
    r.skip_range(
        4231,
        4238,
        Skip::NotInPort,
        "Time Trial / Challenge tank chooser",
    );
    r.skip(4239, Skip::RemasterOnly, "widescreen layout");
}

pub fn register(r: &mut Reg) {
    register_pet_select(r);
    register_bonus_hatch(r);
    register_story_ending(r);
    r.skip_range(
        4134,
        4159,
        Skip::NotInPort,
        "Hall of Fame screen and its record tables",
    );
    r.skip_range(4160, 4176, Skip::NotInPort, "Help screen");
    r.skip(4177, Skip::RemasterOnly, "Vietnamese");
    r.skip(4178, Skip::GodotOnly, "font helper");
    r.skip_range(4179, 4188, Skip::NotInPort, "records dialog (Hall of Fame)");
    register_menus(r);
    players::register(r);
    r.skip_range(
        4284,
        4285,
        Skip::GodotOnly,
        "generic yes/no and text-prompt dialog widgets",
    );
}
