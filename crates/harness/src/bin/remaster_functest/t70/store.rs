//! t_70b: the Fish Emporium's daily stock (`vt_store::build`) and the shopkeeper's lines.

use super::{digest, draws, hist, obj};
use crate::reg::{Reg, Skip};
use insaniquarium_sim::virtual_tank::{Species, Upgrades};
use insaniquarium_sim::vt_store::{self, FishOffer, Offer, OfferKind, Stock, Upgrade};
use serde_json::{Value, json};
use sexy_core::rand::MtRand;

/// The remaster's upgrade id.
pub fn upgrade_id(u: Upgrade) -> &'static str {
    match u {
        Upgrade::Bubbulator => "bubbulator",
        Upgrade::AlienAttractor => "alien_attractor",
        Upgrade::FoodUpgrade => "food_upgrade",
    }
}

/// The remaster's store-fish dict (`VS _new_fish` + extras) of a fish offer.
pub fn fish_dict(f: &FishOffer) -> Value {
    let mut v = json!({
        "cls": f.species.class_id(), "f0": f.f0, "fc": f.fc, "f104": f.f104, "ff6": f.ff6, "f110": f.f110,
        "ff5": f.ff5, "variant": f.variant, "rare": f.rare, "seed": f.seed,
    });
    if f.sid >= 0 {
        v["sid"] = json!(f.sid);
        v["name"] = json!(f.name);
    }
    if !f.colors.is_empty() {
        v["colors"] = json!(f.colors);
    }
    v
}

pub fn fish_offer(f: FishOffer) -> Offer {
    Offer {
        price: f.price(),
        kind: OfferKind::Fish(f),
    }
}

/// The remaster's offer dict (`VS offer`, or the upgrade/backdrop dicts).
pub fn offer_json(o: &Offer) -> Value {
    match &o.kind {
        OfferKind::Upgrade(u) => json!({"kind": "upgrade", "id": upgrade_id(*u), "price": o.price}),
        OfferKind::Backdrop(b) => json!({"kind": "backdrop", "id": b, "price": o.price}),
        OfferKind::Fish(f) => json!({
            "kind": "fish", "type": f.species.class_id(), "cls": f.species.class_id(), "key": f.species.key(),
            "price": o.price, "trait": f.variant, "rare": f.rare, "seed": f.seed, "fc": f.fc, "f104": f.f104,
            "ff6": f.ff6, "f110": f.f110, "ff5": f.ff5, "f0": f.f0, "special": f.category() != 9, "sid": f.sid,
            "name": f.name, "colors": f.colors,
        }),
    }
}

/// The remaster test's `_brief`.
pub fn brief(o: &Offer) -> Value {
    match &o.kind {
        OfferKind::Upgrade(u) => json!(["upgrade", upgrade_id(*u), o.price]),
        OfferKind::Backdrop(b) => json!(["backdrop", b, o.price]),
        OfferKind::Fish(f) => {
            let flags: Vec<&str> = [
                ("fc", f.fc),
                ("f104", f.f104),
                ("ff6", f.ff6),
                ("f110", f.f110),
                ("ff5", f.ff5),
            ]
            .into_iter()
            .filter(|x| x.1)
            .map(|x| x.0)
            .collect();
            json!([
                f.species.key(),
                o.price,
                if f.variant { "variant" } else { "" },
                if f.rare { "rare" } else { "" },
                f.seed,
                flags.join(" "),
                f.f0,
                f.name
            ])
        }
    }
}

/// The remaster's layout dict `{left: [3], top: [4], backdrop}`.
pub fn layout_json(s: &Stock) -> Value {
    let j: Vec<Value> = s.slots.iter().map(offer_json).collect();
    json!({"left": j[0..3], "top": j[3..7], "backdrop": j[7]})
}

fn brief_layout(s: &Stock) -> Value {
    let b: Vec<Value> = s.slots.iter().map(brief).collect();
    json!({"left": b[0..3], "top": b[3..7], "backdrop": b[7], "digest": digest(&layout_json(s)), "draws": s.draws})
}

const NONE: Upgrades = Upgrades {
    bubbulator: false,
    alien_attractor: false,
    food_upgrade: false,
};
const ALL: Upgrades = Upgrades {
    bubbulator: true,
    alien_attractor: true,
    food_upgrade: true,
};

fn plain(s: Species) -> FishOffer {
    FishOffer::plain(s)
}

/// A plain fish of `s` with features set by `f`.
fn with(s: Species, f: impl FnOnce(&mut FishOffer)) -> FishOffer {
    let mut o = plain(s);
    f(&mut o);
    o
}

/// The eight feature sets the remaster tests use for categories 0..7 and the named fish.
fn feats(s: Species) -> Vec<FishOffer> {
    vec![
        with(s, |f| f.fc = true),
        with(s, |f| f.f104 = true),
        with(s, |f| f.ff6 = true),
        with(s, |f| f.f110 = true),
        with(s, |f| f.ff5 = true),
        with(s, |f| f.f0 = 4),
        with(s, |f| f.f0 = 1006),
        with(s, |f| (f.fc, f.f110) = (true, true)),
        with(s, |f| f.sid = 1),
    ]
}

fn up(n: i32) -> Upgrades {
    Upgrades {
        bubbulator: n >= 1,
        alien_attractor: n >= 2,
        food_upgrade: n >= 3,
    }
}

pub fn register(r: &mut Reg) {
    r.vt_deluxe_ahead(
        2583,
        2583,
        "special 3's offer is the rare variant (Deluxe's Special(3) sets the rare flag)",
    );
    // --- generation ---
    for id in 0..5 {
        r.run(2580 + id as u32, move || {
            let mut rng = MtRand::new(42);
            let f = super::special_fish(&mut rng, id);
            json!({"fish": fish_dict(&f), "offer": offer_json(&fish_offer(f)), "draws": draws(42, &rng)})
        });
    }
    r.run(2585, || {
        let days: Vec<i32> = (0..100).map(vt_store::schedule).collect();
        json!({"days": days, "count": hist(days.iter().map(|d| d.to_string()))})
    });
    r.skip(
        2586,
        Skip::NoEquivalent,
        "VS _variant is private in vt_store; covered by the daily layouts T2641-T2660",
    );
    r.skip(
        2587,
        Skip::NoEquivalent,
        "VS _eligible is private in vt_store; covered by T2641-T2673",
    );
    r.skip_range(
        2588,
        2595,
        Skip::NoEquivalent,
        "make_fish / effect_type are private in vt_store; covered by T2641-T2673",
    );
    // A forced feature kind is `schedule(day)` in our build.
    r.run(2596, || {
        json!([0i64, 1, 3, 7, 9, 10, 17, 19, 107, 1234].map(vt_store::schedule))
    });
    r.skip_range(
        2597,
        2613,
        Skip::NoEquivalent,
        "diet/combo/valid helpers are private in vt_store; covered by T2641-T2673",
    );
    r.skip_range(
        2614,
        2635,
        Skip::NoEquivalent,
        "add_features is private in vt_store; covered by T2641-T2673",
    );

    // --- categories and prices ---
    r.run(2636, || {
        let g = Species::Guppy;
        let mut v = json!({"plain": plain(g).category()});
        for (k, f) in ["fc", "f104", "ff6", "f110", "ff5"].iter().zip(feats(g)) {
            v[*k] = json!(f.category());
        }
        for d in [3, 4, 5, 1000, 1005, 1006, 6, 7] {
            v[format!("diet {d}")] = json!(with(g, |f| f.f0 = d).category());
        }
        v["two flags"] = json!(with(g, |f| (f.fc, f.ff5) = (true, true)).category());
        v["flag + diet"] = json!(with(g, |f| (f.ff6, f.f0) = (true, 3)).category());
        v["named"] = json!(with(g, |f| f.sid = 2).category());
        v["named sid 0 with flags"] = json!(with(g, |f| (f.sid, f.fc) = (0, true)).category());
        v
    });
    // "unknown species" has no counterpart (species is an enum).
    r.partial(2637, || {
        obj(Species::ALL
            .iter()
            .map(|s| (s.key().to_string(), json!(plain(*s).price()))))
    });
    r.run(2638, || {
        let p = |s, v, rare| with(s, |f| (f.variant, f.rare) = (v, rare)).price();
        json!({
            "guppy variant": p(Species::Guppy, true, false), "guppy rare variant": p(Species::Guppy, true, true),
            "oscar variant": p(Species::Carnivore, true, false), "oscar rare variant": p(Species::Carnivore, true, true),
            "rare without variant": p(Species::Guppy, false, true), "ultra variant": p(Species::Ultravore, true, true),
        })
    });
    r.run(2639, || {
        obj(
            [Species::Guppy, Species::Ultravore, Species::BallFish].map(|s| {
                (
                    s.key().to_string(),
                    json!(feats(s).iter().map(|f| f.price()).collect::<Vec<_>>()),
                )
            }),
        )
    });
    r.skip(
        2640,
        Skip::NoEquivalent,
        "offer dict of an unknown species; offer fields are checked by T2580-T2584",
    );

    // --- daily layout ---
    for day in 0..20 {
        r.run(2641 + day as u32, move || {
            brief_layout(&super::build(day, 12345, &NONE, &[0], &[]))
        });
    }
    r.run(2661, || {
        json!(
            [(40, 1000), (140, 900), (41, 1000)]
                .map(|(d, s)| digest(&layout_json(&super::build(d, s, &NONE, &[0], &[]))))
        )
    });
    for n in 0..4 {
        r.run(2662 + n as u32, move || {
            brief(&super::build(3, 777, &up(n), &[0], &[]).slots[2])
        });
    }
    r.run(2666, || {
        json!(
            (1..9)
                .map(|d| brief(&super::build(d, 777, &ALL, &[0], &[2]).slots[2]))
                .collect::<Vec<_>>()
        )
    });
    r.run(2667, || {
        let b = |owned: &[i32]| brief(&super::build(10, 500, &NONE, &[0], owned).slots[6]);
        json!({"none owned": b(&[]), "0,1 owned": b(&[0, 1]), "0,1,3 owned": b(&[0, 1, 3]), "all four owned": b(&[0, 1, 3, 4])})
    });
    r.run(2668, || {
        hist((0..30u32).flat_map(|s| {
            [10, 30].map(
                |d| match &super::build(d, s * 1000, &NONE, &[0], &[]).slots[6].kind {
                    OfferKind::Fish(f) => f.name.clone(),
                    _ => String::new(),
                },
            )
        }))
    });
    r.run(2669, || {
        json!(
            (1..13)
                .map(
                    |d| match super::build(d, 4242, &NONE, &[0, 2], &[]).slots[7].kind {
                        OfferKind::Backdrop(b) => json!(b),
                        _ => Value::Null,
                    }
                )
                .collect::<Vec<_>>()
        )
    });
    r.run(2670, || {
        let n = (1..301)
            .filter(|&d| {
                super::build(d, 99, &NONE, &[0, 1, 2, 3, 4], &[]).slots[7].kind
                    == OfferKind::Backdrop(5)
            })
            .count();
        json!({"days with backdrop 6 of 300": n})
    });
    r.run(2671, || {
        hist((1..101).map(|d| {
            match super::build(d, 99, &NONE, &[0, 1, 2, 3, 4], &[]).slots[7].kind {
                OfferKind::Backdrop(_) => "backdrop".to_string(),
                OfferKind::Fish(_) => "fish".to_string(),
                OfferKind::Upgrade(_) => "upgrade".to_string(),
            }
        }))
    });
    r.run(2672, || {
        let stocks: Vec<Stock> = (1..9).map(|d| super::build(d, 4242, &NONE, &[0, 1, 2, 3, 4, 5], &[])).collect();
        json!({"offers": stocks.iter().map(|s| brief(&s.slots[7])).collect::<Vec<_>>(), "draws": stocks.iter().map(|s| s.draws).collect::<Vec<_>>()})
    });
    r.run(2673, || {
        let (mut cats, mut prices) = (Vec::new(), Vec::new());
        for d in 0..400 {
            let s = super::build(d, 31337, &ALL, &[0, 1, 2, 3, 4, 5], &[0, 1, 2, 3, 4]);
            if let OfferKind::Fish(f) = &s.slots[6].kind {
                cats.push(f.category().to_string());
            }
            prices.extend(s.slots.iter().map(|o| o.price.to_string()));
        }
        json!({"featured categories": hist(cats), "prices": hist(prices)})
    });

    // --- shopkeeper text ---
    // Deluxe's lines are the install's strings, read by address at runtime (vt_store::text,
    // vt_text.rs); the sim picks the line. Nothing here carries the text to compare.
    let why = "VT follows Deluxe (user's choice 2026-11-15): the store's lines are Deluxe's \
               strings, read from the exe by address (vt_store::speech picks one), not the \
               remaster's store_text.gd";
    r.skip_range(2674, 2700, Skip::Deviation, why);
    r.skip(2701, Skip::NoEquivalent, "ST what is private; Deluxe's nouns are exe strings");
    r.skip(2702, Skip::Deviation, why);
    r.skip(2703, Skip::RemasterOnly, "Vietnamese text");
    r.skip_range(2704, 2706, Skip::Deviation, why);
}
