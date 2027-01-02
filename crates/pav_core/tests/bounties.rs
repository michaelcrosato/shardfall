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

/// Nobody is sent for what isn't there: chests stand deep down, and the first boss waits on the third level.
#[test]
fn a_bounty_can_be_had_where_the_hero_can_go() {
    for (depth, level) in [(1, 12), (3, 12), (11, 12)] {
        let mut dealt = std::collections::BTreeSet::new();
        for seed in 0..60 {
            let mut sim = Sim::new("town", seed).unwrap();
            let g = sim.state.game.as_mut().unwrap();
            (g.hero.level, g.hero.max_depth, g.hero.bounty) = (level, depth, None);
            sim.step(&InputFrame::default());
            dealt.insert(format!("{:?}", bounty(&sim).deed));
        }
        assert_eq!(dealt.contains("Chest"), depth >= 10, "depth {depth}: {dealt:?}");
        assert_eq!(dealt.contains("Boss"), depth >= 2, "depth {depth}: {dealt:?}");
    }
    // One from an earlier build that has to wait goes when the hero arrives; one begun stays.
    for (done, stays) in [(0, false), (1, true)] {
        let mut hero = Sim::new("town", 1).unwrap().state.game.unwrap().hero.clone();
        let b = serde_json::json!({ "deed": "chest", "need": 2, "done": done, "gold": 5.0, "find": "rare" });
        hero.bounty = Some(serde_json::from_value(b).unwrap());
        let mut sim = Sim::new("town", 1).unwrap();
        sim.load_hero(hero);
        sim.step(&InputFrame::default());
        assert_eq!(bounty(&sim).deed == Deed::Chest, stays);
    }
}

/// A new hero has one to do, and has done none by arriving.
#[test]
fn arriving_is_no_deed() {
    for seed in 1..=12 {
        let mut sim = Sim::new("level/1", seed).unwrap();
        (0..60).for_each(|_| sim.step(&Default::default()));
        let g = sim.state.game.as_ref().unwrap();
        assert!(g.hero.bounty.is_some_and(|b| b.done == 0) && g.hero.bounties == 0 && g.loot.is_empty(), "seed {seed}");
    }
}

/// Friends on one screen do it together: a guest's kills count, and it pays.
#[test]
fn a_guests_deeds_count() {
    let mut sim = Sim::new("arena", 4).unwrap();
    sim.join(1, "kestrel");
    sim.set_party_level(1, 5);
    sim.step(&InputFrame::default());
    set(&mut sim, "slay", 2);
    sim.state.game.as_mut().unwrap().arena = None;
    let (hero, guest) = (sim.state.player.unwrap(), sim.state.game.as_ref().unwrap().party[0].id.unwrap());
    let feet = sim.feet(guest).unwrap();
    for k in 0..2 {
        let at = feet + glam::Vec3::new(1.2, 0.0, k as f32 * 0.6);
        let id = sim.spawn_monster("ghoul", 1, Rarity::Normal, at, 7).unwrap();
        sim.state.game.as_mut().unwrap().actors.get_mut(&id).unwrap().life = 0.5;
    }
    sim.set_position(hero, feet - glam::Vec3::X * 9.0);
    let strike = InputFrame {
        pressed: pav_core::input::buttons::PRIMARY,
        held: pav_core::input::buttons::PRIMARY,
        aim: Some(feet + glam::Vec3::X),
        ..Default::default()
    };
    for _ in 0..240 {
        sim.steer(1, strike);
        sim.step(&InputFrame::default());
    }
    let g = sim.state.game.as_ref().unwrap();
    assert_eq!((g.hero.bounties, g.party[0].hero.kills), (1, 2));
    assert!(g.hero.bounty.is_some_and(|b| b.deed != Deed::Slay) && g.party[0].hero.bounty.is_none());
}

/// A crowd is felled in one go: with more than three seconds over the next it begins anew, and the count says so at once.
#[test]
fn a_crowd_that_disperses_counts_for_nothing() {
    let mut sim = Sim::new("level/3", 5).unwrap();
    sim.run(5, &InputFrame::default());
    set(&mut sim, "crowd", 6);
    for _ in 0..2 {
        let at = sim.feet(sim.state.player.unwrap()).unwrap() + glam::Vec3::X * 2.0;
        let foe = sim.spawn_monster("ghoul", 1, pav_core::arpg::combat::Rarity::Normal, at, 9).unwrap();
        let a = sim.state.game.as_mut().unwrap().actors.get_mut(&foe).unwrap();
        (a.life, a.ailments.ignite) = (0.01, pav_core::arpg::combat::Dot { dps: 1e6, time: 1.0, source: None });
        let hero = sim.state.player;
        sim.state.game.as_mut().unwrap().actors.get_mut(&foe).unwrap().ailments.ignite.source = hero;
        sim.run(30, &InputFrame::default());
    }
    assert_eq!(bounty(&sim).done, 2);
    sim.run(60 * 3, &InputFrame::default());
    assert_eq!(bounty(&sim).done, 0);
}
