//! A round on the AI Hub (Session Protocol v1, docs/AI_HUB.md), the app's side: joining,
//! building the round's world, holding it until the hub's clock reaches 0, reporting progress
//! and the result, and showing the other players.
//!
//! - Parallel: each copy plays its own copy of the round from the same start.
//! - Ghost: the same, and each copy says where its hero is and how it stands (`crate::ghost`);
//!   the others' heroes are drawn where they are when they're on the same depth. They are view
//!   objects only, so they never touch this copy's world.
//! - Shared world: `crate::coop` (several heroes in one world), co-op or versus.
//! - Moments (52in1's challenges): each load plays one trial (`pav_core::arpg::trials`), the same
//!   on every copy; the copy reports whether its player cleared it, then holds still.

use std::collections::BTreeMap;
use std::sync::Arc;

use glam::Vec3;
use pav_core::arpg::ahead::Pose;
use pav_core::frame::{RenderFrame, RenderObject};

use crate::ghost::Ghost;
use crate::hub::{self, Event, Info};

/// Where the round is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Waiting for the hub's info.
    Joining,
    /// Built and ready: waiting for the start.
    Waiting,
    /// The start came: counting down to play.
    Countdown,
    Playing,
    /// Time is up (the result is in), waiting for the end.
    Over,
    /// The round is over: no input, no sound, nothing sent.
    Ended,
}

/// The seat colours the hub uses.
pub fn seat_color(id: u32) -> egui::Color32 {
    match id % 4 {
        0 => egui::Color32::from_rgb(0xe8, 0x44, 0x3a),
        1 => egui::Color32::from_rgb(0x3b, 0x82, 0xf6),
        2 => egui::Color32::from_rgb(0x22, 0xc5, 0x5e),
        _ => egui::Color32::from_rgb(0xf5, 0xb7, 0x00),
    }
}

/// What the app should do this frame.
#[derive(Default)]
pub struct RoundOut {
    /// Build the round's world: seed and the hero's character.
    pub build: Option<(u64, &'static str)>,
    /// Build the shared world (every player's hero) from this seed (`Round::coop`).
    pub build_shared: Option<u64>,
    /// Build this trial from the seed.
    pub build_trial: Option<(String, u64)>,
    /// Build this scene of a `pav_core::games` game from the seed.
    pub build_game: Option<(String, u64)>,
    /// Hold the world still.
    pub hold: bool,
    /// Let the player steer.
    pub input: bool,
    /// The round ended: silence.
    pub silent: bool,
}

pub struct Round {
    pub info: Option<Info>,
    pub phase: Phase,
    pub end_reason: String,
    built: bool,
    reported: bool,
    clock: f64,
    last_progress: f64,
    pace: crate::wire::Pace,
    look_sent: bool,
    pub ghosts: BTreeMap<u32, Ghost>,
    /// This player's depth and kills.
    pub standing: (u32, u64),
    /// The page's own game (a scene of `pav_core::games`), when it isn't Shardfall; and its score.
    game: Option<String>,
    score: Option<(f64, String)>,
    /// Milliseconds on the hub's clock (negative in the countdown).
    pub hub_time: f64,
    /// A shared world (`crate::coop`).
    pub coop: Option<crate::coop::Coop>,
    /// Time is up in a shared world: the host finishes the round.
    pub finish_due: bool,
    /// The players' names arrived: the app loads the fonts their scripts need.
    pub fonts_due: bool,
    /// The game has decided its outcome.
    over: bool,
    /// Moments: the trial as last seen, and whether the hero was down.
    trial: Option<pav_core::arpg::trials::TrialView>,
    hero_down: bool,
    /// What the page was last told to report should the game not answer in time.
    standby: String,
}

impl Round {
    /// `game`: the scene the page opens on, when that is a game of `pav_core::games`.
    pub fn new(game: Option<String>) -> Self {
        Self {
            info: None,
            phase: Phase::Joining,
            end_reason: String::new(),
            built: false,
            reported: false,
            clock: 0.0,
            last_progress: -10.0,
            pace: Default::default(),
            look_sent: false,
            ghosts: BTreeMap::new(),
            standing: (1, 0),
            game,
            score: None,
            hub_time: f64::NEG_INFINITY,
            coop: None,
            finish_due: false,
            fonts_due: false,
            over: false,
            trial: None,
            hero_down: false,
            standby: String::new(),
        }
    }

    /// The round ended for good: the app stops.
    pub fn ended(&self) -> bool {
        self.phase == Phase::Ended
    }

    /// Before the start: the hub's card is over the game, so it needs few frames (and other
    /// players' copies may still be loading on the same machine).
    pub fn idle(&self) -> bool {
        matches!(self.phase, Phase::Joining | Phase::Waiting)
    }

    /// The round's world is built: the round can start (`ready`, once, with no key press).
    pub fn built(&mut self) {
        if !self.built {
            self.built = true;
            self.phase = Phase::Waiting;
            hub::ready();
        }
    }

    /// One frame: the hub's events, the clock, reports. `frame` is the newest render frame.
    pub fn update(&mut self, frame: &RenderFrame, dt: f32) -> RoundOut {
        self.clock += dt as f64;
        let mut out = RoundOut::default();
        if self.info.is_none() {
            if let Some(info) = hub::info() {
                log::info!("round {}: {} players, mode {}, seed {}", info.round, info.players.len(), info.mode, info.seed);
                if info.shared() {
                    self.coop = Some(crate::coop::Coop::new(&info, self.game.clone()));
                    out.build_shared = Some(info.seed);
                } else if let Some(game) = &self.game {
                    out.build_game = Some((game.clone(), info.seed));
                } else if info.moments() {
                    let first = || pav_core::arpg::data::data().trials[0].id.clone();
                    out.build_trial = Some((info.moment.clone().unwrap_or_else(first), info.seed));
                } else {
                    // (Everyone plays the same hero: a race is fair from its start.)
                    out.build = Some((info.seed, pav_core::arpg::round::SEAT_CHARACTERS[0]));
                }
                for p in info.players.iter().filter(|p| p.id != info.me && info.ghost()) {
                    self.ghosts.insert(p.id, Ghost::new(p.name.clone(), info.color(p.id)));
                }
                self.info = Some(info);
                self.fonts_due = true;
            }
            out.hold = true;
            return out;
        }
        if let Some(g) = &frame.game {
            if let pav_core::arpg::Place::Level(n) = g.place {
                self.standing.0 = self.standing.0.max(n);
            }
            self.standing.1 = g.hero.as_ref().map_or(0, |h| h.kills);
            if g.trial.is_some() {
                self.trial = g.trial.clone();
                self.hero_down = g.hero.as_ref().is_none_or(|h| h.dead);
            }
        }
        if self.game.is_some() {
            self.score.clone_from(&frame.hud.score);
            self.over = frame.hud.over;
        }
        for e in hub::events() {
            self.event(e);
        }
        self.hub_time = hub::time();
        if self.phase == Phase::Countdown && self.hub_time >= 0.0 {
            self.phase = Phase::Playing;
        }
        let info = self.info.clone().unwrap_or_default();
        // Progress from the moment this copy is ready: the hub shows it on the scoreboard. (What
        // the page would report for it goes along, should it be too slow to at the end.)
        let live = matches!(self.phase, Phase::Waiting | Phase::Countdown | Phase::Playing);
        if live && !self.reported && (info.parallel() || info.ghost()) && self.clock - self.last_progress >= 1.0 {
            self.last_progress = self.clock;
            let (depth, kills) = self.standing;
            let label = pav_core::lines::logical("session.progress", &[("depth", depth.into()), ("kills", kills.into())]);
            let (score, label) = match (&self.game, &self.score) {
                (Some(_), s) => s.clone().unwrap_or_default(),
                _ => (pav_core::arpg::round::score(depth, kills), label),
            };
            hub::progress(score, &label);
            self.stand_by();
        }
        if info.ghost() && live {
            self.send_ghost(frame, dt);
        }
        for g in self.ghosts.values_mut() {
            g.step(self.hub_time, dt as f64);
        }
        // The outcome is reported once, when the game decides it (a moment won or missed, a game's
        // own win or loss); then the world holds still: no game-over screen, no second try, no next
        // moment. What comes next is the hub's to deal.
        if info.moments() {
            self.stand_by();
            self.over = self.trial.as_ref().is_some_and(|t| t.over);
        }
        let decided = self.over && !info.shared();
        if decided && self.phase == Phase::Playing {
            self.report();
        }
        // A shared world steps by the host's ticks (`coop`), never by the clock.
        out.hold = !matches!(self.phase, Phase::Playing) || self.coop.is_some() || decided;
        out.input = self.phase == Phase::Playing && !decided;
        out.silent = self.phase == Phase::Ended;
        out
    }

    fn event(&mut self, e: Event) {
        match e {
            Event::Start { in_ms } => {
                log::info!("round starts in {in_ms} ms");
                if matches!(self.phase, Phase::Joining | Phase::Waiting) {
                    self.phase = Phase::Countdown;
                }
            }
            Event::Message { data, from, sent } => self.message(data, from, sent),
            Event::Leave { id, reason } => {
                log::info!("player {id} left ({reason})");
                self.ghosts.remove(&id);
                if let Some(c) = self.coop.as_mut() {
                    c.leave(id);
                }
            }
            Event::TimeUp { grace_ms } => {
                log::info!("time is up ({grace_ms} ms to report)");
                self.finish_due = self.coop.is_some();
                self.report();
                if self.phase != Phase::Ended {
                    self.phase = Phase::Over;
                }
            }
            Event::End { reason, .. } => {
                log::info!("round ended: {reason}");
                self.end_reason = reason;
                self.phase = Phase::Ended;
            }
        }
    }

    /// Moments: the trial's result as it stands, as the hub takes it (whether the goal is
    /// reached, or would be if time were called now; how far the player is, out of how much, and
    /// what that counts). A trial with no finish line has no `won`.
    fn trial_result(&self) -> serde_json::Value {
        use pav_core::arpg::trials::Goal;
        let Some(t) = &self.trial else { return serde_json::json!({ "won": false, "score": 0, "target": 1 }) };
        let mut r = serde_json::json!({ "score": t.score, "target": t.target, "label": t.label() });
        if t.goal != Goal::Most {
            let won = t.outcome.unwrap_or(t.goal == Goal::Survive && !self.hero_down);
            r["won"] = won.into();
            if won {
                r["score"] = t.target.into();
            }
        }
        r
    }

    /// This player's result as it stands. Parallel and ghost: the depth reached, then kills, or a
    /// game's own score. Moments: the trial's (`trial_result`).
    fn result(&self) -> serde_json::Value {
        if self.info.as_ref().is_some_and(|i| i.moments()) {
            return self.trial_result();
        }
        if self.game.is_some() {
            return serde_json::json!({ "score": self.score.as_ref().map_or(0.0, |s| s.0) });
        }
        let (depth, kills) = self.standing;
        let depth_label = pav_core::lines::logical("session.stat.depth", &[]);
        let kills_label = pav_core::lines::logical("session.stat.kills", &[]);
        serde_json::json!({
            "score": pav_core::arpg::round::score(depth, kills),
            "stats": { depth_label: depth, kills_label: kills },
        })
    }

    /// Tells the page the result as it stands, when it is another than before.
    fn stand_by(&mut self) {
        let now = self.result().to_string();
        if now != self.standby {
            hub::standby(&now);
            self.standby = now;
        }
    }

    /// Reports this player's result, once.
    fn report(&mut self) {
        if self.reported || self.info.as_ref().is_none_or(|i| i.shared()) {
            return;
        }
        self.reported = true;
        let mut r = self.result();
        if self.info.as_ref().is_some_and(|i| i.moments()) {
            r["time"] = hub::time().max(0.0).round().into();
        }
        hub::result(&r);
    }

    fn message(&mut self, data: serde_json::Value, from: u32, sent: f64) {
        if let Some(c) = self.coop.as_mut() {
            c.message(&data, from);
            return;
        }
        let now = hub::time();
        let Some(g) = self.ghosts.get_mut(&from) else { return };
        if let Some(def) = data.get("look") {
            g.def = serde_json::from_value(def.clone()).ok().map(Arc::new);
        } else if now.is_finite() {
            g.hear(now, sent, &data);
        }
    }

    /// Ghost: this hero's look (once), and where it is and how it stands, thirty times a second.
    fn send_ghost(&mut self, frame: &RenderFrame, dt: f32) {
        let Some(me) = frame.player.and_then(|pid| frame.objects.iter().find(|o| o.id == pid)) else { return };
        let Some(puppet) = &me.puppet else { return };
        if !self.look_sent {
            let def = puppet.def.as_deref().cloned().unwrap_or_else(|| frame.puppet_def.clone());
            self.look_sent = hub::send(&serde_json::json!({ "look": def }), None, true);
        }
        let place = frame.place;
        for _ in 0..self.pace.due(dt as f64, crate::wire::GHOST) {
            let pose = Pose { pos: me.pos, feet_offset: puppet.feet_offset, state: puppet.state, rig: None, ride: None };
            hub::send(&crate::ghost::report(place, &pose), None, false);
        }
    }

    /// The other players' heroes on this depth, as objects to draw (copied from this player's
    /// own hero, so they look and light the same).
    pub fn ghost_objects(&self, frame: &RenderFrame) -> Vec<RenderObject> {
        let Some(pid) = frame.player else { return Vec::new() };
        let Some(me) = frame.objects.iter().find(|o| o.id == pid) else { return Vec::new() };
        let place = frame.place;
        let mut out = Vec::new();
        for (id, g) in &self.ghosts {
            let Some((_, pose)) = g.shown.as_ref().filter(|s| s.0 == place) else { continue };
            let mut o = pose.object(me);
            o.id = pav_core::EntityId(u32::MAX - 16 - id);
            if let Some(p) = o.puppet.as_mut() {
                p.def = Some(g.def.clone().unwrap_or_else(|| Arc::new(frame.puppet_def.clone())));
                p.tint = Some(([g.color.r() as f32 / 255.0, g.color.g() as f32 / 255.0, g.color.b() as f32 / 255.0], 0.18));
            }
            out.push(o);
        }
        out
    }

    /// This player's own hero as it is to be drawn, where it is ahead of the world.
    pub fn own_hero(&self) -> Option<&Pose> {
        self.coop.as_ref()?.hero.as_ref()
    }

    /// What this copy draws in place of the frame's own objects or besides them: the ghosts,
    /// and its player's hero ahead of a shared world.
    pub fn extra_objects(&self, frame: &RenderFrame) -> Vec<RenderObject> {
        let mut out = self.ghost_objects(frame);
        let mine = frame.player.and_then(|id| frame.objects.iter().find(|o| o.id == id));
        if let (Some(pose), Some(me)) = (self.own_hero(), mine) {
            out.push(pose.object(me));
            // (And what they drive.)
            let wheels = pose.ride.and_then(|r| frame.objects.iter().find(|o| o.id == r.0));
            out.extend(wheels.and_then(|o| pose.ride_object(o)));
        }
        out
    }

    /// Tells the hub where this copy shows every player this frame (its own too).
    pub fn say_drawn(&self, prev: &RenderFrame, curr: &RenderFrame, alpha: f32) {
        let Some(info) = self.info.as_ref().filter(|_| matches!(self.phase, Phase::Playing | Phase::Over)) else { return };
        let shown = |id: pav_core::EntityId| {
            let o = curr.objects.iter().find(|o| o.id == id)?;
            Some(pav_view::build::between(prev.objects.iter().find(|p| p.id == id), o, alpha).pos)
        };
        if info.ghost() {
            if let Some(at) = curr.player.and_then(shown) {
                hub::drawn(info.me, at);
            }
            let place = curr.place;
            for (id, g) in &self.ghosts {
                if let Some((_, p)) = g.shown.as_ref().filter(|s| s.0 == place) {
                    hub::drawn(*id, p.pos);
                }
            }
        } else if self.coop.is_some() {
            // (Who is left alone has no seats to tell apart: they are still there to be seen.)
            let alone = curr.player.filter(|_| curr.seats.is_empty()).map(|id| (info.me, id));
            for (seat, id) in curr.seats.iter().copied().chain(alone) {
                let own = self.own_hero().filter(|_| info.playing() && seat == info.me);
                if let Some(at) = own.map(|p| p.pos).or_else(|| shown(id)) {
                    hub::drawn(seat, at);
                }
            }
        }
    }

    /// Ghosts' names over their heads, the countdown, and the wait before the start.
    pub fn overlay(&self, ctx: &egui::Context, frame: &RenderFrame, view_proj: glam::Mat4) {
        let screen = ctx.content_rect();
        let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("round")));
        let place = frame.place;
        for (g, pose) in self.ghosts.values().filter_map(|g| Some((g, g.shown.as_ref().filter(|s| s.0 == place)?))) {
            let head = view_proj.project_point3(pose.1.pos + Vec3::Y * 1.4);
            if head.z < 0.0 || head.z > 1.0 || head.x.abs() > 1.2 || head.y.abs() > 1.2 {
                continue;
            }
            let at = egui::pos2((head.x * 0.5 + 0.5) * screen.width(), (0.5 - head.y * 0.5) * screen.height());
            let name = if g.name.is_empty() { "?".to_string() } else { g.name.clone() };
            p.text(
                at + egui::vec2(1.0, 1.0),
                egui::Align2::CENTER_BOTTOM,
                &name,
                egui::FontId::proportional(14.0),
                egui::Color32::from_black_alpha(200),
            );
            p.text(at, egui::Align2::CENTER_BOTTOM, &name, egui::FontId::proportional(14.0), g.color);
        }
        // A shared world: the other players' names over their characters.
        if let Some(info) = self.info.as_ref().filter(|_| self.coop.is_some()) {
            for (seat, id) in frame.seats.iter().filter(|(s, _)| Some(*s) != info.playing().then_some(info.me)) {
                let Some(o) = frame.objects.iter().find(|o| o.id == *id) else { continue };
                let head = view_proj.project_point3(o.pos + Vec3::Y * 1.35);
                if head.z < 0.0 || head.z > 1.0 || head.x.abs() > 1.2 || head.y.abs() > 1.2 {
                    continue;
                }
                let at = egui::pos2((head.x * 0.5 + 0.5) * screen.width(), (0.5 - head.y * 0.5) * screen.height());
                let name = info.name(*seat);
                p.text(
                    at + egui::vec2(1.0, 1.0),
                    egui::Align2::CENTER_BOTTOM,
                    &name,
                    egui::FontId::proportional(14.0),
                    egui::Color32::from_black_alpha(200),
                );
                p.text(at, egui::Align2::CENTER_BOTTOM, &name, egui::FontId::proportional(14.0), info.color(*seat));
            }
        }
        let center = screen.center();
        match self.phase {
            Phase::Joining | Phase::Waiting => {
                p.text(
                    center + egui::vec2(0.0, screen.height() * 0.25),
                    egui::Align2::CENTER_CENTER,
                    pav_core::t!("session.waiting"),
                    egui::FontId::proportional(22.0),
                    egui::Color32::from_rgb(240, 198, 112),
                );
            }
            Phase::Countdown => {
                let left = (-self.hub_time / 1000.0).ceil().max(1.0) as i64;
                p.text(
                    center,
                    egui::Align2::CENTER_CENTER,
                    pav_core::lines::format_int(&pav_core::lines::language(), left),
                    egui::FontId::proportional(96.0),
                    egui::Color32::from_rgb(240, 198, 112),
                );
            }
            _ => {}
        }
    }
}
