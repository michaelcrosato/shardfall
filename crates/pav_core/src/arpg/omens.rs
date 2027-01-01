//! Ways down (game/omens.toml): beside the plain way down from a level lie two more, each with an omen over it:
//! what the level it leads to asks of whoever takes it, and what it pays. Chosen by walking into one; there is
//! no menu. Rounds, trials and the first level have the plain way only.

use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

use super::Game;
use super::cmd::Place;
use super::data::Data;
use super::world::{LevelPlan, Mechanic};

/// What an omen does to the level under it, in factors (1 = as ever).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Omen {
    #[serde(skip)]
    pub key: String,
    pub color: String,
    pub from: u32,
    pub often: f32,
    pub packs: f32,
    pub elites: f32,
    pub life: f32,
    pub damage: f32,
    pub speed: f32,
    pub affix: Option<String>,
    pub mechanic: Option<Mechanic>,
    pub scarabs: u32,
    pub finds: f32,
    /// Percent more, as on an item.
    pub rarity: f32,
    pub gold: f32,
    pub xp: f32,
}

impl Default for Omen {
    fn default() -> Self {
        Self {
            key: String::new(),
            color: "#ffb63a".into(),
            from: 1,
            often: 1.0,
            packs: 1.0,
            elites: 1.0,
            life: 1.0,
            damage: 1.0,
            speed: 1.0,
            affix: None,
            mechanic: None,
            scarabs: 0,
            finds: 1.0,
            rarity: 0.0,
            gold: 1.0,
            xp: 1.0,
        }
    }
}

impl Omen {
    /// "The Crowded Way".
    pub fn name(&self) -> String {
        super::lines::piece(&format!("omen.{}", self.key), &[])
    }
    /// What it asks and pays, in a line.
    pub fn about(&self) -> String {
        super::lines::piece(&format!("omen.{}.about", self.key), &[])
    }
}

/// The two that lie beside the way down to `next`, by the seed of the level they are on.
pub fn beside<'a>(d: &'a Data, next: &LevelPlan, seed: u64) -> Vec<&'a Omen> {
    let mut rng = crate::rng::Rng::new(crate::rng::hash3(seed, next.depth as i32, 0x0e3e, 0));
    let fits = |o: &&Omen| o.from <= next.depth && o.mechanic.is_none_or(|m| !next.has(m));
    let mut open: Vec<&Omen> = d.omens.iter().filter(fits).collect();
    let mut out = Vec::new();
    while out.len() < 2 && !open.is_empty() {
        let mut at = rng.f32() * open.iter().map(|o| o.often).sum::<f32>();
        let drawn = open.iter().position(|o| {
            at -= o.often;
            at < 0.0
        });
        out.push(open.remove(drawn.unwrap_or(open.len() - 1)));
    }
    out
}

impl Game {
    /// The omen over the level the hero is on.
    pub fn omen_here<'a>(&self, d: &'a Data) -> Option<&'a Omen> {
        let (depth, key) = self.omen.as_ref().filter(|o| self.place == Place::Level(o.0))?;
        debug_assert!(*depth > 0);
        d.omens.iter().find(|o| o.key == *key)
    }
}

/// Where the two outer ways lie in an exit's room: left and right of the way down, on free floor.
pub(crate) fn places(exit: Vec2, free: impl Fn(Vec2) -> bool) -> Vec<Vec3> {
    let tries = [(5.2, 0.0), (5.0, 2.2), (5.0, -2.2), (4.4, 3.6), (4.4, -3.6)];
    let on = |side: f32| tries.iter().map(|(x, z)| exit + Vec2::new(x * side, *z)).find(|p| free(*p));
    [on(-1.0), on(1.0)].into_iter().flatten().map(|p| Vec3::new(p.x, 0.0, p.y)).collect()
}
