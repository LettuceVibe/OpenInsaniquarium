//! t_82_c_screens (T3588–T3633) and t_82_d_draw (T3634–T3660): the fish screen, pets and
//! tank setup screens, the remaster's legacy panels, and drawing.

use super::{Rig, add_fish, all_fish, fish_mut, tank, view_name};
use crate::reg::{Reg, Skip};
use insaniquarium_sim::profile::PET_COUNT;
use insaniquarium_sim::virtual_screen::{SETUP_CHECKS, SetupHelp, SetupSpot, VtButton, VtInput};
use insaniquarium_sim::virtual_tank::{
    BACKDROP_NAMES, MoodLabel, VirtualTank, mood_label, pet_limit,
};

use crate::vt_text;
use serde_json::json;

fn three() -> VirtualTank {
    let mut t = tank();
    for k in ["guppy", "oscar", "breeder"] {
        add_fish(&mut t, k);
    }
    t
}

/// The pets screen with every pet earned and `bonus` bonus-store purchases (`_all_pets`).
fn pets_screen(bonus: i32) -> Rig {
    let mut t = tank();
    add_fish(&mut t, "guppy");
    let mut g = Rig::open(t);
    g.s.set_pets(&g.t, [true; PET_COUNT], pet_limit(bonus));
    g.step(&[VtInput::Bar(VtButton::Pets)]);
    g
}

/// Tank Setup, with the Bubbulator and Alien Attractor bought when `upgrades`.
fn setup_screen(upgrades: bool) -> Rig {
    let mut t = tank();
    add_fish(&mut t, "guppy");
    t.upgrades.bubbulator = upgrades;
    t.upgrades.alien_attractor = upgrades;
    let mut g = Rig::open(t);
    g.step(&[VtInput::Bar(VtButton::Tank)]);
    g
}

/// The displayed pets under the remaster's keys.
const PET_KEYS: [&str; PET_COUNT] = [
    "stinky", "niko", "itchy", "prego", "zorf", "clyde", "vert", "rufus", "meryl", "wadsworth",
    "seymour", "shrapnel", "gumbo", "blip", "rhubarb", "nimbus", "amp", "gash", "angie", "presto",
    "brinkley", "nostradamus", "stanley", "walter", "momo", "iris", "taro", "riff", "puck",
];

/// The remaster's key of pet `id`.
pub fn pet_key(id: i32) -> &'static str {
    PET_KEYS[id as usize]
}

fn pet_keys(t: &VirtualTank) -> Vec<&'static str> {
    t.pets.iter().map(|&p| pet_key(p)).collect()
}

fn fish_screen(t: VirtualTank, shells: i32) -> Rig {
    let mut g = Rig::open_with(t, shells, false);
    g.step(&[VtInput::Bar(VtButton::Fish)]);
    g
}

pub fn register(r: &mut Reg) {
    r.vt_deluxe_ahead(
        3617,
        3617,
        "selling the selected backdrop selects the next owned one, wrapping (the remaster \
         falls back to backdrop 0)",
    );
    // --- fish screen ---
    r.run(3588, || {
        let g = fish_screen(three(), super::SHELLS);
        json!({"selected": g.sel_fish(), "buttons": g.buttons(), "clickable": g.hit_count(), "size": Rig::size()})
    });
    r.run(3589, || {
        let mut g = fish_screen(three(), super::SHELLS);
        g.step(&[VtInput::FishSelect(2)]);
        let a = g.sel_fish();
        g.step(&[VtInput::FishSelect(7)]);
        let b = g.sel_fish();
        g.step(&[VtInput::FishSelect(1)]);
        json!({"after_slot_2": a, "after_empty_slot_7": b, "after_slot_1": g.sel_fish()})
    });
    r.run(3590, || {
        let mut g = fish_screen(three(), super::SHELLS);
        g.step(&[VtInput::FishHide]);
        let a = json!([g.t.fish[0].hidden, g.buttons()[1]]);
        g.step(&[VtInput::FishReturn]);
        g.step(&[VtInput::Bar(VtButton::Fish)]);
        g.step(&[VtInput::FishHide]);
        assert!(!g.t.fish[0].hidden, "shown again");
        json!({"others_hidden": [g.t.fish[1].hidden, g.t.fish[2].hidden], "after_hide": a,
            "after_show": [g.t.fish[0].hidden, g.buttons()[1]]})
    });
    r.run(3591, || {
        let mut t = three();
        t.fish[1].hidden = true;
        let mut g = fish_screen(t, super::SHELLS);
        g.step(&[VtInput::FishHideAll]);
        let a: Vec<bool> = g.t.fish.iter().map(|f| f.hidden).collect();
        g.step(&[VtInput::FishHideAll]);
        let b: Vec<bool> = g.t.fish.iter().map(|f| f.hidden).collect();
        json!({"first_click": a, "second_click": b})
    });
    r.skip_range(
        3592,
        3594,
        Skip::Deviation,
        "VT follows Deluxe (user's choice 2026-11-15): Rename opens Deluxe's modal naming dialog \
         (FishNamingDialog), not the remaster's inline edit box",
    );
    for (n, idx) in [(3595, 0), (3596, 1), (3597, 2)] {
        r.partial(n, move || {
            let mut g = fish_screen(three(), 1000);
            g.step(&[VtInput::FishSelect(idx), VtInput::FishSell]);
            let (title, _) = g.dlg_info();
            g.step(&[VtInput::DialogOk]);
            json!({"dialog": title, "shells": g.shells, "fish_left": all_fish(&g.t), "selected_after": g.sel_fish(), "dialogs": g.dialogs()})
        });
    }
    r.run(3598, || {
        let mut g = fish_screen(three(), 1000);
        g.step(&[VtInput::FishSell]);
        g.step(&[VtInput::DialogCancel]);
        json!({"shells": g.shells, "fish": g.t.fish.len(), "dialogs": g.dialogs(), "screen": view_name(g.s.view)})
    });
    r.partial(3599, || {
        let mut t = tank();
        let id = add_fish(&mut t, "guppy");
        fish_mut(&mut t, id).purchase_price = 0;
        let mut g = fish_screen(t, 10);
        g.step(&[VtInput::FishSell]);
        g.step(&[VtInput::DialogOk]);
        json!({"shells": g.shells, "fish": g.t.fish.len(), "selected_after": g.sel_fish()})
    });
    r.run(3600, || {
        let mut g = fish_screen(three(), super::SHELLS);
        g.step(&[VtInput::FishReturn]);
        json!({"screen": view_name(g.s.view), "size": Rig::size()})
    });
    // Where Deluxe's Fish Setup differs from the remaster's.
    for (n, what) in [
        (3588, "Fish Setup opens with no fish selected; Deluxe's button rects"),
        (3590, "Fish Setup opens with no fish selected, so Hide acts on nothing"),
    ] {
        r.vt_deluxe(n, what);
    }
    r.skip(3601, Skip::AppLevel, "fish screen drawing");
    // --- pets screen ---
    // The button list and hit count are the app's layout (`vt_layout.rs`).
    r.run(3602, || {
        let mut t = tank();
        add_fish(&mut t, "guppy");
        let mut g = Rig::open(t);
        g.step(&[VtInput::Bar(VtButton::Pets)]);
        let (clickable, buttons) = (g.hit_count(), g.buttons());
        let limit = g.s.pet_limit;
        g.step(&[VtInput::PetsReturn]);
        json!({"clickable": clickable, "buttons": buttons, "limit": limit, "after_return": view_name(g.s.view)})
    });
    r.skip(3603, Skip::RemasterOnly, "counts the tank-6 pets (29 earned) and reads the app's bubble positions");
    r.skip(3604, Skip::RemasterOnly, "the last click puts tank-6 Momo (id 24) in the tank; tank-6 pets aren't ported");
    r.run(3605, || {
        let mut g = pets_screen(6);
        for id in 0..9 {
            g.step(&[VtInput::PetToggle(id)]);
        }
        json!({"limit": g.s.pet_limit, "pets": pet_keys(&g.t)})
    });
    r.skip(3606, Skip::RemasterOnly, "hovers the tank-6 pets and measures pet description wrapping (app text)");
    r.partial(3607, || {
        let mut g = pets_screen(0);
        g.step(&[VtInput::PetToggle(0)]);
        g.step(&[VtInput::PetToggle(1)]);
        let on_pets = g.s.pet_layer_visible();
        g.step(&[VtInput::PetsReturn]);
        g.ticks(3);
        let b = &g.s.board;
        json!({"pets": pet_keys(&g.t), "board_pets": b.pets.len() + b.fish_pets.len(),
            "pet_layer_visible_on_pets_screen": on_pets, "pet_layer_visible_on_tank": g.s.pet_layer_visible()})
    });
    for (n, what) in [
        (3602, "the Pets button is disabled while no pet is owned"),
        (3605, "pets chosen on Add/Remove Pets join the tank only on Return"),
    ] {
        r.vt_deluxe(n, what);
    }
    // --- tank setup ---
    for (i, _) in SETUP_CHECKS.iter().enumerate() {
        r.run(3608 + i as u32, move || {
            let mut g = setup_screen(true);
            let c = SETUP_CHECKS[i];
            let s0 = c.get(&g.t);
            g.step(&[VtInput::SetupCheck(i)]);
            let s1 = c.get(&g.t);
            g.step(&[VtInput::SetupCheck(i)]);
            json!({"initial": s0, "after_click": s1, "after_second_click": c.get(&g.t), "enabled": c.enabled(&g.t)})
        });
    }
    for (n, i) in [(3613, 1), (3614, 2)] {
        r.run(n, move || {
            let mut g = setup_screen(false);
            g.step(&[VtInput::SetupCheck(i)]);
            let c = SETUP_CHECKS[i];
            json!({"value": c.get(&g.t), "enabled": c.enabled(&g.t), "clickable": g.hit_count()})
        });
    }
    r.run(3615, || {
        let mut g = setup_screen(true);
        let (buttons, clickable) = (g.buttons(), g.hit_count());
        let s0 = g.t.settings.screensaver;
        g.step(&[VtInput::SetupScreensaver]);
        let s1 = g.t.settings.screensaver;
        g.step(&[VtInput::SetupScreensaver]);
        json!({"initial": s0, "after_click": s1, "after_second_click": g.t.settings.screensaver,
            "buttons": buttons, "clickable": clickable})
    });
    for n in 3608..=3612 {
        r.vt_deluxe(n, "Tank Setup's checkboxes apply on Return");
    }
    for n in [3613, 3614] {
        r.vt_deluxe(
            n,
            "Tank Setup's checkboxes are never greyed; one for an upgrade not bought shows a \
             refusal and unchecks",
        );
    }
    r.vt_deluxe(3615, "Deluxe's Tank Setup button rects and order");
    r.run(3616, || {
        let mut t = tank();
        add_fish(&mut t, "guppy");
        t.owned_backdrops = vec![0, 2, 4];
        t.selected_backdrop = 2;
        let mut g = Rig::open(t);
        g.step(&[VtInput::Bar(VtButton::Tank)]);
        let seq: Vec<i32> = [
            VtInput::SetupNext,
            VtInput::SetupNext,
            VtInput::SetupNext,
            VtInput::SetupPrev,
            VtInput::SetupPrev,
        ]
        .into_iter()
        .map(|i| {
            g.step(&[i]);
            g.t.selected_backdrop
        })
        .collect();
        json!({"owned": g.t.owned_backdrops, "selected_after_next_next_next_prev_prev": seq})
    });
    // The setup screen's Sell button, through the model's `sell_backdrop` on the shown one.
    r.run(3617, || {
        let mut t = tank();
        add_fish(&mut t, "guppy");
        t.owned_backdrops = vec![0, 2, 4];
        t.selected_backdrop = 2;
        let mut shells = 500;
        let mut sell = |t: &mut VirtualTank| {
            let id = t.selected_backdrop;
            t.sell_backdrop(id, &mut shells);
            json!([shells, t.owned_backdrops, t.selected_backdrop])
        };
        let a = sell(&mut t);
        let b = sell(&mut t);
        let c = sell(&mut t);
        json!({"first_sale": a, "second_sale": b, "third_attempt": c})
    });
    r.run(3618, || {
        let mut t = tank();
        add_fish(&mut t, "guppy");
        t.owned_backdrops = vec![0, 6];
        t.selected_backdrop = 6;
        let mut shells = 500;
        t.sell_backdrop(6, &mut shells);
        json!({"shells": shells, "owned": t.owned_backdrops, "selected": t.selected_backdrop})
    });
    r.run(3619, || {
        let mut g = setup_screen(true);
        g.step(&[VtInput::SetupReturn]);
        json!({"screen": view_name(g.s.view)})
    });
    // The help lines are the original's strings, found in the install's exe by the app
    // (`insaniquarium-app/src/vt_text.rs`, shared here); the sim picks which one shows.
    let texts = sexy_core::data_dir::DataDir::resolve(None)
        .ok()
        .map(|d| vt_text::VtTexts::load(d.root()));
    let spots = [
        None,
        Some(SetupSpot::Check(0)),
        Some(SetupSpot::Check(1)),
        Some(SetupSpot::Check(2)),
        Some(SetupSpot::Check(3)),
        Some(SetupSpot::Check(4)),
        Some(SetupSpot::Screensaver),
        Some(SetupSpot::Sell),
        Some(SetupSpot::Prev),
        Some(SetupSpot::Next),
    ];
    for (k, spot) in spots.into_iter().enumerate() {
        let n = 3620 + k as u32;
        match &texts {
            Some(t) if !t.help(SetupHelp::Welcome).is_empty() => {
                let t = t.clone();
                r.run(n, move || {
                    let mut g = setup_screen(true);
                    g.step(&[VtInput::SetupHover(spot)]);
                    json!({"help": t.help(g.s.setup_help())})
                });
            }
            _ => r.skip(n, Skip::AppLevel, "the help lines come from the install's exe (vt_text.rs): set INSANIQUARIUM_DATA"),
        }
    }
    r.skip(3630, Skip::AppLevel, "backdrop art is drawn by the app");
    r.skip_range(
        3631,
        3633,
        Skip::RemasterOnly,
        "remaster legacy option/pets panels",
    );
    // --- drawing ---
    r.skip_range(
        3634,
        3648,
        Skip::AppLevel,
        "sprite choice, colour layers, text wrapping and draw helpers are in vt_scene.rs",
    );
    // The art the app draws for each backdrop, by the remaster's sheet name for the
    // same picture (the remaster renames the original's aquarium3-5).
    for (id, name) in BACKDROP_NAMES.into_iter().enumerate() {
        r.run(3649 + id as u32, move || {
            let art = match super::vt_layout::vt_backdrop_images(id as i32).0 {
                "IMAGE_AQUARIUM1" => "aquarium1",
                "IMAGE_AQUARIUM2" => "aquarium2",
                "IMAGE_AQUARIUM3" => "aquarium_castle",
                "IMAGE_AQUARIUM4" => "aquarium3",
                "IMAGE_AQUARIUM5" => "aquarium4",
                "IMAGE_AQUARIUM6" => "aquarium6",
                other => other,
            };
            json!({"name": name, "art": art})
        });
    }
    r.skip(
        3655,
        Skip::RemasterOnly,
        "backdrop id 6 (Tank 5) is remaster-only",
    );
    r.skip_range(
        3656,
        3659,
        Skip::AppLevel,
        "backdrop clamp when drawing, widescreen/screensaver drawing, button highlight",
    );
    r.run(3660, || {
        let mut t = tank();
        let a = add_fish(&mut t, "guppy");
        let b = add_fish(&mut t, "oscar");
        fish_mut(&mut t, a).mood = 6;
        fish_mut(&mut t, b).mood = 0;
        let (f0, f1) = (&t.fish[0], &t.fish[1]);
        // The label text is the exe's (vt_text.rs); "" without the install.
        let mood_0 = sexy_core::data_dir::DataDir::resolve(None)
            .ok()
            .map(|d| vt_text::VtTexts::load(d.root()).mood(f1.mood_label()).to_string())
            .unwrap_or_default();
        json!({"mood_0": mood_0, "mood_6_is_top_label": matches!(mood_label(6, f0.mood_variant), MoodLabel::Top(_)),
            "has_hometown": !super::super::t70::model::texts().hometown(f0.hometown).is_empty(), "interests": f0.interests.len()})
    });
}
