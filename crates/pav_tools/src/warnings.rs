//! What the engine warns about while a tool runs (a prop file that doesn't read, a level that
//! names a missing asset, a sound with a mistake in it): heard here and handed over with the
//! tool's answer, so nobody has to find out from a magenta box.

use std::sync::{Mutex, Once};

use serde_json::{Value, json};

use crate::tools::Output;

static HEARD: Mutex<Vec<String>> = Mutex::new(Vec::new());

struct Ear;

impl log::Log for Ear {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.level() <= log::Level::Warn && m.target().starts_with("pav_")
    }
    fn log(&self, r: &log::Record) {
        if self.enabled(r.metadata()) {
            let mut heard = HEARD.lock().unwrap_or_else(|e| e.into_inner());
            let text = r.args().to_string();
            if !heard.contains(&text) {
                heard.push(text);
            }
        }
    }
    fn flush(&self) {}
}

/// Listens from now on, where nobody else does (the app has its own log).
pub fn listen() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        if log::set_logger(&Ear).is_ok() {
            log::set_max_level(log::LevelFilter::Warn);
        }
    });
}

/// Puts what was heard since the last call into a tool's answer, as `warnings`.
pub fn attach(answer: anyhow::Result<Output>) -> anyhow::Result<Output> {
    const MOST: usize = 12;
    let mut heard = std::mem::take(&mut *HEARD.lock().unwrap_or_else(|e| e.into_inner()));
    if heard.is_empty() {
        return answer;
    }
    if heard.len() > MOST {
        let more = heard.len() - MOST;
        heard.truncate(MOST);
        heard.push(format!("and {more} more"));
    }
    let put = |v: &mut Value| match v {
        Value::Object(o) => drop(o.insert("warnings".into(), json!(heard))),
        v => *v = json!({ "result": v.take(), "warnings": heard }),
    };
    match answer {
        Ok(Output::Json(mut v)) => {
            put(&mut v);
            Ok(Output::Json(v))
        }
        Ok(Output::Image { png, path, mut meta }) => {
            put(&mut meta);
            Ok(Output::Image { png, path, meta })
        }
        Err(e) => Err(e.context(format!("warnings: {}", heard.join("; ")))),
    }
}
