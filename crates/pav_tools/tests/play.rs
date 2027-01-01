//! The `play` tool: without a game it names the ones there are; with one it reports the HUD,
//! outcome and state, and lets the game's bot play on or over fresh seeds.

use pav_tools::{Output, Session};
use serde_json::{Value, json};

fn call(s: &mut Session, tool: &str, args: Value) -> anyhow::Result<Value> {
    match pav_tools::call(s, tool, args.as_object().unwrap())? {
        Output::Json(value) => Ok(value),
        Output::Image { meta, .. } => Ok(meta),
    }
}

#[test]
fn play_reports_and_drives_a_game() {
    let mut s = Session::new("empty", 1).unwrap();
    let err = call(&mut s, "play", json!({})).unwrap_err().to_string();
    assert!(err.contains("starter"), "{err}");

    call(&mut s, "load", json!({"scene": "starter"})).unwrap();
    let r = call(&mut s, "play", json!({})).unwrap();
    assert_eq!(r["outcome"], "playing");
    assert_eq!(r["screen"], json!(["Shards 0 / 5", "0.0 s"]));
    assert!(call(&mut s, "play", json!({"choose": 1})).is_err(), "no menu yet");

    let sweep = call(&mut s, "play", json!({"bot": true, "seeds": 3})).unwrap();
    assert_eq!(sweep["wins"], "3/3", "{sweep}");
    assert!(sweep.to_string().len() < 400, "{sweep}");
    assert_eq!(call(&mut s, "play", json!({})).unwrap()["status"]["time"], 0.0, "a sweep leaves the session alone");
    // Without the bot, the time passes with nothing pressed.
    let mut idle = Session::new("starter", 1).unwrap();
    assert_eq!(call(&mut idle, "play", json!({"ticks": 90})).unwrap()["time"], 1.5);

    let r = call(&mut s, "play", json!({"bot": true})).unwrap();
    assert_eq!(r["outcome"], "won", "{r}");
    assert_eq!(r["screen"][3], "1. Play again", "{r}");
    let r = call(&mut s, "play", json!({"choose": 1})).unwrap();
    assert_eq!(r["outcome"], "playing", "its menu starts it anew: {r}");
    assert!(call(&mut s, "play", json!({"seeds": 2})).is_err(), "seeds= needs bot=true");
}

/// Other numbers for a level's rules, each on every seed, in one answer and with no file changed.
#[test]
fn a_games_numbers_are_tried_side_by_side() {
    let mut s = Session::new("starter", 1).unwrap();
    let r = call(&mut s, "play", json!({"bot": true, "seeds": 6, "vary": "slime_speed=0.0,2.5; lives=1"})).unwrap();
    let rows = r["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 2, "{r}");
    assert_eq!(rows[0][0], "slime_speed=0.0 lives=1");
    let wins = |i: usize| rows[i][1].as_str().unwrap().split_once('/').unwrap().0.parse::<u32>().unwrap();
    assert!(wins(0) > wins(1), "{r}");
    assert_eq!(rows[0][2].as_array().unwrap().len(), 3, "{r}");
    // As the file has it again after that, and a number nobody knows is named.
    let plain = call(&mut s, "play", json!({"bot": true, "seeds": 2})).unwrap();
    assert_eq!(plain["wins"], "2/2");
    assert_eq!(plain["runs"][0][3], "5 shards");
    let e = call(&mut s, "play", json!({"bot": true, "seeds": 2, "vary": "slime_sped=1"})).unwrap_err().to_string();
    assert!(e.contains("slime_sped") && e.contains("slime_speed"), "{e}");
}

/// The walkable floor as text, with who stands where.
#[test]
fn a_games_floor_is_told_as_a_map() {
    let mut s = Session::new("starter", 1).unwrap();
    let r = call(&mut s, "play", json!({"map": true})).unwrap();
    let rows: Vec<&str> = r["map"].as_array().unwrap().iter().map(|r| r.as_str().unwrap()).collect();
    let of = |c: char| rows.iter().map(|r| r.matches(c).count()).sum::<usize>();
    assert_eq!((of('@'), of('S')), (1, 3), "{rows:#?}");
    assert!(of('.') > 100 && of('#') > 10 && rows.iter().all(|r| !r.ends_with('#')));
    assert_eq!(r["corner"].as_array().unwrap().len(), 2);
}
