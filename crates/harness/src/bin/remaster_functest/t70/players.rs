//! t_70c: named players (the remaster's `Profiles` roster) and the level save
//! (`BoardSave`), against `players.rs` / `level_save.rs`
//! (`docs/remaster-port/players.md`).
//!
//! The remaster writes one `profiles.json`; we keep a roster text plus one profile text
//! per player (the app writes the files, `players_store.rs`). Where a remaster test reads
//! the file back ("saved"), ours round-trips those texts through their parsers.

use crate::reg::{Reg, Skip};
use insaniquarium_sim::game::Game;
use insaniquarium_sim::level_save::{LevelLog, LevelSave};
use insaniquarium_sim::players::{Roster, can_transfer};
use insaniquarium_sim::profile::Profile;
use serde_json::{Value, json};
use sexy_core::rand::MtRand;

fn names(r: &Roster) -> Vec<String> {
    r.players.iter().map(|p| p.name.clone()).collect()
}

/// What the app writes: the roster text and each player's profile text.
fn disk(r: &Roster) -> (String, Vec<String>) {
    (
        r.to_text(),
        r.players.iter().map(|p| p.profile.to_text()).collect(),
    )
}

/// Read [`disk`] back as the app does (roster, then each player's profile by order).
fn reload(d: &(String, Vec<String>)) -> Roster {
    let mut r = Roster::parse(&d.0).unwrap_or_default();
    for (p, t) in r.players.iter_mut().zip(&d.1) {
        if let Some(prof) = Profile::parse(t) {
            p.profile = prof;
        }
    }
    r
}

fn saved_active(r: &Roster) -> String {
    reload(&disk(r)).active_name().to_string()
}

/// The remaster's `H.prof_begin`: a fresh, unsaved roster.
fn fresh() -> Roster {
    Roster::default()
}

fn with(names: &[&str]) -> Roster {
    let mut r = fresh();
    for n in names {
        r.create(n);
    }
    r
}

fn shells(r: &mut Roster) -> &mut i32 {
    let a = r.active;
    &mut r.players[a].profile.shells
}

fn label(p: &Profile) -> String {
    format!("{}-{}", p.tank, p.level)
}

/// A started level played for `ticks` board steps (no inputs), as a running game.
fn live(tank: i32, level: i32, ticks: u32) -> Game {
    let p = Profile {
        tank,
        level,
        ..Profile::default()
    };
    let mut g = Game::new_with(crate::reg::RULES, p, MtRand::new(77), MtRand::new(77 ^ 0x5eed));
    for _ in 0..ticks {
        g.step_tank(&[]);
    }
    g
}

fn board_digest(g: &Game) -> Option<u64> {
    g.board().map(insaniquarium_sim::level_save::digest)
}

/// T2799–T2801: save after 400 ticks, write and read the text, resume in a new game,
/// then play both 300 more ticks.
fn live_round_trip(tank: i32, level: i32) -> Value {
    let mut a = live(tank, level, 400);
    let Some(save) = a.level_save() else {
        return json!({"ok": false});
    };
    let text = save.to_text();
    let back = LevelSave::parse(&text);
    let ok = back.is_some();
    let mut out = json!({"ok": ok});
    if let Some(back) = back {
        let mut b = Game::menu(Profile::default());
        b.resume_level(&back);
        let same0 = board_digest(&a).is_some() && board_digest(&a) == board_digest(&b);
        for _ in 0..300 {
            a.step_tank(&[]);
            b.step_tank(&[]);
        }
        let same1 = board_digest(&a).is_some() && board_digest(&a) == board_digest(&b);
        // The resumed board's generator: draws since the level's seed.
        let draws = b.board().map(|bd| super::draws(77, &bd.rng));
        out = json!({"ok": ok, "level": format!("{}-{}", back.tank, back.level),
            "same after load": same0, "same after 300 more ticks": same1, "draws": draws});
    }
    out
}

pub fn register(r: &mut Reg) {
    // --- storage ---
    // "file written": the app writes players.txt only once something changes (players_store.rs).
    r.partial(2715, || {
        let r = fresh();
        json!({"names": names(&r), "active": r.active_name(), "placeholder": r.placeholder,
            "level": label(&r.active_player().profile)})
    });
    r.skip(
        2716,
        Skip::AppLevel,
        "reading the roster once at startup is the app's (players_store.rs)",
    );
    // Our roster text has ids, not a JSON record list: blank and malformed player lines are
    // skipped and the active player is found by id (the remaster: by name, any case).
    r.partial(2717, || {
        let text = "version=1\nactive=2\nplaceholder=0\nnext_id=3\n\
                    player=1 Al\nplayer=2 Bea\nplayer=3    \njunk\nplayer=4\n";
        let mut d = (text.to_string(), Vec::new());
        let mut al = Profile {
            tank: 2,
            level: 3,
            shells: 950,
            ..Profile::default()
        };
        al.pets[0] = true;
        d.1.push(al.to_text());
        d.1.push(
            Profile {
                tank: 1,
                level: 2,
                ..Profile::default()
            }
            .to_text(),
        );
        let r = reload(&d);
        json!({"names": names(&r), "placeholder": r.placeholder,
            "current level": label(&r.active_player().profile)})
    });
    r.run(2718, || {
        let r = Roster::parse("version=1\nactive=99\nplayer=1 Al\nplayer=2 Bea\n").unwrap();
        json!(r.active_name())
    });
    r.run(2720, || {
        let r = Roster::parse("[1, 2, 3]").unwrap_or_default();
        json!([names(&r), r.placeholder])
    });
    r.skip(
        2721,
        Skip::AppLevel,
        "dev starts (--level, --no-save) use a session-only player in the app (players_store.rs)",
    );
    r.run(2722, || {
        let mut r = with(&["Al", "Bea"]);
        *shells(&mut r) = 777;
        let d = disk(&r);
        let back = reload(&d);
        json!({"active": back.active_name(), "names": names(&back),
            "bea shells": back.players[1].profile.shells, "al level": label(&back.players[0].profile),
            "reloaded": [names(&back), back.active_name(), back.active_player().profile.shells]})
    });
    r.skip(
        2723,
        Skip::NoEquivalent,
        "the remaster's JSON int/float bug on its bonus and challenge lists; our profile keeps \
         no such lists (Profile text round trip: profile.rs tests)",
    );

    // --- create / select / rename / delete ---
    r.run(2730, || {
        let mut r = fresh();
        let ok = r.create("Lettie");
        json!({"ok": ok, "names": names(&r), "active": r.active_name(), "placeholder": r.placeholder,
            "saved": saved_active(&r), "shells": r.active_player().profile.shells})
    });
    r.run(2731, || {
        let mut r = with(&["Al"]);
        *shells(&mut r) = 999;
        r.create("Bea");
        json!({"names": names(&r), "active": r.active_name(), "new shells": r.active_player().profile.shells})
    });
    r.run(2732, || {
        let r = with(&["   Spacey  ", "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789"]);
        json!(names(&r))
    });
    r.run(2733, || {
        let mut r = with(&["Al"]);
        json!({"blank": r.create(""), "spaces": r.create("    "), "same": r.create("Al"),
            "other case": r.create("AL"), "padded": r.create(" al "), "names": names(&r)})
    });
    r.run(2734, || {
        let mut r = fresh();
        let ok = r.create("aa");
        json!([ok, names(&r), r.placeholder])
    });
    r.run(2735, || {
        let mut r = with(&["Al", "Bea"]);
        r.select("AL");
        let a = r.active_name().to_string();
        let saved = saved_active(&r);
        r.select("Nobody");
        json!({"after select": a, "saved": saved, "after unknown": r.active_name()})
    });
    r.run(2736, || {
        let mut r = fresh();
        r.select("AA");
        let ph = r.placeholder;
        r.create("Bea");
        json!({"placeholder": ph, "names after creating another": names(&r)})
    });
    r.run(2737, || {
        let mut r = with(&["Al"]);
        *shells(&mut r) = 4321;
        let ok = r.rename("al", "  Alfred  ");
        let saved = reload(&disk(&r)).players[0].name.clone();
        json!({"ok": ok, "names": names(&r), "active": r.active_name(),
            "shells": r.active_player().profile.shells, "saved": saved})
    });
    r.run(2738, || {
        let mut r = with(&["Al", "Bea"]);
        let ok = r.rename("Al", "Alan");
        json!({"ok": ok, "names": names(&r), "active": r.active_name()})
    });
    r.run(2739, || {
        let mut r = with(&["Al", "Bea"]);
        json!({"unknown": r.rename("Zed", "Zoe"), "blank": r.rename("Al", "   "),
            "taken": r.rename("Al", "BEA"), "case only": r.rename("Al", "AL"),
            "long": r.rename("Bea", "ABCDEFGHIJKLMNOPQRSTUVWXYZ"), "names": names(&r)})
    });
    r.run(2740, || {
        let mut r = with(&["Al", "Bea", "Cy"]);
        r.delete("bea");
        let saved = reload(&disk(&r)).players.len();
        json!({"names": names(&r), "active": r.active_name(), "saved": saved})
    });
    r.run(2741, || {
        let mut r = with(&["Al", "Bea", "Cy"]);
        r.delete("Cy");
        json!({"names": names(&r), "active": r.active_name()})
    });
    r.run(2742, || {
        let mut r = with(&["Al"]);
        *shells(&mut r) = 5000;
        r.delete("Al");
        let mut o = json!({"names": names(&r), "active": r.active_name(),
            "shells": r.active_player().profile.shells, "placeholder": r.placeholder});
        r.create("Bea");
        o["names after creating a new profile"] = json!(names(&r));
        o
    });
    r.run(2743, || {
        let mut r = with(&["Al"]);
        r.delete("Zed");
        json!([names(&r), r.active_name()])
    });

    // --- shell transfer ---
    // "no level": a saved profile without a level isn't a save; the app gives that player
    // a new profile (`players_store.rs` `load`).
    r.run(2744, || {
        let at = |tank, level, completed| {
            can_transfer(&Profile {
                tank,
                level,
                completed,
                ..Profile::default()
            })
        };
        let no_level =
            Profile::parse("shells=500\n").unwrap_or_else(insaniquarium_sim::players::new_profile);
        json!({"1-1": at(1, 1, false), "1-5": at(1, 5, false), "2-1": at(2, 1, false),
            "4-5": at(4, 5, false), "5-1": at(5, 1, false), "6-3": at(6, 3, false),
            "1-1 after final boss": at(1, 1, true), "no level": can_transfer(&no_level)})
    });
    r.run(2745, || {
        let mut r = with(&["Al", "Bea"]);
        *shells(&mut r) = 1000;
        let ok = r.transfer_shells("al", 300).is_ok();
        let all = r.transfer_shells("Al", 700).is_ok();
        let saved = reload(&disk(&r)).players[0].profile.shells;
        json!({"ok": ok, "all": all, "bea": r.active_player().profile.shells,
            "al": r.players[0].profile.shells, "saved al": saved})
    });
    r.run(2746, || {
        let mut r = with(&["Al", "Bea"]);
        json!({"self": r.transfer_shells("Bea", 10).is_ok(), "unknown": r.transfer_shells("Zed", 10).is_ok(),
            "zero": r.transfer_shells("Al", 0).is_ok(), "negative": r.transfer_shells("Al", -5).is_ok(),
            "too many": r.transfer_shells("Al", 201).is_ok(), "bea": r.active_player().profile.shells,
            "al": r.players[0].profile.shells})
    });

    // --- board save ---
    r.skip(
        2794,
        Skip::AppLevel,
        "save file naming: the app keeps players/<id>/level.txt by player id (players_store.rs)",
    );
    r.skip(
        2795,
        Skip::AppLevel,
        "level file exists/read/delete is the app's (players_store.rs); parsing: T2803",
    );
    r.skip_range(
        2796,
        2797,
        Skip::NoEquivalent,
        "the remaster's generic Variant serialiser; our save is the level's start plus its \
         inputs (level_save.rs), checked by T2798-T2801",
    );
    // Our save keeps both MT streams' full state (the start streams of the level).
    r.run(2798, || {
        let mut rng = MtRand::new(2024);
        for _ in 0..700 {
            rng.next_u31();
        }
        let log = LevelLog::new(&Profile::default(), &rng, &MtRand::new(5));
        let save = LevelSave {
            tank: 1,
            level: 1,
            log,
            digest: 0,
        };
        let back = LevelSave::parse(&save.to_text()).expect("parses");
        let mut got = back.log.rng.clone();
        let next: Vec<u32> = (0..5).map(|_| got.next_u31()).collect();
        let draws = super::draws(2024, &got);
        let first = back.log.global_rng.clone().next_u31();
        json!({"is generator": true, "next five": next, "draws": draws, "nested first": first})
    });
    // "digest" is the remaster's MD5 of the JSON of its board dictionary (NativeTank's
    // field names and layout); our Board is another structure, so it has no counterpart.
    for (n, t, l) in [(2799, 1, 1), (2800, 2, 3), (2801, 4, 5)] {
        r.partial(n, move || live_round_trip(t, l));
    }
    r.skip(
        2802,
        Skip::AppLevel,
        "one level file per player id is the app's (players_store.rs; PlayerEvent::Switched)",
    );
    r.run(2803, || {
        let g = live(1, 1, 20);
        let good = g.level_save().expect("saveable").to_text();
        let cases = [
            ("version 2", good.replace("version=1", "version=2")),
            ("no version", good.replace("version=1\n", "")),
            ("a number", "42".to_string()),
            ("a list", "[1, 2]".to_string()),
        ];
        let mut o = serde_json::Map::new();
        for (k, text) in cases {
            let read = match LevelSave::parse(&text) {
                Some(s) => json!({"level": format!("{}-{}", s.tank, s.level)}),
                None => json!({}),
            };
            o.insert(k.into(), json!([true, read]));
        }
        Value::Object(o)
    });
    r.skip(
        2804,
        Skip::NoEquivalent,
        "untagged data and dangling references in the remaster's serialiser",
    );
}
