//! What an agent relies on when it goes back in time: state files, rewind and replays bring the
//! settings along, and none says it matches when it doesn't.

use glam::Vec2;
use pav_core::params::{self, ParamValue};
use pav_core::world::ConfigRoot;
use pav_core::{InputFrame, Sim};

fn walk(sim: &mut Sim, ticks: u32) -> f32 {
    let east = InputFrame { move_dir: Vec2::X, ..Default::default() };
    (0..ticks).for_each(|_| sim.step(&east));
    sim.player().unwrap().pos.x
}

fn set(sim: &mut Sim, path: &str, v: f64) {
    params::set(&mut ConfigRoot(&mut sim.config), path, ParamValue::Float(v)).unwrap();
}

fn replay(of: &Sim) -> Sim {
    Sim::replay(&of.recording).unwrap()
}

#[test]
fn a_state_file_brings_its_settings_and_its_recording_begins_there() {
    let mut a = Sim::new("starter", 1).unwrap();
    set(&mut a, "movement.speed", 1.0);
    walk(&mut a, 30);
    let bytes = a.state_bytes().unwrap();
    let there = walk(&mut a, 40);
    // Another session, with other settings and a past of its own.
    let mut b = Sim::new("arena", 7).unwrap();
    walk(&mut b, 75);
    b.load_bytes(&bytes).unwrap();
    assert_eq!(walk(&mut b, 40), there);
    assert_eq!(b.state_hash(), a.state_hash());
    assert_eq!(b.recording.ticks(), 40);
    assert_eq!(replay(&b).state_hash(), b.state_hash());
}

#[test]
fn settings_changed_on_the_way_are_in_the_replay() {
    let mut a = Sim::new("starter", 1).unwrap();
    walk(&mut a, 20);
    set(&mut a, "movement.speed", 2.0);
    walk(&mut a, 20);
    set(&mut a, "movement.speed", 6.0);
    walk(&mut a, 20);
    assert_eq!(a.recording.acts.len(), 2);
    assert_eq!(replay(&a).state_hash(), a.state_hash());
}

#[test]
fn rewinding_out_of_a_room_leaves_its_settings_there() {
    // From the plaza into a room that changes how one moves, and back in time.
    let mut sim = Sim::new("world", 1).unwrap();
    walk(&mut sim, 30);
    let (tick, before) = (sim.state.tick, params::to_map(&mut ConfigRoot(&mut sim.config)));
    let room = sim.state.world.rooms.iter().find(|r| !r.def.params.is_empty()).expect("a room with settings");
    let inside = room.inside;
    sim.set_position(sim.state.player.unwrap(), inside);
    (0..60).for_each(|_| sim.step(&InputFrame::default()));
    assert_ne!(params::to_map(&mut ConfigRoot(&mut sim.config)), before, "the room changes something");
    let within = params::to_map(&mut ConfigRoot(&mut sim.config));
    let later = sim.state.tick;
    assert!(sim.rewind_to(tick));
    assert_eq!(params::to_map(&mut ConfigRoot(&mut sim.config)), before);
    // (Forward again: the step into the room was a tool's, not an input, so by hand.)
    sim.set_position(sim.state.player.unwrap(), inside);
    while sim.state.tick < later {
        sim.step(&InputFrame::default());
    }
    assert_eq!(params::to_map(&mut ConfigRoot(&mut sim.config)), within);
}

#[test]
fn a_level_drawn_differently_is_another_world() {
    let a = Sim::new("starter", 1).unwrap();
    let mut b = Sim::new("starter", 1).unwrap();
    let hash = a.state_hash();
    assert_eq!(b.state_hash(), hash);
    let chunk = b.state.statics.chunks.values_mut().next().unwrap();
    std::sync::Arc::make_mut(chunk).blocks[3].min.x += 1.0;
    assert_ne!(b.state_hash(), hash);
}

#[test]
fn a_party_goes_back_in_time_together_and_replays() {
    let mut sim = Sim::new("round/wanderer", 4).unwrap();
    sim.step(&InputFrame::default());
    sim.join(1, "kestrel");
    sim.set_party_level(1, 3);
    sim.join(2, "ysolde");
    let steer = |k: u32| InputFrame { move_dir: Vec2::from_angle(k as f32 * 0.05), ..Default::default() };
    let mut at = Vec::new();
    for k in 0..90 {
        sim.steer(1, steer(k));
        sim.steer(2, steer(200 - k));
        if k == 60 {
            sim.leave(2);
        }
        at.push((sim.state.tick, sim.state_hash()));
        sim.step(&steer(100 + k));
    }
    at.push((sim.state.tick, sim.state_hash()));
    assert_eq!(replay(&sim).state_hash(), sim.state_hash());
    // Back to before the third player left, to the start of their play, and to the end again.
    for k in [57, 13, 40, 90] {
        assert!(sim.rewind_to(at[k].0));
        assert_eq!(sim.state_hash(), at[k].1, "after {k} steps");
    }
    // Another way from the middle: that is what is recorded then.
    assert!(sim.rewind_to(at[30].0));
    sim.commit_rewind();
    sim.steer(1, steer(0));
    (0..25).for_each(|_| sim.step(&InputFrame::default()));
    let end = (sim.state.tick, sim.state_hash());
    assert_eq!(replay(&sim).state_hash(), end.1);
    assert!(sim.rewind_to(at[20].0) && sim.rewind_to(end.0));
    assert_eq!(sim.state_hash(), end.1);
}

/// Back to the tick a tool did something at is to the world after it did: what is played from there is
/// recorded with it, and replays.
#[test]
fn going_back_to_what_a_tool_did_keeps_it() {
    for scene in ["level/1", "starter"] {
        let mut sim = Sim::new(scene, 1).unwrap();
        walk(&mut sim, 27);
        let id = sim.state.player.unwrap();
        let to = sim.state.entities.get(id).unwrap().pos + glam::Vec3::new(1.5, 0.3, 0.0);
        sim.set_position(id, to);
        let (tick, moved) = (sim.state.tick, sim.state_hash());
        walk(&mut sim, 30);
        assert!(sim.rewind_to(tick));
        assert_eq!(sim.state_hash(), moved, "{scene}: it has been moved");
        sim.commit_rewind();
        walk(&mut sim, 12);
        assert_eq!(replay(&sim).state_hash(), sim.state_hash(), "{scene}");
        let end = (sim.state.tick, sim.state_hash());
        assert!(sim.rewind_to(10) && sim.rewind_to(end.0));
        assert_eq!(sim.state_hash(), end.1, "{scene}: and there and back again");
    }
}

/// A bot goes on from a saved level as it would have without.
#[test]
fn a_saved_level_is_taken_up_as_it_was_left() {
    let mut a = Sim::new("level/1", 1).unwrap();
    let mut bot = pav_core::arpg::bot::Bot::default();
    for _ in 0..240 {
        let i = bot.input(&a);
        a.step(&i);
    }
    let mut b = Sim::new("level/1", 1).unwrap();
    b.load_bytes(&a.state_bytes().unwrap()).unwrap();
    let play = |sim: &mut Sim| {
        let mut bot = pav_core::arpg::bot::Bot::default();
        for _ in 0..240 {
            let i = bot.input(sim);
            sim.step(&i);
        }
        sim.state_hash()
    };
    assert_eq!(play(&mut a), play(&mut b));
}

#[test]
fn what_was_not_possible_has_not_been() {
    let mut sim = Sim::new("level/1", 1).unwrap();
    walk(&mut sim, 20);
    let (hash, speed) = (sim.state_hash(), sim.config.movement.speed);
    let before = sim.before();
    let id = sim.state.player.unwrap();
    sim.set_position(id, glam::Vec3::new(3.0, 1.0, 0.0));
    set(&mut sim, "movement.speed", 1.0);
    sim.state.game = None;
    sim.undo(before);
    assert_eq!((sim.state_hash(), sim.config.movement.speed), (hash, speed));
    walk(&mut sim, 20);
    assert_eq!(replay(&sim).state_hash(), sim.state_hash());
    // A setting changed before that is still to be recorded, though what failed had noticed it.
    set(&mut sim, "movement.speed", 2.5);
    let before = sim.before();
    sim.tuned();
    sim.undo(before);
    walk(&mut sim, 20);
    assert_eq!(replay(&sim).state_hash(), sim.state_hash());
}

#[test]
fn a_saved_hero_and_a_teleport_are_in_the_replay() {
    let mut old = Sim::new("town", 1).unwrap();
    old.state.game.as_mut().unwrap().hero.level = 9;
    let hero = old.state.game.as_ref().unwrap().hero.clone();
    let mut sim = Sim::new("level/2", 3).unwrap();
    sim.load_hero(hero);
    walk(&mut sim, 20);
    let (id, start) = (sim.state.player.unwrap(), sim.state.spawn);
    sim.set_position(id, start);
    walk(&mut sim, 20);
    let again = replay(&sim);
    assert_eq!(again.state.game.as_ref().unwrap().hero.level, 9);
    assert_eq!(again.state_hash(), sim.state_hash());
}

#[test]
fn the_next_scene_gets_what_was_tuned_and_keeps_its_own_settings() {
    let mut plaza = Sim::new("world", 1).unwrap();
    walk(&mut plaza, 5);
    set(&mut plaza, "bombs.throw_range", 3.0);
    let level = Sim::new("level/1", 1).unwrap();
    let mut next = Sim::new("level/1", 1).unwrap();
    next.retune(&plaza.tuned());
    assert_eq!(next.config.bombs.throw_range, 3.0);
    assert_eq!(next.config.movement.speed, level.config.movement.speed, "Shardfall's own");
    assert_ne!(next.config.movement.speed, plaza.config.movement.speed);
    next.reset().unwrap();
    assert_eq!(next.config.bombs.throw_range, 3.0);
}

#[test]
fn what_was_tuned_later_stays_after_going_back_and_is_recorded() {
    let mut sim = Sim::new("starter", 1).unwrap();
    walk(&mut sim, 60);
    set(&mut sim, "movement.speed", 2.0);
    walk(&mut sim, 20);
    assert!(sim.rewind_to(40));
    sim.commit_rewind();
    walk(&mut sim, 15);
    assert_eq!(sim.config.movement.speed, 2.0);
    assert_eq!(replay(&sim).state_hash(), sim.state_hash());
}

/// Numbers have two zeros, equal to each other. A copy of the world that has been told the one and a copy that has been
/// told the other are one world: a hero who walks straight up by either dodges the same way.
#[test]
fn two_zeros_make_one_world() {
    let play = |zero: f32| {
        let mut sim = Sim::new("level/1", 11).unwrap();
        let down = InputFrame { move_dir: glam::Vec2::Y, ..Default::default() };
        let up = InputFrame { move_dir: glam::Vec2::new(zero, -0.95), ..Default::default() };
        let still = InputFrame { move_dir: glam::Vec2::splat(zero), ..Default::default() };
        // (Round from looking down, and then a dodge from standing: that goes where he looks.)
        let dodge = InputFrame { pressed: pav_core::input::buttons::DODGE, held: pav_core::input::buttons::DODGE, ..still };
        (0..20).for_each(|_| sim.step(&down));
        (0..40).for_each(|_| sim.step(&up));
        (0..5).for_each(|_| sim.step(&still));
        sim.step(&dodge);
        let mut bot = pav_core::arpg::bot::Bot::default();
        for _ in 0..600 {
            let input = bot.input(&sim);
            sim.step(&input);
        }
        sim.state_hash()
    };
    assert_eq!(play(0.0), play(-0.0));
}

/// Back to before the settings were changed: what was played then is played as it was, and a recording from there on
/// comes to the same.
#[test]
fn going_back_past_a_change_of_settings_is_recorded_as_it_was() {
    for back in [31, 20, 45] {
        let mut sim = Sim::new("starter", 3).unwrap();
        let walk = InputFrame { move_dir: glam::Vec2::new(0.0, -1.0), ..Default::default() };
        (0..40).for_each(|_| sim.step(&walk));
        let there = |sim: &Sim| sim.feet(sim.state.player.unwrap()).unwrap();
        sim.config.movement.speed *= 2.0;
        let fast = sim.config.movement.speed;
        (0..10).for_each(|_| sim.step(&walk));
        assert!(sim.rewind_to(back));
        sim.commit_rewind();
        assert_eq!(sim.config.movement.speed, fast, "from here on it is as tuned");
        let here = there(&sim);
        (0..15).for_each(|_| sim.step(&walk));
        let again = replay(&sim);
        assert_eq!(again.state_hash(), sim.state_hash(), "back to {back}, {here}");
    }
}

/// A recording never stops: one that holds all it may goes on from a state on the way, and is as exact from there.
#[test]
fn a_long_recording_forgets_its_beginning() {
    let mut sim = Sim::new("level/3", 2).unwrap();
    sim.recording_most = 300;
    let mut bot = pav_core::arpg::bot::Bot::default();
    for t in 0..1000 {
        let f = bot.input(&sim);
        sim.step(&f);
        // (What is done to the world besides is in it, in its place.)
        if t % 130 == 0 {
            set(&mut sim, "movement.speed", 5.0 + t as f64 * 0.001);
            let (id, at) = (sim.state.player.unwrap(), sim.player().unwrap().pos);
            sim.set_position(id, at + glam::Vec3::new(0.3, -0.85, 0.0));
        }
        if [80, 299, 300, 451, 999].contains(&t) {
            let r = sim.recorded().unwrap();
            assert!(r.ticks() > 150.min(t) && r.ticks() <= 300, "tick {t}: {} are kept", r.ticks());
            assert_eq!(Sim::replay(&r).unwrap().state_hash(), sim.state_hash(), "tick {t}");
        }
    }
}

/// Going on from the very tick a setting was changed at, the change stays in what is remembered.
#[test]
fn a_change_at_the_tick_one_goes_back_to_stays() {
    let mut sim = Sim::new("starter", 1).unwrap();
    walk(&mut sim, 20);
    set(&mut sim, "movement.speed", 9.0);
    walk(&mut sim, 10);
    assert!(sim.rewind_to(20));
    sim.commit_rewind();
    let there = walk(&mut sim, 5);
    let hash = sim.state_hash();
    assert!(sim.rewind_to(25));
    assert_eq!((sim.player().unwrap().pos.x, sim.state_hash()), (there, hash));
}

/// Also when one goes back to the very tick it will go on from, and does something else there.
#[test]
fn a_recording_is_cut_where_the_world_was_as_it_is_told() {
    let mut sim = Sim::new("starter", 2).unwrap();
    sim.recording_most = 100;
    walk(&mut sim, 60);
    assert!(sim.rewind_to(50));
    sim.commit_rewind();
    let (id, at) = (sim.state.player.unwrap(), sim.player().unwrap().pos);
    sim.set_position(id, at + glam::Vec3::new(-1.0, -0.85, 0.5));
    walk(&mut sim, 80);
    let r = sim.recorded().unwrap();
    assert!(r.ticks() < 100, "the first half has gone");
    assert_eq!(Sim::replay(&r).unwrap().state_hash(), sim.state_hash());
}
