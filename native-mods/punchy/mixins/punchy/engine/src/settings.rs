//! The player's settings: what Options > Mods offers, and what they mean.
//!
//! Horizon gives a native mod a settings page of buttons under its row in
//! Options > Mods, and a store of small string values that survives restarts
//! (`Game::native_setting` / `native_set_setting`). So every setting here is a
//! button that cycles its own choices, and a key the glue stores as text. The
//! page is built from one table, [`Settings::controls`], so a setting cannot
//! be in the page and missing from the store, or the reverse.

use crate::pose::Pose;

/// Every setting the mod has, with its default.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// The master switch. Off leaves the game's own hand alone.
    pub enabled: bool,

    // Actions.
    /// Attack animations, including the sword combo.
    pub attack: bool,
    /// Whether successive attacks walk through the combo's swings.
    pub combo: bool,
    /// Digging: a shovel digs, a pickaxe swings forward, an axe chops.
    pub dig: bool,
    /// Placing a block.
    pub place: bool,
    /// Eating and drinking.
    pub eat: bool,
    /// A shield raised.
    pub block: bool,
    /// Bows, crossbows, tridents and spears.
    pub ranged: bool,
    /// Riptide's spin.
    pub riptide: bool,
    /// The inspect key: turning the held item to look at it.
    pub inspect: bool,

    // Movement.
    /// Jumping and landing.
    pub jump: bool,
    /// Climbing a ladder or a vine.
    pub climb: bool,
    /// Swimming.
    pub swim: bool,
    /// The arm's sway as the player walks.
    pub walk: bool,
    /// The arm's swing as the player sprints.
    pub sprint: bool,
    /// The hand lagging behind the view when the player turns.
    pub turn_lag: bool,

    // Physics and look.
    /// A lantern and its kin swinging like a pendulum.
    pub lantern: bool,
    /// Better Combat's combos, when that mod is on.
    pub better_combat: bool,
    /// First Person Model's body, when that mod is on.
    pub first_person_model: bool,
    /// Say what the engine is doing in chat, for authors.
    pub debug: bool,

    // Numbers.
    /// How far every animation pushes, 0 to 2.
    pub intensity: f32,
    /// How fast clips play, 0.5 to 2.
    pub speed: f32,
    /// How big the hand and its item are drawn.
    pub scale: f32,
    /// Where the hand sits, one of [`Settings::PRESETS`].
    pub hand_preset: String,
    /// The hand's own offset, which `/punchy debugposition` sets.
    pub hand_offset: [f32; 3],
    /// The hand's own rotation, which `/punchy debugposition` sets.
    pub hand_rotate: [f32; 3],
}

impl Settings {
    /// The hand positions the page offers. `custom` keeps what a command set.
    pub const PRESETS: [&'static str; 6] = [
        "centre",
        "left",
        "right",
        "high",
        "low",
        "custom",
    ];

    /// The intensities the page offers.
    pub const INTENSITIES: [&'static str; 5] = ["0.5", "0.75", "1.0", "1.25", "1.5"];

    /// The animation speeds the page offers.
    pub const SPEEDS: [&'static str; 5] = ["0.5", "0.75", "1.0", "1.25", "1.5"];

    /// The hand scales the page offers.
    pub const SCALES: [&'static str; 5] = ["0.9", "0.95", "1.0", "1.05", "1.1"];

    /// Every setting at its default: on, at full strength, centred.
    pub fn defaults() -> Settings {
        Settings {
            enabled: true,
            attack: true,
            combo: true,
            dig: true,
            place: true,
            eat: true,
            block: true,
            ranged: true,
            riptide: true,
            inspect: true,
            jump: true,
            climb: true,
            swim: true,
            walk: true,
            sprint: true,
            turn_lag: true,
            lantern: true,
            better_combat: false,
            first_person_model: false,
            debug: false,
            intensity: 1.0,
            speed: 1.0,
            scale: 1.0,
            hand_preset: "centre".to_owned(),
            hand_offset: [0.0, 0.0, 0.0],
            hand_rotate: [0.0, 0.0, 0.0],
        }
    }

    /// The page's rows, in the order the page shows them.
    pub fn controls() -> Vec<Control> {
        vec![
            Control::toggle("enabled", "Punchy!", |s| s.enabled, |s, on| s.enabled = on),
            Control::toggle(
                "attack",
                "Attack animations",
                |s| s.attack,
                |s, on| s.attack = on,
            ),
            Control::toggle("combo", "Sword combos", |s| s.combo, |s, on| {
                s.combo = on
            }),
            Control::toggle("dig", "Digging", |s| s.dig, |s, on| s.dig = on),
            Control::toggle("place", "Placing blocks", |s| s.place, |s, on| {
                s.place = on
            }),
            Control::toggle("eat", "Eating and drinking", |s| s.eat, |s, on| {
                s.eat = on
            }),
            Control::toggle("block", "Shield block", |s| s.block, |s, on| {
                s.block = on
            }),
            Control::toggle(
                "ranged",
                "Bows, crossbows, tridents",
                |s| s.ranged,
                |s, on| s.ranged = on,
            ),
            Control::toggle("riptide", "Riptide spin", |s| s.riptide, |s, on| {
                s.riptide = on
            }),
            Control::toggle("inspect", "Inspect key", |s| s.inspect, |s, on| {
                s.inspect = on
            }),
            Control::toggle("jump", "Jump and land", |s| s.jump, |s, on| {
                s.jump = on
            }),
            Control::toggle("climb", "Climbing", |s| s.climb, |s, on| {
                s.climb = on
            }),
            Control::toggle("swim", "Swimming", |s| s.swim, |s, on| {
                s.swim = on
            }),
            Control::toggle("walk", "Walk sway", |s| s.walk, |s, on| {
                s.walk = on
            }),
            Control::toggle("sprint", "Sprint swing", |s| s.sprint, |s, on| {
                s.sprint = on
            }),
            Control::toggle("turn_lag", "Hand lags the view", |s| s.turn_lag, |s, on| {
                s.turn_lag = on
            }),
            Control::toggle("lantern", "Lantern physics", |s| s.lantern, |s, on| {
                s.lantern = on
            }),
            Control::choice(
                "intensity",
                "Intensity",
                &Settings::INTENSITIES,
                |s| number_choice(s.intensity, &Settings::INTENSITIES),
                |s, value| s.intensity = parse_number(value, 1.0),
            ),
            Control::choice(
                "speed",
                "Animation speed",
                &Settings::SPEEDS,
                |s| number_choice(s.speed, &Settings::SPEEDS),
                |s, value| s.speed = parse_number(value, 1.0),
            ),
            Control::choice(
                "scale",
                "Hand scale",
                &Settings::SCALES,
                |s| number_choice(s.scale, &Settings::SCALES),
                |s, value| s.scale = parse_number(value, 1.0),
            ),
            Control::choice("hand", "Hand position", &Settings::PRESETS, |s| {
                s.hand_preset.clone()
            }, |s, value| {
                s.hand_preset = value.to_owned();
                if value != "custom" {
                    let (offset, rotate) = preset(value);
                    s.hand_offset = offset;
                    s.hand_rotate = rotate;
                }
            }),
            Control::toggle("better_combat", "Better Combat support", |s| {
                s.better_combat
            }, |s, on| s.better_combat = on),
            Control::toggle("first_person_model", "First Person Model support", |s| {
                s.first_person_model
            }, |s, on| s.first_person_model = on),
            Control::toggle("debug", "Say what it's doing", |s| s.debug, |s, on| {
                s.debug = on
            }),
        ]
    }

    /// The settings a store holds: the defaults with whatever is stored over
    /// them. A value that isn't one of a setting's choices is left at its
    /// default, so a hand-edited file can't break the page.
    pub fn load(pairs: &[(String, String)]) -> Settings {
        let mut settings = Settings::defaults();
        let controls = Settings::controls();
        for (key, value) in pairs {
            if let Some(control) = controls.iter().find(|c| c.key() == key) {
                let _ = control.set_value(&mut settings, value);
            }
        }
        settings.clamp();
        settings
    }

    /// The settings as a store wants them: one (key, value) per row.
    pub fn store(&self) -> Vec<(String, String)> {
        Settings::controls()
            .into_iter()
            .map(|control| (control.key().to_owned(), control.value(self)))
            .collect()
    }

    /// The page's button labels, as Options > Mods shows them.
    pub fn page(&self) -> Vec<String> {
        Settings::controls()
            .into_iter()
            .map(|control| control.describe(self))
            .collect()
    }

    /// Button `index` of the page was clicked: the next choice, or the
    /// opposite of a switch.
    pub fn click(&mut self, index: usize) {
        if let Some(control) = Settings::controls().get(index) {
            control.click(self);
        }
        self.clamp();
    }

    /// Keeps every number inside what a clip may be pushed to.
    pub fn clamp(&mut self) {
        // `f32::clamp` lets NaN through: both of its comparisons are false,
        // so NaN is returned untouched, and a stored `NaN` would then ride
        // into every pose. Fall back to the default instead.
        fn keep(value: f32, low: f32, high: f32, fallback: f32) -> f32 {
            if value.is_finite() {
                value.clamp(low, high)
            } else {
                fallback
            }
        }
        self.intensity = keep(self.intensity, 0.0, 2.0, 1.0);
        self.speed = keep(self.speed, 0.25, 3.0, 1.0);
        self.scale = keep(self.scale, 0.5, 2.0, 1.0);
        if !Settings::PRESETS.contains(&self.hand_preset.as_str()) {
            self.hand_preset = "centre".to_owned();
        }
        for value in self.hand_offset.iter_mut().chain(self.hand_rotate.iter_mut()) {
            if !value.is_finite() {
                *value = 0.0;
            }
        }
    }

    /// The hand's own offset and rotation, from its preset or a command.
    pub fn hand_pose(&self) -> Pose {
        Pose {
            offset: self.hand_offset,
            rotate: self.hand_rotate,
            scale: self.scale,
        }
    }

    /// Whether animations of `kind` are on.
    pub fn animates(&self, kind: crate::Kind) -> bool {
        if !self.enabled {
            return false;
        }
        match kind {
            crate::Kind::Empty => true,
            // A tool's *kind* decides what the hand does with it — swinging
            // it, or working a block with it. `dig` is the switch for the
            // latter, `attack` for the former.
            crate::Kind::Pickaxe | crate::Kind::Shovel | crate::Kind::Hoe | crate::Kind::Shears => {
                self.attack && self.dig
            }
            crate::Kind::Sword | crate::Kind::Axe => self.attack,
            crate::Kind::Bow | crate::Kind::Crossbow | crate::Kind::Trident | crate::Kind::Spear => {
                self.ranged
            }
            crate::Kind::Brush => self.eat,
            crate::Kind::Shield => self.block,
            crate::Kind::Block => self.place,
            crate::Kind::Food | crate::Kind::Drink | crate::Kind::Potion => self.eat,
            crate::Kind::Swinging => self.lantern,
            crate::Kind::Map | crate::Kind::Other => self.attack,
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings::defaults()
    }
}

/// One row of the settings page.
#[derive(Clone, Copy, Debug)]
pub enum Control {
    /// A switch: `label: ON` or `label: OFF`.
    Toggle {
        /// The key it is stored under.
        key: &'static str,
        /// What the page calls it.
        label: &'static str,
        /// Whether it is on.
        on: fn(&Settings) -> bool,
        /// Turn it on or off.
        set: fn(&mut Settings, bool),
    },
    /// A choice, cycled by clicking: `label: <one of the options>`.
    Choice {
        /// The key it is stored under.
        key: &'static str,
        /// What the page calls it.
        label: &'static str,
        /// The choices, in the order a click walks them.
        options: &'static [&'static str],
        /// The choice in effect now.
        current: fn(&Settings) -> String,
        /// Take a choice.
        set: fn(&mut Settings, &'static str),
    },
}

impl Control {
    /// A switch.
    pub fn toggle(
        key: &'static str,
        label: &'static str,
        on: fn(&Settings) -> bool,
        set: fn(&mut Settings, bool),
    ) -> Control {
        Control::Toggle { key, label, on, set }
    }

    /// A choice.
    pub fn choice(
        key: &'static str,
        label: &'static str,
        options: &'static [&'static str],
        current: fn(&Settings) -> String,
        set: fn(&mut Settings, &'static str),
    ) -> Control {
        Control::Choice {
            key,
            label,
            options,
            current,
            set,
        }
    }

    /// The key this is stored under.
    pub fn key(&self) -> &'static str {
        match self {
            Control::Toggle { key, .. } => key,
            Control::Choice { key, .. } => key,
        }
    }

    /// What the page calls it.
    pub fn label(&self) -> &'static str {
        match self {
            Control::Toggle { label, .. } => label,
            Control::Choice { label, .. } => label,
        }
    }

    /// This row's button, as the page shows it.
    pub fn describe(&self, settings: &Settings) -> String {
        match self {
            Control::Toggle { label, on, .. } => format!(
                "{label}: {}",
                if on(settings) { "ON" } else { "OFF" }
            ),
            Control::Choice {
                label, current, ..
            } => format!("{label}: {}", current(settings)),
        }
    }

    /// This row's value, as the store keeps it.
    pub fn value(&self, settings: &Settings) -> String {
        match self {
            Control::Toggle { on, .. } => {
                if on(settings) {
                    "on".to_owned()
                } else {
                    "off".to_owned()
                }
            }
            Control::Choice { current, .. } => current(settings),
        }
    }

    /// Takes a stored value. A value this row doesn't know is left alone, so a
    /// hand-edited file can't break the page.
    pub fn set_value(&self, settings: &mut Settings, value: &str) -> Result<(), String> {
        let value = value.trim();
        match self {
            Control::Toggle { set, .. } => match value.to_ascii_lowercase().as_str() {
                "on" | "true" | "1" | "yes" => {
                    set(settings, true);
                    Ok(())
                }
                "off" | "false" | "0" | "no" => {
                    set(settings, false);
                    Ok(())
                }
                _ => Err(format!("`{value}` is not on or off")),
            },
            Control::Choice {
                options, set, ..
            } => {
                let options: &[&'static str] = options;
                match options.iter().find(|option| **option == value) {
                    Some(option) => {
                        set(settings, *option);
                        Ok(())
                    }
                    None => Err(format!("`{value}` is not one of {}", options.join(", "))),
                }
            }
        }
    }

    /// A click: the next choice, or the opposite of a switch.
    pub fn click(&self, settings: &mut Settings) {
        match self {
            Control::Toggle { on, set, .. } => set(settings, !on(settings)),
            Control::Choice {
                options,
                current,
                set,
                ..
            } => {
                let options: &[&'static str] = options;
                let now = current(settings);
                let at = options
                    .iter()
                    .position(|option| *option == now)
                    .unwrap_or(0);
                set(settings, options[(at + 1) % options.len()]);
            }
        }
    }
}

/// The offset and rotation of a hand preset.
pub fn preset(name: &str) -> ([f32; 3], [f32; 3]) {
    match name {
        "left" => ([-0.06, 0.0, 0.0], [0.0, 6.0, 0.0]),
        "right" => ([0.06, 0.0, 0.0], [0.0, -6.0, 0.0]),
        "high" => ([0.0, 0.06, 0.0], [6.0, 0.0, 0.0]),
        "low" => ([0.0, -0.06, 0.0], [-6.0, 0.0, 0.0]),
        _ => ([0.0, 0.0, 0.0], [0.0, 0.0, 0.0]),
    }
}

/// A number from a choice's text, or the default.
fn parse_number(text: &str, fallback: f32) -> f32 {
    text.trim().parse::<f32>().unwrap_or(fallback)
}

/// The choice's text for a number: the option it is closest to, so the page
/// and the store both write one of the options rather than `1` for `1.0`.
fn number_choice(value: f32, options: &'static [&'static str]) -> String {
    options
        .iter()
        .find(|option| {
            option
                .parse::<f32>()
                .map(|number| (number - value).abs() < 1e-4)
                .unwrap_or(false)
        })
        .map(|option| (*option).to_owned())
        .unwrap_or_else(|| format!("{value}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_row_round_trips_through_the_store() {
        let settings = Settings::defaults();
        let stored = settings.store();
        // One value per row, and no row without a key.
        assert_eq!(stored.len(), Settings::controls().len());
        let keys: Vec<&str> = stored.iter().map(|(k, _)| k.as_str()).collect();
        let mut sorted = keys.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(keys.len(), sorted.len(), "every row has its own key");
        assert_eq!(Settings::load(&stored), settings);
    }

    #[test]
    fn the_page_names_every_row_and_its_choice() {
        let page = Settings::defaults().page();
        assert_eq!(page.len(), Settings::controls().len());
        assert!(page.iter().any(|row| row == "Punchy!: ON"), "{page:?}");
        assert!(page.iter().any(|row| row == "Intensity: 1.0"), "{page:?}");
        assert!(page.iter().any(|row| row == "Hand position: centre"), "{page:?}");
        let mut settings = Settings::defaults();
        settings.click(0);
        assert!(settings.page()[0].ends_with("OFF"));
    }

    #[test]
    fn a_click_walks_the_choices_and_wraps() {
        let mut settings = Settings::defaults();
        let at = Settings::controls()
            .iter()
            .position(|c| c.key() == "intensity")
            .unwrap();
        for _ in 0..Settings::INTENSITIES.len() {
            settings.click(at);
        }
        assert_eq!(settings.intensity, 1.0);
        settings.click(at);
        assert_eq!(settings.intensity, 1.25);
    }

    #[test]
    fn a_hand_preset_moves_the_hand() {
        let mut settings = Settings::defaults();
        let at = Settings::controls()
            .iter()
            .position(|c| c.key() == "hand")
            .unwrap();
        settings.click(at);
        assert_eq!(settings.hand_preset, "left");
        assert_eq!(settings.hand_offset, [-0.06, 0.0, 0.0]);
        assert_eq!(settings.hand_rotate, [0.0, 6.0, 0.0]);
        // `custom` keeps whatever a command set; a preset replaces it.
        settings.hand_offset = [0.2, -0.1, 0.3];
        settings.hand_preset = "custom".to_owned();
        assert_eq!(settings.hand_pose().offset, [0.2, -0.1, 0.3]);
        settings.click(at);
        assert_eq!(settings.hand_preset, "centre");
        assert_eq!(settings.hand_offset, [0.0, 0.0, 0.0]);
    }

    #[test]
    fn a_stored_value_that_isnt_a_choice_is_ignored() {
        let stored = vec![
            ("intensity".to_owned(), "11".to_owned()),
            ("enabled".to_owned(), "perhaps".to_owned()),
            ("nonsense".to_owned(), "on".to_owned()),
        ];
        let settings = Settings::load(&stored);
        assert_eq!(settings.intensity, 1.0);
        assert!(settings.enabled);
    }

    #[test]
    fn numbers_are_kept_in_range() {
        let mut settings = Settings::defaults();
        settings.intensity = 99.0;
        settings.speed = 0.0;
        settings.scale = f32::NAN;
        settings.hand_offset = [f32::INFINITY, 0.0, 0.0];
        settings.clamp();
        assert_eq!(settings.intensity, 2.0);
        assert_eq!(settings.speed, 0.25);
        assert_eq!(settings.scale, 1.0);
        assert_eq!(settings.hand_offset, [0.0, 0.0, 0.0]);
    }

    #[test]
    fn the_master_switch_stops_everything() {
        let mut settings = Settings::defaults();
        assert!(settings.animates(crate::Kind::Sword));
        settings.enabled = false;
        assert!(!settings.animates(crate::Kind::Sword));
        assert!(!settings.animates(crate::Kind::Empty));
    }

    #[test]
    fn a_setting_is_turned_off_by_its_own_row() {
        let mut settings = Settings::defaults();
        settings.dig = false;
        assert!(!settings.animates(crate::Kind::Pickaxe));
        assert!(settings.animates(crate::Kind::Sword));
        settings.lantern = false;
        assert!(!settings.animates(crate::Kind::Swinging));
    }
}
