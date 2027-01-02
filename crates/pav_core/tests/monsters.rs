//! Shardfall monsters: generated creatures of every archetype spawn and fight, bombers burst,
//! summoners call broods, rares carry affixes, bosses move through their phases, the arena's
//! tenth wave is a boss, the Menagerie shows and releases creatures, and rewind stays exact.
//! Humanoid monsters move, strike and fall in captured motion.

use glam::Vec3;
use pav_core::arpg::combat::{Rarity, Team};
use pav_core::arpg::data::data;
use pav_core::arpg::genome::{Genome, GenomeOpts};
use pav_core::arpg::{GameCmd, SpotKind};
use pav_core::{InputFrame, Sim};

fn game(sim: &Sim) -> &pav_core::arpg::Game {
    sim.state.game.as_ref().unwrap()
}

fn hero_feet(sim: &Sim) -> Vec3 {
    let p = sim.player().unwrap();
    p.pos - Vec3::Y * p.character.as_ref().unwrap().height() * 0.5
}

/// A quiet arena with a sturdy hero standing still.
fn arena(seed: u64) -> Sim {
    let mut sim = Sim::new("arena", seed).unwrap();
    {
        let g = sim.state.game.as_mut().unwrap();
        g.arena = None;
        g.hero.level = 20;
    }
    let mut g = sim.state.game.take().unwrap();
    pav_core::arpg::refresh_hero(&mut sim, &mut g, true);
    sim.state.game = Some(g);
    sim.run(3, &InputFrame::default());
    sim
}

fn spawn_genome(sim: &mut Sim, arch: &str, seed: u64, at: Vec3) -> pav_core::EntityId {
    let d = data();
    let g = Genome::generate(&d, seed, 10, &GenomeOpts { archetype: Some(arch.into()), ..Default::default() }).unwrap();
    let spec = g.spec(&d);
    let mut gm = sim.state.game.take().unwrap();
    let id = pav_core::arpg::spawn_spec_into(sim, &mut gm, &spec, 10, Rarity::Normal, at, 50).unwrap();
    gm.actors.get_mut(&id).unwrap().brain.as_mut().unwrap().aggro = true;
    sim.state.game = Some(gm);
    id
}

#[test]
fn every_archetype_fights() {
    let d = data();
    for (i, arch) in d.genome.archetype.keys().enumerate() {
        let mut sim = arena(70 + i as u64);
        let at = hero_feet(&sim) + Vec3::new(7.0, 0.0, 0.0);
        let id = spawn_genome(&mut sim, arch, 900 + i as u64, at);
        let life0 = game(&sim).hero_actor().unwrap().life;
        let mut acted = false;
        for _ in 0..60 * 12 {
            sim.step(&InputFrame::default());
            let g = game(&sim);
            let h = g.hero_actor().unwrap();
            if h.life < life0 || g.actors.get(&id).is_none_or(|a| a.dead) {
                acted = true;
                break;
            }
            // Keep the hero alive and still.
            let hid = g.hero_id.unwrap();
            let g = sim.state.game.as_mut().unwrap();
            let h = g.actors.get_mut(&hid).unwrap();
            h.life = h.sheet.life_max;
        }
        assert!(acted, "archetype '{arch}' never hurt the hero");
    }
}

#[test]
fn bombers_burst_and_summoners_call_their_brood() {
    let mut sim = arena(80);
    let at = hero_feet(&sim) + Vec3::new(6.0, 0.0, 0.0);
    let bomber = spawn_genome(&mut sim, "bomber", 5, at);
    let mut burst = false;
    for _ in 0..60 * 10 {
        sim.step(&InputFrame::default());
        if game(&sim).actors.get(&bomber).is_none_or(|a| a.dead) {
            burst = true;
            break;
        }
    }
    assert!(burst, "the bomber reached the hero and burst");
    assert!(
        game(&sim).effects.iter().any(|e| e.dmg.is_some())
            || game(&sim).hero_actor().unwrap().life < game(&sim).hero_actor().unwrap().sheet.life_max
    );
    let at = hero_feet(&sim) + Vec3::new(-9.0, 0.0, 0.0);
    let summoner = spawn_genome(&mut sim, "summoner", 6, at);
    sim.run(60 * 9, &InputFrame::default());
    let brood = game(&sim).actors.values().filter(|a| a.master == Some(summoner)).count();
    assert!(brood >= 2, "brood {brood}");
}

#[test]
fn rares_have_affixes_and_names() {
    let mut sim = arena(81);
    let d = data();
    let spec = d.family("ghoul").unwrap().spec();
    let mut gm = sim.state.game.take().unwrap();
    let id = pav_core::arpg::spawn_spec_into(&mut sim, &mut gm, &spec, 30, Rarity::Rare, Vec3::new(5.0, 0.0, 5.0), 9).unwrap();
    sim.state.game = Some(gm);
    let a = &game(&sim).actors[&id];
    assert!((2..=3).contains(&a.affixes.len()), "{:?}", a.affixes);
    assert_ne!(a.name, "Ghoul", "rares have their own names");
}

#[test]
fn bosses_go_through_their_phases() {
    let d = data();
    let keys: Vec<String> = d.bosses.iter().map(|b| b.key.clone()).chain(["gen:77".to_string()]).collect();
    for key in keys {
        let mut sim = arena(82);
        let at = hero_feet(&sim) + Vec3::new(0.0, 0.0, -9.0);
        let mut gm = sim.state.game.take().unwrap();
        let id = gm.spawn_boss(&mut sim, &key, 15, at).unwrap_or_else(|| panic!("boss {key}"));
        sim.state.game = Some(gm);
        let phases = pav_core::arpg::boss::boss_def(&d, &key, 15).unwrap().phases;
        let before = game(&sim).actors.len();
        for p in &phases {
            {
                let g = sim.state.game.as_mut().unwrap();
                let b = g.actors.get_mut(&id).unwrap();
                b.life = b.sheet.life_max * (p.at - 0.02);
            }
            sim.run(2, &InputFrame::default());
        }
        let g = game(&sim);
        let b = &g.actors[&id];
        assert_eq!(b.boss.as_ref().unwrap().phase as usize, phases.len(), "{key}");
        if phases.iter().any(|p| p.summon.is_some()) {
            assert!(g.actors.len() > before, "{key} summoned");
        }
        assert!(g.frame(&sim).boss.is_some(), "{key}: boss bar");
    }
}

#[test]
fn the_tenth_wave_is_a_boss() {
    let mut sim = Sim::new("arena", 83).unwrap();
    {
        let g = sim.state.game.as_mut().unwrap();
        let ar = g.arena.as_mut().unwrap();
        ar.wave = 9;
        ar.next_in = 0.1;
    }
    sim.run(20, &InputFrame::default());
    let g = game(&sim);
    assert_eq!(g.arena.as_ref().unwrap().wave, 10);
    assert!(g.actors.values().any(|a| a.boss.is_some()), "a boss came");
}

#[test]
fn the_menagerie_shows_and_releases() {
    let mut sim = Sim::new("lab", 84).unwrap();
    let g = game(&sim);
    let exhibits: Vec<usize> = g.spots.iter().enumerate().filter(|(_, s)| s.kind == SpotKind::Exhibit).map(|(i, _)| i).collect();
    assert_eq!(exhibits.len(), 20);
    assert_eq!(g.monsters_alive(), 0, "exhibits are not fighting");
    let names: Vec<String> = g.spots.iter().filter(|s| s.kind == SpotKind::Exhibit).map(|s| s.name.clone()).collect();
    sim.step(&InputFrame { cmd: Some(GameCmd::Release(exhibits[7] as u32)), ..Default::default() });
    sim.run(5, &InputFrame::default());
    assert_eq!(game(&sim).monsters_alive(), 1, "one let loose");
    sim.step(&InputFrame { cmd: Some(GameCmd::Reroll), ..Default::default() });
    let after: Vec<String> = game(&sim).spots.iter().filter(|s| s.kind == SpotKind::Exhibit).map(|s| s.name.clone()).collect();
    assert_eq!(after.len(), 20);
    assert_ne!(after, names, "new creatures");
}

#[test]
fn rewind_is_exact_with_generated_monsters() {
    let mut sim = arena(85);
    sim.history.enabled = true;
    for (i, arch) in ["summoner", "caster", "bomber", "stalker"].iter().enumerate() {
        let at = hero_feet(&sim) + Vec3::new(8.0 * (i as f32 - 1.5), 0.0, -8.0);
        spawn_genome(&mut sim, arch, 300 + i as u64, at);
    }
    let mut gm = sim.state.game.take().unwrap();
    gm.spawn_boss(&mut sim, "mother_of_swarms", 12, Vec3::new(0.0, 0.0, 12.0));
    sim.state.game = Some(gm);
    sim.run(60 * 6, &InputFrame::default());
    let tick = sim.state.tick;
    let hash = sim.state_hash();
    assert!(sim.rewind_to(tick - 120));
    assert!(sim.rewind_to(tick));
    assert_eq!(sim.state_hash(), hash);
    assert!(game(&sim).actors.values().filter(|a| a.team == Team::Monster).count() >= 4);
}

/// A ghoul in its captured motion: shambling as it wanders, at about the walk's own pace;
/// running when it gives chase, as fast as it goes; clawing with the clip's strike on the hit;
/// falling with its captured death, and clearing only once down.
#[test]
fn a_ghoul_moves_and_fights_in_captured_motion() {
    use pav_core::clips;
    let d = data();
    let spec = d.family("ghoul").unwrap().spec();
    let def = spec.puppet.clone();
    let id_of = |n: &str| clips::find(n).unwrap_or_else(|| panic!("no clip {n}"));
    let (idle, walk, run) = (id_of(&def.idle_clip), id_of(&def.walk_clip), id_of(&def.run_clip));
    let (scratch, strike) = clips::attack_clip(&def, "claw", 0).expect("a captured claw");
    let mut sim = arena(84);
    // Out of the hero's sight: it wanders.
    let home = hero_feet(&sim) + Vec3::new(0.0, 0.0, -17.0);
    let mut gm = sim.state.game.take().unwrap();
    let id = pav_core::arpg::spawn_spec_into(&mut sim, &mut gm, &spec, 10, Rarity::Normal, home, 11).unwrap();
    sim.state.game = Some(gm);
    let ch = |sim: &Sim| sim.state.entities.get(id).and_then(|e| e.character.clone());
    let ground = |c: &pav_core::character::Character| glam::Vec2::new(c.vel.x, c.vel.z).length();
    let (mut rates, mut idled) = (Vec::new(), 0);
    for _ in 0..60 * 12 {
        sim.step(&InputFrame::default());
        let c = ch(&sim).unwrap();
        let g = ground(&c);
        if c.anim.clip == walk && c.anim.clip_w > 0.99 && g > 0.5 {
            let rate = c.anim.clip_speed;
            assert!((rate - g / clips::pace(&def, walk).unwrap()).abs() < 0.05, "as fast as it moves: {rate} at {g} m/s");
            rates.push(rate);
        }
        idled += (c.anim.clip == idle) as u32;
    }
    rates.sort_by(f32::total_cmp);
    let typical = rates.get(rates.len() / 2).copied().unwrap_or(0.0);
    assert!(rates.len() > 30 && idled > 30, "wanders and waits: walked {} ticks, idled {idled}", rates.len());
    assert!((0.9..1.4).contains(&typical), "wandering near the walk's own pace: {typical}");
    // Woken (inside the ring of pillars, where nothing stands between them), it gives chase
    // at a run and claws.
    let near = hero_feet(&sim) + Vec3::new(0.0, 1.0, -9.0);
    sim.set_position(id, near);
    sim.state.game.as_mut().unwrap().actors.get_mut(&id).unwrap().brain.as_mut().unwrap().aggro = true;
    let (mut ran, mut struck) = (0, 0);
    for _ in 0..60 * 10 {
        sim.step(&InputFrame::default());
        let c = ch(&sim).unwrap();
        let g = ground(&c);
        if c.anim.clip == run && c.anim.clip_w > 0.99 && g > 3.0 {
            ran += 1;
            assert!((c.anim.clip_speed - g / clips::pace(&def, run).unwrap()).abs() < 0.05, "runs as fast as it goes");
        }
        let a = &game(&sim).actors[&id];
        if let Some(cast) = a.cast.as_ref().filter(|k| d.skill(k.skill).key == "claw") {
            if c.anim.clip == scratch && c.anim.clip_flags & clips::STOP == 0 {
                // The clip keeps to the cast: its strike is due when the hit is.
                let rate = (strike / cast.hit_at).clamp(0.8, 1.6);
                let want = (cast.t - cast.hit_at) * rate + strike;
                assert!((c.anim.clip_t - want).abs() < 0.06, "clip at {} s, due at {want} s", c.anim.clip_t);
                struck += ((cast.t - cast.hit_at).abs() < 1.0 / 60.0) as u32;
            }
        }
    }
    assert!(ran > 20 && struck > 0, "gives chase at a run ({ran} ticks) and claws ({struck} strikes on the hit)");
    // Killed, it falls with its captured death and clears only once down, sunk.
    let (fall, _, land) = clips::death_clip(&def).unwrap();
    sim.state.game.as_mut().unwrap().actors.get_mut(&id).unwrap().life = -1e6;
    let (mut t, mut down) = (0.0f32, 0.0f32);
    while game(&sim).actors.contains_key(&id) {
        sim.step(&InputFrame::default());
        t += 1.0 / 60.0;
        if let Some(c) = ch(&sim) {
            if t < land {
                assert_eq!(c.anim.clip, fall, "falling at {t} s");
            }
            down = c.anim.down;
        }
        assert!(t < 5.0, "the body clears");
    }
    assert!(t > land && down > 0.9, "clears once down ({t} s, down at {land} s) and sunk ({down})");
}

/// Generated humanoid monsters draw captured motion from the genome: a walk with the run it
/// breaks into, or neither; every clip a real one.
#[test]
fn generated_bipeds_move_in_captured_motion() {
    use pav_core::clips;
    use pav_core::puppet::BodyPlan;
    let d = data();
    let (mut walking, mut striking, mut falling) = (0, 0, 0);
    for seed in 0..40 {
        let opts = GenomeOpts { body: Some(BodyPlan::Biped), ..Default::default() };
        let p = Genome::generate(&d, seed, 10, &opts).unwrap().spec(&d).puppet;
        assert!(clips::missing(&p).is_empty(), "seed {seed}: {:?}", clips::missing(&p));
        assert_eq!(p.walk_clip.is_empty(), p.run_clip.is_empty(), "seed {seed}: a walk and its run");
        walking += !p.walk_clip.is_empty() as u32;
        striking += !p.attack_clips.is_empty() as u32;
        falling += !p.death_clip.is_empty() as u32;
    }
    assert!(walking > 20 && striking > 10 && falling > 25, "walking {walking}, striking {striking}, falling {falling}");
    let spider = Genome::generate(&d, 3, 10, &GenomeOpts { body: Some(BodyPlan::Spider), ..Default::default() }).unwrap();
    let p = spider.spec(&d).puppet;
    assert!(p.walk_clip.is_empty() && p.attack_clips.is_empty(), "only bipeds wear human motion");
}

/// Who falls to a guardian gets up before its door, not at the start of a level that is empty by then.
#[test]
fn who_falls_to_a_guardian_gets_up_at_its_door() {
    let mut sim = Sim::new("level/4", 6).unwrap();
    let hero = sim.state.player.unwrap();
    let start = sim.feet(hero).unwrap();
    let fall = |sim: &mut Sim| {
        sim.state.game.as_mut().unwrap().actors.get_mut(&hero).unwrap().iframes = 0.0;
        let mut g = sim.state.game.take().unwrap();
        let dmg = pav_core::arpg::combat::Damage { amount: [1.0e6, 0.0, 0.0, 0.0, 0.0], ..Default::default() };
        pav_core::arpg::debug_hit(sim, &mut g, hero, &dmg, &mut Vec::new());
        sim.state.game = Some(g);
        for _ in 0..600 {
            sim.step(&Default::default());
            if !sim.state.game.as_ref().unwrap().actors[&hero].dead {
                break;
            }
        }
        sim.feet(hero).unwrap()
    };
    assert!(fall(&mut sim).distance(start) < 3.0, "on the way there: at the start");
    let lv = sim.state.game.as_ref().unwrap().level.as_ref().unwrap();
    let room = lv.layout.rooms[lv.layout.exit].rect;
    let inside = glam::Vec3::new(room.center().x, 1.0, room.max.y - 2.5);
    sim.set_position(hero, inside);
    sim.step(&Default::default());
    let up = fall(&mut sim);
    let off = |p: glam::Vec3| {
        let c = glam::Vec2::new(p.x, p.z);
        c.distance(c.clamp(room.min, room.max))
    };
    assert!(off(up) > 0.5 && off(up) < 12.0, "{up}: before the room, not in it ({:?})", (room.min, room.max));
}

/// Nobody is struck outside the mark on the ground: what an attack covers is what was warned of, also from a monster
/// whose area is larger.
#[test]
fn nothing_lands_outside_its_mark() {
    use pav_core::arpg::TeleShape;
    use pav_core::arpg::data::Behavior as B;
    use pav_core::arpg::skills;
    let d = data();
    let marked = |b: B| matches!(b, B::Rain | B::Slam | B::Nova | B::Leap | B::Meteor | B::Field);
    let all: Vec<String> = d.skills.iter().filter(|s| marked(s.behavior) && s.radius > 0.0).map(|s| s.key.clone()).collect();
    assert!(all.len() >= 7, "{all:?}");
    for key in all {
        let mut sim = arena(5);
        let at = hero_feet(&sim) + Vec3::new(14.0, 0.0, 0.0);
        let id = spawn_genome(&mut sim, "brute", 3, at);
        let mut g = sim.state.game.take().unwrap();
        let a = g.actors.get_mut(&id).unwrap();
        (a.brain, a.sheet.area, a.sheet.mana_max, a.mana) = (None, 1.7, 1e4, 1e4);
        let skill = d.skill_id(&key).unwrap();
        assert!(skills::try_cast(&mut g, &mut sim, id, skill, at + Vec3::new(0.0, 0.0, 4.0)), "{key}");
        sim.state.game = Some(g);
        let (mut mark, mut farthest) = (None, 0.0f32);
        for _ in 0..240 {
            sim.step(&InputFrame::default());
            let f = game(&sim).frame(&sim);
            if let Some(TeleShape::Circle { center, radius }) = f.telegraphs.first().map(|t| t.shape) {
                mark = Some((center, radius));
            }
            let Some((center, _)) = mark else { continue };
            for e in game(&sim).effects.iter().filter(|e| e.team == Team::Monster) {
                farthest = farthest.max(Vec3::new(e.pos.x - center.x, 0.0, e.pos.z - center.z).length() + e.radius);
            }
        }
        let radius = mark.unwrap_or_else(|| panic!("{key} gives no warning")).1;
        assert!(farthest > 0.5 && farthest < radius + 0.15, "{key} reaches {farthest} m from the middle of a mark of {radius}");
    }
}

/// What a hero throws strikes every kind of monster, those on two legs and those that go low: for three months it flew
/// over every beast, slime and spider.
#[test]
fn what_is_thrown_strikes_every_kind_of_body() {
    use pav_core::arpg::{data::Behavior, skills};
    let d = data();
    for f in &d.families {
        for s in d.skills.iter().filter(|s| s.behavior == Behavior::Projectile && s.base[1] > 0.0) {
            let mut sim = arena(5);
            let feet = hero_feet(&sim);
            let mut g = sim.state.game.take().unwrap();
            let at = feet + Vec3::X * 6.0;
            let id = pav_core::arpg::spawn_spec_into(&mut sim, &mut g, &f.spec(), 20, Rarity::Normal, at, 50).unwrap();
            let a = g.actors.get_mut(&id).unwrap();
            (a.brain, a.life, a.sheet.life_max) = (None, 1e6, 1e6);
            // (One that waits under the floor is out of it.)
            a.tricks = Default::default();
            sim.state.game = Some(g);
            sim.run(20, &InputFrame::default());
            let to = sim.feet(id).unwrap();
            let mut g = sim.state.game.take().unwrap();
            let hero = g.hero_id.unwrap();
            let h = g.actors.get_mut(&hero).unwrap();
            (h.mana, h.sheet.mana_max) = (1e4, 1e4);
            assert!(skills::try_cast(&mut g, &mut sim, hero, d.skill_id(&s.key).unwrap(), to));
            sim.state.game = Some(g);
            sim.run(100, &InputFrame::default());
            assert!(game(&sim).actors[&id].life < 1e6 - 1.0, "{} goes past a {} ({:?})", s.key, f.key, f.body);
        }
    }
}

/// What makes a magic or rare monster special changes something for who has it: no more missiles for who throws none.
#[test]
fn every_affix_is_of_use_to_who_has_it() {
    use pav_core::arpg::data::Behavior as B;
    use pav_core::arpg::genome::roll_affixes;
    let d = data();
    let mut rng = pav_core::rng::Rng::new(8);
    let mut met = std::collections::BTreeSet::new();
    for f in &d.families {
        let skills = &f.spec().skills;
        for _ in 0..300 {
            let got = roll_affixes(&d, &mut rng, 40, 3, skills);
            assert_eq!(got.len(), 3);
            let more = got.iter().filter_map(|k| d.monster_affixes.iter().find(|a| &a.key == k)).flat_map(|a| &a.skills);
            let all: Vec<_> = skills.iter().copied().chain(more.filter_map(|s| d.skill_id(s))).map(|s| d.skill(s)).collect();
            let has = |k: &str| got.iter().any(|g| g == k);
            let throws = all.iter().any(|s| matches!(s.behavior, B::Projectile | B::Wave | B::Rain));
            assert!(!has("multishot") || throws, "{} {got:?}", f.key);
            assert!(!has("echoing") || all.iter().any(|s| s.has("melee")), "{} {got:?}", f.key);
            assert!(!has("quickcast") || all.iter().any(|s| !s.is_attack() || s.cooldown > 0.0), "{} {got:?}", f.key);
            met.extend(got);
        }
    }
    assert_eq!(met.len(), d.monster_affixes.len(), "and each is somebody's");
}

/// However many missiles a hero throws at once, one goes where it is aimed: two used to part for either side of whoever stood
/// farther off than a few steps.
#[test]
fn one_more_missile_is_no_worse() {
    let d = data();
    for more in 0..4 {
        for wait in [0, 16] {
            let mut sim = arena(5);
            sim.run(wait, &InputFrame::default());
            let feet = hero_feet(&sim);
            let mut g = sim.state.game.take().unwrap();
            let at = feet + Vec3::X * 13.0;
            let f = d.family("ghoul").unwrap();
            let id = pav_core::arpg::spawn_spec_into(&mut sim, &mut g, &f.spec(), 20, Rarity::Normal, at, 50).unwrap();
            let a = g.actors.get_mut(&id).unwrap();
            (a.brain, a.life, a.sheet.life_max) = (None, 1e6, 1e6);
            let hero = g.hero_id.unwrap();
            let h = g.actors.get_mut(&hero).unwrap();
            (h.mana, h.sheet.mana_max, h.sheet.proj_count) = (1e4, 1e4, more);
            let fireball = d.skill_id("fireball").unwrap();
            assert!(pav_core::arpg::skills::try_cast(&mut g, &mut sim, hero, fireball, at));
            sim.state.game = Some(g);
            sim.run(110, &InputFrame::default());
            assert!(game(&sim).actors[&id].life < 1e6 - 1.0, "{} of them all miss", more + 1);
        }
    }
}

/// A fissure strikes whoever stands in its way once, wherever on it, and nobody beside its mark.
#[test]
fn a_wave_strikes_once() {
    let d = data();
    for along in 0..14 {
        for (aside, struck) in [(0.0, 1), (1.6, 1), (1.85, 0)] {
            let mut sim = arena(5);
            let feet = hero_feet(&sim);
            let mut g = sim.state.game.take().unwrap();
            let at = feet + Vec3::new(1.0 + along as f32 * 0.83, 0.0, aside);
            let f = d.family("ghoul").unwrap();
            let id = pav_core::arpg::spawn_spec_into(&mut sim, &mut g, &f.spec(), 20, Rarity::Normal, at, 50).unwrap();
            let a = g.actors.get_mut(&id).unwrap();
            (a.brain, a.life, a.sheet.life_max, a.radius) = (None, 1e6, 1e6, 0.42);
            let hero = g.hero_id.unwrap();
            let h = g.actors.get_mut(&hero).unwrap();
            (h.mana, h.sheet.mana_max, h.sheet.area) = (1e4, 1e4, 1.0);
            let quake = d.skill_id("earthsplitter").unwrap();
            assert!(pav_core::arpg::skills::try_cast(&mut g, &mut sim, hero, quake, feet + Vec3::X * 5.0));
            sim.state.game = Some(g);
            let (mut blows, mut was) = (0, 1e6);
            for _ in 0..120 {
                sim.step(&InputFrame::default());
                let now = game(&sim).actors[&id].life;
                // (What bleeds from then on is no blow.)
                blows += (now < was - 1.0) as u32;
                was = now;
            }
            let now = sim.feet(id).unwrap() - feet;
            assert_eq!(blows, struck, "{along} along, {aside} m aside: put at {}, now at {now}", at - feet);
        }
    }
}

/// Whatever a monster does is marked where it will land, and comes late enough to be stepped out of: what it has from the
/// heroes' skills no sooner than half a second after.
#[test]
fn every_blow_can_be_seen_coming() {
    use pav_core::arpg::{data::Behavior, skills};
    let d = data();
    for s in d.skills.iter().filter(|s| !matches!(s.behavior, Behavior::Call | Behavior::Channel)) {
        let mut sim = arena(5);
        let at = hero_feet(&sim) + Vec3::X * 12.0;
        let id = spawn_genome(&mut sim, "brute", 3, at);
        let mut g = sim.state.game.take().unwrap();
        let a = g.actors.get_mut(&id).unwrap();
        (a.brain, a.sheet.mana_max, a.mana) = (None, 1e4, 1e4);
        (a.sheet.attack_speed, a.sheet.cast_speed) = (1.0, 1.0);
        assert!(skills::try_cast(&mut g, &mut sim, id, d.skill_id(&s.key).unwrap(), at + Vec3::Z * 4.0), "{}", s.key);
        let a = &g.actors[&id];
        let c = a.cast.as_ref().unwrap();
        assert!(skills::telegraph(a, c, at).is_some(), "{} is not marked", s.key);
        // (The heavier, the longer: a cleave takes three quarters of a second.)
        let least = if s.telegraph { 0.33 } else { (0.34 + 0.22 * s.effect).clamp(0.49, 0.99) };
        assert!(c.hit_at >= least && c.dur > c.hit_at, "{}: {} s", s.key, c.hit_at);
    }
}

/// The guardians of the Depths don't all fight one fight: there are five ways it goes, each told by what they shout, and
/// one is behind wards that have to be broken.
#[test]
fn grown_bosses_fight_in_five_ways() {
    let d = data();
    let mut ways = std::collections::BTreeMap::new();
    for seed in 0..60 {
        let b = pav_core::arpg::boss::generated(&d, seed, 20);
        let way: Vec<String> = b.phases.iter().map(|p| p.say.clone()).collect();
        assert!(b.phases.windows(2).all(|w| w[0].at > w[1].at + 0.1) && !b.called.is_empty() && b.name.starts_with(&b.called));
        for s in b.phases.iter().flat_map(|p| &p.skills) {
            assert!(d.skill_id(s).is_some(), "{s}");
        }
        for k in b.phases.iter().flat_map(|p| p.mods.keys()) {
            assert!(pav_core::arpg::stats::Stat::from_key(k).is_some(), "{k}");
        }
        ways.entry(way).or_insert(seed);
    }
    assert_eq!(ways.len(), 5, "{ways:?}");
    // The wards: on a level, shielding it until they are broken.
    let seed = *ways.iter().find(|(w, _)| w[0] == w[1] && w[0].contains("wards")).unwrap().1;
    let mut sim = Sim::new("level/4", 6).unwrap();
    let mut g = sim.state.game.take().unwrap();
    let old: Vec<_> = g.actors.iter().filter(|(_, a)| a.team == Team::Monster).map(|(id, _)| *id).collect();
    let exit = {
        let l = &g.level.as_ref().unwrap().layout;
        l.rooms[l.exit].rect.center()
    };
    for id in old {
        g.actors.remove(&id);
        sim.despawn(id);
    }
    let boss = g.spawn_boss(&mut sim, &format!("gen:{seed}"), 20, Vec3::new(exit.x, 0.1, exit.y)).unwrap();
    let a = g.actors.get_mut(&boss).unwrap();
    (a.brain, a.life) = (None, a.sheet.life_max * 0.65);
    sim.state.game = Some(g);
    sim.run(40, &InputFrame::default());
    let totems = |sim: &Sim| game(sim).actors.iter().filter(|(_, a)| a.family == "totem").map(|(id, _)| *id).collect::<Vec<_>>();
    let taken = |sim: &Sim| game(sim).actors[&boss].sheet.taken;
    let up = totems(&sim);
    assert!(up.len() == 2 && taken(&sim) < 0.5, "{} up, it takes {}", up.len(), taken(&sim));
    for id in up {
        sim.state.game.as_mut().unwrap().actors.get_mut(&id).unwrap().dead = true;
    }
    sim.run(90, &InputFrame::default());
    assert!(taken(&sim) > 0.95, "broken: it takes {}", taken(&sim));
}

/// How hard a blow sounds says what it did, as much on the thirtieth level as on the first.
#[test]
fn blows_sound_as_hard_as_they_are_at_any_depth() {
    use pav_core::SimEvent;
    for (depth, level) in [(1, 2), (30, 46)] {
        let mut sim = Sim::new(&format!("level/{depth}"), 4).unwrap();
        let d = data();
        let g = sim.state.game.as_mut().unwrap();
        g.hero.level = level;
        g.hero.gear_up(&d);
        g.hero.grow(&d);
        let mut g = sim.state.game.take().unwrap();
        pav_core::arpg::refresh_hero(&mut sim, &mut g, true);
        sim.state.game = Some(g);
        let mut bot = pav_core::arpg::bot::Bot::default();
        let mut all = Vec::new();
        for _ in 0..60 * 60 {
            let f = bot.input(&sim);
            sim.step(&f);
            all.extend(sim.drain_events().into_iter().filter_map(|e| match e {
                SimEvent::Strike { power, .. } => Some(power),
                _ => None,
            }));
        }
        all.sort_by(f32::total_cmp);
        let at = |share: f32| all[(all.len() as f32 * share) as usize];
        assert!(all.len() > 20 && at(0.5) > 0.8 && at(0.5) < 16.0, "depth {depth}: {} blows, half under {}", all.len(), at(0.5));
    }
}

/// How hard the player has it holds at once, goes with them, and pays; a trial and a round are the same for everybody.
#[test]
fn a_harder_game_is_harder_at_once_and_pays() {
    use pav_core::arpg::{GameCmd, Hardness};
    let mut sim = Sim::new("arena", 9).unwrap();
    let mut g = sim.state.game.take().unwrap();
    g.arena = None;
    sim.state.game = Some(g);
    let at = sim.feet(sim.state.player.unwrap()).unwrap() + Vec3::X * 4.0;
    let foe = sim.spawn_monster("ghoul", 5, Rarity::Normal, at, 7).unwrap();
    sim.state.game.as_mut().unwrap().actors.get_mut(&foe).unwrap().brain = None;
    let life = |sim: &Sim| game(sim).actors[&foe].sheet.life_max;
    let (normal, pick) = (life(&sim), |h: Hardness| InputFrame { cmd: Some(GameCmd::Hardness(h as u8)), ..Default::default() });
    sim.step(&pick(Hardness::Brutal));
    sim.step(&InputFrame::default());
    assert!((life(&sim) / normal - 2.5).abs() < 0.01, "{} of {normal}", life(&sim));
    assert_eq!(game(&sim).frame(&sim).hero.unwrap().hardness, Hardness::Brutal);
    // What one gives: of two alike, slain at Brutal and at Normal.
    let gives = |h: Hardness| {
        let mut sim = Sim::new("arena", 9).unwrap();
        sim.step(&pick(h));
        let g = sim.state.game.as_mut().unwrap();
        (g.arena, g.hero.level, g.hero.xp) = (None, 40, 0.0);
        let foe = sim.spawn_monster("ghoul", 5, Rarity::Normal, at, 7).unwrap();
        let a = sim.state.game.as_mut().unwrap().actors.get_mut(&foe).unwrap();
        (a.life, a.ailments.ignite) = (0.01, pav_core::arpg::combat::Dot { dps: 1e6, time: 1.0, source: None });
        sim.run(3, &InputFrame::default());
        game(&sim).hero.xp
    };
    let (easy, hard) = (gives(Hardness::Normal), gives(Hardness::Brutal));
    assert!(easy > 0.0 && (hard / easy - Hardness::Brutal.pays() as f64).abs() < 0.01, "{easy} {hard}");
    // Another hero has it too; a trial doesn't.
    let mut g = sim.state.game.take().unwrap();
    pav_core::arpg::hall::switch(&mut g, &mut sim, "kestrel").unwrap();
    assert_eq!(g.hardness(), Hardness::Brutal);
    g.round_seed = Some(1);
    assert_eq!(g.hardness(), Hardness::Normal);
}

/// What goes by a monster's own life (its burst as it falls, the air that burns around it) is as much harder as its blows
/// are, not that much of that much more; and who stands there before the hero is known is as hard as who comes after.
#[test]
fn hard_is_counted_once_and_from_the_start() {
    use pav_core::arpg::powers::{Power, PowerKind};
    use pav_core::arpg::{Hardness, hero::Hero};
    // How much a hero loses to a monster of the same kind by its fire, its burst, and its blow.
    let hurts = |hard: Hardness, what: usize| {
        let mut sim = arena(5);
        let mut g = sim.state.game.take().unwrap();
        g.hero.hardness = hard;
        g.relive(&mut sim);
        let (hero, feet) = (g.hero_id.unwrap(), hero_feet(&sim));
        let ghoul = data().family("ghoul").unwrap().spec();
        let at = feet + Vec3::X * 1.4;
        let id = pav_core::arpg::spawn_spec_into(&mut sim, &mut g, &ghoul, 20, Rarity::Normal, at, 50).unwrap();
        let a = g.actors.get_mut(&id).unwrap();
        a.brain = None;
        let kind = [PowerKind::IgniteAura, PowerKind::DeathBurst][what.min(1)];
        if what < 2 {
            a.powers = vec![Power { kind, a: if what == 0 { 4.0 } else { 30.0 }, b: if what == 0 { 5.0 } else { 3.0 } }];
        }
        if what == 1 {
            (a.life, a.ailments.ignite) = (0.01, pav_core::arpg::combat::Dot { dps: 1e9, time: 1.0, source: None });
        }
        let h = g.actors.get_mut(&hero).unwrap();
        (h.life, h.sheet.life_max, h.sheet.life_regen, h.sheet.evasion, h.sheet.block) = (1e5, 1e5, 0.0, 0.0, 0.0);
        if what == 2 {
            assert!(pav_core::arpg::skills::try_cast(&mut g, &mut sim, id, data().skill_id("claw").unwrap(), feet));
        }
        sim.state.game = Some(g);
        sim.run(55, &InputFrame::default());
        1e5 - game(&sim).actors[&hero].life
    };
    for what in 0..3 {
        let (normal, worst) = (hurts(Hardness::Normal, what), hurts(Hardness::Nightmare, what));
        let times = worst / normal;
        assert!(normal > 0.5 && (2.9..5.2).contains(&times), "{what}: {normal} at Normal, {times} times that at Nightmare");
    }
    let guardian = |early: bool| {
        let mut sim = Sim::new("level/4", 7).unwrap();
        if !early {
            sim.step(&InputFrame::default());
        }
        sim.load_hero(Hero { level: 20, hardness: Hardness::Nightmare, ..Hero::default() });
        sim.run(2, &InputFrame::default());
        game(&sim).actors.values().find(|a| a.boss.is_some()).unwrap().sheet.life_max
    };
    assert!((guardian(true) / guardian(false) - 1.0).abs() < 0.01, "{} and {}", guardian(true), guardian(false));
}

/// What one pays for a skill with one's life is nobody's blow; and the burst of a molten monster is that, not a keg's.
#[test]
fn a_run_blames_nobody_for_nothing() {
    use pav_core::arpg::powers::{Power, PowerKind};
    let mut sim = arena(5);
    sim.step(&InputFrame { cmd: Some(GameCmd::AutoLoot(4)), ..Default::default() });
    let hero = game(&sim).hero_id.unwrap();
    let mut bot = pav_core::arpg::bot::Bot::default();
    bot.input(&sim);
    let a = sim.state.game.as_mut().unwrap().actors.get_mut(&hero).unwrap();
    a.powers.push(Power { kind: PowerKind::BloodMagic, a: 100.0, b: 0.0 });
    let mut g = sim.state.game.take().unwrap();
    let at = hero_feet(&sim) + Vec3::X * 5.0;
    assert!(pav_core::arpg::skills::try_cast(&mut g, &mut sim, hero, data().skill_id("fireball").unwrap(), at));
    sim.state.game = Some(g);
    for _ in 0..60 {
        bot.input(&sim);
        sim.step(&InputFrame::default());
    }
    assert!(bot.stats.hurt_by.is_empty() && bot.stats.damage_taken == 0.0, "{:?}", bot.stats.hurt_by);
    // A ghoul that bursts beside them, as it falls.
    let id = sim.spawn_monster("ghoul", 20, Rarity::Normal, hero_feet(&sim) + Vec3::X * 1.2, 7).unwrap();
    let a = sim.state.game.as_mut().unwrap().actors.get_mut(&id).unwrap();
    (a.brain, a.life) = (None, 0.01);
    a.powers = vec![Power { kind: PowerKind::DeathBurst, a: 35.0, b: 2.6 }];
    a.ailments.ignite = pav_core::arpg::combat::Dot { dps: 1e6, time: 1.0, source: None };
    for _ in 0..90 {
        bot.input(&sim);
        sim.step(&InputFrame::default());
    }
    let most = bot.stats.hurt_by.iter().max_by(|a, b| a.1.total_cmp(b.1)).unwrap();
    assert_eq!(most.0, "power_corpse", "{:?}", bot.stats.hurt_by);
}

/// A bot's run tells what hurt the hero and what felled them, all of it, by names the files of game/ know.
#[test]
fn a_run_tells_what_hurt_and_who_felled() {
    let mut sim = Sim::new("level/7", 5).unwrap();
    let stats = pav_core::arpg::bot::Bot::default().run(&mut sim, 60 * 150);
    let d = data();
    assert!(stats.deaths > 0, "a hero of level 1 down there falls");
    assert_eq!(stats.fell_to.values().sum::<u32>(), stats.deaths, "{:?}", stats.fell_to);
    let all: f32 = stats.hurt_by.values().sum();
    assert!((all / stats.damage_taken - 1.0).abs() < 0.001, "{all} of {}", stats.damage_taken);
    let own = ["burning", "poison", "bleeding", "spikes", "lava", "keg"];
    for k in stats.fell_to.keys().chain(stats.hurt_by.keys()) {
        let (who, what) = k.split_once(": ").unwrap_or(("", k));
        let known = ["", "generated", "grown_guardian"].contains(&who)
            || d.families.iter().any(|f| f.key == who)
            || d.bosses.iter().any(|b| b.key == who);
        assert!(known && (own.contains(&what) || d.skill_id(what).is_some()), "{k}");
    }
}
