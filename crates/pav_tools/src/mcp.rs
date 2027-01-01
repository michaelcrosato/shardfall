//! Minimal MCP server (JSON-RPC 2.0 over stdio, newline-delimited). Exposes every tool in the
//! registry; images come back as MCP image content so agents can look at captures directly.

use std::io::{BufRead, Write};

use anyhow::Result;
use serde_json::{Value, json};

use crate::bridge::Client;
use crate::session::Session;
use crate::tools::{self, Args, Output, TOOLS};

const PROTOCOL: &str = "2025-06-18";

pub fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let b = [c[0], *c.get(1).unwrap_or(&0), *c.get(2).unwrap_or(&0)];
        let n = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

/// The tools an agent has in front of it from the start: enough to load, play, look, check and
/// tune. The rest are one call away through `tool`, so a session doesn't carry eighty schemas
/// (some 12,000 tokens) in every request.
const CORE: &[&str] = &[
    "scenes",
    "load",
    "step",
    "status",
    "input",
    "entities",
    "capture",
    "filmstrip",
    "ui",
    "see",
    "camera",
    "api",
    "play",
    "bench",
    "params",
    "set",
    "rooms",
    "goto",
    "room_check",
    "assets",
    "audio_capture",
    "record_save",
    "replay",
];

/// The gateway to every tool `tools/list` leaves out.
const GATEWAY: &str = "tool";

/// Which tools `tools/list` spells out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Listed {
    /// `CORE` and the gateway.
    Core,
    /// Those and the studios' (assets, animation, creatures): a live studio session.
    Studio,
    All,
}

fn entry(name: &str, description: &str, schema: Value) -> Value {
    json!({ "name": name, "description": description, "inputSchema": schema })
}

/// The MCP `tools/list` result: each listed tool with its help and argument schema, and the
/// gateway to the others.
pub fn tool_list(which: Listed) -> Value {
    let studio = ["Assets", "Animation", "Creatures"];
    let listed = |name: &str| match which {
        Listed::All => true,
        _ if CORE.contains(&name) => true,
        Listed::Core => false,
        Listed::Studio => tools::FAMILIES.iter().any(|(f, names)| studio.contains(f) && names.contains(&name)),
    };
    let mut out: Vec<Value> = TOOLS.iter().filter(|t| listed(t.name)).map(|t| entry(t.name, t.help, tools::schema(t))).collect();
    if which != Listed::All {
        let more: Vec<String> = tools::FAMILIES
            .iter()
            .filter_map(|(family, names)| {
                let rest: Vec<&str> = names.iter().copied().filter(|n| !listed(n)).collect();
                (!rest.is_empty()).then(|| format!("{family}: {}", rest.join(" ")))
            })
            .collect();
        let help = format!("Every other engine tool. `name` alone describes it; with `args` it runs. {}.", more.join(". "));
        out.push(entry(
            GATEWAY,
            &help,
            json!({ "type": "object", "properties": {
                "name": { "type": "string", "description": "the tool" },
                "args": { "type": "object", "description": "its arguments ({} for none)" },
            }, "required": ["name"] }),
        ));
    }
    json!({ "tools": out })
}

/// What a call through the gateway asks for: a tool's description, or the tool and its arguments.
enum Asked {
    Describe(Value),
    Run(String, Args),
}

fn through_gateway(name: &str, args: Args) -> Asked {
    if name != GATEWAY {
        return Asked::Run(name.to_string(), args);
    }
    let inner = args.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
    // (Some clients send an object argument as JSON text.)
    let given = match args.get("args") {
        Some(Value::Object(a)) => Some(a.clone()),
        Some(Value::String(t)) => serde_json::from_str(t).ok(),
        _ => None,
    };
    match (given, tools::find(&inner)) {
        (None, Some(t)) => Asked::Describe(entry(t.name, t.help, tools::schema(t))),
        (given, _) => Asked::Run(inner, given.unwrap_or_default()),
    }
}

fn call(session: &mut Session, name: &str, args: &Args) -> Value {
    match tools::call(session, name, args) {
        Ok(Output::Json(v)) => json!({ "content": [{ "type": "text", "text": v.to_string() }] }),
        Ok(Output::Image { png, meta, .. }) => json!({ "content": [
            { "type": "image", "data": base64(&png), "mimeType": "image/png" },
            { "type": "text", "text": meta.to_string() },
        ] }),
        Err(e) => json!({ "content": [{ "type": "text", "text": format!("{e:#}") }], "isError": true }),
    }
}

/// Forwards a call to a running game through the live bridge.
fn call_live(client: &mut Client, name: &str, args: &Args) -> Value {
    match client.request(name, args) {
        Ok(r) => {
            if let Some(e) = r.get("error").and_then(|e| e.as_str()) {
                return json!({ "content": [{ "type": "text", "text": e }], "isError": true });
            }
            let text = r.get("result").cloned().unwrap_or(Value::Null).to_string();
            match r.get("png").and_then(|p| p.as_str()) {
                Some(png) => json!({ "content": [
                    { "type": "image", "data": png, "mimeType": "image/png" },
                    { "type": "text", "text": text },
                ] }),
                None => json!({ "content": [{ "type": "text", "text": text }] }),
            }
        }
        Err(e) => json!({ "content": [{ "type": "text", "text": format!("{e:#}") }], "isError": true }),
    }
}

/// Serves a local headless session until stdin closes.
pub fn serve(mut session: Session, listed: Listed) -> Result<()> {
    run(&mut |name, args| call(&mut session, name, args), "headless session", listed)
}

/// Serves the running game at `addr` (live bridge) until stdin closes.
pub fn serve_live(addr: &str, listed: Listed) -> Result<()> {
    let mut client = Client::connect(addr)?;
    run(&mut |name, args| call_live(&mut client, name, args), "the running game (live bridge)", listed)
}

/// What an agent reads as it connects.
fn instructions(target: &str) -> String {
    format!(
        "Pavilion, a game engine made for agents; these tools drive {target}. `scenes` and `load` start one, `input` plays it, \
         `capture` shows it (`filmstrip` for motion, `ui` for the screen as text), `play bot=true` finds out whether it can be won, \
         `bench` what it costs, `params` and `set` tune it. The tools not listed run through `tool` (its description names them; \
         `tool name=X` gives X's arguments). Assets: `assets find=words` (or `shelf=prop`, `shelf=clip`) before making one, then \
         `asset_edit` (`action=schema` is its field guide), `asset_preview views=true`, `asset_spawn`; pass the last reply's \
         `revision` as `if_revision`. Making a game: docs/MAKE_A_GAME.md, and `api find=words` for what it can call. A running game: start it with `--bridge` and serve \
         `pav mcp --live`."
    )
}

fn run(call: &mut dyn FnMut(&str, &Args) -> Value, target: &str, listed: Listed) -> Result<()> {
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let msg: Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(e) => {
                writeln!(out, "{}", json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": e.to_string()}}))?;
                out.flush()?;
                continue;
            }
        };
        let Some(id) = msg.get("id").cloned() else { continue }; // notifications need no reply
        let method = msg.get("method").and_then(|m| m.as_str()).unwrap_or("");
        let params = msg.get("params").cloned().unwrap_or(json!({}));
        let result = match method {
            "initialize" => Ok(json!({
                "protocolVersion": params.get("protocolVersion").and_then(|v| v.as_str()).unwrap_or(PROTOCOL),
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "shardfall", "version": env!("CARGO_PKG_VERSION") },
                "instructions": instructions(target),
            })),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(tool_list(listed)),
            "tools/call" => {
                let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let args = params.get("arguments").and_then(|v| v.as_object()).cloned().unwrap_or_default();
                Ok(match through_gateway(name, args) {
                    Asked::Describe(tool) => json!({ "content": [{ "type": "text", "text": tool.to_string() }] }),
                    Asked::Run(name, args) => call(&name, &args),
                })
            }
            _ => Err(json!({ "code": -32601, "message": format!("unknown method {method}") })),
        };
        let reply = match result {
            Ok(r) => json!({ "jsonrpc": "2.0", "id": id, "result": r }),
            Err(e) => json!({ "jsonrpc": "2.0", "id": id, "error": e }),
        };
        writeln!(out, "{reply}")?;
        out.flush()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The gateway describes a tool by name, runs it with arguments (an object or its JSON
    /// text), and leaves plain calls as they are.
    #[test]
    fn the_gateway_reaches_every_tool() {
        let args = |v: Value| v.as_object().cloned().unwrap();
        let Asked::Describe(t) = through_gateway(GATEWAY, args(json!({ "name": "levelmap" }))) else { panic!("described") };
        assert_eq!(t["name"], "levelmap");
        assert!(t["inputSchema"]["properties"]["depth"].is_object());
        for given in [json!({ "name": "level", "args": { "depth": 7 } }), json!({ "name": "level", "args": "{\"depth\": 7}" })] {
            let Asked::Run(name, a) = through_gateway(GATEWAY, args(given)) else { panic!("run") };
            assert_eq!((name.as_str(), &a["depth"]), ("level", &json!(7)));
        }
        let Asked::Run(name, _) = through_gateway("step", args(json!({ "ticks": 1 }))) else { panic!("run") };
        assert_eq!(name, "step");
        let Asked::Run(name, _) = through_gateway(GATEWAY, args(json!({ "name": "nothing" }))) else { panic!("run") };
        assert_eq!(name, "nothing", "an unknown name goes on to the tool error, which suggests one");
    }

    /// Every tool is in one family, and what the list leaves out the gateway names.
    #[test]
    fn families_hold_every_tool_once() {
        let mut named: Vec<&str> = tools::FAMILIES.iter().flat_map(|f| f.1.iter().copied()).collect();
        named.sort_unstable();
        let mut all: Vec<&str> = TOOLS.iter().map(|t| t.name).collect();
        all.sort_unstable();
        assert_eq!(named, all);
        assert!(CORE.iter().all(|n| tools::find(n).is_some()));
        let core = tool_list(Listed::Core);
        let listed: Vec<&str> = core["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
        let gateway = core["tools"].as_array().unwrap().last().unwrap()["description"].as_str().unwrap().to_string();
        for t in TOOLS {
            assert!(listed.contains(&t.name) || gateway.split([' ', '.']).any(|w| w == t.name), "{} can't be found", t.name);
        }
    }

    #[test]
    fn base64_matches_known_values() {
        assert_eq!(super::base64(b"Man"), "TWFu");
        assert_eq!(super::base64(b"Ma"), "TWE=");
        assert_eq!(super::base64(b"M"), "TQ==");
    }
}
