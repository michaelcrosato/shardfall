//! Tools for games built on the engine (`pav_core::games`): the starter and any game an agent
//! adds there.

use anyhow::{Result, bail};
use pav_core::Sim;
use pav_core::games::{GAMES, Outcome};
use serde_json::json;

use crate::session::Session;
use crate::tools::{Args, Output, get_bool, get_str, get_u64};

/// As many players as `n` in one world (`Game::SEATS`).
fn fill(sim: &mut Sim, n: u64) -> Result<()> {
    let seats = sim.play().map_or(1, |g| g.seats());
    if n > seats as u64 {
        bail!("players={n}: this game seats {seats} in one world (`const SEATS`)");
    }
    while (sim.players().len() as u64) < n {
        let free = (0..seats).find(|s| sim.players().iter().all(|p| p.seat != *s)).unwrap_or(seats);
        let before = sim.players().len();
        sim.join(free, "");
        if sim.players().len() == before {
            bail!("players={n}: the game's `join` gave no character for seat {free}");
        }
    }
    Ok(())
}

/// `play`: the running game's HUD, outcome and state; `choose=N` takes a row of its menu;
/// `bot=true` lets its bot play on; `seeds=N` plays fresh runs on seeds 1..N with the bot and leaves the session alone;
/// `players=N` has so many in one world, each played by the bot; `set=KEY` (or `KEY/marker`) goes to
/// another place of it (`Sim::enter_set`).
pub fn t_play(s: &mut Session, a: &Args) -> Result<Output> {
    let keys = || GAMES.iter().map(|g| g.key).collect::<Vec<_>>().join(", ");
    let Some(key) = s.sim.play().map(|g| g.key()) else {
        bail!("no game is running: `load scene=<key>` with one of: {}", keys());
    };
    let bot = get_bool(a, "bot", false)?;
    let ticks = get_u64(a, "ticks", 3600)?;
    let hz = s.sim.config.tick_rate.hz() as f64;
    if a.contains_key("seeds") {
        if !bot {
            bail!("seeds= runs the bot: add bot=true");
        }
        let n = get_u64(a, "seeds", 1)?.clamp(1, 200);
        let scene = s.sim.state.scene.clone();
        let (mut runs, mut not_won) = (Vec::new(), Vec::new());
        let mut wins = 0;
        for seed in 1..=n {
            let mut sim = Sim::new(&scene, seed)?;
            // (The level as the file has it now, with what `set` changed on top.)
            sim.retune(&s.sim.tuned());
            fill(&mut sim, get_u64(a, "players", 1)?)?;
            let (outcome, played) = sim.run_bot(ticks);
            runs.push(json!([seed, outcome, round2(played as f64 / hz)]));
            if outcome == Outcome::Won {
                wins += 1;
            } else {
                // The state where the bot lost or ran out of time, to see why.
                not_won.push(json!({ "seed": seed, "status": sim.play().map(|g| g.status(&sim)) }));
            }
        }
        return Ok(Output::Json(json!({
            "game": key,
            "wins": format!("{wins}/{n}"),
            "cols": "seed outcome seconds",
            "runs": runs,
            "not_won": not_won,
        })));
    }
    if a.contains_key("choose") {
        let row = get_u64(a, "choose", 1)?;
        let mut f = pav_core::InputFrame::default();
        f.raw.choice = row.min(255) as u8;
        let screen = s.sim.play().map(|g| g.screen(&s.sim)).unwrap_or_default();
        let Some(m) = screen.menu.filter(|m| (1..=m.items.len() as u64).contains(&row)) else {
            bail!("choose={row}: the game shows no menu with that row (`play` lists its screen)");
        };
        if m.items[row as usize - 1].off {
            bail!("choose={row}: \"{}\" can't be taken now", m.items[row as usize - 1].label);
        }
        s.sim.step(&f);
        s.keep_events();
        s.sync_camera();
    }
    fill(&mut s.sim, get_u64(a, "players", 1)?)?;
    if let Some(to) = get_str(a, "set") {
        let (key, at) = to.split_once('/').unwrap_or((to, ""));
        if !s.sim.enter_set(key, at) {
            let sets: Vec<_> = s.sim.state.world.rooms.iter().map(|r| r.key.as_str()).collect();
            bail!("set={to}: this game's places are {}", sets.join(", "));
        }
        s.keep_events();
        s.sync_camera();
    }
    let mut played = None;
    if bot {
        let (_, t) = s.sim.run_bot(ticks);
        s.keep_events();
        s.sync_camera();
        played = Some(round2(t as f64 / hz));
    }
    // Several: how each stands.
    let scores = (s.sim.players().len() > 1).then(|| s.sim.scores());
    let g = s.sim.play().expect("the game is still running");
    Ok(Output::Json(json!({
        "game": key,
        "set": s.sim.set(),
        "outcome": g.outcome(),
        "scores": scores,
        "bot_seconds": played,
        "time": round2(s.sim.time()),
        "hud": g.hud(&s.sim),
        "screen": g.screen(&s.sim).read(),
        "score": g.score(&s.sim),
        "status": g.status(&s.sim),
    })))
}

fn round2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}
