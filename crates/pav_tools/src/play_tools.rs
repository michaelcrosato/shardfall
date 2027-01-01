//! Tools for games built on the engine (`pav_core::games`): the starter and any game an agent
//! adds there.

use anyhow::{Result, bail};
use pav_core::Sim;
use pav_core::games::{self, GAMES, Outcome};
use serde_json::json;

use crate::session::Session;
use crate::tools::{Args, Output, get_bool, get_str, get_u64};

/// As many players as `n` in one world (`Game::SEATS`).
fn fill(sim: &mut Sim, n: u64, versus: Option<bool>) -> Result<()> {
    let seats = sim.play().map_or(1, |g| g.seats());
    if let Some(v) = versus {
        if v && seats < 2 {
            bail!("versus=true: this game seats one (`const SEATS`)");
        }
        sim.state.players.versus = v;
    }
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
/// `players=N` has so many in one world, each played by the bot (`versus=true`: against each other);
/// `set=KEY` (or `KEY/marker`) goes to
/// another place of it (`Sim::enter_set`).
pub fn t_play(s: &mut Session, a: &Args) -> Result<Output> {
    let keys = || GAMES.iter().map(|g| g.key).collect::<Vec<_>>().join(", ");
    let Some(key) = s.sim.play().map(|g| g.key()) else {
        bail!("no game is running: `load scene=<key>` with one of: {}", keys());
    };
    let bot = get_bool(a, "bot", false)?;
    let versus = a.contains_key("versus").then(|| get_bool(a, "versus", false)).transpose()?;
    let ticks = get_u64(a, "ticks", 3600)?;
    let hz = s.sim.config.tick_rate.hz() as f64;
    if a.contains_key("seeds") {
        if !bot {
            bail!("seeds= runs the bot: add bot=true");
        }
        let n = get_u64(a, "seeds", 1)?.clamp(1, 200);
        let scene = s.sim.state.scene.clone();
        let (mut runs, mut not_won) = (Vec::new(), Vec::new());
        let (mut wins, mut ends) = (0, std::collections::BTreeSet::new());
        let (tuned, players) = (s.sim.tuned(), get_u64(a, "players", 1)?);
        let played = games::sweep(&scene, 1..=n, ticks, |sim| {
            // (The level as the file has it now, with what `set` changed on top.)
            sim.retune(&tuned);
            fill(sim, players, versus)
        })?;
        for games::Run { seed, outcome, ticks: played, mut sim } in played {
            ends.insert((played, sim.play().map(|g| g.status(&sim).to_string())));
            runs.push(match versus {
                Some(true) => json!([seed, outcome, round2(played as f64 / hz), sim.scores()]),
                _ => json!([seed, outcome, round2(played as f64 / hz)]),
            });
            if outcome == Outcome::Won {
                wins += 1;
            } else {
                // The state where the bot lost or ran out of time, to see why.
                not_won.push(json!({ "seed": seed, "status": sim.play().map(|g| g.status(&sim)) }));
            }
        }
        let mut reply = json!({
            "game": key,
            "wins": format!("{wins}/{n}"),
            "cols": if versus == Some(true) { "seed outcome seconds [seat, score]" } else { "seed outcome seconds" },
            "runs": runs,
            "not_won": not_won,
        });
        if n > 1 && ends.len() == 1 {
            reply["note"] = json!(
                "every seed went the same way to the tick: nothing in the rules draws from `sim.state.rng`, so more seeds test nothing"
            );
        }
        return Ok(Output::Json(reply));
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
    let wanted = a.get("take").map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_owned));
    for want in wanted.iter().flat_map(|w| w.split(',')).map(str::trim).filter(|w| !w.is_empty()) {
        let screen = s.sim.play().map(|g| g.screen(&s.sim)).unwrap_or_default();
        let (id, low) = (want.parse::<u16>().ok(), want.to_lowercase());
        let is = |b: &&games::screen::Button| Some(b.id) == id || b.label.to_lowercase() == low;
        let part = |b: &&games::screen::Button| id.is_none() && b.label.to_lowercase().contains(&low);
        let Some(b) = screen.buttons.iter().find(is).or_else(|| screen.buttons.iter().find(part)) else {
            bail!("take={want}: nothing like it to take now (`play` lists the buttons and spots there are)");
        };
        if b.shut {
            bail!("take={want}: [{}] {} can't be taken now", b.id, b.label);
        }
        let mut f = pav_core::InputFrame::default();
        f.raw.taken = b.id;
        s.sim.step(&f);
        s.keep_events();
        s.sync_camera();
    }
    fill(&mut s.sim, get_u64(a, "players", 1)?, versus)?;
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
    } else if a.contains_key("ticks") {
        // (So many, with nothing pressed: what happens to somebody who does nothing.)
        let on = |s: &mut Session| {
            s.sim.step(&pav_core::InputFrame::default());
            s.keep_events();
        };
        (0..ticks).for_each(|_| on(s));
        s.sync_camera();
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
