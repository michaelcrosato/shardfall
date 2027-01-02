//! Shared-world co-op (arpg::party): several heroes in one world, each driven by its own
//! input, and the same inputs giving the same world (what keeps players' copies together).

use glam::{Vec2, Vec3};
use pav_core::arpg::round::round_sim;
use pav_core::input::buttons;
use pav_core::{InputFrame, Sim};

fn walk(x: f32, z: f32) -> InputFrame {
    InputFrame { move_dir: Vec2::new(x, z), ..Default::default() }
}

#[test]
fn party_heroes_walk_by_their_own_input() {
    let mut sim = round_sim(42, "wanderer");
    sim.join(1, "kestrel");
    sim.join(2, "ysolde");
    let ids = sim.state.game.as_ref().unwrap().hero_ids();
    assert_eq!(ids.len(), 3, "three heroes");
    let start: Vec<_> = ids.iter().map(|id| sim.feet(*id).unwrap()).collect();
    for _ in 0..90 {
        sim.steer(1, walk(1.0, 0.0));
        sim.steer(2, walk(-1.0, 0.0));
        sim.step(&InputFrame::default());
    }
    let end: Vec<_> = ids.iter().map(|id| sim.feet(*id).unwrap()).collect();
    assert!((end[0] - start[0]).length() < 0.6, "the host stood still: {:?} -> {:?}", start[0], end[0]);
    assert!(end[1].x - start[1].x > 1.5, "seat 1 walked east: {:?} -> {:?}", start[1], end[1]);
    assert!(start[2].x - end[2].x > 1.5, "seat 2 walked west: {:?} -> {:?}", start[2], end[2]);
}

#[test]
fn a_party_member_attacks_and_gets_back_up() {
    let mut sim = round_sim(5, "wanderer");
    sim.join(1, "kestrel");
    let id = sim.state.game.as_ref().unwrap().party[0].id.unwrap();
    // Swinging at the air: the member's own cast starts and mana or cooldowns move.
    let aim = sim.feet(id).unwrap() + glam::Vec3::X * 2.0;
    sim.steer(1, InputFrame { aim: Some(aim), held: buttons::PRIMARY, pressed: buttons::PRIMARY, ..Default::default() });
    sim.step(&InputFrame::default());
    let g = sim.state.game.as_ref().unwrap();
    assert!(g.actors[&id].cast.is_some(), "the member's swing started");
    // Down, then up again at the start a few seconds later.
    let mut g = sim.state.game.take().unwrap();
    g.actors.get_mut(&id).unwrap().iframes = 0.0;
    let dmg = pav_core::arpg::combat::Damage { amount: [1.0e6, 0.0, 0.0, 0.0, 0.0], ..Default::default() };
    pav_core::arpg::debug_hit(&mut sim, &mut g, id, &dmg, &mut Vec::new());
    assert!(g.actors[&id].dead && g.party[0].respawn > 0.0, "the member is down with a timer of their own");
    assert!(!g.actors[&g.hero_id.unwrap()].dead, "the host's hero is fine");
    sim.state.game = Some(g);
    for _ in 0..240 {
        sim.step(&InputFrame::default());
    }
    assert!(!sim.state.game.as_ref().unwrap().actors[&id].dead, "the member got back up");
}

#[test]
fn same_inputs_same_world() {
    let run = || {
        let mut sim = round_sim(9, "wanderer");
        sim.join(1, "kestrel");
        let mut hashes = Vec::new();
        for t in 0..600u32 {
            let a = (t as f32 * 0.03).sin();
            let host = InputFrame {
                move_dir: Vec2::new(a, 0.3),
                held: if t % 40 < 8 { buttons::PRIMARY } else { 0 },
                ..Default::default()
            };
            sim.steer(1, walk(-a, (t as f32 * 0.05).cos()));
            sim.step(&host);
            if t % 100 == 99 {
                hashes.push(sim.world_hash());
            }
        }
        hashes
    };
    assert_eq!(run(), run());
}

#[test]
fn a_local_players_press_acts_once_and_they_join_at_the_heros_level() {
    // Same-screen co-op sets a member's input once a frame; a frame can span two ticks.
    let mut sim = round_sim(9, "wanderer");
    sim.join(1, "kestrel");
    sim.set_party_level(1, 7);
    let g = sim.state.game.as_ref().unwrap();
    assert_eq!(g.party[0].hero.level, 7);
    let potions = g.party[0].hero.potions;
    sim.steer(1, InputFrame { held: buttons::POTION, pressed: buttons::POTION, ..Default::default() });
    sim.step(&InputFrame::default());
    let after = sim.state.game.as_ref().unwrap().party[0].input;
    assert_eq!(after.pressed, 0, "the press was used up");
    assert_eq!(after.held, buttons::POTION, "what is held stays held");
    sim.step(&InputFrame::default());
    // (A full hero may keep the potion: never more than one drunk for one press.)
    assert!(sim.state.game.as_ref().unwrap().party[0].hero.potions + 1 >= potions);
}

/// The way is down: nobody takes the others home, and what a player reached stays reached.
#[test]
fn a_round_has_no_way_home() {
    use pav_core::arpg::{GameCmd, Place, SpotKind, round::standing};
    let mut sim = round_sim(4, "wanderer");
    sim.join(1, "kestrel");
    let game = |sim: &Sim| sim.state.game.as_ref().unwrap().clone();
    assert!(!game(&sim).spots.iter().any(|s| s.kind == SpotKind::Portal), "no portal home");
    for seat in [0, 1] {
        let cmd = Some(GameCmd::Travel(Place::Town.code()));
        sim.step_all(&[(seat, InputFrame { cmd, ..Default::default() })]);
        assert_eq!(game(&sim).place, Place::Level(1), "seat {seat} stays, and so does everyone");
    }
    sim.state.game.as_mut().unwrap().travel = Some(Place::Level(3).code());
    sim.step(&InputFrame::default());
    assert_eq!(standing(&game(&sim)).0, 3);
    assert_eq!(game(&sim).party.len(), 1, "everyone goes down together");
}

/// A player who shares the screen has no windows: their hero is dressed for their level, spends
/// its points, wears what it finds when that is better, and gives the rest to the first player.
#[test]
fn a_local_players_hero_looks_after_itself() {
    use pav_core::arpg::{data, items};
    let mut sim = Sim::new("level/4", 3).unwrap();
    sim.join(1, "kestrel");
    sim.set_party_level(1, 12);
    let d = data::data();
    let worn = |sim: &Sim| sim.state.game.as_ref().unwrap().party[0].hero.clone();
    let hero = worn(&sim);
    assert!(hero.points() == 0 && hero.tree.len() == 11, "eleven points taken");
    let fresh = pav_core::arpg::hero::Hero::new_character(&d, "kestrel");
    let weapon = |h: &pav_core::arpg::hero::Hero| h.worn(items::EquipSlot::Weapon).unwrap().dps(&d);
    assert!(weapon(&hero) > weapon(&fresh) * 1.5, "armed for level 12");
    // A poor find and a splendid one: the first player gets the one, they wear the other.
    let base = |level: u32| items::Item::plain(900 + level, d.base("rusted_sword").unwrap(), level);
    let m = &mut sim.state.game.as_mut().unwrap().party[0].hero;
    m.inventory.extend([base(1), base(60)]);
    sim.step(&InputFrame::default());
    let g = sim.state.game.as_ref().unwrap();
    assert_eq!(worn(&sim).worn(items::EquipSlot::Weapon).unwrap().level, 60);
    assert!(worn(&sim).inventory.is_empty());
    assert!(g.hero.inventory.iter().any(|i| i.level == 1), "the first player has the rest");
}

/// What a player gets from another has a number of its own: what they sell is what they buy back.
#[test]
fn what_changes_hands_is_numbered_anew() {
    use pav_core::arpg::{GameCmd, Place, SpotKind, data, items::Item};
    let mut sim = Sim::new("town", 3).unwrap();
    assert_eq!(sim.state.game.as_ref().unwrap().place, Place::Town);
    let d = data::data();
    let hero = |sim: &Sim| sim.state.game.as_ref().unwrap().hero.clone();
    let g = sim.state.game.as_mut().unwrap();
    g.hero.inventory.clear();
    g.hero.gold = 100_000;
    // Found by another hero, who had as many things as the smith has for this one.
    let theirs = Item::plain(g.vendor[0].id, d.base("rusted_sword").unwrap(), 33);
    let at = g.spots.iter().find(|s| s.kind == SpotKind::Vendor).unwrap().pos;
    let mut g = sim.state.game.take().unwrap();
    g.drop_item(&mut sim, theirs.clone(), at, &mut Vec::new());
    g.drop_item(&mut sim, theirs, at, &mut Vec::new());
    assert_ne!(g.loot[0].item.id, g.loot[1].item.id, "two on the ground");
    sim.state.game = Some(g);
    let id = sim.state.player.unwrap();
    sim.set_position(id, at + glam::Vec3::Y * 0.02);
    for _ in 0..240 {
        sim.step(&InputFrame::default());
        let near = sim.state.game.as_ref().unwrap().loot.first().map(|l| l.item.id);
        let Some(near) = near else { break };
        sim.step(&InputFrame { cmd: Some(GameCmd::Pickup(near)), ..Default::default() });
    }
    assert_eq!(hero(&sim).inventory.len(), 2, "both in the bag");
    let it = hero(&sim).inventory[0].clone();
    sim.step(&InputFrame { cmd: Some(GameCmd::Sell(it.id)), ..Default::default() });
    assert_eq!(hero(&sim).inventory.len(), 1);
    sim.step(&InputFrame { cmd: Some(GameCmd::Buy(it.id)), ..Default::default() });
    assert!(hero(&sim).inventory.iter().filter(|i| i.level == 33 && i.base == it.base).count() == 2, "the same sword again");
}

/// What is in a level is there for everyone in it, whichever seat they have.
mod for_everyone {
    use super::*;
    use glam::Vec3;
    use pav_core::arpg::Game;
    use pav_core::arpg::mechanics::FeatureKind;
    use pav_core::{EntityId, arpg::combat::Team};

    fn party(depth: u32, versus: bool) -> Sim {
        let mut sim = Sim::new(&format!("level/{depth}"), 2).unwrap();
        sim.join(1, "kestrel");
        sim.join(2, "ysolde");
        sim.state.players.versus = versus;
        // Nobody about to disturb it.
        let g = sim.state.game.as_mut().unwrap();
        let gone: Vec<EntityId> = g.actors.iter().filter(|(_, a)| a.team == Team::Monster).map(|(id, _)| *id).collect();
        for id in gone {
            sim.state.game.as_mut().unwrap().actors.remove(&id);
            sim.despawn(id);
        }
        sim.run(5, &InputFrame::default());
        sim
    }

    fn game(sim: &Sim) -> &Game {
        sim.state.game.as_ref().unwrap()
    }

    fn find(sim: &Sim, is: impl Fn(&FeatureKind) -> bool) -> (usize, Vec3) {
        let f = &game(sim).level.as_ref().unwrap().features;
        f.iter().enumerate().find(|(_, f)| is(&f.kind)).map(|(i, f)| (i, f.pos)).expect("the level has one")
    }

    fn life(sim: &Sim, id: EntityId) -> (f32, f32) {
        let a = &game(sim).actors[&id];
        (a.sheet.life_max, a.sheet.mana_max)
    }

    #[test]
    fn a_war_cry_leaves_the_others_whole() {
        for versus in [false, true] {
            let mut sim = party(1, versus);
            let ids = game(&sim).hero_ids();
            let was: Vec<_> = ids.iter().map(|id| life(&sim, *id)).collect();
            // Kestrel has it on her bar.
            sim.steer(1, InputFrame { held: buttons::SKILL5, pressed: buttons::SKILL5, ..Default::default() });
            sim.run(40, &InputFrame::default());
            let cried = |id: &EntityId| game(&sim).actors[id].buffs.iter().any(|b| b.name == "War Cry");
            assert!(cried(&ids[1]), "she cried");
            assert_eq!(cried(&ids[0]), !versus, "her friends are roused, not her rivals");
            for (id, was) in ids.iter().zip(&was) {
                let now = life(&sim, *id);
                assert!(now.0 >= was.0 && now.1 >= was.1, "{was:?} -> {now:?}");
            }
            sim.steer(1, InputFrame::default());
            sim.run(60 * 12, &InputFrame::default());
            assert_eq!(ids.iter().map(|id| life(&sim, *id)).collect::<Vec<_>>(), was, "and when it is over they are as before");
        }
    }

    #[test]
    fn a_shrine_and_the_map_open_to_any_hero() {
        for versus in [false, true] {
            let mut sim = party(1, versus);
            let ids = game(&sim).hero_ids();
            let (i, at) = find(&sim, |k| matches!(k, FeatureKind::Shrine { .. }));
            let rooms = |sim: &Sim| game(sim).level.as_ref().unwrap().seen.iter().filter(|s| **s).count();
            let before = rooms(&sim);
            sim.set_position(ids[2], at);
            sim.run(3, &InputFrame::default());
            assert!(matches!(game(&sim).level.as_ref().unwrap().features[i].kind, FeatureKind::Shrine { used: true, .. }));
            let blessed: Vec<bool> = ids.iter().map(|id| !game(&sim).actors[id].buffs.is_empty()).collect();
            assert_eq!(blessed, if versus { [false, false, true] } else { [true; 3] });
            assert!(rooms(&sim) > before, "the room is on the map");
        }
    }

    #[test]
    fn a_gate_folds_whoever_steps_in() {
        let mut sim = party(4, false);
        let ids = game(&sim).hero_ids();
        let (_, at) = find(&sim, |k| matches!(k, FeatureKind::Gate { .. }));
        // Two of them, one right behind the other.
        for id in [ids[1], ids[2]] {
            sim.set_position(id, at);
            sim.run(2, &InputFrame::default());
            assert!(sim.feet(id).unwrap().distance(at) > 10.0, "folded away");
        }
    }

    #[test]
    fn nobody_dies_of_a_hole_in_the_floor() {
        let mut sim = party(9, false);
        let ids = game(&sim).hero_ids();
        sim.run(30, &InputFrame::default());
        let stood = sim.feet(ids[1]).unwrap();
        sim.set_position(ids[1], stood - Vec3::Y * 6.0);
        sim.run(3, &InputFrame::default());
        let a = &game(&sim).actors[&ids[1]];
        assert!(!a.dead && a.life < a.sheet.life_max, "out again, a little hurt");
        assert!(sim.feet(ids[1]).unwrap().distance(stood) < 1.0, "where they last stood");
    }

    /// Each against the others stays so on the next level, and who is first stays first.
    #[test]
    fn rivals_go_down_as_rivals() {
        let mut sim = party(1, true);
        sim.state.players.first = 7;
        sim.state.game.as_mut().unwrap().travel = Some(pav_core::arpg::Place::Level(2).code());
        sim.run(3, &InputFrame::default());
        assert_eq!(game(&sim).place, pav_core::arpg::Place::Level(2));
        assert!(sim.state.players.versus && sim.state.players.first == 7);
    }

    /// Poison and fire count for who laid them on, whoever struck last.
    #[test]
    fn who_poisoned_it_killed_it() {
        use pav_core::arpg::combat::{Dot, Rarity};
        let mut sim = party(1, true);
        let ids = game(&sim).hero_ids();
        let at = sim.feet(ids[0]).unwrap() + Vec3::new(4.0, 0.0, 0.0);
        let foe = sim.spawn_monster("ghoul", 1, Rarity::Normal, at, 7).unwrap();
        let a = sim.state.game.as_mut().unwrap().actors.get_mut(&foe).unwrap();
        a.life = 5.0;
        a.last_hit = Some(ids[0]);
        let dot = |dps, by: usize| Dot { dps, time: 4.0, source: Some(ids[by]) };
        a.ailments.ignite = dot(1.0, 0);
        a.ailments.poison = vec![dot(30.0, 1), dot(30.0, 1)];
        sim.run(20, &InputFrame::default());
        let g = game(&sim);
        assert_eq!((g.hero.kills, g.party[0].hero.kills), (0, 1), "hers, not the one's who struck");
        // Also when the fire goes out in the tick that fells it, and a weaker poison goes on.
        let foe = sim.spawn_monster("ghoul", 1, Rarity::Normal, at, 8).unwrap();
        let a = sim.state.game.as_mut().unwrap().actors.get_mut(&foe).unwrap();
        a.life = 0.01;
        a.ailments.ignite = Dot { dps: 90.0, time: 0.001, source: Some(ids[0]) };
        a.ailments.poison = vec![dot(3.0, 1)];
        sim.run(2, &InputFrame::default());
        let g = game(&sim);
        assert_eq!((g.hero.kills, g.party[0].hero.kills), (1, 1));
    }

    #[test]
    fn each_has_a_light_in_the_dark() {
        let mut sim = party(10, false);
        sim.run(3, &InputFrame::default());
        assert_eq!(game(&sim).level.as_ref().unwrap().lanterns.len(), 3);
        sim.leave(2);
        sim.run(3, &InputFrame::default());
        assert_eq!(game(&sim).level.as_ref().unwrap().lanterns.len(), 2, "it goes with its bearer");
    }
}

/// What strikes later, out of a member's own turn (a trail, a storm), strikes with their weapon.
#[test]
fn a_members_blows_are_rolled_with_their_own_weapon() {
    let mut sim = round_sim(3, "wanderer");
    sim.join(1, "wanderer");
    let d = pav_core::arpg::data::data();
    let g = sim.state.game.take().unwrap();
    for skill in ["slash", "fireball"] {
        let def = d.skill(d.skill_id(skill).unwrap()).clone();
        let mut mean = |id| {
            let all =
                (0..200).map(|_| pav_core::arpg::skills::roll_damage(&g, &mut sim, id, &def, 1.0).amount.iter().sum::<f32>());
            all.sum::<f32>() / 200.0
        };
        let (own, member) = (mean(g.hero_id.unwrap()), mean(g.party[0].id.unwrap()));
        assert!(own > 1.0 && (member / own - 1.0).abs() < 0.15, "{skill}: {own} and {member}");
    }
}

/// Each picks up what they want: one who picks up nothing leaves the other's filter alone.
#[test]
fn everybody_has_a_loot_filter_of_their_own() {
    use pav_core::arpg::GameCmd;
    let mut sim = round_sim(8, "wanderer");
    sim.join(1, "kestrel");
    sim.steer(1, InputFrame { cmd: Some(GameCmd::AutoLoot(4)), ..Default::default() });
    sim.step(&InputFrame::default());
    let g = sim.state.game.as_ref().unwrap();
    assert!(!g.auto_loot_off && g.party[0].auto_loot_off);
    let of = |seat| g.frame_for(&sim, Some(seat)).inv.unwrap().auto_loot;
    assert_ne!(of(0), of(1), "and each sees their own");
}

/// The gold a friend on the same screen picks up is the hero's who stays.
#[test]
fn gold_found_side_by_side_is_kept() {
    let mut sim = Sim::new("level/1", 4).unwrap();
    sim.join(1, "kestrel");
    sim.set_party_level(1, 1);
    let g = sim.state.game.as_mut().unwrap();
    (g.hero.gold, g.party[0].hero.gold) = (5, 100);
    sim.step(&InputFrame::default());
    sim.leave(1);
    assert!(sim.state.game.as_ref().unwrap().hero.gold >= 105);
}

/// The fight is heard by who is in it.
#[test]
fn music_follows_whoever_listens() {
    let mut sim = round_sim(6, "wanderer");
    sim.join(1, "kestrel");
    let member = sim.state.game.as_ref().unwrap().party[0].id.unwrap();
    let own = sim.state.game.as_ref().unwrap().hero_id.unwrap();
    let there = sim.feet(own).unwrap() + glam::Vec3::X * 40.0;
    sim.set_position(member, there + glam::Vec3::Y * 0.9);
    for i in 0..8 {
        let at = there + glam::Vec3::new(1.5, 0.0, i as f32 * 0.6);
        let foe = sim.spawn_monster("ghoul", 1, pav_core::arpg::combat::Rarity::Normal, at, 9).unwrap();
        sim.state.game.as_mut().unwrap().actors.get_mut(&foe).unwrap().brain.as_mut().unwrap().aggro = true;
    }
    let heard = |sim: &mut Sim, seat| {
        sim.viewer = Some(seat);
        sim.ambience().intensity
    };
    let (first, second) = (heard(&mut sim, 0), heard(&mut sim, 1));
    assert!(second > 0.5 && first < second, "{first} far off, {second} in it");
}

/// What a friend on the same screen found is the hero's who stays: also what they wear of it, in the save while they
/// play and in the bag once they go. What they came in goes with them.
#[test]
fn a_guests_finds_stay() {
    use pav_core::arpg::{data, items};
    let mut sim = Sim::new("level/4", 3).unwrap();
    sim.join(1, "kestrel");
    sim.set_party_level(1, 4);
    let d = data::data();
    let g = sim.state.game.as_mut().unwrap();
    (g.auto_loot_off, g.party[0].auto_loot_off) = (true, true);
    let had = g.hero.inventory.len();
    let find = items::unique_item(&d, &mut pav_core::rng::Rng::new(1), d.unique("corpsefire_grips").unwrap(), 12, 7000);
    g.party[0].hero.inventory.push(find);
    sim.step(&InputFrame::default());
    let finds = |h: &pav_core::arpg::hero::Hero| h.inventory.iter().filter(|i| i.unique == "corpsefire_grips").count();
    let g = sim.state.game.as_ref().unwrap();
    assert_eq!(g.party[0].hero.worn(items::EquipSlot::Gloves).unwrap().unique, "corpsefire_grips", "they wear it");
    assert_eq!(g.hero.inventory.len(), had, "and nobody is given what they took off for it");
    assert_eq!((finds(&g.hero), finds(&g.hero_kept())), (0, 1), "the save has it");
    sim.leave(1);
    let g = sim.state.game.as_mut().unwrap();
    assert_eq!((finds(&g.hero), g.hero.inventory.len()), (1, had + 1), "and nothing else of theirs");
    // A full bag: it is in the stash.
    let some = g.hero.inventory[0].clone();
    while !g.hero.bag_full() {
        g.hero.stow(some.clone());
    }
    sim.join(1, "kestrel");
    sim.set_party_level(1, 4);
    sim.state.game.as_mut().unwrap().party[0].hero.inventory.push(some);
    sim.leave(1);
    assert_eq!(sim.state.game.as_ref().unwrap().hero.stash.len(), 1);
}

/// What a friend has no use for and the first player's bag no room for is looked through once, and handed over when there is.
#[test]
fn a_full_bag_is_not_looked_through_every_tick() {
    let mut sim = Sim::new("level/4", 3).unwrap();
    sim.join(1, "kestrel");
    sim.set_party_level(1, 20);
    let d = pav_core::arpg::data::data();
    let g = sim.state.game.as_mut().unwrap();
    let rusty = |id| pav_core::arpg::items::Item::plain(id, d.base("rusted_sword").unwrap(), 1);
    while !g.hero.bag_full() {
        let it = rusty(8000 + g.hero.inventory.len() as u32);
        g.hero.stow(it);
    }
    g.party[0].hero.inventory.push(rusty(9000));
    sim.step(&InputFrame::default());
    let bag = |sim: &Sim| {
        let m = &sim.state.game.as_ref().unwrap().party[0];
        (m.hero.inventory.len(), m.looked.2.clone())
    };
    assert_eq!(bag(&sim), (1, vec![9000]), "seen, and kept for now");
    sim.state.game.as_mut().unwrap().hero.inventory.pop();
    sim.step(&InputFrame::default());
    assert_eq!(bag(&sim).0, 0, "there is room for it");
}

/// Gold midway between two flies to one of them.
#[test]
fn gold_between_two_goes_to_one() {
    for seed in 1..=3 {
        let mut sim = Sim::new("town", seed).unwrap();
        sim.join(1, "kestrel");
        sim.step(&InputFrame::default());
        let g = sim.state.game.as_mut().unwrap();
        let (a, b) = (g.hero_id.unwrap(), g.party[0].id.unwrap());
        let at = sim.feet(a).unwrap();
        sim.set_position(b, at + glam::Vec3::X * 4.0);
        let g = sim.state.game.as_mut().unwrap();
        (g.hero.gold, g.party[0].hero.gold) = (0, 0);
        let pos = at + glam::Vec3::X * 2.0;
        g.gold.push(pav_core::arpg::loot::GoldPile { amount: 25, pos, vel: glam::Vec3::ZERO, rest: true, age: 1.0 });
        sim.run(60, &InputFrame::default());
        let g = sim.state.game.as_ref().unwrap();
        assert!(g.gold.is_empty() && g.hero.gold + g.party[0].hero.gold == 25);
    }
}

/// Who plays along has as much of a harder world's pay as who chose it.
#[test]
fn friends_are_paid_alike() {
    use pav_core::arpg::combat::{Dot, Rarity};
    use pav_core::arpg::{GameCmd, Hardness};
    let mut sim = Sim::new("arena", 4).unwrap();
    sim.state.game.as_mut().unwrap().arena = None;
    sim.join(1, "wanderer");
    sim.step(&InputFrame { cmd: Some(GameCmd::Hardness(Hardness::Nightmare as u8)), ..Default::default() });
    sim.run(3, &InputFrame::default());
    let at = sim.feet(sim.state.player.unwrap()).unwrap() + Vec3::X * 3.0;
    let foe = sim.spawn_monster("ghoul", 5, Rarity::Normal, at, 7).unwrap();
    let g = sim.state.game.as_mut().unwrap();
    (g.hero.level, g.hero.xp, g.party[0].hero.level, g.party[0].hero.xp) = (30, 0.0, 30, 0.0);
    let a = g.actors.get_mut(&foe).unwrap();
    (a.life, a.ailments.ignite) = (0.01, Dot { dps: 1e6, time: 1.0, source: None });
    sim.run(3, &InputFrame::default());
    let g = sim.state.game.as_ref().unwrap();
    assert!(g.hero.xp > 0.0 && (g.party[0].hero.xp / g.hero.xp - 1.0).abs() < 0.01, "{} and {}", g.hero.xp, g.party[0].hero.xp);
}
