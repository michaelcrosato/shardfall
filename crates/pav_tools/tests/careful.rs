//! An agent can look and can mistype: looking changes nothing, and what a tool says no to leaves the world,
//! its settings and its recording as they were.

use pav_tools::{Output, Session};
use serde_json::{Value, json};

fn call(s: &mut Session, tool: &str, args: Value) -> anyhow::Result<Value> {
    match pav_tools::call(s, tool, args.as_object().unwrap())? {
        Output::Json(value) => Ok(value),
        Output::Image { meta, .. } => Ok(meta),
    }
}

fn level() -> Session {
    let mut s = Session::new("level/2", 3).unwrap();
    call(&mut s, "autoplay", json!({"seconds": 4})).unwrap();
    s
}

/// The world and its settings.
fn all(s: &mut Session) -> (u64, String) {
    (s.sim.state_hash(), call(s, "params", json!({})).unwrap().to_string())
}

#[test]
fn a_no_changes_nothing() {
    let mut s = level();
    let was = all(&mut s);
    for (tool, args) in [
        ("give", json!({"slot": "glove"})),
        ("give", json!({"rarity": "shiny"})),
        ("give", json!({"unique": "nope"})),
        ("give", json!({"base": "nope"})),
        ("hero", json!({"level": 20, "character": "nope"})),
        ("hero", json!({"level": 20, "slot": 1, "skill": "nope"})),
        ("monster", json!({"family": "nope"})),
        ("boss", json!({"key": "nope"})),
        ("spawn", json!({"kind": "nope"})),
        ("game_cmd", json!({"do": "nope"})),
        ("set", json!({"path": "movement.speed", "value": "fast"})),
        ("set", json!({"path": "movement.sped", "value": 3})),
        ("tree", json!({"node": 999_999})),
        ("load", json!({"scene": "nope"})),
    ] {
        let r = call(&mut s, tool, args.clone());
        assert!(r.is_err(), "{tool} {args} is fine? {}", r.unwrap());
        assert!(s.sim.state.game.is_some(), "{tool} {args} took the game away");
        assert_eq!(all(&mut s), was, "{tool} {args}");
    }
    call(&mut s, "autoplay", json!({"seconds": 1})).unwrap();
    let again = pav_core::Sim::replay(&s.sim.recording).unwrap();
    assert_eq!(again.state_hash(), s.sim.state_hash(), "nor is any of it in the recording");
}

#[test]
fn looking_changes_nothing() {
    let mut s = level();
    let was = all(&mut s);
    for (tool, args) in [
        ("status", json!({})),
        ("game", json!({})),
        ("hero", json!({})),
        ("player", json!({})),
        ("entities", json!({})),
        ("npcs", json!({})),
        ("skills", json!({})),
        ("inventory", json!({})),
        ("inventory", json!({"brief": true})),
        ("tree", json!({})),
        ("level", json!({})),
        ("levelmap", json!({})),
        ("ui", json!({})),
        ("bestiary", json!({})),
        ("genome", json!({})),
        ("boss", json!({})),
        ("loot_roll", json!({})),
        ("rooms", json!({})),
        ("scenes", json!({})),
        ("lines", json!({})),
        ("stream", json!({})),
        ("camera", json!({})),
        ("look", json!({})),
        ("guide", json!({})),
    ] {
        if let Err(e) = call(&mut s, tool, args.clone()) {
            panic!("{tool} {args}: {e}");
        }
        assert_eq!(all(&mut s), was, "{tool} {args}");
    }
}
