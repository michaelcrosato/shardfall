//! Ways down with an omen (game/omens.toml): where they lie, what they do, and that the plain way stays plain.

use pav_core::arpg::combat::Rarity;
use pav_core::arpg::data::data;
use pav_core::arpg::{GameCmd, Place, SpotKind};
use pav_core::{InputFrame, Sim};

fn level(n: u32, seed: u64) -> Sim {
    Sim::new(&format!("level/{n}"), seed).unwrap()
}

fn outer(sim: &Sim) -> Vec<(usize, String, glam::Vec3)> {
    let spots = &sim.state.game.as_ref().unwrap().spots;
    let omens = spots.iter().enumerate().filter(|(_, s)| s.kind == SpotKind::Omen);
    omens.map(|(i, s)| (i, s.info[0].clone(), s.pos)).collect()
}

fn monsters(sim: &Sim) -> Vec<&pav_core::arpg::combat::Actor> {
    let all = sim.state.game.as_ref().unwrap().actors.values();
    all.filter(|a| a.team == pav_core::arpg::combat::Team::Monster).collect()
}

/// Puts the hero on a spot and uses it; the level's exit is opened first.
fn take(sim: &mut Sim, spot: usize) {
    let at = sim.state.game.as_ref().unwrap().spots[spot].pos;
    sim.state.game.as_mut().unwrap().level.as_mut().unwrap().exit_open = true;
    let hero = sim.state.game.as_ref().unwrap().hero_id.unwrap();
    sim.set_position(hero, at + glam::Vec3::Y * 0.9);
    sim.step(&InputFrame::default());
    sim.step(&InputFrame { cmd: Some(GameCmd::Use(spot as u32)), ..Default::default() });
    sim.step(&InputFrame::default());
}

#[test]
fn two_outer_ways_from_the_second_level_on() {
    assert!(outer(&level(1, 3)).is_empty(), "the first level has one way");
    let mut with_two = 0;
    for seed in 0..12 {
        for n in [2, 4, 7, 14] {
            let sim = level(n, seed);
            let ways = outer(&sim);
            with_two += (ways.len() == 2) as u32;
            assert!(ways.windows(2).all(|w| w[0].1 != w[1].1), "two alike: {ways:?}");
            // One can walk to each from where the hero comes in.
            let grid = pav_core::nav::NavGrid::for_room(&sim);
            let lv = sim.state.game.as_ref().unwrap().level.as_ref().unwrap();
            let exit = lv.layout.rooms[lv.layout.exit].rect;
            for (_, key, at) in &ways {
                assert!(exit.contains(glam::Vec2::new(at.x, at.z)), "{key} lies in the exit's room");
            }
            drop(grid);
        }
    }
    assert!(with_two >= 46, "{with_two} of 48 levels have both");
}

#[test]
fn an_omen_is_over_the_level_it_leads_to_and_no_other() {
    let mut sim = level(3, 5);
    let (spot, key, _) = outer(&sim)[0].clone();
    take(&mut sim, spot);
    let d = data();
    let g = sim.state.game.as_ref().unwrap();
    assert_eq!(g.place, Place::Level(4));
    assert_eq!(g.omen_here(&d).map(|o| o.key.clone()), Some(key), "what was walked into");
    // The plain way on from there has none.
    let exit = g.level.as_ref().unwrap().exit_spot;
    take(&mut sim, exit);
    let g = sim.state.game.as_ref().unwrap();
    assert_eq!((g.place, g.omen_here(&d).is_none()), (Place::Level(5), true));
}

/// Every one does what it says, on the same level as without it.
#[test]
fn every_omen_does_what_it_says() {
    let d = data();
    let on = |key: Option<&str>, seed: u64| {
        let mut sim = level(6, seed);
        let g = sim.state.game.as_mut().unwrap();
        g.omen = key.map(|k| (7, k.to_string()));
        g.hero.max_depth = 7;
        sim.step(&InputFrame { cmd: Some(GameCmd::Travel(Place::Level(7).code())), ..Default::default() });
        sim.step(&InputFrame::default());
        assert_eq!(sim.state.game.as_ref().unwrap().place, Place::Level(7));
        sim
    };
    let build = |key| on(key, 9);
    let crowd = |key| (1..=6).map(|seed| monsters(&on(key, seed)).len()).sum::<usize>();
    let (plain, usual) = (build(None), crowd(None));
    let mean = |sim: &Sim, of: fn(&pav_core::arpg::combat::Actor) -> f32| {
        let all: Vec<f32> = monsters(sim).iter().filter(|a| a.boss.is_some()).map(|a| of(a)).collect();
        all.iter().sum::<f32>() / all.len().max(1) as f32
    };
    for o in &d.omens {
        let sim = build(Some(&o.key));
        let here = sim.state.game.as_ref().unwrap();
        assert_eq!(here.omen_here(&d).map(|x| &x.key), Some(&o.key));
        assert!(!o.name().is_empty() && !o.about().is_empty() && !o.name().starts_with("omen."), "{}: no line", o.key);
        // (By the guardian, who is the same one each time.)
        let ratio = |of| mean(&sim, of) / mean(&plain, of);
        assert!((ratio(|a| a.sheet.life_max) - o.life).abs() < 0.02, "{}: life", o.key);
        assert!((ratio(|a| a.base_damage) - o.damage).abs() < 0.02, "{}: damage", o.key);
        assert!((ratio(|a| a.speed) - o.speed).abs() < 0.02, "{}: pace", o.key);
        assert!((ratio(|a| a.xp) - o.xp).abs() < 0.02, "{}: experience", o.key);
        if o.packs > 1.2 {
            let more = crowd(Some(&o.key)) as f32 / usual as f32;
            assert!(more > 1.0 + (o.packs - 1.0) * 0.4, "{}: x{more} foes", o.key);
        }
        if let Some(a) = &o.affix {
            assert!(monsters(&sim).iter().all(|m| !m.affixes.is_empty()), "{}: every foe is {a}, the guardian too", o.key);
        }
        if o.elites >= 2.0 {
            // In every room with foes in it one is more than the rest.
            for seed in 1..=6 {
                let sim = on(Some(&o.key), seed);
                let g = sim.state.game.as_ref().unwrap();
                let rooms = &g.level.as_ref().unwrap().layout.rooms;
                let mut best = std::collections::BTreeMap::new();
                for (id, a) in g.actors.iter().filter(|(_, a)| a.team == pav_core::arpg::combat::Team::Monster) {
                    let at = sim.feet(*id).unwrap();
                    if let Some(r) = rooms.iter().position(|r| r.rect.contains(glam::Vec2::new(at.x, at.z))) {
                        let b = best.entry(r).or_insert(a.rarity);
                        *b = (*b).max(a.rarity);
                    }
                }
                assert!(best.len() > 3 && best.values().all(|r| *r >= Rarity::Magic), "{} (seed {seed}): {best:?}", o.key);
            }
        }
        if let Some(m) = o.mechanic {
            assert!(here.level.as_ref().unwrap().mechanics.contains(&m), "{}", o.key);
        }
        let scarabs = monsters(&sim).iter().filter(|m| m.family == "gilded_scarab").count() as u32;
        assert!(scarabs >= o.scarabs, "{}: {scarabs} scarabs", o.key);
        // It costs something and pays something.
        let asks = o.packs > 1.0 || o.elites > 1.0 || o.life > 1.0 || o.damage > 1.0 || o.speed > 1.0;
        assert!(asks || o.affix.is_some() || o.mechanic.is_some() || o.scarabs > 0, "{} asks nothing", o.key);
        assert!(o.finds > 1.0 || o.rarity > 0.0 || o.gold > 1.0 || o.xp > 1.0, "{} pays nothing", o.key);
    }
}

/// Rounds and trials lead where they lead.
#[test]
fn rounds_and_trials_have_the_plain_way() {
    let sim = Sim::new("round/wanderer", 7).unwrap();
    assert!(outer(&sim).is_empty());
    for t in data().trials.iter().take(25) {
        let sim = Sim::new(&format!("trial/{}", t.id), 7).unwrap();
        assert!(outer(&sim).is_empty(), "{}", t.id);
    }
}

/// What a bounty for going down pays lies where one arrives: paid at the way down, it would stay on the level one
/// has left.
#[test]
fn bounties_for_going_down_are_paid_where_one_arrives() {
    use pav_core::arpg::bounty::Bounty;
    for deed in ["way", "level"] {
        let mut sim = level(4, 5);
        sim.step(&InputFrame::default());
        let (spot, ..) = outer(&sim)[0].clone();
        let owed = serde_json::json!({ "deed": deed, "need": 1, "done": 0, "gold": 9.0, "find": "rare" });
        let g = sim.state.game.as_mut().unwrap();
        (g.hero.bounty, g.hero.gold) = (Some(serde_json::from_value::<Bounty>(owed).unwrap()), 0);
        let done = g.hero.bounties;
        take(&mut sim, spot);
        let g = sim.state.game.as_ref().unwrap();
        assert_eq!((g.place, g.hero.bounties), (Place::Level(5), done + 1), "{deed}");
        assert!(!g.gold.is_empty() && !g.loot.is_empty(), "{deed}: gold and a find at the hero's feet");
    }
}
