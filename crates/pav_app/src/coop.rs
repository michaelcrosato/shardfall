//! A shared world on 52in1 (Session Protocol v1, docs/AI_HUB.md): every player's hero in one
//! world, run by the host. How the copies keep to one world is `crate::net`; this carries its
//! messages over the hub, runs its ticks on the simulation in place of the clock's, and reports
//! the round.

use std::collections::BTreeMap;

use pav_core::InputFrame;
use pav_core::arpg::ahead::Pose;
use serde_json::{Value, json};

use crate::hub::{self, Info};
use crate::net::{Guest, Host, Out};
use crate::simhost::SimHost;

/// The depth a party reaches to win the round.
pub const GOAL_DEPTH: u32 = 4;

enum Side {
    Host(Host),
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
    /// Played versus (`info.play`): the most kills wins. Otherwise co-op: one side, and `won`
    /// says whether the party got deep enough.
    pub versus: bool,
}

impl Coop {
    pub fn new(info: &Info) -> Self {
        let mut seats: Vec<u32> = info.players.iter().map(|p| p.id).collect();
        seats.sort_unstable();
        seats.truncate(crate::net::SEATS);
        let me = info.playing().then_some(info.me);
        let side = match info.is_host {
            true => Side::Host(Host::new(seats.clone(), me)),
            false => Side::Guest(Box::new(Guest::new(seats.clone(), me))),
        };
        Self { seats, me, host: info.host, side: Some(side), hero: None, finished: false, said: 0.0, versus: info.versus() }
    }

    /// Who plays which character, in seat order (the same on every copy).
    pub fn cast(&self) -> Vec<(u32, &'static str)> {
        self.seats.iter().enumerate().map(|(k, s)| (*s, pav_core::arpg::round::SEAT_CHARACTERS[k % 4])).collect()
    }

    /// Builds the round's world, the same on every copy: depth 1, a hero per player.
    pub fn build(&self, host: &SimHost, seed: u64) {
        let cast = self.cast();
        let me = self.me;
        host.exec(move |sim| {
            let (first, first_char) = cast[0];
            *sim = pav_core::arpg::round::round_sim(seed, first_char);
            if let Some(g) = sim.state.game.as_mut() {
                g.seat = first;
            }
            for (seat, character) in &cast[1..] {
                sim.add_party_hero(*seat, character);
            }
            // This copy shows its own player's hero (the first player's is the game's own).
            sim.viewer = me;
        });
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
        if let Some(Side::Host(h)) = &mut self.side {
            h.leave(id);
        }
    }

    pub fn is_host(&self) -> bool {
        matches!(self.side, Some(Side::Host(_)))
    }

    /// This copy's input for the frame, taken from the app: the stick, buttons, aim and one
    /// queued menu command. A frame too short for a tick leaves what happens once (a press, a
    /// command) for the one that has it.
    fn take_input(host: &SimHost, due: bool) -> InputFrame {
        let mut slot = host.shared.input.lock().unwrap();
        let mut i = *slot;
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
        let input = Self::take_input(host, due || !playing);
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

    /// The host's report of the round. Co-op: everyone in one place, won when the party reached
    /// the goal depth. Versus: by kills, best first. The kills are the scores either way.
    pub fn finish(&mut self, host: &SimHost) {
        if !self.is_host() || self.finished {
            return;
        }
        self.finished = true;
        hub::finish(&self.outcome(host));
    }

    /// The round's report as things stand: every player still in it, by their kills.
    fn outcome(&self, host: &SimHost) -> Value {
        let (kills, depth) = host
            .query(move |sim| {
                let g = sim.state.game.as_ref()?;
                let mut k: Vec<(u32, u64)> = vec![(g.seat, g.hero.kills)];
                k.extend(g.party.iter().map(|m| (m.seat, m.hero.kills)));
                Some((k, pav_core::arpg::round::standing(g).0))
            })
            .flatten()
            .unwrap_or_default();
        let scores: serde_json::Map<String, Value> = kills.iter().map(|(s, k)| (s.to_string(), json!(k))).collect();
        outcome(&kills, depth, self.versus, scores)
    }

    /// The host: the party is deep enough to win.
    pub fn goal_reached(&self, depth: u32) -> bool {
        self.is_host() && depth >= GOAL_DEPTH
    }
}

/// The round's report: co-op puts everyone in one place with the team's result; versus ranks
/// the players by kills.
fn outcome(kills: &[(u32, u64)], depth: u32, versus: bool, scores: serde_json::Map<String, Value>) -> Value {
    if versus {
        let mut by: BTreeMap<std::cmp::Reverse<u64>, Vec<u32>> = BTreeMap::new();
        for (seat, k) in kills {
            by.entry(std::cmp::Reverse(*k)).or_default().push(*seat);
        }
        let standings: Vec<Vec<u32>> = by.into_values().collect();
        json!({ "standings": standings, "scores": scores })
    } else {
        let all: Vec<u32> = kills.iter().map(|(seat, _)| *seat).collect();
        json!({ "standings": [all], "scores": scores, "won": depth >= GOAL_DEPTH })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn co_op_is_one_place_and_versus_ranks_by_kills() {
        let kills = [(0, 5), (1, 9), (2, 5)];
        let c = outcome(&kills, GOAL_DEPTH, false, Default::default());
        assert_eq!(c["standings"], json!([[0, 1, 2]]));
        assert_eq!(c["won"], json!(true));
        let v = outcome(&kills, 2, true, Default::default());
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
            let mut coop = Coop::new(&info);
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
}
