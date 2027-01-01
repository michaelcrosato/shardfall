//! The camera rig: every parameter is live. "2D top-down" is just tilt 90 + orthographic.

use glam::{Mat4, Vec2, Vec3};
use pav_core::params::{self, ParamValue, ParamVisitor, Tunable};
use pav_core::zones::CameraCue;
use pav_render::CameraData;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CameraParams {
    /// Degrees above the horizon: 90 = straight down, 0 = side view.
    pub tilt: f32,
    /// Degrees; 0 = looking north (-Z).
    pub yaw: f32,
    /// Distance from the focus point (metres). In orthographic mode it sets the zoom.
    pub distance: f32,
    /// Vertical field of view (degrees). Orthographic uses it to match framing.
    pub fov: f32,
    pub ortho: bool,
    /// Seconds for the camera to catch up with the focus (0 = locked).
    pub follow_lag: f32,
    /// Look slightly above the focus point (metres).
    pub height_offset: f32,
}

impl Default for CameraParams {
    fn default() -> Self {
        Self { tilt: 54.0, yaw: 0.0, distance: 18.0, fov: 40.0, ortho: false, follow_lag: 0.12, height_offset: 0.8 }
    }
}

impl Tunable for CameraParams {
    fn visit(&mut self, v: &mut dyn ParamVisitor) {
        v.float("tilt", &mut self.tilt, 0.0, 90.0, "Degrees above the horizon (90 = top-down, 0 = side view)");
        v.float("yaw", &mut self.yaw, -180.0, 180.0, "Camera rotation around the focus (degrees)");
        v.float("distance", &mut self.distance, 2.0, 120.0, "Distance / zoom (m)");
        v.float("fov", &mut self.fov, 5.0, 100.0, "Vertical field of view (degrees)");
        v.bool("ortho", &mut self.ortho, "Orthographic projection (flat 2D look)");
        v.float("follow_lag", &mut self.follow_lag, 0.0, 1.0, "Seconds to catch up with the target");
        v.float("height_offset", &mut self.height_offset, -2.0, 4.0, "Aim above the target (m)");
    }
}

impl CameraParams {
    pub const PRESETS: &'static [(&'static str, fn() -> CameraParams)] = &[
        ("default 54°", CameraParams::default),
        ("classic 62°", || CameraParams { tilt: 62.0, ..Default::default() }),
        ("top-down 90° ortho", || CameraParams { tilt: 90.0, ortho: true, distance: 22.0, ..Default::default() }),
        ("high 80°", || CameraParams { tilt: 80.0, ..Default::default() }),
        ("70°", || CameraParams { tilt: 70.0, ..Default::default() }),
        ("45°", || CameraParams { tilt: 45.0, distance: 16.0, ..Default::default() }),
        ("isometric", || CameraParams { tilt: 35.264, yaw: 45.0, ortho: true, distance: 24.0, ..Default::default() }),
        ("side view", || CameraParams { tilt: 0.0, ortho: true, distance: 20.0, height_offset: 2.0, ..Default::default() }),
        ("close 3rd person", || CameraParams { tilt: 25.0, distance: 7.0, fov: 60.0, height_offset: 1.4, ..Default::default() }),
    ];
}

impl CameraParams {
    /// Blend between two camera setups (yaw takes the short way round; projection switches
    /// halfway).
    pub fn lerp(&self, o: &CameraParams, t: f32) -> CameraParams {
        let l = |a: f32, b: f32| a + (b - a) * t;
        let dyaw = ((o.yaw - self.yaw + 540.0).rem_euclid(360.0)) - 180.0;
        CameraParams {
            tilt: l(self.tilt, o.tilt),
            yaw: ((self.yaw + dyaw * t + 540.0).rem_euclid(360.0)) - 180.0,
            distance: l(self.distance, o.distance),
            fov: l(self.fov, o.fov),
            ortho: if t < 0.5 { self.ortho } else { o.ortho },
            follow_lag: l(self.follow_lag, o.follow_lag),
            height_offset: l(self.height_offset, o.height_offset),
        }
    }
}

impl CameraParams {
    /// What a level's camera cue (a pad, a zone) sets, in a place that stands turned by so many `quarters`: its yaw goes by that.
    pub fn cue_sets(&mut self, cue: &CameraCue, quarters: u8) {
        for (k, v) in &cue.set {
            match v.as_f64() {
                Some(f) if k != "ortho" => self.cued(k, f as f32, quarters),
                _ => drop(params::set(self, k, v.clone())),
            }
        }
    }

    /// What a cue has going to and fro, `t` seconds after it came.
    pub fn cue_moves(&mut self, cue: &CameraCue, t: f32, quarters: u8) {
        for s in &cue.sweep {
            let u = (t / s.period.max(0.1) + s.phase) * std::f32::consts::TAU;
            self.cued(&s.param, s.from + (s.to - s.from) * (0.5 - 0.5 * u.cos()), quarters);
        }
        if cue.flip_ortho > 0.0 {
            let at_first = cue.set.get("ortho").and_then(|v| v.as_bool()).unwrap_or(false);
            self.ortho = at_first ^ (((t / cue.flip_ortho) as i64) % 2 == 1);
        }
    }

    fn cued(&mut self, key: &str, v: f32, quarters: u8) {
        let v = if key == "yaw" { ((v + quarters as f32 * 90.0 + 540.0).rem_euclid(360.0)) - 180.0 } else { v };
        let _ = params::set(self, key, ParamValue::Float(v as f64));
    }
}

#[derive(Clone, Debug)]
pub struct CameraRig {
    /// Target parameters (what the panel edits).
    pub params: CameraParams,
    /// Smoothed focus point.
    pub target: Vec3,
    initialized: bool,
    /// Blending from earlier parameters: (from, elapsed, duration).
    blend: Option<(CameraParams, f32, f32)>,
    /// The farthest a perspective camera sits from the focus, measured along the ground: a
    /// camera tilted low comes in to stay within it. Where fog closes in around the focus, the
    /// owner sets it inside the fog (`ViewSettings::camera_reach`), so a low camera pulled far
    /// back never looks at fogged, unloaded ground. Infinite = no limit.
    pub max_reach: f32,
    /// The game's own camera (`pav_core::games::screen`), instead of the one that follows.
    pub own: Option<pav_core::games::screen::Camera>,
}

impl Default for CameraRig {
    fn default() -> Self {
        Self::new(CameraParams::default())
    }
}

/// Farther than this in a frame, what the camera follows has gone elsewhere (m).
pub const FAR: f32 = 24.0;

/// How much of the picture is for those who are to be in it (`CameraRig::take_in`), from its middle to each edge: the
/// sides, the top, and the bottom, where the bars are.
const SIDES: f32 = 0.88;
const TOP: f32 = 0.84;
const BOTTOM: f32 = 0.72;
/// How tall whoever stands there is taken to be.
const TALL: f32 = 1.9;

impl CameraRig {
    pub fn new(params: CameraParams) -> Self {
        Self { params, target: Vec3::ZERO, initialized: false, blend: None, max_reach: f32::INFINITY, own: None }
    }

    /// Parameters in effect right now (blended while a transition runs).
    pub fn current(&self) -> CameraParams {
        match &self.blend {
            Some((from, e, d)) => {
                let t = (e / d.max(1e-3)).clamp(0.0, 1.0);
                from.lerp(&self.params, t * t * (3.0 - 2.0 * t))
            }
            None => self.params.clone(),
        }
    }

    /// Call before changing `params` to glide there over `seconds` instead of cutting.
    pub fn blend_from_current(&mut self, seconds: f32) {
        self.blend = Some((self.current(), 0.0, seconds));
    }

    /// Follows `focus` with exponential smoothing.
    pub fn update(&mut self, focus: Vec3, dt: f32) {
        if let Some(b) = &mut self.blend {
            b.1 += dt;
            if b.1 >= b.2 {
                self.blend = None;
            }
        }
        // (A jump across the map is a cut, not a flight.)
        let far = self.target.distance_squared(focus) > FAR * FAR;
        if !self.initialized || far || self.params.follow_lag <= 0.0 {
            self.target = focus;
            self.initialized = true;
            return;
        }
        let k = 1.0 - (-dt / self.current().follow_lag.max(1e-3)).exp();
        self.target += (focus - self.target) * k;
    }

    pub fn snap(&mut self, focus: Vec3) {
        self.target = focus;
        self.initialized = true;
    }

    /// Where to look, and from how far, to have everybody in the picture (by their feet), with the bars at its edges over
    /// nobody: at `focus` from `near` if that does, else as little beside it and farther back as it takes.
    pub fn take_in(&self, feet: &[Vec3], focus: Vec3, near: f32, aspect: f32) -> (Vec3, f32) {
        let p = self.current();
        let (f, u, r) = (self.forward(), self.up(), self.ground_axes().1);
        let tan = (Self::fov(p.fov, aspect) * 0.5).tan();
        let (side, top, bottom) = (tan * aspect * SIDES, tan * TOP, tan * BOTTOM);
        // In the camera's own axes: right, up, and away from it.
        let axes = |q: Vec3| Vec3::new(q.dot(r), q.dot(u), q.dot(f));
        let points = || feet.iter().flat_map(|q| [*q, *q + Vec3::Y * TALL]).map(axes);
        let most = |of: &dyn Fn(Vec3) -> f32| points().map(of).fold(f32::NEG_INFINITY, f32::max);
        let least = |of: &dyn Fn(Vec3) -> f32| points().map(of).fold(f32::INFINITY, f32::min);
        if feet.is_empty() {
            return (focus, near);
        }
        let look = focus + Vec3::Y * p.height_offset;
        let eye = axes(look - f * near);
        // Each edge of the picture is a plane through the eye that everybody is on the right side of: from how far that
        // can be, and there, between which two the eye may be.
        let (back, [x0, x1, y0, y1]) = if p.ortho {
            let wide = (most(&|q| q.x) - least(&|q| q.x)) / (2.0 * side);
            let d = near.max(wide).max((most(&|q| q.y) - least(&|q| q.y)) / (top + bottom));
            let edges =
                [most(&|q| q.x) - d * side, least(&|q| q.x) + d * side, most(&|q| q.y) - d * top, least(&|q| q.y) + d * bottom];
            (d - near, edges)
        } else {
            let (x0, x1) = (most(&|q| q.x - q.z * side), least(&|q| q.x + q.z * side));
            let (y0, y1) = (most(&|q| q.y - q.z * top), least(&|q| q.y + q.z * bottom));
            let z = eye.z.min((x1 - x0) / (2.0 * side)).min((y1 - y0) / (top + bottom));
            (eye.z - z, [x0 + z * side, x1 - z * side, y0 + z * top, y1 - z * bottom])
        };
        let (x, y) = (eye.x.min(x1).max(x0), eye.y.min(y1).max(y0));
        let eye = r * x + u * y + f * (eye.z - back);
        // (What it looks at stays at its height, wherever the picture is tilted down at all.)
        let far = if f.y < -0.05 { (eye.y - look.y) / -f.y } else { near + back };
        let at = eye + f * far - Vec3::Y * p.height_offset;
        (at, if p.ortho { near + back } else { far })
    }

    /// Horizontal forward (camera looking direction flattened), and right.
    pub fn ground_axes(&self) -> (Vec3, Vec3) {
        if let Some(c) = &self.own {
            let d = c.at - c.eye;
            let fwd = Vec3::new(d.x, 0.0, d.z).normalize_or(Vec3::NEG_Z);
            return (fwd, Vec3::new(-fwd.z, 0.0, fwd.x));
        }
        let yaw = self.current().yaw.to_radians();
        let fwd = Vec3::new(yaw.sin(), 0.0, -yaw.cos());
        let right = Vec3::new(yaw.cos(), 0.0, yaw.sin());
        (fwd, right)
    }

    pub fn forward(&self) -> Vec3 {
        if let Some(c) = &self.own {
            return (c.at - c.eye).normalize_or(Vec3::NEG_Z);
        }
        let (fh, _) = self.ground_axes();
        let t = self.current().tilt.clamp(0.0, 90.0).to_radians();
        (fh * t.cos() + Vec3::NEG_Y * t.sin()).normalize()
    }

    pub fn up(&self) -> Vec3 {
        let (fh, _) = self.ground_axes();
        let t = self.current().tilt.clamp(0.0, 90.0).to_radians();
        (fh * t.sin() + Vec3::Y * t.cos()).normalize()
    }

    /// What the picture is about, for shadows and fog to centre on: the focus it follows, or for a game's own
    /// camera what that looks at (through somebody's eyes, a little ahead), no further than the ground.
    pub fn center(&self) -> Vec3 {
        let Some(c) = &self.own else { return self.target };
        let far = (c.at - c.eye).length();
        let far = if (1.5..60.0).contains(&far) { far } else { 8.0 };
        let ahead = self.forward();
        let over = c.eye.y - self.target.y;
        let down = if ahead.y < -0.05 && over > 0.0 { over / -ahead.y } else { f32::INFINITY };
        c.eye + ahead * far.min(down.max(1.0))
    }

    pub fn look_at(&self) -> Vec3 {
        self.target + Vec3::Y * self.current().height_offset
    }

    pub fn eye(&self) -> Vec3 {
        if let Some(c) = &self.own {
            return c.eye;
        }
        self.look_at() - self.forward() * self.effective_distance()
    }

    /// The distance in effect: `distance`, brought in so a perspective camera stays within
    /// `max_reach` of the focus along the ground.
    pub fn effective_distance(&self) -> f32 {
        let p = self.current();
        let along_ground = p.tilt.clamp(0.0, 90.0).to_radians().cos();
        if p.ortho || along_ground < 1e-3 { p.distance } else { p.distance.min(self.max_reach / along_ground) }
    }

    pub fn data(&self, aspect: f32) -> CameraData {
        if let Some(c) = &self.own {
            let forward = (c.at - c.eye).normalize_or(Vec3::NEG_Z);
            // (Looking straight up or down, the top of the picture is north.)
            let side = forward.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
            let up = glam::Quat::from_axis_angle(forward, c.roll.to_radians()) * side.cross(forward);
            let view = glam::camera::rh::view::look_to_mat4(c.eye, forward, up);
            let fov = Self::fov(c.fov, aspect);
            let proj = glam::camera::rh::proj::directx::perspective(fov, aspect, 0.05, 600.0);
            return CameraData { view, proj, eye: c.eye, forward, ortho: false };
        }
        let p = &self.current();
        let fwd = self.forward();
        let eye = self.eye();
        let view = glam::camera::rh::view::look_to_mat4(eye, fwd, self.up());
        let fov = Self::fov(p.fov, aspect);
        let far = (p.distance * 4.0 + 200.0).max(300.0);
        let proj = if p.ortho {
            let half_h = p.distance * (fov * 0.5).tan();
            let half_w = half_h * aspect;
            glam::camera::rh::proj::directx::orthographic(-half_w, half_w, -half_h, half_h, 0.05, far)
        } else {
            glam::camera::rh::proj::directx::perspective(fov, aspect, 0.1, far)
        };
        CameraData { view, proj, eye, forward: fwd, ortho: p.ortho }
    }

    /// The height of the view in radians, from degrees. On a screen taller than wide (a phone
    /// held upright) the degrees are the width's, so the sides are not cut down to a sliver.
    fn fov(degrees: f32, aspect: f32) -> f32 {
        let fov = degrees.clamp(1.0, 170.0).to_radians();
        if aspect < 1.0 && aspect > 0.0 { (2.0 * ((fov * 0.5).tan() / aspect).atan()).min(150f32.to_radians()) } else { fov }
    }

    /// World-space ray through a pixel (origin, direction).
    pub fn screen_ray(&self, px: Vec2, size: Vec2) -> (Vec3, Vec3) {
        let cam = self.data(size.x / size.y.max(1.0));
        let inv = (cam.proj * cam.view).inverse();
        let ndc = Vec2::new(px.x / size.x * 2.0 - 1.0, 1.0 - px.y / size.y * 2.0);
        let near = inv.project_point3(ndc.extend(0.0));
        let far = inv.project_point3(ndc.extend(1.0));
        (near, (far - near).normalize())
    }

    /// Where a pixel's ray hits the horizontal plane at `height`.
    pub fn ground_point(&self, px: Vec2, size: Vec2, height: f32) -> Option<Vec3> {
        let (o, d) = self.screen_ray(px, size);
        if d.y.abs() < 1e-5 {
            return None;
        }
        let t = (height - o.y) / d.y;
        (t > 0.0).then(|| o + d * t)
    }

    /// Converts stick/WASD input (x right, y up) into a world direction on the ground plane.
    pub fn relative_move(&self, input: Vec2) -> Vec2 {
        let (f, r) = self.ground_axes();
        let w = r * input.x + f * input.y;
        Vec2::new(w.x, w.z)
    }

    pub fn view_proj(&self, aspect: f32) -> Mat4 {
        let d = self.data(aspect);
        d.proj * d.view
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Everybody is in the picture, from head to foot, however the screen is shaped and the camera stands; and who stands
    /// together is looked at as one is.
    #[test]
    fn everybody_is_in_the_picture() {
        let spread = [Vec3::new(5.0, 0.0, 0.0), Vec3::new(-6.0, 0.0, -14.0), Vec3::new(5.0, 1.0, 14.0)];
        let setups = CameraParams::PRESETS.iter().filter(|p| !matches!(p.0, "side view" | "close 3rd person"));
        for ((name, preset), aspect) in setups.flat_map(|p| [0.56, 1.33, 1.78, 2.4].map(|a| (p, a))) {
            let params = preset();
            let (near, focus) = (params.distance, Vec3::new(1.0, 0.9, 0.0));
            let mut rig = CameraRig::new(params);
            let (at, far) = rig.take_in(&spread, focus, near, aspect);
            rig.params.distance = far;
            rig.snap(at);
            let to_screen = rig.view_proj(aspect);
            for q in spread.iter().flat_map(|q| [*q, *q + Vec3::Y * TALL]) {
                let s = to_screen.project_point3(q);
                assert!(s.x.abs() < SIDES + 0.01 && s.y < TOP + 0.01 && s.y > -BOTTOM - 0.01, "{name} at {aspect}: {q} at {s}");
            }
            assert!(far > near * 0.6 && far < near * 6.0, "{name} at {aspect}: from {far}, not {near}");
            let together = [Vec3::new(1.5, 0.0, 0.5), Vec3::new(0.5, 0.0, -0.5)];
            let (at, far) = rig.take_in(&together, focus, near, aspect);
            assert!(at.distance(focus) < 1e-3 && (far - near).abs() < 1e-3, "{name} at {aspect}: {at} from {far}");
        }
    }
}
