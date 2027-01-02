//! A player's own character ahead of a shared world (docs/AI_HUB.md). On a guest's copy the
//! world is the host's, a fraction of a second old; what the player does reaches it later still.
//! So the guest plays its own character on from there by itself ([`Sim::ahead`],
//! [`Sim::ahead_step`]) and the app (`pav_app::coop`) draws it in place of the world's, and
//! takes it afresh whenever the world disagrees with where it was.
//!
//! In Shardfall it is the hero alone, against the world as it stands: it walks, slides along
//! walls, dodges, leaps, swings, spends mana and waits for cooldowns by the same code as in the
//! world. Nothing in the world moves or changes: no hit lands, nothing is picked up, and the
//! copies stay the same to the bit. In a game of the hook, whose rules the engine can't take
//! apart, a copy of the whole small world is played on, the others doing what they last did.

use super::combat::Actor;
use super::{Game, skills};
use crate::character;
use crate::entity::{Entity, EntityId};
use crate::frame::{RenderObject, SimEvent};
use crate::input::InputFrame;
use crate::puppet::PuppetState;
use crate::rig::RigView;
use crate::rng::Rng;
use crate::sim::Sim;

/// A character played on ahead of the world.
pub struct Ahead {
    pub id: EntityId,
    kind: Kind,
}

enum Kind {
    Hero(Box<Hero>),
    World(Box<Sim>),
}

/// Shardfall's hero by itself.
struct Hero {
    entity: Entity,
    actor: Actor,
    potions: u32,
    rng: Rng,
}

impl Ahead {
    fn entity(&self) -> Option<&Entity> {
        match &self.kind {
            Kind::Hero(h) => Some(&h.entity),
            Kind::World(w) => w.state.entities.get(self.id),
        }
    }

    /// Where its feet are.
    pub fn feet(&self) -> glam::Vec3 {
        self.entity().map_or(glam::Vec3::ZERO, |e| e.pos - glam::Vec3::Y * e.character.as_ref().map_or(0.0, |c| c.height()) * 0.5)
    }

    /// The skill it is casting.
    pub fn casting(&self) -> Option<u16> {
        match &self.kind {
            Kind::Hero(h) => h.actor.cast.as_ref().map(|c| c.skill),
            Kind::World(_) => None,
        }
    }

    /// What it rides and carries.
    pub fn holds(&self) -> Vec<EntityId> {
        match &self.kind {
            Kind::Hero(_) => Vec::new(),
            Kind::World(w) => w.holds(self.id),
        }
    }

    pub fn dead(&self) -> bool {
        matches!(&self.kind, Kind::Hero(h) if h.actor.dead)
    }

    /// How it stands now, to draw.
    pub fn pose(&self) -> Pose {
        let Some(e) = self.entity() else { return Pose::default() };
        let c = e.character.as_ref();
        let ride = c.and_then(|c| c.riding).and_then(|v| match &self.kind {
            Kind::World(w) => w.state.entities.get(v).map(|v| (v.id, v.pos, v.rot)),
            Kind::Hero(_) => None,
        });
        let has = match &self.kind {
            Kind::World(w) => {
                w.carried_by(self.id).filter_map(|i| w.state.entities.get(i)).map(|e| (e.id, e.pos, e.rot)).collect()
            }
            Kind::Hero(_) => Vec::new(),
        };
        Pose {
            pos: e.pos,
            feet_offset: c.map_or(0.0, |c| c.height() * 0.5),
            state: c.map(|c| c.anim).unwrap_or_default(),
            rig: c.and_then(|c| c.rig.as_ref()).map(|r| r.view()),
            ride,
            has,
        }
    }
}

/// How a character stands: what is drawn of it that changes from tick to tick.
#[derive(Clone, Debug, Default)]
pub struct Pose {
    pub pos: glam::Vec3,
    pub feet_offset: f32,
    pub state: PuppetState,
    pub rig: Option<RigView>,
    /// The vehicle it drives, and where that is.
    pub ride: Option<(EntityId, glam::Vec3, glam::Quat)>,
    /// What it carries (`Sim::carry`), and where that is.
    pub has: Vec<(EntityId, glam::Vec3, glam::Quat)>,
}

impl Pose {
    /// On the way to `o` (0..1); a jump (a respawn) is not smoothed.
    pub fn toward(&self, o: &Pose, t: f32) -> Pose {
        if self.pos.distance_squared(o.pos) > 4.0 {
            return o.clone();
        }
        Pose {
            pos: self.pos.lerp(o.pos, t),
            feet_offset: self.feet_offset + (o.feet_offset - self.feet_offset) * t,
            state: self.state.lerp(&o.state, t),
            rig: match (&self.rig, &o.rig) {
                (Some(a), Some(b)) => Some(a.lerp(b, t)),
                _ => o.rig.clone(),
            },
            ride: match (self.ride, o.ride) {
                (Some(a), Some(b)) if a.0 == b.0 => Some((b.0, a.1.lerp(b.1, t), a.2.slerp(b.2, t))),
                _ => o.ride,
            },
            has: {
                let was = |id| self.has.iter().find(|h| h.0 == id);
                o.has.iter().map(|b| was(b.0).map_or(*b, |a| (b.0, a.1.lerp(b.1, t), a.2.slerp(b.2, t)))).collect()
            },
        }
    }

    /// The whole of it somewhere else, by so much.
    pub fn moved(mut self, by: glam::Vec3) -> Pose {
        self.pos += by;
        self.ride.iter_mut().chain(&mut self.has).for_each(|o| o.1 += by);
        self
    }

    /// The frame's object `of` standing so.
    pub fn object(&self, of: &RenderObject) -> RenderObject {
        let mut o = of.clone();
        o.pos = self.pos;
        if let Some(p) = &mut o.puppet {
            p.state = self.state;
            p.feet_offset = self.feet_offset;
            p.rig = self.rig.clone();
        }
        o
    }

    /// The vehicle it drives and what it carries standing so, of the frame's objects.
    pub fn things<'a>(&'a self, of: &'a [RenderObject]) -> impl Iterator<Item = RenderObject> + 'a {
        self.ride.iter().chain(&self.has).filter_map(|(id, pos, rot)| {
            let o = of.iter().find(|o| o.id == *id)?;
            Some(RenderObject { pos: *pos, rot: *rot, ..o.clone() })
        })
    }
}

impl Sim {
    /// The character `id` as the world has it, to be played on alone.
    pub fn ahead(&self, id: EntityId) -> Option<Ahead> {
        let Some(g) = self.state.game.as_ref() else {
            self.state.entities.get(id)?.character.as_ref()?;
            return Some(Ahead { id, kind: Kind::World(Box::new(self.apart())) });
        };
        let mut entity = self.state.entities.get(id)?.clone();
        entity.character.as_mut()?.ahead = true;
        let hero = match g.member_of(id) {
            Some(i) => &g.party[i].hero,
            None => &g.hero,
        };
        let hero = Hero { entity, actor: g.actors.get(&id)?.clone(), potions: hero.potions, rng: self.state.rng.clone() };
        Some(Ahead { id, kind: Kind::Hero(Box::new(hero)) })
    }

    /// One tick of it ahead, with `input`. What it does that sounds or shows at once comes out
    /// in `events`.
    pub fn ahead_step(&mut self, a: &mut Ahead, input: &InputFrame, events: &mut Vec<SimEvent>) {
        let dt = self.dt();
        let id = a.id;
        let a = match &mut a.kind {
            Kind::Hero(h) => h,
            Kind::World(w) => {
                let Some(seat) = w.players().iter().find(|p| p.id == id).map(|p| p.seat) else { return };
                let happened = w.step_apart(&[(seat, *input)]);
                let feet = w.feet(id).unwrap_or_default();
                return events.extend(happened.into_iter().filter(|e| e.of_mover(feet)));
            }
        };
        let Some(mut g) = self.state.game.take() else { return };
        if !self.state.entities.map.contains_key(&id) || !g.actors.contains_key(&id) {
            self.state.game = Some(g);
            return;
        }
        // The world's hero steps aside for the one ahead, and back after.
        let swap = |sim: &mut Sim, g: &mut Game, a: &mut Hero| {
            std::mem::swap(sim.state.entities.get_mut(id).unwrap(), &mut a.entity);
            std::mem::swap(g.actors.get_mut(&id).unwrap(), &mut a.actor);
            std::mem::swap(&mut sim.state.rng, &mut a.rng);
            let hero = match g.member_of(id) {
                Some(i) => &mut g.party[i].hero,
                None => &mut g.hero,
            };
            std::mem::swap(&mut hero.potions, &mut a.potions);
        };
        swap(self, &mut g, a);
        let (floaters, effects, shots) = (g.floaters.len(), g.effects.len(), g.shots.len());
        // (A command changes the bag, the tree or the world: that waits for the host.)
        let input = InputFrame { cmd: None, ..*input };
        let mut out = std::collections::BTreeMap::new();
        let mut act = |g: &mut Game, sim: &mut Sim| {
            g.hero_input(sim, id, &input, &mut out, events);
            skills::steer_cast(g, sim, id);
        };
        match g.member_of(id) {
            Some(i) => g.with_member(self, i, &mut act),
            None => act(&mut g, self),
        }
        let walk = out.remove(&id).unwrap_or_default();
        let own = self.state.entities.get(id).and_then(|e| e.character.as_ref()).and_then(|c| c.puppet.clone());
        character::tick(
            &mut self.state,
            id,
            &walk,
            &self.config.movement,
            &self.config.bombs,
            own.as_deref().unwrap_or(&self.config.puppet),
            self.config.gravity,
            dt,
            events,
            &mut Vec::new(),
        );
        let mut finish = |g: &mut Game, sim: &mut Sim| {
            g.clock_actor(id, dt);
            if let Some(a) = g.actors.get_mut(&id) {
                a.mana = (a.mana + a.sheet.mana_regen * dt).min(a.sheet.mana_max);
            }
            skills::advance_unfelt(g, sim, id, dt, events);
        };
        match g.member_of(id) {
            Some(i) => g.with_member(self, i, finish),
            None => finish(&mut g, self),
        }
        g.pose_actor(self, id);
        // What it said over its head or left on the ground was its own.
        g.floaters.truncate(floaters);
        g.effects.truncate(effects);
        g.shots.truncate(shots);
        swap(self, &mut g, a);
        self.state.game = Some(g);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::buttons;
    use glam::{Vec2, Vec3};

    /// Two heroes in one level; the second is the one played ahead.
    fn world() -> (Sim, EntityId) {
        let mut sim = crate::arpg::round::round_sim(7, "wanderer");
        sim.join(1, "kestrel");
        for _ in 0..30 {
            sim.step(&InputFrame::default());
        }
        let id = sim.state.game.as_ref().unwrap().party[0].id.unwrap();
        (sim, id)
    }

    /// A walk with a dodge, a leap and swings in it.
    fn play(k: u32) -> InputFrame {
        let a = k as f32 * 0.05;
        let press = |every: u32, b: u32| if k % every == every - 1 { b } else { 0 };
        let pressed = press(40, buttons::DODGE) | press(55, buttons::SKILL4) | press(23, buttons::PRIMARY);
        InputFrame {
            move_dir: Vec2::new(a.cos(), a.sin()),
            pressed,
            held: pressed,
            aim: Some(Vec3::new(a.sin() * 6.0, 0.0, a.cos() * 6.0)),
            ..Default::default()
        }
    }

    #[test]
    fn a_hero_ahead_goes_where_the_world_takes_it_and_leaves_the_world_alone() {
        let (mut sim, id) = world();
        let casting = |a: &Actor| (a.cast.as_ref().map(|c| (c.skill, c.fired)), a.queued.map(|q| q.0));
        let mut off = Vec::new();
        for start in 0..12 {
            // Fifteen ticks ahead of the world, then the world plays the same.
            let mut ahead = sim.ahead(id).unwrap();
            let before = (sim.state_hash(), sim.world_hash());
            let (mut events, mut does) = (Vec::new(), Vec::new());
            for k in 0..15 {
                sim.ahead_step(&mut ahead, &play(start * 15 + k), &mut events);
                let Kind::Hero(h) = &ahead.kind else { unreachable!() };
                does.push(casting(&h.actor));
            }
            assert_eq!((sim.state_hash(), sim.world_hash()), before, "the world stays as it was");
            assert!(sim.drain_events().iter().all(|e| !matches!(e, SimEvent::Roll { .. })) || start > 0);
            for k in 0..15 {
                sim.steer(1, play(start * 15 + k));
                sim.step(&InputFrame::default());
                let world = casting(&sim.state.game.as_ref().unwrap().actors[&id]);
                assert_eq!(does[k as usize], world, "stretch {start}, tick {k}: it does the same");
            }
            let real = sim.state.entities.get(id).unwrap().pos;
            off.push((ahead.entity().unwrap().pos - real).length());
        }
        // (A leap can meet somebody who will have moved by the time the world is there: then it is
        // taken from the world again.)
        println!("off by {off:.2?} m");
        assert!(off.iter().filter(|m| **m > 0.35).count() <= 1, "{off:?} m off after a quarter of a second");
    }

    #[test]
    fn a_world_that_was_played_ahead_of_is_the_world_that_was_not() {
        let (mut a, id) = world();
        let (mut b, _) = world();
        for k in 0..240 {
            let mut ahead = a.ahead(id).unwrap();
            for j in 0..6 {
                a.ahead_step(&mut ahead, &play(k + j), &mut Vec::new());
            }
            for sim in [&mut a, &mut b] {
                sim.steer(1, play(k));
                sim.step(&play(k + 7));
            }
            assert_eq!(a.world_hash(), b.world_hash(), "tick {k}");
        }
        assert_eq!(a.state_hash(), b.state_hash());
    }
}
