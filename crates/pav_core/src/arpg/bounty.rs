//! Bounties (game/bounties.toml): one small thing to do at a time, shown under the goal, and a
//! reward the moment it is done. The hero keeps the one they are on.

use glam::Vec3;
use serde::{Deserialize, Serialize};

use super::Game;
use super::combat::Rarity;
use super::data::{Data, data};
use super::hero::Hero;
use super::items::{RollSpec, roll_item};
use super::loot::GoldPile;
use super::world::{LevelPlan, Mechanic, plan};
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
    /// An outer way down, with an omen over it.
    Way,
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
            Deed::Way => "bounty.way",
        };
        super::lines::piece(id, &[("count", self.need.into())])
    }
}

/// Whether there is such a thing where the hero can go: on a level they have reached, or the next.
fn to_be_had(d: &Data, hero: &Hero, deed: Deed) -> bool {
    let somewhere = |f: &dyn Fn(&LevelPlan) -> bool| (1..=hero.max_depth + 1).any(|n| f(&plan(d, n)));
    match deed {
        Deed::Chest => somewhere(&|p| p.weight(Mechanic::CursedVaults) > 0.0),
        Deed::Shrine => somewhere(&|p| p.weight(Mechanic::Shrines) > 0.0),
        Deed::Boss => somewhere(&|p| p.boss.is_some()),
        Deed::Slay | Deed::Elites | Deed::Level | Deed::Crowd | Deed::Way => true,
    }
}

fn deal(d: &Data, sim: &mut Sim, hero: &Hero, last: Option<Bounty>) -> Option<Bounty> {
    let fits = |b: &&BountyDef| b.from <= hero.level && last.is_none_or(|l| l.deed != b.deed) && to_be_had(d, hero, b.deed);
    let open: Vec<&BountyDef> = d.bounties.iter().filter(fits).collect();
    let b = open.get(sim.state.rng.below(open.len().max(1) as u32) as usize)?;
    let need = b.count[0] + sim.state.rng.below(b.count[1] - b.count[0] + 1);
    Some(Bounty { deed: b.deed, need, done: 0, gold: b.gold, find: b.find, last: 0.0 })
}

impl Game {
    /// Whose bounty it is: the first player's, also while a friend on their screen stands in the hero's place
    /// (`with_member`): what either does counts.
    fn on_bounty(&mut self) -> Option<&mut Hero> {
        let heroes = std::iter::once(&mut self.hero).chain(self.party.iter_mut().map(|m| &mut m.hero));
        heroes.into_iter().find(|h| h.bounty.is_some())
    }

    /// A crowd that took too long over the next begins anew, for all to see.
    pub(crate) fn crowd_disperses(&mut self) {
        let now = self.time;
        for h in self.party.iter_mut().map(|m| &mut m.hero).chain([&mut self.hero]) {
            if let Some(b) = h.bounty.as_mut().filter(|b| b.deed == Deed::Crowd && !(0.0..=CROWD).contains(&(now - b.last))) {
                b.done = 0;
            }
        }
    }

    /// The hero did `deed`: it may count toward their bounty, and end it.
    pub(crate) fn did(&mut self, sim: &mut Sim, deed: Deed, at: Vec3, events: &mut Vec<SimEvent>) {
        if !self.keeps_hero() {
            return;
        }
        let d = data();
        let now = self.time;
        // (The first is dealt when they have arrived: it isn't done by that.)
        let Some(hero) = self.on_bounty() else { return };
        let level = hero.level;
        let Some(b) = hero.bounty.as_mut() else { return };
        if b.deed == deed {
            if deed == Deed::Crowd && !(0.0..=CROWD).contains(&(now - b.last)) {
                b.done = 0;
            }
            b.last = now;
            b.done += 1;
        }
        if b.done < b.need {
            return;
        }
        // Done: gold and a find where they stand, and the next one.
        let (b, id) = (*b, hero.new_id());
        hero.bounties += 1;
        hero.bounty = deal(&d, sim, hero, Some(b));
        let gold = (b.gold * (4.0 + level as f32 * 2.0)).round() as u64;
        for _ in 0..4 {
            let (pos, vel) = super::loot::pop(sim, at);
            self.gold.push(GoldPile { amount: (gold / 4).max(1), pos, vel: vel * 0.8, rest: false, age: 0.0 });
        }
        let spec = RollSpec {
            level: self.level.as_ref().map_or(level, |l| l.monster_level),
            rarity: Some(b.find),
            ..Default::default()
        };
        if let Some(item) = roll_item(&d, &mut sim.state.rng, spec, id) {
            self.drop_item(sim, item, at, events);
        }
        events.push(SimEvent::sound("loot.unique", at));
        // (To everybody at this screen, in its turn: it stays to be told where the deed led them.)
        let done = crate::t!("bounty.done", what = b.what());
        self.party.iter_mut().for_each(|m| m.words.push_back((done.clone(), 3.0)));
        self.tell(done, 3.0);
    }

    /// Deals the first one, when a hero arrives without.
    pub(crate) fn first_bounty(&mut self, sim: &mut Sim) {
        if self.keeps_hero() && self.on_bounty().is_none() {
            self.hero.bounty = deal(&data(), sim, &self.hero, None);
        }
    }

    /// A hero arrives: one they were dealt before it could be had (by an earlier build) goes.
    pub(crate) fn fit_bounty(&mut self) {
        let d = data();
        if self.hero.bounty.is_some_and(|b| b.done == 0 && !to_be_had(&d, &self.hero, b.deed)) {
            self.hero.bounty = None;
        }
    }
}
