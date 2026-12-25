//! The free camera above the land: it looks down at a point on the ground, turns around it, comes
//! closer and moves over it.

use dustline_sim::Land;
use render_engine::glam::{Vec2, Vec3};

/// Vertical field of view (radians).
pub const FOV_Y: f32 = 0.72;
/// How steeply the camera may look down.
const PITCH: (f32, f32) = (0.42, 1.45);
const DISTANCE: (f32, f32) = (14.0, 210.0);
/// How quickly the camera catches up with where it is sent (per second).
const EASE: f32 = 10.0;

/// What the camera looks at and from where: `yaw` 0 looks north (−Z), more turns right.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Aim {
    focus: Vec2,
    height: f32,
    yaw: f32,
    pitch: f32,
    distance: f32,
}

impl Aim {
    fn forward(&self) -> Vec3 {
        let (sin, cos) = self.pitch.sin_cos();
        Vec3::new(self.yaw.sin() * cos, -sin, -self.yaw.cos() * cos)
    }
}

pub struct Camera {
    aim: Aim,
    /// Where it is, on its way to `aim`.
    shown: Aim,
    /// How far from the land's middle it goes.
    edge: f32,
    /// Where in the frame it shows what it looks at, from the middle and in halves of its height.
    aside: Vec2,
}

impl Camera {
    /// Looks at `focus` with `ahead` at the top of the frame, over a land with sides of `size`.
    pub fn new(focus: Vec2, ahead: Vec2, size: f32) -> Self {
        let off = ahead - focus;
        let aim = Aim {
            focus,
            height: 0.0,
            yaw: off.x.atan2(-off.y),
            pitch: 0.92,
            distance: 72.0,
        };
        Self {
            aim,
            shown: aim,
            edge: size / 2.0 - 8.0,
            aside: Vec2::ZERO,
        }
    }

    pub fn distance(&self) -> f32 {
        self.aim.distance
    }

    pub fn look_at(&mut self, focus: Vec2) {
        let edge = Vec2::splat(self.edge);
        self.aim.focus = focus.clamp(-edge, edge);
    }

    /// Puts the camera somewhere at once, for pictures.
    pub fn set(&mut self, focus: Vec2, distance: f32, yaw: f32, pitch: f32) {
        self.look_at(focus);
        self.aim.distance = distance.clamp(6.0, DISTANCE.1);
        self.aim.yaw += yaw;
        self.aim.pitch = pitch.clamp(0.1, PITCH.1);
    }

    /// Turns around the point it looks at (radians); a positive `yaw` turns right.
    pub fn orbit(&mut self, yaw: f32, pitch: f32) {
        self.aim.yaw += yaw;
        self.aim.pitch = (self.aim.pitch + pitch).clamp(PITCH.0, PITCH.1);
    }

    /// Moves over the ground: `right` and `ahead` in metres as the camera sees them.
    pub fn pan(&mut self, right: f32, ahead: f32) {
        let (sin, cos) = self.aim.yaw.sin_cos();
        let by = Vec2::new(right * cos + ahead * sin, right * sin - ahead * cos);
        self.look_at(self.aim.focus + by);
    }

    /// Comes closer by `factor` below 1 or backs away.
    pub fn zoom(&mut self, factor: f32) {
        self.aim.distance = (self.aim.distance * factor).clamp(DISTANCE.0, DISTANCE.1);
    }

    /// Metres on the ground under a pixel, in a frame `height` pixels high.
    pub fn metres_per_pixel(&self, height: f32) -> f32 {
        2.0 * self.aim.distance * (FOV_Y / 2.0).tan() / height.max(1.0)
    }

    pub fn tick(&mut self, seconds: f32, land: &Land) {
        self.aim.height = land.height(self.aim.focus);
        let share = 1.0 - (-EASE * seconds).exp();
        let (from, to) = (&mut self.shown, &self.aim);
        from.focus = from.focus.lerp(to.focus, share);
        from.height += (to.height - from.height) * share;
        from.yaw += (to.yaw - from.yaw) * share;
        from.pitch += (to.pitch - from.pitch) * share;
        from.distance += (to.distance - from.distance) * share;
    }

    /// The eye and the way it looks.
    pub fn eye(&self) -> (Vec3, Vec3) {
        let forward = self.shown.forward();
        let focus = Vec3::new(self.shown.focus.x, self.shown.height, self.shown.focus.y);
        let right = self.right();
        let off = self.aside * (FOV_Y / 2.0).tan() * self.shown.distance;
        let eye = focus - forward * self.shown.distance;
        (eye - right * off.x + right.cross(forward) * off.y, forward)
    }

    /// Shows what it looks at in the middle of a part of the frame, or of all of it.
    pub fn put_aside(&mut self, part: Option<(Vec2, Vec2)>, size: Vec2) {
        self.aside = part.map_or(Vec2::ZERO, |(at, of)| {
            (at + of / 2.0 - size / 2.0) / (size.y.max(1.0) / 2.0)
        });
    }

    pub fn right(&self) -> Vec3 {
        Vec3::new(self.shown.yaw.cos(), 0.0, self.shown.yaw.sin())
    }

    /// The direction from the eye through `pixel` of a frame of `size`.
    pub fn ray(&self, pixel: Vec2, size: Vec2) -> (Vec3, Vec3) {
        let (eye, forward) = self.eye();
        let right = self.right();
        let up = right.cross(forward);
        let half = (FOV_Y / 2.0).tan();
        let at = (pixel - size / 2.0) / (size.y.max(1.0) / 2.0) * half;
        (eye, (forward + right * at.x - up * at.y).normalize())
    }

    /// Where `point` appears in a frame of `size`, if it is ahead.
    pub fn project(&self, point: Vec3, size: Vec2) -> Option<Vec2> {
        let (eye, forward) = self.eye();
        let right = self.right();
        let up = right.cross(forward);
        let off = point - eye;
        let depth = off.dot(forward);
        if depth < 0.3 {
            return None;
        }
        let scale = size.y / 2.0 / (FOV_Y / 2.0).tan() / depth;
        Some(size / 2.0 + Vec2::new(off.dot(right), -off.dot(up)) * scale)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pixel_and_the_point_under_it_belong_together() {
        let mut camera = Camera::new(Vec2::new(30.0, -20.0), Vec2::ZERO, 400.0);
        camera.orbit(0.4, 0.1);
        camera.pan(5.0, 8.0);
        camera.shown = camera.aim;
        let size = Vec2::new(1280.0, 720.0);
        for pixel in [Vec2::new(640.0, 360.0), Vec2::new(100.0, 650.0)] {
            let (eye, way) = camera.ray(pixel, size);
            let back = camera.project(eye + way * 40.0, size).unwrap();
            assert!(back.distance(pixel) < 0.05, "{pixel} {back}");
        }
    }

    #[test]
    fn panning_goes_the_way_the_camera_looks() {
        let mut camera = Camera::new(Vec2::ZERO, Vec2::new(3.0, 4.0), 400.0);
        camera.pan(0.0, 5.0);
        assert!(camera.aim.focus.distance(Vec2::new(3.0, 4.0)) < 1e-3);
    }
}
