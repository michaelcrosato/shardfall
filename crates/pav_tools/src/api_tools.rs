//! `api`: what a game can call, asked for instead of read. It looks through the source of the modules that
//! are the engine's interface (`AGENTS.md`, "API and internals") as it is now: every public function,
//! type and constant with its signature and the first sentence of its documentation, or one of them whole.

use std::path::{Path, PathBuf};

use anyhow::{Result, bail};
use serde_json::json;

use crate::session::Session;
use crate::tools::{Args, Output, get_str, get_u64};

/// The modules a game uses (`crates/pav_core/src`).
const MODULES: &[&str] = &[
    "sim",
    "world",
    "games/mod",
    "games/screen",
    "games/players",
    "games/sets",
    "games/carry",
    "input",
    "entity",
    "frame",
    "shape",
    "color",
    "rng",
    "nav",
    "puppet",
    "parts",
    "moves",
    "clips",
    "prop_instance",
    "projectile",
    "character",
    "course",
    "zones",
    "scenes",
    "vehicle",
    "health",
    "fxdef",
    "room",
    "softbody",
    "stealth",
    "ai",
];

#[derive(Debug)]
struct Item {
    /// `Sim::feet`, `SimEvent`, `markers`.
    name: String,
    /// One line, as it is declared.
    sig: String,
    doc: String,
    file: &'static str,
    line: usize,
    /// A type's or a function's own lines, documentation included.
    whole: String,
}

fn source() -> Option<PathBuf> {
    let here = std::env::current_dir().ok()?;
    here.ancestors().map(|d| d.join("crates/pav_core/src")).find(|d| d.is_dir())
}

/// The public items of a file, and those of its traits.
fn items(text: &str, file: &'static str) -> Vec<Item> {
    let lines: Vec<&str> = text.lines().collect();
    let indent = |l: &str| l.len() - l.trim_start().len();
    let mut out: Vec<Item> = Vec::new();
    // (The block we are in: whose methods, where it ends, and whether all of it is public.)
    let mut owner: Option<(String, usize, bool)> = None;
    let mut doc: Vec<&str> = Vec::new();
    let mut doc_from = 0;
    let mut i = 0;
    while i < lines.len() {
        let (line, t) = (lines[i], lines[i].trim());
        if owner.as_ref().is_some_and(|o| i >= o.1) {
            owner = None;
        }
        if t.starts_with("#[cfg(test)]") {
            break;
        }
        if let Some(d) = t.strip_prefix("///") {
            if doc.is_empty() {
                doc_from = i;
            }
            doc.push(d.trim());
            i += 1;
            continue;
        }
        if t.starts_with("#[") || t.starts_with("#![") {
            i += 1;
            continue;
        }
        let closes =
            || (i + 1..lines.len()).find(|k| indent(lines[*k]) == indent(line) && lines[*k].trim_start().starts_with('}'));
        let head = t.strip_prefix("pub ").unwrap_or(t);
        if indent(line) == 0 && (head.starts_with("impl") || head.starts_with("trait ")) && line.ends_with('{') {
            let words = head.trim_end_matches('{').trim();
            let of = match words.split_once(" for ") {
                // (What a type does for a trait is the trait's to say.)
                Some(_) => None,
                None => {
                    words.split_whitespace().nth(1).map(|w| w.trim_end_matches(':').split('<').next().unwrap_or(w).to_string())
                }
            };
            let end = closes().unwrap_or(lines.len());
            let is_trait = head.starts_with("trait ");
            if is_trait {
                let name = of.clone().unwrap_or_default();
                out.push(Item {
                    name,
                    sig: words.into(),
                    doc: doc.join(" "),
                    file,
                    line: i + 1,
                    whole: lines[i..=end.min(lines.len() - 1)].join("\n"),
                });
            }
            match of {
                Some(of) => owner = Some((of, end, is_trait)),
                None => i = end,
            }
            doc.clear();
            i += 1;
            continue;
        }
        // A module written out (`buttons`): whole, and what is in it by its name.
        if indent(line) == 0 && t.starts_with("pub mod ") && line.ends_with('{') {
            let name = t["pub mod ".len()..].trim_end_matches('{').trim().to_string();
            let end = closes().unwrap_or(lines.len() - 1);
            let (from, doc) = (if doc.is_empty() { i } else { doc_from }, std::mem::take(&mut doc).join(" "));
            let whole = lines[from..=end].join("\n");
            out.push(Item { name: name.clone(), sig: format!("mod {name}"), doc, file, line: i + 1, whole });
            owner = Some((name, end, false));
            i += 1;
            continue;
        }
        let open = t.starts_with("pub ") || owner.as_ref().is_some_and(|o| o.2);
        let what = head.trim_start_matches("const fn ").trim_start_matches("fn ");
        let kind = head.split_whitespace().next().unwrap_or("");
        if open && matches!(kind, "fn" | "const" | "static" | "struct" | "enum" | "type") {
            // The declaration, up to its body.
            let mut sig = String::new();
            let mut k = i;
            while k < lines.len() {
                let l = lines[k].trim();
                sig += if sig.is_empty() || sig.ends_with('(') || l.starts_with(')') { "" } else { " " };
                sig += l;
                if l.ends_with('{') || l.ends_with(';') || l.ends_with('}') {
                    break;
                }
                k += 1;
            }
            let body = if lines[k].trim_end().ends_with('{') { closes().unwrap_or(k) } else { k };
            let what = if kind == "fn" || head.starts_with("const fn") { what } else { head[kind.len()..].trim() };
            let name: String = what.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            let name = match owner.as_ref().filter(|_| indent(line) > 0) {
                Some(o) => format!("{}::{name}", o.0),
                None => name,
            };
            let from = if doc.is_empty() { i } else { doc_from };
            let sig = sig.trim_end_matches('{').trim().trim_start_matches("pub ").replace(",)", ")").replace(", )", ")");
            let whole =
                lines[from..=body].iter().map(|l| l.get(indent(line).min(l.len())..).unwrap_or(l)).collect::<Vec<_>>().join("\n");
            out.push(Item { name, sig, doc: doc.join(" "), file, line: i + 1, whole });
            // (Its own lines hold nothing more to list.)
            i = body;
        }
        doc.clear();
        i += 1;
    }
    out
}

fn all(root: &Path) -> Vec<Item> {
    let read = |m: &&'static str| Some(items(&std::fs::read_to_string(root.join(format!("{m}.rs"))).ok()?, m));
    MODULES.iter().filter_map(read).flatten().collect()
}

/// The first sentence.
fn first(doc: &str) -> String {
    let end = doc.match_indices(". ").map(|m| m.0 + 1).next().unwrap_or(doc.len());
    doc[..end].to_string()
}

pub fn t_api(_: &mut Session, a: &Args) -> Result<Output> {
    let Some(root) = source() else { bail!("api reads the engine's source: run it in the repository") };
    let all = all(&root);
    if let Some(name) = get_str(a, "name") {
        let low = name.to_lowercase();
        let mut found: Vec<&Item> = all.iter().filter(|i| i.name.to_lowercase() == low).collect();
        if found.is_empty() {
            found = all.iter().filter(|i| i.name.to_lowercase().rsplit("::").next() == Some(low.as_str())).collect();
        }
        let Some(item) = found.first() else {
            bail!("{} (`api find=words` searches)", pav_core::issue::unknown("item", name, all.iter().map(|i| i.name.as_str())));
        };
        let others: Vec<&str> = found[1..].iter().map(|i| i.name.as_str()).collect();
        let mut out = json!({ "at": format!("crates/pav_core/src/{}.rs:{}", item.file, item.line), "source": item.whole });
        if !others.is_empty() {
            out["also"] = json!(others);
        }
        // A type's methods, to ask for next.
        let of = format!("{}::", item.name);
        let does: Vec<&str> = all.iter().filter(|i| i.name.starts_with(&of)).map(|i| &i.name[of.len()..]).collect();
        if !does.is_empty() {
            out["methods"] = json!(does.join(" "));
        }
        return Ok(Output::Json(out));
    }
    let Some(words) = get_str(a, "find") else {
        let count = |m: &str| all.iter().filter(|i| i.file == m).count();
        let modules: Vec<String> = MODULES.iter().map(|m| format!("{m} {}", count(m))).collect();
        return Ok(Output::Json(json!({
            "modules": modules.join(", "),
            "start": "find=words searches names and documentation; name=SimEvent (or Sim::pop) gives one whole",
        })));
    };
    let limit = get_u64(a, "limit", 12)? as usize;
    let words: Vec<String> = words.to_lowercase().split([' ', ',']).filter(|w| !w.is_empty()).map(String::from).collect();
    let score = |i: &Item| -> usize {
        let (name, doc) = (i.name.to_lowercase(), i.doc.to_lowercase());
        let of = |w: &String| {
            let last = name.rsplit("::").next().unwrap_or(&name);
            6 * (last == w) as usize + 4 * name.contains(w.as_str()) as usize + 2 * doc.contains(w.as_str()) as usize
        };
        let each: Vec<usize> = words.iter().map(of).collect();
        // (Everything asked for counts for more than one word of it twice.)
        each.iter().sum::<usize>() * (1 + each.iter().filter(|s| **s > 0).count())
    };
    let mut found: Vec<(usize, &Item)> = all.iter().map(|i| (score(i), i)).filter(|f| f.0 > 0).collect();
    found.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.name.len().cmp(&b.1.name.len())));
    let rows: Vec<String> = found
        .iter()
        .take(limit)
        .map(|(_, i)| {
            let whose = i.name.rsplit_once("::").map(|o| format!("{}: ", o.0)).unwrap_or_default();
            let doc = first(&i.doc);
            format!("{whose}{}{}{doc}", i.sig, if doc.is_empty() { "" } else { " -- " })
        })
        .collect();
    Ok(Output::Json(json!({ "matched": found.len(), "found": rows })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_finds_what_a_game_calls() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../pav_core/src");
        let all = all(&root);
        let item = |name: &str| all.iter().find(|i| i.name == name).unwrap_or_else(|| panic!("no {name}"));
        assert!(all.len() > 300, "{}", all.len());
        assert!(item("Sim::spawn_prop").sig.contains("asset: &str, pos: Vec3") && !item("Sim::spawn_prop").sig.contains('{'));
        assert!(item("Sim::pop").doc.contains("rises"));
        assert!(item("SimEvent").whole.contains("Coin"), "a type comes whole");
        assert!(item("Game::pre").sig.starts_with("fn pre("), "and a trait's methods");
        assert!(item("Screen::spot").whole.ends_with('}'));
        assert!(item("BodyPlan").whole.contains("Blob"), "also out of the choice_enum! macro");
        assert!(item("buttons").whole.contains("CRAWL") && item("buttons::USE").doc.contains("R2"));
        // What the guide for a new game calls is there to be asked for.
        let guide = std::fs::read_to_string(root.join("../../../docs/MAKE_A_GAME.md")).unwrap();
        for (before, owner) in [("sim.", "Sim"), ("SimEvent::", "SimEvent"), ("Camera::", "Camera"), ("Spawn::", "Spawn")] {
            for at in guide.match_indices(before).map(|m| m.0 + before.len()) {
                let word: String = guide[at..].chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
                if guide[at + word.len()..].starts_with('(') {
                    item(&format!("{owner}::{word}"));
                }
            }
        }
        assert!(all.iter().all(|i| !i.name.is_empty() && !i.name.ends_with("::")));
    }
}
