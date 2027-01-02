//! Things somebody carries (`Sim::carry`): a lantern, a parcel, a bell, a lamb. They are where their carrier is, turn with them,
//! and go with them into another place of the game (`Sim::enter_set`), until they are let go of.

use glam::{Quat, Vec3};
use rapier::prelude::{Pose, Vector};
use serde::{Deserialize, Serialize};

use crate::entity::{BodyKind, EntityId};
use crate::history::Act;
use crate::sim::Sim;

/// Who carries a thing, and where they have it: metres from their feet to their right, up and ahead.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Carried {
    pub by: EntityId,
    pub at: Vec3,
}

impl Sim {
    /// `who` has `item` from now on, `at` so many metres to their right, up and ahead of their feet (`Vec3::new(0.0, 0.9,
    /// 0.45)` is before the chest): it goes where they go, also through `enter_set`, until `let_go` or somebody else has it.
    /// Nothing collides with it meanwhile. An item may be a character. (Who is carried by it is put down first.)
    pub fn carry(&mut self, who: EntityId, item: EntityId, at: Vec3) {
        self.note(|| Act::Carry(who, item, at));
        if who == item {
            return;
        }
        // (Two who carried each other would be nowhere.)
        let mut below = who;
        while let Some(by) = self.carrier(below) {
            if by == item {
                self.put_down(below);
                break;
            }
            below = by;
        }
        self.state.carried.insert(item, Carried { by: who, at });
        self.hold_carried();
    }

    /// Who has `item` puts it down on the ground before them. They are returned (None when nobody had it).
    pub fn let_go(&mut self, item: EntityId) -> Option<EntityId> {
        self.note(|| Act::LetGo(item));
        let by = self.carrier(item)?;
        self.put_down(item);
        Some(by)
    }

    /// Who carries this, if anybody does.
    pub fn carrier(&self, item: EntityId) -> Option<EntityId> {
        self.state.carried.get(&item).map(|c| c.by)
    }

    /// What somebody carries.
    pub fn carried_by(&self, who: EntityId) -> impl Iterator<Item = EntityId> + '_ {
        self.state.carried.iter().filter(move |(_, c)| c.by == who).map(|(i, _)| *i)
    }

    /// What somebody rides and carries.
    pub fn holds(&self, who: EntityId) -> Vec<EntityId> {
        let ride = self.state.entities.get(who).and_then(|e| e.character.as_ref()).and_then(|c| c.riding);
        ride.into_iter().chain(self.carried_by(who)).collect()
    }

    /// Everything that is carried is where its carrier is. What they had who are no more lies on the ground.
    pub(crate) fn hold_carried(&mut self) {
        let all: Vec<(EntityId, Carried)> = self.state.carried.iter().map(|(i, c)| (*i, *c)).collect();
        for (item, c) in all {
            match (self.state.entities.get(item).is_some(), self.stance(c.by)) {
                (true, Some((feet, turned))) => {
                    // (Again each time: it wakes up with its place as if nobody had it.)
                    self.solid(item, false);
                    // (Whoever looks along +Z has their right at -X.)
                    self.place_carried(item, feet + turned * Vec3::new(-c.at.x, c.at.y, c.at.z), turned);
                }
                // (Asleep with the place it is in, as who has it is: they go on when it wakes. Who woke up without them, or went
                // on, is nobody's.)
                (false, _) if self.sleeps(item) => {}
                _ => self.put_down(item),
            }
        }
    }

    /// Nobody has it any more: it is on the ground before who had it (at their feet, where a wall is), or below where it was.
    fn put_down(&mut self, item: EntityId) {
        let Some(c) = self.state.carried.remove(&item) else { return };
        let Some(e) = self.state.entities.get(item) else { return };
        // (A thing that falls may lie any way up; what stands has its place at its base.)
        let lift = if e.body_kind == BodyKind::Dynamic { c.at.y.clamp(0.0, 0.6) } else { 0.0 };
        let (at, turned) = match self.stance(c.by) {
            Some((feet, turned)) => {
                let (chest, ahead) = (feet + Vec3::Y * 0.6, turned * Vec3::Z);
                let free = self.raycast(chest, ahead, 1.1, Some(c.by)).map_or(1.1, |h| h.point.distance(chest));
                (chest + ahead * (free - 0.4).clamp(0.0, 0.7), turned)
            }
            None => (e.pos, e.rot),
        };
        let ground = self.raycast(at, Vec3::NEG_Y, 50.0, Some(c.by)).map_or(at.y - 0.6, |h| h.point.y);
        self.place_carried(item, Vec3::new(at.x, ground + lift, at.z), turned);
        self.solid(item, true);
    }

    /// Whether it goes where the players go: somebody of them has it, or has who has it.
    pub(crate) fn goes_along(&self, mut id: EntityId) -> bool {
        while let Some(by) = self.carrier(id) {
            if self.plays(by) {
                return true;
            }
            id = by;
        }
        false
    }

    /// The players go elsewhere: who of them was carried by somebody that stays is let go of.
    pub(crate) fn part_from_carriers(&mut self) {
        for p in self.players() {
            if self.carrier(p.id).is_some_and(|by| !self.plays(by)) && !self.goes_along(p.id) {
                self.put_down(p.id);
            }
        }
    }

    fn sleeps(&self, id: EntityId) -> bool {
        self.state.world.dormant_entities.values().flatten().any(|d| d.entity.id == id)
    }

    /// Where a character stands, and which way they are seen to face.
    fn stance(&self, who: EntityId) -> Option<(Vec3, Quat)> {
        let facing = self.state.entities.get(who)?.character.as_ref()?.anim.facing;
        Some((self.feet(who)?, Quat::from_rotation_y(facing)))
    }

    fn place_carried(&mut self, item: EntityId, pos: Vec3, rot: Quat) {
        let st = &mut self.state;
        let Some(e) = st.entities.get_mut(item) else { return };
        if let Some(ch) = &mut e.character {
            let yaw = rot.to_euler(glam::EulerRot::YXZ).0;
            (ch.vel, ch.impulse, ch.facing, ch.anim.facing) = (Vec3::ZERO, Vec3::ZERO, yaw, yaw);
            e.pos = pos + Vec3::Y * ch.height() * 0.5;
        } else {
            (e.pos, e.rot) = (pos, rot);
        }
        let to = Pose::from_parts(e.pos, e.rot);
        if let Some(b) = e.body.and_then(|b| st.physics.bodies.get_mut(b)) {
            b.set_position(to, true);
            b.set_linvel(Vector::ZERO, true);
            b.set_angvel(Vector::ZERO, true);
        }
    }

    fn solid(&mut self, item: EntityId, on: bool) {
        let st = &mut self.state;
        let body = st.entities.get(item).and_then(|e| e.body);
        if let Some(b) = body.and_then(|b| st.physics.bodies.get_mut(b)).filter(|b| b.is_enabled() != on) {
            b.set_enabled(on);
        }
    }
}
