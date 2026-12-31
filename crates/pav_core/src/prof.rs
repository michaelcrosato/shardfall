//! Where a tick's time goes: named scopes, summed while a measurement runs (`bench
//! profile=true`). Off (always, in the browser) a scope is one thread-local read.

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use std::cell::{Cell, RefCell};
    use std::time::{Duration, Instant};

    thread_local! {
        static ON: Cell<bool> = const { Cell::new(false) };
        static SPENT: RefCell<Vec<(&'static str, Duration, u64)>> = const { RefCell::new(Vec::new()) };
    }

    /// Times the code until it drops, under `name`. Scopes inside scopes both count.
    #[must_use = "a scope times the code until it drops"]
    pub struct Scope(Option<(&'static str, Instant)>);

    pub fn scope(name: &'static str) -> Scope {
        Scope(ON.get().then(|| (name, Instant::now())))
    }

    impl Drop for Scope {
        fn drop(&mut self) {
            let Some((name, t)) = self.0.take() else { return };
            let spent = t.elapsed();
            SPENT.with_borrow_mut(|v| match v.iter_mut().find(|x| std::ptr::eq(x.0, name) || x.0 == name) {
                Some(x) => {
                    x.1 += spent;
                    x.2 += 1;
                }
                None => v.push((name, spent, 1)),
            });
        }
    }

    /// Starts measuring on this thread, from nothing.
    pub fn start() {
        SPENT.with_borrow_mut(Vec::clear);
        ON.set(true);
    }

    /// Stops measuring: each scope's name, milliseconds and calls, the most expensive first.
    pub fn stop() -> Vec<(&'static str, f64, u64)> {
        ON.set(false);
        let mut out: Vec<_> =
            SPENT.with_borrow_mut(std::mem::take).into_iter().map(|(n, d, c)| (n, d.as_secs_f64() * 1000.0, c)).collect();
        out.sort_by(|a, b| b.1.total_cmp(&a.1));
        out
    }
}

#[cfg(target_arch = "wasm32")]
mod imp {
    #[must_use = "a scope times the code until it drops"]
    pub struct Scope;
    pub fn scope(_: &'static str) -> Scope {
        Scope
    }
    pub fn start() {}
    pub fn stop() -> Vec<(&'static str, f64, u64)> {
        Vec::new()
    }
}

pub use imp::{Scope, scope, start, stop};
