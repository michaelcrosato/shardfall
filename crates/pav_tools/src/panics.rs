//! A panic (a bug in a game's rules, or in the engine) ends the tool call, not the session. The answer says
//! where it was, and the world stands at the beginning of the tick it happened in: the next `step` does it
//! again. (The browser can't catch one.)

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::panic::{AssertUnwindSafe, Location, catch_unwind, set_hook, take_hook};
use std::sync::Once;

use anyhow::{Error, Result, anyhow};
use pav_core::history::Before;

use crate::session::Session;

thread_local! {
    /// A tool runs on this thread: its panics are told in its answer, not printed.
    static CATCHING: Cell<bool> = const { Cell::new(false) };
    static WHERE: RefCell<Option<String>> = const { RefCell::new(None) };
}

fn listen() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let usual = take_hook();
        set_hook(Box::new(move |info| match CATCHING.get() {
            true => WHERE.set(info.location().map(Location::to_string)),
            false => usual(info),
        }));
    });
}

fn caught<R>(f: impl FnOnce() -> R) -> Result<R, String> {
    listen();
    let outer = CATCHING.replace(true);
    let r = catch_unwind(AssertUnwindSafe(f));
    CATCHING.set(outer);
    r.map_err(|what| {
        let place = WHERE.take().unwrap_or_else(|| "an unknown place".into());
        format!("panicked at {place}: {}", message(what.as_ref()))
    })
}

fn message(what: &(dyn Any + Send)) -> String {
    let text = what.downcast_ref::<&str>().map(|s| s.to_string());
    text.or_else(|| what.downcast_ref::<String>().cloned()).unwrap_or_else(|| "no message".into())
}

/// Runs a tool. What it says no to hasn't happened; where it breaks, the world is put in order.
pub fn guard<R>(session: &mut Session, run: impl FnOnce(&mut Session) -> Result<R>) -> Result<R> {
    let before = session.sim.before();
    match caught(|| run(session)) {
        Ok(Ok(r)) => Ok(r),
        Ok(Err(error)) => {
            session.sim.undo(before);
            Err(error)
        }
        Err(panic) => Err(mend(session, before, panic)),
    }
}

fn mend(session: &mut Session, before: Before, panic: String) -> Error {
    let sim = &mut session.sim;
    let (tick, here) = (sim.state.tick, before.same_place(&sim.state));
    // (In the call's first tick, or outside of one: what there was before the call is the beginning.)
    if !(here && tick == before.tick()) && caught(|| sim.recover()) == Ok(true) {
        return anyhow!("{panic}. The world stands at tick {tick}, just before it: `step ticks=1` does it again");
    }
    if here {
        sim.put_back(before);
        return anyhow!("{panic}. The world is as it was before this call");
    }
    anyhow!("{panic}. `load` the scene again")
}

#[cfg(test)]
mod tests {
    use super::*;
    use pav_core::InputFrame;

    fn breaks_at(tick: u64) -> impl FnOnce(&mut Session) -> Result<()> {
        move |s| {
            for _ in 0..100 {
                // (As a game's rules would, with the tick begun.)
                s.sim.step(&InputFrame { move_dir: glam::Vec2::X, ..Default::default() });
                if s.sim.state.tick == tick {
                    s.sim.state.entities.map.clear();
                    panic!("no shard {tick}");
                }
            }
            Ok(())
        }
    }

    #[test]
    fn a_panic_ends_the_call_and_not_the_session() {
        let mut s = Session::new("starter", 1).unwrap();
        s.step(10);
        let alone = {
            let mut s = Session::new("starter", 1).unwrap();
            s.step(10);
            (0..25).for_each(|_| s.sim.step(&InputFrame { move_dir: glam::Vec2::X, ..Default::default() }));
            s.sim.state_hash()
        };
        let said = guard(&mut s, breaks_at(35)).unwrap_err().to_string();
        assert!(said.contains("panics.rs:") && said.contains("no shard 35") && said.contains("tick 35"), "{said}");
        assert_eq!((s.sim.state.tick, s.sim.state_hash()), (35, alone), "as it was played up to there");
        // It goes on, and the recording is of what there was.
        s.step(20);
        assert_eq!(pav_core::Sim::replay(&s.sim.recording).unwrap().state_hash(), s.sim.state_hash());
        // Outside of a tick: as before the call, with what tools had done by then.
        let id = s.sim.state.player.unwrap();
        s.sim.set_position(id, s.sim.state.spawn);
        let was = s.sim.state_hash();
        let broke = |s: &mut Session| -> Result<()> {
            s.sim.state.entities.map.clear();
            panic!("halfway")
        };
        let said = guard(&mut s, broke).unwrap_err().to_string();
        assert!(said.contains("halfway") && said.contains("before this call"), "{said}");
        assert_eq!(s.sim.state_hash(), was);
    }
}
