//! Runs the simulation at a fixed tick rate: on its own thread natively, and stepped from the
//! frame loop in the browser (no threads there). The renderer never waits for it: it reads the
//! two most recent frames and interpolates between them.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use pav_core::{InputFrame, RenderFrame, Sim, SimEvent};
use web_time::Instant;

#[cfg(not(target_arch = "wasm32"))]
type Job = Box<dyn FnOnce(&mut Sim) + Send>;

#[cfg(not(target_arch = "wasm32"))]
enum Cmd {
    Run(Job),
    /// Ticks of someone else's (`SimHost::drive`), who shows them.
    Drive(Job),
    Quit,
}

#[derive(Clone, Copy, Debug)]
pub struct TimeControl {
    pub paused: bool,
    /// Simulation speed multiplier (0.05 .. 8).
    pub speed: f32,
    /// Ticks to advance while paused.
    pub step_requests: u32,
    /// Holding the rewind button.
    pub rewinding: bool,
    /// Ticks travelled back per tick while rewinding.
    pub rewind_speed: u32,
    /// Jump to this tick (timeline scrubbing), keeping the future until play resumes.
    pub scrub: Option<u64>,
    /// A round on 52in1 goes by the clock, however seldom this is called (its page out of sight, once a second): what was
    /// missed is made up for, not dropped.
    pub on_time: bool,
}

impl Default for TimeControl {
    fn default() -> Self {
        Self { paused: false, speed: 1.0, step_requests: 0, rewinding: false, rewind_speed: 1, scrub: None, on_time: false }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SimStats {
    /// Measured ticks per second of wall time.
    pub tps: f32,
    /// Average CPU time per tick (ms).
    pub tick_ms: f32,
    pub tick: u64,
    pub entities: usize,
    /// Rewind range available (ticks).
    pub oldest: u64,
    pub newest: u64,
    pub history_mb: f32,
    pub rewound: bool,
}

pub struct FramePair {
    pub prev: Arc<RenderFrame>,
    pub curr: Arc<RenderFrame>,
    /// When `curr` became current (wall clock).
    pub curr_at: Instant,
    /// Wall-clock length of one tick at the current speed.
    pub tick_wall: f32,
}

pub struct Shared {
    pub frames: Mutex<FramePair>,
    pub input: Mutex<InputFrame>,
    /// What the others on this screen do, by seat (`couch`).
    others: Mutex<Vec<(u32, InputFrame)>>,
    pub control: Mutex<TimeControl>,
    pub stats: Mutex<SimStats>,
    pub crashed: Mutex<Option<String>>,
    /// Events for sound and effects, drained by the render thread.
    pub events: Mutex<Vec<SimEvent>>,
    /// When the input that is waiting for the next tick was pressed (latency measurement).
    pub input_stamp: Mutex<Option<Instant>>,
    /// (pressed, consumed by a tick, that tick's number) for the latest measured press.
    pub latency_probe: Mutex<Option<(Instant, Instant, u64)>>,
    /// Menu commands waiting for a tick (one rides along with each tick's input).
    pub cmds: Mutex<std::collections::VecDeque<pav_core::arpg::GameCmd>>,
}

impl Shared {
    /// Queues a game command for the next free tick.
    pub fn command(&self, c: pav_core::arpg::GameCmd) {
        let mut q = self.cmds.lock().unwrap();
        if q.len() < 64 {
            q.push_back(c);
        }
    }

    /// What another player on this screen does from now on. (Like the first one's, it waits here for the
    /// next tick, which there may be several frames to, or several of in one: a press is had once.)
    pub fn steer(&self, seat: u32, input: InputFrame) {
        let mut others = self.others.lock().unwrap();
        match others.iter_mut().find(|o| o.0 == seat) {
            Some((_, now)) => *now = input.after(now),
            None => others.push((seat, input)),
        }
    }

    /// They do nothing, or are gone.
    pub fn rest(&self, seat: u32) {
        let mut others = self.others.lock().unwrap();
        others.iter_mut().filter(|o| o.0 == seat).for_each(|o| o.1 = InputFrame::default());
    }

    /// What they do in the next tick.
    pub(crate) fn others(&self) -> Vec<(u32, InputFrame)> {
        let mut others = self.others.lock().unwrap();
        let now = others.clone();
        others.iter_mut().for_each(|o| o.1.spend());
        now
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub struct SimHost {
    tx: std::sync::mpsc::Sender<Cmd>,
    pub shared: Arc<Shared>,
    thread: Option<std::thread::JoinHandle<()>>,
}

/// In the browser the simulation lives on the main thread and `pump` advances it every frame.
#[cfg(target_arch = "wasm32")]
pub struct SimHost {
    sim: std::rc::Rc<std::cell::RefCell<Sim>>,
    clock: std::cell::RefCell<Clock>,
    pub shared: Arc<Shared>,
}

fn shared_for(sim: &mut Sim) -> Arc<Shared> {
    let f = Arc::new(sim.frame());
    Arc::new(Shared {
        frames: Mutex::new(FramePair { prev: f.clone(), curr: f, curr_at: Instant::now(), tick_wall: sim.dt() }),
        input: Mutex::new(InputFrame::default()),
        others: Mutex::default(),
        control: Mutex::new(TimeControl::default()),
        stats: Mutex::new(SimStats::default()),
        crashed: Mutex::new(None),
        events: Mutex::new(Vec::new()),
        input_stamp: Mutex::new(None),
        latency_probe: Mutex::new(None),
        cmds: Mutex::new(Default::default()),
    })
}

#[cfg(not(target_arch = "wasm32"))]
impl SimHost {
    pub fn start(mut sim: Sim) -> Self {
        let shared = shared_for(&mut sim);
        let (tx, rx) = std::sync::mpsc::channel();
        let sh = shared.clone();
        let thread = std::thread::Builder::new()
            .name("simulation".into())
            .spawn(move || {
                let sh2 = sh.clone();
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || run(sim, rx, sh2)));
                if let Err(e) = r {
                    let msg = e
                        .downcast_ref::<&str>()
                        .map(|s| s.to_string())
                        .or_else(|| e.downcast_ref::<String>().cloned())
                        .unwrap_or_else(|| "unknown panic".into());
                    *sh.crashed.lock().unwrap() = Some(msg);
                }
            })
            .expect("spawn simulation thread");
        Self { tx, shared, thread: Some(thread) }
    }

    /// Runs `f` on the simulation thread (fire and forget).
    pub fn exec(&self, f: impl FnOnce(&mut Sim) + Send + 'static) {
        let _ = self.tx.send(Cmd::Run(Box::new(f)));
    }

    /// Runs `f` on the simulation thread and waits for its result.
    pub fn query<R: Send + 'static>(&self, f: impl FnOnce(&mut Sim) -> R + Send + 'static) -> Option<R> {
        let (rtx, rrx) = std::sync::mpsc::channel();
        self.exec(move |sim| {
            let _ = rtx.send(f(sim));
        });
        rrx.recv_timeout(Duration::from_secs(5)).ok()
    }

    /// Runs `f`'s own ticks in place of the clock's (a shared world keeps its host's time): `f`
    /// calls `show` after each tick to be shown, the last two at most, and says how far (0..1)
    /// the picture is from the one before to the last. Its answer, unless the simulation is gone.
    pub fn drive<R: Send + 'static>(
        &self,
        f: impl FnOnce(&mut Sim, &mut dyn FnMut(&mut Sim)) -> (R, f32) + Send + 'static,
    ) -> Option<R> {
        let (rtx, rrx) = std::sync::mpsc::channel();
        let sh = self.shared.clone();
        let _ = self.tx.send(Cmd::Drive(Box::new(move |sim| {
            let _ = rtx.send(drive(sim, &sh, f));
        })));
        rrx.recv_timeout(Duration::from_secs(5)).ok()
    }

    /// Advances the simulation (the thread does this by itself natively).
    pub fn pump(&self) {}
}

#[cfg(target_arch = "wasm32")]
impl SimHost {
    pub fn start(mut sim: Sim) -> Self {
        let shared = shared_for(&mut sim);
        let sim = std::rc::Rc::new(std::cell::RefCell::new(sim));
        crate::save::save_as_hidden(sim.clone());
        Self { sim, clock: std::cell::RefCell::new(Clock::new()), shared }
    }

    pub fn exec(&self, f: impl FnOnce(&mut Sim) + 'static) {
        let mut sim = self.sim.borrow_mut();
        f(&mut sim);
        refresh(&mut sim, &self.shared);
    }

    pub fn query<R: 'static>(&self, f: impl FnOnce(&mut Sim) -> R + 'static) -> Option<R> {
        let mut sim = self.sim.borrow_mut();
        let r = f(&mut sim);
        refresh(&mut sim, &self.shared);
        Some(r)
    }

    /// Runs `f`'s own ticks in place of the clock's (a shared world keeps its host's time): `f`
    /// calls `show` after each tick to be shown, the last two at most, and says how far (0..1)
    /// the picture is from the one before to the last.
    pub fn drive<R: 'static>(&self, f: impl FnOnce(&mut Sim, &mut dyn FnMut(&mut Sim)) -> (R, f32) + 'static) -> Option<R> {
        Some(drive(&mut self.sim.borrow_mut(), &self.shared, f))
    }

    /// Runs the ticks that are due (called once per frame).
    pub fn pump(&self) {
        self.clock.borrow_mut().advance(&mut self.sim.borrow_mut(), &self.shared);
    }
}

impl SimHost {
    pub fn frames(&self) -> (Arc<RenderFrame>, Arc<RenderFrame>, Instant, f32) {
        let f = self.shared.frames.lock().unwrap();
        (f.prev.clone(), f.curr.clone(), f.curr_at, f.tick_wall)
    }

    pub fn control(&self) -> TimeControl {
        *self.shared.control.lock().unwrap()
    }

    pub fn set_control(&self, f: impl FnOnce(&mut TimeControl)) {
        f(&mut self.shared.control.lock().unwrap());
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Drop for SimHost {
    fn drop(&mut self) {
        let _ = self.tx.send(Cmd::Quit);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn drive<R>(sim: &mut Sim, sh: &Shared, f: impl FnOnce(&mut Sim, &mut dyn FnMut(&mut Sim)) -> (R, f32)) -> R {
    let dt = sim.dt();
    let (r, into) = f(sim, &mut |sim| publish(sim, sh, dt, Instant::now()));
    publish_events(sim, sh);
    let now = Instant::now();
    sh.frames.lock().unwrap().curr_at = now.checked_sub(Duration::from_secs_f32(dt * into.clamp(0.0, 1.0))).unwrap_or(now);
    r
}

fn publish(sim: &mut Sim, sh: &Shared, tick_wall: f32, at: Instant) {
    publish_events(sim, sh);
    let frame = Arc::new(sim.frame());
    let mut f = sh.frames.lock().unwrap();
    f.prev = std::mem::replace(&mut f.curr, frame);
    f.curr_at = at;
    f.tick_wall = tick_wall;
}

/// Shows the world after a job. Between two ticks it is the same moment, drawn anew: the picture glides on
/// from the tick before (a save a second, and every one would make it skip).
fn refresh(sim: &mut Sim, sh: &Shared) {
    if sh.frames.lock().unwrap().curr.tick != sim.state.tick {
        let dt = sim.dt();
        return publish(sim, sh, dt, Instant::now());
    }
    publish_events(sim, sh);
    let frame = Arc::new(sim.frame());
    sh.frames.lock().unwrap().curr = frame;
}

fn publish_events(sim: &mut Sim, sh: &Shared) {
    let events = sim.drain_events();
    if !events.is_empty() {
        let mut q = sh.events.lock().unwrap();
        q.extend(events);
        let n = q.len();
        if n > 512 {
            q.drain(..n - 512);
        }
    }
}

/// Fixed-rate ticking with time controls (pause, single steps, speed, rewind, scrubbing).
struct Clock {
    next: Instant,
    window_start: Instant,
    window_ticks: u32,
    busy: Duration,
    /// Seconds a tick takes to run, about.
    cost: f32,
    rewound: bool,
    studio_mode: pav_core::prop_preview::StudioMode,
}

impl Clock {
    fn new() -> Self {
        Self {
            next: Instant::now(),
            window_start: Instant::now(),
            window_ticks: 0,
            busy: Duration::ZERO,
            cost: 0.0,
            rewound: false,
            studio_mode: pav_core::prop_preview::StudioMode::World,
        }
    }

    /// Runs whatever is due now; returns how long until the next tick.
    fn advance(&mut self, sim: &mut Sim, sh: &Shared) -> Duration {
        let previewing = sim.studio_active();
        let mode = sim.studio_mode();
        if self.studio_mode != mode {
            self.studio_mode = mode;
            self.next = Instant::now();
        }
        let ctl = *sh.control.lock().unwrap();
        // The animation stage has its own play, pause and speed controls. The world's time
        // controls stay untouched, including a paused or rewound game behind the stage.
        let tick_wall = if previewing { sim.dt() } else { sim.dt() / ctl.speed.clamp(0.01, 16.0) };
        let (busy, window_ticks) = (&mut self.busy, &mut self.window_ticks);
        // (`shown`: catching up, only the last two ticks' frames are ever drawn.)
        let mut tick_once = |sim: &mut Sim, at: Instant, shown: bool| {
            let input = if previewing {
                InputFrame::default()
            } else {
                let mut i = sh.input.lock().unwrap();
                let mut frame = *i;
                i.spend();
                frame.cmd = sh.cmds.lock().unwrap().pop_front();
                frame
            };
            let stamp = if previewing { None } else { sh.input_stamp.lock().unwrap().take() };
            let t = Instant::now();
            if !previewing {
                sh.others().iter().for_each(|(seat, i)| sim.steer(*seat, *i));
            }
            sim.step(&input);
            *busy += t.elapsed();
            if let Some(s) = stamp {
                *sh.latency_probe.lock().unwrap() = Some((s, Instant::now(), sim.state.tick));
            }
            *window_ticks += 1;
            if shown {
                publish(sim, sh, tick_wall, at);
            } else {
                publish_events(sim, sh);
            }
        };
        // (As many as it can run in a twentieth of a second, where none may be lost.)
        let most = if ctl.on_time { (0.05 / self.cost.max(1e-5)).clamp(8.0, 120.0) as u32 } else { 8 };
        let due = |now: Instant, next: Instant| {
            if now < next { 0 } else { ((now - next).as_secs_f32() / tick_wall.max(1e-4)) as u32 + 1 }.min(most)
        };

        let now = Instant::now();
        if previewing {
            let n = due(now, self.next);
            for k in 0..n {
                // (A tick is of the moment it was due: the picture goes from the one before to it until the next is.)
                let at = self.next;
                self.next += Duration::from_secs_f32(tick_wall);
                tick_once(sim, at, k + 2 >= n);
            }
            if n == 8 && now > self.next {
                self.next = now;
            }
        } else if ctl.rewinding {
            let n = (((now.saturating_duration_since(self.next)).as_secs_f32() / sim.dt()) as u64 + 1).min(8);
            if now >= self.next {
                // (As many ticks back as have gone by, however few frames there were.)
                self.next += Duration::from_secs_f32(sim.dt() * n as f32);
                if now > self.next {
                    self.next = now;
                }
                let oldest = sim.history.oldest_tick().unwrap_or(sim.state.tick);
                let target = sim.state.tick.saturating_sub(n * ctl.rewind_speed.max(1) as u64).max(oldest);
                if target < sim.state.tick && sim.rewind_to(target) {
                    self.rewound = true;
                }
                let dt = sim.dt();
                publish(sim, sh, dt, now);
            }
        } else if let Some(t) = ctl.scrub {
            sh.control.lock().unwrap().scrub = None;
            if sim.rewind_to(t) {
                self.rewound = true;
            }
            let dt = sim.dt();
            publish(sim, sh, dt, now);
            self.next = now;
        } else if ctl.paused {
            if ctl.step_requests > 0 {
                sh.control.lock().unwrap().step_requests -= 1;
                if self.rewound {
                    sim.commit_rewind();
                    self.rewound = false;
                }
                tick_once(sim, now, true);
            }
            self.next = now;
        } else {
            if self.rewound {
                // Acting after a rewind starts a new timeline.
                sim.commit_rewind();
                self.rewound = false;
                self.next = now;
            }
            let n = due(now, self.next);
            for k in 0..n {
                // (A tick is of the moment it was due: the picture goes from the one before to it until the next is.)
                let at = self.next;
                self.next += Duration::from_secs_f32(tick_wall);
                tick_once(sim, at, k + 2 >= n);
            }
            if n > 0 {
                self.cost += (now.elapsed().as_secs_f32() / n as f32 - self.cost) * 0.2;
            }
            // Too far behind: drop time instead of spiralling. (A round owes two seconds at most.)
            let late = now.saturating_duration_since(self.next);
            if n == most && late > Duration::from_secs(if ctl.on_time { 2 } else { 0 }) {
                self.next = now - if ctl.on_time { Duration::from_secs(2) } else { Duration::ZERO };
            }
        }

        let elapsed = self.window_start.elapsed();
        if elapsed >= Duration::from_millis(500) {
            let mut s = sh.stats.lock().unwrap();
            s.tps = self.window_ticks as f32 / elapsed.as_secs_f32();
            s.tick_ms = if self.window_ticks > 0 { self.busy.as_secs_f32() * 1000.0 / self.window_ticks as f32 } else { 0.0 };
            s.tick = sim.state.tick;
            s.entities = sim.state.entities.len();
            s.oldest = sim.history.oldest_tick().unwrap_or(sim.state.tick);
            s.newest = sim.history.newest_tick().unwrap_or(sim.state.tick).max(sim.state.tick);
            s.history_mb = sim.history.approx_bytes() as f32 / 1.0e6;
            s.rewound = self.rewound;
            self.window_start = Instant::now();
            self.window_ticks = 0;
            self.busy = Duration::ZERO;
        }
        if ctl.paused && !previewing { Duration::from_millis(4) } else { self.next.saturating_duration_since(Instant::now()) }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn run(mut sim: Sim, rx: std::sync::mpsc::Receiver<Cmd>, sh: Arc<Shared>) {
    use std::sync::mpsc::{RecvTimeoutError, TryRecvError};
    let mut clock = Clock::new();
    loop {
        // Commands first.
        loop {
            match rx.try_recv() {
                Ok(Cmd::Run(job)) => {
                    job(&mut sim);
                    refresh(&mut sim, &sh);
                }
                Ok(Cmd::Drive(job)) => job(&mut sim),
                Ok(Cmd::Quit) => return,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }
        let wait = clock.advance(&mut sim, &sh);
        match rx.recv_timeout(wait) {
            Ok(Cmd::Run(job)) => {
                job(&mut sim);
                refresh(&mut sim, &sh);
            }
            Ok(Cmd::Drive(job)) => job(&mut sim),
            Ok(Cmd::Quit) => return,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A screen faster than the ticks: another player's press is had by one tick, and by no more than one.
    #[test]
    fn a_press_of_another_player_waits_for_a_tick() {
        use pav_core::input::buttons::{DODGE, SECONDARY};
        let shared = shared_for(&mut Sim::empty(1));
        let press = InputFrame { held: DODGE | SECONDARY, pressed: DODGE, ..Default::default() };
        shared.steer(1, press);
        shared.steer(1, InputFrame { held: SECONDARY, ..Default::default() });
        shared.steer(2, InputFrame::default());
        let had = |s: &Shared| s.others().iter().map(|(seat, i)| (*seat, i.held, i.pressed)).collect::<Vec<_>>();
        assert_eq!(had(&shared), [(1, SECONDARY, DODGE), (2, 0, 0)]);
        assert_eq!(had(&shared), [(1, SECONDARY, 0), (2, 0, 0)]);
        shared.steer(1, press);
        shared.rest(1);
        assert_eq!(had(&shared)[0], (1, 0, 0));
    }

    /// The picture goes on between two ticks: drawn so long after one was due, it is that far on the way to it.
    #[test]
    fn the_picture_glides_from_tick_to_tick() {
        let mut sim = Sim::new("starter", 1).unwrap();
        let shared = shared_for(&mut sim);
        let mut clock = Clock::new();
        for late in [1u64, 8, 15] {
            clock.next = Instant::now() - Duration::from_millis(late);
            clock.advance(&mut sim, &shared);
            let f = shared.frames.lock().unwrap();
            let way = (Instant::now() - f.curr_at).as_secs_f32() / f.tick_wall;
            assert!(way >= late as f32 / 1000.0 * 60.0 - 0.02, "{late} ms after it was due: {way} of the way");
        }
    }

    /// A job between two ticks (a save, a teleport) doesn't make the picture skip: it is the same moment's.
    #[test]
    fn a_job_leaves_the_picture_gliding() {
        let mut sim = Sim::new("starter", 1).unwrap();
        let shared = shared_for(&mut sim);
        for _ in 0..3 {
            sim.step(&InputFrame::default());
            publish(&mut sim, &shared, 1.0 / 60.0, Instant::now());
        }
        let id = sim.state.player.unwrap();
        let at = shared.frames.lock().unwrap().curr_at;
        sim.set_position(id, glam::Vec3::new(1.0, 0.0, 1.0));
        refresh(&mut sim, &shared);
        let f = shared.frames.lock().unwrap();
        assert_eq!((f.prev.tick, f.curr.tick, f.curr_at), (2, 3, at));
        assert!((f.curr.player.unwrap() == id) && f.curr.objects.iter().any(|o| o.id == id && (o.pos.x - 1.0).abs() < 0.01));
    }

    /// A round keeps time when it is called once a second; otherwise what was missed is missed.
    #[test]
    fn a_round_out_of_sight_keeps_time() {
        for (on_time, ticks) in [(true, 290..=310), (false, 35..=45)] {
            let mut sim = Sim::new("starter", 1).unwrap();
            let shared = shared_for(&mut sim);
            shared.control.lock().unwrap().on_time = on_time;
            let mut clock = Clock::new();
            clock.advance(&mut sim, &shared);
            for _ in 0..5 {
                clock.next -= Duration::from_secs(1);
                clock.advance(&mut sim, &shared);
            }
            assert!(ticks.contains(&sim.state.tick), "{on_time}: {} ticks in five seconds", sim.state.tick);
        }
    }

    /// Going back goes as far as the time it is held, however few pictures are drawn meanwhile.
    #[test]
    fn rewinding_keeps_its_own_time() {
        let mut sim = Sim::new("starter", 1).unwrap();
        (0..240).for_each(|_| sim.step(&InputFrame::default()));
        let shared = shared_for(&mut sim);
        shared.control.lock().unwrap().rewinding = true;
        let mut clock = Clock::new();
        // (A picture every 50 ms: three ticks' time each.)
        for _ in 0..20 {
            clock.next -= Duration::from_millis(50);
            clock.advance(&mut sim, &shared);
        }
        assert!((175..=185).contains(&sim.state.tick), "a second back from 240 is {}", sim.state.tick);
    }

    #[test]
    fn preview_runs_over_a_paused_world_without_changing_its_time_controls() {
        let mut sim = Sim::empty(1);
        let shared = shared_for(&mut sim);
        {
            let mut control = shared.control.lock().unwrap();
            control.paused = true;
            control.speed = 8.0;
        }
        let mut clock = Clock::new();
        clock.rewound = true;
        sim.preview_open(Some("QUATERNIUS/Idle_Loop"), None).unwrap();
        clock.advance(&mut sim, &shared);
        let time = sim.preview_info().unwrap().time;
        assert!(time >= sim.dt() && time < sim.dt() * 2.0);
        assert!(clock.rewound, "opening a preview must not commit the world's rewind");
        assert_eq!(sim.state.tick, 0);
        let control = *shared.control.lock().unwrap();
        assert!(control.paused);
        assert_eq!(control.speed, 8.0);
        sim.preview_close();
        clock.advance(&mut sim, &shared);
        assert_eq!(sim.state.tick, 0, "the paused world stays paused after closing");
        assert!(clock.rewound);
    }
}
