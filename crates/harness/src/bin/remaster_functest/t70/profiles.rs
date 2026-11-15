//! t_70c: game data, profiles (adventure progress, bonus store) and board save.

use crate::reg::{Reg, Skip};
use insaniquarium_sim::bonus::{self, BonusScreen};
use insaniquarium_sim::game::{Game, Screen};
use insaniquarium_sim::profile::{PET_COUNT, Profile};
use serde_json::{Value, json};
use sexy_core::rand::MtRand;

/// Our pet ids (profile order) under the remaster's pet keys.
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
];

fn pet_key(id: i32) -> &'static str {
    usize::try_from(id)
        .ok()
        .and_then(|i| PET_KEYS.get(i))
        .copied()
        .unwrap_or("")
}

fn label(p: &Profile) -> String {
    format!("{}-{}", p.tank, p.level)
}

/// The level as the remaster stores it: while a bonus round is pending (our level 6)
/// it keeps the tank's last stage, "t-5".
fn remaster_level(p: &Profile) -> String {
    if p.pending_bonus() > 0 {
        format!("{}-5", p.tank)
    } else {
        label(p)
    }
}

/// `best_time`: each level's best winning time in seconds.
fn best_time(p: &Profile) -> Value {
    Value::Object(
        p.best_ticks
            .iter()
            .map(|(&(t, l), &n)| (format!("{t}-{l}"), json!(insaniquarium_sim::profile::ticks_to_seconds(n))))
            .collect(),
    )
}

/// Finish the bonus round of `tank` (profile at `tank`-6, 200 shells) with `shells` collected.
fn bonus_round(tank: i32, shells: i32) -> Profile {
    let p = Profile {
        tank,
        level: 6,
        shells: 200,
        ..Profile::default()
    };
    let mut g = Game::new_with(crate::reg::RULES, p, MtRand::new(1), MtRand::new(2));
    let Screen::BonusRound(b) = &mut g.screen else {
        panic!("no bonus round at {tank}-6")
    };
    b.round.shells = shells;
    b.round.won = true;
    for _ in 0..200 {
        if !matches!(g.screen, Screen::BonusRound(_)) {
            break;
        }
        g.step_bonus_round(&[]);
    }
    g.profile
}

fn buy_row(p: &mut Profile) -> Value {
    let ok = BonusScreen::new(p).buy(p);
    // The remaster's `pet_limit` is the Adventure pet limit (ours: `pet_slots`, capped
    // at 4 by the pet screen; the 7 is the Virtual Tank's).
    json!([ok, p.shells, p.bonus_purchases, p.adventure_pet_limit()])
}

pub fn register(r: &mut Reg) {
    // --- game data ---
    r.run(2707, || {
        let mut out = Vec::new();
        for tank in 1..=4 {
            for level in 1..=5 {
                let mut p = Profile {
                    tank,
                    level,
                    ..Profile::default()
                };
                let id = p.finish_level(tank, level);
                out.push(json!([format!("{tank}-{level}"), tank, level, pet_key(id)]));
            }
        }
        json!(out)
    });
    r.skip(
        2708,
        Skip::NoEquivalent,
        "level-string index helper; levels are (tank, level) in our Profile",
    );
    r.skip(
        2709,
        Skip::RemasterOnly,
        "background scene swap for the remaster's tank 5/6",
    );
    r.skip(
        2710,
        Skip::NoEquivalent,
        "pet ids are profile indexes (the same order the remaster uses); used by T2707",
    );
    r.skip_range(
        2711,
        2713,
        Skip::RemasterOnly,
        "tank/level display renumbering and data for the remaster's tank 5 (internal tank 6)",
    );

    // --- storage ---
    // Only the fields our Profile has: no stage `done` list, Time Trial / Challenge records,
    // pending hatch / story / final boss, or the remaster's tank-5 (`t6_*`) state.
    r.partial(2714, || {
        // A new player's progress (`players::new_profile`, the remaster's `new_progress`).
        let p = insaniquarium_sim::players::new_profile();
        json!({"level": label(&p), "shells": p.shells, "pet_limit": p.adventure_pet_limit(), "store": p.bonus_purchases,
            "final_boss_done": p.completed, "presto": p.pets[19], "best_time": best_time(&p),
            "bonuses": p.bonuses(), "pending_bonus": p.pending_bonus(), "relief": p.relief,
            "selected_pets": p.picks.iter().map(|&id| pet_key(id)).collect::<Vec<_>>(),
            "story_mask": p.story.mask, "story_extra": i32::from(p.story.extra), "story_last": p.story.last})
    });
    r.skip(
        2719,
        Skip::RemasterOnly,
        "backup of a save from before the remaster's Tank 5",
    );
    r.skip_range(
        2724,
        2729,
        Skip::RemasterOnly,
        "save migration for the remaster's Tank 5 before the final boss",
    );

    // --- adventure progress ---
    r.skip_range(
        2747,
        2748,
        Skip::RemasterOnly,
        "the remaster's stage select (unlocked / finished stage lists)",
    );
    // Each stage won in turn under the remaster rules, and each bonus round finished with
    // 100 shells per tank (`Profiles.complete_bonus`). Our profile has no stage `done`
    // list, and tank 4's bonus round leads to the final battle (5-1), not to the
    // remaster's tank 5 ("6-1").
    r.partial(2749, || {
        let mut p = insaniquarium_sim::players::new_profile();
        let mut stages = Vec::new();
        for tank in 1..=4 {
            for level in 1..=5 {
                let id = p.finish_level_rules(tank, level, true);
                let bonus = p.pending_bonus();
                let next = if bonus > 0 { String::new() } else { label(&p) };
                let mut row = vec![
                    json!(format!("{tank}-{level}")),
                    json!(pet_key(id)),
                    json!(next),
                    json!(bonus),
                    json!(remaster_level(&p)),
                    json!(bonus),
                ];
                if bonus > 0 {
                    let to = p.complete_bonus(bonus, 100 * bonus).map(|(t, l)| format!("{t}-{l}"));
                    row.push(json!(to.unwrap_or_default()));
                    row.push(json!(remaster_level(&p)));
                }
                stages.push(Value::Array(row));
            }
        }
        json!({"stages": stages, "end": {"level": remaster_level(&p), "shells": p.shells, "bonuses": p.bonuses(),
            "pets": p.pet_count(), "pending_bonus": p.pending_bonus()}})
    });
    r.skip_range(
        2750,
        2751,
        Skip::RemasterOnly,
        "stage replays and best times per stage",
    );
    // Our bonus rounds follow tanks 1-3 only (the original goes from 4-5 to the final boss).
    // "again": `complete_bonus` a second time with no shells.
    for tank in 1..=3 {
        r.run(2751 + tank as u32, move || {
            let mut p = bonus_round(tank, 250);
            let next = label(&p);
            let again = p.complete_bonus(tank, 0).map(|(t, l)| format!("{t}-{l}"));
            json!({"level": label(&p), "next": next, "shells": p.shells, "bonuses": p.bonuses(),
                "pending_bonus": p.pending_bonus(), "again": again.unwrap_or_default()})
        });
    }
    r.skip_range(
        2755,
        2757,
        Skip::RemasterOnly,
        "bonus rounds after tank 4 and the remaster's tank 5",
    );
    r.skip(
        2758,
        Skip::NoEquivalent,
        "pets are owned flags set by finish_level / the bonus screen (T2749, T2766)",
    );

    // --- bonus pet store ---
    // The remaster's offer keys: pet keys, and the two limit upgrades.
    for n in 0..7 {
        r.run(2759 + n as u32, move || {
            let o = bonus::Offer::for_purchase(n);
            let key = match o {
                bonus::Offer::Pet(id) => pet_key(id).to_string(),
                bonus::Offer::Upgrade(4) => "pet_limit_4".into(),
                bonus::Offer::Upgrade(l) => format!("vt_limit_{l}"),
                bonus::Offer::None => return json!({}),
            };
            json!({"key": key, "name": o.name(), "price": bonus::bonus_price(n)})
        });
    }
    r.run(2766, || {
        let mut p = Profile {
            shells: 200_000,
            ..Profile::default()
        };
        json!((0..7).map(|_| buy_row(&mut p)).collect::<Vec<_>>())
    });
    r.run(2767, || {
        let mut p = Profile { shells: 19_999, ..Profile::default() };
        let a = BonusScreen::new(&p).buy(&mut p);
        let mid = json!([p.shells, p.bonus_purchases]);
        p.shells = 20_000;
        let b = BonusScreen::new(&p).buy(&mut p);
        json!({"short": a, "after short": mid, "exact": b, "after exact": [p.shells, p.bonus_purchases]})
    });

    // --- tank 5, final boss, time trial, challenge ---
    r.skip_range(
        2768,
        2780,
        Skip::RemasterOnly,
        "progress through the remaster's Tank 5 (stages 6-1..6-5, its bonus run, hatch)",
    );
    r.run(2781, || {
        let mut p = Profile::default();
        let mut out = vec![];
        for dmg in [0.0, 1000.0, 1000.5, 5000.0] {
            p.record_final_boss_loss(dmg);
            out.push(p.relief);
        }
        for _ in 0..30 {
            p.record_final_boss_loss(2000.0);
        }
        out.push(p.relief);
        json!(out)
    });
    r.skip(2782, Skip::NotInPort, "final-boss replay record (most pets saved) and pending_final_boss; finish_level(5, 1) gives Presto and 5000 shells and moves on to 5-2");
    r.skip_range(
        2783,
        2793,
        Skip::NotInPort,
        "Time Trial and Challenge modes are not built",
    );
}
