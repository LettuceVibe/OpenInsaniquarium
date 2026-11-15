//! t_70a: the Virtual Tank's persistent model (`virtual_tank.rs`).

use super::store::{fish_offer, offer_json};
use super::{digest, obj};
use crate::reg::{Reg, Skip};
use insaniquarium_sim::virtual_tank::{
    self as vt, BuyError, DropEvent, MoodLabel, Species, VirtualTank, VtFish, mood_label,
};

use crate::vt_text;

/// The install exe's Virtual Tank texts (empty without it).
pub(crate) fn texts() -> &'static vt_text::VtTexts {
    use std::sync::OnceLock;
    static TEXTS: OnceLock<vt_text::VtTexts> = OnceLock::new();
    TEXTS.get_or_init(|| {
        sexy_core::data_dir::DataDir::resolve(None)
            .map(|d| vt_text::VtTexts::load(d.root()))
            .unwrap_or_default()
    })
}

/// A mood label's text from the install's exe ("" without it).
fn mood_text(l: MoodLabel) -> String {
    texts().mood(l).to_string()
}
use insaniquarium_sim::vt_bio;
use insaniquarium_sim::vt_store::{self, FishOffer, Offer, OfferKind, Upgrade};
use serde_json::{Value, json};
use sexy_core::rand::MtRand;

/// The remaster test's species order (`KEYS`).
const KEYS: [Species; 10] = [
    Species::Guppy,
    Species::Carnivore,
    Species::Starcatcher,
    Species::Guppycruncher,
    Species::Beetlemuncher,
    Species::Breeder,
    Species::Ultravore,
    Species::BiFish,
    Species::BallFish,
    Species::SylvesterFish,
];

/// `H.vstate()`: a new tank with store seed 12345.
fn vstate() -> VirtualTank {
    VirtualTank::new(12345)
}

/// `H.vfish(t, key)`: a fish bought for 100 on day 100 with a fixed bio, added to the tank.
fn vfish(t: &mut VirtualTank, s: Species, edit: impl FnOnce(&mut VtFish)) -> u32 {
    let mut f = t.new_fish(&FishOffer::plain(s), 100, 100, &mut MtRand::new(1));
    f.hometown = 1;
    f.interests = [0, 1, 2];
    f.mood_variant = 0;
    edit(&mut f);
    let id = f.id;
    t.fish.push(f);
    id
}

/// Place a fish by the remaster's record position (its centre; ours is the body's top-left).
fn at(f: &mut VtFish, cx: i32, cy: i32) {
    let h = f.species.half_size();
    f.x = cx - h;
    f.y = cy - h;
}

fn fish(t: &mut VirtualTank, id: u32) -> &mut VtFish {
    t.fish_mut(id).unwrap()
}

/// A drop event as the remaster reports it.
fn ev(e: &DropEvent) -> Value {
    json!({"type": if e.larva { "larva" } else { "shell" }, "x": e.x, "y": e.y, "shells": e.shells})
}

fn evs(v: &[DropEvent]) -> Value {
    json!(v.iter().map(ev).collect::<Vec<_>>())
}

fn hex(c: &[u8; 3]) -> String {
    format!("{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

/// A fish record in the remaster's key names (fields we have).
fn record(f: &VtFish) -> Value {
    json!({
        "id": f.id, "born": f.born, "key": f.species.key(), "type": f.species.class_id(), "name": f.name,
        "purchasePrice": f.purchase_price, "trait": f.variant, "rare": f.rare, "seed": f.seed, "colors": f.colors,
        "sid": f.sid, "f0": f.f0, "f104": f.f104, "f110": f.f110, "feedsToday": f.feeds_today,
        "totalFeeds": f.total_feeds, "mood": f.mood, "lastReconciledDay": f.last_reconciled_day,
        "careDayAnchor": f.care_day_anchor, "stage": f.stage, "growthProgress": f.growth_progress,
        "growthThreshold": f.growth_threshold, "dropCounter": f.drop_counter, "dropBaseline": f.drop_baseline,
        "pentaFeedCounter": f.penta_feeds, "hidden": f.hidden,
        "x": f64::from(f.centre().0), "y": f64::from(f.centre().1),
        "special": f.special, "vx": f.vx, "vy": f.vy, "frame": f.frame, "ticks": f.ticks,
    })
}

/// `{"ok": ...}` of a purchase, with the refusal's reason.
fn ok(r: Result<Option<u32>, BuyError>) -> Value {
    match r {
        Ok(_) => json!({"ok": true}),
        Err(e) => json!({"ok": false, "reason": e.reason()}),
    }
}

fn guppy_offer(price: i32) -> Offer {
    Offer {
        kind: OfferKind::Fish(FishOffer::plain(Species::Guppy)),
        price,
    }
}

fn upgrade_offer(u: Upgrade) -> Offer {
    Offer {
        kind: OfferKind::Upgrade(u),
        price: u.price(),
    }
}

fn backdrop_offer(id: i32) -> Offer {
    Offer {
        kind: OfferKind::Backdrop(id),
        price: vt::BACKDROP_PRICE,
    }
}

/// `petCounters`, by the pet's profile id (the remaster keys them by pet
/// key; the harness compares the id-keyed counts of the new-tank test).
fn pet_counters(t: &VirtualTank) -> Value {
    let m: serde_json::Map<String, Value> =
        t.pet_counters.iter().map(|&(p, c)| (p.to_string(), json!(c))).collect();
    Value::Object(m)
}

fn upgrades_json(t: &VirtualTank) -> Value {
    let u = t.upgrades;
    json!({"bubbulator": u.bubbulator, "alien_attractor": u.alien_attractor, "food_upgrade": u.food_upgrade})
}

/// One feed row `[ok, shells, feedsToday, mood, totalFeeds]`. A meal pays
/// no shells in Deluxe; a Starcatcher's star counts toward its every-3rd
/// 5-shell drop whether or not the meal is credited.
fn feed_row(f: &mut VtFish, day: i64, nutrition: i32) -> Value {
    let r = f.feed(day, nutrition);
    let star = f.species == Species::Starcatcher && f.star_eaten();
    json!([
        r.is_some(),
        if star { 5 } else { 0 },
        f.feeds_today,
        f.mood,
        f.total_feeds
    ])
}

pub fn register(r: &mut Reg) {
    // --- food ---
    r.run(2473, || {
        obj(KEYS.map(|s| (s.key().to_string(), json!(s.food_option()))))
    });
    r.run(2474, || {
        let mut t = vstate();
        let mut opt = |s: Species, f0: i32| {
            let id = vfish(&mut t, s, |f| f.f0 = f0);
            fish(&mut t, id).food_option()
        };
        let mut v = obj([1000, 1005, 1006, 5, 3, 4].map(|d| (d.to_string(), json!(opt(Species::Guppy, d)))));
        v["6 on gekko (Cookie)"] = json!(opt(Species::Beetlemuncher, 6));
        v["0 on ultra"] = json!(opt(Species::Ultravore, 0));
        v
    });
    r.skip(
        2475,
        Skip::NoEquivalent,
        "VM eats has no separate counterpart; the per-species food option is T2473",
    );
    r.run(2476, || {
        let mut t = vstate();
        use Species::*;
        for s in [BallFish, Guppy, Ultravore, Carnivore, Guppycruncher, Starcatcher, Breeder, SylvesterFish, Beetlemuncher] {
            vfish(&mut t, s, |_| {});
        }
        let mut g = vstate();
        vfish(&mut g, Guppy, |_| {});
        vfish(&mut g, Breeder, |_| {});
        json!({"mixed": t.feed_options(), "guppies+breeder only": g.feed_options(), "empty tank": vstate().feed_options()})
    });

    // --- colours (the palette tables; picking a colour is app drawing) ---
    r.run(2477, || {
        json!({"A": vt_bio::GUPPY_A.iter().take(30).map(hex).collect::<Vec<_>>(),
            "B": vt_bio::GUPPY_B.iter().take(30).map(hex).collect::<Vec<_>>()})
    });
    r.run(2478, || {
        let l = |p: &[[u8; 3]]| p.iter().take(12).map(hex).collect::<Vec<_>>();
        json!({"A": l(vt_bio::CARNIVORE_A), "B": l(vt_bio::CARNIVORE_B), "C": l(vt_bio::CARNIVORE_C)})
    });
    r.skip_range(
        2479,
        2481,
        Skip::AppLevel,
        "variant colour choice (seed wrap, own colours) is in insaniquarium-app vt_scene.rs",
    );

    // --- state ---
    r.run(2482, || {
        let t = VirtualTank::new(12345);
        let s = t.settings;
        json!({
            "fish": [], "next_id": t.next_id, "ownedBackdrops": t.owned_backdrops, "pets": t.pets,
            "runtime": {"alienCountdown": t.alien_countdown, "bubbulatorCounter": t.bubbulator_counter,
                "activeAlien": t.active_alien, "alienEffect": t.alien_effect},
            "petCounters": pet_counters(&t),
            "selectedBackdrop": t.selected_backdrop, "upgrades": upgrades_json(&t),
            "settings": {"alienAttractor": s.alien_attractor, "allowShellDrops": s.allow_shell_drops,
                "alwaysShowHungry": s.always_show_hungry, "showBubbulator": s.show_bubbulator, "showNames": s.show_names},
        })
    });
    r.run(2483, || {
        let mut t = vstate();
        let a = t.capacity();
        t.upgrades.bubbulator = true;
        json!([a, t.capacity()])
    });

    // --- days ---
    r.run(2484, || {
        let noon = 19797 * 86_400 + 43_200;
        let day = vt::day_number(noon, 0);
        json!({"date": vt::purchase_date(day), "next": vt::purchase_date(day + 1), "prev": vt::purchase_date(day - 15)})
    });
    r.skip(
        2485,
        Skip::AppLevel,
        "the sim never reads the clock; the app passes the day in (vt_save::today)",
    );
    r.skip_range(
        2486,
        2487,
        Skip::NoEquivalent,
        "day key / FNV hash belong to the remaster's dead legacy daily offers (virtual-tank.md §4)",
    );

    // --- mood ---
    r.run(2488, || {
        json!((-1..9).map(|m| mood_text(mood_label(m, 0))).collect::<Vec<_>>())
    });
    r.run(2489, || {
        json!((0..7).map(|v| mood_text(mood_label(6, v))).collect::<Vec<_>>())
    });
    r.run(2490, || {
        obj([0, 4320, 4400, 4519, 9999].map(|b| {
            (
                b.to_string(),
                json!((0..9).map(|m| vt::drop_interval(b, m)).collect::<Vec<_>>()),
            )
        }))
    });
    r.run(2491, || {
        json!([vt::drop_interval(4320, -1), vt::drop_interval(4320, -3)])
    });

    // --- legacy daily offers (dead code in the remaster) and the real store layout ---
    r.skip_range(2492, 2499, Skip::NoEquivalent, "VM daily_offers/_weighted are dead code in the remaster (virtual-tank.md §4); the store used is VS build (T2641-T2673)");
    r.run(2500, || {
        let mut t = vstate();
        t.upgrades.bubbulator = true;
        t.owned_backdrops = vec![0, 3];
        vfish(&mut t, Species::Guppy, |f| f.sid = 0);
        vfish(&mut t, Species::Carnivore, |_| {});
        let s = vt_store::build(110, t.store_seed, &t.upgrades, &t.owned_backdrops, &t.owned_specials());
        let name = match &s.slots[6].kind {
            OfferKind::Fish(f) => f.name.clone(),
            _ => String::new(),
        };
        json!({"left": 3, "top": 4, "digest": digest(&super::store::layout_json(&s)), "upgrade": offer_json(&s.slots[2]),
            "backdrop": offer_json(&s.slots[7]), "special": name})
    });

    // --- fish bio ---
    r.run(2501, || {
        // The bio strings are the exe's (vt_text.rs); "" without the install.
        let t = texts();
        json!({"hometowns": vt_bio::HOMETOWN_COUNT, "interests": vt_bio::INTEREST_COUNT, "first": t.hometown(0),
            "second": t.hometown(1), "interest0": t.interest(0)})
    });
    r.run(2502, || {
        let mut t = vstate();
        let mut rng = MtRand::new(7);
        let good = (0..200).all(|_| {
            let f = t.new_fish(&FishOffer::plain(Species::Guppy), 25, 100, &mut rng);
            let i = f.interests;
            let h = f.hometown as usize;
            (1..vt_bio::HOMETOWN_COUNT).contains(&h)
                && i[0] != i[1]
                && i[0] != i[2]
                && i[1] != i[2]
                && i.iter()
                    .all(|&v| (0..vt_bio::INTEREST_COUNT as i32).contains(&v))
                && (0..1000).contains(&f.mood_variant)
        });
        json!(good)
    });
    r.run(2503, || {
        let mut t = vstate();
        let id = vfish(&mut t, Species::Guppy, |_| {});
        json!([0, 1, 3, 374].map(|h| {
            let f = fish(&mut t, id);
            f.hometown = h;
            texts().hometown(f.hometown).to_string()
        }))
    });
    r.run(2504, || {
        let mut t = vstate();
        let id = vfish(&mut t, Species::Guppy, |_| {});
        json!([[0, 1, 2], [330, 100, 7]].map(|i| {
            let f = fish(&mut t, id);
            f.interests = i;
            texts().likes(f.interests)
        }))
    });

    // --- names (backdrop 6 "Tank 5" and an unknown species have no counterpart) ---
    r.partial(2505, || {
        let mut v = obj([
            Upgrade::Bubbulator,
            Upgrade::AlienAttractor,
            Upgrade::FoodUpgrade,
        ]
        .map(|u| {
            (
                super::store::upgrade_id(u).to_string(),
                json!(upgrade_offer(u).name()),
            )
        }));
        for b in 0..6 {
            v[format!("backdrop {b}")] = json!(backdrop_offer(b).name());
        }
        for s in KEYS {
            v[s.key()] = json!(fish_offer(FishOffer::plain(s)).name());
        }
        v
    });

    // --- new fish ---
    r.skip(2506, Skip::NoEquivalent, "records have no velocity (motion is the Board's); ids, positions and thresholds are compared in T2507/T2508");
    r.run(2507, || {
        record(&vstate().new_fish(
            &FishOffer::plain(Species::Guppy),
            25,
            77,
            &mut MtRand::new(1),
        ))
    });
    r.run(2508, || {
        let mut t = vstate();
        t.next_id = 4;
        let o = fish_offer(vt_store::special_fish(&mut MtRand::new(1), 0));
        let OfferKind::Fish(f) = &o.kind else {
            unreachable!()
        };
        record(&t.new_fish(f, o.price, 77, &mut MtRand::new(1)))
    });
    r.skip(
        2509,
        Skip::NoEquivalent,
        "species is an enum: there is no unknown species to name",
    );

    // --- day rollover ---
    r.run(2510, || {
        let mut t = vstate();
        let id = vfish(&mut t, Species::Carnivore, |_| {});
        let f = fish(&mut t, id);
        for _ in 0..3 {
            f.feed(100, 0);
        }
        let before = json!([f.mood, f.feeds_today, f.care_day_anchor]);
        f.reconcile(101);
        json!({"before": before, "after": [f.mood, f.feeds_today, f.last_reconciled_day, f.care_day_anchor]})
    });
    r.run(2511, || {
        let mut t = vstate();
        let id = vfish(&mut t, Species::Carnivore, |f| f.feeds_today = 2);
        let f = fish(&mut t, id);
        f.reconcile(100);
        f.reconcile(90);
        json!([f.mood, f.feeds_today, f.last_reconciled_day])
    });
    for (i, gap) in [1, 2, 3, 4, 5, 10].into_iter().enumerate() {
        r.run(2512 + i as u32, move || {
            let mut t = vstate();
            let id = vfish(&mut t, Species::Carnivore, |_| {});
            let f = fish(&mut t, id);
            f.reconcile(100 + gap);
            json!({"mood": f.mood, "label": mood_text(mood_label(f.mood, 0)), "feedsToday": f.feeds_today})
        });
    }
    r.run(2518, || {
        let mut t = vstate();
        let a = vfish(&mut t, Species::Carnivore, |f| f.mood = 6);
        let b = vfish(&mut t, Species::Carnivore, |f| f.mood = 6);
        let daily: Vec<i32> = [101, 102, 103, 104]
            .map(|d| {
                let f = fish(&mut t, a);
                f.reconcile(d);
                f.mood
            })
            .to_vec();
        fish(&mut t, b).reconcile(104);
        json!({"visited daily": daily, "visited once on day 4": fish(&mut t, b).mood})
    });
    r.run(2519, || {
        let mut t = vstate();
        vfish(&mut t, Species::Carnivore, |f| f.feeds_today = 3);
        vfish(&mut t, Species::Guppy, |f| (f.feeds_today, f.mood) = (1, 5));
        vfish(&mut t, Species::Starcatcher, |f| f.mood = 0);
        t.reconcile_all(103);
        json!(
            t.fish
                .iter()
                .map(|f| json!([f.mood, f.feeds_today, f.last_reconciled_day]))
                .collect::<Vec<_>>()
        )
    });

    // --- shells ---
    r.run(2520, || {
        let mut t = vstate();
        obj(KEYS.map(|s| {
            let id = vfish(&mut t, s, |_| {});
            let row: Vec<i32> = (0..5)
                .map(|st| {
                    let f = fish(&mut t, id);
                    f.stage = st;
                    f.shell_value()
                })
                .collect();
            (s.key().to_string(), json!(row))
        }))
    });

    // --- feeding ---
    r.run(2521, || {
        let mut t = vstate();
        let id = vfish(&mut t, Species::Carnivore, |_| {});
        json!(
            (0..4)
                .map(|_| feed_row(fish(&mut t, id), 100, 0))
                .collect::<Vec<_>>()
        )
    });
    r.run(2522, || {
        let mut t = vstate();
        let id = vfish(&mut t, Species::Carnivore, |f| f.mood = 0);
        let f = fish(&mut t, id);
        json!(
            (100..109)
                .map(|d| {
                    for _ in 0..3 {
                        f.feed(d, 0);
                    }
                    f.mood
                })
                .collect::<Vec<_>>()
        )
    });
    for nut in 0..4 {
        r.run(2523 + nut as u32, move || {
            let mut t = vstate();
            let id = vfish(&mut t, Species::Guppy, |_| {});
            let f = fish(&mut t, id);
            let mut ups = Vec::new();
            let mut d = 100;
            while f.stage < 2 && d < 200 {
                for _ in 0..3 {
                    let s0 = f.stage;
                    f.feed(d, nut);
                    if f.stage != s0 {
                        ups.push(json!({"feeds": f.total_feeds, "day": d - 99, "stage": f.stage}));
                    }
                }
                d += 1;
            }
            json!(ups)
        });
    }
    r.run(2527, || {
        let mut t = vstate();
        obj([
            Species::Carnivore,
            Species::Breeder,
            Species::BallFish,
            Species::SylvesterFish,
        ]
        .map(|s| {
            let id = vfish(&mut t, s, |_| {});
            let f = fish(&mut t, id);
            for _ in 0..3 {
                f.feed(100, 3);
            }
            (s.key().to_string(), json!([f.stage, f.growth_progress]))
        }))
    });
    r.run(2528, || {
        let mut t = vstate();
        let id = vfish(&mut t, Species::Starcatcher, |_| {});
        let f = fish(&mut t, id);
        json!(
            [100, 101]
                .map(|d| {
                    [0; 3].map(|_| {
                        f.feed(d, 0);
                        if f.star_eaten() { 5 } else { 0 }
                    })
                })
                .concat()
        )
    });

    // --- buying and selling ---
    let rng = || MtRand::new(1);
    r.run(2529, move || {
        let mut t = vstate();
        let mut shells = 200;
        t.buy(&guppy_offer(25), &mut shells, 100, &mut rng()).unwrap();
        let f = &t.fish[0];
        json!({"shells": shells, "fish": t.fish.len(), "id": f.id, "born": f.born, "paid": f.purchase_price})
    });
    r.run(2530, move || {
        let mut t = vstate();
        let mut shells = 24;
        json!(
            [
                guppy_offer(25),
                upgrade_offer(Upgrade::Bubbulator),
                backdrop_offer(2)
            ]
            .map(|o| ok(t.buy(&o, &mut shells, 100, &mut rng())))
        )
    });
    r.run(2531, move || {
        let mut t = vstate();
        let mut shells = 25;
        let ok = t
            .buy(&guppy_offer(25), &mut shells, 100, &mut rng())
            .is_ok();
        json!([ok, shells])
    });
    for (i, u) in [
        Upgrade::Bubbulator,
        Upgrade::AlienAttractor,
        Upgrade::FoodUpgrade,
    ]
    .into_iter()
    .enumerate()
    {
        r.run(2532 + i as u32, move || {
            let mut t = vstate();
            let mut shells = 100_000;
            t.buy(&upgrade_offer(u), &mut shells, 100, &mut rng()).unwrap();
            let again = ok(t.buy(&upgrade_offer(u), &mut shells, 100, &mut rng()));
            json!({"price": u.price(), "shells": shells, "upgrades": upgrades_json(&t), "showBubbulator": t.settings.show_bubbulator,
                "alienAttractor": t.settings.alien_attractor, "capacity": t.capacity(), "again": again})
        });
    }
    r.run(2535, move || {
        let mut t = vstate();
        let mut shells = 50_000;
        t.buy(&backdrop_offer(4), &mut shells, 100, &mut rng()).unwrap();
        let ok = t.buy(&backdrop_offer(2), &mut shells, 100, &mut rng()).is_ok();
        let _ = t.buy(&backdrop_offer(2), &mut shells, 100, &mut rng());
        json!({"owned": t.owned_backdrops, "selected": t.selected_backdrop, "shells": shells, "ok": ok})
    });
    r.run(2536, move || {
        let mut t = vstate();
        let mut shells = 100_000;
        for _ in 0..10 {
            let _ = t.buy(&guppy_offer(25), &mut shells, 100, &mut rng());
        }
        let full = ok(t.buy(&guppy_offer(25), &mut shells, 100, &mut rng()));
        let _ = t.buy(
            &upgrade_offer(Upgrade::Bubbulator),
            &mut shells,
            100,
            &mut rng(),
        );
        let n = (0..15)
            .filter(|_| {
                t.buy(&guppy_offer(25), &mut shells, 100, &mut rng())
                    .is_ok()
            })
            .count();
        json!({"full": full, "bought after bubbulator": n, "fish": t.fish.len(), "shells": shells})
    });
    r.run(2537, || {
        let mut t = vstate();
        let mut shells = 10;
        let a = vfish(&mut t, Species::Ultravore, |f| f.purchase_price = 10_000);
        vfish(&mut t, Species::Guppy, |_| {});
        t.sell(a, &mut shells, 100 * 86_400);
        json!({"shells": shells, "left": t.fish.len()})
    });
    r.run(2538, || {
        let mut t = vstate();
        let mut shells = 0;
        let a = vfish(&mut t, Species::Guppy, |f| f.purchase_price = 0);
        t.sell(a, &mut shells, 100 * 86_400);
        json!(shells)
    });
    r.run(2539, || {
        let mut t = vstate();
        t.owned_backdrops = vec![0, 2, 4];
        t.selected_backdrop = 4;
        let mut shells = 0;
        let ok = t.sell_backdrop(4, &mut shells);
        let st1 = json!([t.owned_backdrops, t.selected_backdrop, shells]);
        let ok2 = t.sell_backdrop(2, &mut shells);
        json!({"sold selected": [ok, st1], "sold unselected": [ok2, t.owned_backdrops, t.selected_backdrop, shells]})
    });
    r.run(2540, || {
        let mut shells = 0;
        let mut t = vstate();
        let last = t.sell_backdrop(0, &mut shells);
        t.owned_backdrops = vec![0, 6];
        let not_owned = t.sell_backdrop(3, &mut shells);
        let tank5 = t.sell_backdrop(6, &mut shells);
        json!([last, not_owned, tank5, shells, t.owned_backdrops])
    });
    r.run(2541, || {
        // Our pet ids (profile order) for the remaster's keys.
        const KEYS: [&str; 4] = ["stinky", "niko", "itchy", "prego"];
        let id = |k: &str| KEYS.iter().position(|&x| x == k).unwrap() as i32;
        let mut t = vstate();
        let mut out: Vec<bool> = KEYS.iter().map(|k| t.toggle_pet(id(k), 3)).collect();
        out.push(t.toggle_pet(id("niko"), 3));
        out.push(t.toggle_pet(id("prego"), 3));
        let pets: Vec<&str> = t.pets.iter().map(|&p| KEYS[p as usize]).collect();
        let counters: serde_json::Map<String, Value> =
            t.pet_counters.iter().map(|&(p, c)| (KEYS[p as usize].to_string(), json!(c))).collect();
        json!({"results": out, "pets": pets, "counters": counters})
    });

    // --- simulation step ---
    r.skip_range(2542, 2546, Skip::Deviation, "fish motion runs on the Adventure Board in virtual mode, not on the records (virtual-tank.md §6)");
    r.run(2547, || {
        let mut t = vstate();
        t.settings.allow_shell_drops = false;
        let id = vfish(&mut t, Species::Carnivore, |f| {
            (f.drop_baseline, f.drop_counter) = (4320, 2699)
        });
        let e = t.tick_drops(&mut MtRand::new(3));
        json!([evs(&e), fish(&mut t, id).drop_counter])
    });
    // The remaster seeds Godot's RandomNumberGenerator here (`_rng(s + 1)`).
    r.run(2548, || {
        json!(
            (0..20u64)
                .map(|s| {
                    let mut t = vstate();
                    let id = vfish(&mut t, Species::Carnivore, |_| {});
                    t.tick_drops(&mut vt::GodotRng::new(s + 1));
                    fish(&mut t, id).drop_baseline
                })
                .collect::<Vec<_>>()
        )
    });
    for (i, s) in KEYS.into_iter().enumerate() {
        r.run(2549 + i as u32, move || {
            let mut t = vstate();
            vfish(&mut t, s, |f| {
                (f.stage, f.drop_baseline, f.drop_counter) = (1, 4320, 2698);
                at(f, 200, 150);
            });
            let mut rng = MtRand::new(9);
            t.tick_drops(&mut rng);
            evs(&t.tick_drops(&mut rng))
        });
    }
    r.run(2559, || {
        json!(
            (0..3)
                .map(|st| {
                    let mut t = vstate();
                    vfish(&mut t, Species::Guppy, |f| {
                        (f.stage, f.drop_baseline, f.drop_counter) = (st, 4320, 2699);
                        at(f, 200, 150);
                    });
                    evs(&t.tick_drops(&mut MtRand::new(9)))
                })
                .collect::<Vec<_>>()
        )
    });
    for (i, mood) in [0, 3, 6].into_iter().enumerate() {
        r.run(2560 + i as u32, move || {
            let mut t = vstate();
            vfish(&mut t, Species::Carnivore, |f| {
                (f.mood, f.drop_baseline) = (mood, 4320)
            });
            let mut rng = MtRand::new(4);
            let mut n = 0;
            let mut e = Vec::new();
            while e.is_empty() && n < 6000 {
                e = t.tick_drops(&mut rng);
                n += 1;
            }
            json!({"ticks": n, "event": evs(&e)})
        });
    }
    r.skip_range(
        2563,
        2564,
        Skip::Deviation,
        "food and fish motion run on the Adventure Board in virtual mode (virtual-tank.md §6)",
    );
    r.skip_range(2565, 2570, Skip::NotInPort, "Bubbulator puffs and the Alien Attractor countdown/spawn are not built (virtual-tank.md phase 4)");
    r.skip_range(2571, 2579, Skip::Deviation, "feeding runs through Board fish eating Board food in virtual mode, not record steering (virtual-tank.md §6)");

    // The remaster expectations above that Deluxe's Virtual Tank doesn't share.
    vt_deluxe(r, 2488, "moods outside 0..6 get the exe's \"other\" label (not clamped), which the port leaves empty");
    vt_deluxe(r, 2490, "a baseline of 360 or less isn't shortened by mood (0x004d71d0)");
    vt_deluxe(r, 2507, "birth init: the care anchor is the purchase day − 1, the drop interval is drawn at birth (Rand() % 200 + 4320), growth threshold draws differ");
    vt_deluxe(r, 2508, "birth init: the care anchor is the purchase day − 1, the drop interval is drawn at birth (Rand() % 200 + 4320), growth threshold draws differ");
    vt_deluxe(r, 2511, "any day other than the last one reconciles (a clock set back resets meals and moves the anchor)");
    vt_deluxe(r, 2512, "a new fish's care anchor is the purchase day − 1, so the first missed day already costs mood");
    vt_deluxe(r, 2513, "a new fish's care anchor is the purchase day − 1, so the first missed day already costs mood");
    vt_deluxe(r, 2514, "a new fish's care anchor is the purchase day − 1, so the first missed day already costs mood");
    vt_deluxe(r, 2518, "a new fish's care anchor is the purchase day − 1, so the first missed day already costs mood");
    vt_deluxe(r, 2519, "a new fish's care anchor is the purchase day − 1, so the first missed day already costs mood");
    vt_deluxe(r, 2520, "shell values by coin kind: guppy kind = stage (1, 2, 3, 5 shells; crowned 5), BallFish's own table");
    vt_deluxe(r, 2523, "growth threshold Rand() % 9 + 12 drawn at birth; one step per credited meal, two with the Food Upgrade");
    vt_deluxe(r, 2524, "growth threshold Rand() % 9 + 12 drawn at birth; one step per credited meal, two with the Food Upgrade");
    vt_deluxe(r, 2525, "growth threshold Rand() % 9 + 12 drawn at birth; one step per credited meal, two with the Food Upgrade");
    vt_deluxe(r, 2526, "growth threshold Rand() % 9 + 12 drawn at birth; one step per credited meal, two with the Food Upgrade");
    vt_deluxe(r, 2527, "breeders grow by credited meals like guppies (they breed at stage 2)");
    vt_deluxe(r, 2538, "selling pays the price (or the resale value), with no 1-shell minimum");
    vt_deluxe(r, 2547, "with drops off the timer still runs and is reset when it passes the interval");
    vt_deluxe(r, 2548, "the drop interval is drawn once at birth from the global stream, not on the first tick");
    vt_deluxe(r, 2549, "drops appear at the body + (5, 10) (Ultra + (40, 90), Grubber larva + (4, −10)) with Deluxe's per-kind shell values");
    vt_deluxe(r, 2550, "drops appear at the body + (5, 10) (Ultra + (40, 90), Grubber larva + (4, −10)) with Deluxe's per-kind shell values");
    vt_deluxe(r, 2552, "drops appear at the body + (5, 10) (Ultra + (40, 90), Grubber larva + (4, −10)) with Deluxe's per-kind shell values");
    vt_deluxe(r, 2553, "drops appear at the body + (5, 10) (Ultra + (40, 90), Grubber larva + (4, −10)) with Deluxe's per-kind shell values");
    vt_deluxe(r, 2555, "drops appear at the body + (5, 10) (Ultra + (40, 90), Grubber larva + (4, −10)) with Deluxe's per-kind shell values");
    vt_deluxe(r, 2556, "drops appear at the body + (5, 10) (Ultra + (40, 90), Grubber larva + (4, −10)) with Deluxe's per-kind shell values");
    vt_deluxe(r, 2557, "drops appear at the body + (5, 10) (Ultra + (40, 90), Grubber larva + (4, −10)) with Deluxe's per-kind shell values");
    vt_deluxe(r, 2558, "drops appear at the body + (5, 10) (Ultra + (40, 90), Grubber larva + (4, −10)) with Deluxe's per-kind shell values");
    vt_deluxe(r, 2559, "guppy drops are coin kind = stage: 1 shell at stage 1, 2 at stage 2, at body + (5, 10)");
    vt_deluxe(r, 2560, "drops appear at the body + (5, 10), not the remaster's centre-based spot");
    vt_deluxe(r, 2561, "drops appear at the body + (5, 10), not the remaster's centre-based spot");
    vt_deluxe(r, 2562, "drops appear at the body + (5, 10), not the remaster's centre-based spot");
}

/// Re-register test `n`, which checks the remaster's Virtual Tank rule, as a
/// deviation: the port's VT follows Deluxe (`docs/re/sim/virtual-tank-sim.md`).
/// The test body above is kept as the record of the remaster's expectation.
fn vt_deluxe(r: &mut Reg, n: u32, what: &str) {
    assert!(r.tests.remove(&n).is_some(), "T{n:04} not registered");
    r.skip(n, Skip::Deviation, &format!("VT follows Deluxe (user's choice 2026-11-15): {what}"));
}
