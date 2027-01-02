//! Pairs: turn over stones two at a time and find every pair before the looks run out. It is the
//! template for games where nobody walks: the player points at things and takes them, with a
//! mouse, a finger or a pad (a battle seen from above, a board, cards). `starter.rs` is the one
//! for games with somebody to walk.
//!
//! What makes it one: `player = false` in the level, and in `screen` the things to take, each
//! with a number (`spot`, `button`), which comes back in `pre` as `input.raw.taken`. Up to four play it
//! together: on one screen each goes about with a pad of their own, and takes what their ring is on. The
//! rest is like any game: to start from it, follow `docs/MAKE_A_GAME.md` with this file's name.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result, anyhow, ensure};
use glam::Vec3;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::screen::Anchor;
use super::{Game, GameBox, Outcome, Screen};
use crate::color::Color;
use crate::entity::{Behavior, EntityId, Spawn};
use crate::frame::SimEvent;
use crate::input::InputFrame;
use crate::room::RoomDef;
use crate::shape::{Shape, Visual};
use crate::sim::Sim;

const LEVEL: &str = include_str!("pairs.toml");

/// What a pair looks like: a shape and a colour.
const RUNES: [(Shape, &str); 8] = [
    (Shape::Sphere { radius: 0.3 }, "#ff6b6b"),
    (Shape::Box { half: Vec3::splat(0.24) }, "#4dabf7"),
    (Shape::Cylinder { half_height: 0.3, radius: 0.18 }, "#ffd43b"),
    (Shape::Capsule { half_height: 0.16, radius: 0.16 }, "#69db7c"),
    (Shape::Box { half: Vec3::new(0.13, 0.36, 0.13) }, "#da77f2"),
    (Shape::Cylinder { half_height: 0.1, radius: 0.32 }, "#ff922b"),
    (Shape::Sphere { radius: 0.2 }, "#f8f9fa"),
    (Shape::Box { half: Vec3::new(0.34, 0.12, 0.34) }, "#20c997"),
];

/// The numbers of what can be taken: the button, and the stones from `STONE` on.
const PEEK: u16 = 1;
const STONE: u16 = 10;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Rules {
    /// Times two stones may be turned over.
    pub looks: u32,
    /// Seconds two that differ stay up.
    pub shows: f32,
    /// Seconds the one peek at everything lasts.
    pub peek: f32,
}

impl Default for Rules {
    fn default() -> Self {
        Self { looks: 14, shows: 0.9, peek: 1.2 }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Stone {
    pub at: Vec3,
    /// Which rune lies under it, and that rune's entity.
    pub rune: usize,
    pub gem: EntityId,
    pub found: bool,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Pairs {
    pub rules: Rules,
    pub stones: Vec<Stone>,
    /// The stones turned over now, one or two, and how long two that differ stay so.
    pub up: Vec<usize>,
    pub wait: f32,
    pub looks: u32,
    /// Seconds left of the peek (None: not used yet).
    pub peek: Option<f32>,
    /// The most looks left at a win so far (`keep`).
    pub best: Option<u32>,
    pub outcome: Outcome,
    /// Stones the bot has seen.
    seen: BTreeSet<usize>,
}

pub fn build(sim: &mut Sim, _rest: Option<&str>) -> Result<()> {
    let def = RoomDef::parse(&super::level_text(Pairs::KEY, LEVEL)).map_err(|e| anyhow!("pairs.toml: {e}"))?;
    let rules: Rules = toml::Value::Table(def.game.clone()).try_into().context("pairs.toml [game]")?;
    ensure!(rules.looks >= 1, "pairs.toml [game]: looks = {}: at least 1", rules.looks);
    crate::scenes::build_standalone_room(sim, Pairs::KEY, def);
    let places = crate::scenes::markers(sim, "stone");
    let pairs = places.len() / 2;
    ensure!(
        places.len().is_multiple_of(2) && (1..=RUNES.len()).contains(&pairs),
        "pairs.toml: {} stones: 2 to 16, and even",
        places.len()
    );
    // Two of each rune, shuffled by the sim's seeded generator: a seed always deals the same.
    let mut runes: Vec<usize> = (0..places.len()).map(|i| i / 2).collect();
    for i in (1..runes.len()).rev() {
        runes.swap(i, sim.state.rng.below(i as u32 + 1) as usize);
    }
    let mut stones = Vec::new();
    for (at, rune) in places.into_iter().zip(runes) {
        sim.put("GAME/pairs/stone", at, 0.0)?;
        let (shape, color) = RUNES[rune];
        let mut gem = Visual::new(shape, Color::hex(color));
        gem.emissive = 0.35;
        let gem = Spawn::new("rune", at + Vec3::Y * HIDDEN).visual(gem).behavior(Behavior::Spin { speed: 1.5 });
        stones.push(Stone { at, rune, gem: sim.spawn(gem), found: false });
    }
    let game = Pairs {
        stones,
        up: Vec::new(),
        wait: 0.0,
        looks: rules.looks,
        peek: None,
        best: None,
        outcome: Outcome::Playing,
        seen: BTreeSet::new(),
        rules,
    };
    sim.state.play = Some(GameBox::new(game));
    Ok(())
}

/// How high a rune is: under its stone, and turned up.
const HIDDEN: f32 = -0.8;
const SHOWN: f32 = 0.62;

impl Pairs {
    fn peeking(&self) -> bool {
        self.peek.is_some_and(|t| t > 0.0)
    }

    fn turn(&mut self, sim: &mut Sim, i: usize, events: &mut Vec<SimEvent>) {
        let busy = self.up.len() == 2 || self.peeking();
        let Some(stone) = self.stones.get(i).filter(|s| !busy && !s.found && !self.up.contains(&i)) else { return };
        events.push(SimEvent::Land { pos: stone.at, speed: 3.0 });
        self.up.push(i);
        self.seen.insert(i);
        let &[a, b] = self.up.as_slice() else { return };
        self.looks -= 1;
        let (at, same) = (self.stones[b].at, self.stones[a].rune == self.stones[b].rune);
        if !same {
            self.wait = self.rules.shows;
        } else {
            (self.stones[a].found, self.stones[b].found) = (true, true);
            self.up.clear();
            sim.pop(at + Vec3::Y * 1.3, "A pair!", "#ffd25a");
            events.push(SimEvent::Coin { pos: at });
        }
        if self.stones.iter().all(|s| s.found) {
            self.outcome = Outcome::Won;
            self.best = self.best.max(Some(self.looks));
            events.push(SimEvent::sound("course.finish", at));
        } else if self.looks == 0 {
            self.outcome = Outcome::Lost;
        }
    }
}

impl Game for Pairs {
    const KEY: &'static str = "pairs";
    const MODELS: &'static str = include_str!("pairs.models.json");
    const SEATS: u32 = 4;

    fn pre(&mut self, sim: &mut Sim, input: &InputFrame, _dt: f32, events: &mut Vec<SimEvent>) -> BTreeMap<EntityId, InputFrame> {
        if self.outcome != Outcome::Playing {
            if input.raw.choice == 1 {
                sim.play_scene(None);
            }
            return BTreeMap::new();
        }
        // (What anybody takes: they turn the stones together, two at a time between them.)
        for taken in sim.players().iter().map(|p| p.input.raw.taken) {
            match taken {
                0 => {}
                PEEK if self.peek.is_none() && self.up.is_empty() => {
                    self.peek = Some(self.rules.peek);
                    self.seen = (0..self.stones.len()).collect();
                }
                n => self.turn(sim, n.saturating_sub(STONE) as usize, events),
            }
        }
        BTreeMap::new()
    }

    fn post(&mut self, sim: &mut Sim, dt: f32, _events: &mut Vec<SimEvent>) {
        self.wait -= dt;
        if self.up.len() == 2 && self.wait <= 0.0 {
            self.up.clear();
        }
        if let Some(t) = &mut self.peek {
            *t -= dt;
        }
        // Runes rise and sink to where they should be.
        for (i, s) in self.stones.iter().enumerate() {
            let shown = s.found || self.up.contains(&i) || self.peeking();
            if let Some(e) = sim.state.entities.get_mut(s.gem) {
                let to = s.at.y + if shown { SHOWN } else { HIDDEN };
                e.pos.y += (to - e.pos.y) * (1.0 - (-dt * 14.0).exp());
            }
        }
    }

    fn screen(&self, _sim: &Sim) -> Screen {
        let mut s = Screen::default();
        let found = self.stones.iter().filter(|s| s.found).count() / 2;
        s.text(Anchor::TopLeft, 18.0, 12.0, 26.0, format!("Pairs {found} / {}", self.stones.len() / 2)).title();
        s.text(Anchor::TopRight, -18.0, 14.0, 22.0, format!("{} looks left", self.looks));
        // What can be taken. (A stone that is up, or found, is no spot: it can't be.)
        for (i, stone) in self.stones.iter().enumerate().filter(|(i, s)| !s.found && !self.up.contains(i)) {
            s.spot(STONE + i as u16, stone.at, 0.75);
        }
        let peek = s.button(PEEK, Anchor::BottomCenter, 0.0, -40.0, 200.0, 56.0, "Peek");
        peek.about("once: see them all").key("bomb").shut(self.peek.is_some() || !self.up.is_empty());
        let best = self.best.map(|b| format!("Best: {b} looks left")).unwrap_or_default();
        match self.outcome {
            Outcome::Playing => {}
            Outcome::Won => s.menu(format!("Every pair, {} looks left", self.looks), best, ["Play again"]),
            Outcome::Lost => s.menu("No looks left", best, ["Try again"]),
        }
        s
    }

    fn keep(&self) -> Option<serde_json::Value> {
        self.best.map(|b| json!({ "best": b }))
    }

    fn restore(&mut self, kept: &serde_json::Value) {
        self.best = kept["best"].as_u64().map(|b| b as u32);
    }

    fn score(&self, _sim: &Sim) -> Option<(f64, String)> {
        let found = self.stones.iter().filter(|s| s.found).count() / 2;
        let left = if self.outcome == Outcome::Won { self.looks } else { 0 };
        Some((found as f64 * 100.0 + left as f64, format!("{found} pairs")))
    }

    fn status(&self, _sim: &Sim) -> serde_json::Value {
        json!({
            "outcome": self.outcome,
            "looks": self.looks,
            "up": self.up,
            "found": self.stones.iter().filter(|s| s.found).count(),
            "runes": self.stones.iter().map(|s| s.rune).collect::<Vec<_>>(),
        })
    }

    fn outcome(&self) -> Outcome {
        self.outcome
    }

    /// Remembers every stone it has seen: turns over two it knows to be alike, else one it
    /// doesn't know, and then that one's like if it has seen it.
    fn bot(&mut self, _sim: &Sim) -> InputFrame {
        let mut input = InputFrame::default();
        if self.up.len() == 2 || self.peeking() {
            return input;
        }
        let open = |i: &usize| !self.stones[*i].found && !self.up.contains(i);
        let like = |i: usize| {
            (0..self.stones.len())
                .find(|j| *j != i && open(j) && self.seen.contains(j) && self.stones[*j].rune == self.stones[i].rune)
        };
        let known = || self.seen.iter().copied().find(|i| open(i) && like(*i).is_some());
        let new = || (0..self.stones.len()).find(|i| open(i) && !self.seen.contains(i));
        let next = match self.up.first() {
            Some(&i) => like(i).or_else(new),
            None => known().or_else(new),
        };
        if let Some(i) = next.or_else(|| (0..self.stones.len()).find(open)) {
            input.raw.taken = STONE + i as u16;
        }
        input
    }
}
