//! Deterministic Insaniquarium simulation. No Bevy, no I/O, no wall clock:
//! state advances only via fixed ticks and input events.

pub mod alien;
pub mod bilaterus;
pub mod board;
pub mod bonus;
pub mod bonus_round;
pub mod coin;
pub mod difficulty;
pub mod ending;
pub mod event;
pub mod fish;
pub mod food;
pub mod game;
pub mod guppycruncher;
pub mod hatch;
pub mod itchy;
pub mod larva;
pub mod level_save;
pub mod message;
pub mod missile;
pub mod music;
pub mod pet;
pub mod pet_screen;
pub mod players;
pub mod presto;
pub mod profile;
pub mod shop;
pub mod sound;
pub mod starcatcher;
pub mod story;
pub mod tank6;
pub mod t6_assets;
pub mod t6_world;
pub mod virtual_screen;
pub mod virtual_tank;
pub mod vt_bio;
pub mod vt_store;

pub use board::Board;
pub use board::{abyss_jaw, pets_t6};
pub use coin::Coin;
pub use fish::Fish;
pub use food::Food;
