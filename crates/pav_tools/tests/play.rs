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

/// What happened in a run and when, without the clock and where everybody is.
#[test]
fn a_run_is_told() {
    let mut s = Session::new("starter", 1).unwrap();
    assert!(call(&mut s, "play", json!({"log": true})).is_err(), "a log is of a run");
    let r = call(&mut s, "play", json!({"bot": true, "log": true})).unwrap();
    let rows: Vec<&str> = r["log"]["seconds what"].as_array().unwrap().iter().map(|r| r.as_str().unwrap()).collect();
    assert!((3..30).contains(&rows.len()), "{rows:#?}");
    assert!(rows[0].contains("shards_left 5 -> 4") && rows[0].contains("4 shards to go"), "{rows:#?}");
    assert!(rows.last().unwrap().contains("\"playing\" -> \"won\""), "{rows:#?}");
    let left_out = r["log"]["left_out"].as_str().unwrap();
    assert!(left_out.contains("time") && left_out.contains("player"), "{left_out}");
}

/// What is wrong with a level is said, and what nobody can walk to.
#[test]
fn a_level_is_checked() {
    let mut s = Session::new("empty", 1).unwrap();
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../pav_core/src/games/starter.toml")).unwrap();
    let dir = std::env::temp_dir().join(format!("pav-level-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("starter.toml");
    let mut check = |text: String| {
        std::fs::write(&path, text).unwrap();
        call(&mut s, "room_check", json!({"path": path})).unwrap()
    };
    let fine = check(text.clone());
    assert!(fine["ok"] == true && fine["game"] == "built" && fine["apart"].is_null(), "{fine}");
    // A key nobody reads, in the file and in its tables.
    let fence = |key: &str, at: &str, half: &str| {
        format!("\n[[{key}]]\nshape = {{ type = \"box\", half = {half} }}\nbody = \"fixed\"\npos = {at}\n")
    };
    let wrong = check(text.clone() + &fence("objects", "[3.2, 1.0, 2.0]", "[0.1, 1.0, 1.5]"));
    assert!(wrong["error"].as_str().unwrap().contains("did you mean \"object\""), "{wrong}");
    for (table, key) in [("camera", "distnce"), ("view", "light.ambiant")] {
        let own = format!("[{table}]\n\"{key}\" = 1.0\n");
        let has = text.contains(&format!("\n[{table}]\n"));
        let wrong = check(match has {
            true => text.replacen(&format!("\n[{table}]\n"), &format!("\n{own}"), 1),
            false => text.replacen("\n[layout]\n", &format!("\n{own}\n[layout]\n"), 1),
        });
        assert!(wrong["error"].as_str().is_some_and(|e| e.contains(key) && e.contains("did you mean")), "{wrong}");
    }
    // Two fences round the shard in the corner.
    let shut = fence("object", "[3.2, 1.0, 2.0]", "[0.1, 1.0, 1.5]") + &fence("object", "[2.0, 1.0, 3.4]", "[1.5, 1.0, 0.1]");
    let apart = check(text + &shut);
    assert_eq!(apart["apart"].as_array().map(Vec::len), Some(1), "{apart}");
    std::fs::remove_dir_all(dir).unwrap();
}

/// Which device the words are for is one for the program: who asks `ui` for it takes turns.
static UI: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Several things asked for at once: all of them, or none when one can't be had.
#[test]
fn a_command_that_fails_has_not_happened() {
    let mut s = Session::new("pairs", 1).unwrap();
    let before = s.sim.state_hash();
    assert!(call(&mut s, "play", json!({"take": "10,999"})).is_err());
    assert_eq!((s.sim.state.tick, s.sim.state_hash()), (0, before), "as if it had not been asked");
    let r = call(&mut s, "play", json!({"take": "10,11"})).unwrap();
    assert_eq!(r["status"]["looks"], 13, "{r}");
}

/// A recording of players against each other is played back so, and on another device too.
#[test]
fn a_recording_knows_who_is_against_whom() {
    let path = std::env::temp_dir().join(format!("pav-versus-{}.json", std::process::id()));
    let mut s = Session::new("starter", 5).unwrap();
    call(&mut s, "play", json!({"players": 3, "versus": true, "bot": true, "ticks": 120})).unwrap();
    assert_eq!(call(&mut s, "record_save", json!({"path": path})).unwrap()["matches"], true);
    assert_eq!(call(&mut s, "replay", json!({"path": path})).unwrap()["matches"], true);
    // A level gained is told with the key of whoever reads it, and is the same world for all.
    let _one = UI.lock().unwrap();
    let mut s = Session::new("level/1", 3).unwrap();
    let told = |s: &mut Session, device: &str| {
        call(s, "ui", json!({"device": device})).unwrap();
        s.sim.frame().game.unwrap().message.clone().unwrap_or_default()
    };
    let g = s.sim.state.game.as_mut().unwrap();
    let word = pav_core::lines::marked("msg.level_up", &[("level", 2.into()), ("count", 1.into())]);
    g.words = [(word, 2.5)].into();
    let hash = s.sim.state_hash();
    let (keys, pad) = (told(&mut s, "mouse"), told(&mut s, "pad"));
    assert!(keys.contains("(P)") && keys != pad, "{keys} / {pad}");
    assert_eq!(s.sim.state_hash(), hash);
    std::fs::remove_file(path).ok();
}

/// The tools that ask about a walker answer in a game where nobody walks, and a number that wouldn't be tried is refused.
#[test]
fn the_tools_say_when_something_does_not_apply() {
    let mut s = Session::new("pairs", 1).unwrap();
    assert_eq!(call(&mut s, "player", json!({})).unwrap()["points"], true);
    assert_eq!(call(&mut s, "input", json!({"move": [1, 0], "ticks": 30})).unwrap()["tick"], 30);
    let mut s = Session::new("starter", 1).unwrap();
    let e = call(&mut s, "play", json!({"bot": true, "vary": "lives=0"})).unwrap_err().to_string();
    assert!(e.contains("seeds="), "{e}");
    call(&mut s, "play", json!({"players": 3})).unwrap();
    assert!(call(&mut s, "play", json!({"players": 1})).is_err(), "nobody is sent away");
    assert!(call(&mut s, "play", json!({"ticks": 5})).is_ok());
    let mut s = Session::new("town", 1).unwrap();
    for slot in [json!(1), json!("1")] {
        call(&mut s, "game_cmd", json!({"do": "bar", "slot": slot, "skill": "slash"})).unwrap();
    }
}

/// A room's camera that goes to and fro does so in captures as in the window.
#[test]
fn a_rooms_camera_moves_without_a_window() {
    let mut s = Session::new("camera_bench", 1).unwrap();
    let hero = s.sim.state.player.unwrap();
    s.sim.set_position(hero, glam::Vec3::new(7.5, 0.02, -9.5));
    s.step(3);
    s.step(3);
    let at = |s: &Session| (s.camera.params.tilt, s.camera.params.yaw, s.camera.params.ortho);
    let first = at(&s);
    let all: Vec<_> = (0..7)
        .map(|_| {
            s.step(60);
            at(&s)
        })
        .collect();
    assert!(all.iter().any(|a| (a.0 - first.0).abs() > 10.0 || (a.1 - first.1).abs() > 20.0), "{first:?}, then {all:?}");
}

/// Another player than the first, by their seat: what they press, and what they take of a game's screen.
#[test]
fn a_call_can_be_another_players() {
    let mut s = Session::new("starter", 1).unwrap();
    let e = call(&mut s, "input", json!({"seat": 1, "move": [1, 0]})).unwrap_err().to_string();
    assert!(e.contains("players=2"), "{e}");
    call(&mut s, "play", json!({"players": 2})).unwrap();
    let at = |s: &Session| s.sim.players().iter().map(|p| s.sim.feet(p.id).unwrap()).collect::<Vec<_>>();
    let from = at(&s);
    call(&mut s, "input", json!({"seat": 1, "move": [1, 0], "ticks": 40})).unwrap();
    let to = at(&s);
    assert!(to[0].distance(from[0]) < 0.2 && to[1].x - from[1].x > 1.0, "{from:?} {to:?}");
    call(&mut s, "step", json!({"ticks": 60})).unwrap();
    assert!((at(&s)[1].x - to[1].x) < 0.6, "and no longer than asked");
    let mut s = Session::new("pairs", 1).unwrap();
    let r = call(&mut s, "play", json!({"players": 2, "take": "12", "seat": 1})).unwrap();
    assert_eq!(r["status"]["up"], json!([2]), "{r}");
}

/// The level from the side and where somebody went, for a game that is seen so: a jump has its height in both.
#[test]
fn a_jump_can_be_seen_from_the_side() {
    let mut s = Session::new("starter", 1).unwrap();
    s.step(30);
    let r = call(&mut s, "play", json!({"side": true})).unwrap();
    let rows: Vec<String> = r["side"].as_array().unwrap().iter().map(|r| r.as_str().unwrap().into()).collect();
    let me = rows.iter().rposition(|r| r.contains('@')).expect("the player is in it");
    let x = rows[me].find('@').unwrap();
    assert!(rows[me + 1].as_bytes()[x] == b'#' && rows.iter().all(|r| r.len() == rows[0].len()), "{rows:#?}");
    call(&mut s, "input", json!({"press": "jump", "ticks": 1})).unwrap();
    let r = call(&mut s, "play", json!({"ticks": 60, "trace": 2})).unwrap();
    let trace: Vec<Vec<f64>> = serde_json::from_value(r["trace"].clone()).unwrap();
    let top = trace.iter().map(|t| t[2]).fold(0.0, f64::max);
    assert!(trace.len() == 30 && top > 0.3 && trace.iter().any(|t| t[4] == 0.0) && trace[29][4] == 1.0, "{top}: {trace:?}");
    assert!(call(&mut s, "play", json!({"trace": 2})).is_err(), "of what?");
}

/// What a game says is in the tools' answers as it is on the player's screen: for as long as it is up there.
#[test]
fn what_is_said_is_told() {
    let _one = UI.lock().unwrap();
    let mut s = Session::new("starter", 1).unwrap();
    s.step(5);
    s.sim.say("Mio: take my bell across the water.");
    s.step(1);
    let ui = json!({"width": 960, "height": 540});
    assert_eq!(call(&mut s, "play", json!({})).unwrap()["said"], "Mio: take my bell across the water.");
    assert!(call(&mut s, "ui", ui.clone()).unwrap().to_string().contains("take my bell"));
    s.step(200);
    assert_ne!(call(&mut s, "play", json!({})).unwrap()["said"], "Mio: take my bell across the water.");
    assert!(!call(&mut s, "ui", ui).unwrap().to_string().contains("take my bell"));
}
