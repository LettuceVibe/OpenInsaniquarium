//! Remaster modules t_82* (T3447–T3660): the Virtual Tank screen — opening, the menu bar,
//! feeding, shell drops, the store, the fish screen, pets/setup screens and drawing.
//!
//! Our counterpart is `insaniquarium-sim`'s `VirtualScreen` (driven by `VtInput`s, one
//! `step` per 28 ms tick) over the persistent `VirtualTank`. The remaster rig (`h_82_vt.gd`)
//! opens on day 20000 with store seed 12345 and 100000 shells; every fish added in a
//! test's setup is bought that day, so ids start at 1.

mod screens;
mod store;
mod tank;

/// The app's Virtual Tank layout (hit boxes, buttons, dialog panels), shared with
/// `insaniquarium-app`.
#[path = "../../../../insaniquarium-app/src/vt_layout.rs"]
#[allow(dead_code)]
pub mod vt_layout;

use crate::reg::Reg;
use insaniquarium_sim::virtual_screen::{
    VirtualScreen, VtButton, VtDialog, VtInput, VtOut, VtView,
};
use insaniquarium_sim::virtual_tank::{GodotRng, Species, VirtualTank, VtFish};
use insaniquarium_sim::vt_store::{self, FishOffer, Offer, OfferKind, Upgrade};
use serde_json::{Value, json};
use sexy_core::rand::MtRand;

/// The rig's day number and store seed (`h_82_vt.gd` DAY, `storeSeed`).
pub const DAY: i64 = 20000;
pub const STORE_SEED: u32 = 12345;
/// The rig's default shell balance.
pub const SHELLS: i32 = 100_000;
/// One sim tick in seconds (the original's 28 ms update).
pub const TICK_S: f64 = 0.028;

/// A Virtual Tank as the rig builds it: fresh state, store seed 12345.
pub fn tank() -> VirtualTank {
    VirtualTank::new(STORE_SEED)
}

/// Buy a fish of species `key` (remaster key) into `t` on [`DAY`], at the store's own
/// price for a plain one; capacity is not checked (like the rig's `add_fish`).
pub fn add_fish(t: &mut VirtualTank, key: &str) -> u32 {
    let sp = Species::from_key(key).unwrap_or_else(|| panic!("species {key}"));
    let o = FishOffer::plain(sp);
    let price = o.price();
    let f = t.new_fish(&o, price, DAY, &mut MtRand::new(82));
    let id = f.id;
    t.fish.push(f);
    id
}

pub fn fish_mut(t: &mut VirtualTank, id: u32) -> &mut VtFish {
    t.fish_mut(id).expect("fish")
}

/// The Virtual Tank screen open on a tank, with the profile's shells and the day.
pub struct Rig {
    pub t: VirtualTank,
    pub s: VirtualScreen,
    pub shells: i32,
    pub day: i64,
    pub backs: i32,
}

impl Rig {
    /// Open the screen; the welcome dialog is dismissed (as the rig does) unless `keep`.
    pub fn open_with(t: VirtualTank, shells: i32, keep_welcome: bool) -> Rig {
        let mut g = Rig::open_unbuilt(t, shells, keep_welcome);
        g.board();
        g
    }

    /// [`Rig::open_with`] before the rig's `board()`: the hidden board isn't made yet.
    pub fn open_unbuilt(mut t: VirtualTank, shells: i32, keep_welcome: bool) -> Rig {
        let mut s = VirtualScreen::new(&mut t, MtRand::new(82), DAY);
        s.special_names = crate::reg::deluxe_special_names().clone();
        s.board.rules = crate::reg::RULES;
        s.vt_rng = GodotRng::new(82);
        if !keep_welcome && s.dialog == Some(VtDialog::Welcome) {
            s.dialog = None;
        }
        Rig {
            t,
            s,
            shells,
            day: DAY,
            backs: 0,
        }
    }

    /// The rig's `board()`: `seed(82)`, then `VV _nb_ensure` makes the hidden board,
    /// seeded with the first `randi()` after it.
    pub fn board(&mut self) {
        self.s
            .reseed_twin(&self.t, GodotRng::new(82).randi() & 0x7fff_ffff);
    }

    pub fn open(t: VirtualTank) -> Rig {
        Rig::open_with(t, SHELLS, false)
    }

    pub fn step(&mut self, inputs: &[VtInput]) {
        if self.s.step(&mut self.t, &mut self.shells, inputs, self.day) == VtOut::Leave {
            self.backs += 1;
        }
    }

    pub fn ticks(&mut self, n: usize) {
        for _ in 0..n {
            self.step(&[]);
        }
    }

    /// Apply tank-screen inputs without the tank ticking afterwards (so a dropped object
    /// is seen where it entered): STORE is pressed last, which pauses this tick, and the
    /// view is put back.
    pub fn frozen(&mut self, inputs: &[VtInput]) {
        let mut v = inputs.to_vec();
        v.push(VtInput::Bar(VtButton::Store));
        self.step(&v);
        self.s.view = VtView::Tank;
        self.s.stock = None;
    }

    /// Fish-screen selection as the remaster reports it: −1 off the fish screen or on an
    /// empty slot.
    pub fn sel_fish(&self) -> i64 {
        match self.s.selected {
            Some(i) if self.s.view == VtView::Fish && self.s.fish_slots[i].is_some() => i as i64,
            _ => -1,
        }
    }

    pub fn dialogs(&self) -> usize {
        usize::from(self.s.dialog.is_some())
    }

    /// The view's clickable spots (`hit_count`: the remaster's `_ui` buttons).
    pub fn hit_count(&self) -> usize {
        vt_layout::hits(&self.s, &self.t).len()
    }

    /// The view's labelled buttons as `"text@x,y wxh"` (the rig's `buttons()`).
    pub fn buttons(&self) -> Vec<String> {
        vt_layout::buttons(&self.s, &self.t)
            .iter()
            .map(|b| {
                let (x, y, w, h) = b.rect;
                format!("{}@{x},{y} {w}x{h}", b.text)
            })
            .collect()
    }

    /// The open dialog's panel size and button labels (`dlg_info`'s `size`, `buttons`).
    pub fn dlg_frame(&self) -> Value {
        let Some(d) = &self.s.dialog else {
            return json!({});
        };
        let ((_, _, w, h), b) = vt_layout::dialog_frame(d);
        json!({"size": [f64::from(w), f64::from(h)], "buttons": b.iter().map(|(l, _)| *l).collect::<Vec<_>>()})
    }

    /// The view's size (the 640×480 frame the app lays it out in).
    pub fn size() -> Value {
        let (w, h) = vt_layout::SCREEN_SIZE;
        json!([f64::from(w), f64::from(h)])
    }

    /// Every body on the board (owned fish and feeders).
    pub fn board_fish(&self) -> usize {
        let b = &self.s.board;
        b.guppies.len()
            + b.carnivores.len()
            + b.ultravores.len()
            + b.breeders.len()
            + b.beetlemunchers.len()
            + b.starcatchers.len()
            + b.guppycrunchers.len()
            + b.feeders.len()
            + b.feeder_carnivores.len()
    }

    pub fn offer(&self, slot: usize) -> Offer {
        self.s.stock.as_ref().expect("store open").slots[slot].clone()
    }

    /// (title, body) of the open dialog: titles are the app's (`vt_layout.rs`). The store's
    /// texts are Deluxe's, read from the exe by address at runtime: here only their
    /// addresses (as `@0x...`), which no remaster text matches.
    pub fn dlg_info(&self) -> (String, String) {
        let Some(d) = &self.s.dialog else {
            return (String::new(), String::new());
        };
        let off = |s: usize| self.s.stock.as_ref().and_then(|st| st.slots.get(s));
        let at = |a: u32| format!("@{a:#x}");
        let body = match d {
            VtDialog::Welcome | VtDialog::SellFish(_) => String::new(),
            VtDialog::NotEnoughShells(s) => off(*s)
                .map(|o| {
                    let (f, n) = vt_store::not_enough(o);
                    format!("{} {}", at(f), at(n))
                })
                .unwrap_or_default(),
            VtDialog::TankFull => at(vt_store::tank_full(self.t.upgrades.bubbulator)),
            VtDialog::ConfirmBuy(s) => off(*s).and_then(vt_store::confirm).map(at).unwrap_or_default(),
            VtDialog::NameFish(_) => at(vt_store::text::NAME_PROMPT),
            VtDialog::InvalidName(_) => at(vt_store::text::INVALID_NAME),
            // Deluxe's dialogs: their texts are the exe's (the app's `vt_text.rs`).
            VtDialog::RenameFish(_) | VtDialog::SellBackdrop | VtDialog::Refusal(_) => {
                String::new()
            }
        };
        let title = vt_layout::store_dialog_title(d).map_or_else(|| vt_layout::dialog_title(d).to_string(), at);
        (title, body)
    }
}

pub fn view_name(v: VtView) -> &'static str {
    match v {
        VtView::Tank => "tank",
        VtView::Store => "store",
        VtView::Fish => "fish",
        VtView::Pets => "pets",
        VtView::Setup => "setup",
    }
}

/// The remaster's upgrade ids.
pub fn upgrade_id(u: Upgrade) -> &'static str {
    match u {
        Upgrade::Bubbulator => "bubbulator",
        Upgrade::AlienAttractor => "alien_attractor",
        Upgrade::FoodUpgrade => "food_upgrade",
    }
}

/// `offer_brief`: "fish:key[+variant][+special] $price", "upgrade:id $p", "backdrop:n $p".
pub fn brief(o: &Offer) -> String {
    match &o.kind {
        OfferKind::Upgrade(u) => format!("upgrade:{} ${}", upgrade_id(*u), o.price),
        OfferKind::Backdrop(b) => format!("backdrop:{b} ${}", o.price),
        OfferKind::Fish(f) => format!(
            "fish:{}{}{} ${}",
            f.species.key(),
            if f.variant { "+variant" } else { "" },
            if f.category() != 9 { "+special" } else { "" },
            o.price
        ),
    }
}

/// `fish_brief`: "key 'name' stN fedN moodN[ hidden]".
pub fn fish_brief(f: &VtFish) -> String {
    format!(
        "{} '{}' st{} fed{} mood{}{}",
        f.species.key(),
        f.name,
        f.stage,
        f.feeds_today,
        f.mood,
        if f.hidden { " hidden" } else { "" }
    )
}

pub fn all_fish(t: &VirtualTank) -> Value {
    json!(t.fish.iter().map(fish_brief).collect::<Vec<_>>())
}

pub fn upgrades_json(t: &VirtualTank) -> Value {
    let u = &t.upgrades;
    json!({"alien_attractor": u.alien_attractor, "bubbulator": u.bubbulator, "food_upgrade": u.food_upgrade})
}

pub fn settings_json(t: &VirtualTank) -> Value {
    let s = &t.settings;
    json!({"alienAttractor": s.alien_attractor, "allowShellDrops": s.allow_shell_drops, "alwaysShowHungry": s.always_show_hungry,
        "showBubbulator": s.show_bubbulator, "showNames": s.show_names})
}

pub fn register(r: &mut Reg) {
    tank::register(r);
    store::register(r);
    screens::register(r);
}
