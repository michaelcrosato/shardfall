//! Lightweight projectiles: plain structs moved by the simulation (no physics bodies), so
//! thousands are cheap. They stop at static geometry and hit characters (capsule test).

use glam::Vec3;
use rapier::prelude::*;
use serde::{Deserialize, Serialize};

use crate::character::RADIUS;
use crate::color::Color;
use crate::entity::EntityId;

/// A shot: it flies, hits and is gone. Spawn one with `sim.state.projectiles.spawn(Projectile { .. })`.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Projectile {
    pub pos: Vec3,
    pub vel: Vec3,
    pub radius: f32,
    /// Seconds left.
    pub life: f32,
    pub color: Color,
    /// How hard it throws whom it hits back, stunned for a moment and safe from shots for 0.6 s. 0: one whom
    /// nobody plays only flinches, and every shot counts (a tower's arrows).
    pub knockback: f32,
    pub gravity: f32,
    /// The emitter (or character) that fired it; it never hits its owner.
    pub owner: Option<EntityId>,
    /// Player shots damage enemies (things with health); enemy shots hit characters.
    #[serde(default)]
    pub team: Team,
    #[serde(default = "one")]
    pub damage: f32,
}

fn one() -> f32 {
    1.0
}

/// Whose a shot is: a player's hits things with health, an enemy's characters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Team {
    #[default]
    Enemy,
    Player,
}

/// Something with health that player shots can hit: whatever comes within `radius` of the upright line from `low` to `high`.
#[derive(Clone, Copy, Debug)]
pub struct Enemy {
    pub id: EntityId,
    pub low: Vec3,
    pub high: Vec3,
    pub radius: f32,
}

impl Enemy {
    /// A thing, as round as it is large.
    pub fn ball(id: EntityId, center: Vec3, radius: f32) -> Self {
        Self { id, low: center, high: center, radius }
    }

    /// Somebody, from their feet to the top of their head.
    pub fn body(id: EntityId, feet: Vec3, height: f32, radius: f32) -> Self {
        Self { id, low: feet + Vec3::Y * radius, high: feet + Vec3::Y * (height - radius).max(radius), radius }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Projectiles {
    pub list: Vec<Projectile>,
}

/// Hard cap so a runaway emitter can't eat the machine.
pub const MAX_PROJECTILES: usize = 6000;

/// A character's capsule for hit tests: feet position, height.
#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub id: EntityId,
    pub feet: Vec3,
    pub height: f32,
    /// Hit radius (a small hitbox makes dense bullet patterns fair).
    pub radius: f32,
}

/// What happened to projectiles this tick.
#[derive(Default)]
pub struct ProjectileStep {
    pub hits: Vec<(EntityId, Vec3, Vec3, f32)>, // target, position, direction, knockback
    /// Enemies hit by player shots: enemy, position, damage.
    pub damage: Vec<(EntityId, Vec3, f32)>,
    pub impacts: usize,
}

fn segment_distance(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

impl Projectiles {
    /// Lets one fly.
    pub fn spawn(&mut self, p: Projectile) {
        if self.list.len() < MAX_PROJECTILES {
            self.list.push(p);
        }
    }

    /// Moves every projectile; removes the ones that hit geometry, characters or expire. Each goes as far as the
    /// first thing on its way, however fast it flies: a wall, or whoever it is out for.
    /// `wall(from, dir, len)` is how far off fixed geometry is, if within `len`.
    pub fn step(
        &mut self,
        dt: f32,
        targets: &[Target],
        enemies: &[Enemy],
        mut wall: impl FnMut(Vec3, Vec3, f32, Option<EntityId>) -> Option<f32>,
    ) -> ProjectileStep {
        let mut out = ProjectileStep::default();
        self.list.retain_mut(|p| {
            p.life -= dt;
            if p.life <= 0.0 {
                return false;
            }
            p.vel.y -= p.gravity * dt;
            let step = p.vel * dt;
            let len = step.length();
            let next = p.pos + step;
            let share = |at: f32| p.pos + step * at;
            // (By how far along the step it meets each; two at once, the one that came first into the world.)
            let meets = |id: EntityId, a: Vec3, b: Vec3, r: f32| {
                let at = meeting(p.pos, step, a, b, r + p.radius).filter(|_| Some(id) != p.owner)?;
                Some((at, id))
            };
            let first = if p.team == Team::Player {
                enemies.iter().filter_map(|e| meets(e.id, e.low, e.high, e.radius)).min_by(sooner)
            } else {
                let of = |t: &Target| {
                    let low = t.feet + Vec3::Y * RADIUS;
                    let high = t.feet + Vec3::Y * (t.height - RADIUS).max(RADIUS);
                    meets(t.id, low, high, t.radius)
                };
                targets.iter().filter_map(of).min_by(sooner)
            };
            let stopped = if len > 1e-6 { wall(p.pos, step / len, len + p.radius * 0.5, p.owner).map(|d| d / len) } else { None };
            if let Some((at, id)) = first.filter(|f| stopped.is_none_or(|w| f.0 <= w)) {
                if p.team == Team::Player {
                    out.damage.push((id, share(at), p.damage));
                } else {
                    out.hits.push((id, share(at), p.vel.normalize_or(Vec3::X), p.knockback));
                }
                return false;
            }
            if stopped.is_some() {
                out.impacts += 1;
                return false;
            }
            p.pos = next;
            true
        });
        out
    }
}

fn sooner(a: &(f32, EntityId), b: &(f32, EntityId)) -> std::cmp::Ordering {
    a.0.total_cmp(&b.0).then(a.1.cmp(&b.1))
}

/// How far along `step` (0 to 1) a point from `from` first comes within `r` of the upright line from `a` to `b`.
fn meeting(from: Vec3, step: Vec3, a: Vec3, b: Vec3, r: f32) -> Option<f32> {
    if segment_distance(from, a, b) < r {
        return Some(0.0);
    }
    // Sphere by sphere along the line, close enough together that none slips between: a character's is a metre.
    let n = ((b - a).length() / (r * 0.5).max(0.05)).ceil().min(12.0) as usize;
    let long = step.length_squared();
    if long < 1e-12 {
        return None;
    }
    (0..=n)
        .filter_map(|k| {
            let to = a + (b - a) * (k as f32 / n.max(1) as f32) - from;
            let along = to.dot(step) / long;
            let off = to.length_squared() - along * along * long;
            let within = r * r - off;
            let at = along - (within.max(0.0) / long).sqrt();
            (within >= 0.0 && (0.0..=1.0).contains(&at)).then_some(at)
        })
        .min_by(f32::total_cmp)
}

/// Distance along `dir` to fixed geometry (static blocks, terrain, fixed bodies) within `len`, if any, past the
/// shooter's own body (a turret).
pub fn static_hit(
    physics: &crate::physics::PhysicsState,
    from: Vec3,
    dir: Vec3,
    len: f32,
    ignore: Option<RigidBodyHandle>,
) -> Option<f32> {
    let mut filter = QueryFilter::only_fixed().exclude_sensors();
    if let Some(b) = ignore {
        filter = filter.exclude_rigid_body(b);
    }
    let qp = physics.query_filtered(filter);
    qp.cast_ray(&Ray::new(from, dir), len as Real, true).map(|(_, t)| t as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shot(team: Team, speed: f32) -> Projectile {
        Projectile {
            pos: Vec3::new(0.0, 1.0, 0.0),
            vel: Vec3::X * speed,
            radius: 0.1,
            life: 5.0,
            color: crate::color::Color::WHITE,
            knockback: 1.0,
            gravity: 0.0,
            owner: None,
            team,
            damage: 1.0,
        }
    }

    /// However fast a shot is, it stops at the first thing on its way, whatever order they are told in.
    #[test]
    fn a_shot_stops_at_the_first_thing_on_its_way() {
        let enemy = |id, x: f32| Enemy::ball(EntityId(id), Vec3::new(x, 1.0, 0.0), 0.3);
        let step = |p: Projectile, wall: Option<f32>, targets: &[Target], enemies: &[Enemy]| {
            let mut all = Projectiles { list: vec![p] };
            let out = all.step(1.0 / 60.0, targets, enemies, |_, _, len, _| wall.filter(|w| *w <= len));
            (out.damage.first().map(|d| d.0.0), out.hits.first().map(|h| h.0.0), out.impacts, all.list.len())
        };
        // 2 m a tick: two in line, the farther one first in the list; then a wall before both, and between them.
        let two = [enemy(7, 1.6), enemy(9, 0.8)];
        assert_eq!(step(shot(Team::Player, 120.0), None, &[], &two), (Some(9), None, 0, 0));
        assert_eq!(step(shot(Team::Player, 120.0), Some(0.3), &[], &two), (None, None, 1, 0), "the wall first");
        assert_eq!(step(shot(Team::Player, 120.0), Some(1.2), &[], &two), (Some(9), None, 0, 0));
        // A character anywhere along the step, at any height of theirs.
        for x in [0.5, 0.9, 1.3, 1.7] {
            for feet in [0.9, 0.3, -0.5] {
                let who = Target { id: EntityId(3), feet: Vec3::new(x, feet, 0.0), height: 1.8, radius: 0.35 };
                assert_eq!(step(shot(Team::Enemy, 120.0), None, &[who], &[]).1, Some(3), "{x} {feet}");
            }
        }
        let aside = Target { id: EntityId(3), feet: Vec3::new(1.0, 0.0, 0.6), height: 1.8, radius: 0.35 };
        assert_eq!(step(shot(Team::Enemy, 120.0), None, &[aside], &[]), (None, None, 0, 1), "past them");
        // Somebody is hit at the head as at the feet, and not above it.
        for (height, hit) in [(0.1, true), (0.9, true), (1.65, true), (2.0, false)] {
            let who = Enemy::body(EntityId(5), Vec3::new(0.8, 1.0 - height, 0.0), 1.7, 0.5);
            assert_eq!(step(shot(Team::Player, 60.0), None, &[], &[who]).0, hit.then_some(5), "{height} m over their feet");
        }
        // A slow one still inside somebody hits them.
        assert_eq!(step(shot(Team::Player, 1.0), None, &[], &[enemy(4, 0.2)]).0, Some(4));
    }
}
