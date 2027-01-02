//! Things somebody carries (`Sim::carry`): a lantern, a parcel, a bell. They are where their carrier is, turn with them, and
//! go with them into another place of the game (`Sim::enter_set`), until they are let go of.

use glam::{Quat, Vec3};
use rapier::prelude::{Pose, Vector};
use serde::{Deserialize, Serialize};

use crate::entity::EntityId;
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
    /// Nothing collides with it meanwhile.
    pub fn carry(&mut self, who: EntityId, item: EntityId, at: Vec3) {
        self.note(|| Act::Carry(who, item, at));
        self.state.carried.insert(item, Carried { by: who, at });
        self.solid(item, false);
        self.hold_carried();
    }

    /// Who has `item` puts it down on the ground before them. They are returned (None when nobody had it).
    pub fn let_go(&mut self, item: EntityId) -> Option<EntityId> {
        self.note(|| Act::LetGo(item));
        let c = self.state.carried.remove(&item)?;
        if let Some((feet, turned)) = self.stance(c.by) {
            let ahead = turned * Vec3::Z * 0.7;
            // (A thing with a body stands on its own; a model's place is its base.)
            let lift = self.state.entities.get(item).filter(|e| e.body.is_some()).map_or(0.0, |_| c.at.y.min(0.6));
            self.place_carried(item, feet + ahead + Vec3::Y * lift, turned);
        }
        self.solid(item, true);
        Some(c.by)
    }

    /// Who carries this, if anybody does.
    pub fn carrier(&self, item: EntityId) -> Option<EntityId> {
        self.state.carried.get(&item).map(|c| c.by)
    }

    /// Everything that is carried is where its carrier is. (What is gone, or whose carrier is, is nobody's.)
    pub(crate) fn hold_carried(&mut self) {
        let all: Vec<(EntityId, Carried)> = self.state.carried.iter().map(|(i, c)| (*i, *c)).collect();
        for (item, c) in all {
            let there = self.state.entities.get(item).is_some();
            let Some((feet, turned)) = self.stance(c.by).filter(|_| there) else {
                self.state.carried.remove(&item);
                self.solid(item, true);
                continue;
            };
            // (Whoever looks along +Z has their right at -X.)
            let at = turned * Vec3::new(-c.at.x, c.at.y, c.at.z);
            self.place_carried(item, feet + at, turned);
        }
    }

    /// Where a character stands, and which way they face.
    fn stance(&self, who: EntityId) -> Option<(Vec3, Quat)> {
        let facing = self.state.entities.get(who)?.character.as_ref()?.facing;
        Some((self.feet(who)?, Quat::from_rotation_y(facing)))
    }

    fn place_carried(&mut self, item: EntityId, pos: Vec3, rot: Quat) {
        let st = &mut self.state;
        let Some(e) = st.entities.get_mut(item) else { return };
        (e.pos, e.rot) = (pos, rot);
        if let Some(b) = e.body.and_then(|b| st.physics.bodies.get_mut(b)) {
            b.set_position(Pose::from_parts(pos, rot), true);
            b.set_linvel(Vector::ZERO, true);
            b.set_angvel(Vector::ZERO, true);
        }
    }

    fn solid(&mut self, item: EntityId, on: bool) {
        let st = &mut self.state;
        let body = st.entities.get(item).and_then(|e| e.body);
        if let Some(b) = body.and_then(|b| st.physics.bodies.get_mut(b)) {
            b.set_enabled(on);
        }
    }
}
