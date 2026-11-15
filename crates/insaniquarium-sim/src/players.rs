//! Named players (remaster port, `docs/remaster-port/players.md`): the
//! roster, its rules (create / select / rename / delete / transfer
//! shells) and the "WHO ARE YOU?" dialogs that drive them. Deluxe keeps
//! the same roster (`userdata/users.dat` + `user%d.dat`, its user dialog);
//! the rules here follow the remaster's `Profiles` where docs/re is silent.
//!
//! Each player owns a [`Profile`]; the active one is mirrored in
//! `Game::profile` (see `Game::roster_synced`). Files are the app's job:
//! the roster's own text holds only ids and names.

use crate::profile::Profile;

/// Longest player name (remaster `Profiles.MAX_NAME`).
pub const MAX_NAME: usize = 24;

/// The name of the placeholder player made when there is no roster yet
/// (remaster: "AA").
pub const PLACEHOLDER_NAME: &str = "AA";

/// Shells a new player starts with (remaster `new_progress`; Deluxe's
/// starting count isn't in docs/re).
pub const NEW_PLAYER_SHELLS: i32 = 200;

/// A new player's progress: 1-1 with [`NEW_PLAYER_SHELLS`].
pub fn new_profile() -> Profile {
    Profile {
        shells: NEW_PLAYER_SHELLS,
        ..Profile::default()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Player {
    /// Stable id: names the player's save folder, survives renames.
    pub id: u32,
    pub name: String,
    pub profile: Profile,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Roster {
    /// In creation order (the list's order).
    pub players: Vec<Player>,
    /// Index of the active player.
    pub active: usize,
    /// The only player is the unnamed one made on first run (or by
    /// migrating a single-profile save): the menu asks for a name, and the
    /// first name entered goes to it.
    pub placeholder: bool,
    /// The next id to hand out (ids are never reused).
    pub next_id: u32,
}

impl Default for Roster {
    fn default() -> Self {
        Roster::fresh(new_profile())
    }
}

/// Trim, cut to [`MAX_NAME`] characters, and keep only what the fonts
/// can draw (printable ASCII).
pub fn clean_name(name: &str) -> String {
    name.trim()
        .chars()
        .filter(|c| c.is_ascii_graphic() || *c == ' ')
        .take(MAX_NAME)
        .collect::<String>()
        .trim()
        .to_string()
}

/// Shells may be transferred once tank 1 is behind the player or the game
/// has been beaten (remaster `can_transfer`; Deluxe's refusal text says
/// "beat the first tank").
pub fn can_transfer(p: &Profile) -> bool {
    p.tank != 1 || p.completed
}

impl Roster {
    /// One placeholder player holding `profile`.
    pub fn fresh(profile: Profile) -> Self {
        Roster {
            players: vec![Player {
                id: 1,
                name: PLACEHOLDER_NAME.into(),
                profile,
            }],
            active: 0,
            placeholder: true,
            next_id: 2,
        }
    }

    pub fn active_player(&self) -> &Player {
        &self.players[self.active]
    }

    pub fn active_name(&self) -> &str {
        &self.active_player().name
    }

    /// Index of `name`, any letter case.
    pub fn find(&self, name: &str) -> Option<usize> {
        let n = name.to_lowercase();
        self.players.iter().position(|p| p.name.to_lowercase() == n)
    }

    /// Why a name can't be used (`None`: it can).
    pub fn name_problem(&self, name: &str, except: Option<usize>) -> Option<NameProblem> {
        let clean = clean_name(name);
        if clean.is_empty() {
            return Some(NameProblem::Invalid);
        }
        match self.find(&clean) {
            Some(i) if Some(i) != except => Some(NameProblem::Taken),
            _ => None,
        }
    }

    /// Add a player and make it active. While the roster is a placeholder,
    /// the placeholder takes the name instead (keeping its progress; the
    /// remaster replaces it, which for a fresh placeholder is the same).
    pub fn create(&mut self, name: &str) -> bool {
        let clean = clean_name(name);
        if self.placeholder {
            // The placeholder's own name is refused while it's unnamed.
            if clean.is_empty() || clean.eq_ignore_ascii_case(PLACEHOLDER_NAME) {
                return false;
            }
            self.players[0].name = clean;
            self.active = 0;
            self.placeholder = false;
            return true;
        }
        if self.name_problem(&clean, None).is_some() {
            return false;
        }
        self.players.push(Player {
            id: self.next_id,
            name: clean,
            profile: new_profile(),
        });
        self.next_id += 1;
        self.active = self.players.len() - 1;
        true
    }

    /// Make `name` active (any case). Choosing the placeholder keeps it as
    /// a real player.
    pub fn select(&mut self, name: &str) -> bool {
        self.placeholder = false;
        match self.find(name) {
            Some(i) => {
                self.active = i;
                true
            }
            None => false,
        }
    }

    /// Rename; refused for an unknown player, a blank name or another
    /// player's name. Changing only the letter case is allowed.
    pub fn rename(&mut self, old: &str, new: &str) -> bool {
        let Some(i) = self.find(old) else {
            return false;
        };
        if self.name_problem(new, Some(i)).is_some() {
            return false;
        }
        self.players[i].name = clean_name(new);
        self.placeholder = false;
        true
    }

    /// Remove `name`; returns the removed player's id. Deleting the active
    /// player activates the first one left; deleting the last leaves a
    /// fresh "AA" that is not a placeholder (remaster).
    pub fn delete(&mut self, name: &str) -> Option<u32> {
        let i = self.find(name)?;
        let was_active = i == self.active;
        let gone = self.players.remove(i).id;
        if self.players.is_empty() {
            self.players.push(Player {
                id: self.next_id,
                name: PLACEHOLDER_NAME.into(),
                profile: new_profile(),
            });
            self.next_id += 1;
            self.placeholder = false;
            self.active = 0;
        } else if was_active {
            self.active = 0;
        } else if i < self.active {
            self.active -= 1;
        }
        Some(gone)
    }

    /// Move `amount` shells from the active player to `to`.
    pub fn transfer_shells(&mut self, to: &str, amount: i32) -> Result<(), TransferProblem> {
        let j = self.find(to).filter(|&j| j != self.active);
        let Some(j) = j else {
            return Err(TransferProblem::ChooseUser);
        };
        if amount < 1 {
            return Err(TransferProblem::BadAmount);
        }
        if amount > self.players[self.active].profile.shells {
            return Err(TransferProblem::TooMany);
        }
        self.players[self.active].profile.shells -= amount;
        let p = &mut self.players[j].profile;
        p.shells = (p.shells + amount).clamp(0, 9_999_999);
        Ok(())
    }

    /// The roster file: `active=<id>`, `placeholder=0|1`, `next_id=<n>`,
    /// then one `player=<id> <name>` line per player in order. Profiles
    /// are saved per player by the app.
    pub fn to_text(&self) -> String {
        let mut s = format!(
            "# OpenInsaniquarium players.\nversion=1\nactive={}\nplaceholder={}\nnext_id={}\n",
            self.active_player().id,
            self.placeholder as u8,
            self.next_id
        );
        for p in &self.players {
            s += &format!("player={} {}\n", p.id, p.name);
        }
        s
    }

    /// Read [`Roster::to_text`], with default profiles (the app fills them
    /// in). `None` if no player could be read.
    pub fn parse(text: &str) -> Option<Self> {
        let mut players: Vec<Player> = Vec::new();
        let (mut active, mut placeholder, mut next_id) = (None, false, 0);
        for line in text.lines() {
            let Some((k, v)) = line.trim().split_once('=') else {
                continue;
            };
            match k.trim() {
                "active" => active = v.trim().parse::<u32>().ok(),
                "placeholder" => placeholder = v.trim() == "1",
                "next_id" => next_id = v.trim().parse().unwrap_or(0),
                "player" => {
                    let Some((id, name)) = v.trim().split_once(' ') else {
                        continue;
                    };
                    let (Ok(id), name) = (id.parse::<u32>(), clean_name(name)) else {
                        continue;
                    };
                    if name.is_empty()
                        || id == 0
                        || players
                            .iter()
                            .any(|p| p.id == id || p.name.eq_ignore_ascii_case(&name))
                    {
                        continue;
                    }
                    players.push(Player {
                        id,
                        name,
                        profile: Profile::default(),
                    });
                }
                _ => {}
            }
        }
        if players.is_empty() {
            return None;
        }
        let max = players.iter().map(|p| p.id).max().unwrap_or(0);
        let active = active
            .and_then(|a| players.iter().position(|p| p.id == a))
            .unwrap_or(0);
        Some(Roster {
            placeholder: placeholder && players.len() == 1,
            players,
            active,
            next_id: next_id.max(max + 1),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameProblem {
    /// Blank (Deluxe shows "Invalid Name").
    Invalid,
    /// In use, any letter case (Deluxe shows "Name Conflict").
    Taken,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferProblem {
    /// No other player chosen (Deluxe shows "Choose User").
    ChooseUser,
    /// Not a whole number of at least 1.
    BadAmount,
    /// More than the active player has (Deluxe: "You don't have that many
    /// shells to transfer.").
    TooMany,
}

// ---------------------------------------------------------------------------
// The dialogs (remaster `ProfileDialog`; Deluxe's texts and buttons are
// the same, but Deluxe answers refusals with message dialogs where the
// remaster only buzzes: see the spec).

/// Rows the user list shows at once (130 px of 16 px rows, remaster).
pub const LIST_ROWS: usize = 8;

/// The first row shown so that `selected` is visible.
pub fn list_first(selected: Option<usize>, rows: usize) -> usize {
    let s = selected.unwrap_or(0);
    s.saturating_sub(LIST_ROWS - 1)
        .min(rows.saturating_sub(LIST_ROWS))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Prompt {
    /// "(Create a New User)" / "Please enter your name."; `first_run`: the
    /// menu's own prompt (its Cancel opens the list).
    NewUser { first_run: bool },
    /// Rename the player at this roster index.
    Rename(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UserDialog {
    /// "WHO ARE YOU?": row 0 is "(Create a New User)", row i the player at
    /// roster index i − 1. Buttons: 0 Rename, 1 Delete, 2 OK, 3 Cancel,
    /// 4 Transfer Shells.
    List { selected: usize },
    /// A name prompt; buttons 0 OK, 1 Cancel.
    Prompt { kind: Prompt, text: String },
    /// "Are You Sure?" before deleting the player at this index; 0 Yes, 1 No.
    ConfirmDelete(usize),
    /// "TRANSFER SHELLS": rows are the other players (roster indices in
    /// `targets`); buttons 0 OK, 1 Cancel.
    Transfer {
        targets: Vec<usize>,
        selected: Option<usize>,
        amount: String,
    },
    /// "Not Allowed" (transfer before tank 1 is beaten); OK → the list.
    NotAllowed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserInput {
    /// A list row was clicked (row index in the whole list).
    Row(usize),
    /// A button, numbered as on [`UserDialog`].
    Button(usize),
    /// Typed text (only printable ASCII is kept).
    Char(char),
    Backspace,
    /// Enter: the dialog's default button (OK / Yes).
    Enter,
    /// Escape: Cancel / No.
    Escape,
}

/// What a dialog step did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserOut {
    Stay,
    /// The dialog closed (the menu rebuilds).
    Close,
    /// Refused (the remaster buzzes); the dialog stays.
    Refused,
    /// Refused and closed (a refused new name).
    RefusedClose,
}

impl UserDialog {
    /// The list with the active player selected.
    pub fn list(roster: &Roster) -> Self {
        UserDialog::List {
            selected: roster.active + 1,
        }
    }

    /// The menu's first-run name prompt.
    pub fn first_run() -> Self {
        UserDialog::Prompt {
            kind: Prompt::NewUser { first_run: true },
            text: String::new(),
        }
    }

    /// The text field and its limit: names, or the transfer amount (9).
    fn field(&mut self) -> Option<(&mut String, usize)> {
        match self {
            UserDialog::Prompt { text, .. } => Some((text, MAX_NAME)),
            UserDialog::Transfer { amount, .. } => Some((amount, 9)),
            _ => None,
        }
    }

    /// Apply one input. Roster changes happen here; deleted players' ids
    /// are pushed to `deleted` (the app removes their files).
    pub fn step(
        &mut self,
        roster: &mut Roster,
        input: UserInput,
        deleted: &mut Vec<u32>,
    ) -> UserOut {
        let input = match input {
            UserInput::Char(c) => {
                if let Some((f, max)) = self.field()
                    && f.chars().count() < max
                    && (c.is_ascii_graphic() || c == ' ')
                {
                    f.push(c);
                }
                return UserOut::Stay;
            }
            UserInput::Backspace => {
                if let Some((f, _)) = self.field() {
                    f.pop();
                }
                return UserOut::Stay;
            }
            UserInput::Enter => UserInput::Button(match self {
                UserDialog::List { .. } => 2,
                _ => 0,
            }),
            UserInput::Escape => UserInput::Button(match self {
                UserDialog::List { .. } => 3,
                UserDialog::NotAllowed => 0,
                _ => 1,
            }),
            i => i,
        };
        let next = match (&*self, input) {
            (UserDialog::List { .. }, UserInput::Row(r)) if r <= roster.players.len() => {
                UserDialog::List { selected: r }
            }
            (UserDialog::List { selected }, UserInput::Button(b)) => {
                let s = *selected;
                match b {
                    // Rename / Delete do nothing on the create row.
                    0 if s >= 1 => UserDialog::Prompt {
                        kind: Prompt::Rename(s - 1),
                        text: roster.players[s - 1].name.clone(),
                    },
                    1 if s >= 1 => UserDialog::ConfirmDelete(s - 1),
                    2 if s == 0 => UserDialog::Prompt {
                        kind: Prompt::NewUser { first_run: false },
                        text: String::new(),
                    },
                    2 => {
                        let name = roster.players[s - 1].name.clone();
                        roster.select(&name);
                        return UserOut::Close;
                    }
                    3 => return UserOut::Close,
                    4 if can_transfer(&roster.active_player().profile) => UserDialog::Transfer {
                        targets: (0..roster.players.len())
                            .filter(|&i| i != roster.active)
                            .collect(),
                        selected: None,
                        amount: String::new(),
                    },
                    4 => UserDialog::NotAllowed,
                    _ => return UserOut::Stay,
                }
            }
            (UserDialog::Prompt { kind, text }, UserInput::Button(0)) => match kind {
                // A new name closes the dialog either way (remaster).
                Prompt::NewUser { .. } => {
                    return if roster.create(text) {
                        UserOut::Close
                    } else {
                        UserOut::RefusedClose
                    };
                }
                Prompt::Rename(i) => {
                    let old = roster.players[*i].name.clone();
                    let ok = roster.rename(&old, text);
                    *self = UserDialog::list(roster);
                    return if ok { UserOut::Stay } else { UserOut::Refused };
                }
            },
            (UserDialog::Prompt { .. }, UserInput::Button(1)) => UserDialog::list(roster),
            (UserDialog::ConfirmDelete(i), UserInput::Button(0)) => {
                let name = roster.players[*i].name.clone();
                deleted.extend(roster.delete(&name));
                UserDialog::list(roster)
            }
            (UserDialog::ConfirmDelete(_), UserInput::Button(1)) => UserDialog::list(roster),
            (
                UserDialog::Transfer {
                    targets, amount, ..
                },
                UserInput::Row(r),
            ) if r < targets.len() => UserDialog::Transfer {
                targets: targets.clone(),
                selected: Some(r),
                amount: amount.clone(),
            },
            (
                UserDialog::Transfer {
                    targets, selected, ..
                },
                UserInput::Button(0),
            ) => {
                let to = selected.map(|s| roster.players[targets[s]].name.clone());
                let UserDialog::Transfer { amount, .. } = &*self else {
                    unreachable!()
                };
                let n = amount.trim().parse::<i32>().unwrap_or(0);
                match roster.transfer_shells(to.as_deref().unwrap_or(""), n) {
                    Ok(()) => UserDialog::list(roster),
                    Err(_) => return UserOut::Refused,
                }
            }
            (UserDialog::Transfer { .. }, UserInput::Button(1)) => UserDialog::list(roster),
            (UserDialog::NotAllowed, UserInput::Button(0)) => UserDialog::list(roster),
            _ => return UserOut::Stay,
        };
        *self = next;
        UserOut::Stay
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roster(names: &[&str]) -> Roster {
        let mut r = Roster::default();
        for n in names {
            assert!(r.create(n));
        }
        r
    }

    fn names(r: &Roster) -> Vec<&str> {
        r.players.iter().map(|p| p.name.as_str()).collect()
    }

    #[test]
    fn fresh_roster_is_one_placeholder() {
        // T2715.
        let r = Roster::default();
        assert_eq!(names(&r), ["AA"]);
        assert!(r.placeholder);
        let p = &r.active_player().profile;
        assert_eq!((p.tank, p.level, p.shells), (1, 1, NEW_PLAYER_SHELLS));
    }

    #[test]
    fn create_names_the_placeholder_then_adds() {
        // T2730, T2731, T2734.
        let mut r = Roster::default();
        assert!(!r.create("aa"), "the placeholder's own name");
        r.players[0].profile.shells = 55;
        assert!(r.create("Lettie"));
        assert_eq!(names(&r), ["Lettie"]);
        assert!(!r.placeholder);
        assert_eq!(r.active_player().profile.shells, 55, "progress kept");
        assert!(r.create("Bea"));
        assert_eq!(names(&r), ["Lettie", "Bea"]);
        assert_eq!(r.active_name(), "Bea");
        assert_eq!(r.active_player().profile.shells, 200);
    }

    #[test]
    fn names_are_trimmed_cut_and_unique() {
        // T2732, T2733.
        let mut r = roster(&["Al"]);
        assert!(r.create("  Spacey  "));
        assert!(r.create("ABCDEFGHIJKLMNOPQRSTUVWXYZ0123"));
        assert_eq!(names(&r)[1..], ["Spacey", "ABCDEFGHIJKLMNOPQRSTUVWX"]);
        for bad in ["", "   ", "al", " AL "] {
            assert!(!r.create(bad), "{bad:?}");
        }
    }

    #[test]
    fn select_rename_delete() {
        // T2735–T2743.
        let mut r = roster(&["Al", "Bea", "Cy"]);
        assert!(r.select("al"));
        assert_eq!(r.active_name(), "Al");
        assert!(!r.select("nobody"));
        assert_eq!(r.active_name(), "Al");
        r.players[0].profile.shells = 4321;
        assert!(r.rename("Al", "Alfred"));
        assert_eq!(
            (r.active_name(), r.active_player().profile.shells),
            ("Alfred", 4321)
        );
        assert!(!r.rename("Bea", "alfred"));
        assert!(!r.rename("Bea", " "));
        assert!(!r.rename("Zed", "Q"));
        assert!(r.rename("Bea", "BEA"), "case only");
        assert_eq!(r.delete("BEA"), Some(2), "Al took the placeholder's id 1");
        assert_eq!(
            (names(&r), r.active_name()),
            (vec!["Alfred", "Cy"], "Alfred")
        );
        r.select("Cy");
        r.delete("Cy");
        assert_eq!(r.active_name(), "Alfred");
        assert_eq!(r.delete("nobody"), None);
        r.delete("Alfred");
        assert_eq!(names(&r), ["AA"]);
        assert!(!r.placeholder, "not a placeholder after deleting the last");
        assert!(r.create("Bea"));
        assert_eq!(names(&r), ["AA", "Bea"]);
    }

    #[test]
    fn deleting_the_active_one_activates_the_first() {
        // T2741, T4268, T4269.
        let mut r = roster(&["Al", "Bea", "Cy"]);
        r.select("Bea");
        r.delete("Bea");
        assert_eq!(r.active_name(), "Al");
        r.select("Cy");
        r.delete("Cy");
        assert_eq!(r.active_name(), "Al");
        r.select("Bea");
        let mut r = roster(&["Al", "Bea", "Cy"]);
        r.select("Cy");
        r.delete("Al");
        assert_eq!(r.active_name(), "Cy", "index follows the list");
    }

    #[test]
    fn shell_transfers() {
        // T2744–T2746.
        let mut p = Profile::default();
        assert!(!can_transfer(&p));
        p.level = 5;
        assert!(!can_transfer(&p));
        p.tank = 2;
        assert!(can_transfer(&p));
        let done = Profile {
            completed: true,
            ..Profile::default()
        };
        assert!(can_transfer(&done), "1-1 after the final boss");
        let mut r = roster(&["Ann", "Bob"]);
        r.select("Ann");
        r.players[0].profile.shells = 640;
        r.players[1].profile.shells = 10;
        assert_eq!(r.transfer_shells("Bob", 641), Err(TransferProblem::TooMany));
        assert_eq!(r.transfer_shells("Bob", 0), Err(TransferProblem::BadAmount));
        assert_eq!(
            r.transfer_shells("Bob", -5),
            Err(TransferProblem::BadAmount)
        );
        assert_eq!(
            r.transfer_shells("Ann", 5),
            Err(TransferProblem::ChooseUser)
        );
        assert_eq!(r.transfer_shells("", 5), Err(TransferProblem::ChooseUser));
        assert_eq!(r.transfer_shells("bob", 150), Ok(()));
        assert_eq!(
            (r.players[0].profile.shells, r.players[1].profile.shells),
            (490, 160)
        );
    }

    #[test]
    fn roster_text_round_trips() {
        let mut r = roster(&["Ann", "Bob Two!"]);
        r.select("Ann");
        let back = Roster::parse(&r.to_text()).unwrap();
        assert_eq!(names(&back), ["Ann", "Bob Two!"]);
        assert_eq!((back.active, back.placeholder, back.next_id), (0, false, 3));
        assert_eq!(back.players[1].id, 2);
        assert!(Roster::parse("junk").is_none());
        assert!(
            Roster::parse(&Roster::default().to_text())
                .unwrap()
                .placeholder
        );
        // An active id that no longer exists falls back to the first (T2718).
        let r = Roster::parse("active=9\nplayer=4 Al\nplayer=5 Bea\n").unwrap();
        assert_eq!((r.active_name(), r.next_id), ("Al", 6));
    }

    fn type_text(d: &mut UserDialog, r: &mut Roster, s: &str) {
        for c in s.chars() {
            d.step(r, UserInput::Char(c), &mut Vec::new());
        }
    }

    fn three() -> Roster {
        let mut r = roster(&["Ann", "Bob", "Cid"]);
        r.select("Ann");
        r
    }

    #[test]
    fn list_dialog_selects_and_cancels() {
        // T4240–T4250.
        let mut r = three();
        r.select("Bob");
        let mut del = Vec::new();
        let mut d = UserDialog::list(&r);
        assert_eq!(d, UserDialog::List { selected: 2 });
        // Rename/Delete do nothing on the create row (T4266).
        d.step(&mut r, UserInput::Row(0), &mut del);
        d.step(&mut r, UserInput::Button(0), &mut del);
        d.step(&mut r, UserInput::Button(1), &mut del);
        assert_eq!(d, UserDialog::List { selected: 0 });
        d.step(&mut r, UserInput::Row(9), &mut del);
        assert_eq!(d, UserDialog::List { selected: 0 }, "below the last row");
        d.step(&mut r, UserInput::Row(3), &mut del);
        assert_eq!(
            d.step(&mut r, UserInput::Button(2), &mut del),
            UserOut::Close
        );
        assert_eq!(r.active_name(), "Cid");
        let mut d = UserDialog::List { selected: 1 };
        assert_eq!(d.step(&mut r, UserInput::Escape, &mut del), UserOut::Close);
        assert_eq!(r.active_name(), "Cid", "Cancel changes nothing");
    }

    #[test]
    fn creating_through_the_dialog() {
        // T4251–T4257.
        for (name, ok) in [
            ("Dee", Some("Dee")),
            ("  Eve  ", Some("Eve")),
            ("ann", None),
            ("", None),
            ("   ", None),
            (
                "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123",
                Some("ABCDEFGHIJKLMNOPQRSTUVWX"),
            ),
        ] {
            let mut r = three();
            let mut d = UserDialog::List { selected: 0 };
            d.step(&mut r, UserInput::Button(2), &mut Vec::new());
            type_text(&mut d, &mut r, name);
            let out = d.step(&mut r, UserInput::Enter, &mut Vec::new());
            match ok {
                Some(n) => {
                    assert_eq!((out, r.active_name()), (UserOut::Close, n));
                    assert_eq!(r.players.len(), 4);
                }
                None => {
                    assert_eq!((out, r.active_name()), (UserOut::RefusedClose, "Ann"));
                    assert_eq!(r.players.len(), 3);
                }
            }
        }
        // Cancel goes back to the list (T4257).
        let mut r = three();
        let mut d = UserDialog::List { selected: 0 };
        d.step(&mut r, UserInput::Button(2), &mut Vec::new());
        d.step(&mut r, UserInput::Button(1), &mut Vec::new());
        assert_eq!(d, UserDialog::List { selected: 1 });
    }

    #[test]
    fn renaming_through_the_dialog() {
        // T4259–T4265.
        for (who, new, want) in [
            (2, "Bobby", ["Ann", "Bobby", "Cid"]),
            (1, "Anna", ["Anna", "Bob", "Cid"]),
            (2, "ann", ["Ann", "Bob", "Cid"]),
            (2, "", ["Ann", "Bob", "Cid"]),
            (2, "BOB", ["Ann", "BOB", "Cid"]),
            (3, "  Cy ", ["Ann", "Bob", "Cy"]),
        ] {
            let mut r = three();
            let mut d = UserDialog::List { selected: who };
            d.step(&mut r, UserInput::Button(0), &mut Vec::new());
            for _ in 0..10 {
                d.step(&mut r, UserInput::Backspace, &mut Vec::new());
            }
            type_text(&mut d, &mut r, new);
            d.step(&mut r, UserInput::Button(0), &mut Vec::new());
            assert_eq!(names(&r), want, "{new:?}");
            assert_eq!(d, UserDialog::List { selected: 1 }, "the active one");
        }
        let mut r = three();
        let mut d = UserDialog::List { selected: 2 };
        d.step(&mut r, UserInput::Button(0), &mut Vec::new());
        assert_eq!(
            d,
            UserDialog::Prompt {
                kind: Prompt::Rename(1),
                text: "Bob".into()
            }
        );
        d.step(&mut r, UserInput::Escape, &mut Vec::new());
        assert_eq!(names(&r), ["Ann", "Bob", "Cid"]);
    }

    #[test]
    fn deleting_through_the_dialog() {
        // T4267–T4271.
        let mut r = three();
        let mut del = Vec::new();
        let mut d = UserDialog::List { selected: 2 };
        d.step(&mut r, UserInput::Button(1), &mut del);
        assert_eq!(d, UserDialog::ConfirmDelete(1));
        d.step(&mut r, UserInput::Button(1), &mut del);
        assert_eq!(names(&r).len(), 3, "No keeps the user");
        d = UserDialog::List { selected: 2 };
        d.step(&mut r, UserInput::Button(1), &mut del);
        d.step(&mut r, UserInput::Button(0), &mut del);
        assert_eq!((names(&r), del.clone()), (vec!["Ann", "Cid"], vec![2]));
        assert_eq!(d, UserDialog::List { selected: 1 });
        // The only user: a fresh AA at 1-1.
        let mut r = roster(&["Solo"]);
        let mut d = UserDialog::List { selected: 1 };
        d.step(&mut r, UserInput::Button(1), &mut del);
        d.step(&mut r, UserInput::Enter, &mut del);
        assert_eq!(names(&r), ["AA"]);
        assert_eq!(r.active_player().profile.level, 1);
    }

    #[test]
    fn transferring_through_the_dialog() {
        // T4272–T4283.
        let mut r = three();
        let mut del = Vec::new();
        let mut d = UserDialog::list(&r);
        d.step(&mut r, UserInput::Button(4), &mut del);
        assert_eq!(d, UserDialog::NotAllowed, "still on tank 1");
        d.step(&mut r, UserInput::Button(0), &mut del);
        assert!(matches!(d, UserDialog::List { .. }));
        r.players[0].profile.tank = 2;
        r.players[0].profile.shells = 640;
        r.players[1].profile.shells = 10;
        r.players[2].profile.shells = 0;
        d.step(&mut r, UserInput::Button(4), &mut del);
        assert!(matches!(&d, UserDialog::Transfer { targets, .. } if targets == &[1, 2]));
        type_text(&mut d, &mut r, "100");
        assert_eq!(
            d.step(&mut r, UserInput::Button(0), &mut del),
            UserOut::Refused,
            "nobody"
        );
        for amount in ["641", "0", "-5", "abc", ""] {
            d.step(&mut r, UserInput::Row(0), &mut del);
            for _ in 0..9 {
                d.step(&mut r, UserInput::Backspace, &mut del);
            }
            type_text(&mut d, &mut r, amount);
            assert_eq!(
                d.step(&mut r, UserInput::Button(0), &mut del),
                UserOut::Refused
            );
        }
        for _ in 0..9 {
            d.step(&mut r, UserInput::Backspace, &mut del);
        }
        d.step(&mut r, UserInput::Row(1), &mut del);
        type_text(&mut d, &mut r, " 25 ");
        d.step(&mut r, UserInput::Button(0), &mut del);
        assert!(matches!(d, UserDialog::List { .. }));
        let shells: Vec<i32> = r.players.iter().map(|p| p.profile.shells).collect();
        assert_eq!(shells, [615, 10, 25]);
    }

    #[test]
    fn list_scrolls_to_the_selection() {
        assert_eq!(list_first(Some(2), 20), 0);
        assert_eq!(list_first(Some(10), 20), 3);
        assert_eq!(list_first(Some(19), 20), 12);
        assert_eq!(list_first(None, 3), 0);
    }
}
