//! Tricks: what some foes do besides their skills, each asking something else of the player.
//! They are powers (`PowerKind`), so a family, a monster affix, a boss or a genome can have any
//! of them (`powers = [...]` in its data):
//!
//! - **guard**: a shield held up in front. Get behind it, or strike while its bearer swings.
//! - **raise**: calls the fallen back. Fell the caller first, or fight away from the bodies.
//! - **ambush**: waits under the floor, a mound of earth over it. Mind where you walk.
//! - **hoard**: runs off with the gold, and digs in when its time is up. Catch it.
//! - **powder**: a bomb on legs. It hurts everyone: fell it among its friends.

use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use super::combat::*;
use super::data::data;
use super::powers::{Power, PowerKind};
use super::{Game, feet_of, flat, mechanics, skills, yaw_of};
use crate::color::Color;
use crate::entity::{EntityId, Spawn};
use crate::frame::SimEvent;
use crate::fxdef::EmitterDef;
use crate::nav::{FlowField, NavGrid};
use crate::puppet::PuppetDef;
use crate::shape::{Look, Shape, Visual};
use crate::sim::Sim;

/// How far a caller reaches, and how long the fallen can be called (s).
const CALL: f32 = 13.0;
const LIE: f32 = 9.0;
/// How many a call raises, and seconds it takes them (or what was under the floor) to stand.
const CALLED: usize = 3;
pub const RISE: f32 = 0.9;
const BURST_OUT: f32 = 0.5;
/// How fast a guard turns (radians a second): slower than a hero gets round it.
const GUARD_TURN: f32 = 2.3;
/// A bomb's fuse once it is down (s).
const FUSE: f32 = 0.5;

/// A monster that fell where a caller can reach it: as it was, and the light over it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Fallen {
    actor: Box<Actor>,
    puppet: Arc<PuppetDef>,
    feet: Vec3,
    t: f32,
    mark: EntityId,
}

/// A bomb about to go off: where, when, how wide, and whose it is.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Charge {
    at: Vec3,
    t: f32,
    radius: f32,
    /// The share of a hero's life it takes (of a monster's, five times that).
    hero: f32,
    by: Option<EntityId>,
}

/// An actor's state for its tricks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tricks {
    /// Under the floor: the mound over it. Nobody sees it or hits it there.
    pub under: Option<EntityId>,
    /// Seconds until it stands. It does nothing before.
    pub rise: f32,
    /// Called back from the dead: it leaves nothing, and stays down the next time.
    pub raised: bool,
    /// Its clock: a caller's since the last call, a runner's since it ran.
    pub t: f32,
    /// Piles of gold a runner has dropped.
    pub dropped: u32,
    /// Seconds until a guard says "Blocked" again.
    pub said: f32,
}

impl Tricks {
    /// Neither under the floor nor still getting up.
    pub fn stands(&self) -> bool {
        self.under.is_none() && self.rise <= 0.0
    }
}

fn wrap(a: f32) -> f32 {
    (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

fn glow(shape: Shape, color: &str, emissive: f32) -> Visual {
    let mut v = Visual::new(shape, Color::hex(color));
    v.look = Look::Unlit;
    v.emissive = emissive;
    v
}

fn burst(pos: Vec3, radius: f32, color: [f32; 3]) -> Effect {
    Effect {
        kind: EffectKind::Burst,
        pos,
        radius,
        t: 0.0,
        dur: 0.3,
        color,
        team: Team::Neutral,
        dmg: None,
        dir: Vec3::Z,
        angle: 0.0,
    }
}

// ---------------------------------------------------------------------------------- the guard

/// The share of a blow from `from` that gets past `a`'s shield (1 = all of it): less from the
/// front, unless it swings, is frozen, or the blow comes down on top of it.
pub(crate) fn past_guard(a: &Actor, facing: f32, feet: Vec3, from: Vec3) -> f32 {
    let Some(p) = a.power(PowerKind::Guard).filter(|_| a.cast.is_none() && !a.frozen()) else { return 1.0 };
    let to = flat(from - feet);
    if to.length() < 0.25 || wrap(yaw_of(to) - facing).abs() > p.b.to_radians() * 0.5 {
        return 1.0;
    }
    (1.0 - p.a / 100.0).clamp(0.0, 1.0)
}

/// Where a guard looks this tick: round toward its foe, no faster than a shield lets it.
pub(crate) fn guard_face(a: &Actor, facing: f32, to: Vec3, dt: f32) -> Option<f32> {
    let on = a.has_power(PowerKind::Guard) && !a.dead && !a.frozen() && a.brain.as_ref().is_some_and(|b| b.aggro);
    (on && flat(to).length() > 0.1).then(|| facing + wrap(yaw_of(to) - facing).clamp(-GUARD_TURN * dt, GUARD_TURN * dt))
}

// ---------------------------------------------------------------------------- under the floor

/// Puts a monster under the floor, with a mound over it.
pub(crate) fn bury(sim: &mut Sim, a: &mut Actor, id: EntityId, feet: Vec3) {
    // (The cap of a ball deep in the ground: `r` wide and `high`.)
    let (r, high) = (a.radius * 1.5, 0.2);
    let ball = (r * r + high * high) / (2.0 * high);
    let mut v = Visual::new(Shape::Sphere { radius: ball }, Color::hex("#5a4632"));
    v.look = Look::Lit;
    v.particles = Some(Box::new(EmitterDef {
        preset: "dust".into(),
        color: "#8a7356".into(),
        rate: 1.6,
        size: 0.5,
        area: Vec3::new(r * 0.5, 0.05, r * 0.5),
        offset: Vec3::Y * ball,
        ..Default::default()
    }));
    a.tricks.under = Some(sim.spawn(Spawn::new("~mound", Vec3::new(feet.x, high - ball, feet.z)).visual(v)));
    lie(sim, id, true);
}

/// Under the floor nobody bumps into it, and it isn't drawn.
fn lie(sim: &mut Sim, id: EntityId, under: bool) {
    let body = sim.state.entities.get(id).and_then(|e| e.body);
    if let Some(ch) = sim.state.entities.get_mut(id).and_then(|e| e.character.as_mut()) {
        ch.dormant = under;
    }
    let ph = &mut sim.state.physics;
    for c in body.and_then(|h| ph.bodies.get(h)).map(|b| b.colliders().to_vec()).unwrap_or_default() {
        if let Some(col) = ph.colliders.get_mut(c) {
            col.set_sensor(under);
        }
    }
}

/// Out of the floor: the ground bursts a moment later, and hurts whoever stands on it.
fn surface(g: &mut Game, sim: &mut Sim, id: EntityId, events: &mut Vec<SimEvent>) {
    let Some((feet, _)) = feet_of(sim, id) else { return };
    let Some(a) = g.actors.get_mut(&id) else { return };
    let Some(mound) = a.tricks.under.take() else { return };
    a.tricks.rise = BURST_OUT;
    let radius = a.radius * 3.4;
    if let Some(b) = a.brain.as_mut() {
        b.aggro = true;
    }
    sim.despawn(mound);
    lie(sim, id, false);
    let d = data();
    let skill = d.skill(d.skill_id("burst_out").unwrap_or(0)).clone();
    let dmg = skills::roll_damage(g, sim, id, &skill, 1.0);
    g.effects.push(Effect {
        kind: EffectKind::Delayed,
        pos: feet,
        radius,
        t: 0.0,
        dur: BURST_OUT,
        color: skill.rgb(),
        team: Team::Monster,
        dmg: Some(dmg),
        dir: Vec3::Z,
        angle: 360.0,
    });
    events.push(SimEvent::Break { pos: feet + Vec3::Y * 0.2 });
}

// ------------------------------------------------------------------------------- the caller

/// A monster falls: where a caller can reach it, it is kept as it was.
pub(crate) fn fell(g: &mut Game, sim: &mut Sim, id: EntityId, feet: Vec3) {
    let Some(a) = g.actors.get(&id) else { return };
    let plain = a.rarity <= Rarity::Magic && a.boss.is_none() && !a.immovable && !a.tricks.raised && a.brain.is_some();
    let own = [PowerKind::Raise, PowerKind::Hoard, PowerKind::Powder].iter().any(|k| a.has_power(*k));
    let heard = callers(g, sim).iter().any(|(_, at)| flat(*at - feet).length() < CALL);
    if !plain || own || !heard || g.fallen.len() >= 12 {
        return;
    }
    let Some(puppet) = sim.state.entities.get(id).and_then(|e| e.character.as_ref()).and_then(|c| c.puppet.clone()) else {
        return;
    };
    let mut actor = Box::new(a.clone());
    actor.ailments = Ailments::default();
    actor.buffs.clear();
    actor.cooldowns.clear();
    let mut v = glow(Shape::Sphere { radius: 0.05 }, "#8dffa0", 1.5);
    v.particles = Some(Box::new(EmitterDef {
        preset: "magic".into(),
        color: "#7dff8a".into(),
        rate: 14.0,
        area: Vec3::new(0.35, 0.05, 0.35),
        ..Default::default()
    }));
    let mark = sim.spawn(Spawn::new("~fallen", feet + Vec3::Y * 0.25).visual(v));
    g.fallen.push(Fallen { actor, puppet, feet, t: 0.0, mark });
}

/// The living callers, and where they stand.
fn callers(g: &Game, sim: &Sim) -> Vec<(EntityId, Vec3)> {
    let on = g.actors.iter().filter(|(_, a)| !a.dead && a.tricks.stands() && a.has_power(PowerKind::Raise));
    on.filter_map(|(id, _)| Some((*id, feet_of(sim, *id)?.0))).collect()
}

/// A call has gone out: the nearest of the fallen get up, for a share of their life.
pub(crate) fn raise(g: &mut Game, sim: &mut Sim, by: EntityId, events: &mut Vec<SimEvent>) {
    let Some((at, _)) = feet_of(sim, by) else { return };
    let Some((p, pack)) = g.actors.get(&by).and_then(|a| Some((a.power(PowerKind::Raise)?, a.pack))) else { return };
    let mut near: Vec<usize> = (0..g.fallen.len()).filter(|i| flat(g.fallen[*i].feet - at).length() < CALL).collect();
    near.sort_by(|a, b| flat(g.fallen[*a].feet - at).length().total_cmp(&flat(g.fallen[*b].feet - at).length()));
    near.truncate(CALLED);
    near.sort_unstable();
    for i in near.into_iter().rev() {
        let f = g.fallen.remove(i);
        sim.despawn(f.mark);
        let facing = yaw_of(flat(at - f.feet));
        let id = sim.spawn_npc(&f.actor.name, f.feet, facing, (*f.puppet).clone(), None, None);
        let mut a = *f.actor;
        (a.dead, a.death_t, a.cast, a.queued, a.last_hit, a.xp) = (false, 0.0, None, None, None, 0.0);
        a.life = a.sheet.life_max * (p.a / 100.0).clamp(0.05, 1.0);
        a.pack = pack;
        a.tricks = Tricks { raised: true, rise: RISE, ..Default::default() };
        if let Some(b) = a.brain.as_mut() {
            b.aggro = true;
        }
        g.actors.insert(id, a);
        g.effects.push(burst(f.feet + Vec3::Y * 0.6, 1.6, [0.45, 1.0, 0.55]));
        events.push(SimEvent::Spell { pos: f.feet, element: 4 });
    }
}

// ------------------------------------------------------------------------------- the runner

/// Where a runner runs: of the ways open to it, the one that ends farthest (on foot) from who is
/// after it. It keeps to its way when two are as good.
pub(crate) fn way_out(feet: Vec3, was: Vec2, field: &FlowField, grid: &NavGrid) -> Option<Vec2> {
    let score = |k: usize| {
        let way = Vec2::from_angle(k as f32 * std::f32::consts::TAU / 16.0);
        let ahead = |m: f32| feet + Vec3::new(way.x, 0.0, way.y) * m;
        if !grid.walkable(ahead(0.9)) {
            return None;
        }
        // (As far as the way goes before a wall.)
        let end = [4.5, 3.0, 1.8, 0.9].into_iter().map(ahead).find(|p| grid.walkable(*p) && grid.clear(feet, *p))?;
        let far = field.distance(grid, end).unwrap_or(40.0);
        Some((far + way.dot(was) * 0.8, way))
    };
    (0..16).filter_map(score).max_by(|a, b| a.0.total_cmp(&b.0)).map(|s| s.1)
}

// ---------------------------------------------------------------------------------- the bomb

/// A bomb has fallen: it goes off a moment later.
pub(crate) fn light(g: &mut Game, feet: Vec3, p: Power, by: Option<EntityId>) {
    let radius = p.b.max(1.0);
    g.charges.push(Charge { at: feet, t: FUSE, radius, hero: p.a / 100.0, by });
    // The warning on the ground.
    g.effects.push(Effect {
        kind: EffectKind::Delayed,
        pos: feet,
        radius,
        t: 0.0,
        dur: FUSE,
        color: [1.0, 0.5, 0.15],
        team: Team::Neutral,
        dmg: None,
        dir: Vec3::Z,
        angle: 360.0,
    });
}

// ------------------------------------------------------------------------------- every tick

impl Game {
    /// The first time the hero meets a family with something to say, it is said. (A trial's goal
    /// says enough, and its clock is running.)
    fn introduce(&mut self, sim: &Sim) {
        let Some((me, _)) = self.hero_id.and_then(|h| feet_of(sim, h)).filter(|_| self.words.is_empty()) else { return };
        if self.trial.is_some() || self.hero_actor().is_none_or(|a| a.dead) {
            return;
        }
        let d = data();
        let new = self.actors.iter().find_map(|(id, a)| {
            let here = !a.dead && a.tricks.under.is_none() && a.brain.as_ref().is_some_and(|b| b.aggro);
            let f = d.family(&a.family).filter(|f| here && !f.hint.is_empty() && !self.hero.met.contains(&f.key))?;
            (flat(feet_of(sim, *id)?.0 - me).length() < 12.0).then_some(f)
        });
        if let Some(f) = new {
            self.hero.met.insert(f.key.clone());
            self.tell(super::lines::family_hint(f), 4.0);
        }
    }

    /// The tricks' clocks: what lies under the floor and who comes near it, callers, runners, bombs.
    pub(crate) fn tick_tricks(&mut self, sim: &mut Sim, dt: f32, events: &mut Vec<SimEvent>) {
        let heroes: Vec<Vec3> = self.living_heroes(sim).into_iter().map(|h| h.1).collect();
        let mut tricky = Vec::new();
        for (id, a) in self.actors.iter_mut() {
            a.tricks.rise = (a.tricks.rise - dt).max(0.0);
            a.tricks.said = (a.tricks.said - dt).max(0.0);
            if !a.dead && a.brain.is_some() && !a.powers.is_empty() {
                tricky.push(*id);
            }
        }
        for id in tricky {
            let Some((feet, _)) = feet_of(sim, id) else { continue };
            let a = self.actors.get_mut(&id).unwrap();
            let aggro = a.brain.as_ref().is_some_and(|b| b.aggro);
            if a.tricks.under.is_some() {
                let range = a.power(PowerKind::Ambush).map_or(5.0, |p| p.a);
                if heroes.iter().any(|h| flat(*h - feet).length() < range) {
                    surface(self, sim, id, events);
                }
                continue;
            }
            if !aggro || !a.tricks.stands() {
                continue;
            }
            if let Some(p) = a.power(PowerKind::Raise) {
                a.tricks.t += dt;
                if a.tricks.t >= p.b.max(1.0) && a.cast.is_none() && !a.frozen() {
                    let near = self.fallen.iter().filter(|f| f.t > 0.7 && flat(f.feet - feet).length() < CALL).map(|f| f.feet);
                    let near = near.min_by(|a, b| flat(*a - feet).length().total_cmp(&flat(*b - feet).length()));
                    let call = data().skill_id("raise_dead");
                    if let (Some(at), Some(call)) = (near, call)
                        && skills::try_cast(self, sim, id, call, at)
                    {
                        self.actors.get_mut(&id).unwrap().tricks.t = 0.0;
                    }
                }
            } else if let Some(p) = a.power(PowerKind::Hoard) {
                let first = a.tricks.t == 0.0;
                a.tricks.t += dt;
                let (life, name) = (a.life, a.family.clone());
                // Gold falls off it as it is hurt.
                let hurt = ((1.0 - life / a.sheet.life_max.max(1.0)) * p.a) as u32;
                let drops = hurt.saturating_sub(a.tricks.dropped);
                a.tricks.dropped += drops;
                let (t, level) = (a.tricks.t, a.level);
                if drops > 0 {
                    self.drop_gold(sim, feet, level, 2.0 * drops as f32, drops as u64);
                }
                if first {
                    // (Who knows it is told that one is about.)
                    if self.hero.met.contains(&name) && self.trial.is_none() {
                        self.say(crate::t!("foe.hoard"), 2.5);
                    }
                    events.push(SimEvent::sound("foe.runner", feet));
                }
                if t >= p.b.max(1.0) {
                    self.actors.remove(&id);
                    sim.despawn(id);
                    self.effects.push(burst(feet + Vec3::Y * 0.3, 1.8, [0.75, 0.62, 0.42]));
                    self.say(crate::t!("foe.hoard.gone"), 2.5);
                    events.push(SimEvent::Break { pos: feet + Vec3::Y * 0.2 });
                }
            }
        }
        // The fallen: what nobody is there to call stays down.
        let near = callers(self, sim);
        let mut gone = Vec::new();
        self.fallen.retain_mut(|f| {
            f.t += dt;
            let keep = f.t < LIE && near.iter().any(|(_, at)| flat(*at - f.feet).length() < CALL);
            if !keep {
                gone.push(f.mark);
            }
            keep
        });
        for mark in gone {
            sim.despawn(mark);
        }
        // Something new to a player says what it asks of them.
        self.introduce(sim);
        for i in 0..self.party.len() {
            self.with_member(sim, i, |g, sim| g.introduce(sim));
        }
        // Bombs.
        self.charges.iter_mut().for_each(|c| c.t -= dt);
        while let Some(i) = self.charges.iter().position(|c| c.t <= 0.0) {
            let c = self.charges.remove(i);
            mechanics::blast(self, sim, None, c.at, c.radius, c.by, [c.hero, (c.hero * 5.0).min(0.9)], events);
        }
    }
}
