//! Shardfall builds: every hero skill works against monsters, tree tweaks change skills,
//! channels last while held, war cries buff, blink moves, the passive tree allocates /
//! refunds / respecs through commands, keystones and masteries apply, and a bot that spends
//! its points plays on.

use glam::{Vec2, Vec3};
use pav_core::arpg::GameCmd;
use pav_core::arpg::combat::{Rarity, Team};
use pav_core::arpg::data::data;
use pav_core::arpg::tree::node_id;
use pav_core::input::buttons;
use pav_core::{InputFrame, Sim};

fn hero_feet(sim: &Sim) -> Vec3 {
    let p = sim.player().unwrap();
    p.pos - Vec3::Y * p.character.as_ref().unwrap().height() * 0.5
}

fn game(sim: &Sim) -> &pav_core::arpg::Game {
    sim.state.game.as_ref().unwrap()
}

fn cmd(sim: &mut Sim, c: GameCmd) {
    sim.step(&InputFrame { cmd: Some(c), ..Default::default() });
}

/// A quiet arena (no waves) with a strong hero.
fn arena(seed: u64) -> Sim {
    let mut sim = Sim::new("arena", seed).unwrap();
    {
        let g = sim.state.game.as_mut().unwrap();
        g.arena = None;
        g.hero.level = 30;
        g.hero.gold = 1_000_000;
    }
    let mut g = sim.state.game.take().unwrap();
    pav_core::arpg::refresh_hero(&mut sim, &mut g, true);
    sim.state.game = Some(g);
    sim.run(3, &InputFrame::default());
    sim
}

fn monster_life(sim: &Sim) -> f32 {
    game(sim).actors.values().filter(|a| a.team == Team::Monster).map(|a| if a.dead { 0.0 } else { a.life }).sum()
}

#[test]
fn every_hero_skill_hurts_monsters() {
    let d = data();
    let skills = d.hero_skills();
    assert_eq!(skills.len(), 16, "sixteen hero skills");
    for id in skills {
        let def = d.skill(id).clone();
        let mut sim = arena(40 + id as u64);
        // Put the skill on the left mouse button.
        sim.state.game.as_mut().unwrap().hero.bar[0] = def.key.clone();
        let at = hero_feet(&sim) + Vec3::new(3.2, 0.0, 0.0);
        for i in 0..3 {
            let m =
                sim.spawn_monster("bonecrusher", 5, Rarity::Normal, at + Vec3::new(0.0, 0.0, i as f32 * 0.9 - 0.9), 7).unwrap();
            if let Some(b) = sim.state.game.as_mut().unwrap().actors.get_mut(&m).and_then(|a| a.brain.as_mut()) {
                b.aggro = false;
            }
        }
        let before = monster_life(&sim);
        let aim = at + Vec3::Y;
        for t in 0..150 {
            let held = buttons::PRIMARY;
            let pressed = if t % 20 == 0 { buttons::PRIMARY } else { 0 };
            sim.step(&InputFrame { aim: Some(aim), held, pressed, ..Default::default() });
            let g = sim.state.game.as_mut().unwrap();
            if let Some(h) = g.hero_actor().map(|h| h.sheet.mana_max) {
                let hid = g.hero_id.unwrap();
                g.actors.get_mut(&hid).unwrap().mana = h;
            }
        }
        let after = monster_life(&sim);
        // (War cries mostly buff; a shove is enough.)
        let need = if def.behavior == pav_core::arpg::data::Behavior::Buff { 0.999 } else { 0.97 };
        assert!(after < before * need, "{} did no damage ({before} -> {after})", def.key);
    }
}

#[test]
fn tree_tweaks_change_skills() {
    let mut sim = arena(60);
    let d = data();
    let fireball = d.skill_id("fireball").unwrap();
    // Twin Flames: two fireballs per cast.
    let twin = node_id("arcana.skill.fireball.1");
    let path = d.tree.path_to(&game(&sim).hero.tree, twin).unwrap();
    for p in path {
        cmd(&mut sim, GameCmd::Allocate(p));
    }
    assert!(game(&sim).hero.tree.contains(&twin));
    let h = game(&sim).hero_actor().unwrap();
    assert_eq!(pav_core::arpg::skills::skill_of(h, fireball).count, 2);
    sim.state.game.as_mut().unwrap().hero.bar[1] = "fireball".into();
    let f = InputFrame {
        aim: Some(hero_feet(&sim) + Vec3::new(8.0, 0.0, 0.0)),
        held: buttons::SECONDARY,
        pressed: buttons::SECONDARY,
        ..Default::default()
    };
    sim.step(&f);
    for _ in 0..40 {
        sim.step(&InputFrame::default());
        if !game(&sim).shots.is_empty() {
            break;
        }
    }
    assert_eq!(game(&sim).shots.len(), 2, "two fireballs");
}

#[test]
fn whirlwind_lasts_while_held() {
    let mut sim = arena(61);
    sim.state.game.as_mut().unwrap().hero.bar[2] = "whirlwind".into();
    let hold = InputFrame { held: buttons::SKILL3, pressed: buttons::SKILL3, ..Default::default() };
    sim.step(&hold);
    for _ in 0..90 {
        sim.step(&InputFrame { held: buttons::SKILL3, ..Default::default() });
    }
    let c = game(&sim).hero_actor().unwrap().cast.clone().expect("still spinning");
    assert!(c.pulses >= 4, "pulses {}", c.pulses);
    sim.step(&InputFrame::default());
    assert!(game(&sim).hero_actor().unwrap().cast.is_none(), "let go: stops");
}

/// A channel asked for while another skill ends waits for it, but not without its button: let go, it never
/// starts, and held, it stops when it is let go.
#[test]
fn a_whirlwind_that_waited_goes_with_its_button() {
    for held in [false, true] {
        let mut sim = arena(63);
        sim.state.game.as_mut().unwrap().hero.bar[1] = "whirlwind".into();
        let press = |b| InputFrame { held: b, pressed: b, ..Default::default() };
        sim.step(&press(buttons::PRIMARY));
        let queued = |sim: &Sim| game(sim).hero_actor().unwrap().queued.is_some();
        // Into the swing's end, where the next skill may be asked for.
        for _ in 0..60 {
            sim.step(&press(buttons::SECONDARY));
            if queued(&sim) {
                break;
            }
        }
        assert!(queued(&sim), "it waits its turn");
        let on = InputFrame { held: if held { buttons::SECONDARY } else { 0 }, ..Default::default() };
        sim.run(60, &on);
        let spins = |sim: &Sim| game(sim).hero_actor().unwrap().cast.as_ref().is_some_and(|c| c.pulses > 0);
        assert_eq!(spins(&sim), held, "held: {held}");
        sim.run(2, &InputFrame::default());
        assert!(!spins(&sim), "let go: stops");
    }
}

/// The main attack repeats by itself while its button is held (on a phone it nearly always does). A skill
/// asked for at any moment of a swing comes, as soon as the swing has struck; so does one asked for in a
/// roll. (More than half of them used to be lost.)
#[test]
fn a_skill_asked_for_in_a_swing_comes() {
    let d = data();
    let skill = d.skill_id("cleave").unwrap();
    let runs = |sim: &Sim| game(sim).hero_actor().unwrap().cast.as_ref().is_some_and(|c| c.skill == skill);
    let waits = |roll: bool, phase: u64| {
        let mut sim = arena(64);
        sim.state.game.as_mut().unwrap().hero.bar[1] = "cleave".into();
        let aim = Some(hero_feet(&sim) + Vec3::X * 2.0);
        let hold = InputFrame { held: if roll { 0 } else { buttons::PRIMARY }, aim, ..Default::default() };
        if roll {
            sim.step(&InputFrame { pressed: buttons::DODGE, held: buttons::DODGE, move_dir: Vec2::X, ..hold });
        }
        sim.run(phase, &hold);
        sim.step(&InputFrame { pressed: buttons::SECONDARY, held: hold.held | buttons::SECONDARY, ..hold });
        (0..90).find(|_| {
            let now = runs(&sim);
            sim.step(&hold);
            now
        })
    };
    for phase in 0..40 {
        let wait = waits(false, 40 + phase);
        assert!(wait.is_some_and(|t| t <= 18), "{phase} ticks into a swing: {wait:?}");
    }
    for phase in 0..12 {
        assert!(waits(true, phase).is_some_and(|t| t <= 18), "{phase} ticks into a roll");
    }
}

/// What a hero began with can go off the bar and back on, whatever level it is said to come at.
#[test]
fn a_heros_first_skills_can_be_put_back() {
    let d = data();
    for c in &d.characters {
        let mut sim = Sim::new("arena", 5).unwrap();
        sim.state.game.as_mut().unwrap().hero = pav_core::arpg::hero::Hero::new_character(&d, &c.key);
        sim.step(&InputFrame::default());
        let bar = game(&sim).hero.bar.clone();
        for (slot, key) in bar.iter().enumerate().filter(|(_, k)| !k.is_empty()) {
            let other = d.hero_skills().into_iter().find(|s| d.skill(*s).unlock <= 1 && !bar.contains(&d.skill(*s).key));
            let Some(other) = other else { continue };
            cmd(&mut sim, GameCmd::Bar(slot as u8, other));
            assert_ne!(&game(&sim).hero.bar[slot], key);
            cmd(&mut sim, GameCmd::Bar(slot as u8, d.skill_id(key).unwrap()));
            assert_eq!(&game(&sim).hero.bar[slot], key, "{}: back on", c.key);
        }
    }
}

#[test]
fn war_cry_buffs_and_blink_moves() {
    let mut sim = arena(62);
    {
        let g = sim.state.game.as_mut().unwrap();
        g.hero.bar[3] = "war_cry".into();
        g.hero.bar[4] = "blink".into();
    }
    let dmg = game(&sim).hero_actor().unwrap().sheet.mods.get(pav_core::arpg::stats::Stat::DamageInc);
    sim.step(&InputFrame { held: buttons::SKILL4, pressed: buttons::SKILL4, ..Default::default() });
    sim.run(40, &InputFrame::default());
    let h = game(&sim).hero_actor().unwrap();
    assert!(h.buffs.iter().any(|b| b.name == "War Cry"));
    assert!(h.sheet.mods.get(pav_core::arpg::stats::Stat::DamageInc) > dmg + 20.0);
    let before = hero_feet(&sim);
    let target = before + Vec3::new(0.0, 0.0, 6.0);
    sim.step(&InputFrame { aim: Some(target), held: buttons::SKILL5, pressed: buttons::SKILL5, ..Default::default() });
    sim.run(30, &InputFrame::default());
    let after = hero_feet(&sim);
    assert!((after - before).length() > 4.5, "blinked {before} -> {after}");
}

#[test]
fn passive_tree_through_commands() {
    let mut sim = arena(63);
    let d = data();
    let t = &d.tree;
    let points = game(&sim).hero.points();
    assert_eq!(points, 29);
    // Not adjacent: refused.
    cmd(&mut sim, GameCmd::Allocate(node_id("might.road.3")));
    assert!(game(&sim).hero.tree.is_empty());
    // The road to Unbowed (keystone) and its power.
    let key = node_id("might.keystone");
    for p in t.path_to(&game(&sim).hero.tree, key).unwrap() {
        cmd(&mut sim, GameCmd::Allocate(p));
    }
    let h = game(&sim).hero_actor().unwrap();
    assert!(h.powers.iter().any(|p| p.kind == pav_core::arpg::powers::PowerKind::StandFirm));
    let life = h.sheet.life_max;
    // A wheel's mastery: allocate through the notable, then choose Vitality (+10% life).
    let mastery = node_id("might.wheel0.mastery");
    for p in t.path_to(&game(&sim).hero.tree, mastery).unwrap() {
        cmd(&mut sim, GameCmd::Allocate(p));
    }
    cmd(&mut sim, GameCmd::Mastery(mastery, 0));
    assert!(game(&sim).hero_actor().unwrap().sheet.life_max > life * 1.08);
    // The same option can't be taken twice in the sector.
    let other = node_id("might.wheel1.mastery");
    for p in t.path_to(&game(&sim).hero.tree, other).unwrap() {
        cmd(&mut sim, GameCmd::Allocate(p));
    }
    cmd(&mut sim, GameCmd::Mastery(other, 0));
    assert!(!game(&sim).hero.masteries.contains_key(&other));
    // Refunding the middle of the road is refused; the keystone can go back (for gold).
    let gold = game(&sim).hero.gold;
    cmd(&mut sim, GameCmd::Refund(node_id("might.road.1")));
    assert!(game(&sim).hero.tree.contains(&node_id("might.road.1")));
    cmd(&mut sim, GameCmd::Refund(key));
    assert!(!game(&sim).hero.tree.contains(&key));
    assert!(game(&sim).hero.gold < gold);
    assert!(!game(&sim).hero_actor().unwrap().powers.iter().any(|p| p.kind == pav_core::arpg::powers::PowerKind::StandFirm));
    // A full reset.
    cmd(&mut sim, GameCmd::Respec);
    assert!(game(&sim).hero.tree.is_empty() && game(&sim).hero.masteries.is_empty());
    assert_eq!(game(&sim).hero.points(), 29);
}

#[test]
fn avatar_of_flame_converts_damage() {
    let mut sim = arena(64);
    let d = data();
    let key = node_id("bridge.bulwark.might.keystone");
    assert!(d.tree.node(key).is_some_and(|n| n.name == "Avatar of Flame"));
    for p in d.tree.path_to(&game(&sim).hero.tree, key).unwrap() {
        cmd(&mut sim, GameCmd::Allocate(p));
    }
    assert!(game(&sim).hero.tree.contains(&key), "{} points", game(&sim).hero.points());
    let at = hero_feet(&sim) + Vec3::new(1.6, 0.0, 0.0);
    let m = sim.spawn_monster("bonecrusher", 3, Rarity::Normal, at, 9).unwrap();
    let hid = game(&sim).hero_id.unwrap();
    let def = pav_core::arpg::skills::skill_of(game(&sim).actors.get(&hid).unwrap(), d.skill_id("slash").unwrap());
    let g = sim.state.game.take().unwrap();
    let dmg = pav_core::arpg::skills::roll_damage(&g, &mut sim, hid, &def, 1.0);
    sim.state.game = Some(g);
    assert_eq!(dmg.amount[0], 0.0, "no physical left");
    assert!(dmg.amount[1] > 0.0, "all fire");
    let _ = m;
}

#[test]
fn a_bot_spends_points_and_keeps_winning() {
    let mut sim = Sim::new("arena", 65).unwrap();
    let mut bot = pav_core::arpg::bot::Bot::default();
    let stats = bot.run(&mut sim, 60 * 70);
    let g = game(&sim);
    assert!(stats.kills >= 15, "{stats:?}");
    assert!(g.hero.level >= 3, "level {}", g.hero.level);
    assert_eq!(g.hero.points(), 0, "spent all points: {:?}", g.hero.tree.len());
    assert!(!g.hero.tree.is_empty());
    let _ = Vec2::ZERO;
}

/// The mean of many blows of a skill by the hero with these stats on top.
fn blow(stats: &[(pav_core::arpg::stats::Stat, f32)], skill: &str) -> f32 {
    let mut sim = arena(7);
    let mut g = sim.state.game.take().unwrap();
    for (s, v) in stats {
        g.hero.mods.add(*s, *v);
    }
    pav_core::arpg::refresh_hero(&mut sim, &mut g, true);
    let (id, d) = (g.hero_id.unwrap(), data());
    let def = d.skill(d.skill_id(skill).unwrap()).clone();
    let hits = (0..400).map(|_| pav_core::arpg::skills::roll_damage(&g, &mut sim, id, &def, 1.0));
    let all: Vec<f32> = hits.filter(|h| !h.crit).map(|h| h.amount.iter().sum::<f32>()).collect();
    all.iter().sum::<f32>() / all.len() as f32
}

/// What raises a skill's level raises what it does, a blow's as a spell's.
#[test]
fn a_skills_level_counts_for_blows_and_spells() {
    use pav_core::arpg::stats::Stat::{MeleeLevels, SkillLevels, SpellLevels};
    for (skill, own, other) in [("slash", MeleeLevels, SpellLevels), ("fireball", SpellLevels, MeleeLevels)] {
        let plain = blow(&[], skill);
        for stat in [own, SkillLevels] {
            let more = blow(&[(stat, 2.0)], skill) / plain;
            assert!((1.12..1.5).contains(&more), "{skill}, +2 {stat:?}: x{more}");
        }
        let same = blow(&[(other, 2.0)], skill) / plain;
        assert!((same - 1.0).abs() < 0.06, "{skill} is no {other:?}: x{same}");
    }
}

/// Who strikes a hero with thorns has them back, and may die of it, to the hero's credit.
#[test]
fn thorns_prick_who_strikes_from_close_by() {
    let mut sim = arena(3);
    let at = hero_feet(&sim) + Vec3::X * 1.2;
    let ghoul = sim.spawn_monster("ghoul", 1, Rarity::Normal, at, 7).unwrap();
    let mut g = sim.state.game.take().unwrap();
    g.hero.mods.add(pav_core::arpg::stats::Stat::Thorns, 12.0);
    pav_core::arpg::refresh_hero(&mut sim, &mut g, true);
    let (hero, d) = (g.hero_id.unwrap(), data());
    let strike = |g: &mut pav_core::arpg::Game, sim: &mut Sim, with: &str| {
        let was = g.actors[&ghoul].life;
        let def = d.skill(d.skill_id(with).unwrap()).clone();
        let mut dmg = pav_core::arpg::skills::roll_damage(g, sim, ghoul, &def, 1.0);
        dmg.amount = [1.0, 0.0, 0.0, 0.0, 0.0];
        pav_core::arpg::debug_hit(sim, g, hero, &dmg, &mut Vec::new());
        was - g.actors[&ghoul].life
    };
    assert_eq!(strike(&mut g, &mut sim, "spit"), 0.0, "from afar: nothing comes back");
    assert!((strike(&mut g, &mut sim, "claw") - 12.0).abs() < 0.01);
    let (kills, xp) = (g.hero.kills, g.hero.xp);
    while !g.actors[&ghoul].dead {
        strike(&mut g, &mut sim, "claw");
    }
    assert!(g.hero.kills == kills + 1 && g.hero.xp > xp, "the hero slew it");
}

/// A shot that goes through a foe and bursts at the next: that one has the blow, not the blow and the burst.
#[test]
fn a_burst_spares_whom_its_shot_has_struck() {
    let mut sim = arena(5);
    let feet = hero_feet(&sim);
    let foes: Vec<_> =
        [4.0, 8.5].map(|x| sim.spawn_monster("bonecrusher", 30, Rarity::Normal, feet + Vec3::X * x, 7).unwrap()).to_vec();
    let mut g = sim.state.game.take().unwrap();
    g.hero.mods.add(pav_core::arpg::stats::Stat::Pierce, 1.0);
    g.hero.bar[0] = "fireball".into();
    pav_core::arpg::refresh_hero(&mut sim, &mut g, true);
    foes.iter().for_each(|f| g.actors.get_mut(f).unwrap().brain = None);
    sim.state.game = Some(g);
    let before: Vec<f32> = foes.iter().map(|f| game(&sim).actors[f].life).collect();
    let aim = Some(feet + Vec3::X * 9.0);
    sim.step(&InputFrame { held: buttons::PRIMARY, pressed: buttons::PRIMARY, aim, ..Default::default() });
    (0..90).for_each(|_| sim.step(&InputFrame::default()));
    let lost: Vec<f32> = foes.iter().zip(&before).map(|(f, b)| b - game(&sim).actors[f].life).collect();
    assert!(lost[0] > 0.5 && (lost[1] / lost[0] - 1.0).abs() < 0.25, "once each: {lost:?}");
}

/// Out of mana with the button held: a word now and then, not one a tick.
#[test]
fn no_mana_is_said_once_a_second() {
    let mut sim = arena(9);
    let g = sim.state.game.as_mut().unwrap();
    g.hero.bar[1] = "fireball".into();
    let hero = g.hero_id.unwrap();
    let held =
        InputFrame { held: buttons::SECONDARY, pressed: buttons::SECONDARY, aim: Some(Vec3::X * 9.0), ..Default::default() };
    let mut words = 0;
    for _ in 0..180 {
        let g = sim.state.game.as_mut().unwrap();
        g.actors.get_mut(&hero).unwrap().mana = 0.0;
        let before = g.floaters.len();
        sim.step(&held);
        words += (sim.state.game.as_ref().unwrap().floaters.len() > before) as u32;
    }
    assert!((2..=4).contains(&words), "{words} in three seconds");
}

/// Every passive for one skill changes something that skill does.
#[test]
fn every_skill_passive_does_something() {
    use pav_core::arpg::data::Behavior as B;
    use pav_core::arpg::skills::tuned;
    let d = data();
    // What each kind of skill goes by, besides its damage, cost, time and cooldown.
    let goes_by = |s: &pav_core::arpg::data::SkillDef| -> Vec<f32> {
        let of = match s.behavior {
            B::Melee => vec![s.range, s.angle],
            B::Projectile => vec![s.range, s.radius, s.explode, s.count as f32, s.pierce as f32, s.chain as f32],
            B::Wave => vec![s.radius, s.count as f32],
            B::Rain => vec![s.range, s.radius, s.scatter, s.count as f32],
            B::Dash | B::Blink => vec![s.range],
            _ => vec![s.radius, s.duration],
        };
        let hurts = s.effect > 0.0 || s.base[1] > 0.0;
        let blow = if hurts { [s.effect, s.base[1], s.ailment, s.element as u8 as f32] } else { [0.0; 4] };
        of.into_iter().chain(blow).chain([s.cost, s.time, s.cooldown]).collect()
    };
    let mut some = 0;
    for t in d.tree.nodes.iter().flat_map(|n| &n.tweaks).filter(|t| t.skill != "*") {
        let def = d.skill(d.skill_id(&t.skill).unwrap());
        assert_ne!(goes_by(&tuned(def, std::slice::from_ref(t))), goes_by(def), "{t:?}");
        some += 1;
    }
    assert!(some >= 48, "there are {some}");
}

/// Blink puts the hero on the ground, not over it.
#[test]
fn blink_lands_on_the_ground() {
    let mut sim = arena(5);
    sim.state.game.as_mut().unwrap().hero.bar[0] = "blink".into();
    let (from, mut up) = (hero_feet(&sim), 0.0f32);
    let aim = Some(from + Vec3::X * 5.0);
    sim.step(&InputFrame { pressed: buttons::PRIMARY, held: buttons::PRIMARY, aim, ..Default::default() });
    for _ in 0..60 {
        sim.step(&InputFrame { aim, ..Default::default() });
        up = up.max(hero_feet(&sim).y - from.y);
    }
    assert!(hero_feet(&sim).x - from.x > 3.0 && up < 0.1, "{up} m up");
}

/// Another difficulty holds at once: for the hero and for the monsters there are, as hurt as they were.
#[test]
fn difficulty_holds_at_once() {
    let mut sim = arena(5);
    let foe = sim.spawn_monster("ghoul", 5, Rarity::Normal, hero_feet(&sim) + Vec3::X * 30.0, 7).unwrap();
    let hero = sim.state.player.unwrap();
    sim.run(2, &InputFrame::default());
    let life = |sim: &Sim| [hero, foe].map(|id| (game(sim).actors[&id].life, game(sim).actors[&id].sheet.life_max));
    let half = life(&sim)[1].1 * 0.5;
    sim.state.game.as_mut().unwrap().actors.get_mut(&foe).unwrap().life = half;
    let was = life(&sim);
    sim.config.difficulty.player_life = 2.0;
    sim.config.difficulty.enemy_life = 0.5;
    sim.step(&InputFrame::default());
    let is = life(&sim);
    assert!((is[0].1 / was[0].1 - 2.0).abs() < 0.01 && (is[0].0 / is[0].1 - was[0].0 / was[0].1).abs() < 0.01, "{was:?} {is:?}");
    assert!((is[1].1 / was[1].1 - 0.5).abs() < 0.01 && (is[1].0 / is[1].1 - 0.5).abs() < 0.01, "{was:?} {is:?}");
}

/// The reach the screen goes by (a thumb's strikes, the bot) is the reach there is, whatever they strike with.
#[test]
fn a_strike_reaches_as_far_as_it_says() {
    let d = data();
    for who in ["wanderer", "kestrel", "ysolde"] {
        let strikes_at = |off: f32| {
            let mut sim = arena(5);
            sim.load_hero(pav_core::arpg::hero::Hero::new_character(&d, who));
            sim.run(2, &InputFrame::default());
            let reach = game(&sim).frame(&sim).hero.unwrap().slots[0].reach;
            let feet = hero_feet(&sim);
            let foe = sim.spawn_monster("ghoul", 1, Rarity::Normal, feet + Vec3::X * 9.0, 7).unwrap();
            let a = sim.state.game.as_mut().unwrap().actors.get_mut(&foe).unwrap();
            a.brain = None;
            let at = feet + Vec3::X * (reach + a.radius + off);
            sim.set_position(foe, at);
            let life = game(&sim).actors[&foe].life;
            sim.step(&InputFrame { pressed: buttons::PRIMARY, held: buttons::PRIMARY, aim: Some(at), ..Default::default() });
            sim.run(40, &InputFrame { aim: Some(at), ..Default::default() });
            game(&sim).actors[&foe].life < life
        };
        assert!(strikes_at(-0.1), "{who}: it falls short of what it says");
        assert!(!strikes_at(0.3), "{who}: it goes farther than it says");
    }
}

/// "Choose for me": every point spent, each mastery so come to chosen in, and a hero who is stronger for it; asked again
/// with nothing to spend it says so.
#[test]
fn the_game_chooses_passives_for_who_would_rather_play() {
    let mut sim = arena(5);
    sim.load_hero(pav_core::arpg::hero::Hero::new_character(&data(), "ysolde"));
    sim.state.game.as_mut().unwrap().hero.level = 21;
    sim.run(2, &InputFrame::default());
    assert_eq!(game(&sim).hero.points(), 20);
    cmd(&mut sim, GameCmd::Learn);
    let h = &game(&sim).hero;
    assert_eq!((h.points(), h.tree.len()), (0, 20));
    let t = &data().tree;
    let masteries = h.tree.iter().filter(|id| t.node(**id).is_some_and(|n| !n.mastery.is_empty())).count();
    assert_eq!(h.masteries.len(), masteries);
    let caster = game(&sim).hero_actor().unwrap().sheet.clone();
    let m = |tags: &[&str], e: usize| caster.damage_mult(tags, e);
    assert!(m(&["spell", "projectile"], 1) > m(&["attack", "melee"], 0) * 1.2, "she casts, and it knows");
    let before = game(&sim).hero.tree.clone();
    cmd(&mut sim, GameCmd::Learn);
    assert_eq!(game(&sim).hero.tree, before);
}
