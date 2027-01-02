//! The level mechanics at work. Each one is a handful of pieces (`Feature`s) placed by the
//! level builder and a rule run every tick: shrines hand out boons, kegs blow up (and set each
//! other off), spike plates fire on a beat, rift gates fold the map, windways carry everyone,
//! totems ward monsters, lava burns, ice slides (and shatters frozen monsters), floors crumble
//! (whoever falls is gone), wells light the dark, cursed chests call their keepers, and time
//! bubbles slow monsters to a crawl. Monsters obey the same rules as the hero, which is what
//! makes the mechanics worth exploiting.

use std::collections::BTreeMap;

use glam::{Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};

use super::combat::{Buff, BuffKind, Damage, Effect, EffectKind, Rarity, Team};
use super::levelgen::{Layout, Rect, RoomRole};
use super::stats::{Mods, Stat};
use super::world::{LevelPlan, Mechanic, Mood, PackInfo};
use super::{Game, Place, SpotKind, TeleShape, Telegraph, feet_of, flat};
use crate::color::Color;
use crate::entity::{EntityId, Spawn};
use crate::frame::SimEvent;
use crate::fxdef::{EmitterDef, LightDef};
use crate::rng::Rng;
use crate::shape::{Look, Shape, Visual};
use crate::sim::Sim;

/// What a shrine grants (for 15 s; walking through the same kind again adds time).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Boon {
    Might,
    Fury,
    Swiftness,
    Warding,
    Fortune,
    Clarity,
}

impl Boon {
    pub const ALL: [Boon; 6] = [Boon::Might, Boon::Fury, Boon::Swiftness, Boon::Warding, Boon::Fortune, Boon::Clarity];
    pub fn name(self) -> &'static str {
        match self {
            Boon::Might => "Might",
            Boon::Fury => "Fury",
            Boon::Swiftness => "Swiftness",
            Boon::Warding => "Warding",
            Boon::Fortune => "Fortune",
            Boon::Clarity => "Clarity",
        }
    }
    pub fn color(self) -> &'static str {
        match self {
            Boon::Might => "#ff5a3a",
            Boon::Fury => "#ffa42a",
            Boon::Swiftness => "#6aff9a",
            Boon::Warding => "#6ab8ff",
            Boon::Fortune => "#ffe25a",
            Boon::Clarity => "#c07aff",
        }
    }
    pub fn mods(self) -> Mods {
        let m = Mods::default();
        match self {
            Boon::Might => m.with(Stat::DamageMore, 50.0),
            Boon::Fury => m.with(Stat::AttackSpeed, 35.0).with(Stat::CastSpeed, 35.0),
            Boon::Swiftness => m.with(Stat::MoveSpeed, 35.0).with(Stat::DodgeRecovery, 60.0),
            Boon::Warding => m.with(Stat::DamageTaken, 40.0).with(Stat::LifeLeech, 3.0),
            Boon::Fortune => m.with(Stat::ItemRarity, 120.0).with(Stat::GoldFind, 120.0),
            Boon::Clarity => m.with(Stat::CooldownRecovery, 60.0).with(Stat::ManaCost, 60.0),
        }
    }
    pub fn text(self) -> &'static str {
        match self {
            Boon::Might => "50% more damage",
            Boon::Fury => "35% faster attacks and casts",
            Boon::Swiftness => "35% faster, quicker dodges",
            Boon::Warding => "40% less damage taken, life leech",
            Boon::Fortune => "far better loot",
            Boon::Clarity => "60% faster cooldowns, cheaper skills",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChestState {
    Closed,
    Waves,
    Open,
}

/// One piece of a mechanic.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum FeatureKind {
    Shrine {
        boon: Boon,
        used: bool,
    },
    /// The keg's actor is the feature's entity; `fuse` > 0 counts down to a chain blast.
    Keg {
        fuse: f32,
    },
    Spikes {
        half: f32,
        period: f32,
        phase: f32,
        up: bool,
        spikes: Vec<EntityId>,
    },
    /// `to`: the partner gate (feature index).
    Gate {
        to: usize,
    },
    Wind {
        min: Vec2,
        max: Vec2,
        dir: Vec3,
        chevrons: Vec<EntityId>,
    },
    /// A monster-team actor (the feature's entity) warding monsters around it.
    Totem,
    Lava {
        radius: f32,
        tick: f32,
    },
    Ice {
        min: Vec2,
        max: Vec2,
    },
    Crumble {
        min: Vec2,
        max: Vec2,
    },
    Well {
        lit: bool,
    },
    Chest {
        state: ChestState,
        wave: u32,
        keepers: Vec<EntityId>,
        spot: usize,
        t: f32,
    },
    Bubble {
        radius: f32,
        hands: Vec<EntityId>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Feature {
    pub kind: FeatureKind,
    pub pos: Vec3,
    pub room: usize,
    /// The main entity (visual or actor) and extra decoration that goes with it.
    pub entity: Option<EntityId>,
    pub deco: Vec<EntityId>,
}

/// A level in progress.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LevelState {
    pub depth: u32,
    pub label: String,
    pub name: String,
    pub about: String,
    pub endless: bool,
    pub mechanics: Vec<Mechanic>,
    pub mood: Mood,
    pub accent: String,
    pub monster_level: u32,
    pub pack: PackInfo,
    pub seed: u64,
    pub layout: Layout,
    pub features: Vec<Feature>,
    /// Rooms the hero has been in (the map's fog).
    pub seen: Vec<bool>,
    pub boss: Option<EntityId>,
    pub boss_name: String,
    pub has_boss: bool,
    pub exit_open: bool,
    pub exit_spot: usize,
    pub seal: Option<EntityId>,
    /// Firm ground to begin with, and the last that each hero stood on (falls put you back there).
    pub safe: Vec3,
    #[serde(default)]
    pub footing: BTreeMap<EntityId, Vec3>,
    /// Before the guardian's door, once somebody has been through it: who falls gets up there, not at the
    /// start of a level that is empty by then.
    #[serde(default)]
    pub threshold: Option<Vec3>,
    /// Somebody has stepped away from the portal they came by.
    #[serde(default)]
    pub set_out: bool,
    /// The light each hero carries where it is dark.
    #[serde(default)]
    pub lanterns: BTreeMap<EntityId, EntityId>,
    /// Who a rift gate has just folded, and for how long none takes them again.
    #[serde(default)]
    pub folded: BTreeMap<EntityId, f32>,
    pub time: f32,
    /// When a room was last found.
    pub seen_at: f32,
    /// When the first blow fell.
    #[serde(default)]
    pub fought_at: Option<f32>,
    pub pulse: f32,
    /// Where one can walk (built on first use from the level's blocks), and the way to the
    /// hero from everywhere near them (rebuilt when the hero moves to another cell).
    #[serde(skip)]
    pub nav: Option<std::sync::Arc<crate::nav::NavGrid>>,
    #[serde(skip)]
    pub flow: Option<std::sync::Arc<crate::nav::FlowField>>,
    /// More heroes (a party): the ways to the others, most recent first.
    #[serde(skip)]
    pub flows: Vec<std::sync::Arc<crate::nav::FlowField>>,
}

/// A saved level is taken up: its walking grid follows from the level and isn't saved, and whoever plans by
/// it in the next tick (a bot, a tool) would find none.
pub(crate) fn take_up(sim: &mut Sim) {
    let Some(mut game) = sim.state.game.take() else { return };
    let g = &mut *game;
    if let Some(lv) = g.level.as_mut() {
        lv.nav_grid(sim, &g.actors);
    }
    sim.state.game = Some(game);
}

impl LevelState {
    pub fn new(plan: &LevelPlan, layout: Layout, seed: u64, exit_spot: usize) -> Self {
        let n = layout.rooms.len();
        Self {
            depth: plan.depth,
            label: plan.label(),
            name: super::lines::plan_name(plan),
            about: super::lines::plan_about(plan),
            endless: plan.endless,
            mechanics: plan.mechanics.clone(),
            mood: plan.mood(),
            accent: plan.theme.accent.clone(),
            monster_level: plan.monster_level,
            pack: PackInfo::of(plan),
            seed,
            layout,
            features: Vec::new(),
            seen: vec![false; n],
            boss: None,
            boss_name: String::new(),
            has_boss: plan.boss.is_some(),
            exit_open: true,
            exit_spot,
            seal: None,
            safe: Vec3::ZERO,
            footing: BTreeMap::new(),
            threshold: None,
            set_out: false,
            lanterns: BTreeMap::new(),
            folded: BTreeMap::new(),
            time: 0.0,
            seen_at: 0.0,
            fought_at: None,
            pulse: 0.0,
            nav: None,
            flow: None,
            flows: Vec::new(),
        }
    }

    /// The far end of the hall that leads to the exit's room: out of its guardian's sight.
    fn before_the_guardian(&self) -> Option<Vec3> {
        let l = &self.layout;
        let before = *l.path.get(l.path.len().checked_sub(2)?)?;
        let hall = l.corridors.iter().find(|c| c.rooms == (before, l.exit) || c.rooms == (l.exit, before))?;
        let inner = hall.rect.shrink(1.0);
        let from = l.rooms[before].rect.center();
        let at = from.clamp(inner.min.min(inner.max), inner.max.max(inner.min));
        Some(Vec3::new(at.x, self.safe.y, at.y))
    }

    /// The level's navigation grid (built once from its blocks and props).
    pub fn nav_grid(
        &mut self,
        sim: &Sim,
        actors: &std::collections::BTreeMap<EntityId, super::combat::Actor>,
    ) -> std::sync::Arc<crate::nav::NavGrid> {
        if let Some(n) = &self.nav {
            return n.clone();
        }
        let b = self.layout.bounds();
        let grid = crate::nav::NavGrid::build(sim, b.min - Vec2::splat(3.0), b.max + Vec2::splat(3.0), 0.5, 0.45, &|id| {
            actors.contains_key(&id)
        });
        let grid = std::sync::Arc::new(grid);
        self.nav = Some(grid.clone());
        grid
    }

    /// The way to the hero from everywhere within 40 m (cached per hero cell).
    pub fn hero_flow(
        &mut self,
        sim: &Sim,
        actors: &std::collections::BTreeMap<EntityId, super::combat::Actor>,
        hero: Vec3,
    ) -> Option<std::sync::Arc<crate::nav::FlowField>> {
        let grid = self.nav_grid(sim, actors);
        let cell = grid.nearest_open(hero)?;
        if let Some(f) = self.flow.as_ref().filter(|f| f.goal == cell) {
            return Some(f.clone());
        }
        if let Some(k) = self.flows.iter().position(|f| f.goal == cell) {
            // Another hero's: the one asked for last is kept first.
            let f = self.flows.remove(k);
            if let Some(old) = self.flow.replace(f.clone()) {
                self.flows.insert(0, old);
            }
            return Some(f);
        }
        let f = std::sync::Arc::new(grid.flow(hero, 40.0)?);
        if let Some(old) = self.flow.replace(f.clone()) {
            self.flows.insert(0, old);
            self.flows.truncate(4);
        }
        Some(f)
    }

    fn inside(min: Vec2, max: Vec2, p: Vec3) -> bool {
        p.x >= min.x && p.x <= max.x && p.z >= min.y && p.z <= max.y
    }

    /// Standing on ice?
    pub fn on_ice(&self, p: Vec3) -> bool {
        p.y > -0.4 && self.features.iter().any(|f| matches!(f.kind, FeatureKind::Ice { min, max } if Self::inside(min, max, p)))
    }

    pub fn on_crumble(&self, p: Vec3) -> bool {
        self.features.iter().any(|f| matches!(f.kind, FeatureKind::Crumble { min, max } if Self::inside(min, max, p)))
    }

    /// Whether a windway blows here.
    pub fn in_wind(&self, p: Vec3) -> bool {
        self.features.iter().any(|f| matches!(f.kind, FeatureKind::Wind { min, max, .. } if Self::inside(min, max, p)))
    }

    /// The room a point is in (rooms only, not corridors).
    pub fn room_at(&self, p: Vec3) -> Option<usize> {
        let q = Vec2::new(p.x, p.z);
        self.layout.rooms.iter().position(|r| r.rect.shrink(-0.5).contains(q))
    }
}

/// Damage of one element for a level hazard.
fn hazard(element: usize, amount: f32, source: Option<EntityId>, knockback: f32) -> Damage {
    let mut a = [0.0; 5];
    a[element] = amount;
    Damage {
        amount: a,
        crit: false,
        ailment: [0.0; 5],
        ailment_mult: 1.0,
        knockback,
        source,
        skill: 0,
        attack: false,
        melee: false,
    }
}

/// How hard a hazard hits a monster: a share of its life, less for the strong.
fn monster_share(r: Rarity) -> f32 {
    match r {
        Rarity::Normal => 1.0,
        Rarity::Magic => 0.8,
        Rarity::Rare => 0.45,
        Rarity::Unique => 0.1,
    }
}

/// Adds a timed buff, or tops up the one already there (no recompute needed then).
fn give_buff(g: &mut Game, sim: &mut Sim, id: EntityId, name: &str, kind: BuffKind, time: f32, mods: Mods, cap: f32) {
    let Some(a) = g.actors.get_mut(&id) else { return };
    if let Some(b) = a.buffs.iter_mut().find(|b| b.name == name) {
        b.time = (b.time.max(0.0) + if cap > time { time } else { 0.0 }).clamp(time, cap.max(time));
        return;
    }
    a.buffs.push(Buff { kind, name: name.to_string(), time, mods });
    g.refresh_actor(sim, id);
}

/// Who a boon that `taker` found is for: the whole party, or them alone in a game against each other.
fn shared_by(g: &Game, sim: &Sim, taker: EntityId) -> Vec<EntityId> {
    if sim.state.players.versus { vec![taker] } else { g.hero_ids() }
}

/// Who a hazard's kill counts for: the living hero nearest to it.
fn credit(heroes: &[(EntityId, Vec3)], at: Vec3) -> Option<EntityId> {
    let d = |h: &(EntityId, Vec3)| flat(h.1 - at).length();
    heroes.iter().min_by(|a, b| d(a).total_cmp(&d(b))).map(|h| h.0)
}

fn set_pos(sim: &mut Sim, id: EntityId, p: Vec3, rot: Option<Quat>) {
    if let Some(e) = sim.state.entities.get_mut(id) {
        e.pos = p;
        if let Some(r) = rot {
            e.rot = r;
        }
    }
}

/// Every tick in a level.
pub(crate) fn update_level(g: &mut Game, sim: &mut Sim, dt: f32, events: &mut Vec<SimEvent>) {
    let Some(mut lv) = g.level.take() else { return };
    lv.time += dt;
    lv.pulse += dt;
    // Every living hero, one or a party's: what is in a level is there for each of them.
    let heroes: Vec<(EntityId, Vec3)> = g.living_heroes(sim).into_iter().map(|(h, f, _)| (h, f)).collect();
    for (_, hf) in &heroes {
        if let Some(r) = lv.room_at(*hf) {
            if !std::mem::replace(&mut lv.seen[r], true) {
                lv.seen_at = lv.time;
            }
        }
    }
    falls(g, sim, &mut lv, &heroes, events);
    for (h, hf) in &heroes {
        let grounded = sim.state.entities.get(*h).and_then(|e| e.character.as_ref()).is_some_and(|c| c.grounded);
        if grounded && hf.y > -0.15 && !lv.on_crumble(*hf) {
            lv.footing.insert(*h, *hf + Vec3::Y * 0.05);
        }
    }
    lv.folded.values_mut().for_each(|t| *t -= dt);
    lv.folded.retain(|_, t| *t > 0.0);
    for (_, light) in lv.lanterns.extract_if(.., |h, _| !g.actors.contains_key(h)) {
        sim.despawn(light);
    }
    if lv.mechanics.contains(&Mechanic::FrozenLake) {
        let ids: Vec<EntityId> = g.actors.keys().copied().collect();
        for id in ids {
            let Some((f, _)) = feet_of(sim, id) else { continue };
            let ice = lv.on_ice(f);
            if let Some(ch) = sim.state.entities.get_mut(id).and_then(|e| e.character.as_mut()) {
                ch.slide = if ice { 0.9 } else { 0.0 };
            }
        }
    }
    if lv.mechanics.contains(&Mechanic::LightlessDeep) {
        for (h, hf) in &heroes {
            lantern(sim, &mut lv, *h, *hf);
        }
    }
    let pulse = lv.pulse > 1.6;
    if pulse {
        lv.pulse = 0.0;
    }
    for i in 0..lv.features.len() {
        feature(g, sim, &mut lv, i, &heroes, dt, pulse, events);
    }
    if !lv.set_out {
        let home = g.spots.iter().find(|s| s.kind == SpotKind::Portal);
        lv.set_out = home.is_none_or(|p| heroes.iter().any(|h| flat(h.1 - p.pos).length() > p.reach + 0.5));
    }
    if lv.boss.is_some() && lv.threshold.is_none() {
        let inside = heroes.iter().any(|h| lv.layout.place_of(Vec2::new(h.1.x, h.1.z)) == Some(lv.layout.exit));
        lv.threshold = inside.then(|| lv.before_the_guardian()).flatten();
    }
    // The boss: when it falls, the way down opens.
    if let Some(b) = lv.boss {
        if g.actors.get(&b).is_none_or(|a| a.dead) {
            lv.boss = None;
            lv.exit_open = true;
            if let Some(s) = lv.seal.take() {
                sim.despawn(s);
            }
            let at = g.spots.get(lv.exit_spot).map(|s| s.pos).unwrap_or(Vec3::ZERO);
            // A pillar of light over the way down, seen from across the level.
            let mut v = Visual::new(Shape::Cylinder { half_height: 7.0, radius: 0.35 }, Color::hex("#ffe2a0"));
            v.look = Look::Unlit;
            v.emissive = 1.6;
            v.light = Some(Box::new(LightDef {
                color: "#ffd27a".into(),
                radius: 14.0,
                intensity: 2.4,
                pulse: 0.4,
                ..Default::default()
            }));
            v.particles = Some(Box::new(EmitterDef {
                preset: "magic".into(),
                color: "#fff0c0".into(),
                area: Vec3::new(0.5, 3.0, 0.5),
                rate: 30.0,
                ..Default::default()
            }));
            sim.spawn(Spawn::new("~beacon", at + Vec3::Y * 7.0).visual(v));
            events.push(SimEvent::Blast { pos: at, element: 3 });
            let slain = crate::t!("msg.boss_slain", boss = lv.boss_name.clone());
            for m in 0..g.party.len() {
                g.with_member(sim, m, |g, _| conquered(g, &slain, lv.depth));
            }
            conquered(g, &slain, lv.depth);
        }
    }
    g.level = Some(lv);
}

/// The guardian is down, and a hero is told. The first time, it is worth a passive point for good.
fn conquered(g: &mut Game, slain: &str, depth: u32) {
    g.tell(slain, 3.0);
    // (Who has gone on past it before has theirs.)
    if depth >= g.hero.max_depth && depth > g.hero.guardian {
        g.hero.guardian = depth;
        g.hero.bonus_points += 1;
        g.inv_changed();
        g.tell(crate::t!("msg.boss_point"), 4.0);
    }
    // (A round or a trial has an end of its own.)
    if depth == super::world::designed(&super::data::data()) && g.round_seed.is_none() && g.trial.is_none() {
        g.hero.finish();
    }
}

/// Whoever falls through the floor: monsters are gone (the nearest hero gets the credit), a hero
/// climbs back out where the ground was firm, a little hurt.
fn falls(g: &mut Game, sim: &mut Sim, lv: &mut LevelState, heroes: &[(EntityId, Vec3)], events: &mut Vec<SimEvent>) {
    let ids: Vec<EntityId> = g.actors.iter().filter(|(_, a)| !a.dead).map(|(id, _)| *id).collect();
    for id in ids {
        let Some((f, _)) = feet_of(sim, id) else { continue };
        if f.y > -2.5 {
            continue;
        }
        if g.actors[&id].team == Team::Hero {
            let firm = lv.footing.get(&id).copied().unwrap_or(lv.safe);
            sim.set_position(id, firm);
            let a = g.actors.get_mut(&id).unwrap();
            let loss = a.sheet.life_max * 0.1;
            a.life = (a.life - loss).max(1.0);
            a.iframes = a.iframes.max(1.0);
            g.float_text(firm + Vec3::Y * 2.2, crate::t!("float.fell"));
            events.push(SimEvent::Land { pos: firm, speed: 6.0 });
        } else {
            sim.set_position(id, Vec3::new(f.x, 0.05, f.z));
            if let Some(a) = g.actors.get_mut(&id) {
                if a.team == Team::Monster {
                    a.last_hit = credit(heroes, f);
                }
            }
            g.float_text(Vec3::new(f.x, 1.8, f.z), crate::t!("float.fell"));
            g.kill(sim, id, events);
        }
    }
}

fn lantern(sim: &mut Sim, lv: &mut LevelState, hero: EntityId, feet: Vec3) {
    let at = feet + Vec3::Y * 2.6;
    match lv.lanterns.get(&hero) {
        Some(id) if sim.state.entities.get(*id).is_some() => set_pos(sim, *id, at, None),
        _ => {
            let mut v = Visual::new(Shape::Sphere { radius: 0.01 }, Color::hex("#000000"));
            v.look = Look::Unlit;
            v.light = Some(Box::new(LightDef {
                color: "#ffd8a0".into(),
                radius: 11.0,
                intensity: 2.3,
                flicker: 0.15,
                shadows: true,
                ..Default::default()
            }));
            let light = sim.spawn(Spawn::new("~lantern", at).visual(v));
            lv.lanterns.insert(hero, light);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn feature(
    g: &mut Game,
    sim: &mut Sim,
    lv: &mut LevelState,
    i: usize,
    heroes: &[(EntityId, Vec3)],
    dt: f32,
    pulse: bool,
    events: &mut Vec<SimEvent>,
) {
    let pos = lv.features[i].pos;
    let near = |r: f32| heroes.iter().copied().find(|(_, h)| flat(*h - pos).length() < r && (h.y - pos.y).abs() < 2.0);
    match lv.features[i].kind.clone() {
        FeatureKind::Shrine { boon, used } => {
            if used {
                return;
            }
            let Some((h, _)) = near(1.7) else { return };
            lv.features[i].kind = FeatureKind::Shrine { boon, used: true };
            g.did(sim, super::bounty::Deed::Shrine, lv.features[i].pos, events);
            for h in shared_by(g, sim, h) {
                give_buff(g, sim, h, boon.name(), BuffKind::Custom, 15.0, boon.mods(), 30.0);
            }
            g.float_text(pos + Vec3::Y * 2.4, crate::t!(&format!("shrine.{}", boon.name().to_lowercase())));
            events.push(SimEvent::Spell { pos, element: 3 });
            g.effects.push(ring(pos, 3.0, Color::hex(boon.color()).0, 0.6));
            if let Some(e) = lv.features[i].entity.and_then(|e| sim.state.entities.get_mut(e)) {
                if let Some(v) = e.visual.as_mut() {
                    v.emissive = 0.15;
                    v.light = None;
                    v.particles = None;
                    v.color = Color::hex("#5a5a60");
                }
            }
        }
        FeatureKind::Keg { fuse } => {
            let Some(id) = lv.features[i].entity else { return };
            if g.actors.get(&id).is_none_or(|a| a.dead) {
                explode(g, sim, lv, i, heroes, events);
            } else if fuse > 0.0 {
                if fuse - dt <= 0.0 {
                    explode(g, sim, lv, i, heroes, events);
                } else {
                    lv.features[i].kind = FeatureKind::Keg { fuse: fuse - dt };
                }
            }
        }
        FeatureKind::Spikes { half, period, phase, up, spikes } => {
            let cyc = (lv.time + phase).rem_euclid(period);
            let rise = period - 0.5;
            let now_up = cyc >= rise;
            let warn = cyc >= rise - 0.9;
            if now_up && !up {
                // Spikes! Everyone on the plate.
                let hit: Vec<EntityId> = g
                    .actors
                    .iter()
                    .filter(|(_, a)| !a.dead && (a.team == Team::Hero || (a.team == Team::Monster && a.family != "totem")))
                    .map(|(id, _)| *id)
                    .collect();
                for id in hit {
                    let Some((f, _)) = feet_of(sim, id) else { continue };
                    let d = f - pos;
                    if d.x.abs() > half + 0.3 || d.z.abs() > half + 0.3 || f.y > 1.0 {
                        continue;
                    }
                    strike(g, sim, id, credit(heroes, f), 0, 0.1, 0.4, pos, 2.5, events);
                }
                events.push(SimEvent::Slam { pos, radius: half });
            }
            let h = if now_up {
                1.0
            } else if warn {
                0.12
            } else {
                0.0
            };
            for (k, s) in spikes.iter().enumerate() {
                let (a, b) = ((k / 3) as f32 - 1.0, (k % 3) as f32 - 1.0);
                set_pos(sim, *s, pos + Vec3::new(a * 1.2, -0.6 + h * 0.9, b * 1.2), None);
            }
            lv.features[i].kind = FeatureKind::Spikes { half, period, phase, up: now_up, spikes };
        }
        FeatureKind::Gate { to } => {
            if to >= lv.features.len() {
                return;
            }
            let dest = lv.features[to].pos;
            let room = lv.layout.rooms[lv.features[to].room].rect.center();
            let out = (Vec2::new(room.x, room.y) - Vec2::new(dest.x, dest.z)).normalize_or(Vec2::X);
            let land = dest + Vec3::new(out.x, 0.0, out.y) * 2.4 + Vec3::Y * 0.05;
            // Each by themselves, and not straight back.
            let Some((h, _)) = near(1.0).filter(|(h, _)| !lv.folded.contains_key(h)) else { return };
            sim.set_position(h, land);
            lv.footing.insert(h, land);
            lv.folded.insert(h, 1.5);
            events.push(SimEvent::Spell { pos, element: 3 });
            events.push(SimEvent::Spell { pos: dest, element: 3 });
            g.effects.push(ring(dest, 2.5, [0.7, 0.45, 1.0], 0.5));
            lv.seen[lv.features[to].room] = true;
            lv.seen_at = lv.time;
        }
        FeatureKind::Wind { min, max, dir, chevrons } => {
            // Chevrons stream down the strip with the wind.
            let c = (min + max) * 0.5;
            let along_x = dir.x.abs() > 0.5;
            let len = if along_x { max.x - min.x } else { max.y - min.y };
            let n = (chevrons.len() / 2).max(1);
            let yaw = dir.x.atan2(dir.z);
            for k in 0..n {
                let s = (lv.time * 4.5 + k as f32 * len / n as f32).rem_euclid(len) - len * 0.5;
                let tip = Vec3::new(c.x, 0.03, c.y) + dir * s;
                for (j, sd) in [-1.0f32, 1.0].iter().enumerate() {
                    let r = Quat::from_rotation_y(yaw + sd * 0.7);
                    let arm = r * Vec3::Z;
                    if let Some(id) = chevrons.get(k * 2 + j) {
                        set_pos(sim, *id, tip - arm * 0.45, Some(r));
                    }
                }
            }
        }
        FeatureKind::Totem => {
            let Some(id) = lv.features[i].entity else { return };
            if g.actors.get(&id).is_none_or(|a| a.dead) {
                for d in std::mem::take(&mut lv.features[i].deco) {
                    sim.despawn(d);
                }
                lv.features[i].entity = None;
                events.push(SimEvent::Break { pos: pos + Vec3::Y });
                return;
            }
            let near: Vec<EntityId> = g
                .actors
                .iter()
                .filter(|(o, a)| **o != id && !a.dead && a.team == Team::Monster && a.family != "totem")
                .filter_map(|(o, _)| {
                    let (f, _) = feet_of(sim, *o)?;
                    (flat(f - pos).length() < 8.0).then_some(*o)
                })
                .collect();
            for o in near {
                give_buff(g, sim, o, "Warded", BuffKind::Ward, 0.5, Mods::default().with(Stat::DamageTaken, 60.0), 0.5);
            }
            if pulse {
                g.effects.push(ring(pos, 8.0, Color::hex(&lv.accent).0, 0.9));
            }
            if let Some(eye) = lv.features[i].deco.last() {
                set_pos(sim, *eye, pos + Vec3::Y * (2.35 + 0.08 * (lv.time * 2.0).sin()), None);
            }
        }
        FeatureKind::Lava { radius, tick } => {
            let t = tick + dt;
            if t < 0.25 {
                lv.features[i].kind = FeatureKind::Lava { radius, tick: t };
                return;
            }
            lv.features[i].kind = FeatureKind::Lava { radius, tick: 0.0 };
            let ids: Vec<EntityId> =
                g.actors.iter().filter(|(_, a)| !a.dead && a.team != Team::Neutral).map(|(id, _)| *id).collect();
            for id in ids {
                let Some((f, _)) = feet_of(sim, id) else { continue };
                if flat(f - pos).length() < radius && f.y < 0.6 {
                    strike(g, sim, id, credit(heroes, f), 1, 0.04, 0.09, f, 0.0, events);
                }
            }
        }
        FeatureKind::Ice { .. } | FeatureKind::Crumble { .. } => {}
        FeatureKind::Well { lit } => {
            if lit {
                return;
            }
            let Some((h, _)) = near(1.9) else { return };
            lv.features[i].kind = FeatureKind::Well { lit: true };
            if let Some(e) = lv.features[i].entity.and_then(|e| sim.state.entities.get_mut(e)) {
                if let Some(v) = e.visual.as_mut() {
                    v.color = Color::hex("#ffb05a");
                    v.emissive = 2.6;
                    v.light = Some(Box::new(LightDef {
                        color: "#ff9a4a".into(),
                        radius: 15.0,
                        intensity: 2.6,
                        flicker: 0.4,
                        offset: Vec3::Y * 1.2,
                        ..Default::default()
                    }));
                    v.particles = Some(Box::new(EmitterDef {
                        preset: "fire".into(),
                        size: 1.4,
                        area: Vec3::new(0.4, 0.05, 0.4),
                        ..Default::default()
                    }));
                }
            }
            // The flare burns the monsters around it; the hero burns brighter.
            let ids: Vec<EntityId> =
                g.actors.iter().filter(|(_, a)| !a.dead && a.team == Team::Monster).map(|(id, _)| *id).collect();
            for id in ids {
                let Some((f, _)) = feet_of(sim, id) else { continue };
                if flat(f - pos).length() < 7.5 {
                    strike(g, sim, id, Some(h), 1, 0.0, 0.4, pos, 3.0, events);
                }
            }
            let kindled = Mods::default().with(Stat::DamageMore, 25.0).with(Stat::MoveSpeed, 10.0);
            for h in shared_by(g, sim, h) {
                give_buff(g, sim, h, "Kindled", BuffKind::Custom, 30.0, kindled.clone(), 45.0);
            }
            g.effects.push(ring(pos, 7.5, [1.0, 0.6, 0.25], 0.6));
            events.push(SimEvent::Blast { pos, element: 1 });
            g.float_text(pos + Vec3::Y * 2.0, crate::t!("float.well"));
        }
        FeatureKind::Chest { state, wave, keepers, spot, t } => chest(g, sim, lv, i, state, wave, keepers, spot, t, dt, events),
        FeatureKind::Bubble { radius, hands } => {
            for (k, hnd) in hands.iter().enumerate() {
                let (speed, len) = if k == 0 { (0.6, radius * 0.55) } else { (0.07, radius * 0.35) };
                let a = lv.time * speed;
                let r = Quat::from_rotation_y(a);
                set_pos(sim, *hnd, pos + Vec3::Y * 0.06 + r * Vec3::Z * len * 0.5, Some(r));
            }
            let inside = |f: Vec3| flat(f - pos).length() < radius && f.y < 2.0;
            let ids: Vec<EntityId> = g.actors.iter().filter(|(_, a)| !a.dead).map(|(id, _)| *id).collect();
            for id in ids {
                let Some((f, _)) = feet_of(sim, id) else { continue };
                if !inside(f) {
                    continue;
                }
                if g.actors[&id].team == Team::Hero {
                    let m = Mods::default().with(Stat::MoveSpeed, 30.0).with(Stat::AttackSpeed, 20.0).with(Stat::CastSpeed, 20.0);
                    give_buff(g, sim, id, "Quickened", BuffKind::Haste, 0.3, m, 0.3);
                } else if let Some(a) = g.actors.get_mut(&id).filter(|a| a.team == Team::Monster) {
                    // Slow time: they move, swing and recover at a crawl.
                    a.ailments.chill = (a.ailments.chill.0.max(0.65), a.ailments.chill.1.max(0.25));
                    let lag = dt * if a.rarity == Rarity::Unique { 0.3 } else { 0.6 };
                    if let Some(c) = a.cast.as_mut() {
                        c.t = (c.t - lag).max(0.0);
                    }
                    for cd in &mut a.cooldowns {
                        if cd.1 > 0.0 {
                            cd.1 += lag;
                        }
                    }
                }
            }
            for s in &mut g.shots {
                if s.team == Team::Monster && s.orbit.is_none() && inside(s.pos) {
                    s.pos -= s.vel * dt * 0.65;
                    s.life += dt * 0.65;
                }
            }
        }
    }
}

/// A hazard hit: monsters lose `share` (times their rarity factor) of their life, for which the
/// hero `by` is credited; a hero loses `hero` of theirs. Element index as in `Damage::amount`.
#[allow(clippy::too_many_arguments)]
fn strike(
    g: &mut Game,
    sim: &mut Sim,
    id: EntityId,
    by: Option<EntityId>,
    element: usize,
    hero: f32,
    share: f32,
    from: Vec3,
    knockback: f32,
    events: &mut Vec<SimEvent>,
) {
    let Some(a) = g.actors.get(&id) else { return };
    let (amount, source) = match a.team {
        Team::Hero => (a.sheet.life_max * hero, None),
        Team::Monster => (a.sheet.life_max * share * monster_share(a.rarity) / (1.0 - resist(a, element)), by),
        Team::Neutral => (a.sheet.life_max, by),
    };
    if amount <= 0.0 {
        return;
    }
    let dmg = hazard(element, amount, source, knockback);
    g.hit(sim, id, &dmg, from, events);
}

/// The target's resistance to an element (hazards pay it back so they hit as advertised).
fn resist(a: &super::combat::Actor, element: usize) -> f32 {
    if element == 0 { 0.0 } else { (a.sheet.res[element] / 100.0).clamp(0.0, 0.75) }
}

fn ring(pos: Vec3, radius: f32, color: [f32; 3], dur: f32) -> Effect {
    Effect { kind: EffectKind::Ring, pos, radius, t: 0.0, dur, color, team: Team::Neutral, dmg: None, dir: Vec3::X, angle: 360.0 }
}

/// A keg goes up: everything near is hurt (monsters badly), nearby kegs catch. It is the work of
/// whoever struck it, or struck the one it caught from.
fn explode(g: &mut Game, sim: &mut Sim, lv: &mut LevelState, i: usize, heroes: &[(EntityId, Vec3)], events: &mut Vec<SimEvent>) {
    let pos = lv.features[i].pos;
    let mut by = credit(heroes, pos);
    if let Some(id) = lv.features[i].entity.take() {
        by = g.actors.remove(&id).and_then(|a| a.last_hit).or(by);
        sim.despawn(id);
    }
    for d in std::mem::take(&mut lv.features[i].deco) {
        sim.despawn(d);
    }
    lv.features[i].kind = FeatureKind::Keg { fuse: -1.0 };
    blast(g, sim, Some(lv), pos, 4.5, by, [0.12, 0.75], events);
}

/// An explosion anyone is hurt by: heroes and monsters lose those shares of their life, and kegs in
/// it catch. `lv`: the level, when it is not in `g` (while its own pieces are at work).
#[allow(clippy::too_many_arguments)]
pub(crate) fn blast(
    g: &mut Game,
    sim: &mut Sim,
    lv: Option<&mut LevelState>,
    pos: Vec3,
    radius: f32,
    by: Option<EntityId>,
    [hero, share]: [f32; 2],
    events: &mut Vec<SimEvent>,
) {
    let mut own = if lv.is_none() { g.level.take() } else { None };
    let mut lv = lv.or(own.as_deref_mut());
    let on = g.actors.iter().filter(|(_, a)| !a.dead && a.tricks.under.is_none());
    for id in on.map(|(id, _)| *id).collect::<Vec<_>>() {
        let Some((f, _)) = feet_of(sim, id) else { continue };
        if flat(f - pos).length() > radius {
            continue;
        }
        if g.actors[&id].team == Team::Neutral {
            // A keg: it goes up a moment later.
            g.actors.get_mut(&id).unwrap().last_hit = by;
            if let Some(k) = lv.as_deref_mut().and_then(|l| l.features.iter_mut().find(|k| k.entity == Some(id))) {
                if let FeatureKind::Keg { fuse } = &mut k.kind {
                    if *fuse == 0.0 {
                        *fuse = 0.14;
                    }
                }
            }
            continue;
        }
        strike(g, sim, id, by, 1, hero, share, pos, 4.0, events);
    }
    if own.is_some() {
        g.level = own;
    }
    events.push(SimEvent::Explosion { pos, radius });
    events.push(SimEvent::Blast { pos, element: 1 });
    g.effects.push(ring(pos, radius, [1.0, 0.55, 0.2], 0.45));
    g.effects.push(Effect {
        kind: EffectKind::Burst,
        pos: pos + Vec3::Y * 0.5,
        radius: 2.0,
        t: 0.0,
        dur: 0.3,
        color: [1.0, 0.6, 0.25],
        team: Team::Neutral,
        dmg: None,
        dir: Vec3::X,
        angle: 360.0,
    });
    g.shake = (g.shake + 0.5 * sim.config.difficulty.shake).min(1.5);
}

#[allow(clippy::too_many_arguments)]
fn chest(
    g: &mut Game,
    sim: &mut Sim,
    lv: &mut LevelState,
    i: usize,
    state: ChestState,
    mut wave: u32,
    mut keepers: Vec<EntityId>,
    spot: usize,
    mut t: f32,
    dt: f32,
    events: &mut Vec<SimEvent>,
) {
    if state != ChestState::Waves {
        return;
    }
    let pos = lv.features[i].pos;
    keepers.retain(|k| g.actors.get(k).is_some_and(|a| !a.dead));
    t -= dt;
    let mut state = state;
    if keepers.is_empty() && t <= 0.0 {
        if wave < 3 {
            wave += 1;
            let level = lv.monster_level + 1;
            let mut rng = Rng::new(sim.state.rng.next_u32() as u64 ^ lv.seed);
            let packs: &[Rarity] = match wave {
                1 => &[Rarity::Normal, Rarity::Magic],
                2 => &[Rarity::Magic, Rarity::Magic, Rarity::Rare],
                _ => &[Rarity::Rare, Rarity::Rare, Rarity::Magic],
            };
            for (k, r) in packs.iter().enumerate() {
                let a = k as f32 / packs.len() as f32 * std::f32::consts::TAU + rng.range(0.0, 1.0);
                let at = pos + Vec3::new(a.cos(), 0.0, a.sin()) * 6.0 + Vec3::Y * 0.1;
                let at = clamp_to_room(&lv.layout, lv.features[i].room, at);
                keepers.extend(super::world::spawn_pack(g, sim, &mut rng, &lv.pack, at, level, *r, true));
                events.push(SimEvent::Spell { pos: at, element: 4 });
            }
            g.say(crate::t!("msg.keepers", wave = wave, waves = 3), 2.0);
            t = 1.0;
        } else {
            state = ChestState::Open;
            open_chest_loot(g, sim, lv, i, events);
            g.did(sim, super::bounty::Deed::Chest, pos, events);
            if let Some(s) = g.spots.get_mut(spot) {
                s.name = "spot.chest_open".into();
                s.reach = 0.0;
            }
        }
    }
    lv.features[i].kind = FeatureKind::Chest { state, wave, keepers, spot, t };
}

fn clamp_to_room(layout: &Layout, room: usize, p: Vec3) -> Vec3 {
    let r = layout.rooms[room].rect.shrink(1.5);
    Vec3::new(p.x.clamp(r.min.x, r.max.x), p.y, p.z.clamp(r.min.y, r.max.y))
}

fn open_chest_loot(g: &mut Game, sim: &mut Sim, lv: &mut LevelState, i: usize, events: &mut Vec<SimEvent>) {
    let pos = lv.features[i].pos;
    if let Some(e) = lv.features[i].entity.and_then(|e| sim.state.entities.get_mut(e)) {
        e.pos = pos + Vec3::new(0.0, 1.25, -0.45);
        e.rot = Quat::from_rotation_x(-1.1);
        if let Some(v) = e.visual.as_mut() {
            v.color = Color::hex("#ffd27a");
            v.light = Some(Box::new(LightDef { color: "#ffcf6a".into(), radius: 8.0, intensity: 2.2, ..Default::default() }));
            v.particles = Some(Box::new(EmitterDef {
                preset: "magic".into(),
                color: "#ffe9a0".into(),
                area: Vec3::new(0.6, 0.2, 0.4),
                ..Default::default()
            }));
        }
    }
    let level = lv.monster_level + 2;
    let n = 3 + (lv.depth / 4).min(5);
    for k in 0..n {
        let a = k as f32 / n as f32 * std::f32::consts::TAU;
        let at = pos + Vec3::new(a.cos(), 0.0, a.sin()) * 1.4;
        let r = if k == 0 && sim.state.rng.f32() < 0.35 { Rarity::Unique } else { Rarity::Rare };
        g.drop_loot(sim, at, level, r, events);
    }
    events.push(SimEvent::LevelUp { pos });
    g.say(crate::t!("msg.vault_opens"), 2.5);
}

/// The hero asks to open a cursed chest (interact).
pub(crate) fn open_chest(g: &mut Game, spot: usize) -> Result<(), String> {
    let lv = g.level.as_mut().ok_or("no chest here")?;
    let f = lv
        .features
        .iter_mut()
        .find(|f| matches!(f.kind, FeatureKind::Chest { spot: s, .. } if s == spot))
        .ok_or("no chest here")?;
    match &mut f.kind {
        FeatureKind::Chest { state, t, .. } if *state == ChestState::Closed => {
            *state = ChestState::Waves;
            *t = 0.6;
        }
        _ => return Err("already opened".into()),
    }
    if let Some(s) = g.spots.get_mut(spot) {
        s.name = "spot.chest_awake".into();
        s.reach = 0.0;
    }
    g.say(crate::t!("msg.curse_wakes"), 1.5);
    Ok(())
}

/// The hero takes the way down, the plain one or one with an omen over it.
pub(crate) fn use_exit(g: &mut Game, omen: Option<String>) -> Result<(), String> {
    let lv = g.level.as_ref().ok_or("no way down here")?;
    if !lv.exit_open {
        return Err(crate::t!("error.sealed", boss = lv.boss_name.clone()));
    }
    let next = lv.depth + 1;
    g.new_depth |= next > g.hero.max_depth;
    g.hero.max_depth = g.hero.max_depth.max(next);
    g.inv_changed();
    g.travel = Some(Place::Level(next).code());
    g.by_omen = omen.is_some();
    g.omen = omen.map(|key| (next, key));
    Ok(())
}

// ---------------------------------------------------------------------- what the view needs

#[derive(Clone, Debug)]
pub struct MapRoom {
    pub rect: Rect,
    pub seen: bool,
    pub role: RoomRole,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkKind {
    Portal,
    Exit,
    Shrine,
    Gate,
    Chest,
    Well,
    Totem,
}

#[derive(Clone, Debug)]
pub struct MapMark {
    pub pos: Vec2,
    pub kind: MarkKind,
    /// Still useful (unused shrine, unlit well, closed chest, open exit).
    pub active: bool,
}

/// The level for the HUD: card, map and marks.
#[derive(Clone, Debug)]
pub struct LevelView {
    pub depth: u32,
    pub label: String,
    pub name: String,
    pub about: String,
    pub endless: bool,
    /// Mechanic names with their one-line hints.
    pub mechanics: Vec<(String, String)>,
    /// The omen over it: its name, what it asks and pays, its colour.
    pub omen: Option<(String, String, String)>,
    pub mood: Mood,
    pub rooms: Vec<MapRoom>,
    pub corridors: Vec<Rect>,
    pub marks: Vec<MapMark>,
    pub exit_open: bool,
    pub boss_name: String,
    pub time: f32,
    /// When the first blow fell: what is written over the middle makes way then.
    pub fought_at: Option<f32>,
    /// Where to go on, for a player who seems not to know.
    pub way: Option<Vec3>,
}

impl LevelState {
    /// The way on from where the hero is: into the next room toward the way down that they have not seen, or to
    /// the way down itself. (A shortcut may have taken them past rooms: there is no going back for those.)
    fn way(&self, g: &Game, feet: Option<Vec3>) -> Option<Vec3> {
        let l = &self.layout;
        let here = feet.and_then(|f| l.place_of(Vec2::new(f.x, f.z))).or(l.path.first().copied())?;
        match l.steps(here, l.exit)?.iter().find(|s| !self.seen[s.2]) {
            Some((_, hall, _)) => {
                let p = l.corridors[*hall].rect.center();
                Some(Vec3::new(p.x, 0.0, p.y))
            }
            None => g.spots.get(self.exit_spot).filter(|_| self.exit_open).map(|s| s.pos),
        }
    }

    pub fn view(&self, g: &Game, feet: Option<Vec3>) -> LevelView {
        // Shown in the first rooms there are, and whenever nothing new has been found for a while.
        let new_here = self.depth == 1 && self.seen.iter().filter(|s| **s).count() < 3;
        let way = if new_here || self.time - self.seen_at > 15.0 { self.way(g, feet) } else { None };
        let mut marks = Vec::new();
        let p2 = |p: Vec3| Vec2::new(p.x, p.z);
        for s in &g.spots {
            match s.kind {
                super::SpotKind::Portal => marks.push(MapMark { pos: p2(s.pos), kind: MarkKind::Portal, active: true }),
                super::SpotKind::Exit => marks.push(MapMark { pos: p2(s.pos), kind: MarkKind::Exit, active: self.exit_open }),
                _ => {}
            }
        }
        for f in &self.features {
            if !self.seen.get(f.room).copied().unwrap_or(false) {
                continue;
            }
            let (kind, active) = match &f.kind {
                FeatureKind::Shrine { used, .. } => (MarkKind::Shrine, !used),
                FeatureKind::Gate { .. } => (MarkKind::Gate, true),
                FeatureKind::Chest { state, .. } => (MarkKind::Chest, *state != ChestState::Open),
                FeatureKind::Well { lit } => (MarkKind::Well, !lit),
                FeatureKind::Totem => (MarkKind::Totem, f.entity.is_some()),
                _ => continue,
            };
            marks.push(MapMark { pos: p2(f.pos), kind, active });
        }
        LevelView {
            depth: self.depth,
            label: super::lines::piece(
                if self.endless { "level.label.endless" } else { "level.label" },
                &[("depth", self.depth.into())],
            ),
            name: if self.endless { self.name.clone() } else { super::lines::level_name(self.depth, &self.name) },
            about: if self.endless { self.about.clone() } else { super::lines::level_about(self.depth, &self.about) },
            endless: self.endless,
            mechanics: self
                .mechanics
                .iter()
                .map(|m| (super::lines::mechanic_name(*m), super::lines::mechanic_hint(*m)))
                .collect(),
            omen: g.omen_here(&super::data::data()).map(|o| (o.name(), o.about(), o.color.clone())),
            mood: self.mood.clone(),
            rooms: self
                .layout
                .rooms
                .iter()
                .enumerate()
                .map(|(i, r)| MapRoom { rect: r.rect, seen: self.seen[i], role: r.role })
                .collect(),
            corridors: self
                .layout
                .corridors
                .iter()
                .filter(|c| self.seen[c.rooms.0] || self.seen[c.rooms.1])
                .map(|c| c.rect)
                .collect(),
            marks,
            exit_open: self.exit_open,
            boss_name: self.boss_name.clone(),
            fought_at: self.fought_at,
            time: self.time,
            way,
        }
    }

    /// Spike plates about to fire.
    pub fn telegraphs(&self) -> Vec<Telegraph> {
        let mut out = Vec::new();
        for f in &self.features {
            if let FeatureKind::Spikes { half, period, phase, .. } = &f.kind {
                let cyc = (self.time + phase).rem_euclid(*period);
                let rise = period - 0.5;
                if cyc >= rise - 0.9 && cyc < rise {
                    let progress = (cyc - (rise - 0.9)) / 0.9;
                    out.push(Telegraph {
                        shape: TeleShape::Line {
                            from: f.pos - Vec3::X * *half,
                            dir: Vec3::X,
                            length: half * 2.0,
                            width: half * 2.0,
                        },
                        progress,
                        color: [1.0, 0.3, 0.15],
                    });
                }
            }
        }
        out
    }
}
