//! Trials (`arpg::trials`, game/trials.toml): every copy builds the same one from the round's
//! seed, its goal decides it, every one can be reached in its time by playing it (the bot
//! does), a run at the hourglass goes on until three are missed, and 52in1's page names them all.

use pav_core::arpg::bot::Bot;
use pav_core::arpg::data::data;
use pav_core::arpg::trials::{Goal, Kind, MISSES, TrialView, trial_sim};
use pav_core::input::buttons;
use pav_core::{InputFrame, Sim};

fn trial(sim: &Sim) -> TrialView {
    let g = sim.state.game.as_ref().unwrap();
    g.trial.as_ref().unwrap().view(g)
}

/// The bot's try at a trial: what it came to, and the seconds it took.
fn attempt(id: &str, seed: u64) -> (TrialView, f32) {
    let mut sim = Sim::new(&format!("trial/{id}"), seed).unwrap();
    let mut bot = Bot::default();
    let mut ticks = 0u32;
    while !trial(&sim).over && ticks < 60 * 610 {
        let f = bot.input(&sim);
        sim.step(&f);
        ticks += 1;
    }
    (trial(&sim), ticks as f32 / 60.0)
}

#[test]
fn every_copy_builds_the_same_trial_and_none_is_decided_before_play() {
    for t in &data().trials {
        let scene = format!("trial/{}", t.id);
        let mut a = Sim::new(&scene, 77).unwrap();
        let mut b = Sim::new(&scene, 77).unwrap();
        for _ in 0..30 {
            a.step(&InputFrame::default());
            b.step(&InputFrame::default());
        }
        assert_eq!(a.state_hash(), b.state_hash(), "{} differs between copies", t.id);
        let v = trial(&a);
        assert!(!v.over && v.outcome.is_none(), "{} decided before play", t.id);
        assert!(v.left < v.seconds && v.left > v.seconds - 1.0, "{}: the clock runs with play", t.id);
        assert!(v.score < v.target && v.target > 0, "{}: {} of {}", t.id, v.score, v.target);
        assert!(v.label().chars().count() <= 24, "{}: a label is at most 24 letters", t.id);
        assert!(!v.title().contains("trial."), "{}: its goal is a line, {}", t.id, v.title());
        let g = a.state.game.as_ref().unwrap();
        assert!(!v.stage || g.spots.is_empty(), "{}: no way out of a stage", t.id);
    }
}

#[test]
fn both_sides_of_a_mirrored_stage_come_up() {
    let marks: Vec<f32> =
        (1..=12).map(|seed| trial(&Sim::new("trial/wind-ride", seed).unwrap()).mark.unwrap().x.signum()).collect();
    assert!(marks.contains(&1.0) && marks.contains(&-1.0), "{marks:?}");
}

/// Every moment can be done in its time, on most seeds (52in1: "most players reach it on their
/// first try, but not nearly all"; the bot stands in for a player who knows what to do).
#[test]
fn every_moment_can_be_done_in_its_time() {
    let mut out = Vec::new();
    for t in data().trials.iter().filter(|t| t.kind == Kind::Moment) {
        let tries: Vec<(TrialView, f32)> = (1..=8).map(|seed| attempt(&t.id, seed)).collect();
        let won = tries.iter().filter(|(v, _)| v.outcome == Some(true)).count();
        let line = tries.iter().map(|(v, s)| format!("{}/{} {s:.1}s", v.score, v.target)).collect::<Vec<_>>().join(", ");
        println!("{:<12} {won}/8 of {} s: {line}", t.id, t.seconds);
        for (v, s) in &tries {
            assert_eq!(v.score == v.target, v.outcome == Some(true), "{}: the score reaches the target with the goal", t.id);
            assert!(*s <= v.seconds + 0.1, "{}: ends by its time", t.id);
        }
        if won < 4 {
            out.push(format!("{}: {won} of 8 ({line})", t.id));
        }
    }
    assert!(out.is_empty(), "too hard:\n{}", out.join("\n"));
}

/// Doing nothing never reaches a moment's goal: there is something to do in every one.
/// All ten slain by the blast that slays the hero is lost, and says so: nine.
#[test]
fn a_trial_that_is_lost_never_shows_full_marks() {
    for seed in 1..=6 {
        let mut sim = Sim::new("trial/powder-nap", seed).unwrap();
        let hold = pav_core::input::buttons::PRIMARY;
        for _ in 0..400 {
            sim.step(&pav_core::InputFrame { move_dir: glam::Vec2::new(0.0, -1.0), held: hold, ..Default::default() });
            let t = trial(&sim);
            assert!(t.outcome != Some(false) || t.score < t.target, "seed {seed}: {t:?}");
        }
    }
}

/// Who wakes one of those that lie under the mounds has lost, however fast they run on.
#[test]
fn the_mounds_must_be_crossed_in_quiet() {
    let mut sim = Sim::new("trial/mounds", 1).unwrap();
    for t in 0..360 {
        let pressed = if t % 60 == 0 { pav_core::input::buttons::DODGE } else { 0 };
        sim.step(&pav_core::InputFrame { move_dir: glam::Vec2::new(0.0, -1.0), pressed, held: pressed, ..Default::default() });
    }
    assert_ne!(trial(&sim).outcome, Some(true), "{:?}", trial(&sim));
}

#[test]
fn standing_still_misses_every_moment() {
    let mut easy = Vec::new();
    for t in data().trials.iter().filter(|t| t.kind == Kind::Moment) {
        for seed in 1..=4 {
            let mut sim = Sim::new(&format!("trial/{}", t.id), seed).unwrap();
            while !trial(&sim).over {
                sim.step(&InputFrame::default());
            }
            if trial(&sim).outcome == Some(true) {
                easy.push(format!("{} (seed {seed})", t.id));
            }
        }
    }
    assert!(easy.is_empty(), "cleared by standing still: {}", easy.join(", "));
}

#[test]
fn a_fallen_hero_misses_the_trial_and_stays_down() {
    let mut sim = Sim::new("trial/pack", 3).unwrap();
    sim.step(&InputFrame::default());
    {
        let g = sim.state.game.as_mut().unwrap();
        let hid = g.hero_id.unwrap();
        g.actors.get_mut(&hid).unwrap().life = 0.0;
        g.actors.get_mut(&hid).unwrap().dead = true;
    }
    for _ in 0..60 * 5 {
        sim.step(&InputFrame::default());
    }
    assert_eq!(trial(&sim).outcome, Some(false));
    let g = sim.state.game.as_ref().unwrap();
    assert!(g.hero_actor().unwrap().dead, "no respawn in a trial");
    assert!(g.loot.is_empty(), "a stage drops nothing");
}

#[test]
fn time_decides_each_kind_of_goal_its_own_way() {
    for (id, outcome) in [("swarm", Some(true)), ("pack", Some(false)), ("slaughter", None)] {
        let mut sim = Sim::new(&format!("trial/{id}"), 5).unwrap();
        sim.step(&InputFrame::default());
        sim.state.game.as_mut().unwrap().trial.as_mut().unwrap().left = 0.05;
        for _ in 0..10 {
            sim.step(&InputFrame::default());
        }
        let v = trial(&sim);
        assert!(v.over, "{id}");
        assert_eq!(v.outcome, outcome, "{id}");
    }
}

#[test]
fn a_run_goes_on_until_three_are_missed_and_starts_again() {
    let mut sim = Sim::new("trials", 9).unwrap();
    let mut seen = std::collections::BTreeSet::new();
    let (mut ticks, mut last) = (0, 0);
    // Standing still misses most of them (and lives through a survival now and then).
    while !trial(&sim).run.unwrap().over && ticks < 60 * 120 {
        seen.insert(trial(&sim).id);
        sim.step(&InputFrame::default());
        let missed = trial(&sim).run.unwrap().missed;
        assert!(missed == last || missed == last + 1);
        last = missed;
        ticks += 1;
    }
    let first = trial(&sim).run.unwrap();
    assert!(first.over && first.missed == MISSES, "{} missed after {ticks} ticks", first.missed);
    assert!(first.best == first.cleared && first.beaten == (first.cleared > 0));
    assert!(seen.len() >= 3, "a run deals different moments: {seen:?}");
    // It waits for the player, who presses on into a new one.
    for _ in 0..120 {
        sim.step(&InputFrame::default());
    }
    assert!(trial(&sim).run.unwrap().over, "it waits");
    sim.step(&InputFrame { pressed: buttons::PRIMARY, held: buttons::PRIMARY, ..Default::default() });
    sim.step(&InputFrame::default());
    let next = trial(&sim).run.unwrap();
    assert_eq!((next.cleared, next.missed, next.over), (0, 0, false), "a new run");
    assert_eq!((next.best, next.beaten), (first.best, false), "with the best to beat");
    assert!(!trial(&sim).over);
}

#[test]
fn the_pages_tags_name_the_games_trials() {
    // web/hub.json's challenges are the tags the page carries: one per trial, in order.
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/hub.json");
    let cfg: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let ours: Vec<serde_json::Value> = data().trials.iter().map(|t| serde_json::json!(t.tag())).collect();
    assert_eq!(
        cfg["challenges"],
        serde_json::json!(ours),
        "copy this into web/hub.json's challenges:\n{}",
        serde_json::json!(ours)
    );
    assert!(data().trials.iter().filter(|t| t.kind == Kind::Moment).count() >= 5, "52in1 deals from at least five moments");
    assert!(data().trials.iter().all(|t| t.goal != Goal::Most || t.target > 0));
}

#[test]
fn there_is_no_way_out_of_a_trial_but_through_it() {
    for id in ["pack", "gold", "wards", "hollow-king", "way-down"] {
        let mut sim = Sim::new(&format!("trial/{id}"), 2).unwrap();
        let home = pav_core::arpg::GameCmd::Travel(pav_core::arpg::Place::Town.code());
        sim.step(&InputFrame { cmd: Some(home), ..Default::default() });
        sim.step(&InputFrame::default());
        let v = trial(&sim);
        assert!(!v.over && v.score == 0, "{id}: {v:?}");
        assert_ne!(sim.state.game.as_ref().unwrap().place, pav_core::arpg::Place::Town, "{id}");
    }
}

#[test]
fn the_longer_ones_dress_their_hero_and_a_bot_can_win_them() {
    let hero = |id: &str| trial_sim(id, 1).unwrap().state.game.unwrap().hero.clone();
    let (moment, short) = (hero("pack"), hero("hollow-king"));
    assert_eq!(moment.equipment.iter().flatten().count(), 1, "a moment has the sword one starts with");
    assert!(short.equipment.iter().flatten().all(|i| i.level == short.level));
    assert_eq!(short.equipment.iter().flatten().count(), 10, "every slot");
    for id in ["hollow-king", "cinder-wyrm"] {
        let mut sim = trial_sim(id, 2).unwrap();
        Bot::default().run(&mut sim, 60 * 300);
        assert_eq!(trial(&sim).outcome, Some(true), "{id}");
    }
}

#[test]
fn a_bot_counts_what_each_hero_of_a_run_did() {
    let mut sim = Sim::new("trials", 3).unwrap();
    let stats = Bot::default().run(&mut sim, 60 * 45);
    let run = trial(&sim).run.unwrap();
    assert!(run.cleared + run.missed > 1, "several, each with a hero of its own");
    assert!(stats.kills > 0 && stats.levels < 10, "{stats:?}");
}
