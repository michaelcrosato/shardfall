//! Several players in one world: a game of the hook says how many with `Game::SEATS`, and its
//! rules go over `sim.players()` instead of the one player. The rest is the engine's: who sits
//! where, a character for each in their seat's colour, their input, whose screen a copy of the
//! world is (`Sim::me`), and online, on 52in1, the same world on everybody's device
//! (docs/AI_HUB.md): every copy steps it with the same inputs, and a player's own character
//! answers at once.
//!
//! Seats are numbers the app hands out (52in1's player ids). The first player is the one a game
//! alone has (`SimState::player`); the others come and go with [`Sim::join`] and [`Sim::leave`]
//! and act by [`Sim::steer`], in Shardfall too (`arpg::party`). All three are recorded, so a
//! world of several rewinds and replays like any other.

use glam::Vec3;
use serde::{Deserialize, Serialize};

use crate::entity::{BodyKind, EntityId, Spawn};
use crate::history::Act;
use crate::input::InputFrame;
use crate::sim::Sim;

/// The seats' colours, as 52in1 shows its players.
pub const SEAT_COLORS: [&str; 4] = ["#e8443a", "#3b82f6", "#22c55e", "#f5b700"];

/// The colour of a seat.
pub fn seat_color(seat: u32) -> &'static str {
    SEAT_COLORS[seat as usize % SEAT_COLORS.len()]
}

/// Someone who plays.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Player {
    pub seat: u32,
    /// Their character.
    pub id: EntityId,
    /// What they do this tick.
    pub input: InputFrame,
}

/// Who plays in this world: part of `SimState`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Players {
    /// The first player's seat, and what they do this tick.
    pub first: u32,
    pub first_input: InputFrame,
    /// The others, by seat.
    pub others: Vec<Player>,
    /// They play against each other (a 52in1 round of that kind), not side by side.
    pub versus: bool,
}

/// The same held, with nothing newly pressed: what a player does on until more is heard.
pub fn carried(i: &InputFrame) -> InputFrame {
    let mut i = *i;
    i.spend();
    (i.pressed, i.cmd) = (0, None);
    i
}

/// Two ticks of a player's as one, for a copy of the world that is behind them: none when both do something (a
/// press, a command, a button or a row taken), for one of the two would be lost or come at the same time as the other.
pub fn joined(a: &InputFrame, b: &InputFrame) -> Option<InputFrame> {
    let does = |f: &InputFrame| {
        f.pressed != 0 || f.cmd.is_some() || f.raw.menu || f.raw.choice != 0 || f.raw.turn != 0 || f.raw.taken != 0
    };
    if does(a) && does(b) {
        return None;
    }
    let mut both = *b;
    if does(a) {
        // (With the aim it was made with, and the way they were going: a dodge goes there.)
        (both.pressed, both.cmd, both.aim) = (a.pressed, a.cmd, a.aim.or(b.aim));
        (both.move_dir, both.vertical, both.raw.left) = (a.move_dir, a.vertical, a.raw.left);
        (both.raw.menu, both.raw.choice, both.raw.turn, both.raw.taken) = (a.raw.menu, a.raw.choice, a.raw.turn, a.raw.taken);
    } else {
        both.aim = b.aim.or(a.aim);
    }
    // How far the view turned is by the tick: both turns.
    both.raw.look = a.raw.look + b.raw.look;
    Some(both)
}

impl crate::sim::SimState {
    /// Whether somebody plays this character.
    pub(crate) fn played(&self, id: EntityId) -> bool {
        self.player == Some(id)
            || self.players.others.iter().any(|p| p.id == id)
            || self.game.iter().any(|g| g.party.iter().any(|m| m.id == Some(id)))
    }

    /// Those who play together with `id`, when it is a player's (none where one plays alone).
    pub(crate) fn fellows(&self, id: EntityId) -> Vec<EntityId> {
        let others = self.players.others.iter().map(|p| p.id);
        let party = self.game.iter().flat_map(|g| g.party.iter().filter_map(|m| m.id));
        let mut all: Vec<EntityId> = self.player.into_iter().chain(others).chain(party).collect();
        if all.len() < 2 || !all.contains(&id) {
            return Vec::new();
        }
        all.retain(|o| *o != id);
        all
    }
}

impl Sim {
    /// Everyone who plays, by seat, with what they do this tick. (One, but where others have
    /// joined: a game with `SEATS` of more.)
    pub fn players(&self) -> Vec<Player> {
        let p = &self.state.players;
        let first = self.state.player.map(|id| Player { seat: p.first, id, input: p.first_input });
        let mut all: Vec<Player> = first.into_iter().chain(p.others.iter().copied()).collect();
        all.sort_by_key(|p| p.seat);
        all
    }

    /// Whether this character is a player's.
    pub fn plays(&self, id: EntityId) -> bool {
        self.state.player == Some(id) || self.state.players.others.iter().any(|p| p.id == id)
    }

    /// The character of the player whose screen this is: what a game's `hud`, `screen`, `score`
    /// and `bot` are about.
    pub fn me(&self) -> Option<EntityId> {
        let other = self.viewer.and_then(|v| self.state.players.others.iter().find(|p| p.seat == v)).map(|p| p.id);
        other.or(self.state.player)
    }

    /// The seat of the player whose screen this is.
    pub fn my_seat(&self) -> u32 {
        let p = &self.state.players;
        self.viewer.filter(|v| p.others.iter().any(|o| o.seat == *v)).unwrap_or(p.first)
    }

    /// The player nearest to a point (feet), if there is any.
    pub fn nearest_player(&self, to: Vec3) -> Option<(EntityId, Vec3)> {
        let feet = self.players().into_iter().filter_map(|p| Some((p.id, self.feet(p.id)?)));
        feet.min_by(|a, b| a.1.distance_squared(to).total_cmp(&b.1.distance_squared(to)))
    }

    /// Whether those who play together are against each other (`Players::versus`).
    pub fn set_versus(&mut self, on: bool) {
        self.note(|| Act::Versus(on));
        self.state.players.versus = on;
    }

    /// Another player comes into the world in `seat`: in Shardfall as `character`, in a game of
    /// the hook as `Game::join` has it.
    pub fn join(&mut self, seat: u32, character: &str) {
        self.note(|| Act::Join(seat, character.into()));
        if self.state.game.is_some() {
            return self.join_party(seat, character);
        }
        let playing = self.players();
        let open = self.play().is_some_and(|g| playing.len() < g.seats() as usize);
        if !open || playing.iter().any(|p| p.seat == seat) {
            return;
        }
        let Some(mut g) = self.state.play.take() else { return };
        let id = g.join(self, seat);
        self.state.play = Some(g);
        if let Some(id) = id {
            self.state.players.others.push(Player { seat, id, input: InputFrame::default() });
            self.state.players.others.sort_by_key(|p| p.seat);
        }
    }

    /// A player goes, and their character with them. When it was the first, the next one is the
    /// first from then on (alone, they stay).
    pub fn leave(&mut self, seat: u32) {
        self.note(|| Act::Leave(seat));
        if self.state.game.is_some() {
            return self.leave_party(seat);
        }
        let p = &mut self.state.players;
        let gone = if p.first == seat && !p.others.is_empty() {
            let next = p.others.remove(0);
            (p.first, p.first_input) = (next.seat, carried(&next.input));
            self.state.player.replace(next.id)
        } else {
            p.others.iter().position(|o| o.seat == seat).map(|i| p.others.remove(i).id)
        };
        let Some(id) = gone else { return };
        if let Some(mut g) = self.state.play.take() {
            g.leave(self, seat, id);
            self.state.play = Some(g);
        }
    }

    /// Everyone who plays in `from` comes along to this freshly built scene of the same game.
    pub(crate) fn bring_players(&mut self, from: &Players) {
        let p = &mut self.state.players;
        (p.first, p.first_input, p.versus) = (from.first, carried(&from.first_input), from.versus);
        for o in &from.others {
            self.join(o.seat, "");
            self.steer(o.seat, carried(&o.input));
        }
    }

    /// What a player other than the first does from the next tick on.
    pub fn steer(&mut self, seat: u32, input: InputFrame) {
        let input = input.plain();
        let was = match &self.state.game {
            Some(g) => g.party.iter().find(|m| m.seat == seat).map(|m| m.input),
            None => self.state.players.others.iter().find(|p| p.seat == seat).map(|p| p.input),
        };
        if was.is_none_or(|w| w == input) {
            return;
        }
        self.note(|| Act::Input(seat, input));
        match &mut self.state.game {
            Some(g) => g.party.iter_mut().filter(|m| m.seat == seat).for_each(|m| m.input = input),
            None => self.state.players.others.iter_mut().filter(|p| p.seat == seat).for_each(|p| p.input = input),
        }
    }

    /// A character for a player who joins: beside where the first one starts, in the colour of
    /// their seat. What `Game::join` does by default.
    pub fn spawn_beside(&mut self, seat: u32) -> EntityId {
        if !self.walks() {
            return self.spawn_pointer(&format!("player {seat}"));
        }
        let n = self.state.players.others.len();
        let start = self.state.spawn;
        // The first open spot round the start (a wall may stand on one side).
        let spot = |k: usize| start + Vec3::new([1.2, -1.2, 0.0, 0.0][k % 4], 0.0, [0.0, 0.0, 1.2, -1.2][k % 4]);
        let eye = Vec3::Y * 0.6;
        let open = |at: &Vec3| self.raycast(start + eye, *at - start, 1.7, self.state.player).is_none();
        let at = (n..n + 4).map(spot).find(open).unwrap_or(start);
        let id = self.spawn_character(&format!("player {seat}"), at);
        self.wear_seat(id, seat);
        // (Once there are several, the first wears their seat's colour too.)
        if let (Some(first), true) = (self.state.player, n == 0) {
            self.wear_seat(first, self.state.players.first);
        }
        id
    }

    /// Whether the player has a character: in a level with `player = false` they only point and take.
    pub fn walks(&self) -> bool {
        self.player().is_none_or(|p| p.character.is_some())
    }

    /// Somebody who plays without a character: a place at the start, which nothing meets and nobody sees.
    pub(crate) fn spawn_pointer(&mut self, name: &str) -> EntityId {
        let at = self.state.spawn;
        self.spawn(Spawn::new(name, at).body(BodyKind::None))
    }

    fn wear_seat(&mut self, id: EntityId, seat: u32) {
        let mut def = self.config.puppet.clone();
        def.shirt = seat_color(seat).into();
        if let Some(c) = self.state.entities.get_mut(id).and_then(|e| e.character.as_mut()) {
            c.puppet = Some(std::sync::Arc::new(def));
        }
    }

    /// What each player's bot would do now: `Game::bot`, asked for each in turn.
    pub fn bots(&mut self) -> Vec<(u32, InputFrame)> {
        let (seats, me): (Vec<u32>, _) = (self.players().iter().map(|p| p.seat).collect(), self.viewer);
        let inputs = seats
            .into_iter()
            .map(|seat| {
                self.viewer = Some(seat);
                (seat, self.bot_input())
            })
            .collect();
        self.viewer = me;
        inputs
    }

    /// Whether somebody plays in this seat, if only waiting to get up again.
    pub fn seated(&self, seat: u32) -> bool {
        let p = &self.state.players;
        match &self.state.game {
            Some(g) => g.seat == seat || g.party.iter().any(|m| m.seat == seat),
            None => p.first == seat || p.others.iter().any(|o| o.seat == seat),
        }
    }

    /// Everyone's seat and character where several play, in any game.
    pub fn seats(&self) -> Vec<(u32, EntityId)> {
        match &self.state.game {
            Some(g) => g.hero_seats(),
            None if self.state.players.others.is_empty() => Vec::new(),
            None => self.players().iter().map(|p| (p.seat, p.id)).collect(),
        }
    }

    /// One tick with everybody's input by seat (who isn't named does on as before).
    pub fn step_all(&mut self, inputs: &[(u32, InputFrame)]) {
        let first = self.hand_out(inputs);
        self.step(&first);
    }

    /// Gives each player but the first what they do; the first one's comes back.
    pub(crate) fn hand_out(&mut self, inputs: &[(u32, InputFrame)]) -> InputFrame {
        let seat = self.state.game.as_ref().map_or(self.state.players.first, |g| g.seat);
        let mut first = carried(&self.state.players.first_input);
        for (s, i) in inputs {
            if *s == seat {
                first = *i;
            } else {
                self.steer(*s, *i);
            }
        }
        first
    }

    /// The character in a seat, in any game.
    pub fn character_of(&self, seat: u32) -> Option<EntityId> {
        match &self.state.game {
            Some(g) => match g.seat_slot(seat)? {
                None => g.hero_id,
                Some(i) => g.party[i].id,
            },
            None => self.players().iter().find(|p| p.seat == seat).map(|p| p.id),
        }
    }

    /// How everyone stands in a game of the hook (`Game::score`), by seat.
    pub fn scores(&mut self) -> Vec<(u32, f64)> {
        let me = self.viewer;
        let seats: Vec<u32> = self.players().iter().map(|p| p.seat).collect();
        let scores = seats
            .into_iter()
            .map(|seat| {
                self.viewer = Some(seat);
                (seat, self.play().and_then(|g| g.score(self)).map_or(0.0, |s| s.0))
            })
            .collect();
        self.viewer = me;
        scores
    }

    /// The other players' characters do what their players do, unless the game has said.
    pub(crate) fn steer_others(&self, inputs: &mut std::collections::BTreeMap<EntityId, InputFrame>) {
        for p in &self.state.players.others {
            inputs.entry(p.id).or_insert(p.input);
        }
    }

    /// After a tick: a press was one tick's.
    pub(crate) fn spend_inputs(&mut self) {
        let p = &mut self.state.players;
        p.first_input = carried(&p.first_input);
        p.others.iter_mut().for_each(|o| o.input = carried(&o.input));
    }
}
