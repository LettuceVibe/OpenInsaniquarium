//! t_82_b_store (T3549–T3587): the Virtual Tank store ("Fish Emporium").
//!
//! A fish slot opens "Name Your Fish" (typed as `VtInput::Char`s, OK buys); upgrades and
//! backdrops ask "Confirm Purchase", whose first button buys.

use super::{DAY, Rig, TICK_S, add_fish, brief, tank, upgrades_json, view_name};
use crate::reg::{Reg, Skip};
use insaniquarium_sim::virtual_screen::{VtButton, VtDialog, VtInput, VtView};
use insaniquarium_sim::virtual_tank::NAME_MAX;
use insaniquarium_sim::virtual_tank::VirtualTank;
use insaniquarium_sim::vt_store::{self, OfferKind};
use serde_json::{Value, json};

fn fresh() -> VirtualTank {
    let mut t = tank();
    add_fish(&mut t, "guppy");
    t
}

fn all_owned() -> VirtualTank {
    let mut t = fresh();
    t.upgrades.bubbulator = true;
    t.upgrades.alien_attractor = true;
    t.upgrades.food_upgrade = true;
    t.owned_backdrops = vec![0, 1, 2, 3, 4, 5];
    t
}

fn open_store(g: &mut Rig) {
    if g.s.view != VtView::Store {
        g.step(&[VtInput::Bar(VtButton::Store)]);
    }
}

fn stock_json(g: &Rig) -> Value {
    let s = &g.s.stock.as_ref().expect("store").slots;
    json!({"left": s[0..3].iter().map(brief).collect::<Vec<_>>(), "top": s[3..7].iter().map(brief).collect::<Vec<_>>(), "bottom_right": brief(&s[7])})
}

/// Click store slot `i`, type `typed` into a "Name Your Fish" box, and take the first
/// dialog button (the remaster `_purchase`).
fn purchase_named(g: &mut Rig, i: usize, typed: &str) -> Value {
    open_store(g);
    let o = g.offer(i);
    let (shells0, fish0) = (g.shells, g.t.fish.len());
    g.step(&[VtInput::StoreBuy(i)]);
    let (title, text) = g.dlg_info();
    let mut out = json!({"offer": brief(&o), "dialog": title, "text": text, "buttons": g.dlg_frame()["buttons"]});
    if matches!(g.s.dialog, Some(VtDialog::NameFish(_))) {
        let typed = match typed {
            AUTO_NAME if g.s.text.is_empty() => "Finn",
            AUTO_NAME => "",
            t => t,
        };
        let keys: Vec<VtInput> = typed.chars().map(VtInput::Char).collect();
        g.step(&keys);
    }
    g.step(&[VtInput::DialogOk]);
    out["paid"] = json!(shells0 - g.shells);
    out["fish_added"] = json!(g.t.fish.len() as i64 - fish0 as i64);
    if g.t.fish.len() > fish0 {
        let f = g.t.fish.last().unwrap();
        let special = match &o.kind {
            OfferKind::Fish(fo) => fo.category() != 9,
            _ => false,
        };
        out["new_fish"] = json!({"key": f.species.key(), "name": f.name, "born": f.born, "price": f.purchase_price, "variant": f.variant,
            "special": special, "id": f.id, "mood": f.mood, "sid": f.sid, "f0": f.f0});
    }
    out["upgrades"] = upgrades_json(&g.t);
    out["backdrops"] = json!([g.t.owned_backdrops, g.t.selected_backdrop]);
    out["sold_slots"] = json!(g.t.sold_slots);
    out["thanks_seconds"] = json!(f64::from(g.s.thanks) * TICK_S);
    out["dialogs_left"] = json!(g.dialogs());
    out["slot_buttons_left"] = json!(
        (0..vt_store::SLOTS)
            .filter(|&k| !g.s.store_sold(&g.t, k))
            .count()
    );
    out
}

/// Buys slot `i` the way a Deluxe player must: a fish whose edit box starts empty
/// (no special's preset) gets a typed name, since Deluxe refuses a blank one.
fn purchase(g: &mut Rig, i: usize) -> Value {
    purchase_named(g, i, AUTO_NAME)
}

/// `purchase_named`'s typed text meaning "type a name only if the box is empty".
const AUTO_NAME: &str = "\0auto";

/// The shopkeeper's line after hovering slot `slot` past the speech delay.
fn hover_test(r: &mut Reg, n: u32, slot: usize, owned: bool) {
    r.partial(n, move || {
        let mut g = Rig::open(if owned { all_owned() } else { fresh() });
        open_store(&mut g);
        g.step(&[VtInput::StoreHover(Some(slot))]);
        g.ticks(vt_store::HOVER_TICKS as usize + 1);
        json!({"hover": g.s.hover, "offer": brief(&g.offer(slot)), "speech": g.s.speech(&g.t).map(|t| format!("{t:?}"))})
    });
}

pub fn register(r: &mut Reg) {
    r.vt_deluxe_ahead(3549, 3549, "the store's Back button is Deluxe's (6,440 113x33)");
    let texts = "the store's dialog titles and texts are Deluxe's exe strings (read by address \
                 at runtime), the purchase button reads BUY, the thanks timer runs in 28 ms ticks (2.996 s left after the buy), and \
                 Deluxe has no default fish name (a name is typed)";
    for n in 3551..=3560 {
        r.vt_deluxe_ahead(n, n, texts);
    }
    r.vt_deluxe_ahead(
        3563,
        3564,
        "Deluxe refuses a blank fish name (the error dialog; nothing is bought)",
    );
    r.vt_deluxe_ahead(
        3566,
        3572,
        "the store's dialog titles and texts are Deluxe's exe strings (read by address at \
         runtime); Deluxe's confirm panel is 350 wide with a BUY button, and Deluxe refuses \
         the untyped (blank) name T3571 submits",
    );
    r.vt_deluxe_ahead(
        3573,
        3573,
        "the stock day is fixed for the whole launch, so a new real day mid-session keeps \
         the day's sold slots",
    );
    r.vt_deluxe_ahead(
        3587,
        3587,
        "the shopkeeper's lines are Deluxe's exe strings (read by address at runtime) and \
         the thanks timer runs in 28 ms ticks (2.996 s left after the buy)",
    );
    r.run(3549, || {
        let mut g = Rig::open(fresh());
        open_store(&mut g);
        let mut out = stock_json(&g);
        out["clickable"] = json!(g.hit_count());
        out["buttons"] = json!(g.buttons());
        out["size"] = Rig::size();
        g.step(&[VtInput::StoreBack]);
        out["after_back"] = json!(view_name(g.s.view));
        out
    });
    r.run(3550, || {
        let mut g = Rig::open(all_owned());
        open_store(&mut g);
        let mut out = stock_json(&g);
        out["clickable"] = json!(g.hit_count());
        out["left3_name"] = json!(match &g.offer(2).kind {
            OfferKind::Fish(f) => f.name.clone(),
            _ => String::new(),
        });
        out
    });
    for i in 0..8 {
        r.run(3551 + i as u32, move || {
            purchase(&mut Rig::open(fresh()), i)
        });
    }
    for (n, i) in [(3559, 2), (3560, 7)] {
        r.run(n, move || purchase(&mut Rig::open(all_owned()), i));
    }
    for (k, (typed, _)) in [("Bubbles", "Bubbles"), ("  Finn  ", "Finn"), ("", "Guppy"), ("   ", "Guppy")]
        .into_iter()
        .enumerate()
    {
        r.run(3561 + k as u32, move || {
            let out = purchase_named(&mut Rig::open(fresh()), 0, typed);
            json!({"name": out["new_fish"]["name"], "paid": out["paid"]})
        });
    }
    r.partial(3565, || {
        let mut g = Rig::open(fresh());
        open_store(&mut g);
        g.step(&[VtInput::StoreBuy(1)]);
        // The panel is the app's layout (`vt_layout::dialog_frame`). Our name line is
        // drawn in the dialog's text, so the remaster's LineEdit rect has no counterpart.
        let panel = g.s.dialog.as_ref().map(|d| {
            let ((x, y, _, _), _) = super::vt_layout::dialog_frame(d);
            [f64::from(x), f64::from(y)]
        });
        g.step(&[VtInput::DialogCancel]);
        json!({"shells": g.shells, "fish": g.t.fish.len(), "dialogs": g.dialogs(), "sold": g.t.sold_slots,
            "max_length": NAME_MAX, "panel_pos": panel})
    });
    r.run(3566, || {
        let mut g = Rig::open(fresh());
        open_store(&mut g);
        g.step(&[VtInput::StoreBuy(2)]);
        let (title, text) = g.dlg_info();
        let f = g.dlg_frame();
        g.step(&[VtInput::DialogCancel]);
        json!({"dialog": title, "text": text, "bubbulator": g.t.upgrades.bubbulator, "shells": g.shells, "dialogs": g.dialogs(),
            "size": f["size"], "buttons": f["buttons"]})
    });
    for (n, slot) in [(3567, 0), (3568, 2), (3569, 7)] {
        r.run(n, move || {
            let mut g = Rig::open(fresh());
            g.shells = 10;
            open_store(&mut g);
            g.step(&[VtInput::StoreBuy(slot)]);
            let (title, text) = g.dlg_info();
            let f = g.dlg_frame();
            g.step(&[VtInput::DialogOk]);
            json!({"dialog": title, "text": text, "shells": g.shells, "fish": g.t.fish.len(), "dialogs": g.dialogs(),
                "size": f["size"], "buttons": f["buttons"]})
        });
    }
    for (n, count, bub) in [(3570, 10, false), (3571, 10, true), (3572, 20, true)] {
        r.partial(n, move || {
            let mut t = tank();
            for _ in 0..count {
                add_fish(&mut t, "guppy");
            }
            t.upgrades.bubbulator = bub;
            let mut g = Rig::open(t);
            open_store(&mut g);
            g.step(&[VtInput::StoreBuy(0)]);
            let (title, text) = g.dlg_info();
            g.step(&[VtInput::DialogOk]);
            json!({"capacity": g.t.capacity(), "dialog": title, "text": text, "fish_after": g.t.fish.len(), "shells": g.shells})
        });
    }
    r.run(3573, || {
        let mut g = Rig::open(fresh());
        purchase(&mut g, 0);
        // `offer_in_rects`: the sold slot's offer is gone from the clickable slots.
        let gone = !super::vt_layout::hits(&g.s, &g.t).iter().any(|(_, i)| *i == VtInput::StoreBuy(0));
        let mut out = json!({"sold_day": g.t.sold_day, "sold_today": g.t.sold(g.s.day, 0), "other_slot_sold": g.t.sold(g.s.day, 1),
            "offer_in_rects": gone});
        g.step(&[VtInput::StoreBuy(0)]);
        out["dialog_on_click"] = json!(g.dialogs());
        purchase(&mut g, 5);
        out["sold_slots"] = json!(g.t.sold_slots);
        g.day = DAY + 1;
        g.step(&[]);
        out["sold_next_day"] = json!(g.t.sold(g.s.day, 0));
        out["clickable_next_day"] = json!(g.hit_count());
        purchase(&mut g, 1);
        out["sold_slots_after_next_day_purchase"] = json!(g.t.sold_slots);
        out["sold_day_after"] = json!(g.t.sold_day);
        out
    });
    r.skip(
        3574,
        Skip::Deviation,
        "VT follows Deluxe (user's choice 2026-11-15): Deluxe has no refused-purchase path or \
         floating reasons (the remaster's _finish_buy); the store checks before it buys",
    );
    r.skip(3575, Skip::AppLevel, "store slot hit boxes are app layout");
    for i in 0..8 {
        hover_test(r, 3576 + i as u32, i, false);
    }
    hover_test(r, 3584, 2, true);
    hover_test(r, 3585, 7, true);
    r.skip(
        3586,
        Skip::NoEquivalent,
        "real-time hover timer under the mouse; hover speech: T3576-T3585",
    );
    r.run(3587, || {
        let mut g = Rig::open(fresh());
        purchase(&mut g, 3);
        let thanks = f64::from(g.s.thanks) * TICK_S;
        g.s.thanks = 0;
        g.step(&[VtInput::StoreHover(Some(3))]);
        g.ticks(vt_store::HOVER_TICKS as usize + 1);
        json!({"thanks_seconds": thanks, "thanks_text": format!("@{:#x}", vt_store::text::THANKS), "sold_slot_speech": g.s.speech(&g.t).map(|t| format!("{t:?}"))})
    });
}
