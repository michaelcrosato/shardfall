//! Shared-world co-op (arpg::party): several heroes in one world, each driven by its own
//! input, and the same inputs giving the same world (what keeps players' copies together).

use glam::Vec2;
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
    let weapon = |h: &pav_core::arpg::hero::Hero| h.worn(items::EquipSlot::Weapon).unwrap().score(&d);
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
