//! Emberwatch: the townsfolk are there and alive (villagers walk their rounds, the dog
//! follows the hero, the gambler's coin flies), the gambler sells mystery items, the alchemist
//! brews potion upgrades, and the portal lists the depths reached.

use glam::Vec3;
use pav_core::arpg::scene::NpcRole;
use pav_core::arpg::{GameCmd, Place, SpotKind};
use pav_core::{InputFrame, Sim};

fn game(sim: &Sim) -> &pav_core::arpg::Game {
    sim.state.game.as_ref().unwrap()
}

fn feet(sim: &Sim, id: pav_core::EntityId) -> Vec3 {
    let e = sim.state.entities.get(id).unwrap();
    e.pos - Vec3::Y * e.character.as_ref().unwrap().height() * 0.5
}

fn npc(sim: &Sim, role: NpcRole) -> pav_core::EntityId {
    game(sim).npcs.iter().find(|n| n.role == role).unwrap().id
}

fn walk_to(sim: &mut Sim, at: Vec3) {
    let id = game(sim).hero_id.unwrap();
    sim.set_position(id, at);
    sim.run(2, &InputFrame::default());
}

#[test]
fn townsfolk_live_their_lives() {
    let mut sim = Sim::new("town", 1).unwrap();
    let roles: Vec<NpcRole> = game(&sim).npcs.iter().map(|n| n.role).collect();
    for r in [NpcRole::Smith, NpcRole::Gambler, NpcRole::Alchemist, NpcRole::Captain, NpcRole::Villager, NpcRole::Dog] {
        assert!(roles.contains(&r), "{r:?} in town");
    }
    let villager = npc(&sim, NpcRole::Villager);
    let dog = npc(&sim, NpcRole::Dog);
    let v0 = feet(&sim, villager);
    // The hero walks off east; the dog follows.
    let hero = game(&sim).hero_id.unwrap();
    sim.set_position(hero, Vec3::new(12.0, 0.05, 6.0));
    sim.run(60 * 6, &InputFrame::default());
    assert!((feet(&sim, villager) - v0).length() > 2.0, "the villager walked their round");
    let d = (feet(&sim, dog) - feet(&sim, hero)).length();
    assert!(d < 4.0, "the dog came along: {d} m away");
    // The gambler's coin is in the air at some point.
    let coin = game(&sim).npcs.iter().find(|n| n.role == NpcRole::Gambler).unwrap().prop.unwrap();
    let mut top: f32 = 0.0;
    let base = sim.state.entities.get(coin).unwrap().pos.y;
    for _ in 0..200 {
        sim.step(&InputFrame::default());
        top = top.max(sim.state.entities.get(coin).unwrap().pos.y - base);
    }
    assert!(top > 0.5, "coin flipped {top} m");
}

#[test]
fn gambling_and_brewing() {
    let mut sim = Sim::new("town", 2).unwrap();
    sim.state.game.as_mut().unwrap().hero.gold = 100_000;
    let g = game(&sim);
    let gamble = g.spots.iter().find(|s| s.kind == SpotKind::Gamble).unwrap().pos;
    let brew = g.spots.iter().find(|s| s.kind == SpotKind::Alchemist).unwrap().pos;
    // Too far: nothing.
    sim.step(&InputFrame { cmd: Some(GameCmd::Gamble(0)), ..Default::default() });
    assert!(game(&sim).hero.inventory.is_empty());
    walk_to(&mut sim, gamble + Vec3::new(0.0, 0.05, 1.0));
    for slot in 0..9u8 {
        sim.step(&InputFrame { cmd: Some(GameCmd::Gamble(slot)), ..Default::default() });
    }
    let g = game(&sim);
    assert_eq!(g.hero.inventory.len(), 9, "one item per slot");
    assert!(g.hero.gold < 100_000);
    walk_to(&mut sim, brew + Vec3::new(0.5, 0.05, 0.5));
    let pots = game(&sim).hero.potion_max;
    sim.step(&InputFrame { cmd: Some(GameCmd::Brew(0)), ..Default::default() });
    sim.step(&InputFrame { cmd: Some(GameCmd::Brew(1)), ..Default::default() });
    let g = game(&sim);
    assert_eq!(g.hero.potion_max, pots + 1);
    assert!(g.hero_actor().unwrap().sheet.potion > 1.15, "stronger potions");
    for _ in 0..10 {
        sim.step(&InputFrame { cmd: Some(GameCmd::Brew(0)), ..Default::default() });
    }
    assert_eq!(game(&sim).hero.potion_max, 6, "six at most");
}

/// What the townsfolk say stays up long enough to be read: it used to be gone after a second, whatever it was.
#[test]
fn what_is_said_in_town_can_be_read() {
    use pav_core::arpg::combat::{FloatKind, Floater};
    let of = |text: &str| Floater { pos: Vec3::ZERO, value: 0.0, kind: FloatKind::Text, text: text.into(), age: 0.0 }.life();
    assert!(of("Evade") < 1.2 && of("Twelve levels down. Past them the Depths never end.") > 3.0);
    assert!(of("十二层深。再往下，深渊永无止境。") > 2.5, "in any writing");
    let mut sim = Sim::new("town", 2).unwrap();
    let smith = game(&sim).spots.iter().find(|s| s.kind == SpotKind::Vendor).unwrap().pos;
    let hero = game(&sim).hero_id.unwrap();
    sim.set_position(hero, smith + Vec3::new(1.5, 0.05, 0.5));
    let up = (0..600).filter(|_| {
        sim.step(&InputFrame::default());
        game(&sim).floaters.iter().any(|f| f.text.starts_with("Hilda"))
    });
    let secs = up.count() as f32 / 60.0;
    assert!(secs > 1.8, "{secs} s");
}

/// What comes out of Odo's boxes sells for less than they cost, at any level: nobody gets rich between two shops.
#[test]
fn nobody_gets_rich_on_boxes() {
    for level in [1u32, 4, 8, 13, 22, 45] {
        let mut sim = Sim::new("town", level as u64).unwrap();
        let g = sim.state.game.as_mut().unwrap();
        (g.hero.level, g.hero.gold) = (level, 10_000_000);
        let gamble = g.spots.iter().find(|s| s.kind == SpotKind::Gamble).unwrap().pos;
        for _ in 0..12 {
            walk_to(&mut sim, gamble + Vec3::new(0.0, 0.05, 1.0));
            for slot in 0..36u8 {
                sim.step(&InputFrame { cmd: Some(GameCmd::Gamble(slot % 9)), ..Default::default() });
            }
            let g = sim.state.game.as_mut().unwrap();
            assert_eq!(g.hero.inventory.len(), 36);
            // (Sold whatever it is, also what is better than what they wear.)
            let gold: u64 = g.hero.inventory.drain(..).map(|it| it.value()).sum();
            g.hero.gold += gold;
        }
        let left = game(&sim).hero.gold;
        assert!(left < 10_000_000, "level {level}: {left}");
    }
}

/// Sold in one go, the dearest of it can be had back as what is sold by itself can; what is better than what is worn stays;
/// and nobody is sold a stronger brew whose potions heal them whole.
#[test]
fn shops_do_nobody_a_bad_turn() {
    use pav_core::arpg::combat::Rarity;
    use pav_core::arpg::items::{EquipSlot, Item, RollSpec, Slot, roll_item};
    let d = pav_core::arpg::data::data();
    let mut sim = Sim::new("town", 2).unwrap();
    let mut rng = pav_core::rng::Rng::new(3);
    let g = sim.state.game.as_mut().unwrap();
    (g.hero.level, g.hero.gold) = (20, 50_000);
    for i in 0..30 {
        let spec = RollSpec { level: 1 + i % 9, rarity: Some(Rarity::Magic), slot: Some(Slot::Helmet), ..Default::default() };
        g.hero.inventory.push(roll_item(&d, &mut rng, spec, 900 + i).unwrap());
    }
    let (bare, smith) = (Item::plain(880, d.base("titan_girdle").unwrap(), 75), SpotKind::Vendor);
    g.hero.inventory.push(bare);
    let worn = roll_item(
        &d,
        &mut rng,
        RollSpec { level: 60, rarity: Some(Rarity::Rare), slot: Some(Slot::Helmet), ..Default::default() },
        881,
    );
    g.hero.equipment[EquipSlot::Helmet.index()] = worn;
    let at = g.spots.iter().find(|s| s.kind == smith).unwrap().pos;
    walk_to(&mut sim, at + Vec3::new(1.5, 0.05, 0.0));
    let dearest = game(&sim).hero.inventory.iter().filter(|i| i.id != 880).map(|i| i.value()).max().unwrap();
    sim.step(&InputFrame { cmd: Some(GameCmd::SellAll(1)), ..Default::default() });
    let g = game(&sim);
    assert_eq!(g.hero.inventory.iter().map(|i| i.id).collect::<Vec<_>>(), [880], "a belt for who has none");
    assert_eq!((g.buyback.len(), g.buyback.last().unwrap().value()), (12, dearest));
    let id = g.buyback.last().unwrap().id;
    sim.step(&InputFrame { cmd: Some(GameCmd::Buy(id)), ..Default::default() });
    assert!(game(&sim).hero.inventory.iter().any(|i| i.id == id));
    // A brew.
    let brew = game(&sim).spots.iter().find(|s| s.kind == SpotKind::Alchemist).unwrap().pos;
    walk_to(&mut sim, brew + Vec3::new(0.5, 0.05, 0.5));
    sim.state.game.as_mut().unwrap().hero.mods.add(pav_core::arpg::stats::Stat::PotionInc, 0.0);
    let gold = game(&sim).hero.gold;
    sim.step(&InputFrame { cmd: Some(GameCmd::Brew(1)), ..Default::default() });
    assert!(game(&sim).hero.gold < gold, "one that helps is sold");
    let g = sim.state.game.as_mut().unwrap();
    let hero = g.hero_id.unwrap();
    g.actors.get_mut(&hero).unwrap().sheet.potion = 2.3;
    let gold = g.hero.gold;
    sim.step(&InputFrame { cmd: Some(GameCmd::Brew(1)), ..Default::default() });
    assert_eq!(game(&sim).hero.gold, gold, "one that doesn't isn't");
}

/// The smith brings what is worn up to the hero's level, for the difference in price, and keeps what made it dear: its
/// modifiers, as good a roll as they were, and a unique's power.
#[test]
fn hilda_tempers_what_is_worn() {
    use pav_core::arpg::cmd::temper_price;
    use pav_core::arpg::items::{EquipSlot, unique_item};
    let d = pav_core::arpg::data::data();
    let mut sim = Sim::new("town", 2).unwrap();
    let g = sim.state.game.as_mut().unwrap();
    (g.hero.level, g.hero.gold) = (40, 100_000);
    let grips = unique_item(&d, &mut pav_core::rng::Rng::new(3), d.unique("corpsefire_grips").unwrap(), 9, 77);
    g.hero.equipment[EquipSlot::Gloves.index()] = Some(grips.clone());
    let smith = g.spots.iter().find(|s| s.kind == SpotKind::Vendor).unwrap().pos;
    let temper = |sim: &mut Sim| {
        sim.step(&InputFrame { cmd: Some(GameCmd::Temper(EquipSlot::Gloves.index() as u8)), ..Default::default() });
        game(sim).hero.worn(EquipSlot::Gloves).unwrap().clone()
    };
    assert_eq!(temper(&mut sim), grips, "not from across the square");
    walk_to(&mut sim, smith + Vec3::new(1.5, 0.05, 0.0));
    let armor = game(&sim).hero_actor().unwrap().sheet.armor;
    let made = temper(&mut sim);
    assert_eq!((made.level, &made.unique, made.stats(&d).power), (40, &grips.unique, grips.stats(&d).power));
    assert!(made.mods.iter().zip(&grips.mods).all(|(a, b)| a.stat == b.stat && a.value >= b.value));
    assert!(made.stats(&d).armor > grips.stats(&d).armor * 3.0);
    let g = game(&sim);
    assert_eq!(g.hero.gold, 100_000 - temper_price(&grips, 40));
    assert!(g.hero_actor().unwrap().sheet.armor > armor, "and it is felt at once");
    assert_eq!(temper(&mut sim), made, "as good as it gets");
    let g = sim.state.game.as_mut().unwrap();
    assert_eq!(g.hero.gold, 100_000 - temper_price(&grips, 40), "for nothing she asks nothing");
    (g.hero.level, g.hero.gold) = (41, 10);
    assert_eq!(temper(&mut sim), made, "nor does she for next to nothing");
}

#[test]
fn the_portal_goes_down_to_the_levels() {
    let mut sim = Sim::new("town", 3).unwrap();
    sim.step(&InputFrame { cmd: Some(GameCmd::Travel(Place::Level(1).code())), ..Default::default() });
    let g = game(&sim);
    assert_eq!(g.place, Place::Level(1), "level 1 is always open");
    assert!(g.level.is_some());
    assert!(g.npcs.is_empty(), "the townsfolk stay home");
    sim.step(&InputFrame { cmd: Some(GameCmd::Travel(Place::Town.code())), ..Default::default() });
    assert_eq!(game(&sim).npcs.len(), 7);
    assert!(game(&sim).level.is_none());
}

#[test]
fn a_saved_hero_comes_back_whole() {
    use pav_core::arpg::items::{RollSpec, Slot, roll_item};
    let mut sim = Sim::new("level/3", 5).unwrap();
    {
        let g = sim.state.game.as_mut().unwrap();
        g.hero.level = 20;
        g.hero.gold = 1234;
        g.hero.max_depth = 7;
        g.hero.potion_max = 5;
        let d = pav_core::arpg::data::data();
        let mut rng = pav_core::rng::Rng::new(9);
        for slot in [Slot::Weapon, Slot::Body, Slot::Ring] {
            let id = g.hero.new_id();
            let it =
                roll_item(&d, &mut rng, RollSpec { level: 20, rarity: None, slot: Some(slot), rarity_bonus: 0.0 }, id).unwrap();
            g.hero.inventory.push(it);
        }
    }
    let ids: Vec<u32> = game(&sim).hero.inventory.iter().map(|i| i.id).collect();
    for id in &ids {
        sim.step(&InputFrame { cmd: Some(GameCmd::Equip(*id)), ..Default::default() });
    }
    let before = game(&sim).hero_actor().unwrap().sheet.clone();
    let json = serde_json::to_string(&game(&sim).hero).unwrap();
    let hero: pav_core::arpg::hero::Hero = serde_json::from_str(&json).unwrap();
    let mut town = Sim::new("town", 6).unwrap();
    assert!(town.load_hero(hero));
    let g = game(&town);
    assert_eq!(g.hero.level, 20);
    assert_eq!(g.hero.max_depth, 7);
    assert_eq!(g.hero.potions, 5);
    assert_eq!(g.hero.equipment.iter().flatten().count(), 3);
    let after = &g.hero_actor().unwrap().sheet;
    assert!((after.life_max - before.life_max).abs() < 0.01, "same hero: {} vs {}", after.life_max, before.life_max);
}
