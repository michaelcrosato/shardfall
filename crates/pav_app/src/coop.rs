//! A shared world on 52in1 (Session Protocol v1, docs/AI_HUB.md): every player's character in one
//! world, run by the host: Shardfall's, or a game's of the hook (`Game::SEATS`). How the copies keep to one world is `crate::net`; this carries its
//! messages over the hub, runs its ticks on the simulation in place of the clock's, and reports
//! the round.

use pav_core::InputFrame;
use pav_core::arpg::ahead::Pose;
use serde_json::{Value, json};

use crate::hub::{self, Info};
use crate::net::{Guest, Host, Out};
use crate::simhost::SimHost;

/// The depth a party reaches to win the round.
pub const GOAL_DEPTH: u32 = 4;

enum Side {
    Host(Box<Host>),
    Guest(Box<Guest>),
}

pub struct Coop {
    /// The players in the round, by id (seat order); the first plays the game's own hero.
    pub seats: Vec<u32>,
    /// This copy's player (None: a host with no player of its own).
    pub me: Option<u32>,
    /// The player whose copy runs the world: only its word on it counts.
    host: u32,
    /// (None while its ticks run on the simulation.)
    side: Option<Side>,
    /// This player's own hero as it is to be drawn: ahead of the world, on a guest's copy.
    pub hero: Option<Pose>,
    pub finished: bool,
    /// Seconds since the page was last told how the round stands.
    said: f64,
    /// Played versus (`info.play`): the best score wins. Otherwise co-op: one side, and `won`
    /// says whether they did it together.
    pub versus: bool,
    /// The scene of the page's own game (`pav_core::games`); none: Shardfall.
    game: Option<String>,
    /// Who has left, at once: their hero goes with the next tick, and there may be none.
    gone: std::collections::BTreeSet<u32>,
}

impl Coop {
    pub fn new(info: &Info, game: Option<String>) -> Self {
        let mut seats: Vec<u32> = info.players.iter().map(|p| p.id).collect();
        seats.sort_unstable();
        seats.truncate(crate::net::SEATS);
        let me = info.playing().then_some(info.me);
        let side = match info.is_host {
            true => Side::Host(Box::new(Host::new(seats.clone(), me))),
            false => Side::Guest(Box::new(Guest::new(seats.clone(), me))),
        };
        let versus = info.versus();
        Self {
            seats,
            me,
            host: info.host,
            side: Some(side),
            hero: None,
            finished: false,
            said: 0.0,
            versus,
            game,
            gone: Default::default(),
        }
    }

    /// Who plays which character, in seat order (the same on every copy).
    pub fn cast(&self) -> Vec<(u32, &'static str)> {
        self.seats.iter().enumerate().map(|(k, s)| (*s, pav_core::arpg::round::SEAT_CHARACTERS[k % 4])).collect()
    }

    /// Builds the round's world, the same on every copy: the game's scene with a character for
    /// each player; in Shardfall depth 1, a hero each.
    pub fn build(&self, host: &SimHost, seed: u64) {
        let (cast, me, versus) = (self.cast(), self.me, self.versus);
        if let Some(scene) = self.game.clone() {
            return host.exec(move |sim| {
                match pav_core::Sim::new(&scene, seed) {
                    Ok(fresh) => *sim = fresh,
                    Err(e) => return log::error!("{e:#}"),
                }
                (sim.state.players.first, sim.state.players.versus) = (cast[0].0, versus);
                cast[1..].iter().for_each(|(seat, _)| sim.join(*seat, ""));
                sim.viewer = me;
            });
        }
        host.exec(move |sim| {
            let (first, first_char) = cast[0];
            *sim = pav_core::arpg::round::round_sim(seed, first_char);
            (sim.state.players.first, sim.state.players.versus) = (first, versus);
            if let Some(g) = sim.state.game.as_mut() {
                g.seat = first;
            }
            for (seat, character) in &cast[1..] {
                sim.join(*seat, character);
            }
            // This copy shows its own player's hero (the first player's is the game's own).
            sim.viewer = me;
        });
    }

    /// The scene it is played in.
    pub fn scene(&self) -> &str {
        self.game.as_deref().unwrap_or("level/1")
    }

    /// A message from another copy: the host's world ("w"), or a player's inputs ("i").
    pub fn message(&mut self, data: &Value, from: u32) {
        let text = |k: &str| data.get(k).and_then(|t| t.as_str());
        match &mut self.side {
            Some(Side::Host(h)) => {
                if let Some(t) = text("i") {
                    h.message(t, from);
                }
            }
            Some(Side::Guest(g)) => {
                if let Some(t) = text("w").filter(|_| from == self.host) {
                    g.message(t);
                }
            }
            None => {}
        }
    }

    /// A player left (the hub's `leave`): the host takes their hero out at the next tick.
    pub fn leave(&mut self, id: u32) {
        self.gone.insert(id);
        if let Some(Side::Host(h)) = &mut self.side {
            h.leave(id);
        }
    }

    pub fn is_host(&self) -> bool {
        matches!(self.side, Some(Side::Host(_)))
    }

    /// This copy's input for the frame, taken from the app: the stick, buttons, aim and one
    /// queued menu command. A frame too short for a tick leaves what happens once (a press, a
    /// command) for the one that has it. (Shardfall has no use for the bare devices.)
    fn take_input(host: &SimHost, due: bool, devices: bool) -> InputFrame {
        let mut slot = host.shared.input.lock().unwrap();
        let mut i = *slot;
        if !devices {
            i.raw = Default::default();
        }
        if !due {
            i.spend();
            return i;
        }
        slot.spend();
        drop(slot);
        i.cmd = host.shared.cmds.lock().unwrap().pop_front();
        i
    }

    /// One frame of the round: while it plays, the ticks that are due and what goes out.
    pub fn frame(&mut self, host: &SimHost, dt: f32, playing: bool) {
        let dt = dt as f64;
        let due = match &self.side {
            Some(Side::Host(h)) => h.due(dt),
            Some(Side::Guest(g)) => g.due(dt),
            None => false,
        };
        let input = Self::take_input(host, due || !playing, self.game.is_some());
        if !playing {
            return;
        }
        // The round as it stands, for the page to report should this copy be too slow to.
        self.said += dt;
        if self.is_host() && self.said > 1.0 {
            self.said = 0.0;
            hub::standby(&self.outcome(host).to_string());
        }
        let Some(side) = self.side.take() else { return };
        let done = host.drive(move |sim, show| {
            let mut events = Vec::new();
            let mut side = side;
            let into = match &mut side {
                Side::Host(h) => h.frame(sim, dt, &input, show),
                Side::Guest(g) => g.frame(sim, dt, &input, show, &mut events),
            };
            ((side, events), into)
        });
        let Some((mut side, events)) = done else { return };
        // What the player's own hero did sounds at once.
        host.shared.events.lock().unwrap().extend(events);
        let (key, out): (_, Vec<Out>) = match &mut side {
            Side::Host(h) => ("w", h.send(dt)),
            Side::Guest(g) => ("i", g.send(dt)),
        };
        self.hero = match &side {
            Side::Guest(g) => g.hero(),
            Side::Host(_) => None,
        };
        self.side = Some(side);
        for o in out {
            hub::send_text(key, &o.text, o.to, o.reliable);
        }
    }

    /// The host's report of the round.
    pub fn finish(&mut self, host: &SimHost) {
        if !self.is_host() || self.finished {
            return;
        }
        self.finished = true;
        hub::finish(&self.outcome(host));
    }

    /// The round's report as things stand: every player still in it with their score (a hook
    /// game's own, Shardfall's kills), and whether they have done it together.
    fn outcome(&self, host: &SimHost) -> Value {
        let (scores, won) = host
            .query(move |sim| match &sim.state.game {
                Some(g) => {
                    let party = g.party.iter().map(|m| (m.seat, m.hero.kills as f64));
                    let all = std::iter::once((g.seat, g.hero.kills as f64)).chain(party).collect();
                    (all, pav_core::arpg::round::standing(g).0 >= GOAL_DEPTH)
                }
                None => (sim.scores(), sim.outcome() == pav_core::games::Outcome::Won),
            })
            .unwrap_or_default();
        let here: Vec<_> = scores.into_iter().filter(|s| !self.gone.contains(&s.0)).collect();
        report(&here, won, self.versus)
    }

    /// The host: the round is decided before its time. In Shardfall the party is deep enough to
    /// win; a game of the hook says so itself.
    pub fn decided(&self, depth: u32, over: bool) -> bool {
        // (Against each other it is who has slain the most when time is up, wherever they are.)
        self.is_host() && if self.game.is_some() { over } else { depth >= GOAL_DEPTH && !self.versus }
    }
}

/// The round's report: co-op puts everyone in one place with the team's result; versus ranks
/// the players by score, best first.
fn report(scores: &[(u32, f64)], won: bool, versus: bool) -> Value {
    let by_seat: serde_json::Map<String, Value> = scores.iter().map(|(s, v)| (s.to_string(), json!(v))).collect();
    if !versus {
        let all: Vec<u32> = scores.iter().map(|(seat, _)| *seat).collect();
        return json!({ "standings": [all], "scores": by_seat, "won": won });
    }
    let mut ranked = scores.to_vec();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let mut standings: Vec<(f64, Vec<u32>)> = Vec::new();
    for (seat, v) in ranked {
        match standings.last_mut() {
            Some((at, level)) if *at == v => level.push(seat),
            _ => standings.push((v, vec![seat])),
        }
    }
    let standings: Vec<Vec<u32>> = standings.into_iter().map(|s| s.1).collect();
    json!({ "standings": standings, "scores": by_seat })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Side by side it is done when it is deep enough; against each other it goes on until time is up.
    #[test]
    fn a_race_is_not_over_because_somebody_is_deep() {
        let info = |play: &str| {
            let text = r##"{"me":0,"players":[{"id":0,"name":"A","color":"#fff"},{"id":1,"name":"B","color":"#fff"}],"host":0,"isHost":true,"mode":"shared-world","play":"PLAY","round":1,"seed":9,"limitMs":480000}"##;
            serde_json::from_str::<Info>(&text.replace("PLAY", play)).unwrap()
        };
        let over = |play: &str| [GOAL_DEPTH - 1, GOAL_DEPTH].map(|d| Coop::new(&info(play), None).decided(d, false));
        assert_eq!((over("co-op"), over("versus")), ([false, true], [false, false]));
    }

    #[test]
    fn co_op_is_one_place_and_versus_ranks_by_kills() {
        let kills = [(0, 5.0), (1, 9.0), (2, 5.0)];
        let c = report(&kills, true, false);
        assert_eq!(c["standings"], json!([[0, 1, 2]]));
        assert_eq!(c["won"], json!(true));
        let v = report(&kills, false, true);
        assert_eq!(v["standings"], json!([[1], [0, 2]]));
        assert!(v.get("won").is_none());
    }

    /// A press made on a frame too short for a tick waits for the one that has it: at 240 frames
    /// a second three in four have none.
    #[test]
    fn a_press_between_ticks_is_not_lost() {
        let json = r##"{"me":0,"players":[{"id":0,"name":"A","color":"#e8443a"}],"host":0,"isHost":true,"mode":"shared-world","round":1,"seed":5,"limitMs":60000}"##;
        let info: Info = serde_json::from_str(json).unwrap();
        for phase in 0..4 {
            let host = SimHost::start(pav_core::Sim::empty(1));
            let mut coop = Coop::new(&info, None);
            coop.build(&host, 5);
            for f in 0..40 {
                if f == 20 + phase {
                    let mut slot = host.shared.input.lock().unwrap();
                    slot.pressed |= pav_core::input::buttons::DODGE;
                }
                coop.frame(&host, 1.0 / 240.0, true);
            }
            let dodged = host.query(|sim| {
                let g = sim.state.game.as_ref().unwrap();
                g.actors[&g.hero_id.unwrap()].dodge_cd > 0.0
            });
            assert_eq!(dodged, Some(true), "pressed {phase} frames after a tick");
        }
    }

    /// The host's own player walks in a round of any size, from where everyone starts.
    #[test]
    fn everyone_can_walk_from_the_start() {
        for (game, n) in [(None, 2), (None, 4), (Some("starter"), 4)] {
            let players: Vec<Value> = (0..n).map(|id| json!({ "id": id, "name": "A", "color": "#e8443a" })).collect();
            let round = json!({
                "me": 0, "players": players, "host": 0, "isHost": true, "mode": "shared-world", "round": 1, "seed": 5
            });
            let info: Info = serde_json::from_value(round).unwrap();
            for way in [glam::Vec2::X, -glam::Vec2::X, glam::Vec2::Y] {
                let host = SimHost::start(pav_core::Sim::empty(1));
                let mut coop = Coop::new(&info, game.map(String::from));
                coop.build(&host, 5);
                let at = || host.query(|sim| sim.feet(sim.character_of(0).unwrap()).unwrap()).unwrap();
                let from = at();
                for _ in 0..60 {
                    host.shared.input.lock().unwrap().move_dir = way;
                    coop.frame(&host, 1.0 / 60.0, true);
                }
                let went = at().distance(from);
                assert!(went > 1.5, "{game:?}, {n} players, {way}: {went} m in a second");
            }
        }
    }
}
