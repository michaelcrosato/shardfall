//! Bounties: a hero always has one, what they do counts, and it pays at once.

use pav_core::arpg::bounty::{Bounty, Deed};
use pav_core::arpg::combat::Rarity;
use pav_core::{InputFrame, Sim};

fn bounty(sim: &Sim) -> Bounty {
    sim.state.game.as_ref().unwrap().hero.bounty.expect("a bounty")
}

/// Sets a bounty the way a save has it.
fn set(sim: &mut Sim, deed: &str, need: u32) {
    let b = serde_json::json!({ "deed": deed, "need": need, "done": 0, "gold": 5.0, "find": "rare" });
    sim.state.game.as_mut().unwrap().hero.bounty = Some(serde_json::from_value(b).unwrap());
}

#[test]
fn slaying_counts_and_pays() {
    let mut sim = Sim::new("arena", 4).unwrap();
    sim.step(&InputFrame::default());
    bounty(&sim);
    set(&mut sim, "slay", 3);
    let feet = sim.feet(sim.state.player.unwrap()).unwrap();
    for k in 0..3 {
        let id = sim.spawn_monster("ghoul", 1, Rarity::Normal, feet + glam::Vec3::new(3.0, 0.0, k as f32), 7 + k).unwrap();
        sim.state.game.as_mut().unwrap().actors.get_mut(&id).unwrap().life = 0.5;
    }
    let before = sim.state.game.as_ref().unwrap().loot.len();
    let mut bot = pav_core::arpg::bot::Bot::default();
    for _ in 0..60 * 30 {
        let f = bot.input(&sim);
        sim.step(&f);
        if sim.state.game.as_ref().unwrap().hero.bounties == 1 {
            break;
        }
    }
    let g = sim.state.game.as_ref().unwrap();
    assert_eq!(g.hero.bounties, 1, "{:?}", bounty(&sim));
    assert!(g.loot.len() > before && g.loot.iter().any(|l| l.item.rarity == Rarity::Rare), "a rare find");
    assert_ne!(bounty(&sim).deed, Deed::Slay, "and another thing to do");
}

#[test]
fn a_new_level_counts_on_arrival_and_trials_have_none() {
    let mut sim = Sim::new("level/1", 4).unwrap();
    sim.step(&InputFrame::default());
    set(&mut sim, "level", 1);
    sim.state.game.as_mut().unwrap().travel = pav_core::arpg::Place::Level(2).code().into();
    (0..5).for_each(|_| sim.step(&InputFrame::default()));
    let g = sim.state.game.as_ref().unwrap();
    assert_eq!((g.hero.max_depth, g.hero.bounties), (2, 1));
    assert!(!g.gold.is_empty(), "the reward lies where they arrived");
    let mut trial = Sim::new("trial/pack", 4).unwrap();
    trial.step(&InputFrame::default());
    assert!(trial.state.game.unwrap().hero.bounty.is_none());
}
