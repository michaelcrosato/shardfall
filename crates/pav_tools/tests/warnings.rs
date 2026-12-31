//! What the engine only logs reaches the agent with the tool's answer.

use pav_tools::{Output, Session};
use serde_json::{Value, json};

fn call(s: &mut Session, tool: &str, args: Value) -> anyhow::Result<Value> {
    match pav_tools::call(s, tool, args.as_object().unwrap())? {
        Output::Json(v) => Ok(v),
        Output::Image { meta, .. } => Ok(meta),
    }
}

#[test]
fn a_warning_comes_with_the_answer_once() {
    let mut s = Session::new("starter", 1).unwrap();
    call(&mut s, "play", json!({})).unwrap();
    log::warn!(target: "pav_core::test", "the kettle is on");
    let r = call(&mut s, "play", json!({})).unwrap();
    assert_eq!(r["warnings"], json!(["the kettle is on"]));
    assert!(call(&mut s, "play", json!({})).unwrap().get("warnings").is_none());
}
