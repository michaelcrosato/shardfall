//! Tools for games built on the engine (`pav_core::games`): the starter and any game an agent
//! adds there.

use anyhow::{Result, bail};
use pav_core::Sim;
use pav_core::games::{self, GAMES, Outcome};
use serde_json::json;

use crate::session::Session;
use crate::tools::{Args, Output, get_bool, get_str, get_u64};

/// Whose input a call gives (`seat=`): another player's than the first's.
pub(crate) fn seat(s: &Session, a: &Args) -> Result<Option<u32>> {
    let n = get_u64(a, "seat", 0)? as u32;
    if n > 0 && !s.sim.seated(n) {
        bail!("seat={n}: nobody plays there (`play players={}` seats so many)", n + 1);
    }
    Ok((n > 0).then_some(n))
}

/// A tick in which this player does that and the first, when it is another, nothing.
pub(crate) fn step_as(s: &mut Session, seat: Option<u32>, f: &pav_core::InputFrame) {
    match seat {
        None => s.sim.step(f),
        Some(n) => {
            s.sim.steer(n, *f);
            s.sim.step(&Default::default());
        }
    }
}

/// As many players as `n` in one world (`Game::SEATS`).
fn fill(sim: &mut Sim, n: u64, versus: Option<bool>) -> Result<()> {
    let seats = sim.play().map_or(1, |g| g.seats());
    if let Some(v) = versus {
        if v && seats < 2 {
            bail!("versus=true: this game seats one (`const SEATS`)");
        }
        sim.set_versus(v);
    }
    if n > seats as u64 {
        bail!("players={n}: this game seats {seats} in one world (`const SEATS`)");
    }
    let now = sim.players().len() as u64;
    if n > 0 && n < now {
        bail!("players={n}: {now} play already, and nobody is sent away; `load` the scene anew for fewer");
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
    let begun = s.sim.state.tick;
    let out = play(s, a);
    // (Asked for several things, of which the second can't be had: the first hasn't happened either.)
    if out.is_err() && s.sim.state.tick != begun && s.sim.rewind_to(begun) {
        s.sim.commit_rewind();
        s.forget_events();
        s.sync_camera();
    }
    out
}

fn play(s: &mut Session, a: &Args) -> Result<Output> {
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
        let (mut wins, mut ends, mut chance) = (0, std::collections::BTreeSet::new(), false);
        let (tuned, players) = (s.sim.tuned(), get_u64(a, "players", 1)?);
        let played = games::sweep(&scene, 1..=n, ticks, |sim| {
            // (The level as the file has it now, with what `set` changed on top.)
            sim.retune(&tuned);
            fill(sim, players, versus)
        })?;
        for games::Run { seed, outcome, ticks: played, mut sim } in played {
            ends.insert((played, sim.play().map(|g| g.status(&sim).to_string())));
            chance |= sim.state.rng.state() != pav_core::rng::Rng::new(sim.state.seed).state();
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
            reply["note"] = json!(if chance {
                "every seed ended alike: what the rules draw from `sim.state.rng` made no difference yet (ticks= plays longer)"
            } else {
                "every seed went the same way to the tick: nothing in the rules drew from `sim.state.rng`, so more seeds test nothing"
            });
        }
        return Ok(Output::Json(reply));
    }
    if a.contains_key("vary") {
        bail!("vary= tries numbers on fresh runs: add bot=true seeds=N");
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
    fill(&mut s.sim, get_u64(a, "players", 0)?, versus)?;
    let who = seat(s, a)?;
    for want in wanted.iter().flat_map(|w| w.split(',')).map(str::trim).filter(|w| !w.is_empty()) {
        // (As they see it.)
        s.sim.viewer = who;
        let screen = s.sim.play().map(|g| g.screen(&s.sim)).unwrap_or_default();
        s.sim.viewer = None;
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
        step_as(s, who, &f);
        who.into_iter().for_each(|n| s.sim.steer(n, Default::default()));
        s.keep_events();
        s.sync_camera();
    }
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
    let mut log = get_bool(a, "log", false)?.then(|| Log::new(&s.sim));
    let every = get_u64(a, "trace", 0)?;
    if (log.is_some() || every > 0) && !bot && !a.contains_key("ticks") {
        bail!("log=true and trace=N tell of a run: add bot=true or ticks=N");
    }
    let mut trace: Vec<serde_json::Value> = Vec::new();
    if bot || a.contains_key("ticks") {
        let begun = s.sim.state.tick;
        for _ in 0..ticks {
            if bot {
                if s.sim.outcome() != Outcome::Playing {
                    break;
                }
                let inputs = s.sim.bots();
                s.sim.step_all(&inputs);
            } else {
                // (With nothing pressed: what happens to somebody who does nothing.)
                s.sim.step(&pav_core::InputFrame::default());
            }
            let new = s.keep_events();
            if let Some(log) = &mut log {
                log.tick(&s.sim, &s.events[s.events.len() - new..]);
            }
            if every > 0 && (s.sim.state.tick - begun).is_multiple_of(every) && trace.len() < 240 {
                trace.extend(stands(&s.sim, who));
            }
        }
        s.sync_camera();
        played = bot.then(|| round2((s.sim.state.tick - begun) as f64 / hz));
    }
    if get_bool(a, "map", false)? {
        return walkable(&s.sim).map(Output::Json);
    }
    if get_bool(a, "side", false)? {
        return from_the_side(&s.sim).map(Output::Json);
    }
    // Several: how each stands.
    let scores = (s.sim.players().len() > 1).then(|| s.sim.scores());
    let g = s.sim.play().expect("the game is still running");
    let mut reply = json!({
        "game": key,
        "set": s.sim.set(),
        "outcome": g.outcome(),
        "scores": scores,
        "bot_seconds": played,
        "time": round2(s.sim.time()),
        "hud": g.hud(&s.sim),
        "screen": g.screen(&s.sim).read(),
        // (What was said last, while it is up.)
        "said": said(&s.sim),
        "score": g.score(&s.sim),
        "status": g.status(&s.sim),
    });
    if let Some(log) = log {
        reply["log"] = log.told(hz);
    }
    if every > 0 {
        reply["trace"] = json!(trace);
        reply["trace_is"] = json!("[tick, x, y, z, on the ground] of their feet");
    }
    Ok(Output::Json(reply))
}

/// What the level says now (`sim.say`): it is up for two and a half seconds.
fn said(sim: &pav_core::Sim) -> Option<String> {
    let (words, at) = sim.state.courses.message.as_ref()?;
    ((sim.state.tick.saturating_sub(*at)) as f32 * sim.dt() < 2.5).then(|| words.clone())
}

/// What happened in a run, and when: each change of the game's own status, what was heard and said.
struct Log {
    was: std::collections::BTreeMap<String, serde_json::Value>,
    message: Option<u64>,
    /// (Tick, whose: a field of the status or "", what: from and to, or an event.)
    rows: Vec<(u64, String, [String; 2])>,
}

impl Log {
    /// Rows an answer has at most: past that, what lies close together is told together.
    const ROWS: usize = 70;

    fn new(sim: &Sim) -> Self {
        Self { was: Self::fields(sim), message: sim.state.courses.message.as_ref().map(|m| m.1), rows: Vec::new() }
    }

    /// Every number, word and switch of the status by its path (`doors.cellar`); of a list, how many it holds
    /// (`hunters[]`) and what each says (`hunters.0.health`).
    fn fields(sim: &Sim) -> std::collections::BTreeMap<String, serde_json::Value> {
        fn walk(at: String, v: serde_json::Value, out: &mut std::collections::BTreeMap<String, serde_json::Value>) {
            let under = |k: &str| if at.is_empty() { k.to_owned() } else { format!("{at}.{k}") };
            match v {
                serde_json::Value::Object(m) => m.into_iter().for_each(|(k, v)| walk(under(&k), v, out)),
                // (A place is one thing.)
                serde_json::Value::Array(l) if l.is_empty() || l.len() > 4 || !l.iter().all(|v| v.is_number()) => {
                    out.insert(format!("{at}[]"), l.len().into());
                    let says = l.into_iter().enumerate().filter(|(_, v)| !v.is_array());
                    says.for_each(|(k, v)| walk(under(&k.to_string()), v, out))
                }
                v => drop(out.insert(at, short(v))),
            }
        }
        // (An f32 as JSON has fifteen places.)
        fn short(v: serde_json::Value) -> serde_json::Value {
            match v {
                serde_json::Value::Number(n) if n.is_f64() => json!(round2(n.as_f64().unwrap_or_default())),
                serde_json::Value::Array(l) => l.into_iter().map(short).collect(),
                v => v,
            }
        }
        let mut out = Default::default();
        walk(String::new(), sim.play().map(|g| g.status(sim)).unwrap_or_default(), &mut out);
        out
    }

    fn tick(&mut self, sim: &Sim, events: &[(u64, pav_core::frame::SimEvent)]) {
        use pav_core::frame::SimEvent as E;
        let now = sim.state.tick;
        let fields = Self::fields(sim);
        // (A list that grew or shrank has others in its places: how many it is now says enough.)
        let counted = |k: &&String| k.ends_with("[]") && self.was.get(*k) != fields.get(*k);
        let lists: Vec<String> = fields.keys().filter(counted).map(|k| k.trim_end_matches("[]").to_owned() + ".").collect();
        let moved = |k: &String| lists.iter().any(|l| k.starts_with(l));
        let gone = self.was.keys().filter(|k| !fields.contains_key(*k)).map(|k| (k, "gone".to_string()));
        let new = fields.iter().filter(|(k, v)| self.was.get(*k) != Some(v)).map(|(k, v)| (k, v.to_string()));
        for (k, to) in new.chain(gone).filter(|(k, _)| !moved(k)) {
            let from = self.was.get(k).map_or("new".into(), |v| v.to_string());
            self.rows.push((now, k.clone(), [from, to]));
        }
        self.was = fields;
        let said = sim.state.courses.message.as_ref().filter(|m| Some(m.1) != self.message);
        if let Some((words, at)) = said {
            self.rows.push((now, String::new(), [format!("says \"{words}\""), String::new()]));
            self.message = Some(*at);
        }
        for (_, e) in events {
            let what = match e {
                E::Step { .. } | E::Impact { .. } | E::Land { .. } | E::Spawned { .. } | E::Burst { .. } => continue,
                E::Sound { name, .. } => name.to_string(),
                E::Speak { text, .. } => format!("speaks \"{text}\""),
                other => {
                    let name = format!("{other:?}");
                    name.split([' ', '{', '(']).next().unwrap_or(&name).to_lowercase()
                }
            };
            self.rows.push((now, String::new(), [what, String::new()]));
        }
    }

    fn told(self, hz: f64) -> serde_json::Value {
        let end = self.rows.last().map_or(0, |r| r.0);
        let begun = self.rows.first().map_or(0, |r| r.0);
        // What never rests (a clock, where somebody is) says nothing of when.
        let mut times: std::collections::BTreeMap<&str, usize> = Default::default();
        self.rows.iter().filter(|r| !r.1.is_empty()).for_each(|r| *times.entry(&r.1).or_default() += 1);
        let seconds = ((end - begun) as f64 / hz).max(1.0);
        // (A clock in whole seconds rests between them, but goes by one amount at one pace, give or take a moment
        // that a blow holds up.)
        let clock = |whose: &str| {
            let of = self.rows.iter().filter(|r| r.1 == whose);
            let beats: Vec<(f64, f64)> = of.filter_map(|r| Some((r.0 as f64, r.2[1].parse().ok()?))).collect();
            let Some((first, last)) = beats.first().zip(beats.last()).filter(|_| beats.len() > 5) else { return false };
            let each = |from: f64, to: f64| (to - from) / (beats.len() - 1) as f64;
            let (pace, by) = (each(first.0, last.0), each(first.1, last.1));
            let even = |w: &[(f64, f64)]| (w[1].0 - w[0].0 - pace).abs() < pace * 0.3 && (w[1].1 - w[0].1 - by).abs() < 1e-3;
            beats.windows(2).all(even)
        };
        let restless = |whose: &str, n: usize| (n > 12 && n as f64 / seconds > 1.5) || clock(whose);
        let restless: Vec<&str> = times.iter().filter(|(whose, n)| restless(whose, **n)).map(|t| *t.0).collect();
        let rows: Vec<_> = self.rows.iter().filter(|r| !restless.contains(&&r.1[..])).collect();
        let within = |span: f64| {
            // (From when to when, and what.)
            let mut told: Vec<([u64; 2], Vec<(&str, &str, String, usize)>)> = Vec::new();
            for (t, whose, [from, to]) in rows.iter().copied() {
                if told.last().is_none_or(|l| *t > l.0[1] && (*t - l.0[0]) as f64 / hz >= span) {
                    told.push(([*t; 2], Vec::new()));
                }
                let (when, row) = told.last_mut().unwrap();
                when[1] = *t;
                match row.iter_mut().find(|r| r.0 == whose && (!whose.is_empty() || r.1 == from)) {
                    Some(r) => (r.2, r.3) = (to.clone(), r.3 + 1),
                    None => row.push((whose, from, to.clone(), 1)),
                }
            }
            told
        };
        // (Every tick by itself, where there is room for that.)
        let spans = [0.0, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 30.0, 120.0];
        let told = spans.iter().map(|s| within(*s)).find(|t| t.len() <= Self::ROWS).unwrap_or_else(|| within(600.0));
        let lines: Vec<String> = told
            .into_iter()
            .map(|([t, last], row)| {
                let when = if last > t {
                    format!("{:.2}-{:.2}", t as f64 / hz, last as f64 / hz)
                } else {
                    format!("{:.2}", t as f64 / hz)
                };
                let words = row.into_iter().filter(|(whose, from, to, _)| whose.is_empty() || from != to);
                let words = words.map(|(whose, from, to, n)| match (whose.is_empty(), n) {
                    (true, 1) => from.to_owned(),
                    (true, n) => format!("{from} x{n}"),
                    (false, _) => format!("{whose} {from} -> {to}"),
                });
                format!("{when} {}", words.collect::<Vec<_>>().join(", "))
            })
            .collect();
        let mut out = json!({ "seconds what": lines });
        if !restless.is_empty() {
            out["left_out"] = json!(format!("changing all the time: {}", restless.join(", ")));
        }
        out
    }
}

/// The places of a game's level (its markers) nobody can walk to from where the player begins.
pub(crate) fn apart(file: &str, text: &str, d: &pav_core::room::RoomDef) -> Vec<String> {
    let game = games::of_file(file).expect("its game has just read it");
    let Some(Ok(sim)) = games::with_level(file, text, || Sim::new(game.key, 1)) else { return Vec::new() };
    let Some(grid) = pav_core::nav::NavGrid::for_room(&sim) else { return Vec::new() };
    let from = sim.state.spawn;
    let names: std::collections::BTreeSet<&str> = d.layout.legend.values().filter_map(|t| t.marker.as_deref()).collect();
    let mut out = Vec::new();
    for name in names {
        for at in pav_core::scenes::markers(&sim, name) {
            if grid.path(from, at).is_none() {
                out.push(format!("{name} [{}, {}]", round2(at.x as f64), round2(at.z as f64)));
            }
        }
    }
    out
}

/// Where somebody is (the first player, or a seat's): the tick, their feet, and whether they stand.
fn stands(sim: &pav_core::Sim, seat: Option<u32>) -> Option<serde_json::Value> {
    let id = seat.map_or(sim.state.player, |n| sim.character_of(n))?;
    let (at, ch) = (sim.feet(id)?, sim.state.entities.get(id)?.character.as_ref()?);
    let n = |v: f32| round2(v as f64);
    Some(json!([sim.state.tick, n(at.x), n(at.y), n(at.z), ch.grounded as u8]))
}

/// The level from the side, as a game seen from there has it: what is solid in the plane the player is in, east to the right
/// and up, half a metre a letter.
fn from_the_side(sim: &pav_core::Sim) -> Result<serde_json::Value> {
    const CELL: f32 = 0.5;
    let Some(me) = sim.me().or(sim.state.player).and_then(|p| sim.feet(p)) else { bail!("side=true: nobody is there to go by") };
    let st = &sim.state;
    let there = |lo: f32, hi: f32| lo <= me.z + 0.4 && hi >= me.z - 0.4;
    // (Everything solid that the plane cuts: left, bottom, right, top, its letter.)
    let mut all: Vec<([f32; 4], char)> = Vec::new();
    for (_, b) in st.statics.iter_alive().filter(|(_, b)| there(b.min.z, b.max.z)) {
        all.push(([b.min.x, b.min.y, b.max.x, b.max.y], '#'));
    }
    let players: Vec<_> = sim.players().iter().map(|p| p.id).collect();
    for e in st.entities.iter() {
        if let Some(c) = &e.character {
            let (at, up) = (e.pos, c.height() * 0.5);
            let letter = if players.contains(&e.id) { '@' } else { e.name.chars().next().unwrap_or('?').to_ascii_uppercase() };
            all.push(([at.x - 0.2, at.y - up, at.x + 0.2, at.y + up], letter));
        } else if let Some(v) = &e.visual {
            let half = v.shape.half_extents();
            if there(e.pos.z - half.z, e.pos.z + half.z) {
                let solid = e.body_kind != pav_core::entity::BodyKind::None;
                let moves = matches!(e.behavior, pav_core::entity::Behavior::Move(_) | pav_core::entity::Behavior::Rotate(_));
                let letter = if e.hazard.is_some() {
                    '!'
                } else if moves {
                    '='
                } else if solid {
                    '#'
                } else {
                    '*'
                };
                all.push(([e.pos.x - half.x, e.pos.y - half.y, e.pos.x + half.x, e.pos.y + half.y], letter));
            }
        }
    }
    let solid = || all.iter().filter(|a| a.1 != '*').map(|a| a.0);
    let (left, right) = (solid().map(|b| b[0]).fold(me.x, f32::min), solid().map(|b| b[2]).fold(me.x, f32::max));
    let (left, right) = (left.max(me.x - 60.0), right.min(me.x + 60.0));
    let (low, high) = (solid().map(|b| b[1]).fold(me.y, f32::min).max(me.y - 8.0), solid().map(|b| b[3]).fold(me.y, f32::max));
    let high = (high + 2.0).min(me.y + 14.0);
    let (w, h) = ((((right - left) / CELL).ceil() as usize).max(1), (((high - low) / CELL).ceil() as usize).max(1));
    let mut rows = vec![vec!['.'; w]; h];
    // (Whoever is there is drawn over what is.)
    all.sort_by_key(|a| a.1.is_alphabetic() || a.1 == '@');
    for (b, letter) in &all {
        for (k, row) in rows.iter_mut().enumerate() {
            let y = high - (k as f32 + 0.5) * CELL;
            for (i, at) in row.iter_mut().enumerate() {
                let x = left + (i as f32 + 0.5) * CELL;
                // (Nothing thin is lost between two letters; nobody is in the floor they stand on.)
                let thin = 0.24;
                let low = if letter.is_alphabetic() || *letter == '@' { 0.0 } else { thin };
                if x >= b[0] - thin && x <= b[2] + thin && y >= b[1] - low && y <= b[3] + thin {
                    *at = *letter;
                }
            }
        }
    }
    let n = |v: f32| round2(v as f64);
    Ok(json!({
        "side": rows.into_iter().map(|r| r.into_iter().collect::<String>()).collect::<Vec<_>>(),
        "top_left": [n(left), n(high)],
        "legend": format!(
            "half a metre a letter from top_left [x, y], in the plane z = {}: # solid, = moves, ! hurts, * to be taken or only to see, @ a player, letters: characters by name",
            n(me.z)
        ),
    }))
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
