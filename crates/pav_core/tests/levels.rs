//! Shardfall levels: every designed level and a run of endless depths build and run, each
//! level's mechanics are in it and work (shrines, kegs, spikes, gates, wind, totems, lava,
//! ice, crumbling floors, wells, chests, time bubbles), the way down opens when the boss
//! falls, waypoints and travel work, and rewind stays exact in a level.

use glam::{Vec2, Vec3};
use pav_core::arpg::combat::Team;
use pav_core::arpg::data::data;
use pav_core::arpg::mechanics::{ChestState, FeatureKind};
use pav_core::arpg::world::{self, Mechanic};
use pav_core::arpg::{GameCmd, Place, SpotKind};
use pav_core::{InputFrame, Sim};

fn game(sim: &Sim) -> &pav_core::arpg::Game {
    sim.state.game.as_ref().unwrap()
}

fn level(sim: &Sim) -> &pav_core::arpg::mechanics::LevelState {
    game(sim).level.as_ref().unwrap()
}

/// A level with a sturdy hero who can take a few hits.
fn level_sim(depth: u32, seed: u64) -> Sim {
    let mut sim = Sim::new(&format!("level/{depth}"), seed).unwrap();
    let mut g = sim.state.game.take().unwrap();
    g.hero.level = 30;
    pav_core::arpg::refresh_hero(&mut sim, &mut g, true);
    sim.state.game = Some(g);
    sim
}

fn hero_feet(sim: &Sim) -> Vec3 {
    let p = sim.player().unwrap();
    p.pos - Vec3::Y * p.character.as_ref().unwrap().height() * 0.5
}

fn put_hero(sim: &mut Sim, at: Vec3) {
    let id = game(sim).hero_id.unwrap();
    sim.set_position(id, at);
}

fn has(sim: &Sim, pred: impl Fn(&FeatureKind) -> bool) -> bool {
    level(sim).features.iter().any(|f| pred(&f.kind))
}

#[test]
fn every_designed_level_builds_with_its_mechanics() {
    let d = data();
    assert_eq!(world::designed(&d), 12);
    for depth in 1..=12 {
        let sim = level_sim(depth, 100 + depth as u64);
        let g = game(&sim);
        assert_eq!(g.place, Place::Level(depth));
        let lv = level(&sim);
        let plan = world::plan(&d, depth);
        assert_eq!(lv.name, plan.name);
        assert!(g.spots.iter().any(|s| s.kind == SpotKind::Exit), "level {depth}: a way down");
        assert!(g.spots.iter().any(|s| s.kind == SpotKind::Portal), "level {depth}: a portal home");
        assert!(g.monsters_alive() >= 10, "level {depth}: {} monsters", g.monsters_alive());
        for m in &plan.mechanics {
            let present = match m {
                Mechanic::Shrines => has(&sim, |k| matches!(k, FeatureKind::Shrine { .. })),
                Mechanic::PowderKeg => has(&sim, |k| matches!(k, FeatureKind::Keg { .. })),
                Mechanic::Gauntlet => has(&sim, |k| matches!(k, FeatureKind::Spikes { .. })),
                Mechanic::RiftGates => has(&sim, |k| matches!(k, FeatureKind::Gate { .. })),
                Mechanic::Windways => has(&sim, |k| matches!(k, FeatureKind::Wind { .. })),
                Mechanic::Totems => has(&sim, |k| matches!(k, FeatureKind::Totem)),
                Mechanic::MoltenFloor => has(&sim, |k| matches!(k, FeatureKind::Lava { .. })),
                Mechanic::FrozenLake => has(&sim, |k| matches!(k, FeatureKind::Ice { .. })),
                Mechanic::CrumblingHalls => has(&sim, |k| matches!(k, FeatureKind::Crumble { .. })),
                Mechanic::LightlessDeep => has(&sim, |k| matches!(k, FeatureKind::Well { .. })),
                Mechanic::CursedVaults => has(&sim, |k| matches!(k, FeatureKind::Chest { .. })),
                Mechanic::TimeRift => has(&sim, |k| matches!(k, FeatureKind::Bubble { .. })),
            };
            assert!(present, "level {depth} ({}) is missing {:?}", plan.name, m);
        }
        assert_eq!(lv.boss.is_some(), plan.boss.is_some(), "level {depth}: boss");
        assert_eq!(lv.exit_open, plan.boss.is_none());
    }
}

#[test]
fn endless_depths_are_new_combinations_forever() {
    let d = data();
    let mut names = std::collections::BTreeSet::new();
    for depth in 13..=40 {
        let p = world::plan(&d, depth);
        assert!(p.endless);
        assert!(p.mechanics.len() >= 2, "depth {depth}: mechanics are combined");
        assert_eq!(p.monster_level, world::monster_level(&d, depth));
        assert_eq!(world::plan(&d, depth), p, "depth {depth}: the same depth is always the same place");
        names.insert(p.name.clone());
    }
    assert!(names.len() > 20, "names repeat too much: {names:?}");
    assert!(world::monster_level(&d, 40) > world::monster_level(&d, 13));
    assert!((13..=40).any(|n| world::plan(&d, n).boss.is_some()), "bosses in the depths");
    // A few actually build and run.
    for depth in [13, 18, 25, 61] {
        let mut sim = level_sim(depth, depth as u64);
        sim.run(30, &InputFrame::default());
        assert!(game(&sim).monsters_alive() > 0, "depth {depth}");
    }
}

#[test]
fn shrines_grant_boons() {
    let mut sim = level_sim(1, 7);
    let at = level(&sim).features.iter().find(|f| matches!(f.kind, FeatureKind::Shrine { .. })).unwrap().pos;
    put_hero(&mut sim, at + Vec3::new(0.0, 0.05, 0.6));
    sim.run(3, &InputFrame::default());
    let h = game(&sim).hero_actor().unwrap();
    assert!(!h.buffs.is_empty(), "a boon");
    assert!(has(&sim, |k| matches!(k, FeatureKind::Shrine { used: true, .. })));
}

#[test]
fn kegs_blow_up_monsters_and_each_other() {
    let mut sim = level_sim(2, 8);
    // Find a keg with a monster near it.
    let lv = level(&sim);
    let kegs: Vec<(pav_core::EntityId, Vec3)> =
        lv.features.iter().filter(|f| matches!(f.kind, FeatureKind::Keg { .. })).map(|f| (f.entity.unwrap(), f.pos)).collect();
    assert!(kegs.len() >= 4, "kegs: {}", kegs.len());
    let (keg, at) = kegs[0];
    let mut gm = sim.state.game.take().unwrap();
    let id = sim_spawn(&mut sim, &mut gm, at + Vec3::new(1.5, 0.1, 0.0));
    let life0 = gm.actors[&id].life;
    sim.state.game = Some(gm);
    // The keg dies (as if hit), then blows.
    let mut g = sim.state.game.take().unwrap();
    let mut ev = Vec::new();
    let dmg = pav_core::arpg::combat::Damage {
        amount: [10.0, 0.0, 0.0, 0.0, 0.0],
        crit: false,
        ailment: [0.0; 5],
        ailment_mult: 1.0,
        knockback: 0.0,
        source: g.hero_id,
        skill: 0,
        attack: true,
        melee: true,
    };
    pav_core::arpg::debug_hit(&mut sim, &mut g, keg, &dmg, &mut ev);
    sim.state.game = Some(g);
    sim.run(20, &InputFrame::default());
    let g = game(&sim);
    assert!(!g.actors.contains_key(&keg), "the keg is gone");
    let hurt = g.actors.get(&id).is_none_or(|a| a.dead || a.life < life0 * 0.5);
    assert!(hurt, "the monster next to it took the blast");
}

fn sim_spawn(sim: &mut Sim, g: &mut pav_core::arpg::Game, at: Vec3) -> pav_core::EntityId {
    let d = data();
    let spec = d.family("ghoul").unwrap().spec();
    pav_core::arpg::spawn_spec_into(sim, g, &spec, 10, pav_core::arpg::combat::Rarity::Normal, at, 999).unwrap()
}

#[test]
fn rift_gates_fold_the_map() {
    let mut sim = level_sim(4, 9);
    let lv = level(&sim);
    let (i, gate) = lv.features.iter().enumerate().find(|(_, f)| matches!(f.kind, FeatureKind::Gate { .. })).unwrap();
    let FeatureKind::Gate { to, .. } = gate.kind else { unreachable!() };
    assert_ne!(to, i);
    let (from, dest) = (gate.pos, lv.features[to].pos);
    put_hero(&mut sim, from + Vec3::Y * 0.05);
    sim.run(3, &InputFrame::default());
    let now = hero_feet(&sim);
    assert!((now - dest).length() < 4.0, "teleported next to the partner gate: {now} vs {dest}");
}

#[test]
fn wind_carries_and_lava_burns() {
    let mut sim = level_sim(7, 10);
    let lv = level(&sim);
    let wind = lv.features.iter().find_map(|f| match &f.kind {
        FeatureKind::Wind { min, max, dir, .. } => Some(((*min + *max) * 0.5, *dir)),
        _ => None,
    });
    let lava = lv.features.iter().find(|f| matches!(f.kind, FeatureKind::Lava { .. })).map(|f| f.pos).unwrap();
    if let Some((c, dir)) = wind {
        put_hero(&mut sim, Vec3::new(c.x, 0.05, c.y) - dir * 2.0);
        let before = hero_feet(&sim);
        sim.run(20, &InputFrame::default());
        let moved = (hero_feet(&sim) - before).dot(dir);
        assert!(moved > 0.8, "the wind carried the hero {moved} m");
    }
    put_hero(&mut sim, lava + Vec3::Y * 0.05);
    let life0 = game(&sim).hero_actor().unwrap().life;
    sim.run(60, &InputFrame::default());
    assert!(game(&sim).hero_actor().unwrap().life < life0, "lava burns");
}

#[test]
fn totems_ward_monsters_until_broken() {
    let mut sim = level_sim(6, 11);
    let lv = level(&sim);
    let (totem, at) =
        lv.features.iter().find_map(|f| matches!(f.kind, FeatureKind::Totem).then(|| (f.entity.unwrap(), f.pos))).unwrap();
    let mut gm = sim.state.game.take().unwrap();
    let id = sim_spawn(&mut sim, &mut gm, at + Vec3::new(2.0, 0.1, 0.0));
    sim.state.game = Some(gm);
    sim.run(3, &InputFrame::default());
    assert!(game(&sim).actors[&id].buffs.iter().any(|b| b.name == "Warded"), "warded near the totem");
    assert_eq!(game(&sim).actors[&totem].team, Team::Monster);
}

#[test]
fn ice_slides_and_frozen_monsters_shatter() {
    let mut sim = level_sim(8, 12);
    let lv = level(&sim);
    let (min, max) = lv
        .features
        .iter()
        .find_map(|f| match f.kind {
            FeatureKind::Ice { min, max } => Some((min, max)),
            _ => None,
        })
        .unwrap();
    let c = (min + max) * 0.5;
    let at = Vec3::new(c.x, 0.1, c.y);
    let mut gm = sim.state.game.take().unwrap();
    let id = sim_spawn(&mut sim, &mut gm, at);
    gm.actors.get_mut(&id).unwrap().ailments.freeze = 3.0;
    sim.state.game = Some(gm);
    sim.run(3, &InputFrame::default());
    let slide = sim.state.entities.get(id).unwrap().character.as_ref().unwrap().slide;
    assert!(slide > 0.5, "on ice: {slide}");
    let mut g = sim.state.game.take().unwrap();
    let dmg = pav_core::arpg::combat::Damage {
        amount: [1.0, 0.0, 0.0, 0.0, 0.0],
        crit: false,
        ailment: [0.0; 5],
        ailment_mult: 1.0,
        knockback: 0.0,
        source: g.hero_id,
        skill: 0,
        attack: true,
        melee: true,
    };
    let mut ev = Vec::new();
    pav_core::arpg::debug_hit(&mut sim, &mut g, id, &dmg, &mut ev);
    assert!(g.actors[&id].dead, "frozen on ice: shattered by a tiny hit");
    sim.state.game = Some(g);
}

#[test]
fn falling_through_crumbled_floor() {
    let mut sim = level_sim(9, 13);
    let safe = level(&sim).safe;
    let mut gm = sim.state.game.take().unwrap();
    let id = sim_spawn(&mut sim, &mut gm, Vec3::new(500.0, -6.0, 500.0));
    sim.state.game = Some(gm);
    put_hero(&mut sim, Vec3::new(500.0, -6.0, 503.0));
    sim.run(3, &InputFrame::default());
    let g = game(&sim);
    assert!(g.actors.get(&id).is_none_or(|a| a.dead), "the monster fell to its death");
    assert!((hero_feet(&sim) - safe).length() < 3.0, "the hero climbed back out");
}

#[test]
fn wells_light_the_dark() {
    let mut sim = level_sim(10, 14);
    let lv = level(&sim);
    assert!(lv.mood.sun < 0.1, "a dark level");
    let at = lv.features.iter().find(|f| matches!(f.kind, FeatureKind::Well { .. })).unwrap().pos;
    put_hero(&mut sim, at + Vec3::new(1.2, 0.05, 0.0));
    sim.run(3, &InputFrame::default());
    assert!(has(&sim, |k| matches!(k, FeatureKind::Well { lit: true })));
    assert!(game(&sim).hero_actor().unwrap().buffs.iter().any(|b| b.name == "Kindled"));
    assert_eq!(level(&sim).lanterns.len(), 1, "the hero carries a light");
}

#[test]
fn cursed_chests_call_keepers_then_pay_out() {
    let mut sim = level_sim(11, 15);
    let g = game(&sim);
    let spot = g.spots.iter().position(|s| s.kind == SpotKind::Chest).unwrap();
    let at = g.spots[spot].pos;
    put_hero(&mut sim, at + Vec3::new(1.6, 0.05, 0.0));
    sim.run(2, &InputFrame::default());
    sim.step(&InputFrame { cmd: Some(GameCmd::Use(spot as u32)), ..Default::default() });
    for wave in 1..=3 {
        sim.run(80, &InputFrame::default());
        let keepers: Vec<pav_core::EntityId> = level(&sim)
            .features
            .iter()
            .find_map(|f| match &f.kind {
                FeatureKind::Chest { spot: s, keepers, wave: w, .. } if *s == spot => {
                    assert_eq!(*w, wave);
                    Some(keepers.clone())
                }
                _ => None,
            })
            .unwrap();
        assert!(!keepers.is_empty(), "wave {wave} came");
        let g = sim.state.game.as_mut().unwrap();
        for k in keepers {
            if let Some(a) = g.actors.get_mut(&k) {
                a.life = 0.0;
                a.dead = true;
            }
        }
    }
    let loot0 = game(&sim).loot.len();
    sim.run(90, &InputFrame::default());
    assert!(has(&sim, |k| matches!(k, FeatureKind::Chest { state: ChestState::Open, .. })));
    assert!(game(&sim).loot.len() >= loot0 + 3, "treasure");
}

#[test]
fn time_bubbles_slow_monsters() {
    let mut sim = level_sim(12, 16);
    let lv = level(&sim);
    let at = lv.features.iter().find(|f| matches!(f.kind, FeatureKind::Bubble { .. })).unwrap().pos;
    let mut gm = sim.state.game.take().unwrap();
    let id = sim_spawn(&mut sim, &mut gm, at + Vec3::new(1.0, 0.1, 0.0));
    sim.state.game = Some(gm);
    sim.run(3, &InputFrame::default());
    assert!(game(&sim).actors[&id].ailments.chill.0 >= 0.6, "slowed");
}

#[test]
fn the_way_down_opens_when_the_boss_falls_and_waypoints_remember() {
    let mut sim = level_sim(4, 17);
    let g = game(&sim);
    let exit = g.spots.iter().position(|s| s.kind == SpotKind::Exit).unwrap();
    let at = g.spots[exit].pos;
    assert!(!level(&sim).exit_open);
    put_hero(&mut sim, at + Vec3::new(0.0, 0.05, 2.0));
    sim.step(&InputFrame { cmd: Some(GameCmd::Use(exit as u32)), ..Default::default() });
    assert_eq!(game(&sim).place, Place::Level(4), "sealed while the boss lives");
    let points = game(&sim).hero.bonus_points;
    let slay = |sim: &mut Sim| {
        let boss = level(sim).boss.unwrap();
        let a = sim.state.game.as_mut().unwrap().actors.get_mut(&boss).unwrap();
        (a.life, a.dead) = (0.0, true);
        sim.run(2, &InputFrame::default());
        assert!(level(sim).exit_open);
    };
    slay(&mut sim);
    assert_eq!(game(&sim).hero.bonus_points, points + 1, "a guardian pays a passive point as it falls");
    // It is told, after who fell, though the hero goes on at once.
    sim.step(&InputFrame { cmd: Some(GameCmd::Use(exit as u32)), ..Default::default() });
    let g = game(&sim);
    assert_eq!((g.place, g.hero.max_depth), (Place::Level(5), 5));
    let told = |sim: &Sim| game(sim).frame(sim).message.unwrap_or_default();
    assert!(told(&sim).contains(&pav_core::t!("msg.boss_slain", boss = "").trim().to_string()), "{}", told(&sim));
    sim.run(150, &InputFrame::default());
    assert_eq!(told(&sim), pav_core::t!("msg.boss_point"));
    // Once: not for the same one again.
    sim.step(&InputFrame { cmd: Some(GameCmd::Travel(Place::Level(4).code())), ..Default::default() });
    slay(&mut sim);
    assert_eq!(game(&sim).hero.bonus_points, points + 1);
    // Home, and back by waypoint.
    sim.step(&InputFrame { cmd: Some(GameCmd::Travel(Place::Town.code())), ..Default::default() });
    assert_eq!(game(&sim).place, Place::Town);
    sim.step(&InputFrame { cmd: Some(GameCmd::Travel(Place::Level(9).code())), ..Default::default() });
    assert_eq!(game(&sim).place, Place::Town, "level 9 is not reached yet");
    sim.step(&InputFrame { cmd: Some(GameCmd::Travel(Place::Level(3).code())), ..Default::default() });
    assert_eq!(game(&sim).place, Place::Level(3));
}

/// Every monster but the boss gone, so the bot has nothing else to fight.
fn only_the_boss(sim: &mut Sim) -> pav_core::EntityId {
    let boss = level(sim).boss.unwrap();
    for (id, a) in sim.state.game.as_mut().unwrap().actors.iter_mut() {
        if a.team == Team::Monster && *id != boss {
            a.life = 0.0;
            a.dead = true;
        }
    }
    boss
}

fn feet_of(sim: &Sim, id: pav_core::EntityId) -> Vec3 {
    let e = sim.state.entities.get(id).unwrap();
    e.pos - Vec3::Y * e.character.as_ref().unwrap().height() * 0.5
}

#[test]
fn the_boss_keeps_to_its_room() {
    // It gives up a hero who leaves the room by the way down and goes home. One that chased the
    // hero out stood against a wall wherever it lost them, with the exit sealed (level 7 stalled
    // the campaign bot that way, waiting by the exit).
    let mut sim = level_sim(7, 1);
    let lv = level(&sim).clone();
    let boss = lv.boss.unwrap();
    let lair = lv.layout.rooms[lv.layout.exit].rect;
    let start = lv.layout.rooms[0].rect.center();
    let near = feet_of(&sim, boss) + Vec3::new(0.0, 0.05, 4.0);
    put_hero(&mut sim, near);
    sim.run(60, &InputFrame::default());
    assert!(game(&sim).actors[&boss].brain.as_ref().unwrap().aggro, "it fights a hero in its room");
    put_hero(&mut sim, Vec3::new(start.x, 0.05, start.y));
    sim.run(60 * 8, &InputFrame::default());
    let at = feet_of(&sim, boss);
    assert!(!game(&sim).actors[&boss].brain.as_ref().unwrap().aggro, "it let the hero go");
    assert!(lair.contains(glam::Vec2::new(at.x, at.z)), "it stays in its room: {at}");
    // Met at the door it stays inside, and no wind takes it out of it.
    let door = lv.layout.corridors.iter().find_map(|c| {
        let c = c.rect.center();
        ((c.x - lair.center().x).abs() + (c.y - lair.center().y).abs() < 30.0).then_some(c)
    });
    let door = door.expect("a corridor to its room");
    for _ in 0..8 {
        let by_the_door = Vec3::new(door.x, 0.05, door.y).lerp(feet_of(&sim, boss), 0.2);
        put_hero(&mut sim, by_the_door);
        sim.run(60, &InputFrame::default());
        let at = feet_of(&sim, boss);
        assert!(lair.shrink(-1.5).contains(glam::Vec2::new(at.x, at.z)), "it stays by its door: {at}");
    }
    // Out of it all the same (a leap), it is home once nobody is there to see.
    sim.set_position(boss, Vec3::new(door.x, 0.05, door.y));
    put_hero(&mut sim, Vec3::new(start.x, 0.05, start.y));
    sim.run(5, &InputFrame::default());
    let at = feet_of(&sim, boss);
    assert!(lair.contains(glam::Vec2::new(at.x, at.z)), "it went home: {at}");
}

/// Where a room's wind and a corridor's overlap they blow as one: together they outran the hero,
/// who could not walk in (level 5, seed 5).
#[test]
fn every_wind_can_be_walked_against() {
    use pav_core::arpg::mechanics::FeatureKind;
    let mut met = 0;
    for seed in 1..=6 {
        let mut sim = level_sim(5, seed);
        let lv = level(&sim).clone();
        let winds: Vec<_> = lv
            .features
            .iter()
            .filter_map(|f| match f.kind {
                FeatureKind::Wind { min, max, dir, .. } => Some((min, max, dir)),
                _ => None,
            })
            .collect();
        for (i, a) in winds.iter().enumerate() {
            for b in &winds[i + 1..] {
                let (min, max) = (a.0.max(b.0), a.1.min(b.1));
                if max.x - min.x < 1.0 || max.y - min.y < 1.0 || a.2.dot(b.2) < 0.5 {
                    continue;
                }
                met += 1;
                let c = (min + max) * 0.5;
                put_hero(&mut sim, Vec3::new(c.x, 0.05, c.y));
                let (from, to) = (sim.player().unwrap().pos, glam::Vec2::new(-a.2.x, -a.2.z));
                sim.run(30, &InputFrame { move_dir: to, ..Default::default() });
                let went = sim.player().unwrap().pos - from;
                assert!(went.dot(-a.2) > 0.5, "seed {seed} at {c}: {went}");
            }
        }
    }
    assert!(met > 0, "no two winds overlap");
}

#[test]
fn the_bot_walks_round_rift_gates() {
    // A gate on the way to the exit folds the hero back toward the start; the bot's walks keep
    // off them (level 4, seed 3 looped the campaign through them for two hours).
    let mut sim = level_sim(4, 9);
    // A tick builds the level's grid (its monsters chase along it).
    sim.run(1, &InputFrame::default());
    let boss = only_the_boss(&mut sim);
    sim.state.game.as_mut().unwrap().actors.get_mut(&boss).unwrap().dead = true;
    sim.run(2, &InputFrame::default());
    let lv = level(&sim);
    assert!(lv.exit_open);
    let gates: Vec<(Vec3, usize)> = lv
        .features
        .iter()
        .filter_map(|f| match f.kind {
            FeatureKind::Gate { to, .. } => Some((f.pos, to)),
            _ => None,
        })
        .collect();
    assert!(!gates.is_empty());
    // Start 3 m behind a gate, on the line the way to the exit leaves it by: walking that line
    // goes through the gate.
    let exit = game(&sim).spots[lv.exit_spot].pos;
    let nav = lv.nav.clone().unwrap();
    let (gate, way) = gates.iter().find_map(|(g, _)| Some((*g, nav.path(*g, exit)?))).expect("a gate on a walk to the exit");
    let next = way.into_iter().find(|w| (*w - gate).length() > 1.5).unwrap();
    let back = Vec3::new(gate.x - next.x, 0.0, gate.z - next.z).normalize();
    let at = gate + back * 3.0;
    assert!(nav.walkable(at) && nav.clear(at, next), "a straight walk from {at} to {next} crosses the gate");
    put_hero(&mut sim, at + Vec3::Y * 0.05);
    sim.run(2, &InputFrame::default());
    let mut bot = pav_core::arpg::bot::Bot::default();
    let mut last = hero_feet(&sim);
    for _ in 0..60 * 60 {
        let f = bot.input(&sim);
        sim.step(&f);
        if game(&sim).place != Place::Level(4) {
            return;
        }
        let now = hero_feet(&sim);
        assert!((now - last).length() < 5.0, "the hero went through a gate: {last} to {now}");
        last = now;
    }
    panic!("the bot did not reach the way down");
}

#[test]
fn the_bot_walks_round_powder_kegs() {
    // Kegs are solid but actors, which the level's grid leaves out: the campaign bot pressed
    // into three of them on level 4 (campaign seed 3) for the rest of the hour, planning
    // through them. Here, the first three on level 2 that stand across the way like that.
    let across = |sim: &mut Sim| {
        sim.run(1, &InputFrame::default());
        let kegs: Vec<Vec3> =
            level(sim).features.iter().filter(|f| matches!(f.kind, FeatureKind::Keg { .. })).map(|f| f.pos).collect();
        let mid = kegs.iter().find_map(|k| {
            let near: Vec<Vec3> = kegs.iter().filter(|o| (**o - *k).length() < 2.2).copied().collect();
            (near.len() >= 3).then(|| near.iter().copied().sum::<Vec3>() / near.len() as f32)
        })?;
        // Nothing to fight (level 2 has no boss: its way down is open).
        for a in sim.state.game.as_mut().unwrap().actors.values_mut().filter(|a| a.team == Team::Monster) {
            a.life = 0.0;
            a.dead = true;
        }
        sim.run(2, &InputFrame::default());
        let lv = level(sim);
        assert!(lv.exit_open);
        // Start behind the kegs on the grid's way to the exit, which walks straight through them.
        let exit = game(sim).spots[lv.exit_spot].pos;
        let nav = lv.nav.clone().unwrap();
        let next = nav.path(mid, exit)?.into_iter().find(|w| (*w - mid).length() > 2.5)?;
        let ahead = Vec3::new(next.x - mid.x, 0.0, next.z - mid.z).normalize();
        let at = mid - ahead * 2.4;
        (nav.walkable(at) && nav.clear(at, next)).then_some((mid, ahead, at))
    };
    let (mut sim, (mid, ahead, at)) = (1..400)
        .find_map(|seed| {
            let mut sim = level_sim(2, seed);
            across(&mut sim).map(|found| (sim, found))
        })
        .expect("a level 2 with three kegs across the way");
    put_hero(&mut sim, at + Vec3::Y * 0.05);
    sim.run(2, &InputFrame::default());
    let mut bot = pav_core::arpg::bot::Bot::default();
    for _ in 0..60 * 20 {
        let f = bot.input(&sim);
        sim.step(&f);
        if (hero_feet(&sim) - mid).dot(ahead) > 3.0 || game(&sim).place != Place::Level(2) {
            return;
        }
    }
    panic!("the bot stayed behind the kegs at {mid} (hero at {})", hero_feet(&sim));
}

// ------------------------------------------------- dressing (asset plan SF-1, SF-2)

/// Depths the dressing checks cover: every designed level and three endless ones.
const DRESSED: [u32; 15] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 17, 25];

/// A level from a fresh simulation, dressed or bare.
fn built(depth: u32, seed: u64, dress: bool) -> Sim {
    let mut sim = Sim::empty(seed);
    world::build_level_with(&mut sim, depth, None, dress);
    sim
}

/// What dressing must never change: the features, every actor (monsters, kegs, totems, the
/// boss: id, name, rarity, where), the spots (the exit, the portal), the seal and the random
/// stream.
fn mechanics_of(sim: &Sim) -> String {
    let g = game(sim);
    let lv = level(sim);
    let actors: Vec<String> = g
        .actors
        .iter()
        .map(|(id, a)| format!("{} {} {:?} {:?}", id.0, a.name, a.rarity, sim.state.entities.get(*id).map(|e| e.pos)))
        .collect();
    format!("{:?}\n{actors:?}\n{:?}\n{:?} {:?}\n{:?}", lv.features, g.spots, lv.seal, lv.boss, sim.state.rng)
}

#[test]
fn dressing_never_moves_mechanics_or_monsters() {
    for depth in DRESSED {
        let seed = 40 + depth as u64;
        let (dressed, bare) = (built(depth, seed, true), built(depth, seed, false));
        assert_eq!(mechanics_of(&dressed), mechanics_of(&bare), "depth {depth}: dressing moved something");
        let props = dressed.state.statics.prop_count();
        let rooms = level(&dressed).layout.rooms.len();
        assert!(props >= rooms * 2, "depth {depth}: {props} props in {rooms} rooms");
        assert_eq!(bare.state.statics.prop_count(), 0);
    }
}

#[test]
fn dressing_is_reproducible() {
    for depth in [1, 17] {
        let (a, b) = (built(depth, 5, true), built(depth, 5, true));
        let props = |sim: &Sim| {
            let all: Vec<_> = sim.state.statics.chunks.values().flat_map(|c| c.props.clone()).collect();
            serde_json::to_string(&all).unwrap()
        };
        assert_eq!(props(&a), props(&b), "depth {depth}");
        assert_eq!(a.state_hash(), b.state_hash(), "depth {depth}");
    }
}

/// The plan's budget is 16 KB of snapshot per level for the dressing, about 80 B a prop. The
/// bake itself (the props' records and the palettes) keeps it; a solid prop's collider adds
/// rapier's own ~530 B on top (the old hard-coded dressing cost 75-80 KB per level in all).
#[test]
fn dressing_snapshot_cost() {
    fn bytes(value: &impl serde::Serialize) -> usize {
        let mut out = Vec::new();
        ciborium::into_writer(value, &mut out).unwrap();
        out.len()
    }
    for depth in [1, 6, 7, 17, 25] {
        let (dressed, bare) = (built(depth, 3, true), built(depth, 3, false));
        let props: Vec<_> = dressed.state.statics.chunks.values().flat_map(|c| c.props.clone()).collect();
        let solid = props.iter().filter(|p| p.collider.is_some()).count();
        let bake = bytes(&dressed.state.statics) - bytes(&bare.state.statics);
        let colliders = bytes(&dressed.state.physics) - bytes(&bare.state.physics);
        let total = bytes(&dressed.snapshot()) - bytes(&bare.snapshot());
        let n = props.len();
        assert!(bytes(&props) <= n * 80, "depth {depth}: {} B of records for {n} props", bytes(&props));
        assert!(bake <= 16 * 1024, "depth {depth}: the bake is {bake} B");
        let boxes = dressed.state.physics.colliders.len() - bare.state.physics.colliders.len();
        // (Rapier's tree grows by doubling: the dressed level may be just past a step of it.)
        let step = if dressed.state.physics.colliders.len().ilog2() > bare.state.physics.colliders.len().ilog2() {
            24 * 1024
        } else {
            0
        };
        assert!(colliders <= boxes * 600 + step, "depth {depth}: {colliders} B for {boxes} colliders of {solid} props");
        assert_eq!(total, bake + colliders, "depth {depth}: nothing else grows");
    }
}

#[test]
fn dressing_keeps_paths() {
    for depth in DRESSED {
        let seed = 60 + depth as u64;
        let (dressed, bare) = (built(depth, seed, true), built(depth, seed, false));
        let grid = |sim: &Sim| {
            let mut lv = level(sim).clone();
            lv.nav_grid(sim, &game(sim).actors)
        };
        let (gd, gb) = (grid(&dressed), grid(&bare));
        let start = dressed.state.spawn;
        let exit = game(&dressed).spots.iter().find(|s| s.kind == SpotKind::Exit).unwrap().pos;
        assert!(gd.path(start, exit).is_some(), "depth {depth}: the way out is blocked");
        // Every room the bare level reaches, the dressed one still does.
        for (i, room) in level(&dressed).layout.rooms.iter().enumerate() {
            let Some(cell) = gb.nearest_open(Vec3::new(room.rect.center().x, 0.0, room.rect.center().y)) else { continue };
            let goal = gb.center(cell);
            if gb.path(start, goal).is_some() {
                assert!(gd.path(start, goal).is_some(), "depth {depth}: room {i} is cut off");
            }
        }
    }
}

#[test]
fn baked_props_collide_sleep_and_restore() {
    let mut sim = Sim::new("empty", 1).unwrap();
    // In a region of its own, away from the floor.
    let at = Vec3::new(100.0, 0.0, 100.0);
    let prop = pav_core::statics::StaticProp::new("LIB/core/crate_stack", at, glam::Quat::IDENTITY, 1.0, 0, true);
    let st = &mut sim.state;
    let key = st.statics.add_prop(&mut st.physics, prop).unwrap();
    let colliders = sim.state.physics.colliders.len();
    let ray = |sim: &mut Sim| {
        sim.step(&InputFrame::default());
        let from = Vec3::new(96.0, 0.5, 100.0);
        pav_core::projectile::static_hit(&sim.state.physics, from, Vec3::X, 10.0, None).is_some()
    };
    assert!(ray(&mut sim), "the crate stack is solid");
    let st = &mut sim.state;
    assert!(st.statics.deactivate(&mut st.physics, key));
    assert_eq!(sim.state.physics.colliders.len(), colliders - 1, "asleep: no collider");
    assert!(!ray(&mut sim));
    let st = &mut sim.state;
    assert!(st.statics.activate(&mut st.physics, key));
    assert!(ray(&mut sim), "awake again");
    // A snapshot carries it by name and restores it whole.
    let hash = sim.state_hash();
    let mut bytes = Vec::new();
    ciborium::into_writer(&sim.snapshot(), &mut bytes).unwrap();
    sim.restore(ciborium::from_reader(&bytes[..]).unwrap());
    assert_eq!(sim.state.statics.prop_count(), 1);
    assert_eq!(sim.state_hash(), hash);
    assert!(ray(&mut sim));
    // An asset this build lacks is refused.
    let bad = pav_core::statics::StaticProp::new("LIB/core/no_such", at, glam::Quat::IDENTITY, 1.0, 0, true);
    let st = &mut sim.state;
    assert!(st.statics.add_prop(&mut st.physics, bad).is_err());
}

#[test]
fn rewind_is_exact_in_a_level() {
    let mut sim = level_sim(6, 18);
    sim.history.enabled = true;
    // Walk into the first room and let things happen.
    let inp = InputFrame { move_dir: glam::Vec2::new(0.0, 1.0), ..Default::default() };
    sim.run(60 * 4, &inp);
    let tick = sim.state.tick;
    let hash = sim.state_hash();
    assert!(sim.rewind_to(tick - 100));
    assert!(sim.rewind_to(tick));
    assert_eq!(sim.state_hash(), hash);
}

/// Two who race down the same seed meet the same foes, name for name, whatever each did on the way.
#[test]
fn a_rounds_levels_are_the_same_for_everybody() {
    let foes = |wait: u32| {
        let mut sim = pav_core::arpg::round::round_sim(21, "wanderer");
        (0..wait).for_each(|_| sim.step(&Default::default()));
        let g = sim.state.game.as_mut().unwrap();
        g.hero.max_depth = 4;
        g.travel = Some(pav_core::arpg::Place::Level(4).code());
        sim.step(&Default::default());
        let g = sim.state.game.as_ref().unwrap();
        assert_eq!(g.place, pav_core::arpg::Place::Level(4));
        let all = g.actors.values().filter(|a| a.team == pav_core::arpg::combat::Team::Monster);
        all.map(|a| (a.name.clone(), a.affixes.clone(), a.sheet.life_max.to_bits())).collect::<Vec<_>>()
    };
    let (one, other) = (foes(0), foes(77));
    assert!(one.len() > 15 && one == other, "{} and {}", one.len(), other.len());
}

/// The way on leads from where the hero is: past a shortcut, not back to the rooms it left out.
#[test]
fn a_shortcut_is_not_taken_back() {
    let mut sim = level_sim(4, 7);
    let (gate, to) = level(&sim)
        .features
        .iter()
        .find_map(|f| match f.kind {
            FeatureKind::Gate { .. } => Some((f.pos, f.room)),
            _ => None,
        })
        .unwrap();
    put_hero(&mut sim, gate);
    sim.run(30, &InputFrame::default());
    let l = &level(&sim).layout;
    let at = |sim: &Sim| hero_feet(sim);
    let here = l.place_of(Vec2::new(at(&sim).x, at(&sim).z)).unwrap();
    assert_ne!(here, to, "it folds the map");
    let exit = l.rooms[l.exit].rect.center();
    let left = l.steps(here, l.exit).unwrap().len();
    // (Shown again after a while without anything new.)
    let mut g = sim.state.game.take().unwrap();
    g.actors.retain(|_, a| a.team == Team::Hero);
    sim.state.game = Some(g);
    sim.run(60 * 16, &InputFrame::default());
    let way = sim.frame().game.unwrap().level.as_ref().unwrap().way.expect("it is shown");
    let next = l_steps_from(&sim, way, exit);
    assert!(next <= left, "{next} rooms from there, {left} from here");
}

/// How many rooms lie between a spot and the room with that middle.
fn l_steps_from(sim: &Sim, from: Vec3, to: Vec2) -> usize {
    let l = &level(sim).layout;
    l.steps(l.place_of(Vec2::new(from.x, from.z)).unwrap(), l.place_of(to).unwrap()).unwrap().len()
}

/// Who has just come down isn't offered the way back at once: it is there as soon as they have been away from it.
#[test]
fn the_portal_one_comes_by_is_offered_later() {
    let mut sim = level_sim(1, 3);
    let portal = game(&sim).spots.iter().position(|s| s.kind == SpotKind::Portal).unwrap();
    let at = game(&sim).spots[portal].pos;
    let offered = |sim: &Sim| game(sim).frame(sim).near;
    put_hero(&mut sim, at + Vec3::new(0.0, 0.05, 1.0));
    sim.run(30, &InputFrame::default());
    assert_eq!(offered(&sim), None);
    assert!(game(&sim).near_spot(&sim) == Some(portal), "it can be used all the same");
    put_hero(&mut sim, at + Vec3::new(0.0, 0.05, 7.0));
    sim.run(2, &InputFrame::default());
    put_hero(&mut sim, at + Vec3::new(0.0, 0.05, 1.0));
    sim.run(2, &InputFrame::default());
    assert_eq!(offered(&sim), Some(portal));
}

/// The last guardian of the designed levels is the end of the game, in the player's own numbers; once, and the game goes on.
#[test]
fn the_descent_has_an_end() {
    let mut sim = level_sim(12, 3);
    let g = sim.state.game.as_mut().unwrap();
    (g.hero.played, g.hero.deaths, g.hero.kills, g.hero.max_depth) = (1800.0, 3, 900, 12);
    let slay = |sim: &mut Sim| {
        let boss = level(sim).boss.unwrap();
        let a = sim.state.game.as_mut().unwrap().actors.get_mut(&boss).unwrap();
        (a.life, a.dead) = (0.0, true);
        sim.run(2, &InputFrame::default());
    };
    let told = |sim: &Sim| game(sim).frame(sim).hero.unwrap().done;
    slay(&mut sim);
    assert_eq!(told(&sim), None, "the guardian falls first");
    sim.run(180, &InputFrame::default());
    let done = told(&sim).expect("the end");
    assert!((1800.0..1801.0).contains(&done.secs) && (done.falls, done.kills) == (3, 900), "{done:?}");
    sim.run(60 * 13, &InputFrame::default());
    assert_eq!(told(&sim), None, "and on");
    sim.step(&InputFrame { cmd: Some(GameCmd::Travel(Place::Level(12).code())), ..Default::default() });
    slay(&mut sim);
    sim.run(240, &InputFrame::default());
    assert_eq!((told(&sim), game(&sim).hero.done.unwrap().secs), (None, done.secs), "once");
    // Who goes home in the middle of it isn't followed there, nor told the rest of it another day.
    let g = sim.state.game.as_mut().unwrap();
    g.hero.done.as_mut().unwrap().told = 4.0;
    sim.run(2, &InputFrame::default());
    assert!(told(&sim).is_some());
    sim.step(&InputFrame { cmd: Some(GameCmd::Travel(Place::Town.code())), ..Default::default() });
    sim.run(5, &InputFrame::default());
    assert_eq!((game(&sim).place, told(&sim)), (Place::Town, None));
    sim.step(&InputFrame { cmd: Some(GameCmd::Travel(Place::Level(3).code())), ..Default::default() });
    sim.run(5, &InputFrame::default());
    assert_eq!((game(&sim).place, told(&sim)), (Place::Level(3), None));
}
