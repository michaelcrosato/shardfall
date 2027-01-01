//! The files every session loads stay short: `docs/PROGRESS.md` under 60 lines (one page of
//! current state; detail goes to HISTORY) and `AGENTS.md` under 32 KiB (Codex reads no further).
//! `docs/MAKE_A_GAME.md`, read whole by every agent that makes a game, stays under 23 KiB (each
//! kilobyte has to save an agent more reading than it costs) and
//! names only paths that exist. The `pav` examples in the guides call tools there are, with arguments they
//! take: an agent copies them.

use std::path::Path;

fn read(path: &str) -> String {
    let full = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(path);
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("{}: {e}", full.display()))
}

#[test]
fn session_files_stay_short() {
    let progress = read("docs/PROGRESS.md").lines().count();
    assert!(progress <= 60, "docs/PROGRESS.md has {progress} lines: keep it under 60, move detail to docs/HISTORY.md");
    let agents = read("AGENTS.md").len();
    assert!(agents < 32 * 1024, "AGENTS.md is {agents} bytes: keep it under 32 KiB, move detail to docs/REFERENCE.md");
}

#[test]
fn the_game_guide_stays_short_and_true() {
    let guide = read("docs/MAKE_A_GAME.md");
    assert!(guide.len() < 23 * 1024, "docs/MAKE_A_GAME.md is {} bytes: keep it under 23 KiB", guide.len());
    // Inline `code` outside fenced blocks: every repository path there must exist.
    let mut prose = String::new();
    let mut fenced = false;
    for line in guide.lines() {
        if line.starts_with("```") {
            fenced = !fenced;
        } else if !fenced {
            prose += line;
            prose.push('\n');
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let roots = ["crates/", "docs/", "rooms/", "scripts/", "assets/", "anim/"];
    for span in prose.split('`').skip(1).step_by(2) {
        let path = roots.iter().any(|r| span.starts_with(r)) && !span.contains(['<', '*', ' ']);
        assert!(!path || root.join(span).exists(), "docs/MAKE_A_GAME.md names `{span}`, which doesn't exist");
    }
}

/// The commands in a guide: `pav TOOL ..` and REPL lines, in fenced blocks and in `code`.
fn examples(text: &str) -> Vec<(String, bool)> {
    let mut found = Vec::new();
    for (i, block) in text.split("```").enumerate() {
        // Between fences: whole lines. Elsewhere: the inline spans.
        let pieces: Vec<&str> = if i % 2 == 1 { block.lines().collect() } else { block.split('`').skip(1).step_by(2).collect() };
        for piece in pieces {
            let piece = piece.trim();
            if let Some((_, lines)) = piece.split_once("printf '") {
                let lines = lines.split("' |").next().unwrap_or("");
                found.extend(lines.split("\\n").map(|l| (l.trim().to_string(), false)));
            } else if let Some((_, call)) = piece.split_once("pav -- ").or_else(|| piece.split_once("pav ")) {
                found.push((call.to_string(), true));
            } else {
                found.push((piece.to_string(), false));
            }
        }
    }
    found
}

#[test]
fn the_examples_in_the_guides_work() {
    let mut wrong = Vec::new();
    let mut checked = 0;
    let guides = [
        "AGENTS.md",
        "START_HERE.md",
        "docs/MAKE_A_GAME.md",
        "docs/REFERENCE.md",
        "docs/GAME.md",
        "docs/DESIGN.md",
        "docs/AI_HUB.md",
        "docs/ANIMATION_STUDIO.md",
        "docs/ASSET_STUDIO.md",
        "docs/ASSET_STUDIO_LIVE.md",
        "docs/CREATURE_STUDIO.md",
        "docs/MATERIALS.md",
        "docs/LANGUAGES.md",
    ];
    for guide in guides {
        for (line, one_shot) in examples(&read(guide)) {
            let mut words = line.split_whitespace();
            let Some(tool) = words.next().and_then(pav_tools::tools::find) else { continue };
            // (The shared asset tools' arguments go by kind: `asset_errors.rs`.)
            if ["assets", "asset_edit", "asset_preview"].contains(&tool.name) {
                continue;
            }
            for word in words.take_while(|w| !w.starts_with(['#', '|', '>'])) {
                let Some((key, _)) = word.split_once('=') else { continue };
                let plain = !key.is_empty() && key.chars().all(|c| c.is_ascii_lowercase() || c == '_' || c.is_ascii_digit());
                let setup = one_shot && ["scene", "seed", "ticks"].contains(&key);
                checked += 1;
                if plain && !setup && !tool.args.iter().any(|a| a.name == key) {
                    wrong.push(format!("{guide}: `{line}`: {} takes no {key}=", tool.name));
                }
            }
        }
    }
    assert!(checked > 100, "only {checked} arguments found in the guides");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
