//! What a frame can see. Everything drawn has a sphere round it; one outside the camera's
//! frustum is not drawn, and casts a shadow only where the shadow can fall into the picture.

use glam::{Mat4, Vec3, Vec4};

use crate::mesh::MeshKey;
use crate::scene::{CameraData, MeshInstance, SdfInstance, flags};
use crate::shadows::MAX_SHADOW_LIGHTS;

/// Six planes facing inwards.
#[derive(Clone, Copy, Debug)]
pub struct Frustum([Vec4; 6]);

impl Frustum {
    pub fn new(view_proj: Mat4) -> Self {
        let rows = view_proj.transpose();
        let (x, y, z, w) = (rows.x_axis, rows.y_axis, rows.z_axis, rows.w_axis);
        Self([w + x, w - x, w + y, w - y, z, w - z].map(|p| p / p.truncate().length().max(1e-12)))
    }

    /// Whether a sphere is (partly) inside.
    pub fn sees(&self, center: Vec3, radius: f32) -> bool {
        self.0.iter().all(|p| p.truncate().dot(center) + p.w >= -radius)
    }

    /// Whether a sphere moved along `sweep` is (partly) inside on the way.
    pub fn sees_swept(&self, center: Vec3, radius: f32, sweep: Vec3) -> bool {
        self.0.iter().all(|p| {
            let d = p.truncate().dot(center) + p.w;
            d.max(d + p.truncate().dot(sweep)) >= -radius
        })
    }
}

/// How far below the point of interest a shadow may still land (lower floors, pits).
const BELOW: f32 = 6.0;
/// The longest shadow followed (m): a low sun's reach across a level.
const LONGEST: f32 = 40.0;

/// What matters to a frame: what the camera sees, and what throws the sun's shadow into it.
#[derive(Clone, Copy, Debug)]
pub struct Sight {
    pub camera: Frustum,
    /// The way the sun's light travels, when it casts shadows.
    sun: Option<Vec3>,
    /// The lowest ground shadows land on.
    ground: f32,
    /// Lamps that cast shadows, and how far they reach: what stands there may shade the picture.
    lamps: [Option<(Vec3, f32)>; MAX_SHADOW_LIGHTS],
    /// Everything matters (`Renderer::draw_all`, to compare).
    all: bool,
}

impl Sight {
    /// The same sight by the light of `lamps` (where, and how far it reaches) that cast shadows:
    /// the nearest to `focus` of those whose light is in the picture, as the renderer picks them.
    pub fn with_lamps(mut self, lamps: impl Iterator<Item = (Vec3, f32)>, focus: Vec3) -> Self {
        let mut seen: Vec<(Vec3, f32)> = lamps.filter(|(p, r)| self.sees(*p, *r)).collect();
        seen.sort_by(|a, b| a.0.distance_squared(focus).total_cmp(&b.0.distance_squared(focus)));
        for (slot, lamp) in self.lamps.iter_mut().zip(seen) {
            *slot = Some(lamp);
        }
        self
    }

    /// The same sight, or with `all` one that nothing escapes.
    pub fn or_all(mut self, all: bool) -> Self {
        self.all = all;
        self
    }

    /// Whether the camera sees a sphere.
    pub fn sees(&self, center: Vec3, radius: f32) -> bool {
        self.all || self.camera.sees(center, radius)
    }

    /// `sun`: the direction its light travels, when it casts shadows; `focus`: a point on the
    /// ground the picture is about.
    pub fn new(camera: &CameraData, sun: Option<Vec3>, focus: Vec3) -> Self {
        let sun = sun.map(|d| d.normalize_or(Vec3::NEG_Y));
        Self {
            camera: Frustum::new(camera.proj * camera.view),
            sun,
            ground: focus.y - BELOW,
            lamps: Default::default(),
            all: false,
        }
    }

    /// Whether the sun's shadow of a sphere can fall into the picture.
    pub fn shades(&self, center: Vec3, radius: f32) -> bool {
        self.sun.is_some_and(|dir| {
            let reach = ((center.y + radius - self.ground) / (-dir.y).max(0.05)).clamp(0.0, LONGEST);
            self.camera.sees_swept(center, radius, dir * reach)
        })
    }

    /// Whether a sphere is in the picture, itself or by its shadow.
    pub fn matters(&self, center: Vec3, radius: f32) -> bool {
        let in_reach = |(p, r): &(Vec3, f32)| p.distance_squared(center) < (r + radius).powi(2);
        self.sees(center, radius) || self.shades(center, radius) || self.lamps.iter().flatten().any(in_reach)
    }
}

/// Leaves and grass move this far out of their place in the wind (m).
const SWAY: f32 = 0.8;

/// The sphere round a mesh instance, given the one round its mesh.
pub fn mesh_sphere(m: &MeshInstance, (center, radius): (Vec3, f32)) -> (Vec3, f32) {
    let t = &m.transform;
    let scale = t.x_axis.length_squared().max(t.y_axis.length_squared()).max(t.z_axis.length_squared()).sqrt();
    let sway = if m.flags & (flags::SWAY | flags::GRASS) != 0 { SWAY } else { 0.0 };
    (t.transform_point3(center), radius * scale + sway)
}

pub fn sdf_sphere(s: &SdfInstance) -> (Vec3, f32) {
    let sway = if s.flags & (flags::SWAY | flags::GRASS) != 0 { SWAY } else { 0.0 };
    ((s.a + s.b) * 0.5, s.a.distance(s.b) * 0.5 + s.ra.max(s.rb) * 1.02 + 0.001 + sway)
}

impl MeshKey {
    /// The sphere round a built-in mesh (None: a custom one, whose vertices say).
    pub fn bounding_sphere(&self) -> Option<(Vec3, f32)> {
        let r = match *self {
            // The corner of the unit cube they fill.
            MeshKey::Cube | MeshKey::Plane | MeshKey::Tuft => 0.867,
            MeshKey::Sphere => 0.501,
            MeshKey::Cylinder | MeshKey::Cone => 0.708,
            MeshKey::RoundedBox { half_mm: h, .. } => Vec3::new(h[0] as f32, h[1] as f32, h[2] as f32).length() / 1000.0 + 0.001,
            MeshKey::Custom(_) => return None,
        };
        Some((Vec3::ZERO, r))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camera() -> CameraData {
        let eye = Vec3::new(0.0, 12.0, 9.0);
        let forward = (Vec3::ZERO - eye).normalize();
        CameraData {
            view: glam::camera::rh::view::look_to_mat4(eye, forward, Vec3::Y),
            proj: glam::camera::rh::proj::directx::perspective(40f32.to_radians(), 16.0 / 9.0, 0.1, 500.0),
            eye,
            forward,
            ortho: false,
        }
    }

    #[test]
    fn the_camera_sees_what_is_in_front_of_it() {
        let f = Frustum::new(camera().proj * camera().view);
        assert!(f.sees(Vec3::ZERO, 0.1), "the middle of the picture");
        assert!(!f.sees(Vec3::new(40.0, 0.0, 0.0), 1.0), "far off to the side");
        assert!(f.sees(Vec3::new(40.0, 0.0, 0.0), 32.0), "big enough to reach in");
        assert!(!f.sees(Vec3::new(0.0, 12.0, 30.0), 1.0), "behind the camera");
    }

    /// A tower outside the picture still throws its shadow in when the sun is behind it, and
    /// not when the sun shines the other way.
    #[test]
    fn a_shadow_reaches_in_from_outside() {
        let tower = Vec3::new(-16.0, 6.0, 0.0);
        let toward = Sight::new(&camera(), Some(Vec3::new(1.0, -0.6, 0.0)), Vec3::ZERO);
        assert!(!toward.camera.sees(tower, 1.0));
        assert!(toward.matters(tower, 1.0));
        let away = Sight::new(&camera(), Some(Vec3::new(-1.0, -0.6, 0.0)), Vec3::ZERO);
        assert!(!away.matters(tower, 1.0));
        assert!(!Sight::new(&camera(), None, Vec3::ZERO).matters(tower, 1.0), "no sun, no shadow");
    }

    /// Every built-in mesh stays inside the sphere its key gives.
    #[test]
    fn built_in_spheres_hold_their_meshes() {
        let keys = [
            MeshKey::Cube,
            MeshKey::Sphere,
            MeshKey::Cylinder,
            MeshKey::Cone,
            MeshKey::Plane,
            MeshKey::Tuft,
            MeshKey::rounded_box(Vec3::new(1.0, 0.4, 0.2), 0.1),
        ];
        for k in keys {
            let (c, r) = k.bounding_sphere().unwrap();
            for v in &k.generate().unwrap().vertices {
                assert!(Vec3::from(v.pos).distance(c) <= r + 1e-4, "{k:?}: {:?}", v.pos);
            }
        }
    }

    #[test]
    fn what_stands_in_a_lamps_light_matters_out_of_the_picture_too() {
        let sight = Sight::new(&camera(), None, Vec3::ZERO);
        // To the side of the picture, next to a lamp whose light reaches into it.
        let (lamp, wall) = (Vec3::new(14.0, 1.0, 0.0), Vec3::new(13.0, 1.0, 0.0));
        assert!(!sight.sees(wall, 0.5) && !sight.matters(wall, 0.5));
        assert!(sight.sees(lamp, 9.0), "its light is in the picture");
        assert!(sight.with_lamps([(lamp, 9.0)].into_iter(), Vec3::ZERO).matters(wall, 0.5));
        let far = Vec3::new(90.0, 1.0, 0.0);
        assert!(!sight.with_lamps([(far, 9.0)].into_iter(), Vec3::ZERO).matters(far, 0.5));
    }
}
