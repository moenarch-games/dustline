//! How people move: the clips of the field ([`super::field`]) and of the wasteland kit as rows of
//! poses, and how one pose becomes the joints of a figure. Nothing here knows the simulation.

use super::field::Field;
use super::kit::{ABOVE, Clip, Kit, LIMBS};
use render_engine::glam::{Mat4, Quat, Vec3};
use std::collections::HashMap;

const JOINTS: usize = LIMBS.len();
/// Poses a second a clip is read into.
const RATE: f32 = 30.0;
/// The joints a movement of the upper body has: everything that hangs on the chest.
const UPPER: [usize; 8] = [1, 2, 3, 4, 5, 6, 11, 12];
/// What somebody holds, in the left hand and in the right one.
pub const HELD: (usize, usize) = (11, 12);
pub const CHEST: usize = 1;

/// How every joint is turned against the one it hangs on, and where the hips are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub hips: Vec3,
    pub turns: [Quat; JOINTS],
}

impl Pose {
    pub fn mix(&self, to: &Self, share: f32) -> Self {
        if share <= 0.0 {
            return *self;
        }
        if share >= 1.0 {
            return *to;
        }
        Self {
            hips: self.hips.lerp(to.hips, share),
            turns: std::array::from_fn(|i| self.turns[i].lerp(to.turns[i], share)),
        }
    }

    /// With the upper body of `other`, as far as `share` says.
    pub fn with_upper(mut self, other: &Self, share: f32) -> Self {
        for i in UPPER {
            self.turns[i] = if share >= 1.0 {
                other.turns[i]
            } else {
                self.turns[i].lerp(other.turns[i], share)
            };
        }
        self
    }
}

/// A clip as poses at an even rate.
pub struct Move {
    pub seconds: f32,
    pub loops: bool,
    /// Metres the feet go in one loop.
    pub stride: f32,
    poses: Vec<Pose>,
}

impl Move {
    fn read(clip: &Clip, rest: Vec3, loops: bool, stride: f32, held: Quat) -> Self {
        let count = (clip.seconds * RATE).round().max(1.0) as usize;
        let poses = (0..=count).map(|i| {
            let now = clip.seconds * i as f32 / count as f32;
            let mut pose = Pose {
                hips: rest,
                turns: [Quat::IDENTITY; JOINTS],
            };
            for (joint, name) in LIMBS.iter().enumerate() {
                let (at, turn) = clip.at(name, now);
                if let (0, Some(at)) = (joint, at) {
                    pose.hips = at;
                }
                pose.turns[joint] = turn.unwrap_or(Quat::IDENTITY);
            }
            for joint in [HELD.0, HELD.1] {
                pose.turns[joint] *= held;
            }
            pose
        });
        Self {
            seconds: clip.seconds,
            loops,
            stride,
            poses: poses.collect(),
        }
    }

    /// The pose at `now` seconds: round and round, or held at the end.
    pub fn at(&self, now: f32) -> Pose {
        let share = now / self.seconds.max(1e-3);
        self.phase(if self.loops {
            share.rem_euclid(1.0)
        } else {
            share.clamp(0.0, 1.0)
        })
    }

    /// The pose at a share of the clip.
    pub fn phase(&self, share: f32) -> Pose {
        let at = share * (self.poses.len() - 1) as f32;
        let i = (at as usize).min(self.poses.len() - 1);
        let next = (i + 1).min(self.poses.len() - 1);
        self.poses[i].mix(&self.poses[next], at - i as f32)
    }
}

/// Whose limbs they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Build {
    Man,
    Woman,
    Youth,
    Child,
}

/// The limbs of a build and everything they can do.
pub struct Body {
    /// Where the joints of the standing figure are.
    rest: [Vec3; JOINTS],
    moves: HashMap<String, Move>,
}

impl Body {
    /// A movement by its name; the first the body has where it lacks that one.
    pub fn go(&self, name: &str) -> &Move {
        let known = self.moves.get(name).or_else(|| self.moves.get("stand"));
        known.expect("every body can stand")
    }

    /// Where every joint of a figure in `pose` is, in the figure.
    fn places(&self, pose: &Pose) -> [Mat4; JOINTS] {
        let mut places = [Mat4::IDENTITY; JOINTS];
        for joint in 0..JOINTS {
            let turn = pose.turns[joint].normalize();
            places[joint] = match ABOVE[joint] {
                None => Mat4::from_rotation_translation(turn, pose.hips),
                Some(above) => {
                    let off = self.rest[joint] - self.rest[above];
                    places[above] * Mat4::from_rotation_translation(turn, off)
                }
            };
        }
        places
    }

    /// The joint matrices of the kit's skinned figures, which are bound as they stand.
    pub fn palette(&self, pose: &Pose) -> [Mat4; JOINTS] {
        let mut palette = self.places(pose);
        for (matrix, rest) in palette.iter_mut().zip(&self.rest) {
            *matrix *= Mat4::from_translation(-*rest);
        }
        palette
    }

    /// Where a joint of a figure is that is posed by `palette`.
    pub fn joint(&self, palette: &[Mat4; JOINTS], joint: usize) -> Mat4 {
        palette[joint] * Mat4::from_translation(self.rest[joint])
    }
}

/// See the module.
pub struct Moves(HashMap<Build, Body>);

/// What the wasteland kit's own clips are called here.
const OWN: [&str; 6] = ["carry", "look", "sleep", "wounded", "patrol", "ready"];

impl Moves {
    pub fn new(kit: &Kit, field: &Field) -> Result<Self, String> {
        let builds = [
            (Build::Man, "man", "person.scout.man"),
            (Build::Woman, "woman", "person.scout.woman"),
            (Build::Youth, "youth", "person.youth.boy"),
            (Build::Child, "child", "person.child.boy"),
        ];
        let mut bodies = HashMap::new();
        for (build, whose, figure) in builds {
            let rest = kit.joints(figure);
            let rest = rest.ok_or_else(|| format!("{figure} lacks a limb"))?;
            let clips = field.motions.get(whose);
            let clips = clips.ok_or_else(|| format!("nobody taught the {whose} to move"))?;
            let mut moves: HashMap<String, Move> = clips
                .iter()
                .map(|(name, motion)| {
                    let read = Move::read(
                        &motion.clip,
                        rest[0],
                        motion.loops,
                        motion.stride,
                        Quat::IDENTITY,
                    );
                    (name.clone(), read)
                })
                .collect();
            for own in OWN {
                if let Some(clip) = kit.clip(figure, own) {
                    let read = Move::read(clip, rest[0], true, 0.0, Quat::IDENTITY);
                    moves.insert(format!("kit-{own}"), read);
                }
            }
            if !moves.contains_key("stand") {
                return Err(format!("the {whose} cannot stand"));
            }
            bodies.insert(build, Body { rest, moves });
        }
        Ok(Self(bodies))
    }

    pub fn body(&self, build: Build) -> &Body {
        &self.0[&build]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn still(hips: Vec3) -> Pose {
        Pose {
            hips,
            turns: [Quat::IDENTITY; JOINTS],
        }
    }

    fn body() -> Body {
        let mut rest = [Vec3::Y; JOINTS];
        rest[CHEST] = Vec3::Y * 1.1;
        rest[5] = Vec3::new(0.0, 1.4, 0.2);
        rest[6] = Vec3::new(0.0, 1.1, 0.2);
        rest[HELD.1] = Vec3::new(0.0, 0.8, 0.2);
        let moves = HashMap::new();
        Body { rest, moves }
    }

    #[test]
    fn a_standing_figure_is_drawn_as_it_was_made_and_a_raised_arm_takes_the_hand_along() {
        let body = body();
        let mut pose = still(Vec3::Y);
        for joint in body.palette(&pose) {
            assert!(joint.abs_diff_eq(Mat4::IDENTITY, 1e-5));
        }
        // The arm from hanging down to straight ahead.
        pose.turns[5] = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
        let fist = body.joint(&body.palette(&pose), HELD.1);
        let there = Vec3::new(0.6, 1.4, 0.2);
        assert!(fist.w_axis.truncate().abs_diff_eq(there, 1e-4), "{fist}");
    }

    #[test]
    fn a_loop_goes_round_and_a_fall_stays_down() {
        let poses = vec![still(Vec3::Y), still(Vec3::ZERO), still(Vec3::Y * 0.5)];
        let mut fall = Move {
            seconds: 2.0,
            loops: false,
            stride: 0.0,
            poses,
        };
        assert_eq!(fall.at(0.5).hips.y, 0.5);
        assert_eq!(fall.at(9.0).hips.y, 0.5);
        fall.loops = true;
        assert_eq!(fall.at(5.0).hips.y, 0.0);
    }

    #[test]
    fn the_upper_body_can_do_something_else_than_the_legs() {
        let turn = Quat::from_rotation_x(1.0);
        let other = Pose {
            hips: Vec3::ZERO,
            turns: [turn; JOINTS],
        };
        let both = still(Vec3::Y).with_upper(&other, 1.0);
        assert_eq!(both.hips, Vec3::Y);
        assert_eq!((both.turns[CHEST], both.turns[7]), (turn, Quat::IDENTITY));
    }
}
