//! Punchy!'s glue: the game's first-person hand, driven by `punchy_engine`.
//!
//! Everything here knows about Minecraft; the engine in `engine/` knows only
//! clips, poses and settings. This module is injected into
//! `crates/horizon-client/src/game.rs` as `crate::game::punchy` (see
//! `horizon-mixin.toml`), which is what lets it reach the game's own fields —
//! the player's motion, the inventory, the swing, the mining and use state —
//! and read them into a [`Frame`] once per frame.
//!
//! The engine then answers with one [`Pose`] per hand. How that pose reaches
//! the hand is the one place where this mod has to know which Horizon build it
//! is running on:
//!
//! * A build that calls the documented `render_hand_pose` hook (API 369) gets
//!   the pose through [`render_hand_pose`], which is the supported way.
//! * This Android snapshot defines that hook but never calls it, so
//!   [`pose_matrix`] applies the same pose to the hand's matrix instead, from
//!   a `RETURN` injection on `first_person::item_pose` and
//!   `player_arm_pose`. [`render_hand_pose`] sets a flag for the frame, and
//!   [`pose_matrix`] stands down when it sees it, so a build that wires the
//!   hook never gets the pose twice.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use punchy_engine::{Engine, Frame, Hand, HandView, Inputs, Motion, Pose, UseAnim};

use crate::mod_api::NativeMod;
use super::shield::OFFHAND_SLOT;

/// The mod's id, as the launcher and the game know it.
pub const MOD_ID: &str = punchy_engine::MOD_ID;
/// The mod's version, as Options > Mods shows it.
pub const MOD_VERSION: &str = punchy_engine::MOD_VERSION;
/// One line for Options > Mods.
pub const MOD_DESCRIPTION: &str = punchy_engine::MOD_DESCRIPTION;
/// The key the inspect animation is bound to, until the player rebinds it.
pub const INSPECT_KEY: &str = "inspect";
/// Where that key starts.
pub const INSPECT_DEFAULT: &str = "key.keyboard.v";
/// How long a frame may be before the engine treats it as a stall.
const MAX_FRAME: f32 = 0.25;

/// The one engine, shared by the client thread and the render thread.
fn engine() -> &'static Mutex<Engine> {
    static ENGINE: OnceLock<Mutex<Engine>> = OnceLock::new();
    ENGINE.get_or_init(|| Mutex::new(Engine::builtin()))
}

/// Whether the settings have been read from the mod's folder yet.
static LOADED: AtomicBool = AtomicBool::new(false);
/// The view's yaw last frame, as bits, to work out how fast it is turning.
static LAST_YAW: AtomicU32 = AtomicU32::new(0);
/// Whether a yaw has been seen yet.
static HAVE_YAW: AtomicBool = AtomicBool::new(false);
/// Whether the documented pose hook fired this frame.
static POSE_HOOK_FIRED: AtomicBool = AtomicBool::new(false);
/// Whether the game draws the main hand on the left.
static MAIN_LEFT: AtomicBool = AtomicBool::new(false);

// ---------------------------------------------------------------------------
// Options > Mods
// ---------------------------------------------------------------------------

/// The mod's row in Options > Mods.
pub fn listed(mods: &mut Vec<NativeMod>) {
    mods.push(NativeMod {
        id: MOD_ID.into(),
        title: format!("Punchy {MOD_VERSION}"),
        description: MOD_DESCRIPTION.into(),
        keys: vec![[
            INSPECT_KEY.into(),
            "Inspect held item".into(),
            INSPECT_DEFAULT.into(),
        ]],
    });
}

/// The mod's settings page: one button per setting.
pub fn page(game: &crate::game::Game<'_>, mod_id: &str, buttons: &mut Vec<String>) {
    if mod_id != MOD_ID {
        return;
    }
    let mut engine = engine().lock().unwrap_or_else(|e| e.into_inner());
    load(game, &mut engine);
    buttons.extend(engine.page());
}

/// A click on one of the page's buttons.
pub fn click(game: &crate::game::Game<'_>, mod_id: &str, button: usize) {
    if mod_id != MOD_ID {
        return;
    }
    {
        let mut engine = engine().lock().unwrap_or_else(|e| e.into_inner());
        load(game, &mut engine);
        engine.click(button);
    }
    save(game);
}

/// Reads the settings the player kept, over the defaults.
fn load(game: &crate::game::Game<'_>, engine: &mut Engine) {
    if LOADED.swap(true, Ordering::Relaxed) {
        return;
    }
    let pairs: Vec<(String, String)> = engine
        .store_settings()
        .into_iter()
        .map(|(key, value)| {
            let kept = game.native_setting(MOD_ID, &key);
            (key, kept.unwrap_or(value))
        })
        .collect();
    engine.load_settings(&pairs);
}

/// Keeps the settings, one file per key, as the game keeps a mod's settings.
fn save(game: &crate::game::Game<'_>) {
    let engine = engine().lock().unwrap_or_else(|e| e.into_inner());
    for (key, value) in engine.store_settings() {
        game.native_set_setting(MOD_ID, &key, &value);
    }
}

// ---------------------------------------------------------------------------
// The frame
// ---------------------------------------------------------------------------

/// Once per frame: read the game, advance the engine.
pub fn frame(game: &mut crate::game::Game<'_>, elapsed: Duration) {
    let dt = elapsed.as_secs_f32().min(MAX_FRAME);
    POSE_HOOK_FIRED.store(false, Ordering::Relaxed);
    let mut motion = motion(game);
    motion.yaw_rate = yaw_rate(motion.yaw, dt);
    let messages = {
        let hands = hands(game);
        let inputs = inputs(game);
        let frame = Frame {
            dt,
            motion,
            hands,
            inputs,
        };
        let mut engine = engine().lock().unwrap_or_else(|e| e.into_inner());
        load(game, &mut engine);
        engine.frame(&frame);
        engine.take_messages()
    };
    for message in messages {
        game.native_chat(&message);
    }
}

/// How the player is moving.
fn motion(game: &crate::game::Game<'_>) -> Motion {
    let Some(player) = game.player.as_ref() else {
        return Motion::default();
    };
    let yaw = player.yaw.to_radians();
    // Sideways speed relative to the view: the velocity along the right
    // vector, `right = (cos yaw, 0, sin yaw)`.
    let lateral = player.velocity.x * yaw.cos() + player.velocity.z * yaw.sin();
    Motion {
        speed: player.speed,
        vertical: player.velocity.y as f32,
        lateral: lateral as f32,
        sprinting: player.sprinting,
        sneaking: player.local_crouching,
        on_ground: player.ground.on_ground,
        falling: !player.ground.on_ground && player.velocity.y < 0.0,
        fall_distance: player.fall_distance as f32,
        swimming: player.swimming,
        climbing: player.last_climbable.is_some(),
        gliding: player.fall_flying,
        spinning: player.auto_spin_attack_ticks > 0,
        riding: player.is_passenger,
        dead: false,
        yaw: player.yaw,
        pitch: player.pitch,
        yaw_rate: 0.0,
        pitch_rate: 0.0,
    }
}

/// How fast the view is turning, in degrees per second.
fn yaw_rate(yaw: f32, dt: f32) -> f32 {
    let last = f32::from_bits(LAST_YAW.load(Ordering::Relaxed));
    LAST_YAW.store(yaw.to_bits(), Ordering::Relaxed);
    if !HAVE_YAW.swap(true, Ordering::Relaxed) || dt <= 0.0 {
        return 0.0;
    }
    let mut delta = yaw - last;
    while delta > 180.0 {
        delta -= 360.0;
    }
    while delta < -180.0 {
        delta += 360.0;
    }
    delta / dt
}

/// What each hand holds, and how the game is drawing it.
fn hands(game: &crate::game::Game<'_>) -> [HandView<'_>; 2] {
    let main = game.stack_in(game.selected);
    let off = game.stack_in(OFFHAND_SLOT);
    let swinging = game.swing.current;
    let progress = game.swing.animation;
    let using = game.used_hand();
    let side = |hand: horizon_client::first_person::Hand| {
        swinging.is_some_and(|c| c.hand == hand)
    };
    [
        view(main, side(horizon_client::first_person::Hand::Main), progress, using == Some(horizon_client::first_person::Hand::Main)),
        view(off, side(horizon_client::first_person::Hand::Off), progress, using == Some(horizon_client::first_person::Hand::Off)),
    ]
}

/// One hand's view of the world.
fn view<'a>(
    stack: Option<&'a horizon_client::items::ItemStack>,
    swinging: bool,
    progress: f32,
    using: bool,
) -> HandView<'a> {
    HandView {
        item: stack.map(|stack| &*stack.item),
        swing: if swinging { progress } else { 0.0 },
        equip: 1.0,
        using,
    }
}

/// What the buttons are doing.
fn inputs(game: &crate::game::Game<'_>) -> Inputs {
    let (slot, remaining) = game.using.unwrap_or((0, 0));
    let duration = game.use_duration.max(1) as f32;
    Inputs {
        attack: game.left,
        mining: game.mining.is_some(),
        mining_progress: game.mining.as_ref().map_or(0.0, |m| m.progress),
        use_button: game.right,
        use_anim: use_anim(game, slot),
        use_progress: if game.using.is_some() {
            1.0 - remaining as f32 / duration
        } else {
            0.0
        },
        inspect: false,
    }
}

/// The use animation the game is showing, as the engine names it. An item the
/// mod's table names overrides the game's own answer.
fn use_anim(game: &crate::game::Game<'_>, slot: usize) -> Option<UseAnim> {
    let stack = game.stack_in(slot)?;
    let components = game
        .pack
        .item_renderer
        .models
        .components(&horizon_client::item_render::stack_view(stack));
    let shown = components
        .get("minecraft:consumable")
        .map_or(horizon_world::consumable::UseAnimation::None, |c| {
            horizon_client::first_person::consumable_animation(c)
        });
    let engine = engine().lock().unwrap_or_else(|e| e.into_inner());
    let named = engine.use_animation(&stack.item);
    Some(match named.unwrap_or(shown) {
        horizon_world::consumable::UseAnimation::None => return None,
        horizon_world::consumable::UseAnimation::Eat => UseAnim::Eat,
        horizon_world::consumable::UseAnimation::Drink => UseAnim::Drink,
        horizon_world::consumable::UseAnimation::Block => UseAnim::Block,
        horizon_world::consumable::UseAnimation::Bow => UseAnim::Bow,
        horizon_world::consumable::UseAnimation::Trident => UseAnim::Trident,
        horizon_world::consumable::UseAnimation::Crossbow => UseAnim::Crossbow,
        horizon_world::consumable::UseAnimation::Spyglass => UseAnim::Spyglass,
        horizon_world::consumable::UseAnimation::TootHorn => UseAnim::TootHorn,
        horizon_world::consumable::UseAnimation::Brush => UseAnim::Brush,
        horizon_world::consumable::UseAnimation::Bundle => UseAnim::Bundle,
        horizon_world::consumable::UseAnimation::Spear => UseAnim::Spear,
    })
}

// ---------------------------------------------------------------------------
// The pose
// ---------------------------------------------------------------------------

/// The documented `render_hand_pose` hook: add this hand's pose to what the
/// game was going to draw.
#[allow(clippy::too_many_arguments)]
pub fn render_hand_pose(
    hand: horizon_client::first_person::Hand,
    x: &mut f32,
    y: &mut f32,
    z: &mut f32,
    pitch: &mut f32,
    yaw: &mut f32,
    roll: &mut f32,
    scale: &mut f32,
) {
    let pose = engine()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .pose(engine_hand(hand));
    *x += pose.offset[0];
    *y += pose.offset[1];
    *z += pose.offset[2];
    *pitch += pose.rotate[0];
    *yaw += pose.rotate[1];
    *roll += pose.rotate[2];
    *scale *= pose.scale;
    POSE_HOOK_FIRED.store(true, Ordering::Relaxed);
}

/// The hand's pose as a matrix, for a build with no pose hook. Stands down
/// when the hook fired this frame, so the pose is never applied twice.
pub fn pose_matrix(left: bool) -> glam::Mat4 {
    if POSE_HOOK_FIRED.load(Ordering::Relaxed) {
        return glam::Mat4::IDENTITY;
    }
    let hand = if left != MAIN_LEFT.load(Ordering::Relaxed) {
        Hand::Off
    } else {
        Hand::Main
    };
    let pose = engine().lock().unwrap_or_else(|e| e.into_inner()).pose(hand);
    glam::Mat4::from_cols_array_2d(&pose.matrix())
}

/// `hand_geometry`'s first line: remember which arm the main hand is on, so
/// [`pose_matrix`] can tell the two hands apart.
pub fn hand_geometry(game: &crate::game::Game<'_>) {
    MAIN_LEFT.store(game.settings.main_hand_left, Ordering::Relaxed);
}

/// The inspect key went down or up: the engine starts or stops the look.
pub fn on_inspect(pressed: bool) {
    engine()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .on_key(INSPECT_KEY, pressed);
}

/// The game's hand, as the engine names it.
fn engine_hand(hand: horizon_client::first_person::Hand) -> Hand {
    match hand {
        horizon_client::first_person::Hand::Main => Hand::Main,
        horizon_client::first_person::Hand::Off => Hand::Off,
    }
}

/// The pose for one hand, as the engine's own type. For tests and logs.
pub fn pose(hand: Hand) -> Pose {
    engine().lock().unwrap_or_else(|e| e.into_inner()).pose(hand)
}
