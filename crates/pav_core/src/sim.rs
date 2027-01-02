//! The simulation: fixed-tick, headless, snapshot-able, rewindable.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, Result};
use glam::{Quat, Vec3};
use rapier::prelude::*;
use serde::{Deserialize, Serialize};

use crate::character::{self, Action, BombParams, Character, MovementParams, RADIUS};
use crate::choice_enum;
use crate::clips::Motion;
use crate::color::Color;
use crate::course::Courses;
use crate::entity::{Behavior, BodyKind, Bomb, Entities, Entity, EntityId, Spawn};
use crate::feel::FeelMeter;
use crate::frame::{PuppetFrame, RenderFrame, RenderObject, SimEvent};
use crate::history::{Act, Before, History, ParamMap, Replay};
use crate::input::InputFrame;
use crate::params::{self, ChoiceParam, ParamVisitor, Tunable, nested};
use crate::physics::{EventCollector, PhysicsState, entity_tag};
use crate::prof;
use crate::projectile::{Projectiles, Target};
use crate::puppet::PuppetDef;
use crate::rng::Rng;
use crate::shape::{Look, Shape, Visual};
use crate::statics::{StaticWorld, block_flags};
use crate::terrain::TerrainParams;
use crate::world::World;

choice_enum! {
    pub enum TickRate { Hz60 => "60", Hz120 => "120", Hz240 => "240" }
}

impl TickRate {
    pub fn hz(self) -> u32 {
        match self {
            TickRate::Hz60 => 60,
            TickRate::Hz120 => 120,
            TickRate::Hz240 => 240,
        }
    }
}

/// A state file: the settings, which live outside the state, and the state.
#[derive(Serialize, Deserialize)]
struct Saved {
    params: ParamMap,
    #[serde(default)]
    tuned: ParamMap,
    state: SimState,
}

impl Saved {
    fn bytes(&self) -> Result<Vec<u8>> {
        let mut bytes = Vec::new();
        ciborium::into_writer(self, &mut bytes).context("serializing state")?;
        Ok(bytes)
    }
}

/// Every setting by its path.
fn settings(c: &SimConfig) -> ParamMap {
    params::to_map(&mut crate::world::ConfigRoot(&mut c.clone()))
}

#[derive(Clone, Debug, PartialEq)]
pub struct SimConfig {
    pub tick_rate: TickRate,
    /// World gravity for physics props (m/s², positive = down).
    pub gravity: f32,
    /// How far back rewind can go (seconds).
    pub history_seconds: f32,
    pub movement: MovementParams,
    pub bombs: BombParams,
    pub puppet: PuppetDef,
    pub terrain: TerrainParams,
    /// Shardfall difficulty multipliers.
    pub difficulty: crate::arpg::Difficulty,
    /// Performers: tempo and mirroring of their clips and moves.
    pub anim: crate::clips::AnimParams,
}

impl Default for SimConfig {
    fn default() -> Self {
        Self {
            tick_rate: TickRate::Hz60,
            gravity: 9.81,
            history_seconds: 30.0,
            movement: MovementParams::default(),
            bombs: BombParams::default(),
            puppet: PuppetDef::default(),
            terrain: TerrainParams::default(),
            difficulty: crate::arpg::Difficulty::default(),
            anim: crate::clips::AnimParams::default(),
        }
    }
}

/// Only the simulation-level fields (groups are visited by `visit_groups`).
impl Tunable for SimConfig {
    fn visit(&mut self, v: &mut dyn ParamVisitor) {
        self.tick_rate.visit_choice(v, "tick_rate", "Simulation ticks per second");
        v.float("gravity", &mut self.gravity, 0.0, 40.0, "Gravity for physics props (m/s²)");
        v.float("history_seconds", &mut self.history_seconds, 0.0, 300.0, "Rewind window (s); 0 disables");
    }
}

impl SimConfig {
    /// Visits every simulation tunable as top-level groups: sim, movement, bombs, puppet, world,
    /// difficulty, anim.
    pub fn visit_groups(&mut self, v: &mut dyn ParamVisitor) {
        nested(v, "sim", self);
        nested(v, "movement", &mut self.movement);
        nested(v, "bombs", &mut self.bombs);
        nested(v, "puppet", &mut self.puppet);
        nested(v, "world", &mut self.terrain);
        nested(v, "difficulty", &mut self.difficulty);
        nested(v, "anim", &mut self.anim);
    }
}

/// Farther than this from every player, the pavilion's figures rest (m).
const FAR_FIGURES: f32 = 36.0;

/// Everything that changes during play. Cloning it is a snapshot.
#[derive(Clone, Serialize, Deserialize)]
pub struct SimState {
    /// The prop definitions placed copies use, each once. Declared first: a restore reads it
    /// before the entities that name its keys.
    #[serde(default, skip_serializing_if = "crate::props::PropDefTable::is_empty")]
    pub prop_defs: crate::props::PropDefTable,
    pub tick: u64,
    pub seed: u64,
    pub rng: Rng,
    pub physics: PhysicsState,
    pub entities: Entities,
    pub statics: StaticWorld,
    pub scene: String,
    pub focus: Vec3,
    pub player: Option<EntityId>,
    pub spawn: Vec3,
    pub world: World,
    #[serde(default)]
    pub courses: Courses,
    #[serde(default)]
    pub projectiles: Projectiles,
    #[serde(default)]
    pub feel: FeelMeter,
    /// Signals sent by pads this tick (read by spawners next tick).
    #[serde(default)]
    pub signals: Vec<String>,
    /// Tiles that are crumbling or waiting to regrow.
    #[serde(default)]
    pub crumbles: Vec<crate::destruct::Crumble>,
    /// Shardfall, when this scene is part of the game.
    #[serde(default)]
    pub game: Option<Box<crate::arpg::Game>>,
    /// A game from `crate::games` (the starter, or one an agent added), when this scene is one.
    #[serde(default)]
    pub play: Option<crate::games::GameBox>,
    /// The scene that game asked for (`Sim::play_scene`): built at the end of the tick.
    #[serde(default)]
    pub play_next: Option<String>,
    /// Words rising over the world of a game on the hook (`Sim::pop`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pops: Vec<crate::games::screen::Pop>,
    /// Who plays besides the first player, in a game of several (`games::players`).
    #[serde(default)]
    pub players: crate::games::players::Players,
    /// What characters carry, by the thing (`Sim::carry`).
    #[serde(default)]
    pub carried: std::collections::BTreeMap<EntityId, crate::games::carry::Carried>,
    /// In a snapshot: the settings rooms and pads had changed then, and to what (their former
    /// values are `World::saved_params`). The settings themselves live outside the state.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub overrides: ParamMap,
    /// The animation stage freezes this world and publishes its own render frame.
    #[serde(default)]
    pub animation_preview: Option<crate::animation_preview::PreviewState>,
    /// None is only for legacy snapshots whose active animation stage predates this field.
    #[serde(default)]
    pub studio_mode: Option<crate::prop_preview::StudioMode>,
    #[serde(default)]
    pub prop_preview: Option<crate::prop_preview::PropPreviewState>,
    #[serde(default)]
    pub creature_preview: Option<crate::creature_preview::CreaturePreviewState>,
    #[serde(default)]
    pub studio_cameras: crate::prop_preview::StudioCameras,
}

impl SimState {
    /// Rough memory footprint (for the history budget and stats).
    pub fn approx_bytes(&self) -> usize {
        self.physics.colliders.len() * 700
            + self.physics.bodies.len() * 600
            + self.entities.len() * 400
            + self.projectiles.list.len() * 64
            + 4096
    }
}

/// A world and everything in it. What changes as it is played is `state`; its methods are what a game
/// does to it.
pub struct Sim {
    pub config: SimConfig,
    pub state: SimState,
    /// Live feedback is a host transaction counter, independent of replay/snapshot time.
    pub live_edit_ticket: u64,
    pub history: History,
    /// Inputs since the scene was built (for replays and crash reports).
    pub recording: Replay,
    /// The tick its first input was for.
    pub recording_from: u64,
    /// The most it holds (ticks): an hour. Then its first half goes.
    pub recording_most: u64,
    /// What it goes on from once its beginning has gone, and the world half way through what it holds, to go
    /// on from next (with its tick).
    recording_base: Option<Arc<Saved>>,
    recording_mid: Option<(u64, Arc<Saved>)>,
    /// Whose eyes the frame is seen through, when not the player's: in a shared world each
    /// player's copy runs the same world and shows its own hero (`arpg::party`). Not part of
    /// the state, which stays the same on every copy.
    pub viewer: Option<u32>,
    /// The settings as the scene, or the last tick, left them: whatever differs was changed from
    /// outside (`noticed`). None while a scene is being built.
    pub(crate) seen: Option<SimConfig>,
    /// What was changed of them from outside since the scene was built (`tuned`).
    tuned: ParamMap,
    /// Within a tick: what happens to the world comes from the inputs.
    pub(crate) inside: bool,
    pipeline: PhysicsPipeline,
    pub(crate) events: Vec<SimEvent>,
    /// True while re-simulating (rewind): no events, no recording.
    replaying: bool,
    /// Shared copy of `config` for frames (refreshed when it changes).
    config_arc: Arc<SimConfig>,
}

/// `Sim::recording_most` at first.
const RECORDED: u64 = 60 * 60 * 60;

/// How near a shootable foe is "in reach" for touch's auto-fire: the bullet hell's emitters
/// fire from 13 m (15 the boss), and a shot lives for 35 m.
pub const FOE_REACH: f32 = 16.0;

impl Sim {
    /// An empty world.
    pub fn empty(seed: u64) -> Self {
        let config = SimConfig::default();
        let dt = 1.0 / config.tick_rate.hz() as f32;
        Self {
            state: SimState {
                prop_defs: Default::default(),
                tick: 0,
                seed,
                rng: Rng::new(seed),
                physics: PhysicsState::new(dt),
                entities: Entities::default(),
                statics: StaticWorld::default(),
                scene: String::new(),
                focus: Vec3::ZERO,
                player: None,
                spawn: Vec3::ZERO,
                world: World::default(),
                courses: Courses::default(),
                projectiles: Projectiles::default(),
                pops: Vec::new(),
                feel: FeelMeter::default(),
                signals: Vec::new(),
                crumbles: Vec::new(),
                game: None,
                play: None,
                play_next: None,
                players: Default::default(),
                carried: Default::default(),
                overrides: BTreeMap::new(),
                animation_preview: None,
                studio_mode: Some(crate::prop_preview::StudioMode::World),
                prop_preview: None,
                creature_preview: None,
                studio_cameras: Default::default(),
            },
            live_edit_ticket: 0,
            config,
            history: History::default(),
            recording: Replay { seed, ..Default::default() },
            recording_from: 0,
            recording_base: None,
            recording_mid: None,
            recording_most: RECORDED,
            viewer: None,
            seen: None,
            tuned: ParamMap::new(),
            inside: false,
            pipeline: PhysicsPipeline::new(),
            events: Vec::new(),
            replaying: false,
            config_arc: std::sync::Arc::new(SimConfig::default()),
        }
    }

    /// A world populated by the named built-in scene.
    pub fn new(scene: &str, seed: u64) -> Result<Self> {
        let mut sim = Self::empty(seed);
        crate::scenes::build(&mut sim, scene)?;
        sim.state.scene = scene.to_string();
        sim.recording.scene = scene.to_string();
        sim.seen = Some(sim.config.clone());
        if let Some(p) = sim.player() {
            sim.state.focus = p.pos;
        }
        Ok(sim)
    }

    /// Rebuilds the same scene and seed, keeping what was tuned.
    pub fn reset(&mut self) -> Result<()> {
        let mut fresh = Sim::new(&self.state.scene, self.state.seed)?;
        fresh.retune(&self.tuned());
        *self = fresh;
        Ok(())
    }

    /// The settings changed from outside (the panel, a tool) since the scene was built, by path:
    /// what to `retune` the next scene with. (A scene has settings of its own; it is not to get
    /// another's.)
    pub fn tuned(&mut self) -> ParamMap {
        self.noticed();
        self.tuned.clone()
    }

    pub fn retune(&mut self, settings: &ParamMap) {
        params::apply_map(&mut crate::world::ConfigRoot(&mut self.config), settings);
    }

    /// The scene of a recording (or the state it goes on from) with its inputs played.
    pub fn replay(r: &Replay) -> Result<Sim> {
        let mut sim = Sim::new(&r.scene, r.seed)?;
        if let Some(from) = &r.from {
            sim.load_bytes(&crate::history::from_base64(from).context("the recording's state is damaged")?)?;
        }
        sim.retune(&r.params);
        let mut acts = r.acts.iter().peekable();
        for (i, f) in r.iter().enumerate() {
            while let Some((_, a)) = acts.next_if(|a| a.0 <= i as u64) {
                sim.act(a);
            }
            sim.step(f);
        }
        acts.for_each(|(_, a)| sim.act(a));
        Ok(sim)
    }

    /// Records something done from outside (`Act`): not as a scene is built, by the simulation
    /// itself or while going back.
    pub(crate) fn note(&mut self, act: impl FnOnce() -> Act) {
        if self.inside || self.replaying || self.seen.is_none() {
            return;
        }
        let act = act();
        self.history.acts.push_back((self.state.tick, act.clone()));
        self.record(act);
    }

    fn record(&mut self, act: Act) {
        if self.recording_goes_on() {
            self.recording.acts.push((self.state.tick - self.recording_from, act));
        }
    }

    /// (A browser has no file to write one to.)
    fn recording_goes_on(&self) -> bool {
        !cfg!(target_arch = "wasm32")
    }

    /// A recording that holds all it may loses its first half, and goes on from the world as it was after that: what
    /// was played last is what there is to look into.
    fn forget_first_half(&mut self) {
        let held = self.state.tick - self.recording_from;
        if held >= self.recording_most
            && let Some((tick, base)) = self.recording_mid.take()
        {
            let gone = tick - self.recording_from;
            let all = std::mem::take(&mut self.recording);
            self.recording = Replay {
                scene: base.state.scene.clone(),
                seed: base.state.seed,
                params: base.params.clone(),
                // (What was done just then is in that world.)
                acts: all.acts.iter().filter(|a| a.0 > gone).map(|(t, a)| (t - gone, a.clone())).collect(),
                ..Default::default()
            };
            all.iter().skip(gone as usize).for_each(|f| self.recording.push(f));
            (self.recording_from, self.recording_base) = (tick, Some(base));
        }
        if self.recording_mid.is_none() && self.state.tick - self.recording_from >= self.recording_most / 2 {
            self.recording_mid = Some((self.state.tick, Arc::new(self.saved())));
        }
    }

    /// What was played, to be played again elsewhere (`Sim::replay`): the last half hour at least, from the scene's
    /// start or from a state in it.
    pub fn recorded(&self) -> Result<Replay> {
        let mut r = self.recording.clone();
        if let Some(base) = &self.recording_base {
            r.from = Some(crate::history::to_base64(&base.bytes()?));
        }
        r.final_hash = Some(format!("{:016x}", self.state_hash()));
        Ok(r)
    }

    fn act(&mut self, act: &Act) {
        match act.clone() {
            Act::Set(settings) => self.retune(&settings),
            Act::Place(id, at) => drop(self.set_position(id, at)),
            Act::Remove(id) => drop(self.despawn(id)),
            Act::Hero(hero) => drop(self.load_hero(*hero)),
            Act::Roster(roster) => self.load_roster(roster),
            Act::Join(seat, character) => self.join(seat, &character),
            Act::Level(seat, level) => self.set_party_level(seat, level),
            Act::Input(seat, input) => self.steer(seat, input),
            Act::Leave(seat) => self.leave(seat),
            Act::As(key) => self.play_as(&key),
            Act::Enter(key, at) => drop(self.enter_set(&key, &at)),
            Act::Carry(who, item, at) => self.carry(who, item, at),
            Act::LetGo(item) => drop(self.let_go(item)),
            Act::Versus(on) => self.set_versus(on),
        }
    }

    /// `RenderFrame::place`: Shardfall's own code, or for another game its scene and the set in it.
    fn place_code(&self) -> u32 {
        if let Some(g) = &self.state.game {
            return g.place.code();
        }
        let name = self.state.scene.bytes().chain(*b"/").chain(self.set().bytes());
        name.fold(0x811c_9dc5, |h: u32, b| (h ^ b as u32).wrapping_mul(0x0100_0193))
    }

    /// An empty world for the next place to be built in, within this tick: the same random
    /// stream goes on, and entity ids are new, so nothing is mistaken for the old place's.
    pub(crate) fn elsewhere(&self) -> Sim {
        let mut fresh = Sim::empty(self.state.seed);
        fresh.config = self.config.clone();
        params::apply_map(&mut crate::world::ConfigRoot(&mut fresh.config), &self.state.world.saved_params);
        fresh.state.rng = self.state.rng.clone();
        fresh.state.entities.next = self.state.entities.next + 1;
        // (Who is first, and whether they play against each other, whatever the place.)
        let (to, from) = (&mut fresh.state.players, &self.state.players);
        (to.first, to.versus) = (from.first, from.versus);
        fresh
    }

    /// Goes on in `fresh` (made by `elsewhere`) from this tick.
    pub(crate) fn arrive(&mut self, mut fresh: Sim, scene: String) {
        let tick = self.state.tick;
        let bump = (tick + 1) << 20;
        for c in fresh.state.statics.chunks.values_mut() {
            std::sync::Arc::make_mut(c).version += bump;
        }
        fresh.state.tick = tick;
        fresh.state.scene = scene;
        // (Its settings come with it: nothing of the old place's is left to put back.)
        self.config = fresh.config.clone();
        self.state.world.saved_params.clear();
        fresh.state.overrides = fresh.overrides();
        self.restore(fresh.state);
    }

    /// Seconds of a tick.
    pub fn dt(&self) -> f32 {
        1.0 / self.config.tick_rate.hz() as f32
    }

    /// Seconds since the scene began.
    pub fn time(&self) -> f64 {
        self.state.tick as f64 * self.dt() as f64
    }

    /// The state, carrying exactly the prop definitions its placed copies use.
    pub fn snapshot(&self) -> SimState {
        let mut state = self.state.clone();
        state.rebuild_prop_defs();
        state.overrides = self.overrides();
        state
    }

    /// The world as it is, for what is tried next may turn out not to be possible.
    pub fn before(&self) -> Before {
        let acts = [self.history.acts.len(), self.recording.acts.len()];
        let (seen, tuned) = (self.seen.clone(), self.tuned.clone());
        Before { state: self.state.clone(), config: self.config.clone(), seen, tuned, acts }
    }

    /// What was tried wasn't possible: nothing of it has been. (Unless time has passed, or this is another
    /// place by now: that did happen.)
    pub fn undo(&mut self, b: Before) {
        if b.tick() == self.state.tick && b.same_place(&self.state) {
            (self.state, self.config) = (b.state, b.config);
            (self.seen, self.tuned) = (b.seen, b.tuned);
            self.history.acts.truncate(b.acts[0]);
            self.recording.acts.truncate(b.acts[1]);
        }
    }

    /// A tick broke off in the middle (a panic in a game's rules, caught): the world is at the beginning of
    /// that tick again, as played up to there. False where that isn't remembered.
    pub fn recover(&mut self) -> bool {
        (self.inside, self.replaying) = (false, false);
        let back = self.rewind_to(self.state.tick);
        if back {
            self.commit_rewind();
        }
        back
    }

    /// The world is as it was then, whatever has been since.
    pub fn put_back(&mut self, b: Before) {
        (self.inside, self.replaying) = (false, false);
        (self.state, self.config) = (b.state, b.config);
        self.pipeline = PhysicsPipeline::new();
        self.commit_rewind();
        (self.seen, self.tuned) = (b.seen, b.tuned);
        self.history.acts.truncate(b.acts[0]);
        self.recording.acts.truncate(b.acts[1]);
    }

    /// Goes back to a state. The settings stay as they are tuned now, but for what the rooms of
    /// the two moments change of them.
    pub fn restore(&mut self, s: SimState) {
        self.undo_overrides();
        self.state = s;
        let there = std::mem::take(&mut self.state.overrides);
        params::apply_map(&mut crate::world::ConfigRoot(&mut self.config), &there);
        self.state.rebuild_prop_defs();
        self.pipeline = PhysicsPipeline::new();
        self.seen = self.seen.is_some().then(|| self.config.clone());
    }

    /// The settings that rooms and pads have changed, as they are now.
    fn overrides(&self) -> ParamMap {
        if self.state.world.saved_params.is_empty() {
            return BTreeMap::new();
        }
        let mut config = self.config.clone();
        let mut root = crate::world::ConfigRoot(&mut config);
        let keys = self.state.world.saved_params.keys();
        keys.filter_map(|k| Some((k.clone(), params::get(&mut root, k)?))).collect()
    }

    /// Puts back what the place the player is in changed of the settings.
    fn undo_overrides(&mut self) {
        let saved = std::mem::take(&mut self.state.world.saved_params);
        params::apply_map(&mut crate::world::ConfigRoot(&mut self.config), &saved);
    }

    /// Puts a thing into the world (`Spawn::new(name, pos).visual(..)`), and returns its id.
    pub fn spawn(&mut self, s: Spawn) -> EntityId {
        if let Some(prop) = &s.prop {
            self.state.prop_defs.insert(&prop.definition);
        }
        let id = self.state.entities.alloc_id();
        let soft = s.soft.as_ref().map(|d| {
            let part = self.state.physics.insert_soft(d, s.pos, s.rot);
            if let Some(sb) = part.handle.and_then(|h| self.state.physics.soft_bodies.get_mut(h)) {
                let tag = entity_tag(id.0);
                let root = sb.root_body();
                if let Some(b) = self.state.physics.bodies.get(root) {
                    for c in b.colliders().to_vec() {
                        if let Some(col) = self.state.physics.colliders.get_mut(c) {
                            col.user_data = tag;
                        }
                    }
                }
            }
            part
        });
        let body = match s.body {
            _ if soft.is_some() => None,
            BodyKind::None => None,
            kind => {
                let builder = match kind {
                    BodyKind::Fixed => RigidBodyBuilder::fixed(),
                    BodyKind::Kinematic => RigidBodyBuilder::kinematic_velocity_based(),
                    _ => RigidBodyBuilder::dynamic(),
                }
                .pose(Pose::from_parts(s.pos, s.rot))
                .linear_damping(s.damping as Real)
                .angular_damping(s.damping as Real);
                let shape = s.visual.as_ref().map(|v| v.shape).unwrap_or(Shape::Sphere { radius: 0.25 });
                let collider = match &s.prop {
                    Some(prop) => prop.collider(),
                    None => Some(shape.collider()),
                };
                collider.map(|collider| {
                    let collider = collider
                        .density(s.density as Real)
                        .friction(s.friction as Real)
                        .restitution(s.restitution as Real)
                        .user_data(entity_tag(id.0));
                    let (b, _) = self.state.physics.insert(builder, collider);
                    b
                })
            }
        };
        self.state.entities.map.insert(
            id,
            Entity {
                id,
                name: if s.name.is_empty() { format!("entity{}", id.0) } else { s.name },
                pos: s.pos,
                rot: s.rot,
                body_kind: s.body,
                body,
                visual: s.visual,
                prop: s.prop,
                behavior: s.behavior,
                character: None,
                bomb: None,
                lifetime: s.lasting.map(|secs| (secs * self.config.tick_rate.hz() as f32).ceil().max(1.0) as u32),
                region: s.region.or(self.home_region()),
                material: crate::entity::Material {
                    density: s.density,
                    friction: s.friction,
                    restitution: s.restitution,
                    damping: s.damping,
                },
                hazard: s.hazard,
                soft,
                joints: Vec::new(),
                ai: None,
                vehicle: None,
                health: None,
            },
        );
        if self.state.entities.get(id).is_some_and(|e| e.prop.is_some()) {
            self.invalidate_prop_navigation();
        }
        if !self.replaying {
            self.events.push(SimEvent::Spawned { id, pos: s.pos });
        }
        id
    }

    /// Creates a character (kinematic capsule + puppet) standing at `feet`.
    pub fn spawn_character(&mut self, name: &str, feet: Vec3) -> EntityId {
        let id = self.state.entities.alloc_id();
        let ch = Character::new();
        let center = feet + Vec3::Y * (ch.height() * 0.5 + character::PLACE_LIFT);
        let b = self.character_body(id, center, ch.posture);
        self.state.entities.map.insert(
            id,
            Entity {
                id,
                name: name.to_string(),
                pos: center,
                rot: Quat::IDENTITY,
                body_kind: BodyKind::Kinematic,
                body: Some(b),
                visual: None,
                prop: None,
                behavior: Behavior::None,
                character: Some(Box::new(ch)),
                bomb: None,
                lifetime: None,
                region: self.home_region(),
                material: Default::default(),
                hazard: None,
                soft: None,
                joints: Vec::new(),
                ai: None,
                vehicle: None,
                health: None,
            },
        );
        id
    }

    /// Creates a non-player character with its own look and (optionally) a brain.
    pub fn spawn_npc(
        &mut self,
        name: &str,
        feet: Vec3,
        facing: f32,
        def: PuppetDef,
        ai: Option<crate::ai::Ai>,
        region: Option<crate::statics::RegionKey>,
    ) -> EntityId {
        let id = self.spawn_character(name, feet);
        let region = region.or(self.home_region());
        if let Some(e) = self.state.entities.get_mut(id) {
            e.region = region;
            e.ai = ai.map(Box::new);
            if let Some(ch) = &mut e.character {
                ch.facing = facing;
                ch.anim.facing = facing;
                ch.puppet = Some(std::sync::Arc::new(def));
            }
        }
        id
    }

    /// A character's kinematic capsule (when it is created or wakes up).
    pub(crate) fn character_body(&mut self, id: EntityId, center: Vec3, posture: character::Posture) -> RigidBodyHandle {
        let body = RigidBodyBuilder::kinematic_position_based().translation(center);
        let collider =
            ColliderBuilder::capsule_y(posture.half_height() as Real, RADIUS as Real).friction(0.0).user_data(entity_tag(id.0));
        self.state.physics.insert(body, collider.collision_groups(crate::physics::WALKERS)).0
    }

    /// Spawns the player at the scene's spawn point and makes the camera follow it.
    pub fn spawn_player(&mut self) -> EntityId {
        let id = self.spawn_character("player", self.state.spawn);
        self.state.player = Some(id);
        id
    }

    /// The plaza's stations, while the player is on the pavilion's plaza (not in a room or
    /// out in the wilderness).
    pub fn plaza_hud(&self) -> Option<crate::frame::PlazaHud> {
        let w = &self.state.world;
        if !w.enabled || w.current_room.is_some() || self.state.game.is_some() {
            return None;
        }
        let feet = self.feet(self.state.player?)?;
        let edge = crate::world::PLAZA_HALF + 4.0;
        (feet.x.abs() < edge && feet.z.abs() < edge).then(|| crate::frame::PlazaHud {
            near: crate::plaza::near(feet),
            feet,
            through: crate::plaza::in_rift(feet),
        })
    }

    /// Where an entity stands: a character's feet (its `pos` is the capsule's centre), else
    /// its position.
    pub fn feet(&self, id: EntityId) -> Option<Vec3> {
        let e = self.state.entities.get(id)?;
        Some(match &e.character {
            Some(c) => e.pos - Vec3::Y * c.height() * 0.5,
            None => e.pos,
        })
    }

    /// The (first) player's entity.
    pub fn player(&self) -> Option<&Entity> {
        self.state.player.and_then(|id| self.state.entities.get(id))
    }

    /// Takes a thing or a character out of the world; whether it was there.
    pub fn despawn(&mut self, id: EntityId) -> bool {
        self.note(|| Act::Remove(id));
        match self.state.entities.map.remove(&id) {
            Some(e) => {
                if e.prop.is_some() {
                    self.invalidate_prop_navigation();
                }
                if let Some(b) = e.body {
                    self.state.physics.remove_body(b);
                }
                if let Some(h) = e.soft.and_then(|s| s.handle) {
                    self.state.physics.remove_soft(h);
                }
                if self.state.player == Some(id) {
                    self.state.player = None;
                }
                true
            }
            None => false,
        }
    }

    /// Turns a thing: a tower's head toward its target, say (a character faces where it goes). For a game's
    /// `pre` and `post`.
    pub fn set_rotation(&mut self, id: EntityId, rot: Quat) -> bool {
        let Some(e) = self.state.entities.map.get_mut(&id).filter(|e| e.character.is_none()) else { return false };
        e.rot = rot;
        if let Some(b) = e.body.and_then(|h| self.state.physics.bodies.get_mut(h)) {
            b.set_rotation(rot, true);
            if b.is_kinematic() {
                b.set_next_kinematic_rotation(rot);
            }
        }
        true
    }

    /// Plays a motion clip ("SET/Clip"; `pav assets shelf=clip`) on a character, over how it moves by itself
    /// and in place of a performance of the level's (`[[npc]] clips`). Returns how long the clip takes
    /// (seconds); None without such a character or clip (a warning says which). For `pre` and `post`.
    pub fn play_clip(&mut self, id: EntityId, clip: &str, how: Motion) -> Option<f32> {
        let c = crate::clips::find_cached(clip);
        if c == 0 {
            let names = crate::clips::library().names();
            log::warn!("play_clip: {}", crate::issue::unknown("clip", clip, names.iter().map(String::as_str)));
            return None;
        }
        let Some(e) = self.state.entities.get_mut(id).filter(|e| e.character.is_some()) else {
            log::warn!("play_clip {clip}: {id:?} is no character");
            return None;
        };
        if let Some(ai) = e.ai.as_mut() {
            ai.perform = None;
        }
        let anim = &mut e.character.as_mut()?.anim;
        anim.set_action(crate::moves::MoveId::NONE, 0.0, 0.0, 1.0);
        if how == Motion::Loop {
            anim.play_clip(c, how.flags(), 1.0)
        } else {
            anim.replay_clip(c, how.flags(), 1.0)
        }
        crate::clips::with(c, |c| c.dur)
    }

    /// Ends what `play_clip` plays: the character moves by itself again.
    pub fn stop_clip(&mut self, id: EntityId) {
        if let Some(ch) = self.state.entities.get_mut(id).and_then(|e| e.character.as_mut()) {
            ch.anim.stop_clip();
        }
    }

    /// Moves an entity (teleport), resetting its velocity. For characters `pos` is the feet; one who rides gets
    /// out first (the vehicle stays where it is).
    pub fn set_position(&mut self, id: EntityId, pos: Vec3) -> bool {
        self.note(|| Act::Place(id, pos));
        if let Some(vid) = self.state.entities.get(id).and_then(|e| e.character.as_ref()).and_then(|c| c.riding) {
            // (One act, with all it does.)
            let inside = std::mem::replace(&mut self.inside, true);
            self.exit_vehicle(id, vid);
            self.inside = inside;
        }
        let Some(e) = self.state.entities.map.get_mut(&id) else { return false };
        let center = match &mut e.character {
            Some(ch) => {
                ch.vel = Vec3::ZERO;
                ch.impulse = Vec3::ZERO;
                ch.stun = 0.0;
                ch.roll = 0.0;
                ch.hang = None;
                ch.grid_target = None;
                ch.climbing = None;
                pos + Vec3::Y * (ch.height() * 0.5 + character::PLACE_LIFT)
            }
            None => pos,
        };
        e.pos = center;
        if self.state.player == Some(id) {
            self.state.focus = center;
        }
        if let Some(b) = e.body.and_then(|h| self.state.physics.bodies.get_mut(h)) {
            b.set_translation(center, true);
            if b.is_kinematic() {
                b.set_next_kinematic_translation(center);
            }
            b.set_linvel(Vector::ZERO, true);
            b.set_angvel(Vector::ZERO, true);
        }
        if e.prop.is_some() {
            self.invalidate_prop_navigation();
        }
        true
    }

    /// Advances one fixed tick, recording the input for rewind and replays.
    pub fn step(&mut self, input: &InputFrame) {
        let input = &input.plain();
        let dt = self.dt();
        match self.studio_mode() {
            crate::prop_preview::StudioMode::Animation => {
                if let Some(preview) = &mut self.state.animation_preview {
                    preview.advance(dt);
                }
                return;
            }
            crate::prop_preview::StudioMode::Prop => {
                if let Some(preview) = &mut self.state.prop_preview {
                    preview.advance(dt);
                }
                return;
            }
            crate::prop_preview::StudioMode::Creature => {
                if let Some(preview) = &mut self.state.creature_preview {
                    preview.advance(dt);
                }
                return;
            }
            crate::prop_preview::StudioMode::World => {}
        }
        let history = self.history.enabled && self.config.history_seconds > 0.0;
        if history {
            self.history.window = (self.config.history_seconds * self.config.tick_rate.hz() as f32) as u64;
            if self.history.stale || self.history.snapshots.is_empty() {
                self.history.keep(&self.state, &self.config, self.overrides());
            }
            self.history.inputs.push_back((self.state.tick, *input));
        }
        self.seen.get_or_insert_with(|| self.config.clone());
        self.noticed();
        if self.recording_goes_on() {
            self.forget_first_half();
            if self.recording.inputs.is_empty() {
                // (Every setting as it is now: what was changed before is in them.)
                self.recording.params = settings(&self.config);
                self.recording.acts.retain(|a| !matches!(a.1, Act::Set(_)));
            }
            self.recording.push(input);
        }
        self.inside = true;
        self.step_inner(input);
        self.inside = false;
        if self.seen.as_ref() != Some(&self.config) {
            self.seen = Some(self.config.clone());
        }
        if history && self.history.due(self.state.tick) {
            let _p = prof::scope("history");
            self.history.keep(&self.state, &self.config, self.overrides());
        }
    }

    /// Something else than inputs and `Act`s is changing the world (a tool spawns, gives...):
    /// going back later starts from after it.
    pub fn touch(&mut self) {
        self.history.stale = true;
    }

    /// Settings changed from outside since the last tick are remembered, and recorded.
    fn noticed(&mut self) {
        let Some(before) = self.seen.as_ref().filter(|c| **c != self.config).map(settings) else { return };
        let changed: ParamMap = settings(&self.config).into_iter().filter(|(k, v)| before.get(k) != Some(v)).collect();
        self.seen = Some(self.config.clone());
        self.tuned.extend(changed.clone());
        self.history.sets.push_back((self.state.tick, changed.clone()));
        self.record(Act::Set(changed));
    }

    /// In the pavilion, figures nobody is near stand still (they neither think nor move) until
    /// somebody comes: its rooms are full of them, and most are out of sight.
    fn rest_the_far(&mut self) {
        if !self.state.world.enabled {
            return;
        }
        let near: Vec<Vec3> = self.players().iter().filter_map(|p| self.state.entities.get(p.id)).map(|e| e.pos).collect();
        for e in self.state.entities.map.values_mut().filter(|e| e.ai.is_some()) {
            let Some(ch) = e.character.as_mut() else { continue };
            let d = near.iter().map(|p| Vec3::new(p.x - e.pos.x, 0.0, p.z - e.pos.z).length()).fold(f32::MAX, f32::min);
            ch.dormant = !near.is_empty() && d > if ch.dormant { FAR_FIGURES - 2.0 } else { FAR_FIGURES };
        }
    }

    fn step_inner(&mut self, input: &InputFrame) {
        // Hit-stop slows the whole world for a moment.
        let raw_dt = self.dt();
        let dt = raw_dt * self.game_time_scale();
        self.state.physics.params.dt = dt as Real;
        self.state.physics.gravity = Vector::new(0.0, -self.config.gravity as Real, 0.0);

        // Behaviours set this tick's velocities of moving objects; characters then move
        // (rapier's controller carries them with kinematic platforms) and the physics step
        // advances everything together.
        {
            let _p = prof::scope("behaviors");
            self.run_behaviors(dt);
        }

        // The game decides what the hero and its monsters do this tick.
        let mut events = Vec::new();
        let p = prof::scope("game_pre");
        self.state.players.first_input = *input;
        let mut game_inputs = self.game_pre(input, dt, &mut events);
        game_inputs.extend(self.play_pre(input, dt, &mut events));
        self.steer_others(&mut game_inputs);
        drop(p);

        // Getting in and out of vehicles (as the game has it: what it takes out of a player's input
        // isn't pressed).
        for p in self.players() {
            let own = if Some(p.id) == self.state.player { input } else { &p.input };
            self.vehicle_interact(p.id, game_inputs.get(&p.id).unwrap_or(own));
        }

        // Characters.
        self.rest_the_far();
        let p = prof::scope("characters");
        let ids: Vec<EntityId> =
            self.state.entities.iter().filter(|e| e.character.as_ref().is_some_and(|c| !c.dormant)).map(|e| e.id).collect();
        let mut actions = Vec::new();
        let idle = InputFrame::default();
        // (Everyone who plays: a brain minds the nearest.)
        let players: Vec<Vec3> = self.players().iter().filter_map(|p| self.feet(p.id)).collect();
        let all_feet: Vec<Vec3> =
            self.state.entities.iter().filter_map(|e| Some(e.pos - Vec3::Y * e.character.as_ref()?.height() * 0.5)).collect();
        let mut fallen = Vec::new();
        for id in ids {
            let npc_input: InputFrame;
            let inp = if let Some(gi) = game_inputs.get(&id) {
                gi
            } else if Some(id) == self.state.player {
                input
            } else {
                // Non-player characters: their brain drives them like a player would.
                let st = &mut self.state;
                match st.entities.map.get_mut(&id) {
                    Some(e) if e.ai.is_some() => {
                        let feet = e.pos - Vec3::Y * e.character.as_ref().map(|c| c.height() * 0.5).unwrap_or(0.0);
                        let ai = e.ai.as_mut().unwrap();
                        if feet.y < crate::course::FALL_LIMIT {
                            fallen.push((id, ai.home));
                        }
                        let near =
                            players.iter().copied().min_by(|a, b| a.distance_squared(feet).total_cmp(&b.distance_squared(feet)));
                        npc_input = ai.think(feet, near, &all_feet, &mut st.rng, dt);
                        if let (Some(f), Some(ch)) = (ai.rest_facing(), e.character.as_mut()) {
                            if ch.stun <= 0.0 {
                                ch.facing = f;
                            }
                        }
                        if let (Some(p), Some(ch)) = (ai.perform.as_mut(), e.character.as_mut()) {
                            p.tick(&mut ch.anim, dt, &self.config.anim);
                        }
                        &npc_input
                    }
                    _ => &idle,
                }
            };
            let own = self.state.entities.get(id).and_then(|e| e.character.as_ref()).and_then(|c| c.puppet.clone());
            character::tick(
                &mut self.state,
                id,
                inp,
                &self.config.movement,
                &self.config.bombs,
                own.as_deref().unwrap_or(&self.config.puppet),
                self.config.gravity,
                dt,
                &mut events,
                &mut actions,
            );
        }
        drop(p);
        for (id, home) in fallen {
            self.set_position(id, home);
        }
        self.update_guards(dt, &mut events);
        for a in actions {
            match a {
                Action::ThrowBomb { from, vel, owner } => {
                    self.throw_bomb(from, vel, owner);
                    events.push(SimEvent::Throw { pos: from });
                }
                Action::Hit { id, at, dir, knockback, respawn } => {
                    self.hit_character(id, at, dir, knockback, respawn, &mut events)
                }
                Action::Shoot { from, vel, owner } => {
                    self.state.projectiles.spawn(crate::projectile::Projectile {
                        pos: from,
                        vel,
                        radius: 0.09,
                        life: self.config.bombs.shot_range / vel.length().max(0.1),
                        color: Color::hex("#9ef0ff"),
                        knockback: 0.0,
                        gravity: 0.0,
                        owner: Some(owner),
                        team: crate::projectile::Team::Player,
                        damage: 1.0,
                    });
                    events.push(SimEvent::Shot { pos: from });
                }
            }
        }
        self.drive_vehicles(input, &game_inputs, dt);
        self.zone_props(dt);
        let collector = EventCollector::default();
        let p = prof::scope("physics");
        self.state.physics.step(&mut self.pipeline, &collector);
        self.sync_from_physics();
        drop(p);
        self.seat_riders();
        let contacts = collector.contacts.into_inner().unwrap_or_default();
        if !contacts.is_empty() {
            self.break_blocks(contacts, &mut events);
        }
        self.update_crumbles(dt, &mut events);

        // Bombs and debris.
        let mut blasts = Vec::new();
        let mut expired = Vec::new();
        let settle_after = self.config.bombs.fuse - self.config.bombs.flight_time - 0.05;
        for e in self.state.entities.map.values_mut() {
            if let Some(b) = &mut e.bomb {
                b.fuse -= dt;
                if b.fuse <= 0.0 {
                    blasts.push((e.id, e.pos, b.radius));
                } else if b.fuse < settle_after {
                    // After the throw arc, bombs stop where they landed instead of rolling away.
                    if let Some(body) = e.body.and_then(|h| self.state.physics.bodies.get_mut(h)) {
                        let v = body.linvel();
                        body.set_linvel(Vec3::new(v.x * 0.8, v.y, v.z * 0.8), false);
                        body.set_angvel(body.angvel() * 0.8, false);
                    }
                }
            }
            if let Some(l) = &mut e.lifetime {
                *l = l.saturating_sub(1);
                if *l == 0 {
                    expired.push(e.id);
                }
            }
        }
        for (id, pos, radius) in blasts {
            self.despawn(id);
            self.explode(pos, radius, &mut events);
        }
        for id in expired {
            self.despawn(id);
        }

        // Shootable things: sway, hit flash.
        self.update_health(dt);

        // Projectiles.
        if !self.state.projectiles.list.is_empty() {
            let hitbox = self.config.movement.hitbox;
            let targets: Vec<Target> = self
                .state
                .entities
                .iter()
                .filter_map(|e| {
                    let c = e.character.as_ref()?;
                    // (As large as they are drawn.)
                    let size = c.puppet.as_ref().map_or(1.0, |p| p.scale);
                    let radius = if self.plays(e.id) { hitbox } else { RADIUS * size };
                    Some(Target { id: e.id, feet: e.pos - Vec3::Y * c.height() * 0.5, height: c.height() * size, radius })
                })
                .collect();
            let enemies: Vec<crate::projectile::Enemy> = self
                .state
                .entities
                .iter()
                .filter(|e| e.health.is_some())
                .map(|e| match &e.character {
                    Some(c) => {
                        let size = c.puppet.as_ref().map_or(1.0, |p| p.scale);
                        let feet = e.pos - Vec3::Y * c.height() * 0.5;
                        crate::projectile::Enemy::body(e.id, feet, c.height() * size, 0.5 * size)
                    }
                    None => {
                        let r = e.visual.as_ref().map(|v| v.shape.half_extents().max_element()).unwrap_or(0.5);
                        crate::projectile::Enemy::ball(e.id, e.pos, r)
                    }
                })
                .collect();
            let physics = &self.state.physics;
            let entities = &self.state.entities;
            let out = self.state.projectiles.step(dt, &targets, &enemies, |from, dir, len, owner| {
                let ignore = owner.and_then(|id| entities.get(id)).and_then(|e| e.body);
                crate::projectile::static_hit(physics, from, dir, len, ignore)
            });
            for (id, at, dir, kb) in out.hits {
                self.hit_character(id, at, dir, kb, false, &mut events);
            }
            for (id, at, dmg) in out.damage {
                self.damage(id, at, dmg, &mut events);
            }
        }

        let p = prof::scope("game_post");
        self.game_post(dt, raw_dt, &mut events);
        self.play_post(dt, &mut events);
        self.hold_carried();
        self.play_travel(&mut events);
        self.game_travel(&mut events);
        drop(p);

        if let Some(p) = self.player() {
            self.state.focus = p.pos;
        }
        let p = prof::scope("zones");
        self.update_zones(&mut events);
        self.measure_feel(input);
        self.update_room_tracking(&mut events);
        drop(p);
        if self.state.tick.is_multiple_of(15) {
            let _p = prof::scope("streaming");
            self.update_streaming(2);
        }
        self.spend_inputs();
        self.state.tick += 1;
        let (now, dt) = (self.state.tick, self.dt());
        self.state.pops.retain(|p| (now - p.tick) as f32 * dt < crate::games::screen::Pop::LASTS);
        if !self.replaying {
            self.events.extend(events);
        }
    }

    fn measure_feel(&mut self, input: &InputFrame) {
        let Some(e) = self.player() else { return };
        let Some(ch) = e.character.as_ref() else { return };
        let (vel, grounded, feet) =
            (ch.vel, ch.grounded || ch.climbing.is_some() || ch.hang.is_some(), e.pos - Vec3::Y * ch.height() * 0.5);
        let dt = self.dt();
        let tick = self.state.tick;
        self.state.feel.update(tick, dt, input.move_dir, vel, feet, grounded);
    }

    fn throw_bomb(&mut self, from: Vec3, vel: Vec3, owner: EntityId) {
        let mut v = Visual::new(Shape::Sphere { radius: 0.2 }, Color::hex("#2b2d35"));
        v.look = Look::Lit;
        let id = self.spawn(Spawn::new("bomb", from).visual(v).body(BodyKind::Dynamic).restitution(0.15));
        if let Some(e) = self.state.entities.get_mut(id) {
            e.bomb = Some(Bomb { fuse: self.config.bombs.fuse, radius: self.config.bombs.radius, owner: Some(owner) });
            if let Some(b) = e.body.and_then(|h| self.state.physics.bodies.get_mut(h)) {
                b.set_linvel(vel, true);
                b.enable_ccd(true);
            }
        }
    }

    /// Removes destructible blocks in the radius, throws debris and pushes things away.
    pub fn explode(&mut self, pos: Vec3, radius: f32, events: &mut Vec<SimEvent>) {
        let hit = self.state.statics.blocks_in_sphere(pos, radius);
        let mut debris = Vec::new();
        for r in hit {
            if !self.state.statics.get(r).is_some_and(|b| b.has(block_flags::DESTRUCTIBLE)) {
                continue;
            }
            let st = &mut self.state;
            if let Some(b) = st.statics.destroy(&mut st.physics, r) {
                debris.push((b.center(), b.half(), b.color));
            }
        }
        for (c, half, color) in debris {
            let n = 3 + self.state.rng.below(3);
            for _ in 0..n {
                let rng = &mut self.state.rng;
                let off = Vec3::new(rng.range(-half.x, half.x), rng.range(-half.y, half.y), rng.range(-half.z, half.z));
                let size = Vec3::new(rng.range(0.08, 0.2), rng.range(0.06, 0.14), rng.range(0.08, 0.2));
                let out = (c + off - pos).normalize_or(Vec3::Y);
                let vel = out * rng.range(2.0, 6.0) + Vec3::Y * rng.range(1.0, 4.0);
                let life = (rng.range(2.5, 4.0) * self.config.tick_rate.hz() as f32) as u32;
                let rot = Quat::from_euler(glam::EulerRot::XYZ, rng.range(0.0, 3.0), rng.range(0.0, 3.0), 0.0);
                let id = self.spawn(
                    Spawn::new("~debris", c + off)
                        .visual(Visual::new(Shape::Box { half: size }, color))
                        .body(BodyKind::Dynamic)
                        .rot(rot),
                );
                if let Some(e) = self.state.entities.get_mut(id) {
                    e.lifetime = Some(life);
                    if let Some(b) = e.body.and_then(|h| self.state.physics.bodies.get_mut(h)) {
                        b.set_linvel(vel, true);
                    }
                }
            }
        }
        // Push props and characters.
        let push = self.config.bombs.push;
        let reach = radius * 2.5;
        for e in self.state.entities.map.values_mut() {
            let d = e.pos - pos;
            let dist = d.length();
            if dist > reach || e.bomb.is_some() {
                continue;
            }
            let fall = 1.0 - dist / reach;
            let dir = (d + Vec3::Y * 0.5).normalize_or(Vec3::Y);
            if let Some(h) = e.soft.as_ref().and_then(|s| s.handle) {
                // Soft bodies: every particle in reach gets kicked away from the blast.
                if let Some(sb) = self.state.physics.soft_bodies.get_mut(h) {
                    let pv: Vec<(Vec3, Vec3)> = sb.particle_positions().zip(sb.particle_velocities()).collect();
                    for (i, (p, v)) in pv.into_iter().enumerate() {
                        let d = p - pos;
                        let f = 1.0 - d.length() / reach;
                        if f > 0.0 {
                            sb.set_particle_velocity(i, v + (d + Vec3::Y * 0.5).normalize_or(Vec3::Y) * push * f);
                        }
                    }
                }
                continue;
            }
            if let Some(ch) = &mut e.character {
                ch.impulse += dir * push * fall;
                ch.stun = ch.stun.max(0.25 * fall);
                ch.hang = None;
                ch.anim.hit(dir, 0.5 + 1.5 * fall);
            } else if let Some(b) = e.body.and_then(|h| self.state.physics.bodies.get_mut(h)) {
                if b.is_dynamic() {
                    let m = b.mass();
                    b.apply_impulse(dir * push * fall * m, true);
                }
            }
        }
        self.state.physics.wake_near(pos, reach + 4.0);
        events.push(SimEvent::Explosion { pos, radius });
    }

    /// Runs `n` ticks with the same input.
    pub fn run(&mut self, n: u64, input: &InputFrame) {
        for _ in 0..n {
            self.step(input);
        }
    }

    /// Drops the waiting events `keep` says no to.
    pub fn retain_events(&mut self, keep: impl FnMut(&SimEvent) -> bool) {
        self.events.retain(keep);
    }

    /// Takes the events produced since the last call.
    pub fn drain_events(&mut self) -> Vec<SimEvent> {
        std::mem::take(&mut self.events)
    }

    // ------------------------------------------------------------------ time travel

    /// Shows the world as it was at `target` (restore + re-simulate, each tick with the settings it was played with).
    /// From there on they are as tuned now. The recorded future is kept until `commit_rewind`, so scrubbing forward
    /// again works. False when that is further back than is kept.
    pub fn rewind_to(&mut self, target: u64) -> bool {
        let Some(snap) = self.history.snapshots.iter().rev().find(|s| s.tick <= target).cloned() else { return false };
        let mut acts = self.history.acts.clone();
        acts.retain(|(t, _)| (snap.tick..=target).contains(t));
        let (mut sets, begun) = (self.history.sets.clone(), snap.tick);
        sets.retain(|(t, _)| (begun..target).contains(t));
        let now = self.tuning();
        self.restore(snap);
        if let Some((_, then)) = self.history.configs.iter().rev().find(|c| c.0 == begun) {
            self.config = then.clone();
        }
        self.replaying = true;
        while self.state.tick < target {
            let Some(input) = self.history.input_at(self.state.tick) else { break };
            while let Some((_, set)) = sets.pop_front_if(|(t, _)| *t <= self.state.tick) {
                self.retune(&set);
            }
            while let Some((_, a)) = acts.pop_front_if(|(t, _)| *t <= self.state.tick) {
                self.act(&a);
            }
            self.step_inner(&input);
        }
        // (And what was done at that tick, before the next: a snapshot of it has that too.)
        while let Some((_, a)) = acts.pop_front_if(|(t, _)| *t <= self.state.tick) {
            self.act(&a);
        }
        self.replaying = false;
        let then = self.tuning();
        for (key, value) in now.into_iter().filter(|(k, v)| then.get(k) != Some(v)) {
            // (What the place has set stays; outside it, it is the new.)
            match self.state.world.saved_params.get_mut(&key) {
                Some(outside) => *outside = value,
                None => self.retune(&BTreeMap::from([(key, value)])),
            }
        }
        self.seen = self.seen.is_some().then(|| self.config.clone());
        true
    }

    /// The settings as they are tuned, without what the place the player is in has changed of them.
    fn tuning(&self) -> ParamMap {
        let mut all = settings(&self.config);
        all.extend(self.state.world.saved_params.clone());
        all
    }

    /// Starts a new timeline from the current tick (drops the recorded future).
    pub fn commit_rewind(&mut self) {
        let t = self.state.tick;
        self.history.truncate_after(t);
        // (What is done at that tick from now on is not in the world kept there.)
        self.recording_mid = self.recording_mid.take().filter(|m| m.0 < t);
        // The replay recording restarts from scratch semantics: keep inputs up to `t`.
        // (Counted from where it began.)
        let keep = t.saturating_sub(self.recording_from);
        let mut r = Replay { inputs: Vec::new(), ..self.recording.clone() };
        self.recording.iter().take(keep as usize).for_each(|f| r.push(f));
        r.acts.retain(|a| a.0 <= keep);
        // The settings stay as they are tuned now, also where they were changed later than here.
        let now = settings(&self.config);
        let later = self.recording.acts.iter().filter(|a| a.0 > keep).filter_map(|a| match &a.1 {
            Act::Set(s) => Some(s.keys()),
            _ => None,
        });
        let stay: ParamMap = later.flatten().filter_map(|k| Some((k.clone(), now.get(k)?.clone()))).collect();
        if !stay.is_empty() {
            self.history.sets.push_back((t, stay.clone()));
            r.acts.push((keep, Act::Set(stay)));
        }
        self.recording = r;
    }

    /// The whole state with the settings, to go on from exactly here in another session.
    pub fn state_bytes(&self) -> Result<Vec<u8>> {
        self.saved().bytes()
    }

    fn saved(&self) -> Saved {
        Saved { params: settings(&self.config), tuned: self.tuned.clone(), state: self.snapshot() }
    }

    /// Goes on from `state_bytes`: state, settings, and a recording that begins here.
    pub fn load_bytes(&mut self, bytes: &[u8]) -> Result<()> {
        let saved: Saved = match ciborium::from_reader(bytes) {
            Ok(s) => s,
            // (A file from before the settings went along.)
            Err(_) => {
                let state = ciborium::from_reader(bytes).context("snapshot file is invalid or from another version")?;
                Saved { params: settings(&self.config), tuned: self.tuned.clone(), state }
            }
        };
        self.restore(saved.state);
        crate::arpg::mechanics::take_up(self);
        self.retune(&saved.params);
        (self.seen, self.tuned) = (Some(self.config.clone()), saved.tuned);
        self.history.clear();
        self.recording = Replay {
            scene: self.state.scene.clone(),
            seed: self.state.seed,
            from: Some(crate::history::to_base64(bytes)),
            ..Default::default()
        };
        self.recording_from = self.state.tick;
        (self.recording_base, self.recording_mid) = (None, None);
        Ok(())
    }

    pub fn save_state(&self, path: &Path) -> Result<()> {
        if let Some(d) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(d)?;
        }
        std::fs::write(path, self.state_bytes()?).with_context(|| format!("writing {}", path.display()))
    }

    pub fn load_state(&mut self, path: &Path) -> Result<()> {
        self.load_bytes(&std::fs::read(path).with_context(|| format!("reading {}", path.display()))?)
    }

    // ------------------------------------------------------------------ internals

    fn sync_from_physics(&mut self) {
        let ph = &self.state.physics;
        for e in self.state.entities.map.values_mut() {
            if let Some(b) = e.body.and_then(|h| ph.bodies.get(h)) {
                e.pos = b.translation();
                e.rot = *b.rotation();
            } else if let Some(sb) = e.soft.as_ref().and_then(|s| s.handle).and_then(|h| ph.soft_bodies.get(h)) {
                e.pos = sb.center_of_mass();
            }
        }
    }

    /// Adds a joint owned by `owner` (to `link.other`, or the world) and creates it now if both
    /// bodies exist.
    pub fn add_joint(&mut self, owner: EntityId, link: crate::joints::JointLink) -> bool {
        let Some(a) = self.state.entities.get(owner).and_then(|e| e.body) else { return false };
        let b = match link.other {
            Some(o) => match self.state.entities.get(o).and_then(|e| e.body) {
                Some(b) => Some(b),
                None => return false,
            },
            None => None,
        };
        self.state.physics.insert_joint(a, b, &link);
        if let Some(e) = self.state.entities.get_mut(owner) {
            e.joints.push(link);
        }
        true
    }

    /// Recreates the joints of the given entities (after their region wakes up).
    pub(crate) fn restore_joints(&mut self, ids: &[EntityId]) {
        for id in ids {
            let Some(e) = self.state.entities.get(*id) else { continue };
            let Some(a) = e.body else { continue };
            for link in e.joints.clone() {
                let b = match link.other {
                    Some(o) => match self.state.entities.get(o).and_then(|x| x.body) {
                        Some(b) => Some(b),
                        None => continue,
                    },
                    None => None,
                };
                self.state.physics.insert_joint(a, b, &link);
            }
        }
    }

    /// What is heard all the time where the player is: the music, how intense, the echo.
    pub fn ambience(&self) -> crate::frame::Ambience {
        match &self.state.game {
            Some(g) => g.ambience(self),
            None => {
                let level = self.state.world.scenery().and_then(|s| s.def.sound.clone()).unwrap_or_default();
                match &self.state.play {
                    Some(game) => game.ambience(self, level),
                    None => level,
                }
            }
        }
    }

    /// What is to be seen now: `frame().hud.screen` is a game's own screen, for tests.
    pub fn frame(&mut self) -> RenderFrame {
        let mut f = self.seen_now();
        // Split screen: everybody at this machine has eyes of their own. (In a shared world each has a screen.)
        if self.viewer.is_none() && f.hud.screen.as_ref().is_some_and(|s| s.split) {
            for seat in self.players().into_iter().map(|p| p.seat) {
                if seat == self.state.players.first {
                    continue;
                }
                self.viewer = Some(seat);
                f.beside.push((seat, RenderFrame { events: Vec::new(), ..self.seen_now() }));
            }
            self.viewer = None;
        }
        f
    }

    fn seen_now(&mut self) -> RenderFrame {
        if *self.config_arc != self.config {
            self.config_arc = std::sync::Arc::new(self.config.clone());
        }
        match self.studio_mode() {
            crate::prop_preview::StudioMode::Animation => {
                if let Some(preview) = &self.state.animation_preview {
                    return preview.frame(self.config_arc.clone(), self.dt(), self.live_edit_ticket);
                }
            }
            crate::prop_preview::StudioMode::Prop => {
                if let Some(preview) = &self.state.prop_preview {
                    return preview.frame(self.config_arc.clone(), self.dt(), self.live_edit_ticket);
                }
            }
            crate::prop_preview::StudioMode::Creature => {
                return match &self.state.creature_preview {
                    Some(preview) => preview.frame(self.config_arc.clone(), self.dt(), self.live_edit_ticket),
                    None => crate::creature_preview::empty_frame(self.config_arc.clone(), self.dt(), self.live_edit_ticket),
                };
            }
            crate::prop_preview::StudioMode::World => {}
        }
        let scenery = self.state.world.scenery();
        let room = scenery.clone().filter(|_| self.state.world.current_room.is_some());
        let c = &self.state.courses;
        // (By seat: a hero is another entity on every level.)
        let viewer = match &self.state.game {
            Some(g) => self.viewer.and_then(|v| g.party.iter().find(|m| m.seat == v)?.id),
            None => self.me().filter(|id| Some(*id) != self.state.player),
        };
        let viewer_pos = viewer.and_then(|v| self.state.entities.get(v)).map(|e| e.pos);
        let invuln = match viewer.filter(|_| viewer_pos.is_some()) {
            Some(v) => self.state.entities.get(v).and_then(|e| e.character.as_ref()).map(|c| c.invuln).unwrap_or(0.0),
            None => self.player().and_then(|p| p.character.as_ref()).map(|c| c.invuln).unwrap_or(0.0),
        };
        let (screen, score) = self.play_screen();
        let hud = crate::frame::HudFrame {
            course: c.hud(self.state.tick, self.dt()),
            last_result: c.last.clone(),
            message: c.message.clone(),
            feel: self.state.feel.report,
            cue: c.cue(),
            cue_serial: c.cue_serial,
            invuln,
            model: crate::params::ChoiceParam::name(self.config.movement.model).to_string(),
            physics: self.physics_stats(),
            view: c.view.clone(),
            view_serial: c.view_serial,
            boss: self.boss_bar(),
            foe_near: self.foe_near(FOE_REACH),
            pad_note: c.pad_note.clone(),
            play: self.play().map(|g| g.key()),
            lines: self.play_hud(),
            prompts: self.play_prompts(),
            screen,
            score,
            over: self.outcome() != crate::games::Outcome::Playing,
            plaza: self.plaza_hud(),
            drive: self.drive_hud(),
        };
        RenderFrame {
            place: self.place_code(),
            tick: self.state.tick,
            time: self.time(),
            dt: self.dt(),
            live_edit_ticket: self.live_edit_ticket,
            ambience: self.ambience(),
            objects: self
                .state
                .entities
                .iter()
                // (A level's sleepers are in the dark; the pavilion's stand where they were.)
                .filter(|e| self.state.world.enabled || !e.character.as_ref().is_some_and(|c| c.dormant))
                .filter_map(|e| {
                    // (A rider is seen where its seat is in the open.)
                    let ride = e.character.as_ref().and_then(|c| c.riding).and_then(|v| self.state.entities.get(v));
                    let sits = ride.is_some_and(|v| v.vehicle.as_ref().is_some_and(|v| v.sitting(e.id).is_some()));
                    let puppet = e.character.as_ref().filter(|c| c.riding.is_none() || sits).map(|c| PuppetFrame {
                        state: c.anim,
                        feet_offset: c.height() * 0.5,
                        def: c.puppet.clone(),
                        rig: c.rig.as_ref().map(|r| r.view()),
                        tint: self.state.game.as_ref().and_then(|g| g.tint(e.id)),
                        lean: ride.map(|v| v.rot * Quat::from_rotation_y(-c.facing)),
                    });
                    if e.visual.is_none() && puppet.is_none() {
                        return None;
                    }
                    let mut visual = e.visual.clone().unwrap_or(Visual::new(Shape::Sphere { radius: 0.0 }, Color::WHITE));
                    if e.health.as_ref().is_some_and(|h| h.flash > 0.0) {
                        // Hit flash.
                        visual.color = Color::WHITE;
                        visual.emissive = visual.emissive.max(0.45);
                    }
                    let pulse = e.bomb.as_ref().map(|b| b.fuse).unwrap_or(-1.0);
                    let soft = e.soft.as_ref().and_then(|s| {
                        let h = s.handle?;
                        let radius = match &s.def.shape {
                            crate::softbody::SoftShape::Rope { radius, .. } => *radius,
                            _ => 0.0,
                        };
                        Some(crate::frame::SoftView {
                            points: self.state.physics.soft_positions(h),
                            surface: s.surface.clone(),
                            segments: s.segments.clone(),
                            radius,
                            two_sided: matches!(s.def.shape, crate::softbody::SoftShape::Cloth { .. }),
                        })
                    });
                    let vehicle = e.vehicle.as_ref().map(|v| v.view());
                    let cone = self.guard_cone(e);
                    let scenery = e.character.is_none()
                        && matches!(e.body_kind, BodyKind::None | BodyKind::Fixed)
                        && matches!(e.behavior, Behavior::None)
                        && e.bomb.is_none()
                        && e.health.is_none()
                        && e.vehicle.is_none()
                        && e.soft.is_none()
                        && e.lifetime.is_none()
                        && !self.state.carried.contains_key(&e.id)
                        && !self.state.game.as_ref().is_some_and(|g| g.actors.contains_key(&e.id));
                    Some(RenderObject {
                        id: e.id,
                        pos: e.pos,
                        rot: e.rot,
                        visual,
                        prop: e.prop.as_ref().map(|p| p.frame()),
                        puppet,
                        pulse,
                        soft,
                        vehicle,
                        cone,
                        scenery,
                    })
                })
                .collect(),
            statics: self.state.statics.clone(),
            focus: viewer_pos.unwrap_or(self.state.focus),
            focus_is_player: self.state.player.is_some() || viewer_pos.is_some(),
            player: if viewer_pos.is_some() { viewer } else { self.state.player },
            seats: self.seats(),
            puppet_def: self.config.puppet.clone(),
            room,
            scenery,
            config: self.config_arc.clone(),
            events: self.events.clone(),
            projectiles: self
                .state
                .projectiles
                .list
                .iter()
                .map(|p| crate::frame::ProjectileView { pos: p.pos, vel: p.vel, radius: p.radius, color: p.color })
                .collect(),
            hud,
            game: self.state.game.as_ref().map(|g| std::sync::Arc::new(g.frame_for(self, self.viewer))),
            animation_preview: None,
            studio_mode: crate::prop_preview::StudioMode::World,
            prop_preview: None,
            creature_preview: None,
            creature: None,
            beside: Vec::new(),
        }
    }

    /// Counts for the physics overlay.
    pub fn physics_stats(&self) -> crate::frame::PhysicsStats {
        let ph = &self.state.physics;
        let (mut dynamic, mut sleeping) = (0, 0);
        for (_, b) in ph.bodies.iter() {
            if b.is_dynamic() {
                dynamic += 1;
                if b.is_sleeping() {
                    sleeping += 1;
                }
            }
        }
        crate::frame::PhysicsStats {
            dynamic,
            sleeping,
            colliders: ph.colliders.len(),
            joints: ph.impulse_joints.len(),
            soft_bodies: ph.soft_bodies.len(),
            particles: ph.soft_bodies.iter().map(|(_, s)| s.num_particles()).sum(),
            contacts: ph.narrow_phase.contact_pairs().filter(|p| p.has_any_active_contact()).count(),
            projectiles: self.state.projectiles.list.len(),
        }
    }

    /// Hash of the gameplay state, for repeatability checks: the tick, the random numbers, every
    /// entity, rigid and soft bodies (pose and velocity), the level's blocks and baked props,
    /// projectiles, courses, signals, crumbling tiles and the game (hero, items, gold, monsters,
    /// or a `games` game's own state).
    /// Two runs that hash the same played out the same.
    pub fn state_hash(&self) -> u64 {
        let s = &self.state;
        let mut h = Fnv::default();
        h.u64(s.tick);
        h.data(&s.rng);
        h.data(&s.entities);
        for (_, b) in s.physics.bodies.iter() {
            h.floats(&b.translation().to_array());
            h.floats(&b.rotation().to_array());
            h.floats(&b.linvel().to_array());
            h.floats(&b.angvel().to_array());
        }
        for (_, sb) in s.physics.soft_bodies.iter() {
            for (p, v) in sb.particle_positions().zip(sb.particle_velocities()) {
                h.floats(&p.to_array());
                h.floats(&v.to_array());
            }
        }
        // (Where every block is: a level drawn differently is another world, whatever it holds.)
        for b in s.statics.chunks.values().flat_map(|c| &c.blocks) {
            h.floats(&b.min.to_array());
            h.floats(&b.max.to_array());
            h.u64(b.flags as u64 | (b.alive as u64) << 32);
        }
        h.u64(s.statics.prop_count() as u64);
        h.data(&s.projectiles);
        h.data(&s.courses);
        h.data(&s.signals);
        h.data(&s.crumbles);
        h.data(&s.game);
        h.data(&s.play);
        h.data(&s.players);
        h.data(&s.carried.iter().collect::<Vec<_>>());
        // (Places that sleep as well: whoever went on left them as they are, and comes back to that.)
        h.u64(s.world.current_room.map_or(0, |r| r as u64 + 1));
        h.data(&s.world.dormant_entities.iter().collect::<Vec<_>>());
        h.0
    }

    /// A hash of a hook game's own state alone.
    pub(crate) fn play_hash(&self) -> u64 {
        let mut h = Fnv::default();
        h.data(&self.state.play);
        h.0
    }

    /// The world on its own, to be played on apart from this one: no past, no recording.
    pub(crate) fn apart(&self) -> Sim {
        let mut s = Sim::empty(self.state.seed);
        s.config = self.config.clone();
        s.viewer = self.viewer;
        s.state = self.state.clone();
        s
    }

    /// One tick of it with everybody's input by seat.
    pub(crate) fn step_apart(&mut self, inputs: &[(u32, InputFrame)]) -> Vec<SimEvent> {
        let first = self.hand_out(inputs);
        self.step_inner(&first);
        self.drain_events()
    }
}

/// 64-bit FNV-1a over everything written to it.
struct Fnv(u64);

impl Default for Fnv {
    fn default() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
}

impl Fnv {
    fn u64(&mut self, x: u64) {
        for b in x.to_le_bytes() {
            self.byte(b);
        }
    }

    fn floats(&mut self, fs: &[f32]) {
        for f in fs {
            for b in f.to_bits().to_le_bytes() {
                self.byte(b);
            }
        }
    }

    /// Mixes in a value's serialized form (the same CBOR that snapshot files use; the state
    /// keeps its maps ordered, so the bytes are the same every run).
    fn data<T: Serialize + ?Sized>(&mut self, value: &T) {
        // Writing into the hash can't fail, and every state type serializes.
        let _ = ciborium::into_writer(value, &mut *self);
    }

    fn byte(&mut self, b: u8) {
        self.0 ^= b as u64;
        self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
    }
}

impl std::io::Write for Fnv {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        for &b in buf {
            self.byte(b);
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
