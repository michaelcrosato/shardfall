//! `pav` — the headless agent CLI.
//!
//!   pav <tool> [key=value ...]      run one tool on a fresh session (scene=... seed=... ticks=... apply first)
//!   pav repl [--stop-on-error]       read tool lines from stdin, one session for all of them
//!   pav live [addr] [--stop-on-error] the same, but inside a running game (started with --bridge)
//!   pav mcp [scene]                 MCP server on a headless session
//!   pav mcp --live [addr]           MCP server forwarding to a running game (lists the studios' tools too)
//!   pav mcp ... --all               list every tool's schema (the default lists a core and a gateway)
//!   pav help [tool | all]           the tools by family; one tool's arguments; everything

use std::io::BufRead;

use anyhow::{Result, anyhow};
use pav_tools::mcp::Listed;
use pav_tools::tools::{self, Args, Output};
use pav_tools::{Session, TOOLS, bridge};
use serde_json::Value;

fn parse_args(words: &[String]) -> Result<Args> {
    let mut a = Args::new();
    for w in words.iter().filter(|w| *w != "--stop-on-error") {
        let Some((k, v)) = w.split_once('=') else {
            return Err(anyhow!("\"{w}\" is not key=value (`pav help <tool>` lists a tool's arguments)"));
        };
        let val = serde_json::from_str::<Value>(v).unwrap_or_else(|_| Value::String(v.to_string()));
        a.insert(k.trim_start_matches("--").to_string(), val);
    }
    Ok(a)
}

/// A line's words: split at spaces, but for those in \"quotes\", [lists] and {objects}.
fn words(line: &str) -> Vec<String> {
    let (mut out, mut word) = (Vec::new(), String::new());
    let (mut quoted, mut escaped, mut depth) = (false, false, 0i32);
    for c in line.chars() {
        if c.is_whitespace() && !quoted && depth <= 0 {
            if !word.is_empty() {
                out.push(std::mem::take(&mut word));
            }
            continue;
        }
        match c {
            _ if escaped => escaped = false,
            '\\' if quoted => escaped = true,
            // (An apostrophe is part of a name; a quote opens only a whole value or an item of one.)
            '"' if quoted || depth > 0 || word.is_empty() || word.ends_with('=') => quoted = !quoted,
            '[' | '{' if !quoted => depth += 1,
            ']' | '}' if !quoted => depth -= 1,
            _ => {}
        }
        word.push(c);
    }
    if !word.is_empty() {
        out.push(word);
    }
    out
}

/// Structured lines keep animation poses and text intact in a REPL. The older
/// `tool key=value` syntax remains useful for short commands.
fn parse_line(line: &str) -> Result<Option<(String, Args)>> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return Ok(None);
    }
    // A JSON command spread over several lines arrives a line at a time: say so once per line,
    // briefly, instead of echoing each piece back as an unknown tool.
    const ONE_LINE: &str = "send each JSON command on one line";
    if line.starts_with(['"', '}', ']', '[', ',']) {
        return Err(anyhow!("this line is a piece of a JSON command; {ONE_LINE}"));
    }
    if line.starts_with('{') {
        let value: Value = serde_json::from_str(line).map_err(|error| {
            if error.is_eof() {
                return anyhow!("this JSON command continues on the next line; {ONE_LINE}");
            }
            let mut values = serde_json::Deserializer::from_str(line).into_iter::<Value>();
            if values.next().is_some_and(|v| v.is_ok()) && values.next().is_some_and(|v| v.is_ok()) {
                return anyhow!("this line holds more than one command; put each on its own line");
            }
            anyhow!(error)
        })?;
        let name = value
            .get("tool")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| anyhow!("a JSON command needs a non-empty tool string"))?;
        let args = match value.get("args") {
            Some(Value::Object(a)) => a.clone(),
            None => Args::new(),
            _ => return Err(anyhow!("a JSON command's args must be an object")),
        };
        return Ok(Some((name.to_string(), args)));
    }
    let words = words(line);
    Ok(Some((words[0].clone(), parse_args(&words[1..])?)))
}

fn print(out: Result<Output>) -> bool {
    match out {
        Ok(Output::Json(v)) => {
            println!("{}", serde_json::to_string(&v).unwrap_or_default());
            true
        }
        Ok(Output::Image { meta, .. }) => {
            println!("{}", serde_json::to_string(&meta).unwrap_or_default());
            true
        }
        Err(e) => {
            println!("{}", serde_json::json!({ "error": format!("{e:#}") }));
            false
        }
    }
}

fn run_lines(input: impl BufRead, stop_on_error: bool, mut call: impl FnMut(&str, &Args) -> Result<Output>) -> Result<()> {
    for (line_number, line) in input.lines().enumerate() {
        let ok = match parse_line(&line?) {
            Ok(Some((name, args))) => print(call(&name, &args)),
            Ok(None) => true,
            Err(e) => print(Err(e)),
        };
        if !ok && stop_on_error {
            return Err(anyhow!("command on line {} failed; remaining commands were not run", line_number + 1));
        }
    }
    Ok(())
}

fn describe(t: &pav_tools::tools::Tool) {
    println!("{}: {}", t.name, t.help);
    for a in t.args {
        let about = if a.help.is_empty() { String::new() } else { format!("  {}", a.help) };
        println!("  {}=<{}>{about}", a.name, a.kind);
    }
}

/// `pav help`: what there is, by family (a screenful). `pav help NAME`: how to call it.
fn help(what: Option<&str>) -> Result<()> {
    match what {
        Some("all") => TOOLS.iter().for_each(describe),
        Some(name) => {
            let known =
                || pav_core::issue::suggestion(name, TOOLS.iter().map(|t| t.name)).unwrap_or_else(|| "see `pav help`".into());
            describe(tools::find(name).ok_or_else(|| anyhow!("no tool \"{name}\": {}", known()))?);
        }
        None => {
            println!(
                "pav <tool> [key=value ...]   one tool on a fresh session (scene= seed= ticks= set it up first)\n\
                 pav repl                     one session, a tool a line (or {{\"tool\":\"x\",\"args\":{{}}}}); --stop-on-error\n\
                 pav live [addr]              the same in a running game (started with --bridge)\n\
                 pav mcp [scene] | --live     the tools as an MCP server\n\
                 pav help <tool> | all        a tool's arguments; everything's"
            );
            for (family, names) in tools::FAMILIES {
                println!("\n{family}");
                for t in names.iter().filter_map(|n| tools::find(n)) {
                    // The first clause says what it is for.
                    let end = [". ", "; ", ": ", " ("].iter().filter_map(|stop| t.help.find(stop)).min().unwrap_or(t.help.len());
                    let first = t.help[..end].trim_end_matches('.');
                    println!("  {:<17}{first}", t.name);
                }
            }
        }
    }
    Ok(())
}

fn main() -> Result<()> {
    // The repository's own files, as they are now.
    pav_core::arpg::data::live();
    pav_core::anim::live();
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = argv.first().cloned() else {
        return help(None);
    };
    match cmd.as_str() {
        "help" | "--help" | "-h" => help(argv.get(1).map(String::as_str))?,
        "mcp" => {
            let flag = |f: &str| argv.iter().any(|a| a == f);
            let (live, all) = (flag("--live"), flag("--all"));
            let listed = if all {
                Listed::All
            } else if live {
                Listed::Studio
            } else {
                Listed::Core
            };
            let at = argv.iter().skip(1).find(|a| !a.starts_with("--")).cloned();
            if live {
                pav_tools::mcp::serve_live(at.as_deref().unwrap_or(bridge::DEFAULT_ADDR), listed)?;
            } else {
                pav_tools::mcp::serve(Session::new(at.as_deref().unwrap_or("playground"), 1)?, listed)?;
            }
        }
        "live" => {
            let stop_on_error = argv.iter().any(|a| a == "--stop-on-error");
            let addr =
                argv.iter().skip(1).find(|a| a.as_str() != "--stop-on-error").map(String::as_str).unwrap_or(bridge::DEFAULT_ADDR);
            let mut client = bridge::Client::connect(addr)?;
            run_lines(std::io::stdin().lock(), stop_on_error, |name, args| client.call(name, args).map(Output::Json))?;
        }
        "repl" => {
            let mut session = Session::new("playground", 1)?;
            let stop_on_error = argv.iter().any(|a| a == "--stop-on-error");
            run_lines(std::io::stdin().lock(), stop_on_error, |name, args| tools::call(&mut session, name, args))?;
        }
        name => {
            let mut args = match parse_args(&argv[1..]) {
                Ok(args) => args,
                Err(e) => {
                    print(Err(e));
                    std::process::exit(1);
                }
            };
            let scene = args.get("scene").and_then(|v| v.as_str()).unwrap_or("playground").to_string();
            let seed = args.get("seed").and_then(|v| v.as_u64()).unwrap_or(1);
            let mut session = Session::new(&scene, seed)?;
            // (`ticks` is the tool's own where it takes one: `play`, `input`, `bench`...)
            let own = tools::TOOLS.iter().any(|t| t.name == name && t.args.iter().any(|a| a.name == "ticks"));
            if let Some(t) = args.get("ticks").and_then(|v| v.as_u64()).filter(|_| !own) {
                session.step(t);
            }
            // (Used up: a tool that takes them itself still gets them.)
            for setup in ["scene", "seed", "ticks"] {
                if !tools::TOOLS.iter().any(|t| t.name == name && t.args.iter().any(|a| a.name == setup)) {
                    args.remove(setup);
                }
            }
            let output = tools::call(&mut session, name, &args)
                .and_then(|output| pav_tools::creature_tools::finish_one_shot(&mut session, output));
            if !print(output) {
                std::process::exit(1);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_repl_preserves_animation_arrays_and_spaces() {
        let (tool, args) = parse_line(
            r#"{"tool":"anim_edit","args":{"action":"key","name":"WORKSHOP/Slow Wave","pose":{"armR":[80, 20, 50, 25, 0]}}}"#,
        )
        .unwrap()
        .unwrap();
        assert_eq!(tool, "anim_edit");
        assert_eq!(args["name"], "WORKSHOP/Slow Wave");
        assert_eq!(args["pose"]["armR"][2], 50);
    }

    #[test]
    fn repl_rejects_invalid_json_without_losing_next_command() {
        assert!(parse_line(r#"{"tool":"anim_edit","args":[]}"#).is_err());
        assert!(parse_line(r#"{"args":{}}"#).is_err());
        assert!(parse_line("  # a comment").unwrap().is_none());
        let (tool, args) = parse_line("anim_preview time=0.5 playing=false").unwrap().unwrap();
        assert_eq!(tool, "anim_preview");
        assert_eq!(args["time"], 0.5);
        assert_eq!(args["playing"], false);
    }

    /// As the help and the errors write them: a list with spaces, a name of several words.
    #[test]
    fn spaces_inside_lists_and_quotes_are_kept() {
        let args = |line: &str| parse_line(line).unwrap().unwrap().1;
        assert_eq!(args("input move=[1, 0] ticks=10"), args("input move=[1,0] ticks=10"));
        assert_eq!(args(r#"tree take="Iron Will""#)["take"], "Iron Will");
        assert_eq!(args(r#"hero skills=["slash", "war cry"] x={"a": [1, 2]}"#)["x"]["a"][1], 2);
        assert_eq!(args("assets find=hunter's bow=long")["find"], "hunter's");
        let lost = parse_line("input move=[1,0] 30").unwrap_err().to_string();
        assert!(lost.contains("\"30\" is not key=value"), "{lost}");
    }

    #[test]
    fn json_spread_over_lines_gets_one_short_error_per_line() {
        let opened = parse_line(r#"{"tool":"asset_edit","args":{"action":"create","asset":{"#).unwrap_err().to_string();
        assert_eq!(opened, "this JSON command continues on the next line; send each JSON command on one line");
        for piece in [r#""seat":{"type":"box","size":[40,4,40]},"#, "}}}", "],", "[0, 8, 0],"] {
            let error = parse_line(piece).unwrap_err().to_string();
            assert_eq!(error, "this line is a piece of a JSON command; send each JSON command on one line");
        }
        let two = parse_line(r#"{"tool":"assets"}{"tool":"asset_preview","args":{"name":"BUILTIN/bench"}}"#);
        assert_eq!(two.unwrap_err().to_string(), "this line holds more than one command; put each on its own line");
        assert!(parse_line(r#"{"tool":"assets"} trailing"#).unwrap_err().to_string().contains("trailing characters"));
    }

    #[test]
    fn batch_can_stop_before_a_following_mutation() {
        for stop_on_error in [false, true] {
            let mut calls = Vec::new();
            let result = run_lines(&b"create\nedit\n"[..], stop_on_error, |name, _| {
                calls.push(name.to_string());
                if name == "create" { Err(anyhow!("already exists")) } else { Ok(Output::Json(Value::Null)) }
            });
            assert_eq!(result.is_err(), stop_on_error);
            assert_eq!(calls.len(), if stop_on_error { 1 } else { 2 });
        }
    }
}
