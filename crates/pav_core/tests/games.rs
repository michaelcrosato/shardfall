//! Games built on the engine (`pav_core::games`): the starter's bot wins on many seeds, the
//! starter can be lost, and a game's state survives snapshot files, rewind and replays like
//! the rest of the simulation. Copy these tests for a new game.

use glam::{Vec2, Vec3};
use pav_core::clips::Motion;
use pav_core::games::{GAMES, Outcome, sweep};
use pav_core::room::RoomDef;
use pav_core::{InputFrame, Sim, SimState};

#[test]
fn the_starter_bot_wins_on_ten_seeds() {
    for run in sweep("starter", 1..=10, 60 * 60, |_| Ok(())).unwrap() {
        let status = run.sim.play().unwrap().status(&run.sim);
        assert_eq!(run.outcome, Outcome::Won, "seed {}, {} ticks: {status}", run.seed, run.ticks);
    }
}

#[test]
fn standing_still_gets_caught() {
    let mut sim = Sim::new("starter", 1).unwrap();
    let says = |sim: &mut Sim| sim.frame().hud.screen.unwrap().read();
    assert_eq!(says(&mut sim), ["Shards 0 / 5", "0.0 s"]);
    for _ in 0..60 * 60 {
        sim.step(&InputFrame::default());
    }
    assert_eq!(sim.outcome(), Outcome::Lost);
    let end = says(&mut sim);
    assert_eq!(end[2..], ["menu: Caught!", "1. Try again"]);
}

#[test]
fn the_menu_plays_again_and_the_best_time_is_kept() {
    let mut sim = Sim::new("starter", 2).unwrap();
    sim.state.play.as_mut().unwrap().restore(&serde_json::json!({ "best": 999.0 }));
    assert_eq!(sim.run_bot(60 * 60).0, Outcome::Won);
    let kept = sim.play().unwrap().keep().unwrap();
    assert!(kept["best"].as_f64().unwrap() < 999.0, "{kept}");
    let tick = sim.state.tick;
    let mut again = InputFrame::default();
    again.raw.choice = 1;
    sim.step(&again);
    assert_eq!(sim.outcome(), Outcome::Playing);
    assert_eq!(sim.state.tick, tick + 1, "time goes on, so rewind and replays do too");
    assert_eq!(sim.play().unwrap().keep().unwrap(), kept, "and what it keeps");
    // The replay plays both games to the same end.
    (0..200).for_each(|_| {
        let f = sim.bot_input();
        sim.step(&f)
    });
    let mut copy = Sim::new("starter", 2).unwrap();
    copy.state.play.as_mut().unwrap().restore(&serde_json::json!({ "best": 999.0 }));
    sim.recording.iter().for_each(|f| copy.step(f));
    assert_eq!(copy.state_hash(), sim.state_hash());
}

#[test]
fn snapshots_rewind_and_replays_are_exact() {
    let mut sim = Sim::new("starter", 3).unwrap();
    for _ in 0..240 {
        let f = sim.bot_input();
        sim.step(&f);
    }
    // A snapshot file (CBOR) restores the game, and both copies then play on the same.
    let mut bytes = Vec::new();
    ciborium::into_writer(&sim.snapshot(), &mut bytes).unwrap();
    let state: SimState = ciborium::from_reader(bytes.as_slice()).unwrap();
    let mut copy = Sim::new("starter", 3).unwrap();
    copy.restore(state);
    assert_eq!(copy.state_hash(), sim.state_hash());
    for _ in 0..240 {
        let (a, b) = (sim.bot_input(), copy.bot_input());
        sim.step(&a);
        copy.step(&b);
    }
    assert_eq!(copy.state_hash(), sim.state_hash());

    let (tick, hash) = (sim.state.tick, sim.state_hash());
    assert!(sim.rewind_to(tick - 90));
    assert!(sim.rewind_to(tick));
    assert_eq!(sim.state_hash(), hash);

    let mut again = Sim::new("starter", 3).unwrap();
    for f in sim.recording.iter() {
        again.step(f);
    }
    assert_eq!(again.state_hash(), hash);
}

/// Four in one world (`Game::SEATS`), each played by the bot from their own screen.
#[test]
fn the_starter_is_played_together() {
    for seed in 1..=5 {
        let mut sim = Sim::new("starter", seed).unwrap();
        (1..4).for_each(|seat| sim.join(seat, ""));
        sim.join(4, "");
        assert_eq!(sim.players().iter().map(|p| p.seat).collect::<Vec<_>>(), [0, 1, 2, 3], "it seats four");
        let mut ticks = 0;
        while sim.outcome() == Outcome::Playing && ticks < 60 * 60 {
            let inputs = sim.bots();
            sim.step_all(&inputs);
            ticks += 1;
        }
        let status = sim.play().unwrap().status(&sim);
        assert_eq!(sim.outcome(), Outcome::Won, "seed {seed}: {status}");
        let shards: u64 = status["players"].as_array().unwrap().iter().map(|p| p["shards"].as_u64().unwrap()).sum();
        assert_eq!(shards, status["total"].as_u64().unwrap(), "each shard is somebody's");
        assert!(sim.play().unwrap().keep().is_none(), "the best time is one player's alone");
    }
}

/// Every copy of a shared world steps the same inputs: whose screen it is changes nothing in
/// it, a player who goes goes from all, and the recording plays all of it again.
#[test]
fn copies_of_a_shared_world_stay_one() {
    let build = |viewer| {
        let mut sim = Sim::new("starter", 4).unwrap();
        (1..3).for_each(|seat| sim.join(seat, ""));
        sim.viewer = Some(viewer);
        sim
    };
    let (mut a, mut b) = (build(0), build(2));
    for tick in 0..500 {
        if tick == 200 {
            // The first player goes: the next is the first from then on.
            a.leave(0);
            b.leave(0);
        }
        let inputs = a.bots();
        a.step_all(&inputs);
        b.step_all(&inputs);
        assert_eq!(a.world_hash(), b.world_hash(), "tick {tick}");
    }
    assert_eq!(a.players().iter().map(|p| p.seat).collect::<Vec<_>>(), [1, 2]);
    assert_eq!(b.me(), b.character_of(2));
    assert_eq!(a.state_hash(), Sim::replay(&a.recording).unwrap().state_hash());
}

/// Nobody gets lost: a taken seat, one that was never there, the last one, and a game played
/// again leave everyone who plays, and the game, where they are.
#[test]
fn everyone_stays_who_is_there() {
    let mut sim = Sim::new("starter", 2).unwrap();
    let seats = |sim: &Sim| sim.players().iter().map(|p| p.seat).collect::<Vec<_>>();
    sim.join(0, "");
    sim.leave(3);
    sim.leave(0);
    assert!(sim.play().is_some() && seats(&sim) == [0], "the last one stays");
    (1..3).for_each(|seat| sim.join(seat, ""));
    sim.join(2, "");
    assert_eq!(seats(&sim), [0, 1, 2]);
    assert_eq!(sim.run_bot(60 * 60).0, Outcome::Won);
    let mut again = InputFrame::default();
    again.raw.choice = 1;
    sim.step_all(&[(2, again)]);
    assert_eq!((sim.outcome(), seats(&sim)), (Outcome::Playing, vec![0, 1, 2]), "any of them plays again, with all");
    assert_eq!(sim.run_bot(60 * 60).0, Outcome::Won);
}

/// Against each other nobody can end the match by getting caught: the lives are not in it, the
/// shards are, each player's own.
#[test]
fn playing_against_each_other_nobody_is_out() {
    let mut sim = Sim::new("starter", 5).unwrap();
    sim.state.players.versus = true;
    sim.join(1, "");
    // Player 1 walks into the slimes again and again.
    let game = |sim: &Sim| sim.play().unwrap().get::<pav_core::games::starter::Starter>().unwrap().clone();
    for _ in 0..12 {
        let slime = game(&sim).slimes[0];
        let (at, me) = (sim.feet(slime).unwrap(), sim.players()[1].id);
        sim.set_position(me, at);
        sim.run(150, &InputFrame::default());
    }
    assert_eq!(sim.outcome(), Outcome::Playing, "the match goes on");
    let (outcome, _) = sim.run_bot(60 * 60);
    assert_eq!(outcome, Outcome::Won, "until every shard is taken");
    let total: f64 = sim.scores().iter().map(|s| s.1).sum();
    assert_eq!(total as usize, game(&sim).total, "each shard counts for one: {:?}", sim.scores());
}

/// A second place beside the level: everybody goes, only that place is there, and both keep what
/// happened in them.
#[test]
fn a_game_goes_between_its_places() {
    let cellar = r##"name = "Cellar"
entrance = { at = [3, 5], facing = "south" }
[params]
"movement.speed" = 2.5
[layout]
origin = [-3.0, 0.0, -3.0]
[[layout.layer]]
map = """
########
#......#
#.D....#
#......#
#......#
###..###
"""
[layout.legend."."]
blocks = [{ y0 = -0.5, y1 = 0, color = "#555555" }]
[layout.legend."D"]
marker = "door"
blocks = [{ y0 = -0.5, y1 = 0, color = "#555555" }]
[layout.legend."#"]
blocks = [{ y0 = -0.5, y1 = 2, color = "#777777" }]
[[object]]
name = "barrel"
pos = [5.5, 0.5, 3.5]
shape = { type = "box", half = [0.3, 0.3, 0.3] }
body = "dynamic"
"##;
    let mut sim = Sim::new("starter", 3).unwrap();
    sim.add_set("cellar", pav_core::room::RoomDef::parse(cellar).unwrap());
    sim.join(1, "");
    sim.run(60, &InputFrame::default());
    let ids = |sim: &Sim| sim.state.entities.iter().map(|e| e.id).collect::<Vec<_>>();
    let players: Vec<_> = sim.players().iter().map(|p| p.id).collect();
    let (above, speed) = (ids(&sim), sim.config.movement.speed);
    assert_eq!(sim.set(), "starter");
    assert!(!sim.enter_set("attic", ""), "no such place");

    assert!(sim.enter_set("cellar", "door"));
    sim.run(30, &InputFrame::default());
    let door = pav_core::scenes::markers(&sim, "door")[0];
    for id in &players {
        let at = sim.feet(*id).unwrap();
        assert!(at.distance(door) < 1.3 && at.y.abs() < 0.1, "everybody stands by the door: {at}");
    }
    assert_eq!((sim.set(), sim.config.movement.speed), ("cellar", 2.5));
    assert!(ids(&sim).iter().all(|id| players.contains(id) || !above.contains(id)), "nothing of the level is here");
    assert_eq!(sim.frame().scenery.unwrap().key, "cellar", "its camera and light hold");
    // Something happens here: a thing is pushed, another put down.
    let barrel = sim.state.entities.find("barrel").unwrap().id;
    let moved = door + Vec3::new(2.0, 0.4, 2.0);
    sim.set_position(barrel, moved);
    let coin = sim.spawn(pav_core::entity::Spawn::new("coin", door + Vec3::Y));
    // (Long enough for a snapshot: what a test puts there by hand is not in the recorded history.)
    sim.run(90, &InputFrame::default());
    let moved = sim.state.entities.get(barrel).unwrap().pos;
    // Somebody lives here.
    let keeper = sim.spawn_character("keeper", door + Vec3::new(3.0, 0.0, 1.0));
    sim.run(30, &InputFrame::default());
    let stands = sim.feet(keeper).unwrap();
    let (tick, hash) = (sim.state.tick, sim.state_hash());
    sim.run(1, &InputFrame::default());

    assert!(sim.enter_set("starter", ""));
    sim.run(30, &InputFrame::default());
    assert!(sim.feet(keeper).is_none(), "the keeper stays behind");
    assert_eq!((ids(&sim), sim.config.movement.speed), (above.clone(), speed), "the level as it was left");
    assert!(sim.enter_set("cellar", ""));
    sim.run(1, &InputFrame::default());
    let at = sim.state.entities.get(barrel).expect("the barrel is still here").pos;
    assert!(Vec3::new(at.x - moved.x, 0.0, at.z - moved.z).length() < 0.1, "where it was pushed: {at}");
    assert!(sim.state.entities.get(coin).is_some());
    assert!(sim.feet(keeper).is_some_and(|f| f.distance(stands) < 0.05), "and is where they were");
    // Time goes back over the doors and on through them again, exactly.
    let (end, last) = (sim.state.tick, sim.state_hash());
    assert!(sim.rewind_to(tick));
    assert_eq!((sim.set(), sim.state_hash()), ("cellar", hash));
    assert!(sim.rewind_to(end));
    assert_eq!((sim.set(), sim.state_hash()), ("cellar", last));
    // A place that sleeps is part of the world: two that differ only there are two worlds, and nobody is told they are one.
    let kept = sim.state_bytes().unwrap();
    let left = |sim: &mut Sim, by: f32| {
        sim.load_bytes(&kept).unwrap();
        let at = sim.feet(keeper).unwrap();
        sim.set_position(keeper, at + Vec3::X * by);
        assert!(sim.enter_set("starter", ""));
        sim.state_hash()
    };
    assert_eq!(left(&mut sim, 0.5), left(&mut sim, 0.5));
    assert_ne!(left(&mut sim, 0.5), left(&mut sim, 0.0));
}

/// A thing somebody carries is where they are, turns with them, comes along into another place, is there on a replay, and
/// lies before them once they let go of it.
#[test]
fn what_is_carried_goes_along() {
    let room = r##"
name = "Cellar"
entrance = { at = [2, 4], facing = "south" }
[[layout.layer]]
map = """
######
#....#
#....#
#....#
##..##
"""
[layout.legend."."]
blocks = [{ y0 = -0.5, y1 = 0, color = "#555555" }]
[layout.legend."#"]
blocks = [{ y0 = -0.5, y1 = 2, color = "#777777" }]
"##;
    let mut sim = Sim::new("starter", 3).unwrap();
    sim.add_set("cellar", pav_core::room::RoomDef::parse(room).unwrap());
    let me = sim.state.player.unwrap();
    let feet = sim.feet(me).unwrap();
    let urn = sim.put("LIB/core/urn", feet + Vec3::X * 3.0, 0.0).unwrap();
    let chest = pav_core::shape::Visual::new(
        pav_core::shape::Shape::Box { half: Vec3::splat(0.3) },
        pav_core::color::Color::hex("#886644"),
    );
    let chest = pav_core::entity::Spawn::new("chest", feet + Vec3::new(-2.0, 0.4, 0.0)).visual(chest);
    let chest = sim.spawn(chest.body(pav_core::entity::BodyKind::Dynamic));
    sim.carry(me, urn, Vec3::new(0.4, 1.0, 0.5));
    sim.carry(me, chest, Vec3::new(0.0, 1.9, 0.0));
    sim.run(20, &InputFrame { move_dir: Vec2::X, ..Default::default() });
    let held = |sim: &Sim, item| sim.state.entities.get(item).unwrap().pos - sim.feet(me).unwrap();
    // Looking along +X, ahead is +X and their right is +Z.
    assert!((held(&sim, urn) - Vec3::new(0.5, 1.0, 0.4)).length() < 0.05, "{}", held(&sim, urn));
    assert!(sim.enter_set("cellar", ""));
    sim.run(20, &InputFrame::default());
    assert_eq!(sim.carrier(urn), Some(me));
    assert!(held(&sim, urn).length() < 1.3 && (held(&sim, chest).y - 1.9).abs() < 0.05, "both came along");
    assert_eq!(sim.let_go(urn), Some(me));
    sim.let_go(chest);
    sim.run(60, &InputFrame::default());
    assert!(held(&sim, urn).y.abs() < 0.05 && (held(&sim, chest).y - 0.3).abs() < 0.08, "on the ground");
    let lies = sim.state.entities.get(urn).unwrap().pos;
    assert!(sim.enter_set("starter", "") && sim.state.entities.get(urn).is_none(), "what was put down stays");
    assert!(sim.enter_set("cellar", "") && sim.state.entities.get(urn).unwrap().pos.distance(lies) < 0.01);
}

/// Two who carry each other would be nowhere, a prop put down stands on the floor and not in a wall, a friend can be carried,
/// what somebody has who falls asleep with their place is theirs when it wakes, and of whoever is gone it lies on the ground.
#[test]
fn what_is_carried_ends_up_somewhere() {
    use pav_core::entity::{BodyKind, Spawn};
    let plan = r##"
name = "Yard"
entrance = { at = [3, 6], facing = "south" }
[[layout.layer]]
map = """
########
#......#
#......#
#......#
#......#
#......#
###..###
"""
[layout.legend."."]
blocks = [{ y0 = -0.5, y1 = 0, color = "#555555" }]
[layout.legend."#"]
blocks = [{ y0 = -0.5, y1 = 2, color = "#777777" }]
"##;
    let mut sim = Sim::new("starter", 3).unwrap();
    sim.add_set("yard", pav_core::room::RoomDef::parse(plan).unwrap());
    let me = sim.state.player.unwrap();
    sim.enter_set("yard", "");
    let feet = sim.feet(me).unwrap();
    let at = |sim: &Sim, id| sim.state.entities.get(id).unwrap().pos;
    let npc =
        |sim: &mut Sim, name: &str, at: Vec3| sim.spawn_npc(name, at, 0.0, pav_core::puppet::PuppetDef::default(), None, None);
    let (lamb, guard) = (npc(&mut sim, "Lamb", feet + Vec3::new(1.5, 0.0, -2.0)), npc(&mut sim, "Guard", feet - Vec3::Z * 2.0));
    let rest = |sim: &mut Sim, n| sim.run(n, &InputFrame::default());

    // A character, over the head; then the other way round: the first is put down before.
    sim.carry(me, lamb, Vec3::new(0.0, 1.9, 0.0));
    rest(&mut sim, 30);
    let over = sim.feet(lamb).unwrap() - sim.feet(me).unwrap();
    assert!((over - Vec3::Y * 1.9).length() < 0.02, "{over}");
    sim.carry(lamb, me, Vec3::new(0.0, 1.0, 0.0));
    assert_eq!((sim.carrier(lamb), sim.carrier(me)), (None, Some(lamb)));
    sim.let_go(me);
    sim.carry(me, me, Vec3::Y);
    assert_eq!(sim.carrier(me), None, "nobody has themselves");
    rest(&mut sim, 90);
    let far = at(&sim, me).distance(feet).max(at(&sim, lamb).distance(feet));
    assert!(far < 6.0 && sim.feet(lamb).unwrap().y.abs() < 0.05, "both stand about: {far} m away");

    // A solid prop, put down before a wall.
    let urn = sim.spawn_prop("LIB/core/urn", feet - Vec3::Z * 3.0, glam::Quat::IDENTITY, 1.0, true, None).unwrap();
    sim.run(200, &InputFrame { move_dir: Vec2::NEG_X, ..Default::default() });
    let by_the_wall = sim.feet(me).unwrap();
    sim.carry(me, urn, Vec3::new(0.0, 1.0, 0.4));
    rest(&mut sim, 5);
    assert_eq!(sim.let_go(urn), Some(me));
    let d = at(&sim, urn) - by_the_wall;
    assert!(d.y.abs() < 0.02 && Vec2::new(d.x, d.z).length() < 0.35, "at their feet, on the floor: {d}");

    // A guard has a crate. Everybody else goes to the other place and comes back.
    let look = pav_core::shape::Visual::new(
        pav_core::shape::Shape::Box { half: Vec3::splat(0.2) },
        pav_core::color::Color::hex("#886644"),
    );
    let load = sim.spawn(Spawn::new("crate", feet - Vec3::Z * 3.0 + Vec3::Y).visual(look).body(BodyKind::Dynamic));
    sim.carry(guard, load, Vec3::new(0.0, 1.2, 0.4));
    rest(&mut sim, 5);
    sim.enter_set("starter", "");
    rest(&mut sim, 60);
    assert_eq!(sim.carrier(load), Some(guard));
    sim.enter_set("yard", "");
    rest(&mut sim, 60);
    let held = at(&sim, load).y - sim.feet(guard).unwrap().y;
    assert!((held - 1.2).abs() < 0.02, "still in their hands: {held}");
    // A friend in their arms goes on without them, on their own feet; who is carried along has with them what they carry.
    sim.carry(guard, me, Vec3::new(0.0, 1.0, 0.6));
    sim.carry(me, lamb, Vec3::new(0.0, 1.9, 0.0));
    let parcel = sim.put("LIB/core/urn", feet, 0.0).unwrap();
    sim.carry(lamb, parcel, Vec3::new(0.0, 0.5, 0.3));
    sim.enter_set("starter", "");
    let from = sim.feet(me).unwrap();
    sim.run(40, &InputFrame { move_dir: Vec2::X, ..Default::default() });
    assert!(sim.carrier(me).is_none() && sim.feet(me).unwrap().distance(from) > 1.0, "they walk");
    assert_eq!((sim.carrier(lamb), sim.carrier(parcel)), (Some(me), Some(lamb)));
    assert!(at(&sim, parcel).distance(sim.feet(lamb).unwrap()) < 1.0, "all three are here");
    sim.let_go(lamb);
    sim.enter_set("yard", "");
    rest(&mut sim, 5);
    sim.despawn(guard);
    rest(&mut sim, 90);
    assert!(sim.carrier(load).is_none() && (at(&sim, load).y - 0.2).abs() < 0.05, "on the floor: {}", at(&sim, load).y);
}

#[test]
fn game_keys_name_one_scene_each() {
    let names = pav_core::scenes::names();
    for g in GAMES {
        assert_eq!(names.iter().filter(|n| *n == g.key).count(), 1, "'{}' is also a scene or room key", g.key);
        assert!(!g.key.contains('/'), "'{}': `<key>/<rest>` passes the rest to the game", g.key);
        assert!(Sim::new(g.key, 1).unwrap().play().is_some_and(|p| p.key() == g.key));
    }
}

/// A level's text is checked by the game that reads it, with no file changed: a misspelled number, one the
/// rules can't be played with, and a good one.
#[test]
fn a_game_says_what_is_wrong_with_its_level() {
    use pav_core::games::try_level;
    let good = include_str!("../src/games/starter.toml");
    assert!(try_level("starter", good).unwrap().is_ok());
    assert!(try_level("nobody", good).is_none() && try_level("starter_2", good).is_none(), "no game reads these");
    let said = |text: String| format!("{:#}", try_level("starter", &text).unwrap().unwrap_err());
    let table = |line: &str| good.replacen("[game]", &format!("[game]\n{line}"), 1);
    let spelled = said(table("slime_speeed = 0.4"));
    assert!(spelled.contains("slime_speeed"), "{spelled}");
    let lives = good.lines().map(|l| if l.starts_with("lives") { "lives = 0" } else { l }).collect::<Vec<_>>().join("\n");
    let none = said(if lives.contains("lives = 0") { lives } else { table("lives = 0") });
    assert!(none.contains("lives = 0"), "{none}");
    assert!(pav_core::Sim::new("starter", 1).is_ok(), "and the game itself is as it was");
}

/// The template where nobody walks: no character, the buttons and spots on the screen are all there is to
/// do, and everything else of a game holds as well (its bot, its end, the recording).
#[test]
fn a_game_where_the_player_only_points() {
    for run in sweep("pairs", 1..=12, 60 * 60, |_| Ok(())).unwrap() {
        assert_eq!(run.outcome, Outcome::Won, "seed {}", run.seed);
    }
    let mut sim = Sim::new("pairs", 4).unwrap();
    assert!(!sim.walks() && sim.player().unwrap().character.is_none());
    let screen = |sim: &mut Sim| sim.frame().hud.screen.unwrap();
    assert!(screen(&mut sim).points, "the pad goes from one to the next, and a finger is no stick");
    let take = |sim: &mut Sim, id: u16| {
        let mut f = InputFrame::default();
        f.raw.taken = id;
        sim.step(&f);
    };
    // Whoever remembers nothing runs out of looks.
    let mut next = 0;
    while sim.outcome() == Outcome::Playing {
        let spots: Vec<u16> = screen(&mut sim).buttons.iter().filter(|b| b.ground.is_some()).map(|b| b.id).collect();
        take(&mut sim, spots[next % spots.len()]);
        next += 1;
        sim.run(6, &InputFrame::default());
        assert!(next < 2000);
    }
    assert_eq!(sim.outcome(), Outcome::Lost);
    assert_eq!(screen(&mut sim).read().last().unwrap(), "1. Try again");
    assert_eq!(Sim::replay(&sim.recording).unwrap().state_hash(), sim.state_hash());
}

/// A new game's player has empty hands: the engine's bombs are its demo's, and a level can ask for them.
#[test]
fn nobody_throws_bombs_in_a_game_that_did_not_ask() {
    use pav_core::input::buttons::USE;
    let things = |weapon: &str| {
        let mut sim = Sim::new("starter", 1).unwrap();
        if !weapon.is_empty() {
            let v = pav_core::params::ParamValue::Text(weapon.into());
            pav_core::params::set(&mut pav_core::world::ConfigRoot(&mut sim.config), "bombs.weapon", v).unwrap();
        }
        sim.step(&InputFrame { pressed: USE, held: USE, ..Default::default() });
        sim.run(3, &InputFrame::default());
        sim.state.entities.iter().filter(|e| e.name == "bomb").count()
    };
    assert_eq!((things(""), things("bombs")), (0, 1));
}

/// Settings in a level read as paths or as tables, which is how TOML is mostly written.
#[test]
fn a_levels_settings_can_be_tables() {
    let room = |view: &str| {
        let text = format!(
            "name = \"x\"\nentrance = {{ at = [0, 0], facing = \"south\" }}\n{view}\n[[layout.layer]]\nmap = \".\"\n[layout.legend.\".\"]\n"
        );
        pav_core::room::RoomDef::parse(&text).unwrap().view
    };
    let paths = room("[view]\nbloom = 0.5\n\"light.sun_elevation\" = 38.0");
    assert_eq!(room("[view]\nbloom = 0.5\n[view.light]\nsun_elevation = 38.0"), paths);
    assert_eq!(paths.len(), 2);
}

/// A mistake in a level says what was meant: the template's own line for that field.
#[test]
fn a_level_with_a_mistake_is_told_the_right_form() {
    let level = |top: &str, cell: &str| {
        let text = format!("{top}\n[layout]\n[[layout.layer]]\ny = 0\nmap = \"S.\"\n[layout.legend.S]\n{cell}\n");
        RoomDef::parse(&text).map(|_| ()).unwrap_err()
    };
    let e = level("entrance = [2, 2]", "marker = \"player\"");
    assert!(e.contains("entrance = { at = [5, 9], facing = \"south\" }"), "{e}");
    let e = level("", "marker = \"player\"\nblocks = [{ y0 = -0.5, y1 = \"0\" }]");
    assert!(e.contains("_template.toml has: blocks = [{"), "{e}");
    let e = level("", "blocks = [{ y0 = -0.5, y1 = 0 }]");
    assert!(e.contains("marker = \"player\""), "nowhere to begin: {e}");
    // With a start, or with nobody to start, a level needs no way in.
    for top in ["", "player = false"] {
        let cell = if top.is_empty() { "marker = \"player\"" } else { "marker = \"stone\"" };
        let text = format!("{top}\n[layout]\n[[layout.layer]]\ny = 0\nmap = \"S.\"\n[layout.legend.S]\n{cell}\n");
        RoomDef::parse(&text).unwrap();
    }
}

/// A clip on a character: once and on by itself, held at its end, round and round; an unknown one is refused.
#[test]
fn a_game_plays_clips_on_its_characters() {
    let mut sim = Sim::new("starter", 1).unwrap();
    let at = sim.feet(sim.state.player.unwrap()).unwrap() + Vec3::new(1.5, 0.0, 0.0);
    let id = sim.spawn_npc("guide", at, 0.0, Default::default(), None, None);
    let playing = |sim: &Sim| {
        let a = &sim.state.entities.get(id).unwrap().character.as_ref().unwrap().anim;
        (a.clip != 0, a.clip_w)
    };
    let idle = InputFrame::default();
    let secs = sim.play_clip(id, "CMU/Wave_Hello", Motion::Once).unwrap();
    assert!((0.3..12.0).contains(&secs), "{secs} s");
    sim.run(12, &idle);
    assert_eq!(playing(&sim), (true, 1.0));
    sim.run((secs * 60.0) as u64 + 20, &idle);
    assert_eq!(playing(&sim), (false, 0.0), "over, and on as before");
    for how in [Motion::Hold, Motion::Loop] {
        sim.play_clip(id, "CMU/Wave_Hello", how).unwrap();
        sim.run((secs * 60.0) as u64 * 2 + 60, &idle);
        assert_eq!(playing(&sim), (true, 1.0), "{how:?}");
        sim.stop_clip(id);
        sim.run(30, &idle);
        assert_eq!(playing(&sim), (false, 0.0));
    }
    assert_eq!(sim.play_clip(id, "NOBODY/HasThis", Motion::Once), None);
    assert_eq!(sim.play_clip(pav_core::EntityId(9999), "CMU/Wave_Hello", Motion::Once), None);
}

/// Over the shoulder: behind and beside the head, and no further than a wall leaves room for.
#[test]
fn a_camera_over_the_shoulder_stays_out_of_walls() {
    let mut sim = Sim::new("starter", 1).unwrap();
    sim.run(5, &InputFrame::default());
    let me = sim.state.player.unwrap();
    let eye = |sim: &Sim, yaw: f32| sim.over_shoulder(me, yaw, 0.0, 2.6, 0.6).eye - sim.feet(me).unwrap();
    // Looking north (-z): south of the head, and east of it.
    let at = eye(&sim, 0.0);
    assert!((at - Vec3::new(0.6, 1.5, 2.6)).length() < 0.1, "{at}");
    // (Over a low wall it may look.) Backed up against a high one, as near as that is, and this side of it.
    let mut sim = Sim::new("level/1", 1).unwrap();
    let me = sim.state.player.unwrap();
    sim.run(300, &InputFrame { move_dir: glam::Vec2::new(0.0, 1.0), ..Default::default() });
    let c = sim.over_shoulder(me, 0.0, 0.0, 2.6, 0.0);
    let at = c.eye - sim.feet(me).unwrap();
    assert!((0.0..1.0).contains(&at.z), "{at}");
    assert!(sim.raycast(c.eye, Vec3::NEG_Z, 0.1, None).is_none(), "not inside it");
}

/// A shot that doesn't throw back leaves who it hits walking, and the next one counts as well; and what is made
/// to last a moment is gone after it.
#[test]
fn light_shots_all_count_and_short_lived_things_go() {
    use pav_core::projectile::{Projectile, Team};
    let hits = |knockback: f32| {
        let mut sim = Sim::new("starter", 1).unwrap();
        let at = Vec3::new(3.0, 0.0, 3.0);
        let id = sim.spawn_npc("raider", at, 0.0, Default::default(), None, None);
        let mut n = 0;
        for _ in 0..10 {
            let feet = sim.feet(id).unwrap();
            sim.state.projectiles.spawn(Projectile {
                pos: feet + Vec3::new(-1.0, 1.0, 0.0),
                vel: Vec3::X * 20.0,
                radius: 0.1,
                life: 1.0,
                color: pav_core::Color::WHITE,
                knockback,
                gravity: 0.0,
                owner: None,
                team: Team::Enemy,
                damage: 1.0,
            });
            for _ in 0..6 {
                sim.step(&InputFrame::default());
                let struck = |e: &&pav_core::SimEvent| matches!(e, pav_core::SimEvent::Hit { target: Some(t), .. } if *t == id);
                n += sim.drain_events().iter().filter(struck).count();
            }
        }
        (n, sim.feet(id).unwrap().distance(at))
    };
    let (light, moved) = hits(0.0);
    assert!(light == 10 && moved < 0.3, "{light} of 10 counted, {moved} m off");
    let (hard, _) = hits(5.0);
    assert!(hard < 4, "{hard}: thrown back, and safe for a moment");

    let mut sim = Sim::new("starter", 1).unwrap();
    let puff = sim.spawn(pav_core::Spawn::new("puff", Vec3::Y).lasting(0.5));
    sim.run(28, &InputFrame::default());
    assert!(sim.state.entities.get(puff).is_some());
    sim.run(4, &InputFrame::default());
    assert!(sim.state.entities.get(puff).is_none());
}

/// Two ticks of a player who is behind made one: what they did in either is done, and two deeds take two ticks.
#[test]
fn late_ticks_are_joined_without_losing_a_deed() {
    use pav_core::games::players::joined;
    use pav_core::input::buttons;
    let walk = InputFrame { move_dir: Vec2::X, ..Default::default() };
    let press = |b: u32, x: f32| InputFrame { pressed: b, held: b, aim: Some(Vec3::X * x), ..Default::default() };
    let (fire, slash) = (press(buttons::SECONDARY, 5.0), press(buttons::PRIMARY, 1.0));
    assert!(joined(&fire, &slash).is_none(), "one after the other");
    let both = joined(&fire, &walk).unwrap();
    assert_eq!((both.pressed, both.aim), (fire.pressed, fire.aim), "the press with its aim");
    let dodge = InputFrame { move_dir: Vec2::X, ..press(buttons::DODGE, 0.0) };
    let both = joined(&dodge, &InputFrame::default()).unwrap();
    assert_eq!((both.pressed, both.move_dir), (buttons::DODGE, Vec2::X), "a dodge goes the way they were going");
    assert_eq!(joined(&walk, &slash).unwrap().pressed, slash.pressed);
    let (mut turn, mut pick) = (InputFrame::default(), InputFrame::default());
    (turn.raw.look, pick.raw.look, pick.raw.taken) = (Vec2::new(0.1, 0.0), Vec2::new(0.2, 0.1), 12);
    let both = joined(&turn, &pick).unwrap();
    assert!((both.raw.look - Vec2::new(0.3, 0.1)).length() < 1e-6 && both.raw.taken == 12, "the whole turn, and the pick");
    let mut choice = InputFrame::default();
    choice.raw.choice = 2;
    assert!(joined(&pick, &choice).is_none());
}
