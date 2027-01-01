//! Bounties (game/bounties.toml): one small thing to do at a time, shown under the goal, and a
//! reward the moment it is done. The hero keeps the one they are on.

use glam::Vec3;
use serde::{Deserialize, Serialize};

use super::Game;
use super::combat::Rarity;
use super::data::{Data, data};
use super::items::{RollSpec, roll_item};
use super::loot::GoldPile;
use crate::frame::SimEvent;
use crate::sim::Sim;

/// What counts toward one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Deed {
    Slay,
    Elites,
    Boss,
    Shrine,
    Chest,
    Level,
    Crowd,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BountyDef {
    pub deed: Deed,
    pub count: [u32; 2],
    pub gold: f32,
    pub find: Rarity,
    pub from: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BountiesFile {
    pub bounty: Vec<BountyDef>,
}

/// The one a hero is on.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bounty {
    pub deed: Deed,
    pub need: u32,
    pub done: u32,
    pub gold: f32,
    pub find: Rarity,
    /// Crowd: when the last of them fell (the game's time: a saved hero comes back to another).
    #[serde(default)]
    last: f32,
}

/// Seconds between two that fall for a crowd to go on.
const CROWD: f32 = 3.0;

impl Bounty {
    /// What to do, in the player's language: "Fell 25 monsters".
    pub fn what(&self) -> String {
        let id = match self.deed {
            Deed::Slay => "bounty.slay",
            Deed::Elites => "bounty.elites",
            Deed::Boss => "bounty.boss",
            Deed::Shrine => "bounty.shrine",
            Deed::Chest => "bounty.chest",
            Deed::Level => "bounty.level",
            Deed::Crowd => "bounty.crowd",
        };
        super::lines::piece(id, &[("count", self.need.into())])
    }
}

fn deal(d: &Data, sim: &mut Sim, level: u32, last: Option<Bounty>) -> Option<Bounty> {
    let open: Vec<&BountyDef> = d.bounties.iter().filter(|b| b.from <= level && last.is_none_or(|l| l.deed != b.deed)).collect();
    let b = open.get(sim.state.rng.below(open.len().max(1) as u32) as usize)?;
    let need = b.count[0] + sim.state.rng.below(b.count[1] - b.count[0] + 1);
    Some(Bounty { deed: b.deed, need, done: 0, gold: b.gold, find: b.find, last: 0.0 })
}

impl Game {
    /// The hero did `deed`: it may count toward their bounty, and end it.
    pub(crate) fn did(&mut self, sim: &mut Sim, deed: Deed, at: Vec3, events: &mut Vec<SimEvent>) {
        if !self.keeps_hero() || !self.party.is_empty() {
            return;
        }
        let d = data();
        let level = self.hero.level;
        let Some(mut b) = self.hero.bounty.or_else(|| deal(&d, sim, level, None)) else { return };
        if b.deed == deed {
            if deed == Deed::Crowd && !(0.0..=CROWD).contains(&(self.time - b.last)) {
                b.done = 0;
            }
            b.last = self.time;
            b.done += 1;
        }
        if b.done < b.need {
            self.hero.bounty = Some(b);
            return;
        }
        // Done: gold and a find where they stand, and the next one.
        let gold = (b.gold * (4.0 + level as f32 * 2.0)).round() as u64;
        for _ in 0..4 {
            let (pos, vel) = super::loot::pop(sim, at);
            self.gold.push(GoldPile { amount: (gold / 4).max(1), pos, vel: vel * 0.8, rest: false, age: 0.0 });
        }
        let id = self.hero.new_id();
        let spec = RollSpec {
            level: self.level.as_ref().map_or(level, |l| l.monster_level),
            rarity: Some(b.find),
            ..Default::default()
        };
        if let Some(item) = roll_item(&d, &mut sim.state.rng, spec, id) {
            self.drop_item(sim, item, at, events);
        }
        events.push(SimEvent::sound("loot.unique", at));
        self.say(crate::t!("bounty.done", what = b.what()), 3.0);
        self.hero.bounties += 1;
        self.hero.bounty = deal(&d, sim, level, Some(b));
    }

    /// Deals the first one, when a hero arrives without.
    pub(crate) fn first_bounty(&mut self, sim: &mut Sim) {
        if self.hero.bounty.is_none() && self.keeps_hero() && self.party.is_empty() {
            self.hero.bounty = deal(&data(), sim, self.hero.level, None);
        }
    }
}
