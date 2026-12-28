//! Easing and interpolation: how a clip moves between two keyframes.
//!
//! A keyframe says where the hand is at a time; the curve between two of them
//! is the animation's character. Linear is the default, `in_out` is what most
//! of Punchy!'s swings use (a swing starts slow, whips through, settles), and
//! `step` holds the previous keyframe until the next one.

use std::fmt;

/// The curve between a keyframe and the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ease {
    /// A straight line.
    Linear,
    /// Slow at the start, fast at the end (`t²`).
    In,
    /// Fast at the start, slow at the end (`1-(1-t)²`).
    Out,
    /// Slow at both ends (`smoothstep`-like).
    InOut,
    /// Hold the previous keyframe, then jump.
    Step,
}

impl Ease {
    /// Every curve, for a settings page or a data file's documentation.
    pub const ALL: [Ease; 5] = [Ease::Linear, Ease::In, Ease::Out, Ease::InOut, Ease::Step];

    /// The name a data file writes.
    pub fn name(self) -> &'static str {
        match self {
            Ease::Linear => "linear",
            Ease::In => "in",
            Ease::Out => "out",
            Ease::InOut => "in_out",
            Ease::Step => "step",
        }
    }

    /// The curve a data file's name asks for.
    pub fn from_name(name: &str) -> Option<Ease> {
        let name = name.trim().to_ascii_lowercase();
        match name.as_str() {
            "linear" | "none" => Some(Ease::Linear),
            "in" | "ease_in" => Some(Ease::In),
            "out" | "ease_out" => Some(Ease::Out),
            "in_out" | "inout" | "ease_in_out" | "smooth" => Some(Ease::InOut),
            "step" | "hold" => Some(Ease::Step),
            _ => None,
        }
    }

    /// The curve's weight at `t` in 0..=1.
    pub fn apply(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Ease::Linear => t,
            Ease::In => t * t,
            Ease::Out => 1.0 - (1.0 - t) * (1.0 - t),
            Ease::InOut => {
                if t < 0.5 {
                    2.0 * t * t
                } else {
                    1.0 - (-2.0 * t + 2.0).powi(2) / 2.0
                }
            }
            Ease::Step => {
                if t >= 1.0 {
                    1.0
                } else {
                    0.0
                }
            }
        }
    }
}

impl fmt::Display for Ease {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// A number between `a` and `b`.
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Three numbers between `a` and `b`.
pub fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t)]
}

/// Moves `from` toward `to` by at most `step`.
pub fn approach(from: f32, to: f32, step: f32) -> f32 {
    if from < to {
        (from + step).min(to)
    } else {
        (from - step).max(to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curves_stay_in_range_and_meet_at_the_ends() {
        for ease in Ease::ALL {
            assert!((ease.apply(0.0) - 0.0).abs() < 1e-6, "{ease} at 0");
            assert!((ease.apply(1.0) - 1.0).abs() < 1e-6, "{ease} at 1");
            assert!(ease.apply(0.5) >= 0.0 && ease.apply(0.5) <= 1.0, "{ease} at half");
            assert_eq!(ease.apply(-1.0), ease.apply(0.0));
            assert_eq!(ease.apply(2.0), ease.apply(1.0));
        }
    }

    #[test]
    fn in_out_is_slower_than_linear_at_the_ends() {
        assert!(Ease::InOut.apply(0.25) < Ease::Linear.apply(0.25));
        assert!(Ease::InOut.apply(0.75) > Ease::Linear.apply(0.75));
        assert!(Ease::In.apply(0.5) < 0.5);
        assert!(Ease::Out.apply(0.5) > 0.5);
        assert_eq!(Ease::Step.apply(0.9), 0.0);
    }

    #[test]
    fn names_round_trip() {
        for ease in Ease::ALL {
            assert_eq!(Ease::from_name(ease.name()), Some(ease));
        }
        assert_eq!(Ease::from_name("smooth"), Some(Ease::InOut));
        assert_eq!(Ease::from_name("wobble"), None);
    }

    #[test]
    fn approach_never_overshoots() {
        assert_eq!(approach(0.0, 1.0, 0.25), 0.25);
        assert_eq!(approach(0.9, 1.0, 0.25), 1.0);
        assert_eq!(approach(1.0, 0.0, 0.25), 0.75);
        assert_eq!(approach(0.1, 0.0, 0.25), 0.0);
        assert_eq!(lerp3([0.0; 3], [2.0, 4.0, 6.0], 0.5), [1.0, 2.0, 3.0]);
    }
}
