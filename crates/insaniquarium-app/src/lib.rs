//! Insaniquarium frontend library: game-specific asset handling shared by the
//! game binary and tools (asset browser). `scene` and `render` are
//! Bevy-free: what a frame shows, and a CPU compositor for it.

pub mod assets;
pub mod framediff;
pub mod hd;
pub mod hud;
pub mod menus;
pub mod pet_text;
pub mod players_store;
pub mod render;
pub mod save;
pub mod scene;
pub mod screen_layout;
pub mod settings;
pub mod setup;
pub mod song;
pub mod story;
pub mod t6_data;
pub mod text;
pub mod vt_save;
pub mod vt_layout;
pub mod vt_text;
pub mod view_fx;
