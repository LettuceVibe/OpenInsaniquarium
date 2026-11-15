//! t_90f_profiles: the "WHO ARE YOU?" dialog and its prompts, against
//! `players::UserDialog::step` (`docs/remaster-port/players.md` §1.3).
//!
//! Texts are the app's (`menus.rs` `users_show`), repeated here by dialog kind. The list
//! geometry (row height, rects) is the app's too, so rows are clicked by index.
//!
//! The remaster's list leaves closing to its caller: after OK / Cancel on the list the
//! dialog is still up until the main menu rebuilds. Ours reports `UserOut::Close` and the
//! menu drops it; to give the same observation the list counts as still shown after it
//! closed itself. A name prompt closes itself in both.

use crate::reg::{Reg, Skip};
use insaniquarium_sim::players::{Prompt, Roster, UserDialog, UserInput, UserOut};
use insaniquarium_sim::profile::Profile;
use serde_json::{Value, json};

/// The dialog under test, the roster it edits, and whether it is still shown.
struct D {
    d: UserDialog,
    r: Roster,
    shown: bool,
}

/// TRIO: Ann (640 shells, on 2-1), Bob (10), Cid (0); `active` is active.
fn trio(active: &str) -> Roster {
    let mut r = Roster::default();
    for (n, shells, tank) in [("Ann", 640, 2), ("Bob", 10, 1), ("Cid", 0, 1)] {
        r.create(n);
        let a = r.active;
        r.players[a].profile = Profile {
            shells,
            tank,
            ..Profile::default()
        };
    }
    r.select(active);
    r
}

impl D {
    fn open(r: Roster) -> D {
        D {
            d: UserDialog::list(&r),
            r,
            shown: true,
        }
    }

    fn step(&mut self, i: UserInput) -> UserOut {
        if !self.shown {
            return UserOut::Stay;
        }
        let was_list = matches!(self.d, UserDialog::List { .. });
        let out = self.d.step(&mut self.r, i, &mut Vec::new());
        if matches!(out, UserOut::Close | UserOut::RefusedClose) && !was_list {
            self.shown = false;
        }
        out
    }

    fn press(&mut self, b: usize) {
        self.step(UserInput::Button(b));
    }

    fn row(&mut self, r: usize) {
        self.step(UserInput::Row(r));
    }

    /// Replace the text field's contents with `t`.
    fn type_over(&mut self, t: &str) {
        for _ in 0..40 {
            self.step(UserInput::Backspace);
        }
        for c in t.chars() {
            self.step(UserInput::Char(c));
        }
    }

    fn title(&self) -> &'static str {
        if !self.shown {
            return "";
        }
        match &self.d {
            UserDialog::List { .. } => "WHO ARE YOU?",
            UserDialog::Prompt {
                kind: Prompt::NewUser { .. },
                ..
            } => "(Create a New User)",
            UserDialog::Prompt {
                kind: Prompt::Rename(_),
                ..
            } => "Rename",
            UserDialog::ConfirmDelete(_) => "Are You Sure?",
            UserDialog::Transfer { .. } => "TRANSFER SHELLS",
            UserDialog::NotAllowed => "Not Allowed",
        }
    }

    /// `H.texts`: every text in the top dialog in order (title, labels, buttons, field).
    fn texts(&self) -> Vec<String> {
        let t = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        match &self.d {
            UserDialog::List { .. } => t(&[
                "WHO ARE YOU?",
                "Rename",
                "Delete",
                "OK",
                "Cancel",
                "Transfer Shells",
            ]),
            UserDialog::Prompt { kind, text } => {
                let mut v = match kind {
                    Prompt::NewUser { .. } => t(&[
                        "(Create a New User)",
                        "OK",
                        "Cancel",
                        "Please enter your name.",
                    ]),
                    Prompt::Rename(i) => {
                        let mut v = t(&["Rename", "OK", "Cancel"]);
                        v.push(format!(
                            "Please enter a new name for '{}'.",
                            self.r.players[*i].name
                        ));
                        v
                    }
                };
                if !text.is_empty() {
                    v.push(text.clone());
                }
                v
            }
            UserDialog::ConfirmDelete(i) => vec![
                "Are You Sure?".into(),
                format!(
                    "This will permanently remove '{}' from the player roster!",
                    self.r.players[*i].name
                ),
                "Yes".into(),
                "No".into(),
            ],
            UserDialog::Transfer { .. } => t(&[
                "TRANSFER SHELLS",
                "Transfer Shells to User",
                "Transfer Amount",
                "OK",
                "Cancel",
            ]),
            UserDialog::NotAllowed => t(&[
                "Not Allowed",
                "You need to beat the first tank before you can transfer shells.",
                "OK",
            ]),
        }
    }

    fn roster(&self) -> Vec<String> {
        self.r.players.iter().map(|p| p.name.clone()).collect()
    }

    fn rows(&self) -> Vec<String> {
        match &self.d {
            UserDialog::List { .. } => std::iter::once("(Create a New User)".to_string())
                .chain(self.r.players.iter().map(|p| p.name.to_uppercase()))
                .collect(),
            UserDialog::Transfer { targets, .. } => targets
                .iter()
                .map(|&i| self.r.players[i].name.to_uppercase())
                .collect(),
            _ => Vec::new(),
        }
    }

    fn selected(&self) -> Value {
        match &self.d {
            UserDialog::List { selected } => json!(selected),
            UserDialog::Transfer { selected, .. } => json!(selected.map_or(-1, |s| s as i64)),
            _ => Value::Null,
        }
    }

    fn state(&self) -> Value {
        json!({"roster": self.roster(), "active": self.r.active_name(), "dialog": self.title(),
            "dialogs": self.shown as i32})
    }
}

fn idx(name: &str) -> usize {
    ["Ann", "Bob", "Cid"]
        .iter()
        .position(|n| *n == name)
        .unwrap()
        + 1
}

pub fn register(r: &mut Reg) {
    // "list_rect" is the app's layout (menus.rs `users_layout`).
    r.run(4240, || {
        let d = D::open(trio("Bob"));
        // The list's rect inside the dialog, from the app's layout.
        let lay = super::screen_layout::users_layout(super::screen_layout::UsersKind::List);
        let list = lay.list.map(|(x, y, w, h)| {
            let (dx, dy, ..) = lay.dialog;
            json!([(x - dx) as f64, (y - dy) as f64, w as f64, h as f64])
        });
        json!({"rows": d.rows(), "selected": d.selected(), "texts": d.texts(), "list_rect": list})
    });
    for row in 0..4usize {
        r.run(4241 + row as u32, move || {
            let mut d = D::open(trio(if row != 2 { "Bob" } else { "Cid" }));
            d.row(row);
            // Rename/Delete are greyed (and do nothing) on the create row.
            json!({"selected": d.selected(), "rename_enabled": row != 0})
        });
    }
    // Right clicks, releases and motion never reach the sim (the app sends left presses
    // as `Row`); rows 4 and 7 are below the last row.
    r.run(4245, || {
        let mut d = D::open(trio("Ann"));
        d.row(4);
        d.row(7);
        d.selected()
    });
    for (n, start, row) in [
        (4246, "Ann", 2usize),
        (4247, "Ann", 3),
        (4248, "Cid", 1),
        (4249, "Bob", 2),
    ] {
        r.run(n, move || {
            let mut d = D::open(trio(start));
            d.row(row);
            d.press(2);
            d.state()
        });
    }
    r.run(4250, || {
        let mut d = D::open(trio("Ann"));
        d.row(3);
        d.press(3);
        d.state()
    });
    for (k, typed) in [
        "Dee",
        "  Eve  ",
        "ann",
        "",
        "   ",
        "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123",
    ]
    .into_iter()
    .enumerate()
    {
        r.run(4251 + k as u32, move || {
            let mut d = D::open(trio("Ann"));
            d.row(0);
            d.press(2);
            let texts = d.texts();
            d.type_over(typed);
            d.press(0);
            json!({"prompt": texts, "roster": d.roster(), "active": d.r.active_name()})
        });
    }
    r.run(4257, || {
        let mut d = D::open(trio("Ann"));
        d.row(0);
        d.press(2);
        d.type_over("Zoe");
        d.press(1);
        d.state()
    });
    r.run(4258, || {
        let mut d = D::open(Roster::default());
        d.row(0);
        d.press(2);
        d.type_over("Zoe");
        d.press(0);
        d.state()
    });
    for (k, (who, typed)) in [
        ("Bob", "Bobby"),
        ("Ann", "Anna"),
        ("Bob", "ann"),
        ("Bob", ""),
        ("Bob", "BOB"),
        ("Cid", "  Cy "),
    ]
    .into_iter()
    .enumerate()
    {
        r.run(4259 + k as u32, move || {
            let mut d = D::open(trio("Ann"));
            d.row(idx(who));
            d.press(0);
            let texts = d.texts();
            d.type_over(typed);
            d.press(0);
            json!({"prompt": texts, "roster": d.roster(), "active": d.r.active_name(),
                "rows": d.rows(), "selected": d.selected()})
        });
    }
    r.run(4265, || {
        let mut d = D::open(trio("Ann"));
        d.row(2);
        d.press(0);
        d.type_over("Robert");
        d.press(1);
        d.state()
    });
    r.run(4266, || {
        let mut d = D::open(trio("Ann"));
        d.row(0);
        d.press(0);
        d.press(1);
        d.state()
    });
    for (k, (victim, start)) in [("Bob", "Ann"), ("Ann", "Ann"), ("Cid", "Cid")]
        .into_iter()
        .enumerate()
    {
        r.run(4267 + k as u32, move || {
            let mut d = D::open(trio(start));
            d.row(idx(victim));
            d.press(1);
            let texts = d.texts();
            d.press(0);
            json!({"confirm": texts, "roster": d.roster(), "active": d.r.active_name(),
                "selected": d.selected()})
        });
    }
    r.run(4270, || {
        let mut d = D::open(trio("Ann"));
        d.row(2);
        d.press(1);
        d.press(1);
        d.state()
    });
    r.run(4271, || {
        let mut r = Roster::default();
        r.create("Solo");
        r.players[0].profile = Profile {
            shells: 9000,
            tank: 3,
            level: 2,
            ..Profile::default()
        };
        let mut d = D::open(r);
        d.press(1);
        d.press(0);
        let p = &d.r.active_player().profile;
        json!({"roster": d.roster(), "active": d.r.active_name(), "rows": d.rows(),
            "level": format!("{}-{}", p.tank, p.level)})
    });
    for (k, (tank, level, completed)) in [(1, 4, false), (2, 1, true), (1, 1, true)]
        .into_iter()
        .enumerate()
    {
        r.run(4272 + k as u32, move || {
            let mut r = trio("Ann");
            r.players[0].profile = Profile {
                tank,
                level,
                completed: completed && tank == 1,
                ..Profile::default()
            };
            r.players[1].profile = Profile::default();
            let mut d = D::open(r);
            d.press(4);
            let (title, texts, rows) = (d.title(), d.texts(), d.rows());
            json!({"title": title, "texts": texts, "rows": rows})
        });
    }
    for (k, (row, typed)) in [
        (1i32, "150"),
        (2, " 25 "),
        (1, "640"),
        (1, "641"),
        (1, "0"),
        (1, "-5"),
        (1, "abc"),
        (1, ""),
        (-1, "100"),
    ]
    .into_iter()
    .enumerate()
    {
        r.run(4275 + k as u32, move || {
            let mut d = D::open(trio("Ann"));
            d.press(4);
            if row >= 0 {
                d.row(row as usize - 1);
            }
            d.type_over(typed);
            d.press(0);
            let shells: serde_json::Map<String, Value> =
                d.r.players
                    .iter()
                    .map(|p| (p.name.clone(), json!(p.profile.shells)))
                    .collect();
            json!({"shells": shells, "dialog": d.title()})
        });
    }
    r.skip_range(
        4286,
        4289,
        Skip::NoEquivalent,
        "ProfileDialog._build's `keep` row argument; our list always reopens on the active \
         player (rows checked by T4259-T4269)",
    );
}
