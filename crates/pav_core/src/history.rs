//! Time travel: periodic snapshots plus the input of every tick. Rewinding restores the nearest
//! earlier snapshot and re-simulates forward with the recorded inputs.

use std::collections::{BTreeMap, VecDeque};

use glam::Vec3;
use serde::{Deserialize, Serialize};

use crate::arpg::hero::Hero;
use crate::entity::EntityId;
use crate::input::InputFrame;
use crate::params::ParamValue;
use crate::sim::SimState;

pub type ParamMap = BTreeMap<String, ParamValue>;

pub struct History {
    pub snapshots: VecDeque<SimState>,
    /// The settings at each of them, and what was changed of those, before the step from that tick.
    pub configs: VecDeque<(u64, crate::sim::SimConfig)>,
    pub sets: VecDeque<(u64, ParamMap)>,
    /// (tick, input used to advance from `tick` to `tick + 1`)
    pub inputs: VecDeque<(u64, InputFrame)>,
    /// What was done besides, before the step from that tick (but for `Act::Set`: that is in `sets`).
    pub acts: VecDeque<(u64, Act)>,
    /// Ticks between snapshots.
    pub interval: u64,
    /// How far back rewind can go (ticks).
    pub window: u64,
    pub enabled: bool,
    /// The world was changed by something else than inputs and acts (`Sim::touch`): the next step
    /// keeps a snapshot first.
    pub stale: bool,
}

impl Default for History {
    fn default() -> Self {
        Self {
            snapshots: VecDeque::new(),
            configs: VecDeque::new(),
            sets: VecDeque::new(),
            inputs: VecDeque::new(),
            acts: VecDeque::new(),
            interval: 20,
            window: 60 * 30,
            enabled: true,
            stale: false,
        }
    }
}

impl History {
    pub fn clear(&mut self) {
        self.snapshots.clear();
        self.configs.clear();
        self.sets.clear();
        self.inputs.clear();
        self.acts.clear();
    }

    /// Whether a snapshot is to be kept at `tick`.
    pub fn due(&self, tick: u64) -> bool {
        self.snapshots.back().is_none_or(|s| tick >= s.tick + self.interval)
    }

    /// Keeps a snapshot: `state` as it is now, with what was done to it since its last tick.
    /// `overrides` are what rooms changed of the settings (`SimState::overrides`).
    pub fn keep(&mut self, state: &SimState, config: &crate::sim::SimConfig, overrides: ParamMap) {
        self.stale = false;
        self.snapshots.retain(|s| s.tick < state.tick);
        self.configs.retain(|c| c.0 < state.tick);
        self.configs.push_back((state.tick, config.clone()));
        self.sets.retain(|s| s.0 < state.tick);
        self.acts.retain(|a| a.0 < state.tick);
        let mut s = state.clone();
        s.overrides = overrides;
        self.snapshots.push_back(s);
        while self.snapshots.len() > 1 && self.snapshots[1].tick + self.window <= state.tick {
            self.snapshots.pop_front();
        }
        let oldest = self.snapshots[0].tick;
        while self.inputs.front().is_some_and(|(t, _)| *t < oldest) {
            self.inputs.pop_front();
        }
        while self.acts.front().is_some_and(|(t, _)| *t < oldest) {
            self.acts.pop_front();
        }
        self.configs.retain(|c| c.0 >= oldest);
        self.sets.retain(|s| s.0 >= oldest);
    }

    pub fn oldest_tick(&self) -> Option<u64> {
        self.snapshots.front().map(|s| s.tick)
    }

    pub fn newest_tick(&self) -> Option<u64> {
        self.inputs.back().map(|(t, _)| t + 1)
    }

    pub fn input_at(&self, tick: u64) -> Option<InputFrame> {
        let front = self.inputs.front()?.0;
        let i = tick.checked_sub(front)? as usize;
        self.inputs.get(i).filter(|(t, _)| *t == tick).map(|(_, f)| *f)
    }

    /// Forgets everything after `tick` (acting after a rewind starts a new timeline), but not what was
    /// done at it: the world there is as it was after that.
    pub fn truncate_after(&mut self, tick: u64) {
        self.snapshots.retain(|s| s.tick <= tick);
        self.configs.retain(|c| c.0 <= tick);
        self.sets.retain(|s| s.0 <= tick);
        while self.inputs.back().is_some_and(|(t, _)| *t >= tick) {
            self.inputs.pop_back();
        }
        self.acts.retain(|(t, _)| *t <= tick);
    }

    /// Rough memory use in bytes.
    pub fn approx_bytes(&self) -> usize {
        self.snapshots.iter().map(|s| s.approx_bytes()).sum::<usize>()
            + self.inputs.len() * std::mem::size_of::<(u64, InputFrame)>()
    }
}

/// The world before something is tried (`Sim::before`, `Sim::undo`).
pub struct Before {
    pub(crate) state: SimState,
    pub(crate) config: crate::sim::SimConfig,
    /// What was noticed of the settings by then (`Sim::noticed`).
    pub(crate) seen: Option<crate::sim::SimConfig>,
    pub(crate) tuned: ParamMap,
    /// How many acts were remembered, and recorded.
    pub(crate) acts: [usize; 2],
}

impl Before {
    pub fn tick(&self) -> u64 {
        self.state.tick
    }

    /// Whether `now` is of the same scene, built the same.
    pub fn same_place(&self, now: &SimState) -> bool {
        (now.seed, &now.scene) == (self.state.seed, &self.state.scene)
    }
}

/// Something done to the world from outside, between two ticks, besides the player's input: it
/// is recorded with the inputs, so going back or replaying does it again.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Act {
    /// Settings changed (the panel, a tool).
    Set(ParamMap),
    /// A tool moved something (a character by its feet), or took it away.
    Place(EntityId, Vec3),
    Remove(EntityId),
    /// The player's saved hero, and the others waiting in the hall.
    Hero(Box<Hero>),
    Roster(BTreeMap<String, Hero>),
    /// Who the first player goes on as: the one they stood before on the plaza (`Sim::play_as`).
    As(String),
    /// Another player's hero by seat: they come as a character, at a level, play, and go.
    Join(u32, String),
    Level(u32, u32),
    Input(u32, InputFrame),
    Leave(u32),
    /// Everybody goes to another place of the game, to a marker in it (`Sim::enter_set`).
    Enter(String, String),
    /// Somebody has a thing from now on (`Sim::carry`), or puts it down.
    Carry(EntityId, EntityId, Vec3),
    LetGo(EntityId),
    /// Those who play together are against each other, or not.
    Versus(bool),
}

/// A recorded play session: rebuild the scene, then feed the inputs tick by tick
/// (`Sim::replay`).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Replay {
    pub scene: String,
    pub seed: u64,
    /// Parameter values at the start (path -> value).
    #[serde(default)]
    pub params: ParamMap,
    /// What was done to the world besides the player's input, and before which input.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub acts: Vec<(u64, Act)>,
    /// The state it goes on from, when that isn't the scene's start (`Sim::state_bytes`, in
    /// base64).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// Run-length encoded inputs: (repeat count, input).
    pub inputs: Vec<(u32, InputFrame)>,
    /// State hash after the last input, for verification.
    #[serde(default)]
    pub final_hash: Option<String>,
}

const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Bytes as text, for the state inside a replay file.
pub fn to_base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let v = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        (0..=c.len()).for_each(|k| out.push(ABC[(v >> (18 - 6 * k)) as usize & 63] as char));
    }
    out
}

pub fn from_base64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    for c in text.as_bytes().chunks(4) {
        let mut v = 0u32;
        for (k, b) in c.iter().enumerate() {
            v |= (ABC.iter().position(|a| a == b)? as u32) << (18 - 6 * k);
        }
        out.extend(&v.to_be_bytes()[1..c.len()]);
    }
    Some(out)
}

impl Replay {
    pub fn push(&mut self, input: &InputFrame) {
        match self.inputs.last_mut() {
            Some((n, last)) if last == input && *n < u32::MAX => *n += 1,
            _ => self.inputs.push((1, *input)),
        }
    }
    pub fn ticks(&self) -> u64 {
        self.inputs.iter().map(|(n, _)| *n as u64).sum()
    }
    pub fn iter(&self) -> impl Iterator<Item = &InputFrame> {
        self.inputs.iter().flat_map(|(n, f)| std::iter::repeat_n(f, *n as usize))
    }
}
