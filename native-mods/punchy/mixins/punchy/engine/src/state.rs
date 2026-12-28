//! The engine: motion in, a pose per hand out.
//!
//! One [`Engine`] per game. Every frame the glue hands it a [`Frame`] — how
//! the player is moving, what each hand holds, what the buttons are doing —
//! and reads back [`Engine::pose`] for each hand. Between those two calls the
//! engine:
//!
//! 1. picks the **base** clip from the movement (idle, walk, sprint, swim,
//!    climb, crouch, glide) and crossfades to it when that changes;
//! 2. starts **actions** from what happened (a swing, a dig, a placement, a
//!    use, a jump, a landing, the inspect key) and lets one run over the base;
//! 3. samples both, blends them, and adds the pendulum of a swinging item, the
//!    lag of a hand behind a turning view, and the hand position the player
//!    chose;
//! 4. keeps the result inside what the game's hook applies.
//!
//! A clip that isn't in the pack set is simply not played: the base stays, so
//! a missing animation is never a broken hand.

use crate::clip::Clip;
use crate::items::{ItemRules, Kind, UseAnim};
use crate::packs::PackSet;
use crate::physics::{Pendulum, Swing};
use crate::pose::{Hand, Pose};
use crate::settings::Settings;

/// How long two attacks stay one combo, in seconds.
pub const COMBO_WINDOW: f32 = 0.9;
/// How long a base clip takes to crossfade into the next, in seconds.
pub const BASE_BLEND: f32 = 0.16;
/// The longest frame the engine advances by, in seconds: a stall must not
/// skip a clip's whole life.
pub const MAX_FRAME: f32 = 0.25;
/// How far a fall must be to land hard, in blocks.
pub const HARD_LANDING: f32 = 3.0;
/// How fast a walk is, in blocks per second, before the walk clip plays.
pub const WALKING: f32 = 0.35;
/// How far into a dig's first swing the loop takes over, in seconds.
pub const DIG_TO_LOOP: f32 = 0.18;
/// How long a looping action may run before it ends anyway, in seconds, so a
/// stuck input can't hold the hand forever.
pub const MAX_LOOP: f32 = 8.0;

/// How the player is moving this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    /// Horizontal speed, in blocks per second.
    pub speed: f32,
    /// Vertical speed, in blocks per second (positive is up).
    pub vertical: f32,
    /// Sideways speed relative to the view, in blocks per second.
    pub lateral: f32,
    /// Whether the player is sprinting.
    pub sprinting: bool,
    /// Whether the player is sneaking.
    pub sneaking: bool,
    /// Whether the player stands on something.
    pub on_ground: bool,
    /// Whether the player is falling (not on the ground, going down).
    pub falling: bool,
    /// How far the player has fallen, in blocks.
    pub fall_distance: f32,
    /// Whether the player is swimming.
    pub swimming: bool,
    /// Whether the player is climbing a ladder or a vine.
    pub climbing: bool,
    /// Whether the player is gliding with elytra.
    pub gliding: bool,
    /// Whether the player is spinning from Riptide.
    pub spinning: bool,
    /// Whether the player rides something.
    pub riding: bool,
    /// Whether the player is dead or dying.
    pub dead: bool,
    /// The view's yaw, in degrees.
    pub yaw: f32,
    /// The view's pitch, in degrees.
    pub pitch: f32,
    /// How fast the view is turning, in degrees per second.
    pub yaw_rate: f32,
    /// How fast the view is pitching, in degrees per second.
    pub pitch_rate: f32,
}

impl Motion {
    /// A player standing still on the ground.
    ///
    /// This is written out in full rather than with `..Motion::default()`,
    /// because `Default` is defined in terms of it: the two would call each
    /// other forever.
    pub fn standing() -> Motion {
        Motion {
            speed: 0.0,
            vertical: 0.0,
            lateral: 0.0,
            sprinting: false,
            sneaking: false,
            on_ground: true,
            falling: false,
            fall_distance: 0.0,
            swimming: false,
            climbing: false,
            gliding: false,
            spinning: false,
            riding: false,
            dead: false,
            yaw: 0.0,
            pitch: 0.0,
            yaw_rate: 0.0,
            pitch_rate: 0.0,
        }
    }
}

impl Default for Motion {
    fn default() -> Self {
        Motion::standing()
    }
}

/// What one first-person hand holds and how the game draws it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HandView<'a> {
    /// The held item's id, or None for an empty hand.
    pub item: Option<&'a str>,
    /// The swing's progress, 0 to 1, 0 when the hand isn't swinging.
    pub swing: f32,
    /// How far the hand has risen into view, 0 (gone) to 1 (in place).
    pub equip: f32,
    /// Whether this is the hand the item in use is in.
    pub using: bool,
}

impl<'a> HandView<'a> {
    /// An empty hand, in place.
    pub fn empty() -> HandView<'a> {
        HandView {
            item: None,
            swing: 0.0,
            equip: 1.0,
            using: false,
        }
    }
}

impl<'a> Default for HandView<'a> {
    fn default() -> Self {
        HandView::empty()
    }
}

/// What the buttons are doing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Inputs {
    /// The attack button is held.
    pub attack: bool,
    /// The player is mining a block.
    pub mining: bool,
    /// How far the block being mined is broken, 0 to 1.
    pub mining_progress: f32,
    /// The use button is held.
    pub use_button: bool,
    /// The use button's animation, when the game is using an item.
    pub use_anim: Option<UseAnim>,
    /// How far a use has got, 0 to 1.
    pub use_progress: f32,
    /// The inspect key is held.
    pub inspect: bool,
}

/// Everything the engine is told about one frame.
#[derive(Clone, Copy, Debug)]
pub struct Frame<'a> {
    /// Seconds since the last frame.
    pub dt: f32,
    /// How the player is moving.
    pub motion: Motion,
    /// The two hands, main first.
    pub hands: [HandView<'a>; 2],
    /// What the buttons are doing.
    pub inputs: Inputs,
}

/// The movement clip playing under an action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Base {
    /// Standing still.
    Idle,
    /// Walking.
    Walk,
    /// Sprinting.
    Sprint,
    /// Swimming.
    Swim,
    /// Climbing a ladder or a vine.
    Climb,
    /// Sneaking.
    Crouch,
    /// Gliding.
    Glide,
}

impl Base {
    /// Every base state, for a data file's documentation.
    pub const ALL: [Base; 7] = [
        Base::Idle,
        Base::Walk,
        Base::Sprint,
        Base::Swim,
        Base::Climb,
        Base::Crouch,
        Base::Glide,
    ];

    /// The base state's name, and the last part of its clip's id.
    pub fn name(self) -> &'static str {
        match self {
            Base::Idle => "idle",
            Base::Walk => "walk",
            Base::Sprint => "sprint",
            Base::Swim => "swim",
            Base::Climb => "climb",
            Base::Crouch => "crouch",
            Base::Glide => "glide",
        }
    }

    /// The clip id this base state plays.
    pub fn clip_id(self) -> &'static str {
        match self {
            Base::Idle => "punchy.base.idle",
            Base::Walk => "punchy.base.walk",
            Base::Sprint => "punchy.base.sprint",
            Base::Swim => "punchy.base.swim",
            Base::Climb => "punchy.base.climb",
            Base::Crouch => "punchy.base.crouch",
            Base::Glide => "punchy.base.glide",
        }
    }
}

/// Where a dig is: reaching for the block, working at it, or letting go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DigPhase {
    /// The first swing at a block.
    Start,
    /// Working at it, over and over.
    Loop,
    /// Letting go.
    End,
}

impl DigPhase {
    /// The phase's name, and the last part of its clip's id.
    pub fn name(self) -> &'static str {
        match self {
            DigPhase::Start => "start",
            DigPhase::Loop => "loop",
            DigPhase::End => "end",
        }
    }
}

/// Something the hand is doing over the base clip.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// A swing at something: which tool, which swing of its combo, whether it
    /// was a critical hit.
    Attack {
        /// The tool's clip stem (`sword`, `pickaxe`, `other`).
        stem: String,
        /// Which swing of the combo, from 0.
        combo: usize,
        /// Whether it was a critical hit.
        crit: bool,
    },
    /// Working at a block.
    Dig {
        /// The tool's clip stem.
        stem: String,
        /// Where in the dig it is.
        phase: DigPhase,
    },
    /// Setting a block down.
    Place,
    /// An item in use over time: eaten, drunk, drawn, raised.
    Use {
        /// Which use animation the game is showing.
        anim: UseAnim,
    },
    /// Turning the held item to look at it.
    Inspect {
        /// The item's clip stem.
        stem: String,
    },
    /// A shield raised.
    Block,
    /// Riptide's spin.
    Riptide,
    /// Leaving the ground.
    Jump,
    /// Coming back down on it.
    Land {
        /// Whether the fall was a hard one.
        hard: bool,
    },
    /// A clip a pack bound to one of the mod's keys.
    Pack {
        /// The clip's id.
        clip: String,
    },
}

impl Action {
    /// The action's clip ids, best first: the engine plays the first one a
    /// pack has, so a pack may ship only some of them.
    pub fn clip_ids(&self) -> Vec<String> {
        match self {
            Action::Attack { stem, combo, crit } => {
                let mut ids = Vec::new();
                if *crit {
                    ids.push(format!("punchy.attack.{stem}.crit"));
                }
                ids.push(format!("punchy.attack.{stem}.{}", combo + 1));
                if *combo > 0 {
                    ids.push(format!("punchy.attack.{stem}.1"));
                }
                if stem != "other" {
                    ids.push(format!("punchy.attack.other.{}", combo + 1));
                    ids.push("punchy.attack.other.1".to_owned());
                }
                ids
            }
            Action::Dig { stem, phase } => {
                let phase = phase.name();
                let mut ids = vec![format!("punchy.dig.{stem}.{phase}")];
                if stem != "other" {
                    ids.push(format!("punchy.dig.other.{phase}"));
                }
                if phase != "loop" {
                    ids.push(format!("punchy.dig.{stem}.loop"));
                }
                ids
            }
            Action::Place => vec!["punchy.place".to_owned()],
            Action::Use { anim } => match anim.stem() {
                Some(stem) => vec![format!("punchy.use.{stem}")],
                None => Vec::new(),
            },
            Action::Inspect { stem } => {
                let mut ids = vec![format!("punchy.inspect.{stem}")];
                if stem != "other" {
                    ids.push("punchy.inspect.other".to_owned());
                }
                ids
            }
            Action::Block => vec!["punchy.use.block".to_owned(), "punchy.block".to_owned()],
            Action::Riptide => vec!["punchy.attack.riptide".to_owned()],
            Action::Jump => vec!["punchy.jump".to_owned()],
            Action::Land { hard } => {
                if *hard {
                    vec![
                        "punchy.land.hard".to_owned(),
                        "punchy.land.soft".to_owned(),
                    ]
                } else {
                    vec!["punchy.land.soft".to_owned()]
                }
            }
            Action::Pack { clip } => vec![clip.clone()],
        }
    }

    /// Whether this action is allowed by the settings.
    pub fn allowed(&self, settings: &Settings) -> bool {
        match self {
            Action::Attack { .. } => settings.attack,
            Action::Dig { .. } => settings.dig,
            Action::Place => settings.place,
            Action::Use { anim } => match anim {
                UseAnim::Eat | UseAnim::Drink | UseAnim::Brush | UseAnim::Bundle => settings.eat,
                UseAnim::Block => settings.block,
                UseAnim::Bow | UseAnim::Trident | UseAnim::Crossbow | UseAnim::Spear => {
                    settings.ranged
                }
                UseAnim::Spyglass | UseAnim::TootHorn | UseAnim::None => true,
            },
            Action::Inspect { .. } => settings.inspect,
            Action::Block => settings.block,
            Action::Riptide => settings.riptide,
            Action::Jump | Action::Land { .. } => settings.jump,
            Action::Pack { .. } => true,
        }
    }

    /// How long this action may hold the hand, in seconds, before the base
    /// takes it back. None means it ends with the input that started it.
    pub fn holds(&self) -> Option<f32> {
        match self {
            Action::Use { .. } | Action::Inspect { .. } | Action::Block => None,
            Action::Dig { phase, .. } => match phase {
                DigPhase::Loop => None,
                _ => Some(0.5),
            },
            _ => Some(1.0),
        }
    }
}

/// A key the mod owns, as Options > Mods lists it for rebinding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModKey {
    /// The key's name, as [`Engine::on_key`] sees it.
    pub name: String,
    /// What the controls page calls it.
    pub label: String,
    /// The key as `options.txt` writes it, `key.keyboard.v`.
    pub default: String,
    /// A clip to play when the key goes down, for a pack's own animation.
    pub clip: Option<String>,
}

impl ModKey {
    /// A key that plays one clip.
    pub fn clip(name: &str, label: &str, default: &str, clip: &str) -> ModKey {
        ModKey {
            name: name.to_owned(),
            label: label.to_owned(),
            default: default.to_owned(),
            clip: Some(clip.to_owned()),
        }
    }
}

/// The engine's own state, frame to frame.
#[derive(Clone, Debug)]
struct State {
    base: Base,
    base_time: f32,
    /// The clip being crossfaded away from, and how far into it it was.
    from: Option<(String, f32)>,
    /// How far the crossfade has got, 0 to 1.
    blend: f32,
    action: Option<Action>,
    action_clip: Option<String>,
    action_time: f32,
    last_swing: [f32; 2],
    was_mining: bool,
    /// How long the player has been mining this block, in seconds.
    mining_time: f32,
    was_using: bool,
    was_ground: bool,
    last_attack: f32,
    combo: usize,
    inspect: bool,
}

impl Default for State {
    fn default() -> State {
        State {
            base: Base::Idle,
            base_time: 0.0,
            from: None,
            blend: 1.0,
            action: None,
            action_clip: None,
            action_time: 0.0,
            last_swing: [0.0, 0.0],
            was_mining: false,
            mining_time: 0.0,
            was_using: false,
            was_ground: true,
            last_attack: -10.0,
            combo: 0,
            inspect: false,
        }
    }
}

/// The animation engine: one per game.
#[derive(Clone, Debug)]
pub struct Engine {
    packs: PackSet,
    rules: ItemRules,
    settings: Settings,
    keys: Vec<ModKey>,
    state: State,
    pendulum: Pendulum,
    pendulum_pose: Pose,
    poses: [Pose; 2],
    time: f32,
    /// This frame's motion, as the engine saw it last frame.
    motion_before: Motion,
    /// Messages for chat when the debug setting is on.
    messages: Vec<String>,
    /// What went wrong while loading, logged once.
    warnings: Vec<String>,
}

impl Engine {
    /// An engine over the clips and item table this mod ships.
    pub fn builtin() -> Engine {
        Engine::new(crate::clips::CLIPS, crate::clips::ITEMS)
    }

    /// An engine over the clips and item table the mod compiled in.
    ///
    /// `clips` are the data files, each as its path in the bundle and its
    /// bytes; `items` is `items.json`. A file that doesn't read is left out
    /// and said in [`Engine::warnings`], so one bad animation can't stop the
    /// mod from running.
    pub fn new(clips: &[(&str, &[u8])], items: &[u8]) -> Engine {
        let mut engine = Engine {
            packs: PackSet::new(),
            rules: ItemRules::default(),
            settings: Settings::defaults(),
            keys: Vec::new(),
            state: State::default(),
            pendulum: Pendulum::new(),
            pendulum_pose: Pose::identity(),
            poses: [Pose::identity(), Pose::identity()],
            time: 0.0,
            motion_before: Motion::standing(),
            messages: Vec::new(),
            warnings: Vec::new(),
        };
        engine.load(clips, items);
        engine
    }

    /// Reads the clips and the item table again, as a pack change asks.
    pub fn load(&mut self, clips: &[(&str, &[u8])], items: &[u8]) {
        let mut packs = PackSet::new();
        for (file, bytes) in clips {
            if let Err(err) = packs.add(file, bytes) {
                self.warn(err);
            }
        }
        self.packs = packs;
        match crate::json::parse_bytes(items).and_then(|json| ItemRules::parse(&json)) {
            Ok(rules) => self.rules = rules,
            Err(err) => self.warn(err),
        }
        self.state = State::default();
        self.pendulum.reset();
    }

    /// Adds a clip over the ones already loaded, as a pack's file does.
    pub fn add_clip(&mut self, file: &str, bytes: &[u8]) -> Result<usize, String> {
        self.packs.add(file, bytes)
    }

    /// The clips this engine has.
    pub fn packs(&self) -> &PackSet {
        &self.packs
    }

    /// The item table.
    pub fn rules(&self) -> &ItemRules {
        &self.rules
    }

    /// The player's settings.
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// The player's settings, to change.
    pub fn settings_mut(&mut self) -> &mut Settings {
        &mut self.settings
    }

    /// Takes the settings a store holds.
    pub fn load_settings(&mut self, pairs: &[(String, String)]) {
        self.settings = Settings::load(pairs);
    }

    /// The settings as a store wants them.
    pub fn store_settings(&self) -> Vec<(String, String)> {
        self.settings.store()
    }

    /// The settings page's buttons.
    pub fn page(&self) -> Vec<String> {
        self.settings.page()
    }

    /// Button `index` of the page was clicked.
    pub fn click(&mut self, index: usize) {
        let row = self.page().get(index).cloned().unwrap_or_default();
        self.settings.click(index);
        self.say(format!("Punchy: {row}"));
    }

    /// The keys the mod owns, as Options > Mods lists them.
    pub fn register_keys(&mut self, keys: Vec<ModKey>) {
        self.keys = keys;
    }

    /// The keys the mod owns.
    pub fn keys(&self) -> &[ModKey] {
        &self.keys
    }

    /// A key of the mod's went down or up. True when the mod owns it.
    pub fn on_key(&mut self, name: &str, pressed: bool) -> bool {
        if name == "inspect" {
            self.state.inspect = pressed;
            return true;
        }
        match self.keys.iter().find(|key| key.name == name) {
            Some(key) => {
                if pressed {
                    if let Some(clip) = &key.clip {
                        self.start(Action::Pack { clip: clip.clone() });
                    }
                }
                true
            }
            None => false,
        }
    }

    /// The first-person use animation an item should have, if the item table
    /// names one. `None` leaves the game's own answer alone.
    pub fn use_animation(&self, item: &str) -> Option<UseAnim> {
        self.rules.use_animation(item)
    }

    /// Advances the engine by one frame.
    pub fn frame(&mut self, frame: &Frame) {
        let dt = frame.dt.clamp(0.0, MAX_FRAME);
        self.time += dt;
        if !self.settings.enabled {
            self.poses = [Pose::identity(), Pose::identity()];
            self.state = State::default();
            self.pendulum.reset();
            self.pendulum_pose = Pose::identity();
            self.motion_before = frame.motion;
            return;
        }
        self.choose_base(frame);
        self.notice(frame);
        self.advance_action(dt * self.settings.speed.max(0.01), frame);
        self.advance_base(dt * self.settings.speed.max(0.01));
        self.swing_the_pendulum(dt, frame);
        self.poses = [self.compose(Hand::Main, frame), self.compose(Hand::Off, frame)];
        self.motion_before = frame.motion;
    }

    /// One hand's pose, as computed by the last [`Engine::frame`].
    pub fn pose(&self, hand: Hand) -> Pose {
        self.poses[hand.index()]
    }

    /// Whether the mod is doing anything at all this frame.
    pub fn quiet(&self) -> bool {
        self.poses.iter().all(Pose::is_identity)
    }

    /// The lines the engine wants said in chat, and clears them. The glue
    /// shows them when the debug setting is on.
    pub fn take_messages(&mut self) -> Vec<String> {
        std::mem::take(&mut self.messages)
    }

    /// What has gone wrong while loading: a file that didn't read, an item
    /// table with a typo. The glue logs these once.
    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    fn warn(&mut self, message: String) {
        if !self.warnings.contains(&message) {
            self.warnings.push(message);
        }
    }

    fn say(&mut self, message: String) {
        if self.settings.debug && !self.messages.contains(&message) {
            self.messages.push(message);
        }
    }

    /// The clip with `id`, if a pack has it.
    fn clip(&self, id: &str) -> Option<&Clip> {
        self.packs.get(id)
    }

    /// The first clip of `ids` a pack has.
    fn first_clip(&self, ids: &[String]) -> Option<String> {
        ids.iter()
            .find(|id| self.packs.get(id).is_some())
            .cloned()
    }

    /// Starts an action, resolving the clip it will play now. An action no
    /// pack has a clip for is not started at all: the base clip carries on.
    fn start(&mut self, action: Action) {
        if !action.allowed(&self.settings) {
            return;
        }
        let ids = action.clip_ids();
        let Some(clip) = self.first_clip(&ids) else {
            self.say(format!(
                "Punchy: no clip for {}",
                ids.first().cloned().unwrap_or_default()
            ));
            return;
        };
        self.state.action_clip = Some(clip);
        self.state.action = Some(action);
        self.state.action_time = 0.0;
    }

    /// Stops the action, letting the base clip take the hand back.
    fn stop(&mut self) {
        self.state.action = None;
        self.state.action_clip = None;
        self.state.action_time = 0.0;
    }

    /// Picks the base clip from the movement, crossfading when it changes.
    fn choose_base(&mut self, frame: &Frame) {
        let motion = &frame.motion;
        let base = if motion.dead || motion.spinning || motion.riding {
            Base::Idle
        } else if motion.climbing && self.settings.climb {
            Base::Climb
        } else if motion.gliding {
            Base::Glide
        } else if motion.swimming && self.settings.swim {
            Base::Swim
        } else if motion.sneaking {
            Base::Crouch
        } else if motion.sprinting && motion.speed > WALKING && self.settings.sprint {
            Base::Sprint
        } else if motion.speed > WALKING && self.settings.walk {
            Base::Walk
        } else {
            Base::Idle
        };
        if base != self.state.base {
            let from = if self.clip(self.state.base.clip_id()).is_some() {
                Some((self.state.base.clip_id().to_owned(), self.state.base_time))
            } else {
                None
            };
            self.state.from = from;
            self.state.base = base;
            self.state.base_time = 0.0;
            self.state.blend = 0.0;
        }
    }

    /// Starts the actions the frame's events ask for.
    fn notice(&mut self, frame: &Frame) {
        let inputs = &frame.inputs;
        let motion = &frame.motion;

        // A swing starting: the combo's next swing, or the first.
        for (index, hand) in frame.hands.iter().enumerate() {
            let started = hand.swing > 0.0 && self.state.last_swing[index] <= 0.0;
            self.state.last_swing[index] = hand.swing;
            if !started {
                continue;
            }
            if self.rules.blacklisted(hand.item.unwrap_or("")) {
                continue;
            }
            let kind = self.kind_of(hand.item);
            if motion.spinning {
                self.start(Action::Riptide);
                continue;
            }
            // Right clicking something that isn't a tool sets a block down
            // (or throws it): that is its own animation, not a swing.
            if inputs.use_button && kind != Kind::Empty && !kind.swings() {
                self.start(Action::Place);
                continue;
            }
            let crit = !motion.on_ground && motion.vertical < -0.05;
            let within = self.time - self.state.last_attack <= COMBO_WINDOW;
            self.state.combo = if within && self.settings.combo {
                (self.state.combo + 1) % crate::MAX_COMBO
            } else {
                0
            };
            self.state.last_attack = self.time;
            self.start(Action::Attack {
                stem: kind.stem().unwrap_or("other").to_owned(),
                combo: self.state.combo,
                crit,
            });
        }

        // Mining: a start, a loop, an end.
        if inputs.mining {
            self.state.mining_time += frame.dt.min(MAX_FRAME);
            let looping = matches!(
                &self.state.action,
                Some(Action::Dig {
                    phase: DigPhase::Loop,
                    ..
                })
            );
            if !self.state.was_mining {
                let stem = self.held_stem(frame, Hand::Main);
                self.start(Action::Dig {
                    stem,
                    phase: DigPhase::Start,
                });
            } else if !looping && self.state.mining_time > DIG_TO_LOOP {
                let stem = self.held_stem(frame, Hand::Main);
                self.start(Action::Dig {
                    stem,
                    phase: DigPhase::Loop,
                });
            }
        } else {
            if self.state.was_mining {
                let stem = match &self.state.action {
                    Some(Action::Dig { stem, .. }) => stem.clone(),
                    _ => self.held_stem(frame, Hand::Main),
                };
                self.start(Action::Dig {
                    stem,
                    phase: DigPhase::End,
                });
            }
            self.state.mining_time = 0.0;
        }
        self.state.was_mining = inputs.mining;

        // An item in use: eating, drinking, drawing, raising a shield.
        let using = inputs.use_anim.is_some();
        if using && !self.state.was_using {
            let anim = inputs.use_anim.unwrap_or(UseAnim::None);
            let action = if anim == UseAnim::Block {
                Action::Block
            } else {
                Action::Use { anim }
            };
            self.start(action);
        } else if !using && self.state.was_using
            && matches!(&self.state.action, Some(Action::Use { .. }) | Some(Action::Block))
        {
            self.stop();
        }
        self.state.was_using = using;

        // The inspect key: a looping look at the held item.
        let inspecting = self.state.inspect && self.inspect_allowed(frame);
        if inspecting && !matches!(&self.state.action, Some(Action::Inspect { .. })) {
            let kind = self.kind_of(frame.hands[Hand::Main.index()].item);
            let stem = match kind {
                Kind::Sword => "sword",
                Kind::Pickaxe | Kind::Axe | Kind::Shovel | Kind::Hoe => "pickaxe",
                _ => "other",
            };
            self.start(Action::Inspect {
                stem: stem.to_owned(),
            });
        } else if !inspecting && matches!(&self.state.action, Some(Action::Inspect { .. })) {
            self.stop();
        }

        // Leaving the ground, and coming back down on it.
        if motion.on_ground && !self.state.was_ground {
            let hard = motion.fall_distance > HARD_LANDING;
            self.start(Action::Land { hard });
            self.pendulum.kick(if hard { 320.0 } else { 90.0 });
        } else if !motion.on_ground && self.state.was_ground && motion.vertical > 0.05 {
            self.start(Action::Jump);
            self.pendulum.kick(60.0);
        }
        self.state.was_ground = motion.on_ground;
    }

    /// What a hand holds, as a kind.
    fn kind_of(&self, item: Option<&str>) -> Kind {
        item.map_or(Kind::Empty, |item| self.rules.kind(item))
    }

    /// The clip stem of what a hand holds, for a dig.
    fn held_stem(&self, frame: &Frame, hand: Hand) -> String {
        self.kind_of(frame.hands[hand.index()].item)
            .stem()
            .unwrap_or("other")
            .to_owned()
    }

    /// Whether the inspect key may play now: something worth looking at in
    /// the main hand.
    fn inspect_allowed(&self, frame: &Frame) -> bool {
        if !self.settings.inspect {
            return false;
        }
        let Some(item) = frame.hands[Hand::Main.index()].item else {
            return false;
        };
        !self.rules.blacklisted(item)
    }

    /// Runs the action: advances its clock, and ends it when it's over.
    fn advance_action(&mut self, dt: f32, frame: &Frame) {
        let Some(action) = self.state.action.clone() else {
            return;
        };
        self.state.action_time += dt;
        let length = self
            .state
            .action_clip
            .as_deref()
            .and_then(|id| self.clip(id))
            .map_or(0.4, |clip| clip.length);
        let over = match action.holds() {
            Some(max) => self.state.action_time >= length.min(max),
            None => {
                // A use, an inspect or a looping dig ends with its input.
                let still = match &action {
                    Action::Use { .. } | Action::Block => frame.inputs.use_anim.is_some(),
                    Action::Inspect { .. } => self.state.inspect,
                    Action::Dig {
                        phase: DigPhase::Loop,
                        ..
                    } => frame.inputs.mining,
                    _ => false,
                };
                !still || self.state.action_time > length + MAX_LOOP
            }
        };
        if over {
            self.stop();
        }
    }

    /// Advances the base clip, and finishes its crossfade.
    fn advance_base(&mut self, dt: f32) {
        self.state.base_time += dt;
        if self.state.blend < 1.0 {
            self.state.blend = (self.state.blend + dt / BASE_BLEND).min(1.0);
        }
        if self.state.blend >= 1.0 {
            self.state.from = None;
        }
    }

    /// Steps the pendulum of a swinging held item.
    fn swing_the_pendulum(&mut self, dt: f32, frame: &Frame) {
        let swinging = frame
            .hands
            .iter()
            .any(|hand| hand.item.is_some_and(|item| self.rules.swings_like_a_pendulum(item)));
        if !swinging || !self.settings.lantern {
            self.pendulum.reset();
            self.pendulum_pose = Pose::identity();
            return;
        }
        let swing = self.swing(frame);
        self.pendulum_pose = self.pendulum.step(dt, &swing, self.settings.intensity);
    }

    /// What pushes a swinging item: the player's acceleration and the view's
    /// turn, worked out from this frame and the last.
    fn swing(&self, frame: &Frame) -> Swing {
        let now = &frame.motion;
        let before = &self.motion_before;
        let dt = frame.dt.clamp(1e-3, MAX_FRAME);
        let lateral = ((now.lateral - before.lateral) / dt).clamp(-40.0, 40.0);
        let forward = ((now.speed - before.speed) / dt).clamp(-40.0, 40.0);
        Swing {
            lateral,
            forward,
            vertical: now.vertical,
            turn: now.yaw_rate,
        }
    }

    /// One hand's pose: the base clip, the action over it, and what the
    /// settings and the world add on top.
    fn compose(&self, hand: Hand, frame: &Frame) -> Pose {
        let base = self.sample_base(hand);
        let mut pose = match self.sample_action(hand) {
            Some((action, weight)) => Pose::mix(base, action, weight),
            None => base,
        };

        // A lantern and its kin swing as the player moves.
        if self.settings.lantern
            && frame.hands[hand.index()]
                .item
                .is_some_and(|item| self.rules.swings_like_a_pendulum(item))
        {
            pose.add(&self.pendulum_pose);
        }

        // The hand lags a turning view, as Punchy!'s does.
        if self.settings.turn_lag && hand == Hand::Main {
            let rate = frame.motion.yaw_rate;
            pose.rotate[1] += (-rate * 0.05).clamp(-14.0, 14.0);
            pose.rotate[2] += (rate * 0.02).clamp(-8.0, 8.0);
        }

        // Where the player put the hand, and how hard everything pushes.
        pose.add(&self.settings.hand_pose());
        pose.gain(self.settings.intensity);
        pose.clamp();
        pose
    }

    /// The base clip's pose for a hand, with its crossfade.
    fn sample_base(&self, hand: Hand) -> Pose {
        let now = self
            .clip(self.state.base.clip_id())
            .map_or(Pose::identity(), |clip| clip.sample(hand, self.state.base_time));
        let Some((id, time)) = &self.state.from else {
            return now;
        };
        let Some(clip) = self.clip(id) else {
            return now;
        };
        Pose::mix(clip.sample(hand, *time), now, self.state.blend)
    }

    /// The action's pose for a hand, and how much of it to use.
    fn sample_action(&self, hand: Hand) -> Option<(Pose, f32)> {
        let id = self.state.action_clip.as_deref()?;
        let clip = self.clip(id)?;
        if !clip.animates(hand) {
            return None;
        }
        let time = self.state.action_time;
        let weight = clip.weight(time);
        if weight <= 0.0 {
            return None;
        }
        Some((clip.sample(hand, time), weight))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An engine with one clip per id the tests ask for, each pushing pitch
    /// from 0 to 20 degrees over its length.
    fn engine(ids: &[(&str, f32, bool)]) -> Engine {
        let mut files: Vec<(String, Vec<u8>)> = Vec::new();
        for (id, length, looping) in ids {
            let text = format!(
                r#"{{"id": "{id}", "length": {length}, "loop": {looping}, "blend_in": 0, "blend_out": 0, "channels": {{"pitch": {{"0.0": 0, "{length}": 20}}}}}}"#
            );
            files.push((format!("animations/{id}.json"), text.into_bytes()));
        }
        let slices: Vec<(&str, &[u8])> = files
            .iter()
            .map(|(name, bytes)| (name.as_str(), bytes.as_slice()))
            .collect();
        Engine::new(&slices, br#"{"classes": {"sword": {"patterns": ["minecraft:*_sword"]}}}"#)
    }

    fn frame<'a>(dt: f32, motion: Motion, hands: [HandView<'a>; 2], inputs: Inputs) -> Frame<'a> {
        Frame {
            dt,
            motion,
            hands,
            inputs,
        }
    }

    fn sword() -> HandView<'static> {
        HandView {
            item: Some("minecraft:iron_sword"),
            ..HandView::empty()
        }
    }

    #[test]
    fn an_idle_player_gets_the_idle_clip() {
        let mut engine = engine(&[("punchy.base.idle", 1.0, true)]);
        engine.frame(&frame(
            0.5,
            Motion::standing(),
            [sword(), HandView::empty()],
            Inputs::default(),
        ));
        // Halfway through the clip's pitch.
        assert!((engine.pose(Hand::Main).rotate[0] - 10.0).abs() < 1e-3);
    }

    #[test]
    fn walking_crossfades_into_the_walk_clip() {
        let mut engine = engine(&[
            ("punchy.base.idle", 1.0, true),
            ("punchy.base.walk", 1.0, true),
        ]);
        let still = Motion::standing();
        engine.frame(&frame(0.1, still, [sword(), HandView::empty()], Inputs::default()));
        let walking = Motion {
            speed: 4.0,
            ..Motion::standing()
        };
        // The crossfade starts at the old clip and ends at the new one.
        engine.frame(&frame(0.02, walking, [sword(), HandView::empty()], Inputs::default()));
        let early = engine.pose(Hand::Main);
        for _ in 0..40 {
            engine.frame(&frame(0.02, walking, [sword(), HandView::empty()], Inputs::default()));
        }
        let late = engine.pose(Hand::Main);
        assert!(early.rotate[0] < late.rotate[0], "{early:?} then {late:?}");
    }

    #[test]
    fn a_swing_plays_the_combo_in_order() {
        let mut engine = engine(&[
            ("punchy.base.idle", 1.0, true),
            ("punchy.attack.sword.1", 0.3, false),
            ("punchy.attack.sword.2", 0.3, false),
            ("punchy.attack.sword.3", 0.3, false),
        ]);
        let still = Motion::standing();
        let swing = |progress: f32| HandView {
            swing: progress,
            ..sword()
        };
        let mut seen = Vec::new();
        for _ in 0..3 {
            engine.frame(&frame(
                0.02,
                still,
                [swing(0.1), HandView::empty()],
                Inputs::default(),
            ));
            seen.push(engine.state.action.clone());
            // Let the swing end and the next one begin.
            engine.frame(&frame(
                0.4,
                still,
                [swing(0.0), HandView::empty()],
                Inputs::default(),
            ));
        }
        let combos: Vec<Option<usize>> = seen
            .iter()
            .map(|action| match action {
                Some(Action::Attack { combo, .. }) => Some(*combo),
                other => panic!("expected an attack, got {other:?}"),
            })
            .collect();
        assert_eq!(combos, vec![Some(0), Some(1), Some(2)]);
    }

    #[test]
    fn a_slow_second_attack_starts_the_combo_again() {
        let mut engine = engine(&[
            ("punchy.attack.sword.1", 0.3, false),
            ("punchy.attack.sword.2", 0.3, false),
        ]);
        let still = Motion::standing();
        let swing = |progress: f32| HandView {
            swing: progress,
            ..sword()
        };
        engine.frame(&frame(0.02, still, [swing(0.1), HandView::empty()], Inputs::default()));
        assert_eq!(
            engine.state.action,
            Some(Action::Attack {
                stem: "sword".to_owned(),
                combo: 0,
                crit: false
            })
        );
        // Longer than the combo window: the next swing is the first again.
        for _ in 0..60 {
            engine.frame(&frame(
                0.02,
                still,
                [swing(0.0), HandView::empty()],
                Inputs::default(),
            ));
        }
        engine.frame(&frame(0.02, still, [swing(0.1), HandView::empty()], Inputs::default()));
        assert_eq!(
            engine.state.action,
            Some(Action::Attack {
                stem: "sword".to_owned(),
                combo: 0,
                crit: false
            })
        );
    }

    #[test]
    fn a_falling_attack_is_a_critical_hit() {
        let mut engine = engine(&[
            ("punchy.attack.sword.1", 0.3, false),
            ("punchy.attack.sword.crit", 0.3, false),
        ]);
        let falling = Motion {
            vertical: -3.0,
            falling: true,
            on_ground: false,
            ..Motion::default()
        };
        let swing = HandView {
            swing: 0.1,
            ..sword()
        };
        engine.frame(&frame(0.02, falling, [swing, HandView::empty()], Inputs::default()));
        assert_eq!(
            engine.state.action,
            Some(Action::Attack {
                stem: "sword".to_owned(),
                combo: 0,
                crit: true
            })
        );
        assert_eq!(
            engine.state.action_clip.as_deref(),
            Some("punchy.attack.sword.crit")
        );
    }

    #[test]
    fn mining_goes_start_then_loop_then_end() {
        let mut engine = engine(&[
            ("punchy.dig.pickaxe.start", 0.2, false),
            ("punchy.dig.pickaxe.loop", 0.4, true),
            ("punchy.dig.pickaxe.end", 0.2, false),
            ("punchy.base.idle", 1.0, true),
        ]);
        let pickaxe = HandView {
            item: Some("minecraft:diamond_pickaxe"),
            ..HandView::empty()
        };
        let mining = Inputs {
            mining: true,
            ..Inputs::default()
        };
        let still = Motion::standing();
        engine.frame(&frame(0.02, still, [pickaxe, HandView::empty()], mining));
        assert_eq!(
            engine.state.action,
            Some(Action::Dig {
                stem: "pickaxe".to_owned(),
                phase: DigPhase::Start
            })
        );
        for _ in 0..20 {
            engine.frame(&frame(0.02, still, [pickaxe, HandView::empty()], mining));
        }
        assert_eq!(
            engine.state.action,
            Some(Action::Dig {
                stem: "pickaxe".to_owned(),
                phase: DigPhase::Loop
            })
        );
        engine.frame(&frame(0.02, still, [pickaxe, HandView::empty()], Inputs::default()));
        assert_eq!(
            engine.state.action,
            Some(Action::Dig {
                stem: "pickaxe".to_owned(),
                phase: DigPhase::End
            })
        );
    }

    #[test]
    fn eating_plays_the_use_clip_until_the_use_ends() {
        let mut engine = engine(&[("punchy.use.eat", 0.5, true)]);
        let bread = HandView {
            item: Some("minecraft:bread"),
            ..HandView::empty()
        };
        let eating = Inputs {
            use_anim: Some(UseAnim::Eat),
            use_button: true,
            ..Inputs::default()
        };
        let still = Motion::standing();
        engine.frame(&frame(0.02, still, [bread, HandView::empty()], eating));
        assert_eq!(
            engine.state.action,
            Some(Action::Use {
                anim: UseAnim::Eat
            })
        );
        // Still eating a second later: still the use.
        engine.frame(&frame(1.0, still, [bread, HandView::empty()], eating));
        assert_eq!(
            engine.state.action,
            Some(Action::Use {
                anim: UseAnim::Eat
            })
        );
        engine.frame(&frame(0.02, still, [bread, HandView::empty()], Inputs::default()));
        assert_eq!(engine.state.action, None);
    }

    #[test]
    fn a_shield_is_raised_while_it_is_used() {
        let mut engine = engine(&[("punchy.use.block", 0.3, true)]);
        let shield = HandView {
            item: Some("minecraft:shield"),
            using: true,
            ..HandView::empty()
        };
        let blocking = Inputs {
            use_anim: Some(UseAnim::Block),
            use_button: true,
            ..Inputs::default()
        };
        engine.frame(&frame(0.02, Motion::standing(), [HandView::empty(), shield], blocking));
        assert_eq!(engine.state.action, Some(Action::Block));
    }

    #[test]
    fn the_inspect_key_looks_at_the_sword_and_lets_go() {
        let mut engine = engine(&[("punchy.inspect.sword", 1.0, true)]);
        let still = Motion::standing();
        engine.on_key("inspect", true);
        engine.frame(&frame(0.02, still, [sword(), HandView::empty()], Inputs::default()));
        assert_eq!(
            engine.state.action,
            Some(Action::Inspect {
                stem: "sword".to_owned()
            })
        );
        engine.on_key("inspect", false);
        engine.frame(&frame(0.02, still, [sword(), HandView::empty()], Inputs::default()));
        assert_eq!(engine.state.action, None);
    }

    #[test]
    fn jumping_and_landing_play_their_clips() {
        let mut engine = engine(&[
            ("punchy.jump", 0.3, false),
            ("punchy.land.soft", 0.3, false),
            ("punchy.land.hard", 0.4, false),
        ]);
        let standing = Motion::standing();
        let rising = Motion {
            vertical: 0.4,
            on_ground: false,
            ..Motion::default()
        };
        engine.frame(&frame(0.02, standing, [sword(), HandView::empty()], Inputs::default()));
        engine.frame(&frame(0.02, rising, [sword(), HandView::empty()], Inputs::default()));
        assert_eq!(engine.state.action, Some(Action::Jump));
        let landing = Motion {
            on_ground: true,
            fall_distance: 1.0,
            ..Motion::standing()
        };
        engine.frame(&frame(0.02, landing, [sword(), HandView::empty()], Inputs::default()));
        assert_eq!(engine.state.action, Some(Action::Land { hard: false }));
        // A long fall lands hard.
        engine.frame(&frame(0.02, rising, [sword(), HandView::empty()], Inputs::default()));
        let hard = Motion {
            on_ground: true,
            fall_distance: 12.0,
            ..Motion::standing()
        };
        engine.frame(&frame(0.02, hard, [sword(), HandView::empty()], Inputs::default()));
        assert_eq!(engine.state.action, Some(Action::Land { hard: true }));
    }

    #[test]
    fn a_lantern_swings_and_a_sword_does_not() {
        let mut engine = Engine::new(
            &[],
            br#"{"swinging": {"patterns": ["minecraft:lantern"]}}"#,
        );
        let lantern = HandView {
            item: Some("minecraft:lantern"),
            ..HandView::empty()
        };
        let walking = Motion {
            speed: 4.0,
            lateral: 2.0,
            ..Motion::standing()
        };
        engine.frame(&frame(0.02, Motion::standing(), [lantern, HandView::empty()], Inputs::default()));
        engine.frame(&frame(0.02, walking, [lantern, HandView::empty()], Inputs::default()));
        assert!(!engine.pose(Hand::Main).is_identity(), "the lantern swings");
        let sword = sword();
        engine.frame(&frame(0.02, walking, [sword, HandView::empty()], Inputs::default()));
        assert!(engine.pose(Hand::Main).is_identity(), "a sword hangs still");
    }

    #[test]
    fn turning_the_view_drags_the_hand_behind() {
        let mut engine = engine(&[("punchy.base.idle", 1.0, true)]);
        let turning = Motion {
            yaw_rate: 300.0,
            ..Motion::standing()
        };
        engine.frame(&frame(0.02, turning, [sword(), HandView::empty()], Inputs::default()));
        let pose = engine.pose(Hand::Main);
        assert!(pose.rotate[1] < 0.0, "yawed the other way: {:?}", pose.rotate);
        assert!(pose.rotate[2] > 0.0, "and rolled: {:?}", pose.rotate);
        engine.settings_mut().turn_lag = false;
        engine.frame(&frame(0.02, turning, [sword(), HandView::empty()], Inputs::default()));
        let still = engine.pose(Hand::Main);
        assert_eq!(still.rotate[1], 0.0);
        assert_eq!(still.rotate[2], 0.0);
        assert!(still.rotate[0] > 0.0, "the idle clip still plays: {still:?}");
    }

    #[test]
    fn the_master_switch_leaves_the_hand_alone() {
        let mut engine = engine(&[("punchy.base.idle", 1.0, true)]);
        engine.frame(&frame(
            0.5,
            Motion::standing(),
            [sword(), HandView::empty()],
            Inputs::default(),
        ));
        assert!(!engine.quiet());
        engine.settings_mut().enabled = false;
        engine.frame(&frame(
            0.5,
            Motion::standing(),
            [sword(), HandView::empty()],
            Inputs::default(),
        ));
        assert!(engine.quiet());
        assert!(engine.pose(Hand::Main).is_identity());
    }

    #[test]
    fn a_blacklisted_item_is_never_animated() {
        let mut engine = Engine::new(
            &[],
            br#"{"blacklist": {"items": ["minecraft:stick"]}}"#,
        );
        let stick = HandView {
            item: Some("minecraft:stick"),
            ..HandView::empty()
        };
        engine.frame(&frame(0.02, Motion::standing(), [stick, HandView::empty()], Inputs::default()));
        assert!(engine.quiet());
    }

    #[test]
    fn a_missing_clip_is_not_an_error() {
        let mut engine = engine(&[("punchy.base.idle", 1.0, true)]);
        engine.settings_mut().debug = true;
        let swinging = HandView {
            swing: 0.1,
            ..sword()
        };
        engine.frame(&frame(
            0.02,
            Motion::standing(),
            [swinging, HandView::empty()],
            Inputs::default(),
        ));
        // Nothing to play: the base stays, and the mod says so.
        assert_eq!(engine.state.action_clip, None);
        assert_eq!(engine.state.action, None);
        assert!(engine
            .take_messages()
            .iter()
            .any(|m| m.contains("punchy.attack.sword.1")));
    }

    #[test]
    fn a_bad_file_is_a_warning_not_a_crash() {
        let engine = Engine::new(
            &[("animations/broken.json", b"{" as &[u8])],
            b"not json at all",
        );
        assert_eq!(engine.warnings().len(), 2);
        assert!(engine.packs().is_empty());
    }

    #[test]
    fn settings_are_the_page_and_the_store() {
        let mut engine = engine(&[]);
        assert_eq!(engine.page().len(), Settings::controls().len());
        engine.click(0);
        assert!(!engine.settings().enabled);
        let stored = engine.store_settings();
        engine.click(0);
        assert!(engine.settings().enabled);
        engine.load_settings(&stored);
        assert!(!engine.settings().enabled);
    }

    #[test]
    fn a_pack_key_plays_its_clip() {
        let mut engine = engine(&[("punchy.pack.salute", 0.5, false)]);
        engine.register_keys(vec![ModKey::clip(
            "salute",
            "Salute",
            "key.keyboard.unknown",
            "punchy.pack.salute",
        )]);
        assert!(engine.on_key("salute", true));
        assert_eq!(
            engine.state.action,
            Some(Action::Pack {
                clip: "punchy.pack.salute".to_owned()
            })
        );
        assert!(engine.on_key("salute", false));
        assert!(!engine.on_key("nonsense", true));
    }

    #[test]
    fn an_item_table_gives_the_use_animation() {
        let engine = Engine::new(&[], br#"{"use_animation": {"minecraft:honey_bottle": "drink"}}"#);
        assert_eq!(
            engine.use_animation("minecraft:honey_bottle"),
            Some(UseAnim::Drink)
        );
        assert_eq!(engine.use_animation("minecraft:stick"), None);
    }

    #[test]
    fn a_riptide_spin_plays_the_spin() {
        let mut engine = engine(&[("punchy.attack.riptide", 0.6, false)]);
        let trident = HandView {
            item: Some("minecraft:trident"),
            swing: 0.1,
            ..HandView::empty()
        };
        let spinning = Motion {
            spinning: true,
            ..Motion::default()
        };
        engine.frame(&frame(0.02, spinning, [trident, HandView::empty()], Inputs::default()));
        assert_eq!(engine.state.action, Some(Action::Riptide));
    }

    #[test]
    fn action_clip_ids_fall_back_in_order() {
        let attack = Action::Attack {
            stem: "sword".to_owned(),
            combo: 1,
            crit: false,
        };
        assert_eq!(
            attack.clip_ids(),
            vec![
                "punchy.attack.sword.2".to_owned(),
                "punchy.attack.sword.1".to_owned(),
                "punchy.attack.other.2".to_owned(),
                "punchy.attack.other.1".to_owned(),
            ]
        );
        let crit = Action::Attack {
            stem: "axe".to_owned(),
            combo: 0,
            crit: true,
        };
        assert_eq!(crit.clip_ids()[0], "punchy.attack.axe.crit");
        let dig = Action::Dig {
            stem: "other".to_owned(),
            phase: DigPhase::Loop,
        };
        assert_eq!(dig.clip_ids(), vec!["punchy.dig.other.loop".to_owned()]);
        assert_eq!(
            Action::Land { hard: true }.clip_ids(),
            vec!["punchy.land.hard".to_owned(), "punchy.land.soft".to_owned()]
        );
    }

    #[test]
    fn a_setting_turns_its_own_action_off() {
        let mut engine = engine(&[("punchy.attack.sword.1", 0.3, false)]);
        engine.settings_mut().attack = false;
        let swinging = HandView {
            swing: 0.1,
            ..sword()
        };
        engine.frame(&frame(
            0.02,
            Motion::standing(),
            [swinging, HandView::empty()],
            Inputs::default(),
        ));
        assert_eq!(engine.state.action, None);
    }

    #[test]
    fn intensity_scales_everything() {
        let mut engine = engine(&[("punchy.base.idle", 1.0, true)]);
        engine.frame(&frame(
            0.25,
            Motion::standing(),
            [sword(), HandView::empty()],
            Inputs::default(),
        ));
        let full = engine.pose(Hand::Main).rotate[0];
        assert!(full > 0.0, "a quarter second of the clip: {full}");
        // At half strength, half a second of the clip is the same as a
        // quarter second of it at full strength.
        engine.settings_mut().intensity = 0.5;
        engine.frame(&frame(
            0.25,
            Motion::standing(),
            [sword(), HandView::empty()],
            Inputs::default(),
        ));
        assert!((engine.pose(Hand::Main).rotate[0] - full).abs() < 1e-3);
    }

    #[test]
    fn a_pose_never_leaves_the_hook_s_limits() {
        let mut engine = engine(&[(
            "punchy.base.idle",
            1.0,
            true,
        )]);
        // A clip that asks for the impossible.
        engine
            .add_clip(
                "animations/huge.json",
                br#"{"id": "punchy.base.idle", "length": 1.0, "loop": true, "blend_in": 0, "blend_out": 0, "channels": {"offset": {"0.0": [1e9, -1e9, 0]}, "pitch": {"0.0": 1e9}, "scale": {"0.0": 1e9}}}"#,
            )
            .unwrap();
        engine.frame(&frame(
            0.5,
            Motion::standing(),
            [sword(), HandView::empty()],
            Inputs::default(),
        ));
        let pose = engine.pose(Hand::Main);
        assert_eq!(pose.offset, [Pose::MAX_OFFSET, -Pose::MAX_OFFSET, 0.0]);
        assert_eq!(pose.rotate[0], Pose::MAX_ANGLE);
        assert_eq!(pose.scale, Pose::MAX_SCALE);
    }
}
