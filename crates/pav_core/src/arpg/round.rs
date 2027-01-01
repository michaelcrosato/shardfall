//! Rounds on the AI Hub (Session Protocol v1, docs/AI_HUB.md): the game's side. A round
//! starts every player on depth 1 with a fresh hero; every level is built from the round's
//! seed and its depth alone, so each player's copy has the same levels. The way is down: there
//! is no portal home, whose trip would cost everyone in a shared world the clock. The app
//! (`pav_app::round`) runs the round: the hub's clock, scores, ghosts and the shared world.

use super::{Game, hero::Hero};
use crate::Sim;

/// The characters by seat: each player's hero looks different.
pub const SEAT_CHARACTERS: [&str; 4] = ["wanderer", "kestrel", "ysolde", "wanderer"];

/// A round's world (the scene `round/<character>`): depth 1, a fresh hero, levels from `seed`.
pub fn round_sim(seed: u64, character: &str) -> Sim {
    Sim::new(&format!("round/{character}"), seed).expect("depth 1 can be built")
}

pub(crate) fn build_round(sim: &mut Sim, character: &str) {
    let mut g = Game::new(Hero::new_character(&super::data::data(), character));
    g.round_seed = Some(sim.state.seed);
    super::world::build_level(sim, 1, Some(g));
}

/// How far a player got: the deepest level they reached and the monsters they slew.
pub fn standing(g: &Game) -> (u32, u64) {
    (g.hero.max_depth, g.hero.kills)
}

/// A standing as a score the hub ranks: depth first, then kills.
pub fn score(depth: u32, kills: u64) -> f64 {
    depth as f64 * 1000.0 + kills.min(999) as f64
}
