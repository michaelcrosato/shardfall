//! The two sides of a shared world (docs/AI_HUB.md): the host's copy runs it, the guests show
//! it. Nothing here knows the hub or the window: `coop` carries the messages and the ticks.
//!
//! Any game whose world several can play in works the same: Shardfall, and those of the hook
//! with `Game::SEATS` (`pav_core::games::players`).
//!
//! - **The world is its inputs.** Every copy builds the same world from the round's seed and
//!   steps it with the same inputs, tick by tick, so what travels is each tick's inputs
//!   (`Tick`), a byte or two when nothing is new. The host says how its world stands now and
//!   then (a hash). A copy that differs says so, and is sent the host's world as it is, in
//!   pieces (a hundred kilobytes): it goes on from that, and they are one again in a second or two.
//! - **Nothing waits for a lost packet.** The host sends every tick again until each guest has
//!   it, and a guest every input again until the host has used it, over thirty times a second,
//!   unreliably. Where that doesn't fit a packet, the newest ticks go in each, and the older ones a
//!   stretch at a time. A guest further behind than that covers gets what it lacks once, reliably.
//! - **Nobody waits for anybody.** The host steps on time whatever has come: a player whose
//!   input is late keeps doing what they last did, and one whose inputs bunched up catches up
//!   two at a time. A guest shows the world a few ticks behind the newest one it has, so that
//!   late and lost packets don't show, and plays a little faster or slower to stay there.
//! - **A player's own hero is played ahead** (`pav_core::arpg::ahead`): it answers on the frame
//!   the player acts. When the host's world, having used the same inputs, has it elsewhere, it
//!   is taken from there again and slides over the difference.

use std::collections::{BTreeMap, VecDeque};
use std::mem::{Discriminant, discriminant};

use glam::Vec3;
use pav_core::arpg::ahead::{Ahead, Pose};
use pav_core::{EntityId, InputFrame, Sim, SimEvent};
use web_time::Instant;

use crate::wire::{PACKET, Pace, Reader, SHARED, Writer, carried, get_input, joined, put_input, quantized};

/// The world's ticks per second (the game's default rate).
pub const HZ: f64 = 60.0;
/// Seats in a round, at most.
pub const SEATS: usize = 4;
/// The host hashes its world every this many ticks.
const HASH_EVERY: u32 = 120;
/// Ticks without a word from a player after which their hero does nothing (half a second).
const SILENT: u32 = 30;
/// So many of a player's inputs the host has not heard of (a second and a quarter) are what they did while the line was
/// down: that is over, and they go on with the last few. (A packet holds twenty or so: behind by more, they would stay
/// behind for good.)
const STALE: u32 = 75;
const LAST_FEW: u32 = 12;
/// A message that carries a piece of a world says so where others have the tick of a hash; the seconds between two
/// worlds sent, at least.
const WORLD: u32 = u32::MAX;
const MENDED: f64 = 3.0;
/// Seconds between two pieces of a world to the same guest: 30 KB a second beside the 33 of the ticks, of the 66 the hub
/// lets a copy send each other one.
const PIECE_EVERY: f64 = 0.4;
/// A guest this many ticks behind is sent what it lacks reliably.
const FAR_BEHIND: u32 = 50;
/// The newest ticks go out at once whatever else there is to send: each in three packets running.
const FRESH: u32 = 6;
/// Bytes of a reliable catch-up (the hub takes 16 KB of JSON).
const CATCH_UP: usize = 9_000;

/// One tick of the world: each seat's input (in seat order), how many of that player's own
/// inputs it used (up to 3) and how many more it let go (`STALE`), and the seats whose heroes leave at it (bits).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tick {
    pub inputs: [InputFrame; SEATS],
    pub used: [u8; SEATS],
    pub over: [u8; SEATS],
    pub gone: u8,
}

impl Tick {
    /// So many of a player's inputs are behind them with this tick.
    fn spent(&self, seat: usize) -> u32 {
        (self.used[seat] + self.over[seat]) as u32
    }
}

/// What every copy does to its world for a tick.
fn apply(sim: &mut Sim, seats: &[u32], t: &Tick) {
    for (k, seat) in seats.iter().enumerate() {
        if t.gone >> k & 1 == 1 {
            sim.leave(*seat);
        }
    }
    let inputs: Vec<(u32, InputFrame)> = seats.iter().copied().zip(t.inputs).collect();
    sim.step_all(&inputs);
}

fn put_tick(w: &mut Writer, t: &Tick, before: &Tick, seats: usize) {
    let new: Vec<bool> = (0..seats).map(|k| t.inputs[k] != carried(&before.inputs[k])).collect();
    let mask = new.iter().enumerate().fold(0u8, |m, (k, n)| m | (*n as u8) << k);
    let over = t.over.iter().any(|o| *o > 0);
    w.u8(mask | if t.gone != 0 { 0x10 } else { 0 } | if over { 0x20 } else { 0 });
    w.u8((0..seats).fold(0, |u, k| u | (t.used[k] & 3) << (2 * k)));
    if t.gone != 0 {
        w.u8(t.gone);
    }
    if over {
        t.over[..seats].iter().for_each(|o| w.u8(*o));
    }
    for k in (0..seats).filter(|k| new[*k]) {
        put_input(w, &t.inputs[k], &before.inputs[k]);
    }
}

fn get_tick(r: &mut Reader, before: &Tick, seats: usize) -> Tick {
    let mut t = Tick::default();
    let mask = r.u8();
    let used = r.u8();
    if mask & 0x10 != 0 {
        t.gone = r.u8();
    }
    if mask & 0x20 != 0 {
        t.over[..seats].iter_mut().for_each(|o| *o = r.u8());
    }
    for k in 0..seats {
        t.used[k] = used >> (2 * k) & 3;
        t.inputs[k] = if mask >> k & 1 == 1 { get_input(r, &before.inputs[k]) } else { carried(&before.inputs[k]) };
    }
    t
}

/// A message to send: to one player, or to all; and whether it must arrive.
#[derive(Clone, Debug)]
pub struct Out {
    pub to: Option<u32>,
    pub text: String,
    pub reliable: bool,
}

/// Another player, as the host hears them.
#[derive(Clone, Debug, Default)]
struct Remote {
    here: bool,
    /// Their inputs that have come and wait for their tick, by number; the next to use; the
    /// last used.
    waiting: BTreeMap<u32, InputFrame>,
    next: u32,
    last: InputFrame,
    /// The first input they still stand by.
    from: u32,
    /// How many are kept waiting to ride out late packets, and ticks since they last ran out.
    cushion: f32,
    /// Every tick before this one has reached them.
    have: u32,
    /// When they were last sent a reliable catch-up.
    caught_up: f64,
    /// Ticks in a row that nothing of theirs has come for.
    silent: u32,
    /// Their world differs from this one: they want it.
    astray: bool,
}

/// A world on its way to those whose own is another: the tick it is of, its pieces as they are sent, which of them each
/// (by their place among the seats) gets next, and the seconds until then.
#[derive(Clone, Debug, Default)]
struct Mending {
    tick: u32,
    pieces: Vec<String>,
    to: Vec<(usize, usize)>,
    wait: f64,
}

/// The host's side.
#[derive(Clone, Debug, Default)]
pub struct Host {
    pub seats: Vec<u32>,
    /// This copy's own seat (none: a host with no player of its own).
    pub me: Option<usize>,
    /// Ticks run so far.
    pub tick: u32,
    clock: f64,
    time: f64,
    /// Seconds a tick takes to run, about.
    cost: f64,
    remotes: Vec<Remote>,
    leaving: u8,
    /// Ticks some guest may still lack; the first one's number.
    log: VecDeque<Tick>,
    log_from: u32,
    hash: Option<(u32, u64)>,
    pace: Pace,
    /// Where the next stretch of older ticks starts.
    sweep: u32,
    /// The world for whoever is astray, and when the last one was sent.
    world: Option<Mending>,
    mended: f64,
}

impl Host {
    pub fn new(seats: Vec<u32>, me: Option<u32>) -> Self {
        let me = me.and_then(|m| seats.iter().position(|s| *s == m));
        let remotes = (0..seats.len())
            .map(|k| Remote { here: Some(k) != me, cushion: 2.0, caught_up: -10.0, ..Default::default() })
            .collect();
        Self { seats, me, remotes, mended: -MENDED, ..Default::default() }
    }

    /// Whether a frame of `dt` seconds has a tick in it.
    pub fn due(&self, dt: f64) -> bool {
        self.clock + dt * HZ >= 1.0
    }

    pub fn leave(&mut self, seat: u32) {
        if let Some(k) = self.seats.iter().position(|s| *s == seat) {
            self.leaving |= 1 << k;
            self.remotes[k] = Remote::default();
        }
    }

    /// What a guest says: the ticks it has, and its player's inputs.
    pub fn message(&mut self, text: &str, from: u32) {
        let Some(k) = self.seats.iter().position(|s| *s == from) else { return };
        let mut r = Reader::new(text);
        let (astray, have, first, count) = (r.u8() != 0, r.u32(), r.u32(), r.u8());
        let mut inputs = Vec::with_capacity(count as usize);
        let mut last = InputFrame::default();
        for _ in 0..count {
            last = get_input(&mut r, &last);
            inputs.push(last);
        }
        let m = &mut self.remotes[k];
        if !r.ok || !m.here {
            return;
        }
        m.have = m.have.max(have.min(self.tick));
        m.astray = astray;
        m.from = m.from.max(first);
        for (n, i) in inputs.into_iter().enumerate() {
            let n = first + n as u32;
            if n >= m.next && n < m.next + 600 {
                m.waiting.entry(n).or_insert(i);
            }
        }
    }

    /// The next of a player's inputs for a tick: usually one, two when they have piled up, none
    /// when they are late (what they last did goes on).
    fn take(m: &mut Remote) -> (InputFrame, u8, u8) {
        // (They go on from a later one: `STALE`.)
        let gone = m.from.saturating_sub(m.next).min(200) as u8;
        if gone > 0 {
            m.next += gone as u32;
            m.waiting = m.waiting.split_off(&m.next);
        }
        let mut ready = 0;
        while ready < 12 && m.waiting.contains_key(&(m.next + ready)) {
            ready += 1;
        }
        if ready == 0 {
            if m.here && m.next > 0 {
                m.cushion = (m.cushion + 0.5).min(9.0);
            }
            // (What they held goes on over a late packet, not over a break: they may have let go long ago.)
            m.silent += 1;
            m.last = if m.silent <= SILENT { carried(&m.last) } else { InputFrame::default() };
            return (m.last, 0, gone);
        }
        m.silent = 0;
        m.cushion = (m.cushion - 0.004).max(2.0);
        let mut i = m.waiting.remove(&m.next).unwrap();
        m.next += 1;
        let mut used = 1;
        while used < 3 && ready as f32 - used as f32 > m.cushion + 2.0 {
            let Some(both) = joined(&i, &m.waiting[&m.next]) else { break };
            m.waiting.remove(&m.next);
            m.next += 1;
            i = both;
            used += 1;
        }
        m.last = i;
        (i, used, gone)
    }

    /// Runs the ticks that are due and shows the last two; returns how far the clock is into
    /// the next one.
    pub fn frame(&mut self, sim: &mut Sim, dt: f64, input: &InputFrame, show: &mut dyn FnMut(&mut Sim)) -> f32 {
        self.time += dt;
        self.clock = (self.clock + dt * HZ).min(MAKE_UP);
        // (So many that it isn't further behind afterwards for having run them.)
        let n = (self.clock.floor() as usize).min(((TAKES / self.cost.max(1e-6)) as usize).max(12));
        self.clock -= n as f64;
        let begun = Instant::now();
        for k in 0..n {
            let mut t = Tick { gone: std::mem::take(&mut self.leaving), ..Default::default() };
            for (seat, m) in self.remotes.iter_mut().enumerate() {
                if Some(seat) == self.me {
                    // A press counts once, on the frame's first tick.
                    let i = quantized(input);
                    t.inputs[seat] = if k == 0 { i } else { carried(&i) };
                } else {
                    (t.inputs[seat], t.used[seat], t.over[seat]) = Self::take(m);
                }
            }
            apply(sim, &self.seats, &t);
            self.log.push_back(t);
            self.tick += 1;
            if self.tick.is_multiple_of(HASH_EVERY) {
                self.hash = Some((self.tick, sim.world_hash()));
            }
            if k + 2 >= n {
                show(sim);
            }
        }
        if n > 0 {
            self.cost += (begun.elapsed().as_secs_f64() / n as f64 - self.cost) * 0.2;
        }
        // Somebody's world is another: they get this one.
        let astray: Vec<_> = self.remotes.iter().enumerate().filter(|(_, m)| m.here && m.astray).map(|(k, _)| (k, 0)).collect();
        // (Or the one on its way, whoever had heard of no tick after it when they said so.)
        if let Some(w) = &mut self.world {
            let too = astray.iter().filter(|(k, _)| self.remotes[*k].have <= w.tick && !w.to.iter().any(|t| t.0 == *k));
            let too: Vec<_> = too.copied().collect();
            w.to.extend(too);
        }
        if !astray.is_empty() && self.world.is_none() && self.time - self.mended > MENDED && n > 0 {
            match sim.state_bytes() {
                Ok(b) => self.world = Some(Self::packed(self.tick, &b, astray)),
                Err(e) => {
                    self.mended = self.time;
                    log::warn!("shared world: {e:#}");
                }
            }
        }
        // What everyone has is done with.
        let have = self.remotes.iter().filter(|m| m.here).map(|m| m.have).min().unwrap_or(self.tick);
        while self.log_from < have && !self.log.is_empty() {
            self.log.pop_front();
            self.log_from += 1;
        }
        self.clock.fract() as f32
    }

    fn packed(tick: u32, world: &[u8], to: Vec<(usize, usize)>) -> Mending {
        let packed = miniz_oxide::deflate::compress_to_vec(world, 6);
        let pieces = packed.chunks(CATCH_UP);
        let n = pieces.len() as u16;
        let piece = |(k, piece): (usize, &[u8])| {
            let mut w = Writer::default();
            w.u32(WORLD);
            w.u32(tick);
            w.u16(k as u16);
            w.u16(n);
            w.bytes(piece);
            w.text()
        };
        Mending { tick, pieces: pieces.enumerate().map(piece).collect(), to, wait: 0.0 }
    }

    /// The next piece of the world, for each who waits for one: a few a second, beside the ticks.
    fn send_world(&mut self, dt: f64, out: &mut Vec<Out>) {
        let Some(m) = &mut self.world else { return };
        m.wait -= dt;
        if m.wait > 0.0 {
            return;
        }
        m.wait += PIECE_EVERY;
        let remotes = &mut self.remotes;
        m.to.retain_mut(|(k, next)| {
            let Some(text) = m.pieces.get(*next).filter(|_| remotes[*k].here) else { return false };
            // (Who was just sent the ticks they lacked waits with this.)
            if self.time - remotes[*k].caught_up < PIECE_EVERY {
                return true;
            }
            out.push(Out { to: Some(self.seats[*k]), text: text.clone(), reliable: true });
            *next += 1;
            let more = *next < m.pieces.len();
            remotes[*k].astray &= more;
            more
        });
        if m.to.is_empty() {
            log::info!("shared world: the world of tick {} sent", m.tick);
            (self.world, self.mended) = (None, self.time);
        }
    }

    /// A message: how the world stands, then stretches of ticks.
    fn open(&self) -> Writer {
        let mut w = Writer::default();
        match self.hash {
            Some((t, h)) => {
                w.u32(t);
                w.u64(h);
            }
            None => w.u32(0),
        }
        w
    }

    /// Adds the ticks from `from` up to `to`, as many as fit; returns where it stopped.
    fn stretch(&self, w: &mut Writer, from: u32, to: u32, bytes: usize) -> u32 {
        let start = w.len();
        w.u32(from);
        let at = w.len();
        w.u8(0);
        let (mut before, mut n) = (Tick::default(), from);
        for t in self.log.iter().skip((from - self.log_from) as usize).take((to - from).min(250) as usize) {
            let mark = w.len();
            put_tick(w, t, &before, self.seats.len());
            if w.len() > bytes {
                w.0.truncate(mark);
                break;
            }
            w.0[at] += 1;
            n += 1;
            before = t.clone();
        }
        if n == from && start > self.open().len() {
            w.0.truncate(start);
        }
        n
    }

    /// The ticks from `from` on. When they don't all fit, the newest of them, and a stretch of the older
    /// ones, another each time: most of those have come and are only not known to have.
    fn packet(&mut self, from: u32) -> String {
        let mut w = self.open();
        if self.stretch(&mut w, from, self.tick, PACKET) == self.tick {
            return w.text();
        }
        let fresh = self.tick.saturating_sub(FRESH).max(from);
        let mut w = self.open();
        self.stretch(&mut w, fresh, self.tick, PACKET);
        if !(from..fresh).contains(&self.sweep) {
            self.sweep = from;
        }
        self.sweep = self.stretch(&mut w, self.sweep, fresh, PACKET);
        w.text()
    }

    /// What goes out this frame: the ticks some guest still lacks, over thirty times a second.
    pub fn send(&mut self, dt: f64) -> Vec<Out> {
        let mut out = Vec::new();
        self.send_world(dt, &mut out);
        let here: Vec<(u32, u32, f64)> =
            self.remotes.iter().enumerate().filter(|(_, m)| m.here).map(|(k, m)| (self.seats[k], m.have, m.caught_up)).collect();
        for (seat, have, last) in &here {
            if self.tick - have.min(&self.tick) > FAR_BEHIND && self.time - last > 0.4 {
                let mut w = self.open();
                self.stretch(&mut w, (*have).max(self.log_from), self.tick, CATCH_UP);
                out.push(Out { to: Some(*seat), text: w.text(), reliable: true });
                let k = self.seats.iter().position(|s| s == seat).unwrap();
                self.remotes[k].caught_up = self.time;
            }
        }
        for _ in 0..self.pace.due(dt, SHARED) {
            let near = here.iter().map(|h| h.1).filter(|h| self.tick - h.min(&self.tick) <= FAR_BEHIND).min();
            let from = near.unwrap_or(self.tick.saturating_sub(4)).max(self.log_from).min(self.tick);
            out.push(Out { to: None, text: self.packet(from), reliable: false });
        }
        out
    }
}

/// A guest's side.
#[derive(Default)]
pub struct Guest {
    pub seats: Vec<u32>,
    pub me: Option<usize>,
    /// Ticks that have come and wait to be run; every tick before `have` has come, every one
    /// before `run` has been run.
    waiting: BTreeMap<u32, Tick>,
    have: u32,
    pub run: u32,
    /// Where the world is shown (ticks), and how far behind the newest it is kept.
    play: f64,
    cushion: f64,
    /// This player's inputs the host is not known to have used: the first one's number; how
    /// many the ticks run have used, and the ticks come.
    mine: VecDeque<InputFrame>,
    mine_from: u32,
    /// The first of them that still counts (`STALE`).
    from: u32,
    used: u32,
    heard: u32,
    /// When the host last used one of them, as far as is known here.
    heard_at: f64,
    /// The world went on without some of them: the hero is taken from it again.
    let_go: bool,
    /// When the host was last heard, and until when a break in that is still being made up for (`QUIET`).
    came: f64,
    settles: f64,
    clock: f64,
    /// The player's own hero, ahead of the world: as it was a tick ago and is now, where it was
    /// after each input, and how much of a correction is still to slide over.
    hero: Option<Ahead>,
    /// What it sounded like lately, and when: the world makes the same a moment later.
    made: VecDeque<(Discriminant<SimEvent>, f64)>,
    time: f64,
    was: Option<Pose>,
    now: Option<Pose>,
    trail: VecDeque<(u32, Vec3)>,
    slip: Vec3,
    unlike: u32,
    hashes: BTreeMap<u32, u64>,
    /// This copy's world differs from the host's: the host is told so, and sends its own.
    pub desync: bool,
    /// The ticks run since that was seen, and what has come of the host's world (the tick it is of, its pieces).
    since: VecDeque<(u32, Tick)>,
    world: Option<(u32, Vec<Option<Vec<u8>>>)>,
    /// For checks: times the world was taken from the host.
    pub mended: u32,
    pace: Pace,
    /// For checks: times the hero ahead was taken from the world again.
    pub taken: u32,
}

/// Ticks a host that was called late makes up for (its page out of sight is called once a second, and the world is
/// everybody's), and the seconds it takes over that at a time.
const MAKE_UP: f64 = 120.0;
const TAKES: f64 = 0.06;
/// The least and the most a guest's world is behind the newest tick it has.
const CUSHION: (f64, f64) = (4.0, 16.0);
/// Further ahead than this (a second) the player's hero waits for the host: with the line down they don't get so far that
/// it shows when it is back. They do nothing meanwhile, here and in the host's world, where what this player does may still
/// arrive: who sees nothing of it can't steer there.
const AHEAD_MOST: u32 = 60;
/// Seconds without a word from the host after which its world may have gone another way, and for how long after they are
/// over a long correction is one of those.
const QUIET: f64 = 0.5;
const SETTLES: f64 = 2.0;

impl Guest {
    pub fn new(seats: Vec<u32>, me: Option<u32>) -> Self {
        let me = me.and_then(|m| seats.iter().position(|s| *s == m));
        Self { seats, me, cushion: CUSHION.0 + 2.0, ..Default::default() }
    }

    /// Whether a frame of `dt` seconds has a tick of this player's input in it.
    pub fn due(&self, dt: f64) -> bool {
        self.clock + dt * HZ >= 1.0
    }

    /// What the host says: ticks of its world, and how it stood.
    pub fn message(&mut self, text: &str) {
        let mut r = Reader::new(text);
        let hash_at = r.u32();
        if hash_at == WORLD {
            let (tick, k, n) = (r.u32(), r.u16() as usize, r.u16() as usize);
            if self.world.as_ref().is_none_or(|w| w.0 < tick) {
                self.world = Some((tick, vec![None; n]));
            }
            if let Some((_, pieces)) = self.world.as_mut().filter(|w| r.ok && w.0 == tick)
                && let Some(piece) = pieces.get_mut(k)
            {
                *piece = Some(r.rest());
            }
            return;
        }
        let hash = if hash_at > 0 { r.u64() } else { 0 };
        let mut ticks = Vec::new();
        while r.ok && r.more() {
            let (from, mut before) = (r.u32(), Tick::default());
            for k in 0..r.u8() as u32 {
                before = get_tick(&mut r, &before, self.seats.len());
                ticks.push((from + k, before.clone()));
            }
        }
        if !r.ok {
            return;
        }
        if self.have > 0 && self.time - self.came > QUIET {
            self.settles = self.time + SETTLES;
        }
        self.came = self.time;
        for (at, t) in ticks.into_iter().filter(|t| t.0 >= self.have) {
            self.waiting.entry(at).or_insert(t);
        }
        while let Some(t) = self.waiting.get(&self.have) {
            let spent = self.me.map_or(0, |m| t.spent(m));
            (self.heard, self.heard_at) = (self.heard + spent, if spent > 0 { self.time } else { self.heard_at });
            self.have += 1;
        }
        while self.mine_from < self.heard && !self.mine.is_empty() && self.mine_from < self.used {
            self.mine.pop_front();
            self.mine_from += 1;
        }
        if hash_at > self.run {
            self.hashes.insert(hash_at, hash);
        }
    }

    /// Where a character's feet are in the world, and whether it is down.
    fn stands(sim: &Sim, id: EntityId) -> Option<(Vec3, bool)> {
        let down = match &sim.state.game {
            Some(g) => g.actors.get(&id)?.dead,
            None => false,
        };
        Some((sim.feet(id)?, down))
    }

    /// Plays the frame: the player's inputs, the host's ticks that are due (showing the last
    /// two), and the player's hero ahead of them. Returns how far the clock is into the next
    /// tick; `events` gets what the hero ahead sounds and looks like at once.
    pub fn frame(
        &mut self,
        sim: &mut Sim,
        dt: f64,
        input: &InputFrame,
        show: &mut dyn FnMut(&mut Sim),
        events: &mut Vec<SimEvent>,
    ) -> f32 {
        // This player's inputs, a tick at a time.
        self.clock = (self.clock + dt * HZ).min(12.0);
        let mine = self.clock.floor() as usize;
        self.clock -= mine as f64;
        if self.me.is_some() {
            for k in 0..mine {
                let waits = self.mine_from + self.mine.len() as u32 >= self.used + AHEAD_MOST;
                let i = if waits { InputFrame::default() } else { quantized(input) };
                self.mine.push_back(if k == 0 { i } else { carried(&i) });
            }
        }
        // The world, a little behind the newest tick: faster or slower by a hair to stay there,
        // and at a run when far behind.
        let lead = self.have as f64 - self.play;
        let rate = if lead > 45.0 { 4.0 } else { 1.0 + ((lead - self.cushion) * 0.03).clamp(-0.12, 0.25) };
        self.play += dt * HZ * rate;
        if self.play >= self.have as f64 {
            // Nothing newer has come: wait here, and keep further back from now on.
            if self.have > 0 {
                self.cushion = (self.cushion + 1.0).min(CUSHION.1);
            }
            self.play = self.have as f64;
        } else {
            self.cushion = (self.cushion - dt * 0.25).max(CUSHION.0);
        }
        self.mend(sim);
        let id = self.me.and_then(|m| sim.character_of(self.seats[m]));
        let to = (self.play.floor() as u32).min(self.run + 24);
        let from = self.run;
        while self.run < to {
            let Some(t) = self.waiting.remove(&self.run) else { break };
            apply(sim, &self.seats, &t);
            self.run += 1;
            self.used += self.me.map_or(0, |m| t.spent(m));
            self.let_go |= self.me.is_some_and(|m| t.over[m] > 0);
            if self.desync {
                self.since.push_back((self.run - 1, t));
            }
            if let Some(h) = self.hashes.remove(&self.run)
                && h != sim.world_hash()
                && !self.desync
            {
                log::warn!("shared world: this copy differs from the host's at tick {}", self.run);
                self.desync = true;
            }
            // The hero ahead made its own footsteps, swings and rolls already; somebody else's close by
            // are theirs.
            if let Some((feet, _)) = id.and_then(|id| Self::stands(sim, id)).filter(|_| self.hero.is_some()) {
                let made = &mut self.made;
                sim.retain_events(|e| {
                    let own = made.iter().position(|m| m.0 == discriminant(e)).filter(|_| e.of_mover(feet));
                    own.and_then(|k| made.remove(k)).is_none()
                });
            }
            if self.run + 2 > to {
                show(sim);
            }
        }
        self.hashes = self.hashes.split_off(&(self.run + 1));
        let first = events.len();
        self.ahead(sim, id, if self.me.is_some() { mine } else { 0 }, self.run > from, events);
        // (What the world never makes of it is forgotten after a while.)
        self.time += dt;
        self.made.retain(|m| m.1 > self.time - 1.5);
        let feet = self.now.as_ref().map(|p| p.pos - Vec3::Y * p.feet_offset);
        let own = events[first..].iter().filter(|e| feet.is_some_and(|f| e.of_mover(f)));
        self.made.extend(own.map(|e| (discriminant(e), self.time)));
        // (A long way, after a break in the line, is no leap either.)
        let pace = if self.slip.length() > 3.0 { 5.0 } else { 11.0 };
        self.slip *= (-dt as f32 * pace).exp();
        self.play.fract() as f32
    }

    /// The host's world has come whole: it is this copy's from here on, with the ticks run since played on it.
    fn mend(&mut self, sim: &mut Sim) {
        let whole = |w: &&(u32, Vec<Option<Vec<u8>>>)| w.1.iter().all(Option::is_some) && self.have >= w.0;
        if self.world.as_ref().filter(whole).is_none() {
            return;
        }
        let (at, pieces) = self.world.take().unwrap();
        // (One of before anything was wrong, or of ticks this copy no longer has.)
        let first = self.since.front().map_or(self.run, |t| t.0);
        if !self.desync || at < first {
            return;
        }
        let packed: Vec<u8> = pieces.into_iter().flatten().flatten().collect();
        let bytes = match miniz_oxide::inflate::decompress_to_vec_with_limit(&packed, 64 << 20) {
            Ok(b) => b,
            Err(e) => return log::warn!("shared world: the host's world came broken ({e})"),
        };
        if let Err(e) = sim.load_bytes(&bytes) {
            return log::warn!("shared world: {e:#}");
        }
        for (_, t) in self.since.iter().filter(|t| t.0 >= at) {
            apply(sim, &self.seats, t);
        }
        // (Behind the host's world: what was to come before it has been.)
        while self.run < at {
            let Some(t) = self.waiting.remove(&self.run) else { break };
            self.used += self.me.map_or(0, |m| t.spent(m));
            self.let_go |= self.me.is_some_and(|m| t.over[m] > 0);
            self.run += 1;
        }
        self.play = self.play.max(at as f64);
        sim.drain_events();
        (self.desync, self.hero) = (false, None);
        self.since.clear();
        self.mended += 1;
        log::info!("shared world: one with the host's again, from tick {at}");
    }

    /// The player's hero, `fresh` inputs further on.
    fn ahead(&mut self, sim: &mut Sim, id: Option<EntityId>, fresh: usize, moved: bool, events: &mut Vec<SimEvent>) {
        let Some((id, (feet, dead))) = id.and_then(|id| Some((id, Self::stands(sim, id)?))) else {
            (self.hero, self.was, self.now) = (None, None, None);
            return;
        };
        // Does the world, having used the same inputs, have the hero where it was then?
        let mut agrees = self.hero.as_ref().is_some_and(|h| h.id == id && h.dead() == dead);
        let over = std::mem::take(&mut self.let_go);
        agrees &= !over;
        let broken = over || self.time < self.settles;
        if agrees && moved && self.used > 0 {
            while self.trail.front().is_some_and(|t| t.0 + 1 < self.used) {
                self.trail.pop_front();
            }
            if let Some((n, at)) = self.trail.front()
                && *n + 1 == self.used
            {
                agrees = at.distance(feet) < 0.12;
            }
            // Casting one thing here and another there, or with another thing in hand or under them: a beat of that is the
            // network's, more is not.
            let casting = sim.state.game.as_ref().and_then(|g| g.actors.get(&id)).and_then(|a| a.cast.as_ref()).map(|c| c.skill);
            let alike = self.hero.as_ref().is_some_and(|h| h.casting() == casting && h.holds() == sim.holds(id));
            self.unlike = if alike { 0 } else { self.unlike + 1 };
            agrees &= self.unlike < 30;
        }
        let total = self.mine_from + self.mine.len() as u32;
        if !agrees {
            // From the world again, with every input it has not used yet.
            let shown = self.now.as_ref().map(|p| p.pos + self.slip);
            self.hero = sim.ahead(id);
            self.trail.clear();
            self.unlike = 0;
            self.taken += 1;
            let start = self.used.max(self.mine_from);
            let start = start.max(total.saturating_sub(AHEAD_MOST * 2));
            let last = total.saturating_sub(fresh as u32).max(start);
            self.step_ahead(sim, start..last, &mut Vec::new());
            self.step_ahead(sim, last..total, events);
            self.slip = match (shown, &self.now) {
                (Some(s), Some(n)) if s.distance(n.pos) < if broken { 9.0 } else { 3.0 } => s - n.pos,
                _ => Vec3::ZERO,
            };
            if start == total {
                self.now = self.hero.as_ref().map(|h| h.pose());
                self.was = self.now.clone();
            }
        } else {
            self.step_ahead(sim, total - (fresh as u32).min(total)..total, events);
        }
    }

    fn step_ahead(&mut self, sim: &mut Sim, inputs: std::ops::Range<u32>, events: &mut Vec<SimEvent>) {
        let Some(h) = &mut self.hero else { return };
        for n in inputs {
            let Some(i) = self.mine.get((n - self.mine_from) as usize) else { break };
            sim.ahead_step(h, i, events);
            self.trail.push_back((n, h.feet()));
            self.was = self.now.take();
            self.now = Some(h.pose());
            if self.was.is_none() {
                self.was = self.now.clone();
            }
        }
    }

    /// The player's hero as it is shown this frame.
    pub fn hero(&self) -> Option<Pose> {
        let (was, now) = (self.was.as_ref()?, self.now.as_ref()?);
        Some(was.toward(now, self.clock.fract() as f32).moved(self.slip))
    }

    /// What goes out this frame: what has come, and this player's inputs the host may lack.
    pub fn send(&mut self, dt: f64) -> Vec<Out> {
        let (total, heard) = (self.mine_from + self.mine.len() as u32, self.heard.max(self.mine_from));
        let down = self.time - self.heard_at > 1.0 && self.heard > 0;
        if down || total.saturating_sub(heard.max(self.from)) > STALE {
            self.from = self.from.max(total.saturating_sub(LAST_FEW));
        }
        let from = heard.max(self.from);
        (0..self.pace.due(dt, SHARED))
            .map(|_| {
                let mut w = Writer::default();
                w.u8(self.desync as u8);
                w.u32(self.have);
                w.u32(from);
                let at = w.len();
                w.u8(0);
                let mut before = InputFrame::default();
                for i in self.mine.iter().skip((from - self.mine_from) as usize).take(250) {
                    let mark = w.len();
                    put_input(&mut w, i, &before);
                    if w.len() > PACKET {
                        w.0.truncate(mark);
                        break;
                    }
                    w.0[at] += 1;
                    before = *i;
                }
                Out { to: None, text: w.text(), reliable: false }
            })
            .collect()
    }

    /// Ticks the world shown is behind the newest that has come, and inputs the hero is ahead
    /// of it.
    #[cfg(test)]
    pub fn behind(&self) -> (f64, u32) {
        (
            self.have as f64 - self.play,
            self.mine_from + self.mine.len() as u32 - self.used.min(self.mine_from + self.mine.len() as u32),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec2;
    use pav_core::input::buttons;
    use pav_core::rng::Rng;

    /// 52in1's harness: 150 ms each way, 50 either side of it, one packet in twenty lost.
    struct Net {
        rng: Rng,
        wire: Vec<(f64, usize, usize, String)>,
        /// Reliable messages arrive in order, late when lost.
        order: BTreeMap<(usize, usize), f64>,
        bytes: usize,
        sent: usize,
    }

    impl Net {
        fn new(seed: u64) -> Self {
            Self { rng: Rng::new(seed), wire: Vec::new(), order: BTreeMap::new(), bytes: 0, sent: 0 }
        }
        fn send(&mut self, now: f64, from: usize, to: usize, o: &Out) {
            let json = o.text.len() + 8;
            assert!(o.reliable || json <= 1_100, "a packet of {json} bytes");
            assert!(json < 16_000);
            self.bytes += json;
            self.sent += 1;
            let mut at = now + 0.1 + self.rng.f32() as f64 * 0.1;
            if self.rng.f32() < 0.05 {
                if !o.reliable {
                    return;
                }
                at += 0.35;
            }
            if o.reliable {
                let last = self.order.entry((from, to)).or_insert(0.0);
                at = at.max(*last);
                *last = at;
            }
            self.wire.push((at, from, to, o.text.clone()));
        }
        fn arrived(&mut self, now: f64, to: usize) -> Vec<(usize, String)> {
            let mut out: Vec<(f64, usize, String)> = Vec::new();
            self.wire.retain(|(at, from, t, text)| {
                let here = *t == to && *at <= now;
                if here {
                    out.push((*at, *from, text.clone()));
                }
                !here
            });
            out.sort_by(|a, b| a.0.total_cmp(&b.0));
            out.into_iter().map(|(_, f, t)| (f, t)).collect()
        }
    }

    /// Shardfall's round, or a game of the hook (its slimes at rest, so that it goes on).
    fn build(game: &str, seats: &[u32]) -> Sim {
        let mut sim = match game {
            "shardfall" => pav_core::arpg::round::round_sim(11, "wanderer"),
            hook => Sim::new(hook, 11).unwrap(),
        };
        match (&mut sim.state.game, &mut sim.state.play) {
            (Some(g), _) => g.seat = seats[0],
            (_, Some(p)) => p.get_mut::<pav_core::games::starter::Starter>().unwrap().grace = 1e6,
            _ => unreachable!(),
        }
        sim.state.players.first = seats[0];
        for (k, s) in seats.iter().enumerate().skip(1) {
            sim.join(*s, pav_core::arpg::round::SEAT_CHARACTERS[k]);
        }
        sim
    }

    /// Walks a loop with a dodge and swings now and then, each seat its own.
    fn hands(seat: usize, t: f64) -> InputFrame {
        let a = t as f32 * 1.3 + seat as f32 * 1.6;
        let beat = ((t * 60.0) as u32 + seat as u32 * 17) % 90;
        let b = match beat {
            0 => buttons::DODGE,
            40 => buttons::PRIMARY,
            70 => buttons::SKILL3,
            _ => 0,
        };
        InputFrame {
            move_dir: Vec2::new(a.cos(), (a * 0.7).sin()),
            held: b,
            pressed: b,
            aim: Some(Vec3::new(a.cos() * 9.0, 0.0, a.sin() * 9.0)),
            ..Default::default()
        }
    }

    /// Where the frame pair a copy shows has an entity: between its last two ticks.
    struct Shown {
        two: VecDeque<BTreeMap<u32, Vec3>>,
    }

    impl Shown {
        fn at(&self, seat: u32, into: f32) -> Option<Vec3> {
            let (a, b) = (self.two.front()?.get(&seat)?, self.two.back()?.get(&seat)?);
            Some(if a.distance(*b) < 2.0 { a.lerp(*b, into) } else { *b })
        }
    }

    fn seat_places(sim: &Sim, seats: &[u32]) -> BTreeMap<u32, Vec3> {
        seats.iter().filter_map(|s| Some((*s, sim.feet(sim.character_of(*s)?)?))).collect()
    }

    /// Three seconds in which nothing gets through, on the way there, on the way back or both, twice and once as it all begins:
    /// a guest's hero waits after a second of it, goes on soon after the line is back, and is nowhere else from one picture
    /// to the next.
    #[test]
    fn a_break_in_the_line_is_over_when_it_is_over() {
        for (up, down, breaks) in
            [(true, false, [6.0, 13.0]), (false, true, [6.0, 13.0]), (true, true, [6.0, 13.0]), (false, true, [0.3, 9.0])]
        {
            let seats = [0u32, 1];
            let (mut host, mut guest) = (Host::new(seats.to_vec(), Some(0)), Guest::new(seats.to_vec(), Some(1)));
            let mut sims = [build("shardfall", &seats), build("shardfall", &seats)];
            let mut net = Net::new(5);
            let cut = |now: f64| breaks.iter().any(|b| (*b..b + 3.0).contains(&now));
            let (mut track, mut world): (Vec<(f64, Vec3)>, Vec<Vec3>) = Default::default();
            for n in 0..60 * 20 {
                let now = n as f64 / 60.0;
                let dt = 1.0 / 60.0;
                net.arrived(now, 0).into_iter().for_each(|(_, text)| host.message(&text, 1));
                net.arrived(now, 1).into_iter().for_each(|(_, text)| guest.message(&text));
                // (Walking round and round, and nothing else.)
                let a = now as f32 * 0.9;
                let input = InputFrame { move_dir: Vec2::new(a.cos(), a.sin()), ..Default::default() };
                host.frame(&mut sims[0], dt, &InputFrame::default(), &mut |_| {});
                guest.frame(&mut sims[1], dt, &input, &mut |_| {}, &mut Vec::new());
                let (to, from) = (host.send(dt), guest.send(dt));
                to.iter().filter(|_| !(down && cut(now))).for_each(|o| net.send(now, 0, 1, o));
                from.iter().filter(|_| !(up && cut(now))).for_each(|o| net.send(now, 1, 0, o));
                if let Some(h) = guest.hero() {
                    track.push((now, h.pos));
                }
                world.push(sims[0].feet(sims[0].character_of(1).unwrap()).unwrap());
            }
            let step = |from: f64, to: f64| {
                let of = track.windows(2).filter(|w| w[0].0 >= from && w[1].0 < to);
                of.map(|w| (w[0].1.distance(w[1].1), w[0].0)).collect::<Vec<_>>()
            };
            let what = format!("there {up}, back {down}, from {breaks:?}");
            let last = breaks[1];
            let (stood, went) = (step(last + 1.4, last + 3.0), step(last + 4.0, 20.0));
            assert!(stood.iter().filter(|d| d.0 < 0.005).count() > stood.len() * 9 / 10, "{what}: they wait for the host");
            // (Now and then there is a wall before them, in the host's world as well.)
            let still = went.iter().filter(|d| d.0 < 0.005).count();
            let there = world[world.len() - went.len()..].windows(2).filter(|w| w[0].distance(w[1]) < 0.005).count();
            assert!(still < there + 15, "{what}: and go on: {still} pictures the same as the last, {there} there");
            let behind = guest.mine_from + guest.mine.len() as u32 - guest.used;
            assert!(behind < 45, "{what}: {behind} inputs behind four seconds later");
            let most = step(0.5, 20.0).into_iter().fold((0.0, 0.0), |a, b| if b.0 > a.0 { b } else { a });
            assert!(most.0 < 0.75, "{what}: {} m from one picture to the next, at {:.2} s", most.0, most.1);
        }
    }

    /// What a guest carries is in their hands on their own screen, where their hero is ahead of the world.
    #[test]
    fn a_guest_has_what_they_carry_with_them() {
        let seats = [0u32, 1];
        let (mut host, mut guest) = (Host::new(seats.to_vec(), Some(0)), Guest::new(seats.to_vec(), Some(1)));
        let mut sims = [build("starter", &seats), build("starter", &seats)];
        let mut urn = None;
        for sim in &mut sims {
            let who = sim.character_of(1).unwrap();
            let item = sim.put("LIB/core/urn", sim.feet(who).unwrap(), 0.0).unwrap();
            sim.carry(who, item, Vec3::new(0.0, 0.9, 0.5));
            urn = Some(item);
        }
        let (mut net, dt) = (Net::new(5), 1.0 / 60.0);
        let (mut hands, mut world) = (0.0f32, 0.0f32);
        for n in 0..60 * 6 {
            let now = n as f64 * dt;
            net.arrived(now, 0).into_iter().for_each(|(_, text)| host.message(&text, 1));
            net.arrived(now, 1).into_iter().for_each(|(_, text)| guest.message(&text));
            let a = now as f32 * 2.0;
            let input = InputFrame { move_dir: Vec2::new(a.cos(), a.sin()), ..Default::default() };
            host.frame(&mut sims[0], dt, &InputFrame::default(), &mut |_| {});
            guest.frame(&mut sims[1], dt, &input, &mut |_| {}, &mut Vec::new());
            host.send(dt).iter().for_each(|o| net.send(now, 0, 1, o));
            guest.send(dt).iter().for_each(|o| net.send(now, 1, 0, o));
            if let Some(h) = guest.hero().filter(|_| now > 2.0) {
                let (feet, has) =
                    (h.pos - Vec3::Y * h.feet_offset, h.has.iter().find(|i| Some(i.0) == urn).expect("it is drawn"));
                let off = |at: Vec3| ((at - feet).length() - Vec3::new(0.0, 0.9, 0.5).length()).abs();
                hands = hands.max(off(has.1));
                world = world.max(off(sims[1].state.entities.get(has.0).unwrap().pos));
            }
        }
        assert!(hands < 0.08 && world > 0.2, "{hands} m from their hands, {world} where the world has it");
    }

    /// What somebody else has taken from a guest isn't in their hands any more on their own screen either, though they stand
    /// where they stood.
    #[test]
    fn what_is_taken_from_a_guest_is_gone() {
        let seats = [0u32, 1];
        let (mut host, mut guest) = (Host::new(seats.to_vec(), Some(0)), Guest::new(seats.to_vec(), Some(1)));
        let mut sims = [build("starter", &seats), build("starter", &seats)];
        let carry = |sim: &mut Sim, seat: u32, urn: EntityId| {
            let who = sim.character_of(seat).unwrap();
            sim.carry(who, urn, Vec3::new(0.0, 0.9, 0.5));
        };
        let urn = sims.each_mut().map(|sim| sim.put("LIB/core/urn", Vec3::Y, 0.0).unwrap())[0];
        sims.iter_mut().for_each(|sim| carry(sim, 1, urn));
        let (mut net, dt) = (Net::new(5), 1.0 / 60.0);
        // (Handed over at the same tick of both worlds.)
        let (mut at, mut done) = (None, false);
        for n in 0..60 * 5 {
            let now = n as f64 * dt;
            net.arrived(now, 0).into_iter().for_each(|(_, text)| host.message(&text, 1));
            net.arrived(now, 1).into_iter().for_each(|(_, text)| guest.message(&text));
            host.frame(&mut sims[0], dt, &InputFrame::default(), &mut |_| {});
            guest.frame(&mut sims[1], dt, &InputFrame::default(), &mut |_| {}, &mut Vec::new());
            if n == 130 {
                carry(&mut sims[0], 0, urn);
                at = Some(host.tick);
            }
            if !done && at.is_some_and(|at| guest.run >= at) {
                carry(&mut sims[1], 0, urn);
                done = true;
            }
            host.send(dt).iter().for_each(|o| net.send(now, 0, 1, o));
            guest.send(dt).iter().for_each(|o| net.send(now, 1, 0, o));
            if n == 125 {
                assert_eq!(guest.hero().unwrap().has.len(), 1);
            }
        }
        assert!(done && guest.mended == 0 && guest.hero().unwrap().has.is_empty(), "it is with the other now");
    }

    /// A host called once a second (its page is out of sight) keeps the world on time, in what it takes of a second.
    #[test]
    fn a_host_out_of_sight_keeps_time() {
        let seats = [0u32, 1];
        let (mut host, mut sim) = (Host::new(seats.to_vec(), Some(0)), build("starter", &seats));
        for _ in 0..60 {
            host.frame(&mut sim, 1.0 / 60.0, &InputFrame::default(), &mut |_| {});
        }
        let mut shown = 0;
        for _ in 0..6 {
            host.frame(&mut sim, 1.0, &InputFrame::default(), &mut |_| shown += 1);
        }
        assert!((410..=420).contains(&host.tick) && shown == 12, "{} ticks, {shown} shown", host.tick);
    }

    /// Plays `secs` of a round with two guests at their own frame rates over a poor network.
    #[test]
    fn shardfall_moves_on_every_screen_over_a_poor_network() {
        moves_on_every_screen("shardfall");
    }

    #[test]
    fn a_hook_game_moves_on_every_screen_over_a_poor_network() {
        moves_on_every_screen("starter");
    }

    fn moves_on_every_screen(game: &str) {
        let seats = [0u32, 1, 2];
        let mut host = Host::new(seats.to_vec(), Some(0));
        let mut guests = [Guest::new(seats.to_vec(), Some(1)), Guest::new(seats.to_vec(), Some(2))];
        let mut sims = [build(game, &seats), build(game, &seats), build(game, &seats)];
        let mut net = Net::new(3);
        let mut shown: [Shown; 3] = std::array::from_fn(|_| Shown { two: VecDeque::new() });
        // Frames: 60 a second on the host, 48 and 30 on the guests.
        let rate = [1.0 / 60.0, 1.0 / 48.0, 1.0 / 30.0];
        let mut next = [0.0f64, 0.004, 0.009];
        // Per copy and seat: (when, where) of every frame.
        let mut tracks: BTreeMap<(usize, u32), Vec<(f64, Vec3)>> = BTreeMap::new();
        let mut hashes: [BTreeMap<u32, u64>; 3] = Default::default();
        let secs = 24.0;
        let mut now = 0.0;
        while now < secs {
            let c = (0..3).min_by(|a, b| next[*a].total_cmp(&next[*b])).unwrap();
            now = next[c];
            let dt = rate[c];
            next[c] += dt;
            for (from, text) in net.arrived(now, c) {
                match c {
                    0 => host.message(&text, seats[from]),
                    _ => guests[c - 1].message(&text),
                }
            }
            let input = hands(c, now);
            let two = &mut shown[c].two;
            let sim = &mut sims[c];
            let log = &mut hashes[c];
            let mut show = |sim: &mut Sim| {
                two.push_back(seat_places(sim, &seats));
                if two.len() > 2 {
                    two.pop_front();
                }
                log.insert(sim.state.tick as u32, sim.world_hash());
            };
            let into = match c {
                0 => host.frame(sim, dt, &input, &mut show),
                _ => guests[c - 1].frame(sim, dt, &input, &mut show, &mut Vec::new()),
            };
            for s in seats {
                let own = c > 0 && s == seats[c];
                let at = if own { guests[c - 1].hero().map(|p| p.pos - Vec3::Y * p.feet_offset) } else { shown[c].at(s, into) };
                if let Some(at) = at {
                    tracks.entry((c, s)).or_default().push((now, at));
                }
            }
            let out = match c {
                0 => host.send(dt),
                _ => guests[c - 1].send(dt),
            };
            for o in out {
                for (to, seat) in seats.iter().enumerate() {
                    let wanted = if c == 0 { to != 0 && o.to.is_none_or(|t| t == *seat) } else { to == 0 };
                    if wanted {
                        net.send(now, c, to, &o);
                    }
                }
            }
        }
        // The worlds are one: every tick a guest ran has the host's hash.
        for g in 1..3 {
            let same = hashes[g].iter().filter(|(t, h)| hashes[0].get(t).is_some_and(|x| x == *h)).count();
            assert_eq!(same, hashes[g].len(), "guest {g}'s world is the host's");
            assert!(!guests[g - 1].desync);
            assert!(hashes[g].len() > 900, "guest {g} ran {} ticks", hashes[g].len());
        }
        // Everyone moves on every frame of every screen: standing still a frame while its owner
        // walks, or jumping, is rare.
        let measure = |copy: usize, seat: u32| {
            let t: Vec<_> = tracks[&(copy, seat)].iter().filter(|(at, _)| *at > 3.0).collect();
            let steps: Vec<f32> = t.windows(2).map(|w| w[1].1.distance(w[0].1) / (w[1].0 - w[0].0) as f32).collect();
            let still = steps.iter().filter(|v| **v < 0.5).count() as f32 / steps.len() as f32;
            (still, steps.iter().filter(|v| **v > 26.0).count() as f32 / (secs as f32 - 3.0))
        };
        for (copy, seat) in tracks.keys() {
            // (A hero stands now and then on its own player's screen too: against a wall, casting.)
            let (own, _) = measure(seats.iter().position(|s| s == seat).unwrap(), *seat);
            let (still, jumps) = measure(*copy, *seat);
            println!(
                "copy {copy} shows seat {seat}: still {:.1}% ({:.1}% its own), {jumps:.2} jumps a second",
                still * 100.0,
                own * 100.0
            );
            assert!(still - own < 0.1, "copy {copy}, seat {seat}: still in {still} of the frames, {own} its own");
            assert!(jumps < 0.6, "copy {copy}, seat {seat}: {jumps} jumps a second");
        }
        // How long after the host a guest shows the host's hero (the path laid over it).
        let own = &tracks[&(0, 0)];
        for g in 1..3 {
            let seen = &tracks[&(g, 0)];
            let place = |t: f64| {
                let k = own.partition_point(|x| x.0 < t).clamp(1, own.len() - 1);
                own[k - 1].1.lerp(own[k].1, (((t - own[k - 1].0) / (own[k].0 - own[k - 1].0)) as f32).clamp(0.0, 1.0))
            };
            let cost = |lag: f64| {
                let late = seen.iter().filter(|(t, _)| *t > 4.0);
                late.clone().map(|(t, p)| p.distance(place(t - lag))).sum::<f32>() / late.count() as f32
            };
            let lag = (0..200).map(|k| k as f64 * 0.005).min_by(|a, b| cost(*a).total_cmp(&cost(*b))).unwrap();
            println!("guest {g} shows the host's hero {:.0} ms after ({:.2} m off)", lag * 1000.0, cost(lag));
            assert!(lag < 0.4, "guest {g}: {lag} s behind (the network's own share is 0.15)");
        }
        let kbs = net.bytes as f64 / secs / 1000.0;
        println!(
            "{:.1} KB/s in all, {:.0} messages a second in all; heroes taken again {} and {} times; behind {:?} {:?}",
            kbs,
            net.sent as f64 / secs,
            guests[0].taken,
            guests[1].taken,
            guests[0].behind(),
            guests[1].behind()
        );
        assert!(kbs < 66.0 * 4.0);
    }

    /// Copies whose worlds have become others, for whatever reason, are one with the host's again within seconds, and
    /// the rest don't notice; and what mends them keeps to what the hub lets a copy send.
    #[test]
    fn copies_that_went_astray_find_back() {
        for game in ["shardfall", "starter"] {
            let seats = [0u32, 1, 2, 3];
            let mut host = Host::new(seats.to_vec(), Some(0));
            let mut guests: Vec<Guest> = (1..4).map(|k| Guest::new(seats.to_vec(), Some(k))).collect();
            let mut sims: Vec<Sim> = seats.iter().map(|_| build(game, &seats)).collect();
            let mut net = Net::new(8);
            let (mut hosts, mut wrong, mut right) = (BTreeMap::new(), 0, 0);
            let mut hurt = false;
            // What the host has sent: when, to whom (or all), how much.
            let mut sent: Vec<(f64, Option<u32>, usize)> = Vec::new();
            for f in 0..60 * 20 {
                let now = f as f64 / 60.0;
                if now > 4.0 && !std::mem::replace(&mut hurt, true) {
                    // Something in these worlds is not as in the others.
                    for sim in &mut sims[1..3] {
                        let id = sim.character_of(2).unwrap();
                        let at = sim.state.entities.get(id).unwrap().pos;
                        sim.set_position(id, at + Vec3::new(1.5, 0.0, 0.5));
                    }
                }
                for c in 0..4 {
                    for (from, text) in net.arrived(now, c) {
                        match c {
                            0 => host.message(&text, seats[from]),
                            _ => guests[c - 1].message(&text),
                        }
                    }
                    let (sim, input) = (&mut sims[c], hands(c, now));
                    let mut seen = Vec::new();
                    let mut show = |sim: &mut Sim| seen.push((sim.state.tick, sim.world_hash()));
                    match c {
                        0 => host.frame(sim, 1.0 / 60.0, &input, &mut show),
                        _ => guests[c - 1].frame(sim, 1.0 / 60.0, &input, &mut show, &mut Vec::new()),
                    };
                    match c {
                        0 => hosts.extend(seen),
                        1 | 2 if now > 15.0 => {
                            let same = seen.iter().filter(|(t, h)| hosts.get(t) == Some(h)).count();
                            (right, wrong) = (right + same, wrong + seen.len() - same);
                        }
                        _ => {}
                    }
                    let out = if c == 0 { host.send(1.0 / 60.0) } else { guests[c - 1].send(1.0 / 60.0) };
                    for o in out {
                        if c == 0 {
                            sent.push((now, o.to, o.text.len() + 8));
                        }
                        for (to, seat) in seats.iter().enumerate() {
                            if if c == 0 { to != 0 && o.to.is_none_or(|t| t == *seat) } else { to == 0 } {
                                net.send(now, c, to, &o);
                            }
                        }
                    }
                }
            }
            let mended: Vec<u32> = guests.iter().map(|g| g.mended).collect();
            assert_eq!(mended, [1, 1, 0], "{game}: once, and only who needed it");
            assert!(wrong == 0 && right > 400, "{game}: {wrong} ticks of another world in the end, {right} of the host's");
            // In any second: at most 60 messages, and 66 KB to each.
            for (from, ..) in &sent {
                let then = || sent.iter().filter(|s| (*from..from + 1.0).contains(&s.0));
                let to = |seat| then().filter(|s| s.1.is_none_or(|t| t == seat)).map(|s| s.2).sum::<usize>();
                assert!(then().count() <= 60, "{game}: {} messages in a second", then().count());
                assert!(to(1).max(to(2)) <= 66_000, "{game}: {} bytes in a second", to(1).max(to(2)));
            }
        }
    }

    /// Four players with every stick turning all the time is more than a packet holds of the ticks on their
    /// way: the newest still go out at once, and what is lost comes a little later. And each hears their own
    /// swings when they make them, once, and those of whoever stands beside them.
    #[test]
    fn four_busy_players_are_not_late_and_hear_their_swings() {
        for (game, lossy) in [("starter", false), ("starter", true), ("shardfall", false)] {
            let seats = [0u32, 1, 2, 3];
            let mut host = Host::new(seats.to_vec(), Some(0));
            let mut guests: Vec<Guest> = (1..4).map(|k| Guest::new(seats.to_vec(), Some(k))).collect();
            let mut sims: Vec<Sim> = (0..4).map(|_| build(game, &seats)).collect();
            let mut air: BTreeMap<u32, Vec<(usize, usize, String)>> = BTreeMap::new();
            let mut rng = pav_core::rng::Rng::new(3);
            let (mut late, mut most, mut swings) = (0, 0, [0usize; 2]);
            let is_swing = |e: &&SimEvent| matches!(e, SimEvent::Swing { .. });
            for n in 0..60 * 14u32 {
                for (from, to, text) in air.remove(&n).unwrap_or_default() {
                    match to {
                        0 => host.message(&text, from as u32),
                        _ => guests[to - 1].message(&text),
                    }
                }
                for k in 0..4usize {
                    let a = n as f32 * 0.03 + k as f32;
                    let (left, right) = (Vec2::from_angle(a), Vec2::from_angle(a * 1.5));
                    let raw = match game {
                        "shardfall" => Default::default(),
                        _ => pav_core::input::Raw { left, right, look: right * 0.05, ..Default::default() },
                    };
                    let input = InputFrame {
                        held: pav_core::input::buttons::PRIMARY,
                        move_dir: left * 0.3,
                        aim: Some(Vec3::new(right.x, 0.0, right.y) * 7.0),
                        raw,
                        ..Default::default()
                    };
                    let out = if k == 0 {
                        host.frame(&mut sims[0], 1.0 / 60.0, &input, &mut |_| ());
                        swings[0] += sims[0].drain_events().iter().filter(is_swing).count();
                        host.send(1.0 / 60.0)
                    } else {
                        let mut own = Vec::new();
                        guests[k - 1].frame(&mut sims[k], 1.0 / 60.0, &input, &mut |_| (), &mut own);
                        let heard = sims[k].drain_events();
                        if k == 1 {
                            swings[1] += own.iter().chain(&heard).filter(is_swing).count();
                        }
                        guests[k - 1].send(1.0 / 60.0)
                    };
                    for o in out {
                        for to in if k == 0 { 1..4 } else { 0..1 } {
                            let way = if lossy { 6 + rng.below(7) } else { 9 };
                            let arrives = o.reliable || !lossy || rng.f32() > 0.05;
                            if arrives && o.to.is_none_or(|t| t == to as u32) {
                                air.entry(n + way).or_default().push((k, to, o.text.clone()));
                            }
                        }
                    }
                }
                if n >= 180 {
                    let lag = host.tick - guests[0].run;
                    (late, most) = (late + lag, most.max(lag));
                }
            }
            let mean = late as f32 / (60.0 * 11.0) / 60.0 * 1000.0;
            println!("{game}, lossy {lossy}: {mean:.0} ms late, {} at most; swings {swings:?}", most * 1000 / 60);
            assert!(mean < 300.0 && most < 24, "{game}: {mean} ms, {most} ticks");
            assert!(guests.iter().all(|g| !g.desync));
            // (A few are still on their way, or were made and not struck.)
            assert!(swings[1].abs_diff(swings[0]) <= 3 + swings[0] / 12, "{game}: {swings:?} swings");
        }
    }

    #[test]
    fn a_players_own_character_answers_on_the_frame_they_act() {
        ["shardfall", "starter"].into_iter().for_each(answers_at_once);
    }

    fn answers_at_once(game: &str) {
        let seats = [0u32, 1];
        let mut guest = Guest::new(seats.to_vec(), Some(1));
        let mut sim = build(game, &seats);
        // Nothing has come from the host yet: the hero walks all the same.
        let input = InputFrame { move_dir: Vec2::X, ..Default::default() };
        let start = sim.feet(sim.character_of(1).unwrap()).unwrap();
        let mut at = start;
        for _ in 0..12 {
            guest.frame(&mut sim, 1.0 / 60.0, &input, &mut |_| {}, &mut Vec::new());
            let p = guest.hero().unwrap();
            at = p.pos - Vec3::Y * p.feet_offset;
        }
        assert!(at.x - start.x > 0.5, "after a fifth of a second it has gone {} m", at.x - start.x);
        assert_eq!(sim.feet(sim.character_of(1).unwrap()).unwrap(), start, "in the world it waits for the host");
    }

    #[test]
    fn a_player_who_leaves_leaves_every_copy_at_the_same_tick() {
        ["shardfall", "starter"].into_iter().for_each(leaves_everywhere);
    }

    fn leaves_everywhere(game: &str) {
        let seats = [0u32, 1, 2];
        let mut host = Host::new(seats.to_vec(), Some(0));
        let mut guest = Guest::new(seats.to_vec(), Some(1));
        let (mut a, mut b) = (build(game, &seats), build(game, &seats));
        for k in 0..240 {
            if k == 100 {
                host.leave(2);
            }
            host.frame(&mut a, 1.0 / 60.0, &hands(0, k as f64 / 60.0), &mut |_| {});
            for o in host.send(1.0 / 60.0) {
                if o.to.is_none_or(|t| t == 1) {
                    guest.message(&o.text);
                }
            }
            guest.frame(&mut b, 1.0 / 60.0, &hands(1, k as f64 / 60.0), &mut |_| {}, &mut Vec::new());
            for o in guest.send(1.0 / 60.0) {
                host.message(&o.text, 1);
            }
        }
        assert!(a.character_of(2).is_none() && b.character_of(2).is_none(), "gone from both");
        assert!(guest.run > 200 && !guest.desync);
    }

    #[test]
    fn whoever_leaves_the_others_play_on() {
        // The first player's hero is the game's own: when they go, the next player's takes its
        // place, on every copy at the same tick, and still answers to its own player.
        let seats = [0u32, 1, 2];
        let mut host = Host::new(seats.to_vec(), None);
        let mut guest = Guest::new(seats.to_vec(), Some(1));
        let (mut a, mut b) = (build("shardfall", &seats), build("shardfall", &seats));
        b.viewer = Some(1);
        let walk = InputFrame { move_dir: Vec2::X, ..Default::default() };
        let mut from = 0.0;
        for k in 0..260 {
            if k == 60 {
                host.leave(0);
            }
            if k == 140 {
                from = b.feet(b.character_of(1).unwrap()).unwrap().x;
            }
            host.frame(&mut a, 1.0 / 60.0, &InputFrame::default(), &mut |_| {});
            host.send(1.0 / 60.0).iter().for_each(|o| guest.message(&o.text));
            let input = if k >= 140 { walk } else { InputFrame::default() };
            guest.frame(&mut b, 1.0 / 60.0, &input, &mut |_| {}, &mut Vec::new());
            guest.send(1.0 / 60.0).iter().for_each(|o| host.message(&o.text, 1));
        }
        for sim in [&a, &b] {
            let g = sim.state.game.as_ref().unwrap();
            assert_eq!(g.hero_seats().iter().map(|h| h.0).collect::<Vec<_>>(), [1, 2]);
        }
        assert!(!guest.desync && guest.run > 200);
        let x = b.feet(b.character_of(1).unwrap()).unwrap().x;
        assert!(x > from + 0.4, "the player who stayed still steers (up to what stands there): {from} -> {x}");
        // Down a level the guest still sees its own hero, with its own bags.
        let f = b.frame();
        let g = f.game.as_ref().unwrap();
        assert_eq!(g.hero.as_ref().unwrap().name, "Kestrel");
        b.state.game.as_mut().unwrap().travel = pav_core::arpg::Place::Level(2).code().into();
        (0..3).for_each(|_| b.step(&InputFrame::default()));
        let g = b.frame().game.clone().unwrap();
        assert_eq!(g.hero.as_ref().unwrap().name, "Kestrel");
        let weapon = g.inv.as_ref().unwrap().equipment.iter().flatten().next().unwrap().base.clone();
        assert_ne!(weapon, "rusted_sword", "the Wanderer's");
    }
}
