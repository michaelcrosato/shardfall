//! The starter game, and the template for a new one: collect every shard while slimes chase
//! you round the walls. Three lives; a slime's touch sends you back to the start. It has a
//! HUD and a menu of its own, keeps the best time, and can be played in rounds on 52in1, up to
//! four together in one world too: its rules go over everyone who plays (`sim.players()`).
//!
//! To start a game of your own, copy this file and `starter.toml` to `<key>.rs` and
//! `<key>.toml`, change `KEY`, add its line to `GAMES` in `mod.rs`, then change the rules.
//! `docs/MAKE_A_GAME.md` walks through it.

use std::collections::BTreeMap;
use std::sync::Arc;

use anyhow::{Context, Result, anyhow, ensure};
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::players::seat_color;
use super::screen::{Anchor, Draw, Place};
use super::{Game, GameBox, Outcome, Screen};
use crate::color::Color;
use crate::entity::{Behavior, EntityId, Spawn};
use crate::frame::{Ambience, SimEvent};
use crate::input::InputFrame;
use crate::nav::NavGrid;
use crate::room::RoomDef;
use crate::shape::{Shape, Visual};
use crate::sim::Sim;

/// The level, a room file, built in (the browser has no files). Running from the repository,
/// `level_text` reads the file on disk instead, so an edit shows at the next `load`.
const LEVEL: &str = include_str!("starter.toml");

/// The rules' numbers: the level's `[game]` table, each with a default, so balancing is an
/// edit to the level and a `load` (no rebuild).
#[derive(Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Rules {
    pub lives: u32,
    /// Slime speed as a fraction of a walker's top speed (each slime gets ±15%, from the seed).
    pub slime_speed: f32,
    /// Slimes chase a player within this walking distance (m).
    pub slime_sight: f32,
    /// Feet closer than this (m) catch the player.
    pub catch: f32,
    /// Feet closer than this (m) to a shard pick it up.
    pub pick: f32,
    /// Seconds the player is safe at the start and after a catch.
    pub grace: f32,
    /// Friends at one machine each have a picture of their own (`Screen::split`), and not one with everybody in it.
    pub split: bool,
}

impl Default for Rules {
    fn default() -> Self {
        Self { lives: 3, slime_speed: 0.5, slime_sight: 9.0, catch: 0.8, pick: 0.9, grace: 2.0, split: false }
    }
}

impl Rules {
    /// Numbers the rules can't be played with: `load` and `room_check` say so.
    fn check(&self) -> Result<()> {
        ensure!(self.lives >= 1, "lives = {}: at least 1", self.lives);
        ensure!((0.0..=3.0).contains(&self.slime_speed), "slime_speed = {}: 0 to 3", self.slime_speed);
        ensure!(self.pick > 0.0 && self.catch > 0.0, "pick and catch: more than 0");
        Ok(())
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Starter {
    pub rules: Rules,
    /// Shards still on the floor.
    pub shards: Vec<EntityId>,
    pub total: usize,
    pub slimes: Vec<EntityId>,
    /// Each slime's start (feet) and speed.
    pub homes: Vec<Vec3>,
    pub speeds: Vec<f32>,
    /// Everyone's together.
    pub lives: u32,
    /// Shards each player has picked up, by seat.
    pub picked: BTreeMap<u32, usize>,
    /// Seconds the players are still safe from slimes.
    pub grace: f32,
    pub time: f32,
    /// The fastest win so far (`keep`).
    pub best: Option<f32>,
    pub outcome: Outcome,
    /// The walkable grid. It follows from the level alone, so it isn't saved: rebuilt when
    /// missing (after a snapshot load).
    #[serde(skip)]
    nav: Option<Arc<NavGrid>>,
}

/// Builds the level, places the shards on its `shard` markers and starts the game.
pub fn build(sim: &mut Sim, _rest: Option<&str>) -> Result<()> {
    let def = RoomDef::parse(&super::level_text(Starter::KEY, LEVEL)).map_err(|e| anyhow!("starter.toml: {e}"))?;
    let rules: Rules = toml::Value::Table(def.game.clone()).try_into().map_err(|e| anyhow!("starter.toml [game]: {e}"))?;
    rules.check().context("starter.toml [game]")?;
    crate::scenes::build_standalone_room(sim, Starter::KEY, def);
    let mut shards = Vec::new();
    for at in crate::scenes::markers(sim, "shard") {
        let mut look = Visual::new(Shape::Box { half: Vec3::splat(0.2) }, Color::hex("#7fe3ff"));
        look.emissive = 0.8;
        let shard = Spawn::new("shard", at + Vec3::Y * 0.7).visual(look).behavior(Behavior::Spin { speed: 2.5 });
        shards.push(sim.spawn(shard));
    }
    // Slimes come from the level's [[npc]] entries; the game drives them.
    let slimes: Vec<EntityId> = sim.state.entities.iter().filter(|e| e.name == "slime").map(|e| e.id).collect();
    let homes = slimes.iter().filter_map(|&id| sim.feet(id)).collect();
    // Randomness comes from the sim's seeded generator, so a seed always plays the same.
    let speeds = slimes.iter().map(|_| rules.slime_speed * sim.state.rng.range(0.85, 1.15)).collect();
    let game = Starter {
        total: shards.len(),
        shards,
        slimes,
        homes,
        speeds,
        lives: rules.lives,
        picked: BTreeMap::new(),
        grace: rules.grace,
        rules,
        time: 0.0,
        best: None,
        outcome: Outcome::Playing,
        nav: None,
    };
    sim.state.play = Some(GameBox::new(game));
    Ok(())
}

impl Game for Starter {
    const KEY: &'static str = "starter";
    const SEATS: u32 = 4;

    /// Another player brings another life.
    fn join(&mut self, sim: &mut Sim, seat: u32) -> Option<EntityId> {
        self.lives += 1;
        Some(sim.spawn_beside(seat))
    }

    fn pre(
        &mut self,
        sim: &mut Sim,
        _input: &InputFrame,
        _dt: f32,
        _events: &mut Vec<SimEvent>,
    ) -> BTreeMap<EntityId, InputFrame> {
        let mut out = BTreeMap::new();
        let players = sim.players();
        if self.outcome != Outcome::Playing {
            // Decided: everyone stands still, and the menu's first row plays again.
            if players.iter().any(|p| p.input.raw.choice == 1) {
                sim.play_scene(None);
            }
            for id in players.iter().map(|p| p.id).chain(self.slimes.iter().copied()) {
                out.insert(id, InputFrame::default());
            }
            return out;
        }
        if self.nav.is_none() {
            self.nav = NavGrid::for_room(sim).map(Arc::new);
        }
        let Some(nav) = self.nav.clone() else { return out };
        // A flow field toward each player steers the slimes round the walls, each to the nearest.
        let prey = players.iter().filter(|_| self.grace <= 0.0).filter_map(|p| sim.feet(p.id));
        let fields: Vec<_> = prey.filter_map(|p| nav.flow(p, self.rules.slime_sight)).collect();
        for (&id, &speed) in self.slimes.iter().zip(&self.speeds) {
            let mut input = InputFrame::default();
            if let Some(at) = sim.feet(id) {
                let far = |f: &&crate::nav::FlowField| f.distance(&nav, at).unwrap_or(f32::MAX);
                let near = fields.iter().min_by(|a, b| far(a).total_cmp(&far(b)));
                if let Some(d) = near.and_then(|f| f.dir(&nav, at)) {
                    input.move_dir = Vec2::new(d.x, d.z) * speed;
                }
            }
            out.insert(id, input);
        }
        out
    }

    fn post(&mut self, sim: &mut Sim, dt: f32, events: &mut Vec<SimEvent>) {
        if self.outcome != Outcome::Playing {
            return;
        }
        self.time += dt;
        self.grace = (self.grace - dt).max(0.0);
        for player in sim.players() {
            self.play(sim, player.seat, player.id, events);
            if self.outcome != Outcome::Playing {
                return;
            }
        }
    }

    /// The HUD (shards, lives, the way to the nearest shard) and, at the end, the menu.
    fn screen(&self, sim: &Sim) -> Screen {
        let mut s = Screen { split: self.rules.split, ..Default::default() };
        let (got, total) = (self.total - self.shards.len(), self.total);
        s.text(Anchor::TopLeft, 18.0, 12.0, 26.0, format!("Shards {got} / {total}")).title().color("#9fe8ff");
        for i in (0..self.rules.lives.max(self.lives)).filter(|_| !sim.state.players.versus) {
            let left = i < self.lives;
            let dot = Place::Screen(Anchor::TopLeft, 28.0 + 26.0 * i as f32, 62.0);
            s.add(dot, Draw::Circle { r: 9.0 }).color(if left { "#ff6b6b" } else { "#00000080" });
        }
        s.text(Anchor::TopRight, -18.0, 14.0, 20.0, format!("{:.1} s", self.time));
        // Several: what each has picked up, in their colour.
        let players = sim.players();
        for (k, p) in players.iter().enumerate().filter(|_| players.len() > 1) {
            let y = 52.0 + 26.0 * k as f32;
            s.add(Place::Screen(Anchor::TopRight, -58.0, y + 11.0), Draw::Circle { r: 8.0 }).color(seat_color(p.seat));
            s.text(Anchor::TopRight, -18.0, y, 18.0, self.picked_by(p.seat).to_string());
        }
        let me = sim.me().and_then(|id| sim.feet(id)).unwrap_or_default();
        let near = |e: &&crate::entity::Entity| (e.pos - me).length_squared();
        let shards = self.shards.iter().filter_map(|&id| sim.state.entities.get(id));
        if let Some(e) = shards.min_by(|a, b| near(a).total_cmp(&near(b))) {
            s.arrow(e.pos).color("#9fe8ff");
        }
        let best = self.best.map(|b| format!("Best: {b:.1} s")).unwrap_or_default();
        match self.outcome {
            Outcome::Playing => {}
            Outcome::Won => s.menu(format!("All shards in {:.1} s!", self.time), best, ["Play again"]),
            Outcome::Lost => s.menu("Caught!", best, ["Try again"]),
        }
        s
    }

    /// The nearer a slime, the more of the music plays.
    fn ambience(&self, sim: &Sim, level: Ambience) -> Ambience {
        let me = sim.me().and_then(|id| sim.feet(id)).filter(|_| self.outcome == Outcome::Playing);
        let slimes = self.slimes.iter().filter_map(|&id| sim.feet(id));
        let near = me.map_or(f32::MAX, |p| slimes.map(|s| flat(s - p)).fold(f32::MAX, f32::min));
        Ambience { intensity: (1.0 - (near - 2.0) / 7.0).clamp(0.0, 1.0), ..level }
    }

    fn prompts(&self, _sim: &Sim) -> Vec<(&'static str, String)> {
        if self.outcome != Outcome::Playing {
            return Vec::new();
        }
        vec![("move", "Collect the shards, keep clear of the slimes".to_string())]
    }

    fn keep(&self) -> Option<serde_json::Value> {
        self.best.map(|b| json!({ "best": round(b) }))
    }

    fn restore(&mut self, kept: &serde_json::Value) {
        self.best = kept["best"].as_f64().map(|b| b as f32);
    }

    /// In a round on 52in1: every shard counts, and the sooner the last one the better. Against
    /// each other in one world, one's own shards.
    fn score(&self, sim: &Sim) -> Option<(f64, String)> {
        if sim.state.players.versus {
            let mine = self.picked_by(sim.my_seat());
            return Some((mine as f64, format!("{mine} shards")));
        }
        let got = self.total - self.shards.len();
        let speed = if self.outcome == Outcome::Won { (1000.0 / self.time.max(1.0)) as f64 } else { 0.0 };
        Some((got as f64 * 100.0 + speed.round(), format!("{got} shards")))
    }

    fn status(&self, sim: &Sim) -> serde_json::Value {
        let xz = |id: EntityId| sim.feet(id).map(|f| [round(f.x), round(f.z)]);
        json!({
            "outcome": self.outcome,
            "time": round(self.time),
            "shards_left": self.shards.len(),
            "total": self.total,
            "lives": self.lives,
            "grace": round(self.grace),
            "player": sim.state.player.and_then(xz),
            "players": sim.players().iter().map(|p| json!({ "seat": p.seat, "at": xz(p.id), "shards": self.picked_by(p.seat) })).collect::<Vec<_>>(),
            "shards": self.shards.iter().filter_map(|&id| sim.state.entities.get(id).map(|e| [round(e.pos.x), round(e.pos.z)])).collect::<Vec<_>>(),
            "slimes": self.slimes.iter().filter_map(|&id| xz(id)).collect::<Vec<_>>(),
        })
    }

    fn outcome(&self) -> Outcome {
        self.outcome
    }

    /// Takes the shortest walk to a shard that keeps clear of slimes (cells near them count
    /// as walls); with every shard cut off, makes for the reachable spot farthest from them.
    fn bot(&mut self, sim: &Sim) -> InputFrame {
        let mut input = InputFrame::default();
        let Some(p) = sim.me().and_then(|id| sim.feet(id)) else { return input };
        let Some(mut grid) = self.nav.as_deref().cloned().or_else(|| NavGrid::for_room(sim)) else { return input };
        let slimes: Vec<Vec3> = self.slimes.iter().filter_map(|&id| sim.feet(id)).collect();
        if self.grace < 0.5 {
            for i in 0..grid.blocked.len() {
                if slimes.iter().any(|&s| flat(grid.center(i) - s) < 1.8) {
                    grid.blocked[i] = true;
                }
            }
        }
        let paths = self.shards.iter().filter_map(|&id| sim.state.entities.get(id)).filter_map(|e| grid.path(p, e.pos));
        let path = paths.min_by(|a, b| length(p, a).total_cmp(&length(p, b))).or_else(|| {
            let clearance = |i: usize| slimes.iter().map(|&s| flat(grid.center(i) - s)).fold(f32::MAX, f32::min);
            let reach = grid.flow(p, 6.0)?;
            let safest = (0..grid.blocked.len())
                .filter(|&i| reach.dist[i].is_finite())
                .max_by(|&a, &b| clearance(a).total_cmp(&clearance(b)))?;
            grid.path(p, grid.center(safest))
        });
        input.move_dir = path.map(|path| flat_dir(path[0] - p)).unwrap_or_default();
        input
    }
}

impl Starter {
    fn picked_by(&self, seat: u32) -> usize {
        self.picked.get(&seat).copied().unwrap_or(0)
    }

    /// The rules for one player: the shards they reach, the slimes that reach them.
    fn play(&mut self, sim: &mut Sim, seat: u32, id: EntityId, events: &mut Vec<SimEvent>) {
        let Some(p) = sim.feet(id) else { return };

        // Shards: walk over one to pick it up.
        let near: Vec<(EntityId, Vec3)> = self
            .shards
            .iter()
            .filter_map(|&id| sim.state.entities.get(id).map(|e| (id, e.pos)))
            .filter(|(_, at)| flat(*at - p) < self.rules.pick)
            .collect();
        for (shard, at) in near {
            self.shards.retain(|&s| s != shard);
            *self.picked.entry(seat).or_default() += 1;
            sim.despawn(shard);
            events.push(SimEvent::Coin { pos: at });
            let left = self.shards.len();
            sim.say(if left == 1 { "1 shard to go".to_string() } else { format!("{left} shards to go") });
        }
        if self.shards.is_empty() {
            self.outcome = Outcome::Won;
            // (The best time is one player's alone.)
            if sim.players().len() == 1 {
                self.best = Some(self.best.map_or(self.time, |b| b.min(self.time)));
            }
            events.push(SimEvent::sound("course.finish", p));
            return;
        }

        // Slimes: a touch costs a life and sends the player, and every slime, back to the start.
        // (Players against each other lose only the way they had come: with lives they share, the
        // one ahead could end the match by getting caught.)
        let catch = self.rules.catch;
        let caught = self.grace <= 0.0 && self.slimes.iter().any(|&id| sim.feet(id).is_some_and(|s| flat(s - p) < catch));
        if caught {
            events.push(SimEvent::Hit { pos: p + Vec3::Y, strength: 1.0, target: Some(id) });
            if !sim.state.players.versus {
                self.lives -= 1;
                if self.lives == 0 {
                    self.outcome = Outcome::Lost;
                    return;
                }
                sim.say(format!("Caught! {} lives left", self.lives));
            }
            let spawn = sim.state.spawn;
            sim.set_position(id, spawn);
            for (&id, &home) in self.slimes.iter().zip(&self.homes) {
                sim.set_position(id, home);
            }
            self.grace = self.rules.grace;
        }
    }
}

fn flat(v: Vec3) -> f32 {
    Vec2::new(v.x, v.z).length()
}

fn flat_dir(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z).normalize_or_zero()
}

/// Walking length of a path from `p`.
fn length(p: Vec3, path: &[Vec3]) -> f32 {
    let (mut at, mut sum) = (p, 0.0);
    for &q in path {
        sum += flat(q - at);
        at = q;
    }
    sum
}

fn round(x: f32) -> f64 {
    (x as f64 * 100.0).round() / 100.0
}
