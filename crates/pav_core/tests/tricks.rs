//! What some foes do besides their skills (`arpg::tricks`): a shield to get round, a caller that
//! raises the fallen, a spider under the floor, a beetle that runs off with the gold, a bomb.

use glam::Vec3;
use pav_core::arpg::combat::{Damage, Rarity, Team};
use pav_core::arpg::{Game, debug_hit};
use pav_core::{EntityId, InputFrame, Sim};

fn arena() -> Sim {
    let mut sim = Sim::new("arena", 4).unwrap();
    let g = sim.state.game.as_mut().unwrap();
    g.arena = None;
    let hero = g.hero_id.unwrap();
    let a = g.actors.get_mut(&hero).unwrap();
    (a.sheet.life_max, a.life) = (1.0e4, 1.0e4);
    sim.run(2, &InputFrame::default());
    sim
}

fn game(sim: &Sim) -> &Game {
    sim.state.game.as_ref().unwrap()
}

fn hero(sim: &Sim) -> EntityId {
    game(sim).hero_id.unwrap()
}

fn spawn(sim: &mut Sim, family: &str, at: Vec3) -> EntityId {
    sim.spawn_monster(family, 5, Rarity::Normal, at, 77).unwrap()
}

/// A blow by the hero, from where they stand or from `from`.
fn blow(sim: &mut Sim, target: EntityId, amount: f32) -> f32 {
    let by = hero(sim);
    let mut g = sim.state.game.take().unwrap();
    let dmg = Damage { amount: [amount, 0.0, 0.0, 0.0, 0.0], source: Some(by), ailment_mult: 1.0, ..Default::default() };
    let dealt = debug_hit(sim, &mut g, target, &dmg, &mut Vec::new());
    sim.state.game = Some(g);
    dealt
}

fn kill(sim: &mut Sim, id: EntityId) {
    sim.state.game.as_mut().unwrap().actors.get_mut(&id).unwrap().life = 0.01;
    blow(sim, id, 1.0e6);
    sim.run(1, &InputFrame::default());
}

fn stand(sim: &mut Sim, at: Vec3) {
    let id = hero(sim);
    sim.set_position(id, at + Vec3::Y * 0.02);
}

fn near(a: Vec3, b: Vec3) -> f32 {
    Vec3::new(a.x - b.x, 0.0, a.z - b.z).length()
}

/// A shield stops most of what comes from the front, nothing from behind, and nothing while its
/// bearer swings; it turns slower than a hero gets round.
#[test]
fn a_shield_has_to_be_got_round() {
    let mut sim = arena();
    let at = Vec3::new(0.0, 0.05, 0.0);
    let id = spawn(&mut sim, "rimeguard", at);
    stand(&mut sim, Vec3::new(0.0, 0.0, 3.5));
    sim.run(120, &InputFrame::default());
    // (Out of its reach, so that it stands behind its shield.)
    let mut hit = |from: Vec3, swings: bool| -> f32 {
        let keep = sim.state.clone();
        let g = sim.state.game.as_mut().unwrap();
        let a = g.actors.get_mut(&id).unwrap();
        (a.life, a.cast) = (a.sheet.life_max, None);
        if swings {
            let skill = a.skills[0];
            let mut g = sim.state.game.take().unwrap();
            assert!(pav_core::arpg::skills::try_cast(&mut g, &mut sim, id, skill, from));
            sim.state.game = Some(g);
        }
        // The blow comes from `from`.
        let by = hero(&sim);
        let mut g = sim.state.game.take().unwrap();
        let dmg = Damage { amount: [20.0, 0.0, 0.0, 0.0, 0.0], source: Some(by), ailment_mult: 1.0, ..Default::default() };
        let dealt = pav_core::arpg::debug_hit_from(&mut sim, &mut g, id, &dmg, from, &mut Vec::new());
        sim.state.game = Some(g);
        sim.state = keep;
        dealt
    };
    let feet = at;
    let front = Vec3::new(0.0, 0.0, 3.5);
    let (ahead, behind, open) = (hit(front, false), hit(feet - (front - feet), false), hit(front, true));
    assert!(ahead < behind * 0.4, "from the front {ahead}, from behind {behind}");
    assert!((open - behind).abs() < 1e-3, "it swings: {open}");
    // Round it, and it takes a moment to turn.
    stand(&mut sim, Vec3::new(0.0, 0.0, -3.5));
    sim.run(20, &InputFrame::default());
    let id_facing = |sim: &Sim| sim.state.entities.get(id).unwrap().character.as_ref().unwrap().facing;
    assert!(id_facing(&sim).cos() > 0.3, "it still looks the other way: {}", id_facing(&sim));
    sim.run(150, &InputFrame::default());
    assert!(id_facing(&sim).cos() < -0.8, "it has turned: {}", id_facing(&sim));
}

/// What falls near a caller gets up again, once, with part of its life and nothing to give; with the
/// caller gone it stays down.
#[test]
fn a_caller_raises_the_fallen_once() {
    for with_caller in [true, false] {
        let mut sim = arena();
        stand(&mut sim, Vec3::new(0.0, 0.0, 14.0));
        let caller = with_caller.then(|| spawn(&mut sim, "gravecaller", Vec3::new(0.0, 0.05, 0.0)));
        let ghoul = spawn(&mut sim, "ghoul", Vec3::new(2.0, 0.05, 2.0));
        // (The caller alone is awake, and nobody comes near.)
        let g = sim.state.game.as_mut().unwrap();
        if let Some(c) = caller {
            g.actors.get_mut(&c).unwrap().brain.as_mut().unwrap().aggro = true;
        }
        let (full, kills) = (g.actors[&ghoul].sheet.life_max, g.hero.kills);
        kill(&mut sim, ghoul);
        assert_eq!(game(&sim).hero.kills, kills + 1);
        let xp = game(&sim).hero.xp;
        let mut risen = None;
        for _ in 0..60 * 9 {
            sim.run(1, &InputFrame::default());
            stand(&mut sim, Vec3::new(0.0, 0.0, 14.0));
            risen = risen.or(game(&sim).actors.iter().find(|(_, a)| a.tricks.raised).map(|(id, a)| (*id, a.life)));
        }
        assert_eq!(risen.is_some(), with_caller, "raised by its caller, or not at all");
        let Some((id, life)) = risen else { continue };
        assert!((life - full * 0.5).abs() < full * 0.02, "half its life: {life} of {full}");
        kill(&mut sim, id);
        assert_eq!((game(&sim).hero.kills, game(&sim).hero.xp), (kills + 1, xp), "nothing twice");
        sim.run(60 * 9, &InputFrame::default());
        assert!(!game(&sim).actors.values().any(|a| a.tricks.raised && !a.dead), "down for good");
    }
}

/// Under the floor nobody sees it or hits it. Who comes near is warned, and hurt only if they stay.
#[test]
fn what_lies_under_the_floor_bursts_out() {
    for stays in [true, false] {
        let mut sim = arena();
        let at = Vec3::new(0.0, 0.05, 0.0);
        stand(&mut sim, Vec3::new(0.0, 0.0, 9.0));
        let id = spawn(&mut sim, "lurker", at);
        sim.run(60, &InputFrame::default());
        let seen = |sim: &mut Sim| sim.frame().game.unwrap().actors.iter().any(|a| a.id == id);
        assert!(!seen(&mut sim), "out of sight");
        assert_eq!(blow(&mut sim, id, 50.0), 0.0, "and out of reach");
        assert!(sim.state.entities.find("~mound").is_some(), "but the ground gives it away");
        stand(&mut sim, Vec3::new(0.0, 0.0, 1.6));
        sim.run(2, &InputFrame::default());
        assert!(seen(&mut sim) && sim.state.entities.find("~mound").is_none());
        if !stays {
            stand(&mut sim, Vec3::new(0.0, 0.0, 9.0));
        }
        let who = hero(&sim);
        let life = game(&sim).actors[&who].life;
        sim.run(33, &InputFrame::default());
        assert_eq!(game(&sim).actors[&who].life < life, stays, "hurt only if they stay");
    }
}

/// Nothing gets at what lies under the floor, a burning aura no more than a blow.
#[test]
fn an_aura_burns_nothing_under_the_floor() {
    use pav_core::arpg::powers::{Power, PowerKind};
    let mut sim = arena();
    let at = sim.feet(hero(&sim)).unwrap() + Vec3::new(4.2, 0.0, 0.0);
    let id = spawn(&mut sim, "lurker", at);
    sim.run(2, &InputFrame::default());
    assert!(game(&sim).actors[&id].tricks.under.is_some(), "it waits");
    let me = hero(&sim);
    let aura = Power::new(PowerKind::IgniteAura, 6.0, 50.0);
    sim.state.game.as_mut().unwrap().actors.get_mut(&me).unwrap().powers.push(aura);
    sim.run(90, &InputFrame::default());
    let a = &game(&sim).actors[&id];
    assert!(a.life >= a.sheet.life_max && a.ailments.ignite.time <= 0.0);
}

/// A scarab runs from whoever is after it, sheds gold as it is hurt, leaves treasure when it is
/// caught and is gone when its time is up.
#[test]
fn a_scarab_runs_off_with_the_gold() {
    let mut sim = arena();
    stand(&mut sim, Vec3::new(0.0, 0.0, 6.0));
    let id = spawn(&mut sim, "gilded_scarab", Vec3::ZERO);
    let before = near(sim.feet(id).unwrap(), sim.feet(hero(&sim)).unwrap());
    sim.run(90, &InputFrame::default());
    assert!(near(sim.feet(id).unwrap(), sim.feet(hero(&sim)).unwrap()) > before + 2.0, "it runs");
    let keep = sim.state.clone();
    let half = game(&sim).actors[&id].sheet.life_max * 0.5;
    sim.state.game.as_mut().unwrap().actors.get_mut(&id).unwrap().life = half;
    sim.run(2, &InputFrame::default());
    assert!(game(&sim).gold.len() >= 3, "gold falls off it: {}", game(&sim).gold.len());
    let (gold, loot) = (game(&sim).gold.len(), game(&sim).loot.len());
    kill(&mut sim, id);
    assert!(game(&sim).gold.len() >= gold + 7 && game(&sim).loot.len() >= loot + 2, "and the rest when it is caught");
    sim.state = keep;
    sim.run(60 * 20, &InputFrame::default());
    assert!(!game(&sim).actors.contains_key(&id) && game(&sim).loot.is_empty(), "gone, and its gold with it");
}

/// A walking bomb takes its friends with it: a moment after it falls, and whoever felled it has felled
/// them.
#[test]
fn a_bomb_takes_its_friends_with_it() {
    let mut sim = arena();
    // (Too far off for them to come.)
    stand(&mut sim, Vec3::new(0.0, 0.0, 14.0));
    let bomb = spawn(&mut sim, "fusewick", Vec3::ZERO);
    let friends: Vec<EntityId> = (0..3).map(|k| spawn(&mut sim, "ghoul", Vec3::new(k as f32 - 1.0, 0.05, 1.0))).collect();
    let far = spawn(&mut sim, "ghoul", Vec3::new(-7.0, 0.05, 0.0));
    let kills = game(&sim).hero.kills;
    kill(&mut sim, bomb);
    let life = |sim: &Sim, id: EntityId| game(sim).actors.get(&id).map_or(0.0, |a| a.life / a.sheet.life_max);
    assert!(friends.iter().all(|f| life(&sim, *f) == 1.0), "not at once");
    sim.run(45, &InputFrame::default());
    assert!(friends.iter().all(|f| life(&sim, *f) < 0.4), "{:?}", friends.iter().map(|f| life(&sim, *f)).collect::<Vec<_>>());
    assert_eq!(life(&sim, far), 1.0);
    let finished = friends.iter().filter(|f| life(&sim, **f) == 0.0).count() as u64;
    assert_eq!(game(&sim).hero.kills, kills + 1 + finished);
}

/// The first of a kind says how to fight it, once.
#[test]
fn a_new_foe_says_what_it_asks() {
    let mut sim = arena();
    stand(&mut sim, Vec3::new(0.0, 0.0, 8.0));
    for first in [true, false] {
        let id = spawn(&mut sim, "gravecaller", Vec3::ZERO);
        sim.run(30, &InputFrame::default());
        let said = game(&sim).word.as_ref().map(|w| w.0.clone());
        assert_eq!(said.is_some_and(|s| s.contains("Gravecaller")), first);
        kill(&mut sim, id);
        sim.run(60 * 5, &InputFrame::default());
    }
}

/// A fight with all of them rewinds and plays again exactly.
#[test]
fn tricks_rewind_exactly() {
    let mut sim = arena();
    for (k, f) in ["rimeguard", "gravecaller", "lurker", "fusewick", "gilded_scarab", "ghoul", "ghoul"].iter().enumerate() {
        spawn(&mut sim, f, Vec3::new(k as f32 * 2.0 - 6.0, 0.05, -4.0));
    }
    let mut bot = pav_core::arpg::bot::Bot::default();
    sim.run(100, &InputFrame::default());
    bot.run(&mut sim, 60 * 8);
    let (tick, hash) = (sim.state.tick, sim.state_hash());
    assert!(game(&sim).actors.values().filter(|a| a.team == Team::Monster).count() < 8, "some have fallen");
    assert!(sim.rewind_to(tick - 300) && sim.rewind_to(tick));
    assert_eq!(sim.state_hash(), hash);
}

/// Who leaves a bomb behind isn't met by it in town.
#[test]
fn a_lit_bomb_stays_where_it_was() {
    let mut sim = arena();
    let at = sim.feet(hero(&sim)).unwrap() + Vec3::new(1.0, 0.0, 0.0);
    let id = spawn(&mut sim, "fusewick", at);
    kill(&mut sim, id);
    assert!(!game(&sim).charges.is_empty(), "it lies there, lit");
    sim.state.game.as_mut().unwrap().travel = Some(pav_core::arpg::Place::Town.code());
    sim.run(2, &InputFrame::default());
    let g = game(&sim);
    assert_eq!(g.place, pav_core::arpg::Place::Town);
    assert!(g.charges.is_empty() && g.fallen.is_empty());
}

/// Who sleeps lies there, whoever walks by at a distance; a step beside them, a blow or a mate who is up wakes them.
#[test]
fn a_sleeping_pack_lies_there_until_it_is_woken() {
    let mut sim = Sim::new("trial/powder-nap", 3).unwrap();
    let pack: Vec<EntityId> = game(&sim).actors.iter().filter(|(_, a)| a.team == Team::Monster).map(|(id, _)| *id).collect();
    let asleep = |sim: &Sim| {
        let of = |id: &&EntityId| game(sim).actors[*id].brain.as_ref().is_some_and(|b| b.asleep);
        pack.iter().filter(of).count()
    };
    let at: Vec<Vec3> = pack.iter().map(|id| sim.feet(*id).unwrap()).collect();
    sim.run(120, &InputFrame::default());
    assert_eq!(asleep(&sim), pack.len());
    assert!(pack.iter().zip(&at).all(|(id, at)| near(sim.feet(*id).unwrap(), *at) < 0.3), "none has stirred");
    // Nine metres off it sleeps on, where one awake would have come.
    stand(&mut sim, at[0] + Vec3::Z * 9.0);
    sim.run(60, &InputFrame::default());
    assert_eq!(asleep(&sim), pack.len());
    // One is struck: up it gets, and those beside it, and so on.
    blow(&mut sim, pack[0], 1.0);
    sim.run(90, &InputFrame::default());
    assert_eq!(asleep(&sim), 0);
}

/// A brood is called where a hero can see it, not from rooms away without end.
#[test]
fn a_brood_is_called_in_sight_of_a_hero() {
    let mut sim = arena();
    let caller = spawn(&mut sim, "ghoul", Vec3::new(0.0, 0.1, -9.0));
    let a = sim.state.game.as_mut().unwrap().actors.get_mut(&caller).unwrap();
    a.powers.push(pav_core::arpg::powers::Power { kind: pav_core::arpg::powers::PowerKind::Summon, a: 3.0, b: 1.0 });
    a.brain.as_mut().unwrap().aggro = true;
    let brood = |sim: &Sim| game(sim).actors.values().filter(|a| a.master == Some(caller)).count();
    let hero = hero(&sim);
    sim.set_position(hero, Vec3::new(0.0, 0.1, 9.0));
    for _ in 0..180 {
        sim.set_position(caller, Vec3::new(0.0, 0.1, -9.0));
        sim.run(1, &InputFrame::default());
    }
    assert_eq!(brood(&sim), 0, "18 m off");
    sim.set_position(hero, Vec3::new(0.0, 0.1, 2.0));
    sim.run(90, &InputFrame::default());
    assert!(brood(&sim) >= 3);
}

/// A brood whose mother stands by a wall is born on this side of it, and one that is in a wall after all gets out.
#[test]
fn nobody_stays_in_a_wall() {
    let mut sim = Sim::new("level/12", 11).unwrap();
    sim.run(5, &InputFrame::default());
    // Round every start there is a wall within a few metres: wherever one is asked for, there is room.
    let me = sim.feet(hero(&sim)).unwrap();
    for i in 0..64 {
        let a = i as f32 * 0.7;
        let want = me + Vec3::new(a.cos(), 0.0, a.sin()) * (1.0 + i as f32 * 0.2);
        let at = sim.room_beside(me, want);
        assert!(at == me || sim.raycast(me + Vec3::Y * 0.9, at - me, (at - me).length(), None).is_none(), "behind a wall: {at}");
        for way in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
            assert!(sim.raycast(at + Vec3::Y * 0.9, way, 0.25, None).is_none(), "against a wall: {at}");
        }
    }
    // Put into a pillar or a wall, it comes out.
    let wall = (1..60).map(|i| me + Vec3::X * i as f32 * 0.5).find(|p| sim.room_beside(me, *p) != *p).expect("a wall");
    let stuck = spawn(&mut sim, "ghoul", wall);
    sim.set_position(stuck, wall + Vec3::X * 0.3);
    sim.state.game.as_mut().unwrap().actors.get_mut(&stuck).unwrap().brain.as_mut().unwrap().aggro = true;
    let hero = hero(&sim);
    for _ in 0..180 {
        // (Nobody is to die of this.)
        for id in [hero, stuck] {
            let a = sim.state.game.as_mut().unwrap().actors.get_mut(&id).unwrap();
            (a.sheet.life_max, a.life) = (1.0e5, 1.0e5);
        }
        sim.run(1, &InputFrame::default());
    }
    let ch = sim.state.entities.get(stuck).unwrap().character.as_ref().unwrap();
    assert!(ch.air_time < 0.5 && ch.grounded, "falls for {} s", ch.air_time);
}
