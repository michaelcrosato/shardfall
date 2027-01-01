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
        if let Some(vary) = get_str(a, "vary") {
            let tuned = s.sim.tuned();
            let players = get_u64(a, "players", 1)?;
            return vary_game(key, &scene, vary, n, ticks, hz, |sim| {
                sim.retune(&tuned);
                fill(sim, players, versus)
            });
        }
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
            let score = sim.play().and_then(|g| g.score(&sim)).map(|s| s.1);
            runs.push(match (versus, score) {
                (Some(true), _) => json!([seed, outcome, round2(played as f64 / hz), sim.scores()]),
                (_, Some(words)) => json!([seed, outcome, round2(played as f64 / hz), words]),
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
            "cols": if versus == Some(true) { "seed outcome seconds [seat, score]" } else { "seed outcome seconds score" },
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
    if get_bool(a, "map", false)? {
        return walkable(&s.sim).map(Output::Json);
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

/// The floor one can walk on from where the player began, as `NavGrid::for_room` has it (what bots and chasers go
/// by), a letter to a metre.
fn walkable(sim: &pav_core::Sim) -> Result<serde_json::Value> {
    let Some(grid) = pav_core::nav::NavGrid::for_room(sim) else { bail!("map=true: this level has no floor to walk on") };
    let per = (1.0 / grid.cell).round().max(1.0) as usize;
    let (w, h) = (grid.w.div_ceil(per), grid.h.div_ceil(per));
    let mut rows = vec![vec!['#'; w]; h];
    for (z, row) in rows.iter_mut().enumerate() {
        for (x, letter) in row.iter_mut().enumerate() {
            let cells = (0..per * per).map(|k| (x * per + k % per, z * per + k / per));
            let inside = cells.filter(|(x, z)| *x < grid.w && *z < grid.h);
            let open: Vec<bool> = inside.map(|(x, z)| !grid.blocked[z * grid.w + x]).collect();
            *letter = match (open.iter().any(|o| *o), open.iter().all(|o| *o)) {
                (_, true) => '.',
                (true, _) => '+',
                _ => '#',
            };
        }
    }
    let corner = grid.origin;
    for e in sim.state.entities.iter().filter(|e| e.character.is_some()) {
        let (x, z) = ((e.pos.x - corner.x).floor(), (e.pos.z - corner.y).floor());
        if x >= 0.0 && z >= 0.0 && (x as usize) < w && (z as usize) < h {
            let played = sim.players().iter().any(|p| p.id == e.id);
            rows[z as usize][x as usize] = if played { '@' } else { e.name.chars().next().unwrap_or('?').to_ascii_uppercase() };
        }
    }
    let rows: Vec<String> =
        rows.into_iter().map(|r| r.into_iter().collect::<String>().trim_end_matches('#').to_owned()).collect();
    Ok(json!({
        "map": rows,
        "corner": [round2(corner.x as f64), round2(corner.y as f64)],
        "legend": "a letter a metre from corner [x, z], east and south: . open, + partly, # not (the ends of rows left out), @ a player, letters: characters by name",
    }))
}

/// Plays every setting of some of the level's numbers on every seed: what each does to the game, in one answer.
fn vary_game(
    key: &str,
    scene: &str,
    vary: &str,
    seeds: u64,
    ticks: u64,
    hz: f64,
    begin: impl Fn(&mut pav_core::Sim) -> Result<()> + Sync,
) -> Result<Output> {
    let path = format!("crates/pav_core/src/games/{key}.toml");
    let Some(text) = games::repo_file(&path) else { bail!("vary= needs {path}") };
    let table: toml::Table = toml::from_str(&text)?;
    // Every combination of `path=value,value; path=value`.
    let mut all: Vec<Vec<(String, toml::Value)>> = vec![Vec::new()];
    for one in vary.split(';').map(str::trim).filter(|v| !v.is_empty()) {
        let Some((name, values)) = one.split_once('=') else { bail!("vary={one}: write name=value,value") };
        let values = values.split(',').map(|v| {
            let v = v.trim();
            toml::from_str::<toml::Table>(&format!("v = {v}")).map_or_else(|_| v.into(), |mut t| t.remove("v").unwrap())
        });
        let values: Vec<toml::Value> = values.collect();
        all = all
            .iter()
            .flat_map(|was| values.iter().map(|v| [&was[..], &[(name.trim().to_owned(), v.clone())]].concat()))
            .collect();
    }
    if all.len() > 24 {
        bail!("vary= asks for {} settings: 24 at most", all.len());
    }
    let mut rows = Vec::new();
    for set in all {
        let mut level = table.clone();
        for (name, value) in &set {
            let game = level.entry("game").or_insert_with(|| toml::Value::Table(Default::default()));
            put(game, name, value.clone()).map_err(|e| anyhow::anyhow!("vary={name}: {e}"))?;
        }
        let played = games::with_level(key, &toml::to_string(&level)?, || games::sweep(scene, 1..=seeds, ticks, &begin));
        let Some(played) = played else { bail!("vary=: {key} doesn't read its level with `level_text({key:?}, ..)`") };
        let mut played = played?;
        let wins = played.iter().filter(|r| r.outcome == Outcome::Won).count();
        played.sort_by_key(|r| r.ticks);
        let secs = |i: usize| round2(played[i].ticks as f64 / hz);
        let words: std::collections::BTreeMap<String, usize> =
            played.iter().filter_map(|r| r.sim.play()?.score(&r.sim)).fold(Default::default(), |mut all, s| {
                *all.entry(s.1).or_default() += 1;
                all
            });
        let mut words: Vec<_> = words.into_iter().collect();
        words.sort_by_key(|w| std::cmp::Reverse(w.1));
        let with = set.iter().map(|(n, v)| format!("{n}={v}")).collect::<Vec<_>>().join(" ");
        let last = played.len() - 1;
        rows.push(json!([
            with,
            format!("{wins}/{seeds}"),
            [secs(0), secs(last / 2), secs(last)],
            words.into_iter().take(4).map(|(w, n)| if n > 1 { format!("{n}x {w}") } else { w }).collect::<Vec<_>>(),
        ]));
    }
    Ok(Output::Json(json!({ "game": key, "cols": "with wins [least, middle, most seconds] scores", "rows": rows })))
}

/// Puts a value at `a.b.2.c` of a table (a number counts in a list).
fn put(at: &mut toml::Value, path: &str, value: toml::Value) -> Result<()> {
    let (first, rest) = path.split_once('.').map_or((path, None), |(a, b)| (a, Some(b)));
    let next = match at {
        toml::Value::Array(list) => {
            let n = list.len();
            first
                .parse::<usize>()
                .ok()
                .and_then(|i| list.get_mut(i))
                .ok_or_else(|| anyhow::anyhow!("{first}: a list of {n}, from 0"))?
        }
        toml::Value::Table(t) => t.entry(first).or_insert_with(|| match rest {
            Some(_) => toml::Value::Table(Default::default()),
            None => value.clone(),
        }),
        _ => bail!("{first}: nothing inside a plain value"),
    };
    match rest {
        Some(rest) => put(next, rest, value),
        None => {
            *next = value;
            Ok(())
        }
    }
}

fn round2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}
