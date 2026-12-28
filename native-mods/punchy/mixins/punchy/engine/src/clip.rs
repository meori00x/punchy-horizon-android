//! One animation: a clip.
//!
//! A clip is five channels of keyframes — where the hand moves, how it turns
//! (pitch, yaw, roll) and how big it is drawn — over a length in seconds.
//! Punchy! on Java ships its animations as files in a resource pack, exported
//! from Blockbench; this reads the same two shapes an author writes:
//!
//! ```json
//! {
//!   "id": "punchy.attack.sword.1",
//!   "length": 0.32,
//!   "loop": false,
//!   "channels": {
//!     "offset": {"0.0": [0, 0, 0], "0.1": [0.03, -0.06, -0.2], "0.32": [0, 0, 0]},
//!     "pitch":  {"0.0": 0, "0.1": -38, "0.32": 0},
//!     "yaw":    {"0.0": 0, "0.1": 22, "0.32": 0},
//!     "roll":   {"0.0": 0, "0.1": -14, "0.32": 0},
//!     "scale":  {"0.0": 1, "0.32": 1}
//!   }
//! }
//! ```
//!
//! and a Blockbench export's bone form, where the arm's `rotation` and
//! `position` are the same three numbers in degrees and blocks:
//!
//! ```json
//! {
//!   "length": 0.32,
//!   "bones": {
//!     "rightArm": {
//!       "rotation": {"0.0": [0, 0, 0], "0.1": [-38, 22, -14], "0.32": [0, 0, 0]},
//!       "position": {"0.0": [0, 0, 0], "0.1": [0.03, -0.06, -0.2], "0.32": [0, 0, 0]}
//!     }
//!   }
//! }
//! ```
//!
//! A keyframe's value may also be an object, `{"value": [..], "ease": "in_out"}`,
//! to bend the curve into it. Times are seconds, as strings, and need not be
//! sorted in the file.

use crate::json::Json;
use crate::pose::{Hand, Pose};
use crate::sample::{lerp3, Ease};

/// One keyframe: where a channel is at a time, and how it gets there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Key {
    /// Seconds from the clip's start.
    pub time: f32,
    /// The channel's value. A scalar channel (pitch, yaw, roll, scale) reads
    /// only `value[0]`.
    pub value: [f32; 3],
    /// The curve between this keyframe and the next.
    pub ease: Ease,
}

/// A channel of keyframes over time.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Channel {
    keys: Vec<Key>,
    default: [f32; 3],
}

impl Channel {
    /// A channel with nothing in it, reading `default`.
    pub fn new(default: [f32; 3]) -> Channel {
        Channel {
            keys: Vec::new(),
            default,
        }
    }

    /// A keyframe. Times are sorted when the channel is finished.
    pub fn push(&mut self, time: f32, value: [f32; 3], ease: Ease) {
        self.keys.push(Key { time, value, ease });
    }

    /// Sorts the keyframes by time, as sampling walks them in order.
    pub fn finish(&mut self) {
        self.keys
            .sort_by(|a, b| a.time.partial_cmp(&b.time).unwrap_or(std::cmp::Ordering::Equal));
    }

    /// How many keyframes this holds.
    pub fn len(&self) -> usize {
        self.keys.len()
    }

    /// Whether this holds no keyframes.
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    /// The keyframes, in time order.
    pub fn keys(&self) -> &[Key] {
        &self.keys
    }

    /// The channel's value at `t` seconds, clamped to its ends.
    pub fn sample(&self, t: f32) -> [f32; 3] {
        if self.keys.is_empty() || t < self.keys[0].time {
            return self.default;
        }
        let last = &self.keys[self.keys.len() - 1];
        if t >= last.time {
            return last.value;
        }
        let mut at = 0;
        while at + 1 < self.keys.len() && self.keys[at + 1].time <= t {
            at += 1;
        }
        let from = &self.keys[at];
        let to = &self.keys[at + 1];
        let span = (to.time - from.time).max(1e-6);
        let raw = ((t - from.time) / span).clamp(0.0, 1.0);
        lerp3(from.value, to.value, from.ease.apply(raw))
    }
}

/// The five channels one hand is animated by.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Channels {
    /// Where the hand moves, in blocks.
    pub offset: Channel,
    /// Pitch, in degrees.
    pub pitch: Channel,
    /// Yaw, in degrees.
    pub yaw: Channel,
    /// Roll, in degrees.
    pub roll: Channel,
    /// How big the hand is drawn.
    pub scale: Channel,
}

impl Channels {
    fn new() -> Channels {
        Channels {
            offset: Channel::new([0.0, 0.0, 0.0]),
            pitch: Channel::new([0.0, 0.0, 0.0]),
            yaw: Channel::new([0.0, 0.0, 0.0]),
            roll: Channel::new([0.0, 0.0, 0.0]),
            scale: Channel::new([1.0, 1.0, 1.0]),
        }
    }

    fn is_empty(&self) -> bool {
        self.offset.is_empty()
            && self.pitch.is_empty()
            && self.yaw.is_empty()
            && self.roll.is_empty()
            && self.scale.is_empty()
    }

    fn finish(&mut self) {
        self.offset.finish();
        self.pitch.finish();
        self.yaw.finish();
        self.roll.finish();
        self.scale.finish();
    }

    fn sample(&self, t: f32) -> Pose {
        Pose {
            offset: self.offset.sample(t),
            rotate: [self.pitch.sample(t)[0], self.yaw.sample(t)[0], self.roll.sample(t)[0]],
            scale: self.scale.sample(t)[0],
        }
    }
}

/// One animation, read from a data file.
#[derive(Clone, Debug)]
pub struct Clip {
    /// The clip's id, as the state machine asks for it (`punchy.attack.sword.1`).
    pub id: String,
    /// How long one pass is, in seconds.
    pub length: f32,
    /// Whether it plays over again until something replaces it.
    pub looping: bool,
    /// How long it fades in from the pose before it, in seconds.
    pub blend_in: f32,
    /// How long it fades out to the pose after it, in seconds.
    pub blend_out: f32,
    main: Channels,
    off: Channels,
}

impl Clip {
    /// Reads a clip. `id` is the file's name without its folder and extension,
    /// as `animations/attack_sword_1.json` is `punchy.attack.sword.1` when the
    /// file says so, and the file's own name when it doesn't.
    pub fn parse(id: &str, json: &Json) -> Result<Clip, String> {
        if !matches!(json, Json::Obj(_)) {
            return Err(format!("{id}: an animation is a JSON object, not {}", json.kind()));
        }
        let length = number(json, "length")
            .or_else(|| number(json, "animation_length"))
            .unwrap_or(0.25);
        if !(length > 0.0) || !length.is_finite() {
            return Err(format!("{id}: length is {length}, which a clip can't have"));
        }
        let looping = flag(json, "loop").or_else(|| flag(json, "looping")).unwrap_or(false);
        let hand = json
            .get("hand")
            .and_then(Json::as_str)
            .map(str::trim)
            .unwrap_or("main");
        let (primary, other) = match hand {
            "off" | "left" | "secondary" => (Hand::Off, Hand::Main),
            "both" => (Hand::Main, Hand::Off),
            "main" | "right" | "primary" => (Hand::Main, Hand::Off),
            unknown => {
                return Err(format!(
                    "{id}: hand is `{unknown}`, which is not main, off or both"
                ))
            }
        };
        let blend_in = number(json, "blend_in").unwrap_or(0.04).clamp(0.0, length * 0.5);
        let blend_out = number(json, "blend_out").unwrap_or(0.04).clamp(0.0, length * 0.5);

        let mut clip = Clip {
            id: id.to_owned(),
            length,
            looping,
            blend_in,
            blend_out,
            main: Channels::new(),
            off: Channels::new(),
        };
        let mut found = false;
        if let Some(channels) = json.get("channels") {
            let mut primary_channels = Channels::new();
            read_flat(&id, channels, &mut primary_channels)?;
            clip.set(primary, primary_channels);
            found = true;
        }
        if let Some(bones) = json.get("bones") {
            read_bones(&id, bones, &mut clip, primary, other)?;
            found = true;
        }
        if !found {
            return Err(format!("{id}: an animation needs `channels` or `bones`"));
        }
        clip.main.finish();
        clip.off.finish();
        Ok(clip)
    }

    fn set(&mut self, hand: Hand, channels: Channels) {
        match hand {
            Hand::Main => self.main = channels,
            Hand::Off => self.off = channels,
        }
    }

    fn channels(&self, hand: Hand) -> &Channels {
        match hand {
            Hand::Main => &self.main,
            Hand::Off => &self.off,
        }
    }

    /// Whether this clip animates `hand` at all.
    pub fn animates(&self, hand: Hand) -> bool {
        !self.channels(hand).is_empty()
    }

    /// The pose of `hand` at `t` seconds, looping if the clip does.
    pub fn sample(&self, hand: Hand, t: f32) -> Pose {
        let t = if self.looping && self.length > 0.0 {
            t.rem_euclid(self.length)
        } else {
            t.clamp(0.0, self.length)
        };
        self.channels(hand).sample(t)
    }

    /// How much of this clip to use at `t` seconds: the fade in and out that
    /// keeps a clip from snapping into the pose before it.
    pub fn weight(&self, t: f32) -> f32 {
        if self.looping {
            return 1.0;
        }
        let mut weight: f32 = 1.0;
        if self.blend_in > 0.0 {
            // Past the fade the clip is at full weight. At `t` 0 it still has
            // its first keyframe to show, so it counts as playing from the
            // start rather than fading up from nothing — that keyframe *is*
            // the pose the animation begins in.
            weight = weight.min((t.max(1e-4) / self.blend_in).clamp(0.0, 1.0));
        }
        if self.blend_out > 0.0 {
            weight = weight.min(((self.length - t) / self.blend_out).clamp(0.0, 1.0));
        }
        weight
    }

    /// Whether a pass of this clip is over at `t` seconds.
    pub fn finished(&self, t: f32) -> bool {
        !self.looping && t >= self.length
    }
}

/// A number field, or None.
fn number(json: &Json, key: &str) -> Option<f32> {
    json.get(key).and_then(Json::as_f32)
}

/// A boolean field, or None.
fn flag(json: &Json, key: &str) -> Option<bool> {
    json.get(key).and_then(Json::as_bool)
}

/// Reads the flat `channels` form into `out`.
fn read_flat(id: &str, channels: &Json, out: &mut Channels) -> Result<(), String> {
    let fields = channels
        .as_obj()
        .ok_or_else(|| format!("{id}: `channels` is {}, not an object", channels.kind()))?;
    for (name, value) in fields {
        let channel = match name.as_str() {
            "offset" | "position" => &mut out.offset,
            "pitch" | "rotation_x" => &mut out.pitch,
            "yaw" | "rotation_y" => &mut out.yaw,
            "roll" | "rotation_z" => &mut out.roll,
            "scale" => &mut out.scale,
            unknown => return Err(format!("{id}: no channel called `{unknown}`")),
        };
        read_channel(id, name, value, channel)?;
    }
    Ok(())
}

/// Reads a Blockbench export's `bones` form.
fn read_bones(
    id: &str,
    bones: &Json,
    clip: &mut Clip,
    primary: Hand,
    other: Hand,
) -> Result<(), String> {
    let fields = bones
        .as_obj()
        .ok_or_else(|| format!("{id}: `bones` is {}, not an object", bones.kind()))?;
    for (bone, value) in fields {
        let hand = match bone.as_str() {
            "rightArm" | "right_arm" | "arm" | "item" | "root" => primary,
            "leftArm" | "left_arm" | "offArm" | "off_arm" => other,
            _ => continue,
        };
        let bone = value
            .as_obj()
            .ok_or_else(|| format!("{id}: bone `{bone}` is {}, not an object", value.kind()))?;
        let mut channels = Channels::new();
        for (name, channel) in bone {
            match name.as_str() {
                "position" | "offset" => read_channel(id, "offset", channel, &mut channels.offset)?,
                "scale" => {
                    // Blockbench writes a scale as a number or three; only the
                    // first axis is used, as the hook scales uniformly.
                    let mut values: Vec<(f32, [f32; 3], Ease)> = Vec::new();
                    read_values(id, "scale", channel, &mut values)?;
                    for (time, value, ease) in values {
                        channels.scale.push(time, [value[0], value[0], value[0]], ease);
                    }
                }
                "rotation" => {
                    let mut values: Vec<(f32, [f32; 3], Ease)> = Vec::new();
                    read_values(id, "rotation", channel, &mut values)?;
                    for (time, value, ease) in values {
                        channels.pitch.push(time, [value[0]; 3], ease);
                        channels.yaw.push(time, [value[1]; 3], ease);
                        channels.roll.push(time, [value[2]; 3], ease);
                    }
                }
                _ => {}
            }
        }
        clip.set(hand, channels);
    }
    Ok(())
}

/// Reads one channel's keyframes, by their names.
fn read_channel(
    id: &str,
    name: &str,
    value: &Json,
    channel: &mut Channel,
) -> Result<(), String> {
    let mut values: Vec<(f32, [f32; 3], Ease)> = Vec::new();
    read_values(id, name, value, &mut values)?;
    for (time, value, ease) in values {
        channel.push(time, value, ease);
    }
    Ok(())
}

/// Reads `{ "<time>": <value> }` into (time, value, ease) triples.
fn read_values(
    id: &str,
    name: &str,
    value: &Json,
    out: &mut Vec<(f32, [f32; 3], Ease)>,
) -> Result<(), String> {
    let fields = value
        .as_obj()
        .ok_or_else(|| format!("{id}: `{name}` is {}, not an object of times", value.kind()))?;
    for (time, frame) in fields {
        let time: f32 = time
            .trim()
            .parse()
            .map_err(|_| format!("{id}: `{name}` has a keyframe at `{time}`, not a time"))?;
        let (value, ease) = match frame {
            Json::Obj(pairs) => {
                let value = pairs
                    .iter()
                    .find(|(k, _)| k == "value")
                    .map(|(_, v)| v)
                    .ok_or_else(|| {
                        format!("{id}: `{name}` at {time} is an object without `value`")
                    })?;
                let ease = match pairs.iter().find(|(k, _)| k == "ease") {
                    None => Ease::Linear,
                    Some((_, Json::Str(text))) => Ease::from_name(text).ok_or_else(|| {
                        format!(
                            "{id}: `{name}` at {time} eases with `{text}`, which isn't one of \
                             linear, in, out, in_out or step"
                        )
                    })?,
                    Some((_, other)) => {
                        return Err(format!(
                            "{id}: `{name}` at {time} eases with {}, not a name",
                            other.kind()
                        ))
                    }
                };
                (value, ease)
            }
            other => (other, Ease::Linear),
        };
        let value = value
            .as_vec3()
            .ok_or_else(|| format!("{id}: `{name}` at {time} is {}, not a number or three", value.kind()))?;
        if !value.iter().all(|v| v.is_finite()) {
            return Err(format!("{id}: `{name}` at {time} is not a number"));
        }
        out.push((time, value, ease));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::parse;

    fn clip(text: &str) -> Clip {
        Clip::parse("punchy.test", &parse(text).unwrap()).unwrap()
    }

    #[test]
    fn reads_the_flat_form() {
        let clip = clip(
            r#"{
                "length": 0.4,
                "channels": {
                    "offset": {"0.0": [0, 0, 0], "0.2": [0.1, -0.2, -0.3], "0.4": [0, 0, 0]},
                    "pitch": {"0.0": 0, "0.2": -40},
                    "yaw": {"0.2": 20},
                    "roll": {"0.2": -10},
                    "scale": {"0.0": 1, "0.4": 1}
                }
            }"#,
        );
        assert_eq!(clip.length, 0.4);
        assert!(!clip.looping);
        assert!(clip.animates(Hand::Main));
        assert!(!clip.animates(Hand::Off));
        let at = clip.sample(Hand::Main, 0.2);
        assert_eq!(at.offset, [0.1, -0.2, -0.3]);
        assert_eq!(at.rotate, [-40.0, 20.0, -10.0]);
        assert_eq!(at.scale, 1.0);
        // Between keyframes it interpolates.
        let half = clip.sample(Hand::Main, 0.1);
        assert_eq!(half.offset, [0.05, -0.1, -0.15]);
        assert_eq!(half.rotate, [-20.0, 0.0, 0.0]);
        // Past the end it holds the last keyframe.
        assert_eq!(clip.sample(Hand::Main, 9.0).offset, [0.0, 0.0, 0.0]);
    }

    #[test]
    fn reads_a_blockbench_export() {
        let clip = clip(
            r#"{
                "animation_length": 0.3,
                "bones": {
                    "rightArm": {
                        "rotation": {"0.0": [0, 0, 0], "0.3": [-30, 15, 0]},
                        "position": {"0.3": [0, 0, -0.2]},
                        "scale": {"0.0": 1, "0.3": 1.1}
                    },
                    "leftArm": {"rotation": {"0.3": [10, 0, 0]}}
                }
            }"#,
        );
        assert_eq!(clip.length, 0.3);
        let main = clip.sample(Hand::Main, 0.3);
        assert_eq!(main.rotate, [-30.0, 15.0, 0.0]);
        assert_eq!(main.offset, [0.0, 0.0, -0.2]);
        assert_eq!(main.scale, 1.1);
        assert_eq!(clip.sample(Hand::Off, 0.3).rotate, [10.0, 0.0, 0.0]);
        // A bone the clip doesn't name leaves that hand alone.
        assert!(!clip.sample(Hand::Off, 0.0).rotate.iter().any(|r| *r != 0.0));
    }

    #[test]
    fn a_clip_can_be_for_the_off_hand() {
        let clip = clip(
            r#"{
                "hand": "off",
                "length": 0.2,
                "bones": {"rightArm": {"rotation": {"0.2": [5, 0, 0]}}}
            }"#,
        );
        assert!(!clip.animates(Hand::Main));
        assert!(clip.animates(Hand::Off));
        assert_eq!(clip.sample(Hand::Off, 0.2).rotate, [5.0, 0.0, 0.0]);
    }

    #[test]
    fn looping_wraps_the_time() {
        let clip = clip(
            r#"{
                "length": 1.0,
                "loop": true,
                "channels": {"roll": {"0.0": 0, "0.5": 10, "1.0": 0}}
            }"#,
        );
        assert!(clip.looping);
        assert_eq!(clip.sample(Hand::Main, 0.5).rotate[2], 10.0);
        assert_eq!(clip.sample(Hand::Main, 1.5).rotate[2], 10.0);
        assert!(!clip.finished(5.0));
    }

    #[test]
    fn weight_fades_in_and_out() {
        let clip = clip(
            r#"{
                "length": 1.0,
                "blend_in": 0.2,
                "blend_out": 0.2,
                "channels": {"pitch": {"0.0": 0, "1.0": 10}}
            }"#,
        );
        let near = |a: f32, b: f32| (a - b).abs() < 1e-4;
        // At t 0 the clip is already showing its first keyframe, which the
        // fade-in must not hide.
        assert!(clip.weight(0.0) > 0.0);
        assert!(near(clip.weight(0.1), 0.5));
        assert!(near(clip.weight(0.5), 1.0));
        assert!(near(clip.weight(0.9), 0.5));
        assert!(near(clip.weight(1.0), 0.0));
        assert!(clip.finished(1.0));
        assert!(!clip.finished(0.9));
    }

    #[test]
    fn easing_bends_a_curve() {
        let clip = clip(
            r#"{
                "length": 1.0,
                "channels": {
                    "pitch": {
                        "0.0": {"value": 0, "ease": "in_out"},
                        "1.0": 100
                    }
                }
            }"#,
        );
        assert_eq!(clip.sample(Hand::Main, 0.5).rotate[0], 50.0);
        // In_out is behind linear at a quarter.
        assert!(clip.sample(Hand::Main, 0.25).rotate[0] < 25.0);
        assert_eq!(clip.sample(Hand::Main, 0.25).rotate[0], 12.5);
    }

    #[test]
    fn unsorted_keyframes_are_sorted() {
        let clip = clip(
            r#"{
                "length": 1.0,
                "channels": {"pitch": {"0.5": 50, "0.0": 0, "1.0": 100}}
            }"#,
        );
        assert_eq!(clip.sample(Hand::Main, 0.25).rotate[0], 25.0);
    }

    #[test]
    fn mistakes_are_named() {
        let err = Clip::parse("punchy.test", &parse(r#"{"length": 1}"#).unwrap()).unwrap_err();
        assert!(err.contains("needs `channels` or `bones`"), "{err}");
        let err = Clip::parse("punchy.test", &parse(r#"{"hand": "both hands"}"#).unwrap())
            .unwrap_err();
        assert!(err.contains("not main, off or both"), "{err}");
        let err = Clip::parse("punchy.test", &parse(r#"{"length": 0}"#).unwrap()).unwrap_err();
        assert!(err.contains("length is 0"), "{err}");
        let err = Clip::parse(
            "punchy.test",
            &parse(r#"{"channels": {"pitch": {"soon": 1}}}"#).unwrap(),
        )
        .unwrap_err();
        assert!(err.contains("not a time"), "{err}");
        let err = Clip::parse(
            "punchy.test",
            &parse(r#"{"channels": {"wobble": {"0": 1}}}"#).unwrap(),
        )
        .unwrap_err();
        assert!(err.contains("no channel called `wobble`"), "{err}");
    }
}
