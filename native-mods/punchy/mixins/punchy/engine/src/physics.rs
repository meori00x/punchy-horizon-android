//! A held item that swings: the lantern's pendulum.
//!
//! Punchy! makes a lantern rock like a pendulum as the player moves. Horizon
//! draws the held item with one pose, so the swing is a spring on that pose's
//! rotation: the player's acceleration and the camera's turn push it, a spring
//! pulls it back, and damping keeps it from ringing forever.
//!
//! The spring is integrated in fixed substeps, so it behaves the same at
//! Horizon's 260 FPS as at 20 — an uncapped frame rate must not make the
//! lantern oscillate.

use crate::pose::Pose;

/// What pushes a swinging item this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swing {
    /// Sideways acceleration, in blocks per second squared.
    pub lateral: f32,
    /// Forward acceleration, in blocks per second squared.
    pub forward: f32,
    /// Vertical speed, in blocks per second.
    pub vertical: f32,
    /// How fast the camera turns, in degrees per second.
    pub turn: f32,
}

impl Swing {
    /// Nothing moving: the item hangs still.
    pub fn still() -> Swing {
        Swing {
            lateral: 0.0,
            forward: 0.0,
            vertical: 0.0,
            turn: 0.0,
        }
    }
}

impl Default for Swing {
    fn default() -> Self {
        Swing::still()
    }
}

/// A damped spring: a value that chases a target and overshoots it a little.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    /// Where it is now.
    pub value: f32,
    /// How fast it is going.
    pub velocity: f32,
}

impl Spring {
    /// The longest step the spring is integrated in, in seconds: about 240 Hz,
    /// finer than any frame rate a phone draws.
    pub const SUBSTEP: f32 = 1.0 / 240.0;
    /// How many substeps one frame may take, so a long frame can't stall.
    pub const MAX_SUBSTEPS: usize = 8;

    /// A spring at rest at zero.
    pub fn new() -> Spring {
        Spring {
            value: 0.0,
            velocity: 0.0,
        }
    }

    /// Chases `target` and returns the value it reached.
    ///
    /// `stiffness` pulls it toward the target (a higher number is a stiffer
    /// item), `damping` bleeds off its speed (a higher number settles sooner),
    /// and `limit` bounds how far it may go.
    pub fn step(
        &mut self,
        dt: f32,
        target: f32,
        stiffness: f32,
        damping: f32,
        limit: f32,
    ) -> f32 {
        if !dt.is_finite() || dt <= 0.0 {
            return self.value;
        }
        let dt = dt.min(0.25);
        let steps = (dt / Spring::SUBSTEP).ceil() as usize;
        let steps = steps.clamp(1, Spring::MAX_SUBSTEPS);
        let step = dt / steps as f32;
        for _ in 0..steps {
            let force = (target - self.value) * stiffness - self.velocity * damping;
            self.velocity += force * step;
            self.value += self.velocity * step;
        }
        if !self.value.is_finite() {
            self.value = 0.0;
            self.velocity = 0.0;
        }
        self.value = self.value.clamp(-limit, limit);
        self.value
    }

    /// A shove: what a landing or a jump gives the item.
    pub fn kick(&mut self, velocity: f32) {
        if velocity.is_finite() {
            self.velocity += velocity;
        }
    }

    /// Back to rest.
    pub fn reset(&mut self) {
        *self = Spring::new();
    }
}

impl Default for Spring {
    fn default() -> Self {
        Spring::new()
    }
}

/// Three springs on one item: how it rolls, pitches and yaws as it swings.
#[derive(Clone, Debug, PartialEq)]
pub struct Pendulum {
    roll: Spring,
    pitch: Spring,
    yaw: Spring,
    /// How far a swing may go, in degrees.
    limit: f32,
}

impl Pendulum {
    /// A pendulum with nothing moving it.
    pub fn new() -> Pendulum {
        Pendulum {
            roll: Spring::new(),
            pitch: Spring::new(),
            yaw: Spring::new(),
            limit: 34.0,
        }
    }

    /// How far a swing may go, in degrees.
    pub fn with_limit(mut self, limit: f32) -> Pendulum {
        self.limit = limit.clamp(0.0, 90.0);
        self
    }

    /// Steps the pendulum and returns the pose it asks for.
    ///
    /// `gain` is the settings' intensity, and `gain` 0 leaves the item alone.
    pub fn step(&mut self, dt: f32, swing: &Swing, gain: f32) -> Pose {
        if gain <= 0.0 {
            return Pose::identity();
        }
        let lateral = swing.lateral.clamp(-40.0, 40.0);
        let forward = swing.forward.clamp(-40.0, 40.0);
        let vertical = swing.vertical.clamp(-20.0, 20.0);
        let turn = swing.turn.clamp(-720.0, 720.0);
        // What the swing would settle at: a sideways push rolls the item, a
        // forward push or a fall tips it, and a turn drags it behind.
        let roll_target = (lateral * 1.1 + turn * 0.06).clamp(-self.limit, self.limit);
        let pitch_target = (-forward * 0.9 - vertical * 1.4).clamp(-self.limit, self.limit);
        let yaw_target = (-turn * 0.12).clamp(-self.limit * 0.6, self.limit * 0.6);
        let roll = self.roll.step(dt, roll_target, 90.0, 9.0, self.limit);
        let pitch = self.pitch.step(dt, pitch_target, 70.0, 8.0, self.limit);
        let yaw = self.yaw.step(dt, yaw_target, 60.0, 8.0, self.limit * 0.6);
        let mut pose = Pose {
            offset: [
                (roll * 0.0012).clamp(-0.05, 0.05),
                (pitch * 0.0008).clamp(-0.05, 0.05),
                0.0,
            ],
            rotate: [pitch, yaw, roll],
            scale: 1.0,
        };
        pose.gain(gain);
        pose.clamp();
        pose
    }

    /// A landing or a jump gives the item a shove.
    pub fn kick(&mut self, strength: f32) {
        self.roll.kick(strength);
        self.pitch.kick(-strength * 0.6);
    }

    /// Back to rest: the player stopped, or the item left the hand.
    pub fn reset(&mut self) {
        self.roll.reset();
        self.pitch.reset();
        self.yaw.reset();
    }
}

impl Default for Pendulum {
    fn default() -> Self {
        Pendulum::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spring_settles_on_its_target() {
        let mut spring = Spring::new();
        for _ in 0..400 {
            spring.step(1.0 / 60.0, 10.0, 90.0, 9.0, 34.0);
        }
        assert!((spring.value - 10.0).abs() < 0.05, "{}", spring.value);
        assert!(spring.velocity.abs() < 0.05);
    }

    #[test]
    fn a_spring_overshoots_a_little_then_settles() {
        let mut spring = Spring::new();
        let mut peak: f32 = 0.0;
        for _ in 0..200 {
            peak = peak.max(spring.step(1.0 / 60.0, 10.0, 90.0, 9.0, 34.0));
        }
        assert!(peak > 10.0, "an underdamped spring overshoots: {peak}");
        assert!(peak < 14.0, "but not wildly: {peak}");
    }

    #[test]
    fn a_spring_is_the_same_at_every_frame_rate() {
        let mut slow = Spring::new();
        let mut fast = Spring::new();
        for _ in 0..20 {
            slow.step(1.0 / 20.0, 8.0, 90.0, 9.0, 34.0);
        }
        for _ in 0..260 {
            fast.step(1.0 / 260.0, 8.0, 90.0, 9.0, 34.0);
        }
        // One second of the same push: the same answer within a hair.
        assert!((slow.value - fast.value).abs() < 0.2, "{} vs {}", slow.value, fast.value);
    }

    #[test]
    fn a_spring_never_leaves_its_limit() {
        let mut spring = Spring::new();
        for _ in 0..500 {
            spring.step(1.0 / 30.0, 1e6, 90.0, 9.0, 34.0);
            assert!(spring.value.abs() <= 34.0 + 1e-3);
        }
    }

    #[test]
    fn a_long_frame_or_a_bad_one_is_survivable() {
        let mut spring = Spring::new();
        spring.step(0.0, 10.0, 90.0, 9.0, 34.0);
        spring.step(-1.0, 10.0, 90.0, 9.0, 34.0);
        spring.step(f32::NAN, 10.0, 90.0, 9.0, 34.0);
        spring.step(30.0, 10.0, 90.0, 9.0, 34.0);
        assert!(spring.value.is_finite());
        assert!(spring.value.abs() <= 34.0 + 1e-3);
    }

    #[test]
    fn a_pendulum_swings_with_the_player_and_settles_when_they_stop() {
        let mut pendulum = Pendulum::new();
        let mut pose = Pose::identity();
        for _ in 0..60 {
            pose = pendulum.step(1.0 / 60.0, &Swing { lateral: 12.0, ..Swing::still() }, 1.0);
        }
        assert!(pose.rotate[2].abs() > 1.0, "a sideways push rolls it: {:?}", pose.rotate);
        for _ in 0..240 {
            pose = pendulum.step(1.0 / 60.0, &Swing::still(), 1.0);
        }
        assert!(pose.rotate.iter().all(|r| r.abs() < 0.2), "it hangs still again: {:?}", pose.rotate);
    }

    #[test]
    fn turning_drags_the_item_behind() {
        let mut pendulum = Pendulum::new();
        let mut pose = Pose::identity();
        for _ in 0..60 {
            pose = pendulum.step(1.0 / 60.0, &Swing { turn: 300.0, ..Swing::still() }, 1.0);
        }
        assert!(pose.rotate[1] < -1.0, "yawing one way turns it the other: {:?}", pose.rotate);
        pendulum.kick(400.0);
        let kicked = pendulum.step(1.0 / 60.0, &Swing::still(), 1.0);
        assert!(kicked.rotate[2].abs() > 0.5);
    }

    #[test]
    fn zero_gain_leaves_the_item_alone() {
        let mut pendulum = Pendulum::new();
        let pose = pendulum.step(1.0 / 60.0, &Swing { lateral: 30.0, ..Swing::still() }, 0.0);
        assert!(pose.is_identity());
        pendulum.reset();
        assert_eq!(pendulum, Pendulum::new());
    }
}
