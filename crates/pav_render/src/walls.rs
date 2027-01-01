//! Walls stop light. The few lights nearest to the hero have shadow maps (`shadows`); every light has this: how far
//! the nearest wall is from it in each of 256 level directions, which the scene shader holds a point's own distance
//! against. A light costs a few microseconds once, and nothing while it and the walls stay as they are.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

use glam::{Vec2, Vec3};

/// Directions round a light: every 1.4 degrees, 15 cm apart at 6 m. (`light_walls` in scene.wgsl.)
pub const DIRECTIONS: usize = 256;
/// How far it is where no wall is.
const OPEN: f32 = 1e6;

type Round = [f32; DIRECTIONS];

/// A box light doesn't go through, standing where it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wall {
    pub min: Vec3,
    pub max: Vec3,
}

/// All of a scene's, in parts as they were made; `print` is another whenever they are.
#[derive(Clone, Debug, Default)]
pub struct Walls {
    pub parts: Vec<Arc<Vec<Wall>>>,
    pub print: u64,
}

/// The middle of each direction, from +x toward +z.
static WAYS: LazyLock<[Vec2; DIRECTIONS]> = LazyLock::new(|| std::array::from_fn(|i| Vec2::from_angle((i as f32 + 0.5) * STEP)));
const STEP: f32 = std::f32::consts::TAU / DIRECTIONS as f32;

/// How far the nearest wall is from a light at `at` that reaches `reach`, in each direction.
fn round<'a>(at: Vec3, reach: f32, walls: impl Iterator<Item = &'a Wall>) -> Round {
    let mut out = [OPEN; DIRECTIONS];
    let from = Vec2::new(at.x, at.z);
    for w in walls {
        // (What ends below the light, a step or a table, or begins above it, a lintel, lets it pass.)
        if w.min.y > at.y - 0.1 || w.max.y < at.y + 0.1 {
            continue;
        }
        let (min, max) = (Vec2::new(w.min.x, w.min.z) - from, Vec2::new(w.max.x, w.max.z) - from);
        let near = Vec2::ZERO.clamp(min, max).length();
        // (A lamp set into a wall shines out of it.)
        if near > reach || near < 0.01 {
            continue;
        }
        let middle = (min + max) * 0.5;
        let turn = |x: f32, y: f32| middle.perp_dot(Vec2::new(x, y)).atan2(middle.dot(Vec2::new(x, y)));
        let corners = [turn(min.x, min.y), turn(max.x, min.y), turn(min.x, max.y), turn(max.x, max.y)];
        let (least, most) = corners.iter().fold((f32::MAX, f32::MIN), |(a, b), c| (a.min(*c), b.max(*c)));
        let base = middle.to_angle();
        let first = ((base + least) / STEP - 0.5).ceil() as i32;
        let last = ((base + most) / STEP - 0.5).floor() as i32;
        for i in first..=last {
            let i = i.rem_euclid(DIRECTIONS as i32) as usize;
            let way = WAYS[i];
            let (a, b) = (min / way, max / way);
            let (into, out_of) = (a.min(b).max_element(), a.max(b).min_element());
            if into <= out_of && into > 0.0 {
                out[i] = out[i].min(into);
            }
        }
    }
    out
}

/// What was worked out, for as long as it holds.
#[derive(Default)]
pub(crate) struct Rounds {
    print: u64,
    /// By where the light is and how far it reaches; the frame it was last asked for.
    known: HashMap<[u32; 4], (Box<Round>, u64)>,
    frame: u64,
    table: Vec<f32>,
}

impl Rounds {
    /// The table of these lights, a row each in their order: None when it is the same as the last time.
    pub fn table(&mut self, lights: impl Iterator<Item = (Vec3, f32)>, walls: &Walls) -> Option<&[f32]> {
        if self.print != walls.print {
            self.print = walls.print;
            self.known.clear();
        }
        self.frame += 1;
        let mut table = Vec::with_capacity(self.table.len());
        for (at, reach) in lights {
            let key = [at.x, at.y, at.z, reach].map(f32::to_bits);
            let all = walls.parts.iter().flat_map(|p| p.iter());
            let known = self.known.entry(key).or_insert_with(|| (Box::new(round(at, reach, all)), 0));
            known.1 = self.frame;
            table.extend_from_slice(&known.0[..]);
        }
        // (A light that moves leaves a row behind each frame.)
        if self.known.len() > 512 {
            let now = self.frame;
            self.known.retain(|_, k| k.1 + 120 > now);
        }
        if table == self.table {
            return None;
        }
        self.table = table;
        Some(&self.table)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wall(min: [f32; 3], max: [f32; 3]) -> Wall {
        Wall { min: min.into(), max: max.into() }
    }

    fn toward(x: f32, z: f32) -> usize {
        (Vec2::new(x, z).to_angle().rem_euclid(std::f32::consts::TAU) / STEP) as usize % DIRECTIONS
    }

    #[test]
    fn walls_stop_light_and_steps_do_not() {
        let walls = [
            wall([3.0, 0.0, -4.0], [3.4, 3.0, 4.0]),
            // A wall across the seam of the directions (-x), a step, a lintel, and one behind the first.
            wall([-5.0, 0.0, -1.0], [-4.0, 3.0, 1.0]),
            wall([-1.0, 0.0, 2.0], [1.0, 1.0, 2.5]),
            wall([-1.0, 2.5, -3.0], [1.0, 3.0, -2.0]),
            wall([5.0, 0.0, -4.0], [5.5, 3.0, 4.0]),
        ];
        let r = round(Vec3::new(0.0, 2.0, 0.0), 9.0, walls.iter());
        assert!((r[toward(1.0, 0.02)] - 3.0).abs() < 0.01 && (r[toward(3.0, 3.0)] - 3.0 * 2f32.sqrt()).abs() < 0.1);
        assert!((r[toward(-1.0, 0.02)] - 4.0).abs() < 0.01 && (r[toward(-1.0, -0.02)] - 4.0).abs() < 0.01);
        assert_eq!((r[toward(0.0, 1.0)], r[toward(0.0, -1.0)]), (OPEN, OPEN), "over the step, under the lintel");
        assert_eq!(r[toward(1.0, 2.0)], OPEN, "past the wall's end");
        // Set into a wall it shines, and what it doesn't reach isn't looked at.
        assert!(round(Vec3::new(3.2, 2.0, 0.0), 9.0, walls[..1].iter()).iter().all(|d| *d == OPEN));
        assert!(round(Vec3::new(0.0, 2.0, 0.0), 2.0, walls.iter()).iter().all(|d| *d == OPEN));
    }

    #[test]
    fn a_table_is_sent_when_it_is_another() {
        let one = Walls { parts: vec![Arc::new(vec![wall([3.0, 0.0, -4.0], [3.4, 3.0, 4.0])])], print: 1 };
        let mut rounds = Rounds::default();
        let lamp = (Vec3::new(0.0, 2.0, 0.0), 6.0);
        assert_eq!(rounds.table([lamp].into_iter(), &one).map(<[f32]>::len), Some(DIRECTIONS));
        assert!(rounds.table([lamp].into_iter(), &one).is_none(), "nothing changed");
        let more = (Vec3::new(0.0, 2.0, 1.0), 6.0);
        assert_eq!(rounds.table([lamp, more].into_iter(), &one).map(<[f32]>::len), Some(2 * DIRECTIONS));
        assert!(rounds.table([lamp, more].into_iter(), &Walls::default()).unwrap().iter().all(|d| *d == OPEN), "they went");
    }
}
