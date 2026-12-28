//! The pose a first-person hand is turned by.
//!
//! Horizon's first-person hook takes a translation in blocks, a rotation in
//! degrees (pitch, yaw, roll) and a scale, applied in the hand's own view
//! space before the game's ordinary hand and item poses. That is exactly what
//! an animation clip drives, so a [`Pose`] is the engine's output and the
//! hook's input, with nothing in between.
//!
//! The limits are the hook's own: the game ignores a component that is not
//! finite or outside them, so [`Pose::clamp`] keeps every pose inside what the
//! game will actually apply.

use std::fmt;

/// Which of the player's two first-person hands a pose is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hand {
    /// The hand the player acts with (the right one, unless they swapped).
    Main,
    /// The other one.
    Off,
}

impl Hand {
    /// Both hands, main first.
    pub const BOTH: [Hand; 2] = [Hand::Main, Hand::Off];

    /// The hand's slot in a `[Pose; 2]`.
    pub fn index(self) -> usize {
        match self {
            Hand::Main => 0,
            Hand::Off => 1,
        }
    }

    /// The hand a slot number names (`1` is the off hand, anything else main).
    pub fn from_index(index: usize) -> Hand {
        if index == 1 {
            Hand::Off
        } else {
            Hand::Main
        }
    }

    /// The hand's name, as a data file or a log line writes it.
    pub fn name(self) -> &'static str {
        match self {
            Hand::Main => "main",
            Hand::Off => "off",
        }
    }

    /// The hand a data file's name asks for.
    pub fn parse(name: &str) -> Option<Hand> {
        match name.trim().to_ascii_lowercase().as_str() {
            "main" | "right" | "primary" => Some(Hand::Main),
            "off" | "left" | "secondary" => Some(Hand::Off),
            _ => None,
        }
    }

    /// The other hand.
    pub fn other(self) -> Hand {
        match self {
            Hand::Main => Hand::Off,
            Hand::Off => Hand::Main,
        }
    }
}

impl fmt::Display for Hand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// A translation, a rotation and a scale for one hand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// Where the hand moves, in blocks, in its own view space.
    pub offset: [f32; 3],
    /// How the hand turns, in degrees: pitch (x), yaw (y), roll (z).
    pub rotate: [f32; 3],
    /// How big the hand is drawn, multiplied into the game's own scale.
    pub scale: f32,
}

impl Pose {
    /// The furthest a translation may reach, as the hook bounds it.
    pub const MAX_OFFSET: f32 = 16.0;
    /// The furthest a rotation may turn, as the hook bounds it.
    pub const MAX_ANGLE: f32 = 3600.0;
    /// The smallest scale the hook keeps.
    pub const MIN_SCALE: f32 = 0.01;
    /// The largest scale the hook keeps.
    pub const MAX_SCALE: f32 = 100.0;

    /// A pose that changes nothing.
    pub const IDENTITY: Pose = Pose {
        offset: [0.0, 0.0, 0.0],
        rotate: [0.0, 0.0, 0.0],
        scale: 1.0,
    };

    /// A pose that changes nothing.
    pub fn identity() -> Pose {
        Pose::IDENTITY
    }

    /// Whether this pose changes nothing.
    pub fn is_identity(&self) -> bool {
        self.offset == [0.0, 0.0, 0.0]
            && self.rotate == [0.0, 0.0, 0.0]
            && (self.scale - 1.0).abs() < f32::EPSILON
    }

    /// Halfway between two poses: `w` 0 is `a`, 1 is `b`.
    pub fn mix(a: Pose, b: Pose, w: f32) -> Pose {
        let w = w.clamp(0.0, 1.0);
        Pose {
            offset: [
                mix(a.offset[0], b.offset[0], w),
                mix(a.offset[1], b.offset[1], w),
                mix(a.offset[2], b.offset[2], w),
            ],
            rotate: [
                mix(a.rotate[0], b.rotate[0], w),
                mix(a.rotate[1], b.rotate[1], w),
                mix(a.rotate[2], b.rotate[2], w),
            ],
            scale: mix(a.scale, b.scale, w),
        }
    }

    /// Adds another pose on top: translations and rotations add up, scales
    /// multiply, as the hook composes what several mods ask for.
    pub fn add(&mut self, other: &Pose) {
        for axis in 0..3 {
            self.offset[axis] += other.offset[axis];
            self.rotate[axis] += other.rotate[axis];
        }
        self.scale *= other.scale;
    }

    /// Scales every channel by one number, the settings' intensity.
    pub fn gain(&mut self, amount: f32) {
        for axis in 0..3 {
            self.offset[axis] *= amount;
            self.rotate[axis] *= amount;
        }
        self.scale = 1.0 + (self.scale - 1.0) * amount;
    }

    /// Keeps every component inside what the hook applies, and drops anything
    /// that is not a number.
    pub fn clamp(&mut self) {
        for axis in 0..3 {
            if !self.offset[axis].is_finite() {
                self.offset[axis] = 0.0;
            }
            self.offset[axis] = self.offset[axis].clamp(-Pose::MAX_OFFSET, Pose::MAX_OFFSET);
            if !self.rotate[axis].is_finite() {
                self.rotate[axis] = 0.0;
            }
            self.rotate[axis] = self.rotate[axis].clamp(-Pose::MAX_ANGLE, Pose::MAX_ANGLE);
        }
        if !self.scale.is_finite() {
            self.scale = 1.0;
        }
        self.scale = self.scale.clamp(Pose::MIN_SCALE, Pose::MAX_SCALE);
    }

    /// This pose as a 4×4 matrix, column-major as `glam` writes it: the
    /// translation, then pitch, yaw and roll, then the scale, the order the
    /// hook documents.
    pub fn matrix(&self) -> Mat4 {
        let mut out = mat_translation(self.offset);
        out = mat_mul(&out, &mat_rotation_x(self.rotate[0].to_radians()));
        out = mat_mul(&out, &mat_rotation_y(self.rotate[1].to_radians()));
        out = mat_mul(&out, &mat_rotation_z(self.rotate[2].to_radians()));
        mat_mul(&out, &mat_scale([self.scale, self.scale, self.scale]))
    }
}

impl Default for Pose {
    fn default() -> Self {
        Pose::IDENTITY
    }
}

/// A column-major 4×4 matrix: `matrix[column][row]`.
pub type Mat4 = [[f32; 4]; 4];

/// A number between `a` and `b`.
fn mix(a: f32, b: f32, w: f32) -> f32 {
    a + (b - a) * w
}

/// The identity matrix.
pub fn mat_identity() -> Mat4 {
    let mut out = [[0.0f32; 4]; 4];
    for axis in 0..4 {
        out[axis][axis] = 1.0;
    }
    out
}

/// A translation.
pub fn mat_translation(at: [f32; 3]) -> Mat4 {
    let mut out = mat_identity();
    out[3][0] = at[0];
    out[3][1] = at[1];
    out[3][2] = at[2];
    out
}

/// A scale on each axis.
pub fn mat_scale(at: [f32; 3]) -> Mat4 {
    let mut out = mat_identity();
    out[0][0] = at[0];
    out[1][1] = at[1];
    out[2][2] = at[2];
    out
}

/// A turn about x, in radians.
pub fn mat_rotation_x(angle: f32) -> Mat4 {
    let (s, c) = angle.sin_cos();
    let mut out = mat_identity();
    out[1][1] = c;
    out[1][2] = s;
    out[2][1] = -s;
    out[2][2] = c;
    out
}

/// A turn about y, in radians.
pub fn mat_rotation_y(angle: f32) -> Mat4 {
    let (s, c) = angle.sin_cos();
    let mut out = mat_identity();
    out[0][0] = c;
    out[0][2] = -s;
    out[2][0] = s;
    out[2][2] = c;
    out
}

/// A turn about z, in radians.
pub fn mat_rotation_z(angle: f32) -> Mat4 {
    let (s, c) = angle.sin_cos();
    let mut out = mat_identity();
    out[0][0] = c;
    out[0][1] = s;
    out[1][0] = -s;
    out[1][1] = c;
    out
}

/// `a * b`, the matrix that applies `b` first.
pub fn mat_mul(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut out = [[0.0f32; 4]; 4];
    for column in 0..4 {
        for row in 0..4 {
            let mut sum = 0.0;
            for k in 0..4 {
                sum += a[k][row] * b[column][k];
            }
            out[column][row] = sum;
        }
    }
    out
}

/// Where a point goes under a matrix.
pub fn mat_point(m: &Mat4, point: [f32; 3]) -> [f32; 3] {
    let mut out = [0.0f32; 3];
    for row in 0..3 {
        out[row] = m[0][row] * point[0]
            + m[1][row] * point[1]
            + m[2][row] * point[2]
            + m[3][row];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: [f32; 3], b: [f32; 3]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-4)
    }

    #[test]
    fn identity_changes_nothing() {
        let m = Pose::IDENTITY.matrix();
        assert_eq!(m, mat_identity());
        assert!(close(mat_point(&m, [1.0, 2.0, 3.0]), [1.0, 2.0, 3.0]));
        assert!(Pose::IDENTITY.is_identity());
        assert!(!Pose { offset: [0.0, 0.1, 0.0], ..Pose::IDENTITY }.is_identity());
    }

    #[test]
    fn a_translation_moves_a_point() {
        let m = mat_translation([1.0, 2.0, 3.0]);
        assert!(close(mat_point(&m, [0.0; 3]), [1.0, 2.0, 3.0]));
        assert!(close(mat_point(&m, [1.0, 1.0, 1.0]), [2.0, 3.0, 4.0]));
    }

    #[test]
    fn a_scale_grows_a_point() {
        let m = mat_scale([2.0, 3.0, 4.0]);
        assert!(close(mat_point(&m, [1.0, 1.0, 1.0]), [2.0, 3.0, 4.0]));
    }

    #[test]
    fn turns_are_right_handed() {
        let half_pi = std::f32::consts::FRAC_PI_2;
        // About y: +x goes to -z.
        assert!(close(mat_point(&mat_rotation_y(half_pi), [1.0, 0.0, 0.0]), [0.0, 0.0, -1.0]));
        // About x: +y goes to +z.
        assert!(close(mat_point(&mat_rotation_x(half_pi), [0.0, 1.0, 0.0]), [0.0, 0.0, 1.0]));
        // About z: +x goes to +y.
        assert!(close(mat_point(&mat_rotation_z(half_pi), [1.0, 0.0, 0.0]), [0.0, 1.0, 0.0]));
    }

    #[test]
    fn a_pose_applies_translation_then_rotation_then_scale() {
        // A quarter turn about y, then a push of one block along +x: the push
        // happens in the hand's own space, so it lands along -z in the world.
        let pose = Pose {
            offset: [1.0, 0.0, 0.0],
            rotate: [0.0, 90.0, 0.0],
            scale: 1.0,
        };
        let m = pose.matrix();
        let at = mat_point(&m, [0.0; 3]);
        assert!(close(at, [1.0, 0.0, 0.0]));
        // ...and a point the hand holds one block along +x ends up at -z.
        let held = mat_point(&m, [1.0, 0.0, 0.0]);
        assert!(close(held, [1.0, 0.0, -1.0]));
    }

    #[test]
    fn multiplying_by_identity_keeps_a_matrix() {
        let m = Pose {
            offset: [0.2, -0.3, 0.4],
            rotate: [10.0, -20.0, 30.0],
            scale: 1.2,
        }
        .matrix();
        assert_eq!(mat_mul(&m, &mat_identity()), m);
        assert_eq!(mat_mul(&mat_identity(), &m), m);
    }

    #[test]
    fn poses_mix_and_add() {
        let a = Pose { offset: [0.0, 0.0, 0.0], rotate: [0.0, 0.0, 0.0], scale: 1.0 };
        let b = Pose { offset: [2.0, 0.0, 0.0], rotate: [0.0, 30.0, 0.0], scale: 2.0 };
        assert_eq!(Pose::mix(a, b, 0.0), a);
        assert_eq!(Pose::mix(a, b, 1.0), b);
        assert_eq!(Pose::mix(a, b, 0.5).offset, [1.0, 0.0, 0.0]);
        assert_eq!(Pose::mix(a, b, 0.5).rotate, [0.0, 15.0, 0.0]);
        assert_eq!(Pose::mix(a, b, 0.5).scale, 1.5);
        assert_eq!(Pose::mix(a, b, 3.0), b);

        let mut sum = a;
        sum.add(&b);
        assert_eq!(sum.offset, [2.0, 0.0, 0.0]);
        assert_eq!(sum.scale, 2.0);
    }

    #[test]
    fn clamping_keeps_the_hook_s_limits() {
        let mut pose = Pose {
            offset: [100.0, -100.0, f32::NAN],
            rotate: [99999.0, -99999.0, 0.0],
            scale: 0.0,
        };
        pose.clamp();
        assert_eq!(pose.offset, [Pose::MAX_OFFSET, -Pose::MAX_OFFSET, 0.0]);
        assert_eq!(pose.rotate, [Pose::MAX_ANGLE, -Pose::MAX_ANGLE, 0.0]);
        assert_eq!(pose.scale, Pose::MIN_SCALE);
        // Doubling a pose that is already at a limit stays at the limit.
        pose.gain(2.0);
        pose.clamp();
        assert_eq!(pose.offset, [Pose::MAX_OFFSET, -Pose::MAX_OFFSET, 0.0]);
        assert_eq!(pose.scale, Pose::MIN_SCALE);
    }

    #[test]
    fn hands_round_trip() {
        for hand in Hand::BOTH {
            assert_eq!(Hand::from_index(hand.index()), hand);
            assert_eq!(Hand::parse(hand.name()), Some(hand));
            assert_eq!(hand.other().other(), hand);
        }
        assert_eq!(Hand::parse("right"), Some(Hand::Main));
        assert_eq!(Hand::parse("left"), Some(Hand::Off));
        assert_eq!(Hand::parse("both"), None);
        assert_eq!(format!("{}", Hand::Off), "off");
    }
}
