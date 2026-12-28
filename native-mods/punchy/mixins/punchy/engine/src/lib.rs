//! Punchy Horizon's animation engine.
//!
//! This crate is the whole of Punchy!'s first-person animation behaviour with
//! nothing of Minecraft in it: clips, the state machine that picks one, the
//! pendulum that swings a lantern, the settings a player turns on and off, and
//! the pose that comes out of all of it. The Horizon glue in
//! `mixins/punchy/` is a few dozen lines that read the game's own state into a
//! [`Frame`], call [`Engine::frame`], and hand the resulting [`Pose`] back to
//! the game's first-person hand.
//!
//! Everything here is plain data, so it is testable without a game: `cargo
//! test -p punchy-engine` runs the state machine, the clip parser and the
//! shipped animation files on any machine, including the Android build
//! service's.
//!
//! # The shape of an animation
//!
//! Horizon draws one pose per first-person hand. A mod may add to its
//! translation (in blocks) and its rotation (in degrees) and multiply its
//! scale — that is the whole of the first-person hook. Punchy! on Java works
//! the same way one level up: an animation is a set of keyframes over those
//! channels, one clip per action, blended by a state machine.
//!
//! # Layout
//!
//! * [`json`] — a JSON reader for the data files (no dependencies).
//! * [`clip`] — one animation: its channels, its length, its hand.
//! * [`sample`] — easing and interpolation.
//! * [`pose`] — the translation/rotation/scale a hand is turned by.
//! * [`items`] — what a held item is (a sword, a pickaxe, a lantern).
//! * [`settings`] — the Options > Mods page and the values behind it.
//! * [`physics`] — the pendulum of a swinging held item.
//! * [`packs`] — the clips of a pack, layered over the defaults.
//! * [`clips`] — the animation files this mod ships, compiled in.
//! * [`state`] — the engine: motion in, a pose per hand out.

pub mod clip;
pub mod clips;
pub mod items;
pub mod json;
pub mod packs;
pub mod physics;
pub mod pose;
pub mod sample;
pub mod settings;
pub mod state;

pub use clip::{Channel, Clip, Key};
pub use items::{ItemRules, Kind, UseAnim};
pub use packs::PackSet;
pub use physics::{Pendulum, Spring};
pub use pose::{Hand, Pose};
pub use sample::Ease;
pub use settings::{Control, Settings};
pub use state::{Action, DigPhase, Engine, Frame, HandView, Inputs, ModKey, Motion};

/// The mod's id, as the launcher and the game know it.
pub const MOD_ID: &str = "punchy";

/// The mod's version, as Options > Mods shows it.
pub const MOD_VERSION: &str = "0.1.0";

/// One line for Options > Mods.
pub const MOD_DESCRIPTION: &str =
    "First-person hand animations: attack combos, digging, placing, eating, \
     inspecting, and a lantern that swings as you move.";

/// How many actions one clip list may hold for one item class.
pub const MAX_COMBO: usize = 6;
