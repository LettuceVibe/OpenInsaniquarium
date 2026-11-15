//! remaster: the Insaniquarium Remaster's board event queue
//! (docs/remaster-port/remaster-rules.md#board-events).
//!
//! The remaster's board keeps a list of plain records (`{"type": ..., x, y,
//! ...}`) that its view drains every frame to play sounds and effects. Our
//! sim plays sounds through [`crate::sound::Played`]; this log is the
//! remaster's queue itself, recorded at the same points with the same
//! fields. It is only filled under `Rules::remaster`, never read by the sim,
//! and never cleared by it: whoever reads it takes it
//! ([`crate::Board::take_events`]).

/// One field value of an event record.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Val {
    F(f64),
    I(i64),
    B(bool),
    S(&'static str),
}

/// One record of the remaster's event queue: its `type` and its other
/// fields, in the order the remaster writes them.
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    pub kind: &'static str,
    pub fields: Vec<(&'static str, Val)>,
}

impl Event {
    /// A record with no fields besides its type.
    pub fn new(kind: &'static str) -> Self {
        Event {
            kind,
            fields: Vec::new(),
        }
    }

    /// A record at a position (`x`, `y` as floats).
    pub fn at(kind: &'static str, x: f64, y: f64) -> Self {
        Event::new(kind).with("x", Val::F(x)).with("y", Val::F(y))
    }

    pub fn with(mut self, key: &'static str, v: Val) -> Self {
        self.fields.push((key, v));
        self
    }

    /// A fish died (`_kill_fish`): `kind` is the remaster's creature name,
    /// from the corpse class the death leaves (`DEAD_CLASS`).
    pub fn starved(corpse_class: i32, x: f64, y: f64) -> Self {
        Event::at("starved", x, y).with("kind", Val::S(creature_name(corpse_class)))
    }
}

/// The remaster's `kind` name of the creature a corpse class comes from.
pub fn creature_name(corpse_class: i32) -> &'static str {
    match corpse_class {
        5 => "oscar",
        6 => "ultra",
        7 => "gekko",
        8 => "penta",
        9 => "grubber",
        10..=12 => "breeder",
        20 => "t6bub",
        21 => "t6coral",
        22 => "t6conch",
        _ => "fish",
    }
}

/// An alien arrived (`_spawn_wave`, summons): its type and position.
pub fn alien_event(kind: i32, x: f64, y: f64) -> Event {
    Event::new("alien")
        .with("kind", Val::I(i64::from(kind)))
        .with("x", Val::F(x))
        .with("y", Val::F(y))
}

/// Push `e` when `on` (the board plays by the remaster's rules).
pub fn log(events: &mut Vec<Event>, on: bool, e: Event) {
    if on {
        events.push(e);
    }
}
